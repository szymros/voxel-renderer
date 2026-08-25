// include raymarch.wgsl
// include hashmap_common.wgsl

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
@group(2) @binding(0)
var hashmap_idx: texture_storage_2d<r32uint, write>;

@group(2)
@binding(1)
var<storage,read_write> hashmap_keys: array<atomic<u32>>;
@group(2)
@binding(2)
var<storage,read_write> hashmap_values: array<u32>;

struct QueuedVoxel {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hashmap_idx: u32,
    palette_index: u32,
}

@group(2)
@binding(3)
var<storage,read_write> queue: array<QueuedVoxel>;

struct GbufferParams {
    hashmap_size: u32,
    queue_counter: atomic<u32>}

@group(2)
@binding(4)
var<storage,read_write> gbuffer_params: GbufferParams;

@group(2)
@binding(5)
var depth_tex: texture_storage_2d<r32float, read_write>;

fn hashmap_insert(pos: vec3<i32>, normal: vec3<f32>, palette_index: u32) -> u32 {
    let hashmap_size = gbuffer_params.hashmap_size;
    let hash_key = hash_pos_norm_pcg(pos, normal);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_xxhash32(pos, normal), 1);
    for (var i: i32 = 0; i < 32; i++) {
        let result = atomicCompareExchangeWeak(&hashmap_keys[hash_idx], 0u, check_sum);
        if result.exchanged {
            let idx = atomicAdd(&gbuffer_params.queue_counter, 1);
            queue[idx] = QueuedVoxel(pos, normal, hash_idx, palette_index);
            return hash_idx;
        }
        if result.old_value == check_sum {
            return hash_idx;
        }
        hash_idx++;
        if hash_idx > hashmap_size - 1 {
            hash_idx = hash_idx % hashmap_size;
        }
    }
    return 0xFFFFFFFF;
}

@compute @workgroup_size(8,8)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let target_size = textureDimensions(hashmap_idx);
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(target_size);
    var screen_pos = uv * 2.0 - 1.0;
    screen_pos.x *= f32(target_size.x) / f32(target_size.y);
    let dir = normalize(camera.forward + camera.up * screen_pos.y + camera.right * screen_pos.x);
    let depth_frag_cord = vec2<i32>(id.xy / 2);
    var depth_t = 0.0;
    let depth_tex_size = vec2<i32>(textureDimensions(depth_tex));
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let offset = clamp(depth_frag_cord + vec2<i32>(x, y), vec2<i32>(0), depth_tex_size - 1);
            depth_t = min(depth_t, textureLoad(depth_tex, vec2<u32>(offset)).x);
        }
    }
    let ray_origin = (camera.origin - globals.world_buffer_origin_offset).xyz;
    let trace_start = ray_origin + dir.xyz * depth_t;
    var hit = trace_map(trace_start, dir.xyz, i32(globals.chunk_render_distance));
    var idx = 0xFFFFFFFFu;
    if hit.hit {
        idx = hashmap_insert(hit.pos, hit.normal, hit.palette_index);
    }
    textureStore(hashmap_idx, vec2<u32>(id.xy), vec4<u32>(idx));
}


