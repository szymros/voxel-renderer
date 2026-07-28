use crate::{
    renderer::resources::{
        BufferHandle, GpuResources, MAX_STORAGE_BUFF_SIZE, PoolAllocBuffer, STORAGE_BUFFER_USAGES,
    },
    state::WORLD_BUFFER_ORIGIN,
    voxel::{
        brick::{Brick, Voxel, build_bricks},
        shapes,
    },
};
use glam::{IVec3, Vec3};
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use std::collections::{HashMap, HashSet};

pub const RENDER_DISTANCE: u32 = 16;
pub const BRICK_SIZE: u32 = 16;

#[derive(Clone)]
pub struct WorldCell {
    pub root_brick: Brick,
    pub bricks: Vec<Brick>,
    pub voxels: Vec<Voxel>,
    pub allocated_at: Option<[u32; 2]>,
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Chunk {
    pub cells: [[u32; 2]; 64],
}

#[derive(Clone, Default)]
pub struct ChunkCell {
    pub chunk: Chunk,
    pub allocated_at: Option<u32>,
}

impl Default for Chunk {
    fn default() -> Chunk {
        Chunk {
            cells: [[0; 2]; 64],
        }
    }
}

pub struct WorldMap {
    pub map: HashMap<IVec3, u32>,
    pub map_bricked: HashMap<IVec3, WorldCell>,
    pub chunks: HashMap<IVec3, ChunkCell>,
    pub map_buffer_handle: BufferHandle,
    pub loaded_map: Vec<u32>,
    pub voxel_buffer: PoolAllocBuffer<Voxel>,
    pub brick_buffer: PoolAllocBuffer<Brick>,
    pub chunk_buffer: PoolAllocBuffer<Chunk>,
    pub dirty_bricks: HashSet<IVec3>,
    brush: Vec<(IVec3, u32)>,
}

impl WorldMap {
    pub fn new(device: &wgpu::Device, resources: &mut GpuResources) -> WorldMap {
        // max size buffers
        let brush = shapes::sphere2(IVec3::new(7, 7, 7), 7);
        let voxel_buffer: PoolAllocBuffer<Voxel> =
            PoolAllocBuffer::new(device, resources, MAX_STORAGE_BUFF_SIZE as u32);
        let brick_buffer: PoolAllocBuffer<Brick> =
            PoolAllocBuffer::new(device, resources, MAX_STORAGE_BUFF_SIZE as u32);
        let map_buffer_handle = resources.create_buffer(
            device,
            (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE * 8) as u64,
            "map_buffer",
            STORAGE_BUFFER_USAGES,
        );
        let chunk_buffer = PoolAllocBuffer::new(device, resources, MAX_STORAGE_BUFF_SIZE as u32);

        return WorldMap {
            map: HashMap::new(),
            map_bricked: HashMap::new(),
            chunks: HashMap::new(),
            dirty_bricks: HashSet::new(),
            loaded_map: Vec::new(),
            brick_buffer,
            voxel_buffer,
            chunk_buffer,
            map_buffer_handle,
            brush,
        };
    }

    pub fn use_brush(&mut self, pos: IVec3, brush_radius: u32, add: bool) -> HashSet<IVec3> {
        let mut to_brick: HashSet<IVec3> = HashSet::new();
        let brush_translation = pos - brush_radius as i32;
        for (inner_pos, voxel) in self.brush.iter() {
            let world_space_pos = brush_translation + inner_pos;
            to_brick.insert(world_space_pos.div_euclid(IVec3::splat(BRICK_SIZE as i32)));
            if add {
                self.map.insert(world_space_pos, *voxel);
            } else {
                self.map.remove(&world_space_pos);
            }
        }
        return to_brick;
    }

