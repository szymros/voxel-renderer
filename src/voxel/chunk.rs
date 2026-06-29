use crate::voxel::{
    brick::{self, Brick, Voxel, build_bricks},
    chunk,
};
use glam::{IVec3, UVec3};
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use std::collections::{HashMap, HashSet};

pub const RENDER_DISTANCE: u32 = 64;
pub const BRICK_SIZE: u32 = 16;

#[derive(Clone)]
pub struct WorldCell {
    pub root_brick: Brick,
    pub bricks: Vec<Brick>,
    pub voxels: Vec<Voxel>,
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
    pub map: HashMap<IVec3, u32>,
    pub map_bricked: HashMap<IVec3, WorldCell>,
}

impl WorldMap {
    pub fn new() -> WorldMap {
        return WorldMap {
            map: HashMap::new(),
            map_bricked: HashMap::new(),
        };
    }

    // pub fn flood_fill_light(&mut self, light_pos: Vec3, light_color: Vec3, attenuation: f32) {
    //     let brick = self
    //         .map
    //         .get(&light_pos.as_ivec3())
    //         .cloned()
    //         .unwrap_or(HashMap::new());
    //     let brick_local_pos = (light_pos.fract() * 16.0).as_ivec3();
    //     let mut visited: HashSet<IVec3> = HashSet::new();
    //     let mut queue: Vec<(IVec3, u32)> = vec![(brick_local_pos, 8)];
    //     let mut light_map_cell = HashMap::new();
    //
    //     while !queue.is_empty() {
    //         let (pos, light_level) = queue.remove(0);
    //         if brick.get(&pos).is_some() {
    //             visited.insert(pos);
    //             light_map_cell.insert(pos, light_level);
    //             continue;
    //         }
    //         if light_level == 0 {
    //             continue;
    //         }
    //         let sides = vec![
    //             (pos + IVec3::X, light_level - 1),
    //             (pos + IVec3::NEG_X, light_level - 1),
    //             (pos + IVec3::Y, light_level - 1),
    //             (pos + IVec3::NEG_Y, light_level - 1),
    //             (pos + IVec3::NEG_Z, light_level - 1),
    //             (pos + IVec3::Z, light_level - 1),
    //         ];
    //         for (side, light_level) in sides.iter() {
    //             if !visited.contains(side) {
    //                 queue.push((*side, *light_level));
    //             }
    //         }
    //         visited.insert(pos);
    //         light_map_cell.insert(pos, light_level);
    //     }
    // }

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
                },
            );
        }
    }

    pub fn add_model_map_sparse_paraller(&mut self, world_pos: IVec3, model: HashMap<IVec3, u32>) {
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
                    },
                )
            })
            .collect();
        for (pos, cell) in cells.iter() {
            self.map_bricked.insert(*pos, cell.clone());
        }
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

    pub fn build_buffers(self, pos: IVec3) -> (Vec<[u32; 2]>, Vec<Brick>, Vec<Voxel>) {
        let mut map: Vec<[u32; 2]> = Vec::new();
        let mut brick_buffer: Vec<Brick> = Vec::new();
        let mut voxel_buffer: Vec<Voxel> = Vec::new();
        brick_buffer.push(Brick::new_empty());

        let side_len = RENDER_DISTANCE as i32;
        let size = side_len;

        for i in 0..size * size * size {
            let offset = IVec3::new(i % size, (i / size) % size, i / (size * size) % size);
            let brick_pos = pos + offset;
            if let Some(brick) = self.map_bricked.get(&brick_pos) {
                map.push([brick_buffer.len() as u32, voxel_buffer.len() as u32]);
                brick_buffer.push(brick.root_brick);
                brick_buffer.extend_from_slice(&brick.bricks);
                voxel_buffer.extend_from_slice(&brick.voxels);
            } else {
                map.push([0, 0]);
            }
        }
        return (map, brick_buffer, voxel_buffer);
    }
}

#[cfg(test)]
mod test {
    use std::any::type_name;

    use super::*;

    #[test]
    pub fn test_flood_fill() {
        let mut world: HashMap<IVec3, HashMap<IVec3, u32>> = HashMap::new();
        let mut brick: HashMap<IVec3, u32> = HashMap::new();
        let mut v = Vec::new();
        for i in 0..4096 {
            brick.insert(IVec3::new(i % 4, i / 4, i / 16), 255);
            if i < 64 {
                v.push(1);
            }
        }
        // world.insert(IVec3::ZERO, brick.clone());
        // let mut world_map = WorldMap {
        //     map: world,
        //     map_bricked: HashMap::new(),
        //     light_map: HashMap::new(),
        // };
        // world_map.flood_fill_light(Vec3::splat(0.5), Vec3::X, 1.0);
        // let light = world_map.light_map.get(&IVec3::splat(0));
        // println!("light {:?}", light);
    }
}
