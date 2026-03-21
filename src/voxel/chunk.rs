use crate::{
    hashmap::GpuHashMap,
    voxel::brick::{Brick, build_bricks},
};
use glam::{IVec3, Vec3};
use std::collections::HashMap;

pub const RENDER_DISTANCE: u32 = 2;

#[derive(Clone)]
struct WorldCell {
    root_brick: Brick,
    bricks: Vec<Brick>,
    voxels: Vec<u32>,
}

impl WorldCell {
    pub fn new() -> WorldCell {
        return WorldCell {
            root_brick: Brick::new_empty(),
            bricks: Vec::new(),
            voxels: Vec::new(),
        };
    }
}

pub struct WorldMap {
    map: HashMap<IVec3, WorldCell>,
    chunks: HashMap<IVec3, WorldCell>,
}

impl WorldMap {
    pub fn new() -> WorldMap {
        return WorldMap {
            map: HashMap::new(),
            chunks: HashMap::new(),
        };
    }

    pub fn build_chunk(&mut self, chunk_pos: IVec3) {
        let mut occupancy_mask: u64 = 0;
        let mut child_bricks: Vec<Brick> = Vec::new();
        let mut child_indicies: [u32; 64] = [0; 64];
        let mut child_voxels: Vec<u32> = Vec::new();
        for i in 0..64 {
            let cell_pos = chunk_pos + IVec3::new(i % 4, i / 4, i / 16);
            if let Some(cell) = self.map.get(&cell_pos) {
                // cell exists
                // add it to chunk
                child_indicies[i as usize] = (child_bricks.len()) as u32;
                child_bricks.push(cell.root_brick);
                child_bricks.extend_from_slice(&cell.bricks);
                child_voxels.extend_from_slice(&cell.voxels);
                occupancy_mask |= 1u64 << i;
            }
        }
        let chunk_brick = Brick {
            occupancy_mask,
            child_indicies,
            is_leaf: 0,
            _padding: 0,
        };
        self.chunks.insert(
            chunk_pos,
            WorldCell {
                root_brick: chunk_brick,
                bricks: child_bricks,
                voxels: child_voxels,
            },
        );
    }

    pub fn add_model(&mut self, pos: IVec3, model: &[u32], model_size: u32) {
        let mut bricks: Vec<Brick> = Vec::new();
        let mut voxels: Vec<u32> = Vec::new();
        let root_brick = build_bricks(model, model_size, [0, 0, 0], &mut bricks, &mut voxels, 16);
        self.map.insert(
            pos,
            WorldCell {
                root_brick,
                bricks: bricks.clone(),
                voxels: voxels.clone(),
            },
        );
        let chunk_pos = pos / 4;
        let relative_pos = pos % 4;
        if let Some(chunk) = self.chunks.get_mut(&chunk_pos) {
            // chunk already exists
            // add the model to the chunk at relative position
            let idx = relative_pos.x * relative_pos.y * 4 + relative_pos.z * 16;
            chunk.root_brick.occupancy_mask |= 1u64 << idx;
            chunk.root_brick.child_indicies[idx as usize] = chunk.bricks.len() as u32;
            chunk.bricks.push(root_brick);
            chunk.bricks.extend_from_slice(&bricks);
            chunk.voxels.extend_from_slice(&voxels);
        } else {
            // chunk doesnt exist
            // create a new chunk with the model at relative position
            self.build_chunk(chunk_pos);
        }
    }

