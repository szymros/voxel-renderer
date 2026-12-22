use hashbrown::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

use glam::{IVec3, Vec3, Vec4};

use crate::voxel::brick::build_bricks;
use crate::{
    camera::Camera,
    model::VoxelVolume,
    renderer::resources::{
        BufferHandle, GpuResources, MAX_STORAGE_BUFF_SIZE, PoolAllocBuffer, STORAGE_BUFFER_USAGES,
    },
    voxel::brick::{Brick, Voxel},
};

// IN CHUNKS
pub const RENDER_DISTANCE: u32 = 32;
// IN VOXELS
pub const BRICK_SIZE: i32 = 16;
// IN VOXELS
pub const CHUNK_SIZE: i32 = 64;
const NONE_MARKER: u32 = 0xFFFFFFFF;

pub struct Scene {
    pub voxel_buffer: PoolAllocBuffer<Voxel>,
    pub brick_buffer: PoolAllocBuffer<Brick>,
    pub map_buffer: BufferHandle,
    chunks: HashMap<IVec3, Vec<u32>>,
    brush: Brush,
    map: [u32; (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as usize],
    chunk_receiver: Receiver<BuiltChunk>,
    chunk_sender: Sender<BuiltChunk>,
    pub lights: Lights,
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
        let brush = Brush::sphere(8);
        let (chunk_sender, chunk_receiver) = channel::<BuiltChunk>();
        let lights = Lights::new(gpu_resources);
        return Scene {
            voxel_buffer,
            brick_buffer,
            map: [NONE_MARKER; (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE) as usize],
            map_buffer,
            brush,
            chunk_receiver,
            chunk_sender,
            chunks: HashMap::new(),
            lights,
        };
    }

    pub fn apply_brush(&mut self, pos: IVec3, add: bool) {
        let translated_brush = self.brush.translate(pos);
        {
            if add {
                for (chunk_pos, voxels) in translated_brush.chunks.iter() {
                    let chunk = self.chunks.entry(*chunk_pos).or_insert(vec![
                        NONE_MARKER;
                        (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE)
                            as usize
                    ]);
                    for (local_pos, vox) in voxels.iter() {
                        let local_idx = local_pos.x
                            + local_pos.y * CHUNK_SIZE
                            + local_pos.z * CHUNK_SIZE * CHUNK_SIZE;
                        chunk[local_idx as usize] = *vox;
                    }
                    self.dispatch_chunk_build(*chunk_pos);
                }
            } else {
                for (chunk_pos, voxels) in translated_brush.chunks.iter() {
                    if let Some(chunk) = self.chunks.get_mut(chunk_pos) {
                        for (local_pos, _) in voxels.iter() {
                            let local_idx = local_pos.x
                                + local_pos.y * CHUNK_SIZE
                                + local_pos.z * CHUNK_SIZE * CHUNK_SIZE;
                            chunk[local_idx as usize] = NONE_MARKER;
                        }
                    }
                    self.dispatch_chunk_build(*chunk_pos);
                }
            }
        }
        return;
    }

    pub fn update(&mut self, gpu_resources: &GpuResources) {
        let mut any_built = false;
        for chunk in self.chunk_receiver.try_iter() {
            any_built = true;
            chunk.alloc(
                &mut self.map,
                &mut self.brick_buffer,
                &mut self.voxel_buffer,
            );
        }
        if any_built {
            self.flush_staged(gpu_resources);
        }
    }

    pub fn add_light(&mut self, pos: Vec3, gpu_resources: &GpuResources) {
        self.lights.add_light(Light::new(
            pos.extend(0.0),
            Vec4::new(1.0, 0.0, 0.0, 1.0),
            10.0,
            10.0,
        ));
        self.lights.flush(gpu_resources);
        let voxel_space = (pos * 16.0).as_ivec3();
        let chunk_pos = voxel_space.div_euclid(IVec3::splat(64));
        let local_pos = voxel_space % CHUNK_SIZE;
        let idx = local_pos.x + local_pos.y * CHUNK_SIZE + local_pos.z * CHUNK_SIZE * CHUNK_SIZE;
        let chunk = self.chunks.entry(chunk_pos).or_insert(vec![
            NONE_MARKER;
            (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE)
                as usize
        ]);
        chunk[idx as usize] = 0;
        self.dispatch_chunk_build(chunk_pos);
    }

