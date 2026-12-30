// include raymarch.wgsl
// include direct_light.wgsl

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

@group(2)
@binding(2)
var<storage,read_write> hashmap_values: array<u32>;

struct QueuedVoxel {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hash_index: u32,
    palette_index: u32,
    radiance: vec4<f32>,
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

@compute @workgroup_size(64,1,1)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let idx = id.x;
    if idx >= gbuffer_params.queue_count {
        return;
    }
    var voxel = queue[idx];
    let face_centre = vec3<f32>(voxel.pos) + 0.5 + voxel.normal * 0.5;
    let sun = directional_light(face_centre, voxel.normal);
    let radiance = point_light(face_centre, voxel.normal);
    //    var ao = calc_ao(voxel);
    //    let ao_strength = 0.5;
    //    let ambient_strength = 0.2;
    //    ao = mix(1.0, ao, ao_strength);
    let material_id = (voxel.palette_index >> 8) & 0xFFFF;
    let pallete_index = voxel.palette_index & 0xFFFF;
    let material = materials[material_id];
    let albedo = palette[material.palette_offset + pallete_index];
    //    let color = albedo.xyz * (ambient_strength * ao + sun + radiance);
    //   let hdr = color / (color + vec3<f32>(1.0));
    voxel.radiance = vec4<f32>(sun + radiance, bitcast<f32>(material.palette_offset + pallete_index));
    //hashmap_values[voxel.hash_index] = vec4<f32>(sun + radiance, bitcast<f32>(material.palette_offset + pallete_index));
    queue[idx] = voxel;
    hashmap_values[voxel.hash_index] = idx;
}

