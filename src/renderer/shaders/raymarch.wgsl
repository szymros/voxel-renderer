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
    t: f32,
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

fn trace_map(origin: vec3<f32>, dir: vec3<f32>, chunk_map_size: i32) -> HitRecord {
    var hit_record: HitRecord;
    let step_dir = vec3<i32>(sign(dir));
    let inv_dir = 1.0 / dir;
    var chunk_pos = vec3<i32>(floor(origin / 4.0));
    var mask: vec3<bool>;
    var t_entry = 0.0;

    for (var i: i32 = 0; i < 128; i++) {
        if any(chunk_pos < vec3<i32>(0)) || any(chunk_pos >= vec3<i32>(chunk_map_size)) {
            break;
        }
        let chunk_idx = u32(chunk_pos.x + chunk_pos.y * chunk_map_size + chunk_pos.z * chunk_map_size * chunk_map_size);
        let chunk_ptr = map[chunk_idx];
        let chunk_min = vec3<f32>(chunk_pos) * 4.0;
        if chunk_ptr != 0xFFFFFFFFu {
            let local = (origin - chunk_min) + dir * t_entry;
            var h = trace_bricks(clamp(local, vec3<f32>(0.0), vec3<f32>(3.9999)), dir, bricks[chunk_ptr], inv_dir);
            if h.hit {
                if all(hit_record.normal == vec3<f32>(0.0)) {
                    hit_record.normal = select(vec3<f32>(0.0), -vec3<f32>(step_dir), mask);
                }
                h.t = t_entry + h.t / 16.0;
                h.pos += chunk_pos * 64;
                return h;
            }
        }

        let side_pos = (vec3<f32>(chunk_pos) + select(vec3<f32>(0.0), vec3<f32>(1.0), vec3<i32>(0) < step_dir)) * 4.0;
        let t = (side_pos - origin) * inv_dir;
        let mask = t.xyz <= min(t.yzx, t.zxy);
        t_entry = min(t.x, min(t.y, t.z));
        chunk_pos += select(vec3<i32>(0), step_dir, mask);
    }
    return hit_record;
}

fn trace_bricks(initial_origin: vec3<f32>, dir: vec3<f32>, root: Brick, inv_dir: vec3<f32>) -> HitRecord {
    let origin = clamp(initial_origin * 16.0, vec3<f32>(0.0001), vec3<f32>(63.9999));
    var pos = vec3<i32>(origin);
    var brick = root;
    var scale = 4u;
    var stack: array<Brick,4>;
    var hit_record: HitRecord;
    var mask: vec3<bool>;
    var t = 0.0;
    let step_dir = vec3<i32>(sign(dir));
    for (var i: i32 = 0; i < 128; i++) {
        if any(pos > vec3<i32>(63)) || any(pos < vec3<i32>(0)) {
            break;
        }
        var child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
        var child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);

        var occupancy = check_occupancy(brick, child_idx);
        while (brick.is_leaf & 1) != 1 && occupancy.occupied {
            stack[scale - 1] = brick;
            brick = bricks[occupancy.offset + brick.child_offset];
            scale -= 2;
            child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
            child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);
            occupancy = check_occupancy(brick, child_idx);
        }
        //        if (brick.is_leaf & 1) == 1 && ((brick.occupancy_mask[0] > 0) | (brick.occupancy_mask[1] > 0)) {
        //            hit_record.hit = true;
        //            hit_record.normal = -vec3<f32>(mask);
        //            hit_record.normal = select(vec3<f32>(0.0), -vec3<f32>(step_dir), mask);
        //            hit_record.palette_index = brick.is_leaf >> 16;
        //            hit_record.pos = pos;
        //            hit_record.t = max(0.0, t);
        //            break;
        //        }
        if (brick.is_leaf & 1) == 1 && occupancy.occupied {
            let voxel = voxels[brick.child_offset + occupancy.offset];
            hit_record.hit = true;
            hit_record.normal = select(vec3<f32>(0.0), -vec3<f32>(step_dir), mask);
            hit_record.palette_index = voxel;
            hit_record.pos = pos;
            hit_record.t = max(0.0, t);
            break;
        }

        let cell_min = vec3<i32>(~0 << scale) & pos;
        let size = i32(1 << scale);
        let side_pos = vec3<f32>(cell_min + select(vec3<i32>(0), vec3<i32>(size), vec3<i32>(0) < step_dir));
        let t_side = (side_pos - origin) * inv_dir;
        t = min(t_side.x, min(t_side.y, t_side.z));
        mask = vec3<f32>(t) == t_side;
        let neighbour_min = select(cell_min, cell_min + step_dir * size, mask);
        let neighbour_max = neighbour_min + size - 1;
        pos = clamp(vec3<i32>(origin + dir * t), neighbour_min, neighbour_max);

        let diff_pos = pos ^ cell_min;
        let diff_bit = u32(firstLeadingBit((diff_pos.x | diff_pos.y | diff_pos.z) & 0xD5));
        if diff_bit > scale {
            if diff_bit > 4 {
                break;
            }
            scale = diff_bit;
            brick = stack[scale - 1];
        }
    }

    return hit_record;
}

