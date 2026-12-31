// include hashmap_common.wgsl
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
var voxel_hashmap_idx_tex: texture_2d<u32>;

struct QueuedVoxel {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hash_index: u32,
    palette_index: u32,
    radiance: vec4<f32>,
}
@group(0) @binding(1)
var<storage, read> hashmap_values: array<u32>;

struct Camera {
    origin: vec4<f32>,
    forward: vec4<f32>,
    up: vec4<f32>,
    right: vec4<f32>,
}

@group(1)
@binding(0)
var<uniform> camera: Camera;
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

@group(0)
@binding(2)
var patch_hashmap_idx_tex: texture_2d<u32>;

@group(0)
@binding(3)
var<storage,read> patch_hashmap_values: array<vec4<f32>>;

@group(0)
@binding(4)
var<storage,read> palette: array<vec4<f32>>;

struct Material {
    palette_offset: u32,
    ambient: f32,
    diffuse: f32,
    specular: f32,
}

@group(0)
@binding(5)
var<storage,read> patch_hash_keys: array<u32>;

@group(0)
@binding(6)
var<storage,read> voxels: array<QueuedVoxel>;

struct GbufferParams {
    hashmap_size: u32,
    queue_counter: atomic<u32>,
}

@group(0)
@binding(7)
var<storage,read> gbuffer_params: GbufferParams;

fn patch_hashmap_get(pos: vec3<i32>, normal: vec3<f32>, scale: u32) -> u32 {
    let hashmap_size = gbuffer_params.hashmap_size;
    let hash_key = hash_pos_norm_scale_pcg(pos, normal, scale);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_scale_xxhash32(pos, normal, scale), 1);
    for (var i: i32 = 0; i < 32; i++) {
        let stored_hash = patch_hash_keys[hash_idx];
        if stored_hash == check_sum {
            return hash_idx;
        }
        hash_idx++;
        if hash_idx > hashmap_size - 1 {
            hash_idx = hash_idx % hashmap_size;
        }
    }
    return 0xFFFFFFFF;
}

@fragment
fn fs_main(v_in: VertexOutput) -> @location(0) vec4<f32> {
    let dims = textureDimensions(voxel_hashmap_idx_tex);
    let xy = vec2<u32>(u32(v_in.position.x), dims.y - 1u - u32(v_in.position.y));
    let voxel_hashmap_idx = textureLoad(voxel_hashmap_idx_tex, vec2<u32>(xy), 0);
    let patch_hashmap_idx = textureLoad(patch_hashmap_idx_tex, vec2<u32>(xy), 0);
    var color = vec3<f32>(0.0);
    if voxel_hashmap_idx.x != 0xFFFFFFFFu {
        var indirect = vec4<f32>(0.0);
        let voxel_idx = hashmap_values[voxel_hashmap_idx.x];
        let vox = voxels[voxel_idx];
        let patch_size = 2u;
        let patch_pos = (vox.pos / i32(patch_size)) * i32(patch_size);
        let direct = vox.radiance;
        let p = bitcast<u32>(direct.w);
        let albedo = palette[p];
        if patch_hashmap_idx.x != 0xFFFFFFFFu {
            let n = vec3<i32>(vox.normal.xyz);
            let t = abs(n.yzx);
            let b = abs(n.zxy);
            let base = vox.pos.xyz & vec3<i32>(-i32(patch_size));
            var sum = vec3<f32>(0.0);
            var total = 0.0;
            for (var u = -1; u <= 1; u++) {
                for (var v = -1; v <= 1; v++) {
                    let pos = base + (t * u + b * v) * i32(patch_size);
                    let idx = patch_hashmap_get(pos, vox.normal.xyz, patch_size);
                    if idx == 0xFFFFFFFFu { continue; }
                    let e = patch_hashmap_values[idx];
                    if e.w == 0.0 { continue; }
                    sum += e.xyz;
                    total += 1;
                }
            }
            indirect = vec4<f32>(sum / max(total, 1), 1.0);
        }
        color = albedo.xyz * (direct.xyz + indirect.xyz);
        color = color / (color + vec3<f32>(1.0));
    }
    let output = vec4<f32>(color, 1.0);
    return output;
}
