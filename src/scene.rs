use crate::voxel::{
    brick::{Brick, Voxel, build_bricks},
    world::WorldCell,
};
use std::collections::HashMap;

use glam::{IVec3, UVec3, Vec3};
use noise::{
    core::perlin::{perlin_2d, perlin_3d},
    permutationtable::PermutationTable,
};

use crate::{
    model::{PaletteEntry, load_dot_vox_model},
    voxel::{shapes, world::WorldMap},
};
use rayon::prelude::*;

pub fn create_scene(world_map: &mut WorldMap, origin: Vec3, dir: Vec3) -> Vec<PaletteEntry> {
    let dir = dir.normalize();
    let sphere = shapes::sphere(IVec3::new(7, 7, 7), 7, 1);
    // let (sponza_model, pallete) = load_dot_vox_model("sponza.vox", 16);
    //println!("sponza size {:?}", sponza_model.size_3d);
    let (model, palette) = load_dot_vox_model("teapot.vox", 16);
    // world_map.add_model_map_flat(IVec3::new(1, 1, 1), &sphere, 16);
    world_map.add_model_map_flat(IVec3::new(-1, 1, 1), &sphere, 16);
    world_map.add_model_map_flat(IVec3::new(-4, 4, 4), &sphere, 16);
    world_map.add_model_map_flat(IVec3::new(-3, 4, 4), &sphere, 16);
    world_map.add_model_map_sparse(IVec3::new(2, 2, 2), model.voxels);
    //world_map.add_model_map_sparse(IVec3::new(2, 2, 2), sponza_model.voxels);
    world_map.add_model_map_flat(IVec3::new(0, 0, 0), &sphere, 16);
    world_map.add_model_map_flat(IVec3::new(1, -4, 0), &sphere, 16);
    world_map.add_model_map_flat(IVec3::new(1, -3, 0), &sphere, 16);
    for x in 0..16 {
        for z in 0..16 {
            let noise_brick = noise_map(0, Vec3::new(x as f32, 0.0, z as f32));
            world_map.add_model_map_sparse(IVec3::new(-7 + x, -4, -7 + z), noise_brick);
        }
    }
    // if let Some(pos) = hit_pos {
    //     world_map.map.insert(pos, 6);
    //     let brick_pos = pos / 16;
    //     let mut bricks: Vec<Brick> = Vec::new();
    //     let mut voxels: Vec<Voxel> = Vec::new();
    //
    //     let root_brick = build_bricks(brick_pos, &mut bricks, &mut voxels, 4, &world_map.map);
    //     world_map.map_bricked.insert(
    //         brick_pos,
    //         WorldCell {
    //             root_brick,
    //             bricks,
    //             voxels,
    //         },
    //     );
    // }
    // let noise_bricks = (0..16 * 16 * 16)
    //     .into_par_iter()
    //     .map(|i| {
    //         let offset = Vec3::new(
    //             (i % 16) as f32,
    //             ((i / 16) % 16) as f32,
    //             ((i / 64) % 16) as f32,
    //         );
    //         let pos = IVec3::new(
    //             -8 + offset.x as i32,
    //             -2 + offset.y as i32,
    //             -8 + offset.z as i32,
    //         );
    //         (pos, noise_map3d(0, offset))
    //     })
    //     .collect::<Vec<(IVec3, HashMap<IVec3, u32>)>>();
    // for (pos, noise_brick) in noise_bricks.iter() {
    //     world_map.add_model_map_sparse_paraller(*pos, noise_brick.clone());
    // }
    return palette;
}

pub fn noise_map(seed: u32, offset: Vec3) -> HashMap<IVec3, u32> {
    let mut map: HashMap<IVec3, u32> = HashMap::new();
    let hasher = PermutationTable::new(seed);
    for x in 0..16 {
        for z in 0..16 {
            map.insert(IVec3::new(x, 0, z), 1);
            let height = (perlin_2d(
                [
                    x as f64 / 16.0 + offset.x as f64,
                    z as f64 / 16.0 + offset.z as f64,
                ]
                .into(),
                &hasher,
            ) * 16.0) as i32;
            for i in 0..=height {
                map.insert(IVec3::new(x, i, z), 1);
            }
        }
    }
    return map;
}

pub fn noise_map3d(seed: u32, offset: Vec3) -> HashMap<IVec3, u32> {
    let mut map: HashMap<IVec3, u32> = HashMap::new();
    let mut m: Vec<(IVec3, u32)> = Vec::new();
    let hasher = PermutationTable::new(seed);
    for x in 0..16 {
        for y in 0..16 {
            for z in 0..16 {
                let height = perlin_3d(
                    [
                        x as f64 / 16.0 + offset.x as f64,
                        y as f64 / 16.0 + offset.y as f64,
                        z as f64 / 16.0 + offset.z as f64,
                    ]
                    .into(),
                    &hasher,
                );
                if height > 0.3 {
                    map.insert(IVec3::new(x, y, z), 1);
                    // m.push((IVec3::new(x,y,z),1))
                }
            }
        }
    }
    return map;
}
