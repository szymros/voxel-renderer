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
    chunk_render_distance: f32,
    padding: vec2<u32>,
}

@group(0)
@binding(1)
var<uniform> globals: Globals;
@group(2) @binding(0)
var albedo: texture_storage_2d<rgba8unorm, write>;
@group(2) @binding(1)
var normals: texture_storage_2d<rgba8snorm, write>;
@group(2) @binding(2)
var hashmap_idx: texture_storage_2d<r32uint, write>;

@group(2)
@binding(3)
var<storage,read_write> hashmap_keys: array<atomic<u32>>;
@group(2)
@binding(4)
var<storage,read_write> hashmap_values: array<atomic<u32>>;

struct QueuedVoxel {
    pos: vec4<f32>,
    normal: vec4<f32>,
    hashmap_idx: vec4<u32>
}

@group(2)
@binding(5)
var<storage,read_write> queue: array<QueuedVoxel>;
@group(2)
@binding(6)
var<storage,read_write> queue_counter: atomic<u32>;

fn hashmap_insert(pos: vec3<i32>, normal: vec3<f32>, value: u32) -> u32 {
    let hashmap_size = 1920u * 1080u * 2u;
    let hash_key = hash_pos_norm_pcg(pos, normal);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_xxhash32(pos, normal), 1);
    for (var i: i32 = 0; i < 32; i++) {
        let result = atomicCompareExchangeWeak(&hashmap_keys[hash_idx], 0u, check_sum);
        if result.exchanged {
            atomicStore(&hashmap_values[hash_idx], value);
            let idx = atomicAdd(&queue_counter, 1);
            queue[idx] = QueuedVoxel(vec4<f32>(vec3<f32>(pos), 0.0), vec4<f32>(normal, 0.0), vec4<u32>(hash_idx));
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
    let target_size = textureDimensions(albedo);
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(target_size);
    var screen_pos = uv * 2.0 - 1.0;
    screen_pos.x *= f32(target_size.x) / f32(target_size.y);
    let dir = normalize(camera.forward + camera.up * screen_pos.y + camera.right * screen_pos.x);
    let ray_origin = (camera.origin - globals.world_buffer_origin_offset).xyz;
    var hit = trace_map(ray_origin, dir.xyz, globals.chunk_render_distance);
    hit.pos = floor(hit.pos);
    let palette_entry = pallete[hit.pallete_index];
    let color = vec3<f32>(f32(palette_entry.color[0]), f32(palette_entry.color[1]), f32(palette_entry.color[2])) / 255.0;
    var idx = 0xFFFFFFFFu;
    if hit.hit {
        idx = hashmap_insert(vec3<i32>(hit.pos), hit.normal, 0);
    }
    textureStore(albedo, vec2<u32>(id.xy), vec4<f32>(color, 1.0));
    textureStore(hashmap_idx, vec2<u32>(id.xy), vec4<u32>(idx));
    textureStore(normals, vec2<u32>(id.xy), vec4<f32>(hit.normal, 1.0));
}
