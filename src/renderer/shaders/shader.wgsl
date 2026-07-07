struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Camera {
    origin: vec4<f32>,
    forward: vec4<f32>,
    up: vec4<f32>,
    right: vec4<f32>,
}

@group(0)
@binding(0)
var<uniform> camera: Camera;

struct Globals {
    light_dir: vec4<f32>,
    world_buffer_origin_offset: vec4<f32>,
    aspect_ratio: f32,
    chunk_render_distance: f32,
    padding: vec2<u32>,
}

@group(0)
@binding(1)
var<uniform> globals: Globals;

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

fn step_mask(side_dist: vec3<f32>) -> vec3<bool> {
    let m = side_dist.xyz <= min(side_dist.yzx, side_dist.zxy);
    let mask = vec3<bool>(
        m.x && !m.z,
        m.y && !m.x,
        !(m.x || m.y)
    );
    return mask;
}

struct HitRecord {
    color: vec3<f32>,
    pos: vec3<f32>,
    normal: vec3<f32>,
    hit: bool,
    pallete_index: u32,
    t: f32}

fn calc_intersect(map_pos: vec3<f32>, origin: vec3<f32>, dir: vec3<f32>, step: vec3<f32>) -> vec3<f32> {
    let t_min = ((map_pos - origin) + 0.5 - step * 0.5) * (1.0 / dir);
    let t = max(t_min.x, max(t_min.y, t_min.z)) + 0.0001;
    let intersect = origin + dir * t;
    var u = intersect - map_pos;
    return u;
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

//fn get_cell_idx(pos: vec3<f32>, scale_exp: u32) -> u32 {
//    let cell_pos = ((bitcast<vec3<u32>>(pos)) >> vec3<u32>(scale_exp)) & vec3<u32>(3);
//    let idx = cell_pos.x + cell_pos.y * 4 + cell_pos.z * 16;
//    return idx;
//}

//fn get_floor_scale(pos: vec3<f32>, scale_exp: u32) -> vec3<f32> {
//    let mask = ~0 << scale_exp;
//    return bitcast<vec3<f32>>(bitcast<vec3<u32>>(pos) & vec3<u32>(mask));
//}

//fn get_child_idx(pos: vec3<u32>, scale: u32) -> u32 {
//    var child_idx = (pos >> vec3<u32>(scale)) & vec3<u32>(3);
//    return child_idx.x + child_idx.y * 4 + child_idx.z * 16;
//}
//
//fn get_child_idxf32(pos: vec3<f32>, scale: u32) -> u32 {
//    let child_idx = (bitcast<vec3<u32>>(pos) >> vec3<u32>(scale)) & vec3<u32>(3);
//    return child_idx.x + child_idx.y * 4 + child_idx.z * 16;
//}

fn get_occupancy_from_mask(idx: u32, mask: array<u32, 2>) -> bool {
    let offset = idx / 32;
    let bit_pos = idx & 31;
    let value = (mask[offset] & (u32(1) << u32(bit_pos))) != 0;
    return value;
}

fn get_child_buffer_offset(idx: u32, mask: array<u32,2>) -> u32 {
    let offset = idx / 32;
    let bit_pos = idx & 31;
    let pop = countOneBits(mask[offset] & ((1u << bit_pos) - 1)) + countOneBits(mask[0] * offset);
    return pop;
}

fn intersect_exit(origin: vec3<f32>, cell_min: vec3<f32>, dir: vec3<f32>, inv_dir: vec3<f32>, cell_size: vec3<f32>) -> f32 {
    // if 0.0 < dir then 1.0 else 0.0
    let side_pos = cell_min + step(vec3<f32>(0.0), dir) * cell_size;
    let t = (side_pos - origin) * inv_dir;
    let tmax = min(t.x, min(t.y, t.z)) + 0.001;
    return tmax;
}

fn trace_brick_ray_trace(brick_hit_point: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32) -> HitRecord {
    let origin = clamp(brick_hit_point * 16.0, vec3<f32>(0.0000), vec3<f32>(15.9999));
    var pos = origin;
    var map_pos = floor(pos);
    var scale = 4.0;
    var hit_record: HitRecord;
    var brick = initial_brick;
    let inv_dir = 1.0 / dir;

    for (var i: i32 = 0; i < 128; i++) {
        scale = 4.0;
        if any(pos > vec3<f32>(15.9999)) || any(pos < vec3<f32>(0.0)) {
            break;
        }
        let brick_pos = vec3<u32>(map_pos % 4);
        let brick_idx = brick_pos.x + brick_pos.y * 4 + brick_pos.z * 16;
        let is_brick_occupied = get_occupancy_from_mask(brick_idx, brick.occupancy_mask);
        if is_brick_occupied {
            //     let child_buffer_offset = get_child_buffer_offset(brick_idx, brick.occupancy_mask);
            //     let voxel_brick = bricks[brick_buffer_offset + brick.child_offset + child_buffer_offset];
            //     let voxel_pos = map_pos & vec3<u32>(3u);
            //     let voxel_idx = voxel_pos.x + voxel_pos.y * 4 + voxel_pos.z * 16;
            //     let is_occupied = get_occupancy_from_mask(voxel_idx, voxel_brick.occupancy_mask);
            //     if is_occupied > 0 {
            hit_record.color += vec3<f32>(f32(brick_idx) / 4.0, 0.0, 0.0);
            hit_record.hit = true;
            return hit_record;
            //    }
            scale = 1.0;
        }
        let cell_size = vec3<f32>(scale);
        let side_pos = vec3<f32>(map_pos) + step(vec3<f32>(0.0), dir) * cell_size;
        let t = ((side_pos - origin) * inv_dir);
        let tmax = min(t.x, min(t.y, t.z)) + 0.001;
        //clamp to neighbour
        //let neighbour_min = select(
        //    pos,
        //    pos + sign(dir) * cell_size,
        //    t == vec3<f32>(tmax)
        //);
        //let neigbour_max = floor(neighbour_min) + cell_size;
        //pos = clamp(origin + tmax * dir, neighbour_min, neigbour_max);
        pos = origin + tmax * dir;
        map_pos = floor(pos);
    }
    return hit_record;
}

fn trace_brick_new_dda(initial_origin: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, voxel_buffer_offset: u32) -> HitRecord {
    let origin = clamp(initial_origin * 4.0, vec3<f32>(0.0001), vec3<f32>(3.9999));
    var map_pos = vec3<f32>(floor(origin));
    var hit_record: HitRecord;
    var brick = initial_brick;
    var mask = vec3<f32>(0.0);
    var dda = init_dda(origin, floor(origin), dir);
    let step_dir = sign(dir);
    var t = 0.0;

    for (var i: i32 = 0; i < 64; i++) {
        if any(map_pos > vec3<f32>(3.9999)) || any(map_pos < vec3<f32>(0.0)) {
            break;
        }
        let brick_idx = u32(map_pos.x + map_pos.y * 4.0 + map_pos.z * 16.0);
        if get_occupancy_from_mask(brick_idx, brick.occupancy_mask) {
            let voxel_brick_offset = get_child_buffer_offset(brick_idx, brick.occupancy_mask);
            let voxel_brick = bricks[brick_buffer_offset + brick.child_offset + voxel_brick_offset];
            var intersect = calc_intersect(map_pos, origin, dir, step_dir) * 4.0;
            let t_min = ((map_pos - origin) + 0.5 - step_dir * 0.5) * (1.0 / dir);
            t = max(t_min.x, max(t_min.y, t_min.z));
            if all(map_pos == floor(origin)) {
                intersect = (origin - map_pos) * 4.0;
            }
            var voxel_map_pos = vec3<f32>(floor(intersect));
            var dda_voxel = init_dda(intersect, voxel_map_pos, dir);
            for (var j: i32 = 0; j < 16; j++) {
                if any(voxel_map_pos < vec3<f32>(0.0)) || any(voxel_map_pos > vec3<f32>(3.9999)) {
                    break;
                }
                let voxel_idx = u32(voxel_map_pos.x + voxel_map_pos.y * 4 + voxel_map_pos.z * 16);
                if get_occupancy_from_mask(voxel_idx, voxel_brick.occupancy_mask) {
                    let t_min = ((voxel_map_pos - intersect) + 0.5 - step_dir * 0.5) * (1.0 / dir);
                    t += (max(t_min.x, max(t_min.y, t_min.z))) / 4.0;
                    let idx_in_buffer = get_child_buffer_offset(voxel_idx, voxel_brick.occupancy_mask);
                    let voxel = voxels[voxel_buffer_offset + voxel_brick.child_offset + idx_in_buffer];
                    hit_record.color = vec3<f32>(1.0, 1.0, 1.0);
                    hit_record.hit = true;
                    hit_record.normal = -step_dir * mask;
                    hit_record.pallete_index = voxel[0];
                    hit_record.pos += (voxel_map_pos / 16.0 + map_pos / 4.0);
                    hit_record.t = max(t, 0.0);
                    return hit_record;
                }
                mask = vec3<f32>(step_mask(dda_voxel.side_dist));
                dda_voxel.side_dist += mask * dda_voxel.delta_dist;
                voxel_map_pos += mask * step_dir;
            }
        }
        mask = vec3<f32>(step_mask(dda.side_dist));
        dda.side_dist += mask * dda.delta_dist;
        map_pos += mask * step_dir;
    }
    return hit_record;
}

struct DDAState {
    origin: vec3<f32>,
    map_pos: vec3<f32>,
    side_dist: vec3<f32>,
    brick: Brick}

fn trace_map(origin: vec3<f32>, dir: vec3<f32>) -> HitRecord {
    let map_size = globals.chunk_render_distance;
    //   var pos = origin;
    var map_pos = floor(origin);
    var dda = init_dda(origin, map_pos, dir);
    //    let inv_dir = 1.0 / dir;
    var mask = vec3<bool>(false);
    var hit_record: HitRecord;
    let step_dir = sign(dir);

    for (var i: i32 = 0; i < 64; i++) {
        if any(map_pos >= vec3<f32>(map_size)) || any(map_pos < vec3<f32>(0.0)) {
            break;
        }
        //let brick_pos = map_pos - globals.world_buffer_origin_offset.xyz;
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
            var intersect = calc_intersect(map_pos, origin, dir, step_dir);
            if all(map_pos == floor(origin)) {
                intersect = origin - map_pos;
            }
            hit_record = trace_brick_new_dda(intersect, dir, brick, brick_buffer_offset + 1, voxel_buffer_offset);
            let t_min = ((map_pos - origin) + 0.5 - step_dir * 0.5) * (1.0 / dir);
            var t = max(t_min.x, max(t_min.y, t_min.z));
            if hit_record.hit {
                if all(hit_record.normal == vec3<f32>(0.0)) {
                    hit_record.normal = -step_dir * vec3<f32>(mask);
                }
                hit_record.pos += map_pos;
                hit_record.t = max(t, 0.0) + hit_record.t / 4.0;
                return hit_record;
            }
        }
        mask = step_mask(dda.side_dist);
        dda.side_dist += vec3<f32>(mask) * dda.delta_dist;
        map_pos += vec3<f32>(mask) * step_dir;
        //let tmax = intersect_exit(origin, map_pos, dir, inv_dir, vec3<f32>(1.0));
        //pos = origin + dir * tmax;
        //map_pos = floor(pos);
    }
    return hit_record;
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // fullscreen triangle 
    let pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    out.position = vec4<f32>(pos[vertex_index], 0.0, 1.0);

    // convert clip-space → UV
    out.uv = out.position.xy * 0.5 + vec2<f32>(0.5);
    return out;
}

