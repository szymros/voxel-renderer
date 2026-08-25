struct Brick {
    occupancy_mask: array<u32,2>,
    child_offset: u32,
    is_leaf: u32,
}

@group(1)
@binding(0)
var<storage,read> map: array<u32>;

@group(1)
@binding(1)
var<storage,read> bricks: array<Brick>;

@group(1)
@binding(2)
var<storage,read> voxels: array<u32>;

struct Chunk {
    occupancy_mask: array<u32,2>,
    offsets: array<array<u32,2>,64>,
    light_bins_offset: u32,
    light_count: u32,
}

@group(1)
@binding(4)
var<storage,read> chunks: array<Chunk>;

struct HitRecord {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hit: bool,
    palette_index: u32,
    t: f32}

fn calc_t(map_pos: vec3<f32>, origin: vec3<f32>, inv_dir: vec3<f32>, step: vec3<f32>) -> f32 {
    let t_min = ((map_pos - origin) + 0.5 - step * 0.5) * inv_dir;
    let t = max(t_min.x, max(t_min.y, t_min.z)) + 0.0001;
    return t;
}
fn calc_intersect(map_pos: vec3<f32>, origin: vec3<f32>, dir: vec3<f32>, inv_dir: vec3<f32>, step: vec3<f32>) -> vec4<f32> {
    let t = calc_t(map_pos, origin, inv_dir, step);
    var intersect: vec3<f32>;
    if all(map_pos == floor(origin)) {
        intersect = (origin - map_pos);
    } else {
        intersect = (origin + dir * t) - map_pos;
    }
    return vec4<f32>(intersect, t);
}

struct DDAInstance {
    delta_dist: vec3<f32>,
    side_dist: vec3<f32>,
}

fn init_dda(origin: vec3<f32>, map_pos: vec3<f32>, step_dir: vec3<f32>, delta_dist: vec3<f32>) -> DDAInstance {
    let side_dist = (step_dir * (map_pos - origin) + (step_dir * 0.5) + 0.5) * delta_dist;
    return DDAInstance(delta_dist, side_dist);
}

fn step_mask(side_dist: vec3<f32>) -> vec3<bool> {
    let m = side_dist.xyz <= min(side_dist.yzx, side_dist.zxy);
    return m;
}

fn dda_step(dda: ptr<function, DDAInstance>, map_pos: ptr<function, vec3<i32>>, step_dir: vec3<i32>) -> vec3<bool> {
    let mask = step_mask((*dda).side_dist);
    (*dda).side_dist += select(vec3<f32>(0.0), (*dda).delta_dist, mask);
    *map_pos += select(vec3<i32>(0), step_dir, mask);
    return mask;
}

struct Occupancy {
    occupied: bool,
    offset: u32,
}

fn check_occupancy(brick: Brick, idx: u32) -> Occupancy {
    let bit_offset = idx >> 5;
    let bit_pos = idx & 31;
    let occupied = (brick.occupancy_mask[bit_offset] & (u32(1) << u32(bit_pos))) != 0;
    let mask_offset = countOneBits(brick.occupancy_mask[bit_offset] & ((1u << bit_pos) - 1)) + countOneBits(brick.occupancy_mask[0] * bit_offset);
    return Occupancy(occupied, mask_offset);
}

fn trace_brick_dda(initial_origin: vec3<f32>, dir: vec3<f32>, step_dir: vec3<i32>, delta_dist: vec3<f32>, inv_dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, voxel_buffer_offset: u32, octant_idx: u32) -> HitRecord {
    var hit_record: HitRecord;
    let origin = clamp(initial_origin * 4.0, vec3<f32>(0.0001), vec3<f32>(3.9999));
    var map_pos = vec3<i32>(floor(origin));
    var brick = initial_brick;
    var brick_idx = u32(map_pos.x + map_pos.y * 4 + map_pos.z * 16);
    //let lut_mask = OCC_MASKS_LUT[octant_idx + brick_idx];
    //    if (brick.occupancy_mask[0] & lut_mask[0]) == 0 && (brick.occupancy_mask[1] & lut_mask[1]) == 0 {
    //        return hit_record;
    //    }
    let step_dir_f = vec3<f32>(step_dir);
    var dda = init_dda(origin, floor(origin), step_dir_f, delta_dist);
    var t = 0.0;
    var mask = vec3<bool>(false);

    for (var i: i32 = 0; i < 32; i++) {
        if any(map_pos > vec3<i32>(3)) || any(map_pos < vec3<i32>(0)) {
            break;
        }
        let occupancy = check_occupancy(brick, brick_idx);
        if occupancy.occupied {
            let voxel_brick = bricks[brick_buffer_offset + occupancy.offset + brick.child_offset];
            let i = calc_intersect(vec3<f32>(map_pos), origin, dir, inv_dir, step_dir_f);
            let intersect = i.xyz * 4.0;
            t = i.w;
            var voxel_map_pos = vec3<i32>(floor(intersect));
            var voxel_idx = u32(voxel_map_pos.x + voxel_map_pos.y * 4 + voxel_map_pos.z * 16);
            //let lut_mask = OCC_MASKS_LUT[octant_idx + voxel_idx];
            //            if (voxel_brick.occupancy_mask[0]) == 0 && (voxel_brick.occupancy_mask[1]) == 0 {
            //                continue;
            //            }
            var voxel_dda = init_dda(intersect, floor(intersect), step_dir_f, delta_dist);
            for (var j: i32 = 0; j < 32; j++) {
                if any(voxel_map_pos < vec3<i32>(0)) || any(voxel_map_pos > vec3<i32>(3)) {
                    break;
                }
                let voxel_occupancy = check_occupancy(voxel_brick, voxel_idx);
                if voxel_occupancy.occupied {
                    let t_voxel = calc_t(vec3<f32>(voxel_map_pos), intersect, inv_dir, step_dir_f);
                    t += t_voxel / 4.0;
                    let voxel = voxels[voxel_buffer_offset + voxel_occupancy.offset + voxel_brick.child_offset];
                    hit_record.hit = true;
                    hit_record.normal = select(vec3<f32>(0.0), -step_dir_f, mask);
                    hit_record.palette_index = voxel;
                    hit_record.pos += voxel_map_pos + map_pos * 4;
                    hit_record.t = max(t, 0.0);
                    return hit_record;
                }
                mask = dda_step(&voxel_dda, &voxel_map_pos, step_dir);
                voxel_idx = u32(voxel_map_pos.x + voxel_map_pos.y * 4 + voxel_map_pos.z * 16);
            }
        }
        mask = dda_step(&dda, &map_pos, step_dir);
        brick_idx = u32(map_pos.x + map_pos.y * 4 + map_pos.z * 16);
    }
    return hit_record;
}

