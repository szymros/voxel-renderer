@group(1)
@binding(0)
var<storage,read> map: array<u32>;

struct Brick {
    occupancy_mask: array<u32,2>,
    child_offset: u32,
    is_leaf: u32,
}

@group(1)
@binding(1)
var<storage,read> bricks: array<Brick>;

@group(1)
@binding(2)
var<storage,read> voxels: array<u32>;

struct HitRecord {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hit: bool,
    palette_index: u32,
    t: f32}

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

fn trace_map(origin: vec3<f32>, dir: vec3<f32>, chunk_map_size: i32) -> HitRecord {
    let max_dist = chunk_map_size * 4;
    var pos = origin;
    let step_dir = sign(dir);
    let inv_dir = 1.0 / dir;
    var hit_record: HitRecord;
    var t = 0.0;
    for (var i: i32 = 0; i < 64; i++) {
        if any(pos >= vec3<f32>(f32(max_dist))) || any(pos < vec3<f32>(0)) {
            break;
        }
        let map_pos = vec3<i32>(floor(pos / 4));
        let chunk_idx = u32(map_pos.x + map_pos.y * chunk_map_size + map_pos.z * chunk_map_size * chunk_map_size);
        let chunk_pointer = map[chunk_idx];
        let bbox_min = floor(pos / 4) * 4;
        if chunk_pointer != 0xFFFFFFFF {
            let brick = bricks[chunk_pointer];
            let h = trace_bricks(pos - bbox_min, dir, brick, inv_dir);
            if h.hit {
                return h;
            }
        }
        let side_pos = bbox_min + step(vec3<f32>(0.0), dir) * 4.0;
        let t = (side_pos - origin) * inv_dir;
        let tmax = min(t.x, min(t.y, t.z));
        let neighbour_min = select(bbox_min, bbox_min + step_dir * 4.0, vec3<f32>(tmax) == t);
        let neighbour_max = neighbour_min + 3.9999;
        pos = clamp(origin + dir * tmax, neighbour_min, neighbour_max);
    }
    return hit_record;
}

fn trace_bricks(initial_origin: vec3<f32>, dir: vec3<f32>, root: Brick, inv_dir: vec3<f32>) -> HitRecord {
    let origin = clamp(initial_origin * 16.0, vec3<f32>(0.0001), vec3<f32>(63.9999));
    var pos = vec3<i32>(origin);
    var brick = root;
    var scale = 4u;
    var size = 1i << scale;
    var stack: array<Brick,4>;
    var hit_record: HitRecord;
    var last_mask: vec3<bool>;
    var t = 0.0;
    let step_dir = vec3<i32>(sign(dir));
    for (var i: i32 = 0; i < 64; i++) {
        if any(pos > vec3<i32>(63)) || any(pos < vec3<i32>(0)) {
            break;
        }
        var child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
        var child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);

        var occupancy = check_occupancy(brick, child_idx);
        while brick.is_leaf != 1 && occupancy.occupied {
            stack[scale - 1] = brick;
            brick = bricks[occupancy.offset + brick.child_offset];
            scale -= 2;
            size = 1i << scale;
            var child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
            child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);
            occupancy = check_occupancy(brick, child_idx);
        }
        if brick.is_leaf == 1 && occupancy.occupied {
            let voxel = voxels[brick.child_offset + occupancy.offset];
            hit_record.hit = true;
            hit_record.normal = vec3<f32>(last_mask);
            hit_record.palette_index = voxel;
            hit_record.pos = pos;
            hit_record.t = max(0.0, t);
            break;
        }

        let bbox_min = vec3<i32>(~0 << scale) & pos;
        let side_pos = vec3<f32>(bbox_min + select(vec3<i32>(0), vec3<i32>(1), vec3<i32>(0) < step_dir) * size);
        let t_exit = (side_pos - origin) * inv_dir;
        t = min(t_exit.x, min(t_exit.y, t_exit.z));
        last_mask = vec3<f32>(t) == t_exit;
        let neighbour_min = vec3<f32>(select(bbox_min, bbox_min + step_dir * size, last_mask));
        let neighbour_max = neighbour_min + f32(size) - 0.0001;
        pos = vec3<i32>(clamp(origin + dir * t, neighbour_min, neighbour_max));
        let p = pos ^ bbox_min;
        let diff = u32(firstLeadingBit((p.x | p.y | p.z) & 0xD5));
        if diff > scale {
            if diff > 4 {
                break;
            }
            scale = diff;
            size = 1i << scale;
            brick = stack[scale - 1];
        }
    }
    return hit_record;
}

