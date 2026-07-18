struct Brick {
    occupancy_mask: array<u32,2>,
    child_offset: u32,
    is_leaf: u32,
}

@group(1)
@binding(0)
var<storage,read> map: array<array<u32,2>>;

@group(1)
@binding(1)
var<storage,read> bricks: array<Brick>;

@group(1)
@binding(2)
var<storage,read> voxels: array<array<u32,2>>;

struct PalleteEntry {
    color: array<u32,3>,
    tex_coords: array<u32,2>};

@group(1)
@binding(3)
var<storage,read> pallete: array<PalleteEntry>;

struct HitRecord {
    color: vec3<f32>,
    pos: vec3<f32>,
    normal: vec3<f32>,
    hit: bool,
    pallete_index: u32,
    t: f32}

fn calc_t(map_pos: vec3<f32>, origin: vec3<f32>, dir: vec3<f32>, inv_dir: vec3<f32>, step: vec3<f32>) -> f32 {
    let t_min = ((map_pos - origin) + 0.5 - step * 0.5) * inv_dir;
    let t = max(t_min.x, max(t_min.y, t_min.z)) + 0.0001;
    return t;
}
fn calc_intersect(map_pos: vec3<f32>, origin: vec3<f32>, dir: vec3<f32>, inv_dir: vec3<f32>, step: vec3<f32>) -> vec4<f32> {
    let t = calc_t(map_pos, origin, dir, inv_dir, step);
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

fn init_dda(origin: vec3<f32>, map_pos: vec3<f32>, dir: vec3<f32>) -> DDAInstance {
    let step = sign(dir);
    let delta_dist = abs(1.0 / dir);
    let side_dist = (step * (map_pos - origin) + (step * 0.5) + 0.5) * delta_dist;
    return DDAInstance(delta_dist, side_dist);
}

fn step_mask(side_dist: vec3<f32>) -> vec3<bool> {
    let m = side_dist.xyz <= min(side_dist.yzx, side_dist.zxy);
    return m;
}

fn dda_step(dda: ptr<function, DDAInstance>, map_pos: ptr<function, vec3<f32>>, step_dir: vec3<f32>) -> vec3<bool> {
    let mask = step_mask((*dda).side_dist);
    (*dda).side_dist += vec3<f32>(mask) * (*dda).delta_dist;
    *map_pos += vec3<f32>(mask) * step_dir;
    return mask;
}

struct Occupancy {
    occupied: bool,
    offset: u32,
}

fn check_occupancy(brick: Brick, map_pos: vec3<f32>) -> Occupancy {
    let brick_idx = u32(map_pos.x + map_pos.y * 4.0 + map_pos.z * 16.0);
    var mask_offset = 0u;
    let bit_offset = brick_idx / 32;
    let bit_pos = brick_idx & 31;
    let occupied = (brick.occupancy_mask[bit_offset] & (u32(1) << u32(bit_pos))) != 0;
    if occupied {
        mask_offset = countOneBits(brick.occupancy_mask[bit_offset] & ((1u << bit_pos) - 1)) + countOneBits(brick.occupancy_mask[0] * bit_offset);
    }
    return Occupancy(occupied, mask_offset);
}

fn trace_brick_dda(initial_origin: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, voxel_buffer_offset: u32) -> HitRecord {
    let inv_dir = 1.0 / dir;
    let origin = clamp(initial_origin * 4.0, vec3<f32>(0.0001), vec3<f32>(3.9999));
    var map_pos = floor(origin);
    var hit_record: HitRecord;
    var brick = initial_brick;
    var mask = vec3<f32>(0.0);
    var dda = init_dda(origin, map_pos, dir);
    let step_dir = sign(dir);
    var t = 0.0;

    for (var i: i32 = 0; i < 64; i++) {
        if any(map_pos > vec3<f32>(3.9999)) || any(map_pos < vec3<f32>(0.0)) {
            break;
        }
        let occupancy = check_occupancy(brick, map_pos);
        if occupancy.occupied {
            let voxel_brick = bricks[brick_buffer_offset + occupancy.offset];
            let i = calc_intersect(map_pos, origin, dir, inv_dir, step_dir);
            let intersect = i.xyz * 4.0;
            t = i.w;
            var voxel_map_pos = vec3<f32>(floor(intersect));
            var voxel_dda = init_dda(intersect, voxel_map_pos, dir);
            for (var j: i32 = 0; j < 16; j++) {
                if any(voxel_map_pos < vec3<f32>(0.0)) || any(voxel_map_pos > vec3<f32>(3.9999)) {
                    break;
                }
                let voxel_occupancy = check_occupancy(voxel_brick, voxel_map_pos);
                if voxel_occupancy.occupied {
                    let t_voxel = calc_t(voxel_map_pos, intersect, dir, inv_dir, step_dir);
                    let t_min = ((voxel_map_pos - intersect) + 0.5 - step_dir * 0.5) * inv_dir;
                    t += t_voxel / 4.0;
                    let voxel = voxels[voxel_buffer_offset + voxel_occupancy.offset];
                    hit_record.color = vec3<f32>(1.0, 1.0, 1.0);
                    hit_record.hit = true;
                    hit_record.normal = -step_dir * mask + vec3<f32>(0.0);
                    hit_record.pallete_index = voxel[0];
                    hit_record.pos += voxel_map_pos + map_pos * 4.0;
                    hit_record.t = max(t, 0.0);
                    return hit_record;
                }
                mask = vec3<f32>(dda_step(&voxel_dda, &voxel_map_pos, step_dir));
            }
        }
        mask = vec3<f32>(dda_step(&dda, &map_pos, step_dir));
    }
    return hit_record;
}

fn trace_map(origin: vec3<f32>, dir: vec3<f32>, map_size: f32) -> HitRecord {
    var map_pos = floor(origin);
    var dda = init_dda(origin, map_pos, dir);
    let inv_dir = 1.0 / dir;
    var mask = vec3<f32>(0.0);
    var hit_record: HitRecord;
    let step_dir = sign(dir);

    for (var i: i32 = 0; i < 64; i++) {
        if any(map_pos >= vec3<f32>(map_size)) || any(map_pos < vec3<f32>(0.0)) {
            break;
        }
        let brick_pos = map_pos;
        let brick_idx = u32(
            brick_pos.x +
                        brick_pos.y * map_size +
                        brick_pos.z * map_size * map_size
        );
        let brick_buffer_offset = map[brick_idx][0];
        let voxel_buffer_offset = map[brick_idx][1];
        let brick = bricks[brick_buffer_offset];
        if brick.occupancy_mask[0] != 0 || brick.occupancy_mask[1] != 0 {
            var i = calc_intersect(map_pos, origin, dir, inv_dir, step_dir);
            let intersect = i.xyz;
            var t = i.w;
            hit_record = trace_brick_dda(intersect, dir, brick, brick_buffer_offset + 1, voxel_buffer_offset);
            if hit_record.hit {
                if all(hit_record.normal == vec3<f32>(0.0)) {
                    hit_record.normal = -step_dir * mask;
                }
                hit_record.pos += map_pos * 16.0;
                hit_record.t = max(t, 0.0) + hit_record.t / 4.0;
                return hit_record;
            }
        }
        mask = vec3<f32>(dda_step(&dda, &map_pos, step_dir));
    }
    return hit_record;
}
