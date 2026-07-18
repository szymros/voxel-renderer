struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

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

@group(0) @binding(0)
var albedo: texture_2d<f32>;
@group(0) @binding(1)
var normals: texture_2d<f32>;
@group(0) @binding(2)
var hashmap_idx: texture_2d<u32>;

@group(0) @binding(3)
var<storage, read> hashmap_keys: array<u32>;
@group(0) @binding(4)
var<storage, read> hashmap_values: array<u32>;

struct Globals {
    light_dir: vec4<f32>,
    world_buffer_origin_offset: vec4<f32>,
    aspect_ratio: f32,
    chunk_render_distance: f32,
    padding: vec2<u32>,
}

@group(1)
@binding(1)
var<uniform> globals: Globals;

@fragment
fn fs_main(v_in: VertexOutput) -> @location(0) vec4<f32> {
    let dims = textureDimensions(albedo);
    let xy = vec2<u32>(u32(v_in.position.x), dims.y - 1u - u32(v_in.position.y));
    let base_color = textureLoad(albedo, vec2<u32>(xy), 0);
    let normal = textureLoad(normals, vec2<u32>(xy), 0);
    let hashmap_idx = textureLoad(hashmap_idx, vec2<u32>(xy), 0);
    var shadowed = 0.0;
    var ao = 1.0;
    if hashmap_idx.x != 0xFFFFFFFFu {
        let unpacked = unpack2x16float(hashmap_values[hashmap_idx.x]);
        shadowed = unpacked.x;
        ao = unpacked.y;
    }
    let ao_strength = 0.2;
    ao = mix(1.0, ao, ao_strength);
    let to_light = normalize(-globals.light_dir.xyz);
    let ambient = 0.2;
    let diffuse = max(dot(normal.xyz, to_light), 0.0) * 0.5;
    let shadow = 1.0 - shadowed;
    let lightness = ao * (ambient + diffuse * shadow);
    let color = base_color * vec4<f32>(vec3<f32>(lightness), 1.0);
    return vec4<f32>(color);
}