    pub fn dda(&mut self, origin: Vec3, dir: Vec3) -> (IVec3, bool) {
        let v_origin = origin * BRICK_SIZE as f32;
        let mut map_pos = v_origin.floor();
        let mut mask: Vec3;
        let step = dir.signum();
        let dir = dir.normalize();
        let delta_dist = (1.0 / dir).abs();
        let mut side_dist = (step * (map_pos - v_origin) + (step * 0.5) + 0.5) * delta_dist;
        for _ in 0..64 {
            if let Some(chunk) = self
                .chunks
                .get(&map_pos.as_ivec3().div_euclid(IVec3::splat(CHUNK_SIZE)))
            {
                let pos_in_chunk = map_pos.as_ivec3() % CHUNK_SIZE;
                let voxel_idx = pos_in_chunk.x
                    + pos_in_chunk.y * CHUNK_SIZE
                    + pos_in_chunk.z * CHUNK_SIZE * CHUNK_SIZE;
                if chunk[voxel_idx as usize] != NONE_MARKER {
                    return (map_pos.as_ivec3(), true);
                }
            }
            mask = Vec3::ZERO;
            mask[side_dist.min_position()] = 1.0;
            side_dist += mask * delta_dist;
            map_pos += mask * step;
        }
        return (map_pos.as_ivec3(), false);
    }

    pub fn raycast_edit(&mut self, camera: &Camera, add: bool, gpu_resources: &GpuResources) {
        let (hit_pos, hit) = self.dda(camera.origin, camera.forward);
        match (add, hit) {
            (false, true) => self.apply_brush(hit_pos, add),
            (true, _) => self.apply_brush(hit_pos, add),
            _ => (),
        }
        self.flush(gpu_resources);
    }

    pub fn free_brick(&mut self, brick: &Brick) {
        if brick.is_leaf == 1 {
            self.voxel_buffer
                .free(brick.child_offset, brick.occupancy_mask.count_ones());
            return;
        }
        for i in 0..brick.occupancy_mask.count_ones() {
            let child_brick = self.brick_buffer.data[(brick.child_offset + i) as usize];
            self.free_brick(&child_brick);
        }
        self.brick_buffer
            .free(brick.child_offset, brick.occupancy_mask.count_ones());
    }