fn intersect_exit(pos: vec3<f32>, bbox_min: vec3<f32>, dir: vec3<f32>, inv_dir: vec3<f32>, scale: f32) -> f32 {
    // if 0.0 < dir then 1.0 else 0.0
    let side_pos = bbox_min + step(vec3<f32>(0.0), dir) * scale;
    let t = (side_pos - pos) * inv_dir;
    let tmax = min(t.x, min(t.y, t.z)) + 0.0001;
    return tmax;
}

fn trace_map(origin: vec3<f32>, dir: vec3<f32>, chunk_map_size: i32) -> HitRecord {
    let max_dist = chunk_map_size * 4;
    var pos = origin;
    var map_pos = vec3<i32>(floor(origin));
    let inv_dir = 1.0 / dir;
    let delta_dist = abs(inv_dir);
    let step_dir = vec3<i32>(sign(dir));
    let step_dir_f = sign(dir);
    var dda = init_dda(origin, floor(origin), step_dir_f, delta_dist);
    var mask = vec3<bool>(false);
    var hit_record: HitRecord;
    let octatnt_pos = select(vec3<u32>(0), vec3<u32>(1, 2, 4), step_dir >= vec3<i32>(0));
    let octant_idx = (octatnt_pos.x + octatnt_pos.y + octatnt_pos.z) * 64;
    for (var i: i32 = 0; i < 64; i++) {
        if any(map_pos >= vec3<i32>(max_dist)) || any(map_pos < vec3<i32>(0)) {
            break;
        }
        let chunk_pos = map_pos / 4;
        let chunk_idx = u32(chunk_pos.x + chunk_pos.y * chunk_map_size + chunk_pos.z * chunk_map_size * chunk_map_size);
        let chunk_pointer = map[chunk_idx];
        if chunk_pointer == 0 {
            //let v_dir = dir + 0.0001;
            //let inv_vdir = 1.0 / v_dir;
            let t = intersect_exit(origin, vec3<f32>(map_pos), dir, inv_dir, 4.0);
            let p = origin + dir * t;
            pos = p;
            map_pos = vec3<i32>(floor(pos));
            //dda = init_dda(a, map_pos, step_dir, delta_dist);
            //mask = dda_step(&dda, &map_pos, step_dir);
            continue;
        }
        dda = init_dda(pos, vec3<f32>(map_pos), step_dir_f, delta_dist);
        let chunk = chunks[chunk_pointer];
        let brick_pos = map_pos % 4;
        let brick_idx = u32(brick_pos.x + brick_pos.y * 4 + brick_pos.z * 16);
        let brick_buffer_offset = chunk.offsets[brick_idx][0];
        let voxel_buffer_offset = chunk.offsets[brick_idx][1];
        let brick = bricks[brick_buffer_offset];
        if brick.occupancy_mask[0] != 0 || brick.occupancy_mask[1] != 0 {
            var i = calc_intersect(vec3<f32>(map_pos), origin, dir, inv_dir, step_dir_f);
            let intersect = i.xyz;
            var t = i.w;
            hit_record = trace_brick_dda(intersect, dir, step_dir, delta_dist, inv_dir, brick, brick_buffer_offset + 1, voxel_buffer_offset, octant_idx);
            if hit_record.hit {
                if all(hit_record.normal == vec3<f32>(0.0)) {
                    hit_record.normal = select(vec3<f32>(0.0), -step_dir_f, mask);
                }
                hit_record.pos += map_pos * 16;
                hit_record.t = max(t, 0.0) + hit_record.t / 4.0;
                return hit_record;
            }
        }
        mask = dda_step(&dda, &map_pos, step_dir);
    }
    return hit_record;
} 
