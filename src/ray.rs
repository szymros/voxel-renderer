use std::collections::HashMap;

use glam::{IVec3, Vec3};

pub fn dda(origin: Vec3, dir: Vec3, map: &mut HashMap<IVec3, u32>) -> Option<IVec3> {
    let mut map_pos = origin.floor();
    let step: Vec3 = dir.signum();
    let dir = dir + 0.0001;
    let delta_dist = (1.0 / dir).abs();
    let mut side_dist = (step * (map_pos - origin) + (step * 0.5) + 0.5) * delta_dist;
    for _ in 0..256 {
        //sample
        map.insert(map_pos.as_ivec3(), 5);
        // if let Some(_) = map.get(&map_pos.as_ivec3()) {
        //     return Some(map_pos.as_ivec3());
        // }
        let mut mask = Vec3::ZERO;
        mask[side_dist.min_position()] = 1.0;
        side_dist += mask * delta_dist;
        map_pos += mask * step;
    }
    return None;
}
