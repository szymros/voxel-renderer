use glam::IVec3;

use crate::renderer::resources::PoolAllocBuffer;

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable, Default)]
pub struct Voxel {
    pub palette_index: u32,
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
    unpacked: &[u32],
) -> Brick {
    let mut occupancy_mask = 0u64;
    if scale == 1 {
        let mut child_voxels: Vec<Voxel> = Vec::new();
        for i in 0..64 {
            let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + pos;
            let child_idx = child_pos.x + child_pos.y * 64 + (child_pos.z * 64 * 64);
            let voxel = unpacked[child_idx as usize];
            if voxel != 0xFFFFFFFF {
                let voxel = Voxel {
                    palette_index: voxel,
                };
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
        let child_brick = build_bricks(child_pos, bricks, voxels, scale / 4, unpacked);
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

pub fn build_bricks_pool_alloc(
    pos: IVec3,
    bricks: &mut PoolAllocBuffer<Brick>,
    voxels: &mut PoolAllocBuffer<Voxel>,
    scale: u32,
    unpacked: &[u32],
) -> Brick {
    let mut occupancy_mask = 0u64;
    if scale == 1 {
        let mut child_voxels: Vec<Voxel> = Vec::new();
        for i in 0..64 {
            let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + pos;
            let child_idx = child_pos.x + child_pos.y * 64 + (child_pos.z * 64 * 64);
            let voxel = unpacked[child_idx as usize];
            if voxel != 0xFFFFFFFF {
                let voxel = Voxel {
                    palette_index: voxel,
                };
                occupancy_mask |= 1u64 << i;
                child_voxels.push(voxel);
            };
        }
        if child_voxels.len() > 0 {
            let voxel_idx = voxels.alloc_and_write(&child_voxels);
            let brick = Brick {
                is_leaf: 1,
                occupancy_mask,
                child_offset: voxel_idx,
            };
            return brick;
        }
        return Brick::new_empty();
    }
    let mut child_bricks: Vec<Brick> = Vec::new();
    for i in 0..64 {
        let child_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) * scale as i32 + pos;
        let child_brick = build_bricks_pool_alloc(child_pos, bricks, voxels, scale / 4, unpacked);
        if child_brick.occupancy_mask > 0 {
            child_bricks.push(child_brick);
            occupancy_mask |= 1u64 << i;
        }
    }
    if child_bricks.len() > 0 {
        let child_idx = bricks.alloc_and_write(&child_bricks);
        let brick = Brick {
            is_leaf: 0,
            occupancy_mask,
            child_offset: child_idx,
        };
        return brick;
    }
    return Brick::new_empty();
}
