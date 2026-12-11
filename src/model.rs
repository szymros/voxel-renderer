use dot_vox::{Rotation, SceneNode};
use glam::{IVec3, Mat3, Vec3, Vec3Swizzles};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PaletteEntry {
    pub color: [f32; 4],
}

pub fn traverse_scene_graph(
    node_poll: &[SceneNode],
    node: SceneNode,
    mut transform: IVec3,
    mut rotation: Rotation,
) -> Vec<(u32, IVec3, Rotation)> {
    let mut models: Vec<(u32, IVec3, Rotation)> = Vec::new();
    match node {
        SceneNode::Transform { frames, child, .. } => {
            let frame = frames.first().unwrap();
            if let Some(r) = frame.attributes.get("_r") {
                rotation = rotation * Rotation::from_byte(r.parse().unwrap());
            }
            if let Some(val) = frame.attributes.get("_t") {
                let parts: Vec<i32> = val.split(" ").map(|v| v.parse::<i32>().unwrap()).collect();
                transform += IVec3::from_slice(&parts);
            };
            let child = node_poll[child as usize].clone();
            models.extend_from_slice(&traverse_scene_graph(node_poll, child, transform, rotation));
        }
        SceneNode::Group { children, .. } => {
            for child_id in children.iter() {
                let child = node_poll[*child_id as usize].clone();
                models.extend_from_slice(&traverse_scene_graph(
                    node_poll, child, transform, rotation,
                ));
            }
        }
        SceneNode::Shape { models, .. } => {
            let model = models.first().unwrap();
            return vec![(model.model_id, transform, rotation)];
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

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Material {
    pub palette_offset: u32,
    pub ambient: f32,
    pub diffuse: f32,
    pub specular: f32,
    pub emissive: f32,
}

pub struct VoxelVolume {
    pub voxels: Vec<(IVec3, u32)>,
    pub bbox: (IVec3, IVec3),
    pub material_id: u32,
}

pub fn load_dot_vox_model(
    file_path: &str,
    materials: &mut Vec<Material>,
    palette: &mut Vec<PaletteEntry>,
) -> VoxelVolume {
    let file_contents = dot_vox::load(file_path).unwrap();
    let mut loaded_palette: Vec<PaletteEntry> = Vec::new();
    for color in file_contents.palette.iter() {
        loaded_palette.push(PaletteEntry {
            color: [
                srgb_to_linear(color.r as f32 / 255.0),
                srgb_to_linear(color.g as f32 / 255.0),
                srgb_to_linear(color.b as f32 / 255.0),
                1.0,
            ],
        });
    }
    let palette_offset = palette.len() as u32;
    palette.push(PaletteEntry { color: [0.0; 4] });
    palette.extend_from_slice(&loaded_palette);
    let material = Material {
        palette_offset,
        ambient: 1.0,
        diffuse: 1.0,
        specular: 1.0,
        emissive: 0.0,
    };
    let material_id = materials.len() as u32;
    materials.push(material);
    let model_id_with_pos = traverse_scene_graph(
        &file_contents.scenes,
        file_contents.scenes[0].clone(),
        IVec3::ZERO,
        Rotation::IDENTITY,
    );
    let mut voxels: Vec<(IVec3, u32)> = Vec::new();
    let mut bbox_min = IVec3::MAX;
    let mut bbox_max = IVec3::MIN;
    for (model_id, transform, rotation) in model_id_with_pos.iter() {
        let rot_matrix = Mat3::from_cols_array_2d(&rotation.to_cols_array_2d());
        let model_ref = &file_contents.models[*model_id as usize];
        let half = IVec3::new(
            (model_ref.size.x / 2) as i32,
            (model_ref.size.y / 2) as i32,
            (model_ref.size.z / 2) as i32,
        );
        for voxel in model_ref.voxels.iter() {
            let data = material_id << 8 | file_contents.index_map[voxel.i as usize] as u32;
            let local = (Vec3::new(voxel.x as f32, voxel.y as f32, voxel.z as f32)).as_ivec3();
            let pos = (rot_matrix * (local - half).as_vec3()).as_ivec3() + *transform;

            bbox_min = bbox_min.min(pos.xzy());
            bbox_max = bbox_max.max(pos.xzy());
            voxels.push((pos.xzy(), data));
            // TODO: think about chunking here before hand
        }
    }
    return VoxelVolume {
        voxels,
        bbox: (bbox_min, bbox_max),
        material_id,
    };
}
