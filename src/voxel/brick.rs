#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Brick {
    pub occupancy_mask: u64,
    pub child_indicies: [u32; 64],
    pub is_leaf: u32,
    pub _padding: u32,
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
    model: &[u32],
    model_size: u32,
    pos: [u32; 3],
    bricks: &mut Vec<Brick>,
    voxels: &mut Vec<u32>,
    scale: u32,
) -> Brick {
    let mut occupancy_mask = 0u64;
    let mut child_indicies = [0u32; 64];
    if scale == 4 {
        let mut child_voxels: Vec<u32> = Vec::new();
        for i in 0..64 {
            let brick_x = i % 4 * scale + pos[0];
            let brick_y = (i / 4) % 4 * scale + pos[1];
            let brick_z = (i / 16) % 4 * scale + pos[2];
            let voxel = model[(brick_x + brick_y * model_size + brick_z * model_size) as usize];
            if voxel > 0 {
                occupancy_mask |= 1u64 << i;
                child_indicies[i as usize] = (voxels.len() + child_voxels.len()) as u32;
                child_voxels.push(voxel);
            }
        }
        voxels.extend_from_slice(&child_voxels);
        let brick = Brick {
            is_leaf: 1,
            occupancy_mask,
            child_indicies,
            _padding: 0,
        };
        return brick;
    }
    let mut children: Vec<Brick> = Vec::new();
    for i in 0..64 {
        let brick_x = i % 4 * scale + pos[0];
        let brick_y = (i / 4) % 4 * scale + pos[1];
        let brick_z = (i / 16) % 4 * scale + pos[2];
        let brick = build_bricks(
            model,
            model_size,
            [brick_x, brick_y, brick_z],
            bricks,
            voxels,
            scale / 4,
        );
        if brick.occupancy_mask > 0 {
            occupancy_mask |= 1u64 << i;
            child_indicies[i as usize] = (bricks.len() + children.len()) as u32;
            children.push(brick);
        }
    }
    bricks.extend_from_slice(&children);
    let brick = Brick {
        is_leaf: 0,
        occupancy_mask,
        child_indicies,
        _padding: 0,
    };
    return brick;
}
