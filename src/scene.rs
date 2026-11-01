use std::{
    sync::{Arc, Mutex},
};

use glam::IVec3;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};

use crate::{
    model::VoxelVolume,
    renderer::resources::{
        BufferHandle, GpuResources, MAX_STORAGE_BUFF_SIZE, PoolAllocBuffer, STORAGE_BUFFER_USAGES,
    },
    voxel::{
        brick::{Brick, Voxel, build_bricks_pool_alloc_mutex},
        world::RENDER_DISTANCE,
    },
};

pub struct Scene {
    pub voxel_buffer: Arc<Mutex<PoolAllocBuffer<Voxel>>>,
    pub brick_buffer: Arc<Mutex<PoolAllocBuffer<Brick>>>,
    pub map_buffer: BufferHandle,
    map: Arc<Mutex<[u32; (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as usize]>>,
}

impl Scene {
    pub fn new(gpu_resources: &mut GpuResources) -> Scene {
        let voxel_buffer = Arc::new(Mutex::new(PoolAllocBuffer::new(
            gpu_resources,
            MAX_STORAGE_BUFF_SIZE as u32,
        )));
        let brick_buffer = Arc::new(Mutex::new(PoolAllocBuffer::new(
            gpu_resources,
            MAX_STORAGE_BUFF_SIZE as u32,
        )));
        let map_buffer = gpu_resources.create_buffer(
            4 * (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as u64,
            "map_buffer",
            STORAGE_BUFFER_USAGES,
        );
        return Scene {
            voxel_buffer,
            brick_buffer,
            map: Arc::new(Mutex::new(
                [0xFFFFFFFF; (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as usize],
            )),
            map_buffer,
        };
    }

    pub fn load_voxel_volume(&mut self, volume: &VoxelVolume, pos: IVec3) {
        let bbox_min_chunk = volume.bbox.0.div_euclid(IVec3::splat(64)) - 1;
        let bbox_max_chunk = volume.bbox.1.div_euclid(IVec3::splat(64)) + 1;
        let diff = bbox_max_chunk - bbox_min_chunk;
        let offsets = (0..=diff.x)
            .flat_map(move |x| {
                (0..=diff.y).flat_map(move |y| (0..=diff.z).map(move |z| IVec3::new(x, y, z)))
            })
            .collect::<Vec<IVec3>>();
        let brick_buffer_clone = self.brick_buffer.clone();
        let voxel_buffer_clone = self.voxel_buffer.clone();
        offsets.par_iter().for_each(|offset| {
            let chunk_origin = volume.bbox.0 + offset * 64;
            let root = build_bricks_pool_alloc_mutex(
                chunk_origin,
                brick_buffer_clone.clone(),
                voxel_buffer_clone.clone(),
                16,
                &volume.voxels,
            );
            let chunk_pos = pos + offset;
            let chunk_idx = chunk_pos.x as u32
                + chunk_pos.y as u32 * RENDER_DISTANCE
                + chunk_pos.z as u32 * RENDER_DISTANCE * RENDER_DISTANCE;
            {
                let mut map = self.map.lock().unwrap();
                if root.occupancy_mask > 0 {
                    let mut brick_buffer = brick_buffer_clone.lock().unwrap();
                    let brick_idx = brick_buffer.alloc_and_write(&[root]);
                    map[chunk_idx as usize] = brick_idx;
                } else {
                    map[chunk_idx as usize] = 0xFFFFFFFF;
                }
            }
        });
    }

    pub fn decompress_chunk(&mut self, pos: IVec3) {
        let brick_buffer = self.brick_buffer.lock().unwrap();
        let voxel_buffer = self.voxel_buffer.lock().unwrap();
        let map = self.map.lock().unwrap();
        let idx = pos.x as u32
            + pos.y as u32 * RENDER_DISTANCE
            + pos.z as u32 * RENDER_DISTANCE * RENDER_DISTANCE;
        let brick_ptr = map[idx as usize];
        if brick_ptr != 0xFFFFFFFF {
            let queue = vec![pos];
            while !queue.is_empty() {
            }
        }
    }

    pub fn flush(&mut self, gpu_resources: &GpuResources) {
        self.voxel_buffer.lock().unwrap().flush(gpu_resources);
        self.brick_buffer.lock().unwrap().flush(gpu_resources);
        gpu_resources.write_buffer(
            &self.map_buffer,
            bytemuck::cast_slice(&self.map.lock().unwrap()[..]),
        );
    }
}
