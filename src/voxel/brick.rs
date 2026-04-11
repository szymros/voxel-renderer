use rayon::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    thread,
};

use glam::IVec3;

use crate::voxel::brick;

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Brick_other {
    pub occupancy_mask: u64,
    pub child_offset: u32,
    pub is_leaf: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Brick {
    pub occupancy_mask: u64,
    pub child_indicies: [u32; 64],
    pub is_leaf: u32,
    pub _padding: u32, // use this later for LODs or something
}

impl Brick {
    pub fn new_empty() -> Brick {
        return Brick {
            occupancy_mask: 0,
            child_indicies: [0; 64],
            is_leaf: 0,
            _padding: 0,
        };
    }
}

pub fn build_bricks(
    pos: IVec3,
    bricks: &mut Vec<Brick>,
    scale: u32,
    model: &HashMap<IVec3, u32>,
) -> (Brick, bool, u32) {
    let mut occupancy_mask = 0u64;
    let mut child_indicies = [0u32; 64];
    if scale == 1 {
        let mut pallete_entires: HashSet<u32> = HashSet::new();
        for i in 0..64 {
            let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + pos;
            if let Some(voxel) = model.get(&child_pos) {
                occupancy_mask |= 1u64 << i;
                pallete_entires.insert(*voxel);
                child_indicies[i as usize] = *voxel;
            };
        }
        let brick = Brick {
            is_leaf: 1,
            occupancy_mask,
            child_indicies,
            _padding: 0,
        };
        let uniform_entry = if pallete_entires.len() > 0 {
            *pallete_entires.iter().collect::<Vec<&u32>>()[0]
        } else {
            0
        };
        if pallete_entires.len() > 0 {}
        return (brick, pallete_entires.len() == 1, uniform_entry);
    }
    let mut is_uniform = true;
    for i in 0..64 {
        let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) * scale as i32 + pos;
        let (child_brick, is_child_uniform, pallete_entry) =
            build_bricks(child_pos, bricks, scale / 4, model);
        is_uniform |= is_child_uniform;
        if child_brick.occupancy_mask > 0 {
            occupancy_mask |= 1u64 << i;
            child_indicies[i as usize] = bricks.len() as u32;
            bricks.push(child_brick);
        }
    }
    let brick = Brick {
        is_leaf: 0,
        occupancy_mask,
        child_indicies,
        _padding: 0,
    };
    return (brick, is_uniform, 0);
}

pub fn build_bricks_other(
    pos: IVec3,
    bricks: &mut Vec<Brick_other>,
    voxels: &mut Vec<u32>,
    scale: u32,
    model: &HashMap<IVec3, u32>,
) -> Brick_other {
    let mut occupancy_mask = 0u64;
    if scale == 1 {
        let mut child_voxels: Vec<u32> = Vec::new();
        for i in 0..64 {
            let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + pos;
            if let Some(voxel) = model.get(&child_pos) {
                occupancy_mask |= 1u64 << i;
                child_voxels.push(*voxel);
            };
        }
        let brick = Brick_other {
            is_leaf: 1,
            occupancy_mask,
            child_offset: voxels.len() as u32,
        };
        voxels.extend_from_slice(&child_voxels);
        return brick;
    }
    let mut child_bricks: Vec<Brick_other> = Vec::new();
    for i in 0..64 {
        let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) * scale as i32 + pos;
        let child_brick = build_bricks_other(child_pos, bricks, voxels, scale / 4, model);
        if child_brick.occupancy_mask > 0 {
            child_bricks.push(child_brick);
            occupancy_mask |= 1u64 << i;
        }
    }
    let brick = Brick_other {
        is_leaf: 0,
        occupancy_mask,
        child_offset: bricks.len() as u32,
    };
    bricks.extend_from_slice(&child_bricks);
    return brick;
}

pub fn build_bricks_chunked(
    pos: IVec3,
    bricks: &mut Vec<Brick>,
    scale: u32,
    world: &HashMap<IVec3, HashMap<IVec3, u32>>,
) -> Brick {
    let mut occupancy_mask = 0u64;
    let mut child_indicies = [0u32; 64];
    if scale == 1 {
        let brick_pos = pos / 16;
        if let Some(brick) = world.get(&brick_pos) {
            for i in 0..64 {
                let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + pos;
                if let Some(voxel) = brick.get(&child_pos) {
                    occupancy_mask |= 1u64 << i;
                    child_indicies[i as usize] = *voxel;
                };
            }
        }
        let brick = Brick {
            is_leaf: 1,
            occupancy_mask,
            child_indicies,
            _padding: 0,
        };
        return brick;
    }
    for i in 0..64 {
        let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) * scale as i32 + pos;
        let child_brick = build_bricks_chunked(child_pos, bricks, scale / 4, world);
        if child_brick.occupancy_mask > 0 {
            occupancy_mask |= 1u64 << i;
            child_indicies[i as usize] = bricks.len() as u32;
            bricks.push(child_brick);
        }
    }
    let brick = Brick {
        is_leaf: 0,
        occupancy_mask,
        child_indicies,
        _padding: 0,
    };
    return brick;
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    pub fn test_tree() {
        let mut world: HashMap<IVec3, HashMap<IVec3, u32>> = HashMap::new();
        let mut brick: HashMap<IVec3, u32> = HashMap::new();
        let mut v = Vec::new();
        for i in 0..4096 {
            brick.insert(IVec3::new(i % 4, i / 4, i / 16), 255);
            if i < 64 {
                v.push(1);
            }
        }
        let model_size = 16;
        let mut cell: HashMap<IVec3, u32> = HashMap::new();
        for (i, voxel) in v.iter().enumerate() {
            let inner_pos = IVec3::new(
                i as i32 % model_size,
                (i as i32 / model_size) % model_size,
                (i as i32 / (model_size * model_size)) % model_size,
            );
            if *voxel > 0 {
                cell.insert(inner_pos, *voxel);
            }
        }
        println!("brick {:?}", brick);
        world.insert(IVec3::ZERO, brick.clone());
        let mut bricks = Vec::new();
        let mut voxels = Vec::new();
        let root_brick = build_bricks_other(IVec3::ZERO, &mut bricks, &mut voxels, 16, &cell);
    }
}