    pub fn dispatch_chunk_build(&mut self, chunk_pos: IVec3) {
        let chunk = self.chunks.get(&chunk_pos).unwrap().clone();
        let tx = self.chunk_sender.clone();
        rayon::spawn(move || {
            let mut bricks = Vec::new();
            let mut voxels = Vec::new();
            let root = build_bricks(
                IVec3::ZERO,
                &mut bricks,
                &mut voxels,
                BRICK_SIZE as u32,
                &chunk,
            );
            let _ = tx.send(BuiltChunk {
                root,
                bricks,
                voxels,
                pos: chunk_pos,
            });
        });
    }
    pub fn load_voxel_volume(&mut self, volume: &VoxelVolume, voxel_pos: IVec3) {
        let mut bins: HashMap<IVec3, Vec<(IVec3, u32)>> = HashMap::new();
        for (pos, val) in volume.voxels.iter() {
            let world_pos = pos + voxel_pos;
            let chunk_pos = world_pos.div_euclid(IVec3::splat(CHUNK_SIZE));
            bins.entry(chunk_pos)
                .and_modify(|v| v.push((world_pos, *val)))
                .or_insert(vec![(world_pos, *val)]);
        }
        for (bin, voxels) in bins.iter() {
            if let Some(chunk) = self.chunks.get_mut(bin) {
                for (pos, voxel) in voxels {
                    let local_pos = pos % CHUNK_SIZE;
                    let local_idx = local_pos.x
                        + local_pos.y * CHUNK_SIZE
                        + local_pos.z * CHUNK_SIZE * CHUNK_SIZE;
                    chunk[local_idx as usize] = *voxel;
                }
            } else {
                let mut chunk = vec![NONE_MARKER; (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as usize];
                for (pos, voxel) in voxels {
                    let local_pos = pos % CHUNK_SIZE;
                    let local_idx = local_pos.x
                        + local_pos.y * CHUNK_SIZE
                        + local_pos.z * CHUNK_SIZE * CHUNK_SIZE;
                    chunk[local_idx as usize] = *voxel;
                }
                self.chunks.insert(*bin, chunk);
            }
        }
        for bin in bins.keys() {
            self.dispatch_chunk_build(*bin);
        }
    }

    pub fn flush(&mut self, gpu_resources: &GpuResources) {
        self.voxel_buffer.flush(gpu_resources);
        self.brick_buffer.flush(gpu_resources);
        gpu_resources.write_buffer(&self.map_buffer, bytemuck::cast_slice(&self.map[..]), 0);
    }

    pub fn flush_staged(&mut self, gpu_resources: &GpuResources) {
        self.voxel_buffer.flush_staged(gpu_resources);
        self.brick_buffer.flush_staged(gpu_resources);
        gpu_resources.write_buffer(&self.map_buffer, bytemuck::cast_slice(&self.map[..]), 0);
    }

    // on change rebuild just top level bricks that were affected
    // somehow worked but not quite, maybe in the future retry this idea
    // fn rebuild_top_brick(&mut self, pos: IVec3) {
    //     let chunk_pos = pos.div_euclid(IVec3::splat(CHUNK_SIZE));
    //     let chunk_idx = (chunk_pos.x as u32
    //         + chunk_pos.y as u32 * RENDER_DISTANCE
    //         + chunk_pos.z as u32 * RENDER_DISTANCE * RENDER_DISTANCE)
    //         as usize;
    //     let chunk_ptr = self.map[chunk_idx] as usize;
    //     if chunk_ptr == NONE_MARKER {
    //         if let Some(unpacked) = self.chunks.get(&chunk_pos) {
    //             let chunk_brick = build_bricks_pool_alloc(
    //                 IVec3::ZERO,
    //                 &mut self.brick_buffer,
    //                 &mut self.voxel_buffer,
    //                 16,
    //                 unpacked,
    //             );
    //             if chunk_brick.occupancy_mask != 0 {
    //                 let brick_ptr = self.brick_buffer.alloc_and_write(&[chunk_brick]);
    //                 self.map[chunk_idx] = brick_ptr;
    //             }
    //         }
    //         return;
    //     }
    //     let mut chunk = self.brick_buffer.data[chunk_ptr];
    //     let unpacked = self.chunks.get(&chunk_pos).unwrap();
    //     let brick_local_pos = pos % 64;
    //     let brick_pos = brick_local_pos / 16;
    //     let brick_idx = brick_pos.x + brick_pos.y * 4 + brick_pos.z * 16;
    //     let updated_brick = build_bricks_pool_alloc(
    //         brick_local_pos,
    //         &mut self.brick_buffer,
    //         &mut self.voxel_buffer,
    //         4,
    //         unpacked,
    //     );
    //     let occupied = (chunk.occupancy_mask & (1u64 << brick_idx)) != 0;
    //     if updated_brick.occupancy_mask == 0 && occupied {
    //         chunk.occupancy_mask = chunk.occupancy_mask & !(1u64 << brick_idx);
    //         self.brick_buffer.data[chunk_ptr] = chunk;
    //         return;
    //     }
    //     if occupied {
    //         let slot = (chunk.occupancy_mask & ((1 << brick_idx) - 1)).count_ones();
    //         let old_brick = std::mem::replace(
    //             &mut self.brick_buffer.data[(chunk.child_offset + slot) as usize],
    //             updated_brick,
    //         );
    //         self.free_brick(&old_brick);
    //     } else {
    //         let slot = (chunk.occupancy_mask & ((1 << brick_idx) - 1)).count_ones();
    //         let mut bricks: Vec<Brick> = Vec::new();
    //         let offset_slot = (chunk.child_offset + slot) as usize;
    //         bricks.extend_from_slice(
    //             &self.brick_buffer.data[chunk.child_offset as usize..offset_slot],
    //         );
    //         bricks.push(updated_brick);
    //         bricks.extend_from_slice(
    //             &self.brick_buffer.data[offset_slot
    //                 ..(chunk.child_offset + chunk.occupancy_mask.count_ones()) as usize],
    //         );
    //         let new_child_offset = self.brick_buffer.alloc_and_write(&bricks);
    //         self.brick_buffer
    //             .free(chunk.child_offset, chunk.occupancy_mask.count_ones());
    //         chunk.occupancy_mask |= 1u64 << brick_idx;
    //         chunk.child_offset = new_child_offset;
    //     }
    //     self.brick_buffer.data[chunk_ptr] = chunk;
    // }
    //
    //
}

pub struct BuiltChunk {
    pos: IVec3,
    root: Brick,
    bricks: Vec<Brick>,
    voxels: Vec<Voxel>,
}

impl BuiltChunk {
    pub fn alloc(
        mut self,
        map: &mut [u32],
        brick_buffer: &mut PoolAllocBuffer<Brick>,
        voxel_buffer: &mut PoolAllocBuffer<Voxel>,
    ) {
        let brick_allocation = brick_buffer.alloc(self.bricks.len() as u32);
        let voxel_allocation = voxel_buffer.alloc_and_write(&self.voxels);
        self.bricks = self
            .bricks
            .into_iter()
            .map(|mut brick| {
                if brick.is_leaf == 1 {
                    brick.child_offset += voxel_allocation;
                } else {
                    brick.child_offset += brick_allocation;
                }
                brick
            })
            .collect::<Vec<_>>();
        brick_buffer.write(brick_allocation, &self.bricks);
        self.root.child_offset += brick_allocation;
        let root_idx = brick_buffer.alloc_and_write(&[self.root]);
        let chunk_idx = self.pos.x
            + self.pos.y * RENDER_DISTANCE as i32
            + self.pos.z * (RENDER_DISTANCE * RENDER_DISTANCE) as i32;
        map[chunk_idx as usize] = root_idx;
    }
}

pub struct Brush {
    pub voxels: Vec<(IVec3, u32)>,
    pub chunks: HashMap<IVec3, Vec<(IVec3, u32)>>,
    span: i32,
}

impl Brush {
    pub fn new(voxels: Vec<(IVec3, u32)>, span: i32) -> Brush {
        return Brush {
            voxels,
            chunks: HashMap::new(),
            span,
        };
    }