    pub fn create_buffers(&mut self, pos: Vec3) -> (Vec<u32>, Vec<Brick>, Vec<u32>) {
        let mut map: Vec<u32> = Vec::new();
        let mut brick_buffer: Vec<Brick> = Vec::new();
        let mut voxel_buffer: Vec<u32> = Vec::new();
        let side_len = RENDER_DISTANCE as i32;
        let size = side_len * 2 + 1;
        for i in 0..size * size * size {
            let offset_x = i % size;
            let offset_y = (i / size) % size;
            let offset_z = i / (size * size);
            let x = pos.x as i32 + offset_x - side_len;
            let y = pos.y as i32 + offset_y - side_len;
            let z = pos.z as i32 + offset_z - side_len;
            let cell = self
                .map
                .get(&IVec3::new(x, y, z))
                .cloned()
                .unwrap_or(WorldCell::new());
            map.push(brick_buffer.len() as u32);
            brick_buffer.push(cell.root_brick);
            brick_buffer.extend_from_slice(&cell.bricks);
            voxel_buffer.extend_from_slice(&cell.voxels);
        }
        return (map, brick_buffer, voxel_buffer);
    }
}

#[derive(Clone)]
pub struct Chunk {
    pub occupancy: [u32; 512],
    pub occupancy_mask: [u32; 16],
    pub bricks: Vec<Brick>,
    pub voxels: Vec<u32>,
}

impl Chunk {
    pub fn new() -> Chunk {
        return Chunk {
            occupancy: [0; 512],
            occupancy_mask: [0; 16],
            bricks: vec![],
            voxels: vec![],
        };
    }

    pub fn add_model(&mut self, position: [u32; 3], model: &[u32], model_size: u32) {
        let root_brick = build_bricks(
            model,
            model_size,
            [0, 0, 0],
            &mut self.bricks,
            &mut self.voxels,
            16,
        );
        let idx = position[0] + position[1] * 8 + position[2] * 64;
        self.occupancy[idx as usize] = self.bricks.len() as u32;
        self.occupancy_mask[(idx / 32) as usize] |= 1u32 << (idx % 32);
        self.bricks.push(root_brick);
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ChunkRaw {
    pub occupancy: [u32; 512],
    pub occupancy_mask: [u32; 16],
    pub voxel_offset: u32,
    pub bricks_offset: u32,
}

pub struct ChunkManager {
    pub chunks: HashMap<(i32, i32, i32), Chunk>,
    pub gpu_hash_map: GpuHashMap,
}

impl ChunkManager {
    pub fn new() -> ChunkManager {
        return ChunkManager {
            chunks: HashMap::new(),
            gpu_hash_map: GpuHashMap::new(),
        };
    }

    pub fn add_chunk(&mut self, position: [i32; 3], chunk: Chunk) {
        self.chunks
            .insert((position[0], position[1], position[2]), chunk);
    }

    pub fn create_chunk_buffer(&mut self, pos: Vec3) -> (Vec<ChunkRaw>, Vec<Brick>, Vec<u32>) {
        let mut chunk_buffer: Vec<ChunkRaw> = Vec::new();
        let mut brick_buffer: Vec<Brick> = Vec::new();
        let mut voxel_buffer: Vec<u32> = Vec::new();
        let side_len = RENDER_DISTANCE as i32;
        let size = side_len * 2 + 1;
        for i in 0..size * size * size {
            let offset_x = i % size;
            let offset_y = (i / size) % size;
            let offset_z = i / (size * size);
            let x = pos.x as i32 + offset_x - side_len;
            let y = pos.y as i32 + offset_y - side_len;
            let z = pos.z as i32 + offset_z - side_len;

            let chunk = self.chunks.get(&(x, y, z)).cloned().unwrap_or(Chunk::new());
            let raw_chunk = ChunkRaw {
                occupancy: chunk.occupancy,
                occupancy_mask: chunk.occupancy_mask,
                voxel_offset: voxel_buffer.len() as u32,
                bricks_offset: brick_buffer.len() as u32,
            };
            brick_buffer.extend_from_slice(&chunk.bricks);
            voxel_buffer.extend_from_slice(&chunk.voxels);
            self.gpu_hash_map.insert_or_update(
                Vec3::new(x as f32, y as f32, z as f32),
                chunk_buffer.len() as u32,
            );
            chunk_buffer.push(raw_chunk);
        }
        return (chunk_buffer, brick_buffer, voxel_buffer);
    }
}
