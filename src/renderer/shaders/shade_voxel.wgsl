// include raymarch.wgsl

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
@group(2) @binding(0)
var output_tex: texture_storage_2d<rgba8unorm, write>;

@group(2)
@binding(3)
var<storage,read_write> hashmap_keys: array<atomic<u32>>;
@group(2)
@binding(4)
var<storage,read_write> hashmap_values: array<u32>;

struct QueuedVoxel {
    pos: vec4<f32>,
    normal: vec4<f32>,
    hash_index: vec4<u32>}

@group(2)
@binding(5)
var<storage,read_write> queue: array<QueuedVoxel>;

@group(2)
@binding(6)
var<storage,read_write> queue_count: u32;

fn shadow_ray(voxel: QueuedVoxel) -> bool {
    let light_dir = normalize(-globals.light_dir.xyz);
    var pos = voxel.pos.xyz + voxel.normal.xyz * 0.5;
    let step_dir = sign(light_dir);
    var side_dist = (step_dir * (floor(pos) - (pos)) + (step_dir * 0.5) + 0.5) * abs(1.0 / light_dir);
    let mask = side_dist.xyz <= min(side_dist.yzx, side_dist.zxy);
    pos += vec3<f32>(mask) * step_dir;
    var shadow_trace = trace_map(
        pos / 16.0,
        light_dir,
        globals.chunk_render_distance
    );
    return shadow_trace.hit;
}

fn get_voxel(pos: vec3<f32>) -> u32 {
    let chunk_pos = floor(pos / 64.0);
    let chunk_idx = u32(chunk_pos.x + chunk_pos.y * globals.chunk_render_distance + chunk_pos.z * globals.chunk_render_distance * globals.chunk_render_distance);
    let chunk_pointer = map[chunk_idx];
    if chunk_pointer == 0 {
        return 0;
    }
    let chunk = chunks[chunk_pointer];
    let brick_one_pos = floor(pos / 16.0) % 4;
    let brick_one_idx = u32(brick_one_pos.x + brick_one_pos.y * 4.0 + brick_one_pos.z * 16);
    let brick_buffer_offset = chunk.offsets[brick_one_idx][0];
    let voxel_buffer_offset = chunk.offsets[brick_one_idx][1];
    let brick = bricks[brick_buffer_offset];
    if brick.occupancy_mask[0] == 0 && brick.occupancy_mask[1] == 0 {
        return 0;
    }
    let brick_two_pos = floor(pos / 4.0) % 4;
    var occupancy = check_occupancy(brick, brick_two_pos);
    if !occupancy.occupied {
        return 0;
    }
    let voxel_pos = floor(pos) % 4;
    let voxel_brick = bricks[brick_buffer_offset + 1 + occupancy.offset];
    let voxel_idx = u32(voxel_pos.x + voxel_pos.y * 4.0 + voxel_pos.z * 16.0);
    return u32((voxel_brick.occupancy_mask[voxel_idx / 32] & (u32(1) << u32(voxel_idx & 31))) != 0);
}

fn voxel_ao(side: vec2<u32>, corner: u32) -> f32 {
    return f32(side.x + side.y + max(corner, side.x * side.y)) / 3.0;
}

fn calc_ao(voxel: QueuedVoxel) -> f32 {
    let p = floor(voxel.pos.xyz) + voxel.normal.xyz;
//    let chunk_p = floor(p / 64.0);
//    let brick_p = 
    let dir1 = voxel.normal.zxy;
    let dir2 = voxel.normal.yzx;
    let sides = vec4<u32>(get_voxel(p + dir1), get_voxel(p + dir2), get_voxel(p - dir1), get_voxel(p - dir2));
    let corners = vec4<u32>(get_voxel(p + dir1 + dir2), get_voxel(p - dir1 + dir2), get_voxel(p - dir1 - dir2), get_voxel(p + dir1 - dir2));
    var ao: vec4<f32>;
    ao.x = voxel_ao(sides.xy, corners.x);
    ao.y = voxel_ao(sides.yz, corners.y);
    ao.z = voxel_ao(sides.zw, corners.z);
    ao.w = voxel_ao(sides.wx, corners.w);
    ao = 1.0 - ao;
    let sum = (ao.x + ao.y + ao.z + ao.w) / 4.0;
    return sum;
}

@compute @workgroup_size(64,1,1)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let idx = id.x;
    if idx >= queue_count {
        return;
    }
    let voxel = queue[idx];
    var shadowed = 0.0;
    let shadow_ray = shadow_ray(voxel);
    if shadow_ray {
        shadowed = 1.0;
    }
    let ao = calc_ao(voxel);
    let val = pack2x16float(vec2<f32>(shadowed, ao));
    hashmap_values[voxel.hash_index.x] = val;
}

