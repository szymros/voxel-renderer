struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    let pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    out.position = vec4<f32>(pos[vertex_index], 0.0, 1.0);

    out.uv = out.position.xy * 0.5 + vec2<f32>(0.5);
    return out;
}

@group(0) @binding(0)
var hashmap_idx: texture_2d<u32>;

@group(0) @binding(1)
var<storage, read> hashmap_values: array<vec4<f32>>;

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
    let dims = textureDimensions(hashmap_idx);
    let xy = vec2<u32>(u32(v_in.position.x), dims.y - 1u - u32(v_in.position.y));
    let hashmap_idx = textureLoad(hashmap_idx, vec2<u32>(xy), 0);
    var color = vec4<f32>(0.0);
    if hashmap_idx.x != 0xFFFFFFFFu {
        color = hashmap_values[hashmap_idx.x];
    }
    return color;
}