    pub fn add_model_map_flat(&mut self, world_pos: IVec3, model: &[u32], model_size: i32) {
        let voxel_space_pos = world_pos * BRICK_SIZE as i32;

        for (i, voxel) in model.iter().enumerate() {
            if *voxel == 0 {
                continue;
            }

            let idx = i as i32;
            let inner_pos = IVec3::new(
                idx % model_size,
                (idx / model_size) % model_size,
                (idx / (model_size * model_size)) % model_size,
            );

            self.map.insert(voxel_space_pos + inner_pos, *voxel);
        }

        let mut bricks: Vec<Brick> = Vec::new();
        let mut voxels: Vec<Voxel> = Vec::new();

        let root_brick = build_bricks(voxel_space_pos, &mut bricks, &mut voxels, 4, &self.map);
        self.map_bricked.insert(
            world_pos,
            WorldCell {
                root_brick,
                bricks,
                voxels,
                allocated_at: None,
            },
        );
    }
    pub fn add_model_map_sparse(&mut self, world_pos: IVec3, model: HashMap<IVec3, u32>) {
        let mut to_brick: HashSet<IVec3> = HashSet::new();
        let voxel_space_pos = world_pos * BRICK_SIZE as i32;
        for (pos, voxel) in model.iter() {
            to_brick.insert((voxel_space_pos + pos) / BRICK_SIZE as i32);
            self.map.insert(voxel_space_pos + pos, *voxel);
        }
        for p in to_brick.iter() {
            let mut bricks: Vec<Brick> = Vec::new();
            let mut voxels: Vec<Voxel> = Vec::new();

            let root_brick = build_bricks(
                p * BRICK_SIZE as i32,
                &mut bricks,
                &mut voxels,
                4,
                &self.map,
            );
            self.map_bricked.insert(
                *p,
                WorldCell {
                    root_brick,
                    bricks,
                    voxels,
                    allocated_at: None,
                },
            );
        }
    }


    pub fn cast_ray(&mut self, origin: Vec3, dir: Vec3, add: bool) {
        let (hit_pos, hit) = self.dda(origin, dir);
        if hit || add {
            let to_brick = self.use_brush(hit_pos, 7, add);
            self.dirty_bricks.extend(to_brick.iter());
        }
    }

    pub fn dda(&mut self, origin: Vec3, dir: Vec3) -> (IVec3, bool) {
        let origin = origin * BRICK_SIZE as f32;
        let mut map_pos = origin.floor();
        let step: Vec3 = dir.signum();
        let dir = dir + 0.0001;
        let delta_dist = (1.0 / dir).abs();
        let mut side_dist = (step * (map_pos - origin) + (step * 0.5) + 0.5) * delta_dist;
        for _ in 0..64 {
            if self.map.get(&map_pos.as_ivec3()).is_some() {
                return (map_pos.as_ivec3(), true);
            }
            let mut mask = Vec3::ZERO;
            mask[side_dist.min_position()] = 1.0;
            side_dist += mask * delta_dist;
            map_pos += mask * step;
        }
        return (map_pos.as_ivec3(), false);
    }

    pub fn update(&mut self, queue: &wgpu::Queue, gpu_resources: &mut GpuResources) {
        let dirty_bricks = self.dirty_bricks.drain().collect::<Vec<IVec3>>();
        let mut updated_cells: Vec<(IVec3, WorldCell)> = dirty_bricks
            .par_iter()
            .map(|pos| (pos.clone(), WorldMap::rebuild_brick(&self.map, *pos)))
            .collect();
        for (brick_pos, updated_cell) in updated_cells.iter_mut() {
            if let Some(cell) = self.map_bricked.get_mut(&brick_pos) {
                if let Some([b_idx, v_idx]) = cell.allocated_at {
                    self.brick_buffer.free(b_idx, cell.bricks.len() as u32 + 1);
                    self.voxel_buffer.free(v_idx, cell.voxels.len() as u32);
                }
            }
            let brick_idx = self
                .brick_buffer
                .alloc_and_write(&[&[updated_cell.root_brick], &updated_cell.bricks[..]].concat());
            let voxel_idx = self.voxel_buffer.alloc_and_write(&updated_cell.voxels[..]);
            updated_cell.allocated_at = Some([brick_idx, voxel_idx]);
            let chunk_pos = brick_pos.div_euclid(IVec3::splat(4));
            let chunk_space_pos = brick_pos.rem_euclid(IVec3::splat(4));
            let idx_in_chunk = chunk_space_pos.x + chunk_space_pos.y * 4 + chunk_space_pos.z * 16;
            let mut chunk_cell = self
                .chunks
                .get(&chunk_pos)
                .unwrap_or(&ChunkCell::default())
                .clone();
            chunk_cell.chunk.cells[idx_in_chunk as usize] = [brick_idx, voxel_idx];
            if let Some(idx) = chunk_cell.allocated_at {
                self.chunk_buffer.data[idx as usize] = chunk_cell.chunk;
            } else {
                let idx = self.chunk_buffer.alloc_and_write(&[chunk_cell.chunk]);
                let buffer_space_pos =
                    chunk_pos - (WORLD_BUFFER_ORIGIN.div_euclid(IVec3::splat(4)));
                let side_len = RENDER_DISTANCE as i32;
                let buffer_offset = buffer_space_pos.x
                    + buffer_space_pos.y * side_len
                    + buffer_space_pos.z * side_len * side_len;
                self.loaded_map[buffer_offset as usize] = idx;
            }
            self.map_bricked.insert(*brick_pos, updated_cell.clone());
            self.chunks.insert(chunk_pos, chunk_cell);
        }
        self.brick_buffer.flush(queue, gpu_resources);
        self.voxel_buffer.flush(queue, gpu_resources);
        self.chunk_buffer.flush(queue, gpu_resources);
        gpu_resources.write_buffer(
            queue,
            &self.map_buffer_handle,
            bytemuck::cast_slice(&self.loaded_map),
        );
    }