@fragment
fn fs_main(v_in: VertexOutput) -> @location(0) vec4<f32> {
    var screen_pos = (v_in.uv * 2.0 - 1.0);
    screen_pos.x *= globals.aspect_ratio;
    let dir = normalize(camera.forward + camera.up * screen_pos.y + camera.right * screen_pos.x);
    let ray_origin = (camera.origin - globals.world_buffer_origin_offset).xyz;
    //let ray_origin = globals.origin.xyz;
    var hit = trace_map(ray_origin, dir.xyz);
    let pallete_entry = pallete[hit.pallete_index];
    hit.color = vec3<f32>(f32(pallete_entry.color[0]), f32(pallete_entry.color[1]), f32(pallete_entry.color[2])) / 255.0;
    let to_light = normalize(-globals.light_dir.xyz);
    let diffuse = max(dot(hit.normal, to_light), 0.0) * 0.5;
    let light_dir = normalize(-globals.light_dir.xyz);
    let hit_point = (ray_origin + dir.xyz * hit.t) + light_dir * 0.001;
    var shadow_trace = trace_map(hit_point, light_dir);
    var ambient = hit.color * 0.2;
    let color = ambient + (1.0 - shadow_trace.color) * diffuse * hit.color;
    let map_size = globals.chunk_render_distance;
    let map_hit_point = floor(hit_point);
    let light_cell_idx = u32(map_hit_point.x + map_hit_point.y * map_size + map_hit_point.z * map_size * map_size);
    let cell_cord = vec3<u32>(fract(hit_point) * 16.0);
    let local_idx = cell_cord.x + cell_cord.y * 16 + cell_cord.z * 64;
    return vec4<f32>(color, 1.0);
}