    pub fn sphere(radius: i32) -> Brush {
        let pos = IVec3::splat(radius);
        let side_len = radius * 2;
        let span = (side_len * side_len * side_len) as i32;
        let mut voxels = Vec::with_capacity(span as usize);
        let sd = |point: IVec3| (point.as_vec3() - pos.as_vec3()).length() - radius as f32;
        for i in 0..span {
            let voxel_pos = IVec3::new(
                i % side_len,
                (i / side_len) % side_len,
                (i / (side_len * side_len)) % side_len,
            );
            if sd(voxel_pos) <= 0.5 {
                voxels.push((voxel_pos, 258));
            }
        }
        return Self::new(voxels, side_len);
    }

    pub fn translate(&self, map_pos: IVec3) -> Brush {
        let mut voxels = Vec::new();
        let mut chunks = HashMap::new();
        for (pos, vox) in self.voxels.iter() {
            let translated_pos = pos - self.span / 2 + map_pos;
            voxels.push((translated_pos, *vox));
            chunks
                .entry(translated_pos / CHUNK_SIZE)
                .and_modify(|v: &mut Vec<(IVec3, u32)>| v.push((translated_pos % CHUNK_SIZE, *vox)))
                .or_insert(vec![(translated_pos % CHUNK_SIZE, *vox)]);
        }
        return Brush {
            voxels,
            chunks,
            span: self.span,
        };
    }
}

// IN VOXEL SPACE
const LIGHT_BIN_SIZE: i32 = 128;
const LIGHT_BIN_COUNT: i32 = (RENDER_DISTANCE as i32 * CHUNK_SIZE) / LIGHT_BIN_SIZE;

#[repr(C)]
#[derive(Debug, bytemuck::Pod, bytemuck::Zeroable, Clone, Copy, Default)]
pub struct Light {
    pos: [f32; 4],
    color: [f32; 4],
    intensity: f32,
    radius: f32,
    _pad: [f32; 2],
}

impl Light {
    pub fn new(pos: Vec4, color: Vec4, radius: f32, intensity: f32) -> Light {
        return Light {
            pos: pos.to_array(),
            color: color.to_array(),
            intensity,
            radius,
            _pad: [0.0; 2],
        };
    }
}

pub struct Lights {
    pub lights_buffer: BufferHandle,
    pub light_indices_buffer: BufferHandle,
    pub light_bin_buffer: BufferHandle,
    lights: Vec<Light>,
    light_indices: Vec<u32>,
    light_bins: [[u32; 2]; (LIGHT_BIN_COUNT * LIGHT_BIN_COUNT * LIGHT_BIN_COUNT) as usize],
}

impl Lights {
    pub fn new(gpu_resources: &mut GpuResources) -> Lights {
        let lights_buffer = gpu_resources.create_buffer(
            std::mem::size_of::<Light>() as u64 * 256,
            "light_buffer",
            STORAGE_BUFFER_USAGES,
        );
        let light_indices_buffer = gpu_resources.create_buffer(
            std::mem::size_of::<Light>() as u64 * 256,
            "light_indices_buffer",
            STORAGE_BUFFER_USAGES,
        );
        let light_bin_buffer = gpu_resources.create_buffer(
            (LIGHT_BIN_COUNT * LIGHT_BIN_COUNT * LIGHT_BIN_COUNT * 8) as u64,
            "light_bins_buffer",
            STORAGE_BUFFER_USAGES,
        );
        return Lights {
            lights_buffer,
            lights: Vec::new(),
            light_indices_buffer,
            light_bin_buffer,
            light_indices: Vec::new(),
            light_bins: [[0xFFFFFFFFu32; 2];
                (LIGHT_BIN_COUNT * LIGHT_BIN_COUNT * LIGHT_BIN_COUNT) as usize],
        };
    }

