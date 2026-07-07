use crate::{
    renderer::binding::{
        BufferHandle, GpuResources, MAX_STORAGE_BUFF_SIZE, PoolAllocBuffer, STORAGE_BUFFER_USAGES,
    },
    state::WORLD_BUFFER_ORIGIN,
    voxel::{
        brick::{Brick, Voxel, build_bricks},
        shapes::{self, sphere},
    },
};
use glam::{IVec3, Vec3};
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

pub const RENDER_DISTANCE: u32 = 64;
pub const BRICK_SIZE: u32 = 16;

#[derive(Clone)]
pub struct WorldCell {
    pub root_brick: Brick,
    pub bricks: Vec<Brick>,
    pub voxels: Vec<Voxel>,
    pub allocated_at: Option<[u32; 2]>,
}

pub struct WorldMap {
    pub map: HashMap<IVec3, u32>,
    pub map_bricked: HashMap<IVec3, WorldCell>,
    pub map_buffer_handle: BufferHandle,
    pub voxel_buffer: PoolAllocBuffer<Voxel>,
    pub brick_buffer: PoolAllocBuffer<Brick>,
    pub dirty_bricks: HashSet<IVec3>,
    brush: Rc<Vec<u32>>,
}

impl WorldMap {
    pub fn new(device: &wgpu::Device, resources: &mut GpuResources) -> WorldMap {
        // max size buffers
        let brush = Rc::new(shapes::sphere(IVec3::new(7, 7, 7), 7, 1));
        let voxel_buffer: PoolAllocBuffer<Voxel> =
            PoolAllocBuffer::new(device, resources, MAX_STORAGE_BUFF_SIZE as u32);
        let brick_buffer: PoolAllocBuffer<Brick> =
            PoolAllocBuffer::new(device, resources, MAX_STORAGE_BUFF_SIZE as u32);
        let map_buffer_handle = resources.create_buffer(
            device,
            (RENDER_DISTANCE * RENDER_DISTANCE * RENDER_DISTANCE * 8 + 64) as u64,
            "map_buffer",
            STORAGE_BUFFER_USAGES,
        );
        return WorldMap {
            map: HashMap::new(),
            map_bricked: HashMap::new(),
            dirty_bricks: HashSet::new(),
            brick_buffer,
            voxel_buffer,
            map_buffer_handle,
            brush,
        };
    }