    fn rebuild_brick(map: &HashMap<IVec3, u32>, brick_pos: IVec3) -> WorldCell {
        let mut bricks: Vec<Brick> = Vec::new();
        let mut voxels: Vec<Voxel> = Vec::new();
        let root_brick = build_bricks(
            brick_pos * BRICK_SIZE as i32,
            &mut bricks,
            &mut voxels,
            4,
            &map,
        );
        return WorldCell {
            root_brick,
            bricks,
            voxels,
            allocated_at: None,
        };
    }

    pub fn request_chunk(&mut self, pos: IVec3) {
        todo!();
    }

    pub fn build_chunk(
        &mut self,
        chunk_pos: IVec3,
    ) -> Option<Chunk> {
        let brick_space_chunk_pos = chunk_pos * 4;
        let mut empty = true;
        let mut chunk = Chunk {
            cells: [[0; 2]; 64],
        };
        for i in 0..64 {
            let brick_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + brick_space_chunk_pos;
            if let Some(cell) = self.map_bricked.get_mut(&brick_pos) {
                let brick_idx = self
                    .brick_buffer
                    .alloc_and_write(&[&[cell.root_brick], &cell.bricks[..]].concat());
                let voxel_idx = self.voxel_buffer.alloc_and_write(&cell.voxels[..]);
                cell.allocated_at = Some([brick_idx, voxel_idx]);
                chunk.cells[i as usize] = [brick_idx as u32, voxel_idx as u32];
                empty = false;
            } else {
                chunk.cells[i as usize] = [0, 0];
            }
        }
        if empty {
            return None;
        }
        return Some(chunk);
    }

    pub fn build_map(&mut self, pos: IVec3, gpu_resources: &GpuResources, queue: &wgpu::Queue) {
        self.brick_buffer.alloc_and_write(&[Brick::default()]);
        self.chunk_buffer.alloc_and_write(&[Chunk::default()]);
        let size = RENDER_DISTANCE as i32;
        for i in 0..size * size * size {
            let offset = IVec3::new(i % size, (i / size) % size, i / (size * size) % size);
            let chunk_pos = pos + offset;
            if let Some(chunk) = self.build_chunk(chunk_pos) {
                let chunk_idx = self.chunk_buffer.alloc_and_write(&[chunk]);
                self.chunks.insert(
                    chunk_pos,
                    ChunkCell {
                        chunk,
                        allocated_at: Some(chunk_idx),
                    },
                );
                self.loaded_map.push(chunk_idx);
            } else {
                self.loaded_map.push(0);
            }
        }
        gpu_resources.write_buffer(
            queue,
            &self.map_buffer_handle,
            &bytemuck::cast_slice(&self.loaded_map),
        );
        self.brick_buffer.flush(queue, gpu_resources);
        self.voxel_buffer.flush(queue, gpu_resources);
        self.chunk_buffer.flush(queue, gpu_resources);
    }
}
