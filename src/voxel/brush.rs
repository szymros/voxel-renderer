use glam::IVec3;
use std::{collections::HashMap, time::{Duration, Instant}};

use crate::voxel::shapes::sphere2;

pub enum BrushMode {
    Add,
    Remove,
    Replace,
}

// pub enum Shape {
//     Sphere,
//     Block,
// }

pub struct Brush {
    pub size: i32,
    voxels: Vec<(IVec3, u32)>,
    palette_idx: u32,
}

impl Brush {
    pub fn new(size: u32, palette_idx: u32) -> Brush {
        let size = size as i32;
        let voxels = sphere2(IVec3::splat(size / 2), size / 2);
        return Brush {
            size,
            voxels,
            palette_idx,
        };
    }

    // pub fn set_shape(&mut self, shape: Shape, size: u32) {
    //     match shape {
    //         Shape::Sphere => sphere2(pos, radius),
    //         Shape::Block => todo!(),
    //     }
    // }

    pub fn apply(&self, pos: IVec3, target: &mut HashMap<IVec3, u32>, mode: BrushMode) {
        match mode {
            BrushMode::Add => self.add(pos, target),
            BrushMode::Remove => self.remove(pos, target),
            BrushMode::Replace => todo!(),
        }
    }

    pub fn add(&self, pos: IVec3, target: &mut HashMap<IVec3, u32>) {
        let brush_translation = pos - self.size / 2;
        for (inner_pos, voxel) in self.voxels.iter() {
            let world_space_pos = brush_translation + inner_pos;
            target.insert(world_space_pos, *voxel);
        }
    }

    pub fn remove(&self, pos: IVec3, target: &mut HashMap<IVec3, u32>) {
        let brush_translation = pos - self.size / 2;
        for (inner_pos, _) in self.voxels.iter() {
            let world_space_pos = brush_translation + inner_pos;
            target.remove(&world_space_pos);
        }
    }

    pub fn replace(&self, pos: IVec3, target: &mut HashMap<IVec3, u32>) {
        todo!();
    }
}
