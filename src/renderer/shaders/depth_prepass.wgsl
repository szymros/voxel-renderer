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

@group(2) @binding(5)
var depth_texture: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8,8)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let target_size = textureDimensions(depth_texture);
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(target_size);
    var screen_pos = uv * 2.0 - 1.0;
    screen_pos.x *= f32(target_size.x) / f32(target_size.y);
    let dir = normalize(camera.forward + camera.up * screen_pos.y + camera.right * screen_pos.x);
    let ray_origin = (camera.origin - globals.world_buffer_origin_offset).xyz;
    var hit = trace_map(ray_origin, dir.xyz, i32(globals.chunk_render_distance));
    if hit.hit {
        textureStore(depth_texture, vec2<u32>(id.xy), vec4<f32>(hit.t));
    }
}
