use glam::IVec3;

use crate::{
    model::{PaletteEntry, load_dot_vox_model},
    voxel::world::WorldMap,
};

pub fn create_scene(world_map: &mut WorldMap) -> Vec<PaletteEntry> {
    let (voxels, palette) = load_dot_vox_model("sponza.vox");
    world_map.add_model(IVec3::new(57, 57, 57), voxels);
    return palette;
}
