use std::collections::HashMap;

use dot_vox::SceneNode;
use glam::{IVec3, UVec3, Vec3Swizzles};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PaletteEntry {
    color: [f32; 4],
}

impl PaletteEntry {
    pub fn new() -> PaletteEntry {
        return PaletteEntry {
            color: [0.0, 0.0, 0.0, 1.0],
        };
    }
}

pub struct Model {
    pub voxels: Vec<(IVec3, u32)>,
}

pub fn traverse_scene_graph(
    node_poll: &[SceneNode],
    node: SceneNode,
    mut transform: IVec3,
) -> Vec<(u32, IVec3)> {
    let mut models: Vec<(u32, IVec3)> = Vec::new();
    match node {
        SceneNode::Transform { frames, child, .. } => {
            let frame = frames.first().unwrap();
            // if frame.attributes.get("_r").is_some() {
            // }
            frame.attributes.get("_t").map(|val: &String| {
                let parts: Vec<i32> = val.split(" ").map(|v| v.parse::<i32>().unwrap()).collect();
                transform += IVec3::from_slice(&parts).xzy();
            });
            let child = node_poll[child as usize].clone();
            models.extend_from_slice(&traverse_scene_graph(node_poll, child, transform));
        }
        SceneNode::Group { children, .. } => {
            for child_id in children.iter() {
                let child = node_poll[*child_id as usize].clone();
                models.extend_from_slice(&traverse_scene_graph(node_poll, child, transform));
            }
        }
        SceneNode::Shape { models, .. } => {
            let model = models.first().unwrap();
            return vec![(model.model_id, transform)];
        }
    }
    return models;
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn load_dot_vox_model(file_path: &str) -> (Vec<(IVec3, u32)>, Vec<PaletteEntry>) {
    let file_contents = dot_vox::load(file_path).unwrap();
    let mut palette: Vec<PaletteEntry> = Vec::new();
    palette.push(PaletteEntry {
        color: [0.0, 0.0, 0.0, 0.0],
    });
    for color in file_contents.palette.iter() {
        palette.push(PaletteEntry {
            color: [
                srgb_to_linear(color.r as f32 / 255.0),
                srgb_to_linear(color.g as f32 / 255.0),
                srgb_to_linear(color.b as f32 / 255.0),
                1.0,
            ],
        });
    }
    let model_id_with_pos = traverse_scene_graph(
        &file_contents.scenes,
        file_contents.scenes[0].clone(),
        IVec3::ZERO,
    );
    let mut voxels: Vec<(IVec3, u32)> = Vec::new();
    for (model_id, transform) in model_id_with_pos.iter() {
        let model_ref = &file_contents.models[*model_id as usize];
        let half = IVec3::new(
            (model_ref.size.x / 2) as i32,
            (model_ref.size.z / 2) as i32,
            (model_ref.size.y / 2) as i32,
        );
        for voxel in model_ref.voxels.iter() {
            let index = file_contents.index_map[voxel.i as usize] as u32;
            let local = IVec3::new(voxel.x as i32, voxel.z as i32, voxel.y as i32);
            voxels.push((local - half + *transform, index));
        }
    }
    return (voxels, palette);
}
