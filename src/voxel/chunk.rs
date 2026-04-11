use crate::voxel::{
    brick::{Brick, Brick_other, build_bricks, build_bricks_chunked, build_bricks_other},
    chunk,
};
use glam::{IVec3, UVec3, Vec3};
use noise::{Fbm, Perlin, Worley, utils::*};
use rayon::iter::IntoParallelIterator;
use rayon::prelude::*;
use std::collections::HashMap;
use wgpu::rwh::WindowsDisplayHandle;

pub const RENDER_DISTANCE: u32 = 32;

#[derive(Clone)]
struct WorldCell {
    root_brick: Brick,
    bricks: Vec<Brick>,
}

impl WorldCell {
    pub fn new() -> WorldCell {
        return WorldCell {
            root_brick: Brick::new_empty(),
            bricks: Vec::new(),
        };
    }
}

pub struct WorldMap {
    map_chunked: HashMap<IVec3, WorldCell>,
    map: HashMap<IVec3, HashMap<IVec3, u32>>,
    map_bricked: HashMap<IVec3, WorldCell>,
}

impl WorldMap {
    pub fn new() -> WorldMap {
        return WorldMap {
            map_chunked: HashMap::new(),
            map: HashMap::new(),
            map_bricked: HashMap::new(),
        };
    }

    pub fn add_model_map_sparse(
        &mut self,
        pos: IVec3,
        model: HashMap<IVec3, u32>,
        model_size: UVec3,
        scale: u32,
    ) {
        println!("building model");
        let model_bricks_span = (model_size / UVec3::splat(scale)) + 1;
        let model_bricks_num = model_bricks_span.x * model_bricks_span.y * model_bricks_span.z;
        let cells: Vec<(WorldCell, IVec3)> = (0..model_bricks_num)
            .into_par_iter()
            .map(|i| {
                let index_offset = IVec3::new(
                    (i % model_bricks_span.x) as i32,
                    ((i / model_bricks_span.x) % model_bricks_span.y) as i32,
                    ((i / (model_bricks_span.y * model_bricks_span.x)) % model_bricks_span.z)
                        as i32,
                );
                let mut child_bricks = Vec::new();
                let (root_brick, _, z) = build_bricks(
                    IVec3::ZERO + (index_offset * scale as i32),
                    &mut child_bricks,
                    scale,
                    &model,
                );
                return (
                    WorldCell {
                        root_brick,
                        bricks: child_bricks,
                    },
                    pos + index_offset,
                );
            })
            .collect();
        for (cell, pos) in cells.iter() {
            self.map_bricked.insert(*pos, cell.clone());
        }
        // self.build_chunk(pos / 4);
    }

    pub fn add_model_map_flat(&mut self, pos: IVec3, model: &[u32], model_size: i32) {
        let mut cell: HashMap<IVec3, u32> = self.map.get(&pos).cloned().unwrap_or(HashMap::new());
        for (i, voxel) in model.iter().enumerate() {
            let inner_pos = IVec3::new(
                i as i32 % model_size,
                (i as i32 / model_size) % model_size,
                (i as i32 / (model_size * model_size)) % model_size,
            );
            if *voxel > 0 {
                cell.insert(inner_pos, *voxel);
            }
        }
        let mut child_bricks: Vec<Brick> = Vec::new();
        let (root_brick, _, _) = build_bricks(IVec3::ZERO, &mut child_bricks, 16, &cell);
        self.map_bricked.insert(
            pos,
            WorldCell {
                root_brick,
                bricks: child_bricks,
            },
        );
        self.map.insert(pos, cell);
        // self.build_chunk(pos / 4);
    }

    pub fn build_chunk(&mut self, chunk_pos: IVec3) {
        let mut bricks: Vec<Brick> = Vec::new();
        let root_brick = build_bricks_chunked(chunk_pos, &mut bricks, 64, &self.map);
        self.map_chunked
            .insert(chunk_pos, WorldCell { root_brick, bricks });
    }

    pub fn build_buffers_chunked(self, pos: IVec3) -> (Vec<u32>, Vec<Brick>) {
        let mut map: Vec<u32> = Vec::new();
        let mut brick_buffer: Vec<Brick> = Vec::new();
        brick_buffer.push(Brick::new_empty());

        let side_len = RENDER_DISTANCE as i32;
        let size = side_len;

        for i in 0..size * size * size {
            let offset = IVec3::new(i % size, (i / size) % size, i / (size * size) % size);
            let chunk_pos = pos + offset;
            if let Some(chunk) = self.map_chunked.get(&chunk_pos) {
                map.push(brick_buffer.len() as u32);
                brick_buffer.push(chunk.root_brick);
                brick_buffer.extend_from_slice(&chunk.bricks);
            } else {
                map.push(0);
            }
        }
        return (map, brick_buffer);
    }

    pub fn build_buffers(self, pos: IVec3) -> (Vec<u32>, Vec<Brick>) {
        let mut map: Vec<u32> = Vec::new();
        let mut brick_buffer: Vec<Brick> = Vec::new();
        brick_buffer.push(Brick::new_empty());

        let side_len = RENDER_DISTANCE as i32;
        let size = side_len;

        for i in 0..size * size * size {
            let offset = IVec3::new(i % size, (i / size) % size, i / (size * size) % size);
            let brick_pos = pos + offset;
            if let Some(brick) = self.map_bricked.get(&brick_pos) {
                map.push(brick_buffer.len() as u32);
                brick_buffer.push(brick.root_brick);
                brick_buffer.extend_from_slice(&brick.bricks);
            } else {
                map.push(0);
            }
        }
        return (map, brick_buffer);
    }
}
