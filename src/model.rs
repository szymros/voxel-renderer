use std::collections::HashMap;

use glam::{IVec3, UVec3};

pub struct Pallete {
    entries: Vec<PalleteEntry>,
}

impl Pallete {
    pub fn new() -> Pallete {
        return Pallete {
            entries: Vec::new(),
        };
    }

    pub fn add_atlas_texture(&mut self, tex_coord: [u32; 3], tex_size: [u32; 2]) {
        self.entries.push(PalleteEntry {
            tex_coord_or_color: tex_coord,
            tex_size,
        })
    }

    pub fn add_solid_color(&mut self, color: [u32; 3]) {
        self.entries.push(PalleteEntry {
            tex_coord_or_color: color,
            tex_size: [0, 0],
        });
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PalleteEntry {
    tex_coord_or_color: [u32; 3], // or color u32 as r8 b8 g8 a8
    tex_size: [u32; 2],           // if this is 0 use the tex cord as color!!
}

impl PalleteEntry {
    pub fn new() -> PalleteEntry {
        return PalleteEntry {
            tex_coord_or_color: [0, 0, 0],
            tex_size: [0, 0],
        };
    }
}

pub struct Model {
    pub voxels: HashMap<IVec3, u32>,
    pub size: u32,
    pub size_3d: UVec3,
}

pub fn load_dot_vox_model(file_path: &str, scale: u32) -> (Model, Vec<PalleteEntry>) {
    let file_contents = dot_vox::load(file_path).unwrap();
    let mut pallete: Vec<PalleteEntry> = Vec::new();
    pallete.push(PalleteEntry {
        tex_coord_or_color: [
            (0.1 * 255.0) as u32,
            (0.2 * 255.0) as u32,
            (0.3 * 255.0) as u32,
        ],
        tex_size: [0, 0],
    });
    for color in file_contents.palette.iter() {
        pallete.push(PalleteEntry {
            tex_coord_or_color: [color.r as u32, color.g as u32, color.b as u32],
            tex_size: [0, 0],
        });
    }
    let model = &file_contents.models[0];

    // use later to do shit
    let max_dim = model.size.x.max(model.size.y.max(model.size.z));
    let mut voxels: HashMap<IVec3, u32> = HashMap::new();
    for voxel in model.voxels.iter() {
        voxels.insert(
            IVec3::new(voxel.x as i32, voxel.z as i32, voxel.y as i32),
            voxel.i as u32,
        );
    }
    let size_3d = UVec3::new(model.size.x, model.size.z, model.size.y);
    return (
        Model {
            voxels,
            size: max_dim,
            size_3d,
        },
        pallete,
    );
}

impl Model {
    pub fn load_from_dot_vox(file_path: &str, scale: u32) -> Model {
        let file_contents = dot_vox::load(file_path).unwrap();
        let model = &file_contents.models[0];

        // use later to do shit
        let max_dim = model.size.x.max(model.size.y.max(model.size.z));
        let brick_span = max_dim / scale;
        let mut voxels: HashMap<IVec3, u32> = HashMap::new();
        for voxel in model.voxels.iter() {
            voxels.insert(
                IVec3::new(voxel.x as i32, voxel.y as i32, voxel.z as i32),
                255,
            );
        }
        let size_3d = (UVec3::new(model.size.x, model.size.y, model.size.z) / scale) + 1;
        return Model {
            voxels,
            size: max_dim,
            size_3d,
        };
    }

    pub fn split_into_bricks(&self, scale: u32) -> Vec<HashMap<IVec3, u32>> {
        let mut parts: Vec<HashMap<IVec3, u32>> = Vec::new();
        let num_bricks = self.size / scale;
        for _ in 0..num_bricks {
            parts.push(HashMap::new());
        }
        for (pos, voxel) in &self.voxels {
            let idx = pos / scale as i32;
            let inner_pos = pos % scale as i32;
            // parts[idx as usize].insert(inner_pos, *voxel);
        }
        return vec![];
    }
}
