// include raymarch.wgsl

struct Globals {
    light_dir: vec4<f32>,
    world_buffer_origin_offset: vec4<f32>,
    aspect_ratio: f32,
    chunk_render_distance: i32,
    padding: vec2<u32>,
}

@group(0)
@binding(1)
var<uniform> globals: Globals;

struct Light {
    pos: vec4<f32>,
    color: vec4<f32>,
    intensity: f32,
    radius: f32}

@group(1) @binding(5)
var<storage, read> lights: array<Light>;

@group(1) @binding(6)
var<storage, read> light_bins: array<vec2<u32>>;

@group(1) @binding(7)
var<storage, read> light_indices: array<u32>;

@group(1)
@binding(3)
var<storage,read> palette: array<vec4<f32>>;

struct Material {
    palette_offset: u32,
    ambient: f32,
    diffuse: f32,
    specular: f32,
}

@group(1)
@binding(4)
var<storage,read> materials: array<Material>;

@group(2) @binding(0)
var hashmap_idx: texture_storage_2d<r32uint, read_write>;

@group(2)
@binding(2)
var<storage,read_write> hashmap_values: array<vec4<f32>>;

struct QueuedVoxel {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hash_index: u32,
    palette_index: u32,
}

@group(2)
@binding(3)
var<storage,read_write> queue: array<QueuedVoxel>;

struct GbufferParams {
    hashmap_size: u32,
    queue_count: u32,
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

fn directional_light(face_centre: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let sunlight = vec3<f32>(1.0, 0.98, 0.92);
    let light_dir = normalize(-globals.light_dir.xyz);
    let d = dot(normal, light_dir);
    if d <= 0.0 {
        return vec3<f32>(0.0);
    }
    let offset_pos = one_dda_step(face_centre, light_dir);
    var shadow_trace = trace_map(
        offset_pos / 16.0,
        light_dir,
        globals.chunk_render_distance
    );
    if shadow_trace.hit {
        return vec3<f32>(0.0);
    }
    return vec3<f32>(1.0, 0.98, 0.92);
}

fn point_light(face_centre: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var radiance = vec3<f32>(0.0);
    let bin_pos = vec3<i32>(face_centre) / 128;
    let bin_count = (globals.chunk_render_distance * 64) / 128;
    let bin_idx = bin_pos.x + bin_pos.y * bin_count + bin_pos.z * bin_count * bin_count;
    let bin = light_bins[bin_idx];
    if bin[1] != 0 {
        for (var i = 0u; i < bin[1]; i++) {
            let light_idx = light_indices[i + bin[0]];
            let light = lights[light_idx];
            let light_pos = light.pos.xyz;
            let to_light = ((light_pos) - face_centre / 16.0);
            let light_dir = normalize(to_light);
            let d = dot(normal, light_dir);
            if d <= 0.0 {
                continue;
            }
            let dist = length(to_light) + 1.0 / 16.0;
            if dist > light.radius {
                continue;
            }
            let offset_pos = one_dda_step(face_centre, light_dir);
            let hit = trace_map(
                offset_pos / 16.0,
                light_dir,
                i32(globals.chunk_render_distance)
            );
            let hit_light = all(hit.pos == vec3<i32>(floor(light.pos.xyz * 16.0)));
            if !(hit.hit && hit.t < dist && !hit_light) {
                let dist2 = dist * dist;
                let attenuation = max(min(1.0 - pow((dist / light.radius), 4), 1), 0) / dist2;
                radiance += light.color.xyz * light.intensity * attenuation * d;
            };
        }
    }
    return radiance;
}

fn get_voxel(pos: vec3<i32>) -> u32 {
    let render_distance = u32(globals.chunk_render_distance);
    let pos_u = vec3<u32>(pos);
    let chunk_pos = pos_u / 64;
    let chunk_idx = chunk_pos.x + chunk_pos.y * render_distance + chunk_pos.z * render_distance * render_distance;
    let chunk_pointer = map[chunk_idx];
    if chunk_pointer == 0xFFFFFFFF {
        return 0;
    }
    var brick = bricks[chunk_pointer];
    var scale = 4u;
    var child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
    var child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);
    var occupancy = check_occupancy(brick, child_idx);
    while brick.is_leaf != 1 && occupancy.occupied {
        brick = bricks[occupancy.offset + brick.child_offset];
        scale -= 2;
        child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
        child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);
        occupancy = check_occupancy(brick, child_idx);
    }
    if brick.is_leaf == 1 && occupancy.occupied {
        return 1;
    }
    return 0;
}

fn voxel_ao(side: vec2<u32>, corner: u32) -> f32 {
    return f32(side.x + side.y + max(corner, side.x * side.y)) / 3.0;
}

fn calc_ao(voxel: QueuedVoxel) -> f32 {
    let normal_i = vec3<i32>(voxel.normal.xyz);
    let p = vec3<i32>(voxel.pos.xyz + normal_i);
    let dir1 = normal_i.zxy;
    let dir2 = normal_i.yzx;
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
    if idx >= gbuffer_params.queue_count {
        return;
    }
    let voxel = queue[idx];
    let face_centre = vec3<f32>(voxel.pos) + 0.5 + voxel.normal * 0.5;
    let sun = directional_light(face_centre, voxel.normal);
    let radiance = point_light(face_centre, voxel.normal);
    var ao = calc_ao(voxel);
    let ao_strength = 0.5;
    let ambient_strength = 0.2;
    ao = mix(1.0, ao, ao_strength);
    let material_id = (voxel.palette_index >> 8) & 0xFFFF;
    let pallete_index = voxel.palette_index & 0xFFFF;
    let material = materials[material_id];
    let albedo = palette[material.palette_offset + pallete_index];
    let color = albedo.xyz * (ambient_strength * ao + sun + radiance);
    let hdr = color / (color + vec3<f32>(1.0));
    hashmap_values[voxel.hash_index] = vec4<f32>(hdr.xyz, 1.0);
}

