use std::collections::HashMap;

use glam::{IVec3, Vec3};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable, Default)]
pub struct Voxel {
    pub palette_index: u32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub sky: u8,
}

impl Voxel {
    pub fn new(palette_index: u32, light: u32) -> Voxel {
        let l = light.to_le_bytes();
        return Voxel {
            palette_index,
            r: l[0],
            g: l[1],
            b: l[2],
            sky: l[3],
        };
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable, Default)]
pub struct Brick {
    pub occupancy_mask: u64,
    pub child_offset: u32,
    pub is_leaf: u32,
}

impl Brick {
    pub fn new_empty() -> Brick {
        return Brick {
            occupancy_mask: 0,
            is_leaf: 0,
            child_offset: 0,
        };
    }
}

pub fn build_bricks(
    pos: IVec3,
    bricks: &mut Vec<Brick>,
    voxels: &mut Vec<Voxel>,
    scale: u32,
    model: &HashMap<IVec3, u32>,
    // light: &HashMap<IVec3, u32>,
) -> Brick {
    let mut occupancy_mask = 0u64;
    if scale == 1 {
        let mut child_voxels: Vec<Voxel> = Vec::new();
        for i in 0..64 {
            let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + pos;
            if let Some(pallete_index) = model.get(&child_pos) {
                let voxel = Voxel::new(*pallete_index, 0);
                occupancy_mask |= 1u64 << i;
                child_voxels.push(voxel);
            };
        }
        let brick = Brick {
            is_leaf: 1,
            occupancy_mask,
            child_offset: voxels.len() as u32,
        };
        voxels.extend_from_slice(&child_voxels);
        return brick;
    }
    let mut child_bricks: Vec<Brick> = Vec::new();
    for i in 0..64 {
        let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) * scale as i32 + pos;
        let child_brick = build_bricks(child_pos, bricks, voxels, scale / 4, model);
        if child_brick.occupancy_mask > 0 {
            child_bricks.push(child_brick);
            occupancy_mask |= 1u64 << i;
        }
    }
    let brick = Brick {
        is_leaf: 0,
        occupancy_mask,
        child_offset: bricks.len() as u32,
    };
    bricks.extend_from_slice(&child_bricks);
    return brick;
}
