use std::collections::{BTreeSet, HashMap};

use glam::IVec3;

use crate::{
    model::{PaletteEntry, load_dot_vox_model},
    renderer::resources::{
        BufferHandle, GpuResources, MAX_STORAGE_BUFF_SIZE, PoolAllocBuffer, STORAGE_BUFFER_USAGES,
    },
    voxel::{
        brick::{Brick, Voxel, build_bricks_pool_alloc},
        world::{RENDER_DISTANCE, WorldMap},
    },
};

pub fn create_scene(world_map: &mut WorldMap) -> Vec<PaletteEntry> {
    let (voxels, palette) = load_dot_vox_model("sponza.vox");
    world_map.add_model(IVec3::new(20, 20, 20), voxels);
    return palette;
}

pub struct Scene {
    pub voxel_buffer: PoolAllocBuffer<Voxel>,
    pub brick_buffer: PoolAllocBuffer<Brick>,
    pub map_buffer: BufferHandle,
    map: [u32; (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as usize],
    dirty_bricks: BTreeSet<IVec3>,
}

impl Scene {
    pub fn new(gpu_resources: &mut GpuResources) -> Scene {
        let voxel_buffer = PoolAllocBuffer::new(gpu_resources, MAX_STORAGE_BUFF_SIZE as u32);
        let brick_buffer = PoolAllocBuffer::new(gpu_resources, MAX_STORAGE_BUFF_SIZE as u32);
        let map_buffer = gpu_resources.create_buffer(
            4 * (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as u64,
            "map_buffer",
            STORAGE_BUFFER_USAGES,
        );
        return Scene {
            voxel_buffer,
            brick_buffer,
            map: [0xFFFFFFFF; (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as usize],
            dirty_bricks: BTreeSet::new(),
            map_buffer,
        };
    }

    pub fn load_volume(&mut self, volume: HashMap<IVec3, u32>, pos: IVec3, scale: u32, min: IVec3) {
        let root = build_bricks_pool_alloc(
            min,
            &mut self.brick_buffer,
            &mut self.voxel_buffer,
            16,
            &volume,
        );
        let brick_idx = self.brick_buffer.alloc_and_write(&[root]);
        // let chunk_pos = pos.div_euclid(IVec3::splat(64));
        let chunk_pos = pos;
        let chunk_idx = chunk_pos.x as u32
            + chunk_pos.y as u32 * RENDER_DISTANCE
            + chunk_pos.z as u32 * RENDER_DISTANCE * RENDER_DISTANCE;
        self.map[chunk_idx as usize] = brick_idx;
    }

    pub fn flush(&mut self, gpu_resources: &GpuResources) {
        println!("voxelbuffer len {:?}", self.voxel_buffer.data.len());
        println!("brickbuffer len {:?}", self.brick_buffer.data.len());
        self.voxel_buffer.flush(gpu_resources);
        self.brick_buffer.flush(gpu_resources);
        gpu_resources.write_buffer(&self.map_buffer, bytemuck::cast_slice(&self.map));
    }
}