    pub fn brush(&mut self, pos: IVec3) {
        let brush = Rc::clone(&self.brush);
        self.add_model_map_flat(pos, &brush, 16);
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
            to_brick.insert((voxel_space_pos + pos) / 16);
            self.map.insert(voxel_space_pos + pos, *voxel);
        }
        for p in to_brick.iter() {
            let mut bricks: Vec<Brick> = Vec::new();
            let mut voxels: Vec<Voxel> = Vec::new();

            let root_brick = build_bricks(p * 16, &mut bricks, &mut voxels, 4, &self.map);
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

    pub fn add_model_map_sparse_parallel(&mut self, world_pos: IVec3, model: HashMap<IVec3, u32>) {
        let mut to_brick: HashSet<IVec3> = HashSet::new();
        let voxel_space_pos = world_pos * BRICK_SIZE as i32;
        for (pos, voxel) in model.iter() {
            to_brick.insert((voxel_space_pos + pos) / 16);
            self.map.insert(voxel_space_pos + pos, *voxel);
        }
        let cells: Vec<(IVec3, WorldCell)> = to_brick
            .par_iter()
            .map(|pos| {
                let mut bricks: Vec<Brick> = Vec::new();
                let mut voxels: Vec<Voxel> = Vec::new();

                let root_brick = build_bricks(pos * 16, &mut bricks, &mut voxels, 4, &self.map);

                (
                    *pos,
                    WorldCell {
                        root_brick,
                        bricks,
                        voxels,
                        allocated_at: None,
                    },
                )
            })
            .collect();
        for (pos, cell) in cells.iter() {
            self.map_bricked.insert(*pos, cell.clone());
        }
    }
    pub fn build_buffer_pool_alloc(
        &mut self,
        pos: IVec3,
        queue: &wgpu::Queue,
        gpu_resources: &GpuResources,
    ) {
        let mut map: Vec<[u32; 2]> = Vec::new();
        let side_len = RENDER_DISTANCE as i32;
        let size = side_len;
        self.brick_buffer.alloc_and_write(&[Brick::default()]);

        for i in 0..size * size * size {
            let offset = IVec3::new(i % size, (i / size) % size, i / (size * size) % size);
            let brick_pos = pos + offset;
            if let Some(cell) = self.map_bricked.get_mut(&brick_pos) {
                let brick_idx = self
                    .brick_buffer
                    .alloc_and_write(&[&[cell.root_brick], &cell.bricks[..]].concat());
                let voxel_idx = self.voxel_buffer.alloc_and_write(&cell.voxels[..]);
                cell.allocated_at = Some([brick_idx, voxel_idx]);
                map.push([brick_idx as u32, voxel_idx as u32]);
            } else {
                map.push([0, 0]);
            }
        }
        self.brick_buffer.flush(queue, gpu_resources);
        self.voxel_buffer.flush(queue, gpu_resources);
        gpu_resources.write_buffer(queue, &self.map_buffer_handle, &bytemuck::cast_slice(&map));
    }

    pub fn dda(&mut self, origin: Vec3, dir: Vec3) -> Option<IVec3> {
        let mut map_pos = origin.floor();
        let step: Vec3 = dir.signum();
        let dir = dir + 0.0001;
        let delta_dist = (1.0 / dir).abs();
        let mut side_dist = (step * (map_pos - origin) + (step * 0.5) + 0.5) * delta_dist;
        for _ in 0..16 {
            //sample
            self.map.insert(map_pos.as_ivec3(), 5);
            // if let Some(_) = map.get(&map_pos.as_ivec3()) {
            //     return Some(map_pos.as_ivec3());
            // }
            self.dirty_bricks.insert((map_pos / 16.0).as_ivec3());
            let mut mask = Vec3::ZERO;
            mask[side_dist.min_position()] = 1.0;
            side_dist += mask * delta_dist;
            map_pos += mask * step;
        }
        return None;
    }

    fn rebuild_brick(
        &mut self,
        brick_pos: IVec3,
        queue: &wgpu::Queue,
        gpu_resources: &mut GpuResources,
    ) {
        if let Some(cell) = self.map_bricked.get_mut(&brick_pos) {
            if let Some([b_idx, v_idx]) = cell.allocated_at {
                self.brick_buffer.free(b_idx, cell.bricks.len() as u32 + 1);
                self.voxel_buffer.free(v_idx, cell.voxels.len() as u32);
            }
        }
        let mut bricks: Vec<Brick> = Vec::new();
        let mut voxels: Vec<Voxel> = Vec::new();
        let root_brick = build_bricks(brick_pos, &mut bricks, &mut voxels, 4, &self.map);
        let brick_idx = self
            .brick_buffer
            .alloc_and_write(&[&[root_brick], &bricks[..]].concat());
        let voxel_idx = self.voxel_buffer.alloc_and_write(&voxels[..]);
        self.map_bricked.insert(
            brick_pos,
            WorldCell {
                root_brick,
                bricks,
                voxels,
                allocated_at: Some([brick_idx, voxel_idx]),
            },
        );
        let side_len = RENDER_DISTANCE as i32;
        let buffer_space_pos = brick_pos - WORLD_BUFFER_ORIGIN;
        let buffer_offset = (buffer_space_pos.x
            + buffer_space_pos.y * side_len
            + buffer_space_pos.z * side_len * side_len) as u64
            * 4;
        let map_buffer = gpu_resources
            .buffers
            .get(&self.map_buffer_handle)
            .expect("dangling handle for map buffer");
        queue.write_buffer(&map_buffer, buffer_offset, &[]);
        // self.map_bricked.insert(k, v)
    }

    pub fn update(&mut self, queue: &wgpu::Queue, gpu_resources: &GpuResources) {
        for pos in self.dirty_bricks.iter() {}
        self.brick_buffer.flush(queue, gpu_resources);
        self.voxel_buffer.flush(queue, gpu_resources);
    }

    // the map that is currently passed is offset to brick and voxel
    // so a chunk would contain an offset to what is currently the map
    // and then based on the offset and occupancy the proper chunk is selected
    // the same way that a brick is selected
    // storing them in a hashmap would be best for ergonomics
    // other wise another flat array
    // hashmap is needed anyway
    // struct Chunk {
    //     root_brick: Brick,
    //     bricks: Vec<Brick>,
    //     voxels: Vec<Voxel>,
    // }
    // pub fn build_chunk(&mut self, chunk_pos: IVec3) -> Chunk {
    //     let mut mask = 0u64;
    //     let mut buffer_offsets: Vec<[u32; 2]> = Vec::new();
    //     let mut bricks: Vec<Brick> = Vec::new();
    //     let mut voxels: Vec<Voxel> = Vec::new();
    //     for i in 0..64 {
    //         let brick_pos = IVec3::new(i % 4, (i / 4) % 4, (i / 16) % 4) + chunk_pos;
    //         if let Some(cell) = self.map_bricked.get(&brick_pos) {
    //             buffer_offsets.push([bricks.len() as u32, voxels.len() as u32]);
    //             bricks.extend_from_slice(&cell.bricks);
    //             voxels.extend_from_slice(&cell.voxels);
    //             mask |= 1u64 << i;
    //         }
    //     }
    //     return Chunk {
    //         occupancy_mask: todo!(),
    //         buffer_offset: todo!(),
    //         brick_offset: todo!(),
    //         voxel_offset: todo!(),
    //     };
    // }
    //
}