    pub fn add_light(&mut self, light: Light) {
        let bin_count = (LIGHT_BIN_COUNT * LIGHT_BIN_COUNT * LIGHT_BIN_COUNT) as usize;
        let mut bins: Vec<Vec<u32>> = vec![Vec::new(); bin_count];
        self.lights.push(light);
        for (idx, light) in self.lights.iter().enumerate() {
            let bin_pos = (Vec3::new(light.pos[0], light.pos[1], light.pos[2]) * BRICK_SIZE as f32)
                .as_ivec3();
            let radius = (light.radius * BRICK_SIZE as f32) as i32;
            let min = ((bin_pos - radius) / LIGHT_BIN_SIZE).max(IVec3::ZERO);
            let max = ((bin_pos + radius) / LIGHT_BIN_SIZE).min(IVec3::splat(LIGHT_BIN_COUNT));
            for x in min.x..=max.x {
                for y in min.y..=max.y {
                    for z in min.z..=max.z {
                        let offset_bin = IVec3::new(x, y, z);
                        let bin_idx = offset_bin.x
                            + offset_bin.y * LIGHT_BIN_COUNT
                            + offset_bin.z * LIGHT_BIN_COUNT * LIGHT_BIN_COUNT;
                        bins[bin_idx as usize].push(idx as u32);
                    }
                }
            }
        }
        self.light_indices.clear();
        for (idx, bin) in bins.iter().enumerate() {
            self.light_bins[idx] = [self.light_indices.len() as u32, bin.len() as u32];
            self.light_indices.extend_from_slice(&bin);
        }
    }

    pub fn flush(&self, gpu_resources: &GpuResources) {
        gpu_resources.write_buffer(&self.lights_buffer, bytemuck::cast_slice(&self.lights), 0);
        gpu_resources.write_buffer(
            &self.light_indices_buffer,
            bytemuck::cast_slice(&self.light_indices),
            0,
        );
        gpu_resources.write_buffer(
            &self.light_bin_buffer,
            bytemuck::cast_slice(&self.light_bins),
            0,
        );
    }
}
