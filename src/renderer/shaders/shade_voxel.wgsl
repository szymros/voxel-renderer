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

struct Light {
    pos: vec4<f32>,
    color: vec4<f32>,
    intensity: f32,
}

@group(1) @binding(5)
var<storage, read> lights: array<Light>;

@group(2)
@binding(2)
var<storage,read_write> hashmap_values: array<vec4<f32>>;

struct QueuedVoxel {
    pos: vec4<f32>,
    normal: vec4<f32>,
    hash_index: vec4<u32>}

@group(2)
@binding(3)
var<storage,read_write> queue: array<QueuedVoxel>;

struct GbufferParams{
    hashmap_size: u32,
    queue_count: u32
}

@group(2)
@binding(4)
var<storage, read_write> gbuffer_params: GbufferParams;

fn one_dda_step(pos: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let step_dir = sign(dir);
    var side_dist = (step_dir * (floor(pos) - (pos)) + (step_dir * 0.5) + 0.5) * abs(1.0 / dir);
    let mask = side_dist.xyz <= min(side_dist.yzx, side_dist.zxy);
    return floor(pos) + vec3<f32>(mask) * step_dir;
}

fn directional_light(voxel: QueuedVoxel) -> vec3<f32> {
    let sunlight = vec3<f32>(1.0, 0.98, 0.92);
    let light_dir = normalize(-globals.light_dir.xyz);
    let d = dot(voxel.normal.xyz, light_dir);
    if d <= 0.0 {
        return vec3<f32>(0.0);
    }
    var pos = voxel.pos.xyz + voxel.normal.xyz * 0.5;
    pos = one_dda_step(pos, light_dir);
    var shadow_trace = trace_map(
        pos / 16.0,
        light_dir,
        globals.chunk_render_distance
    );
    if shadow_trace.hit {
        return vec3<f32>(0.0);
    }
    return vec3<f32>(1.0, 0.98, 0.92);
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
    let voxel_brick = bricks[brick_buffer_offset + 1 + occupancy.offset + brick.child_offset];
    let voxel_idx = u32(voxel_pos.x + voxel_pos.y * 4.0 + voxel_pos.z * 16.0);
    return u32((voxel_brick.occupancy_mask[voxel_idx / 32] & (u32(1) << u32(voxel_idx & 31))) != 0);
}

fn voxel_ao(side: vec2<u32>, corner: u32) -> f32 {
    return f32(side.x + side.y + max(corner, side.x * side.y)) / 3.0;
}

fn calc_ao(voxel: QueuedVoxel) -> f32 {
    let p = floor(voxel.pos.xyz) + voxel.normal.xyz;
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

fn point_light(voxel: QueuedVoxel) -> vec3<f32> {
    let num_lights = u32(lights[0].pos.x);
    var radiance = vec3<f32>(0.0);
    let pos = voxel.pos.xyz + voxel.normal.xyz * 0.5 + 0.5;
    for (var i = 1u; i < num_lights + 1; i++) {
        let light = lights[i];
        let light_pos = light.pos.xyz - globals.world_buffer_origin_offset.xyz;
        let to_light = (light_pos - pos / 16.0);
        let light_dir = normalize(to_light);
        let d = dot(voxel.normal.xyz, light_dir.xyz);
        if d <= 0.0 {
            continue;
        }
        let dist = length(to_light);
        let offset_pos = one_dda_step(pos, light_dir);
        var hit = trace_map(
            offset_pos / 16.0 + 0.0001,
            light_dir + 0.0001,
            globals.chunk_render_distance
        );
        if !(hit.hit && hit.t < dist) {
            let attenuation = 1.0 / (1.0 + 0.09 * dist + 0.032 * (dist * dist));
            radiance += light.color.xyz * light.intensity * attenuation * d;
        };
    }
    return radiance;
}

@compute @workgroup_size(64,1,1)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let idx = id.x;
    if idx >= gbuffer_params.queue_count {
        return;
    }
    let voxel = queue[idx];
    let sun = directional_light(voxel);
    let radiance = point_light(voxel);
    var ao = calc_ao(voxel);
    let ao_strength = 0.5;
    let ambient_strength = 0.2;
    ao = mix(1.0, ao, ao_strength);
    let albedo = hashmap_values[voxel.hash_index.x];
    let color = albedo.xyz * (ambient_strength * ao + radiance + sun);
    let hdr = color / (color + vec3<f32>(1.0));
    hashmap_values[voxel.hash_index.x] = vec4<f32>(hdr, 1.0);
}

