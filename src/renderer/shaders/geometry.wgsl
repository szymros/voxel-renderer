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
var voxel_hashmap_idx: texture_storage_2d<r32uint, write>;

@group(2)
@binding(1)
var<storage,read_write> voxel_hashmap_keys: array<atomic<u32>>;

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
    queue_counter: atomic<u32>,
}

@group(2)
@binding(4)
var<storage,read_write> gbuffer_params: GbufferParams;

@group(2)
@binding(5)
var depth_tex: texture_storage_2d<r32float, read_write>;

struct RadiancePatch {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hash_idx: u32,
    scale: u32,
}

@group(3)
@binding(0)
var<storage,read_write> patches: array<RadiancePatch>;

@group(3)
@binding(1)
var<storage,read_write> patch_count: atomic<u32>;

@group(3) @binding(2)
var patch_hashmap_idx: texture_storage_2d<r32uint, write>;

@group(3)
@binding(3)
var<storage,read_write> patch_hashmap_keys: array<atomic<u32>>;

@group(3)
@binding(5)
var<storage,read_write> patch_ttl: array<atomic<u32>>;

fn voxel_hashmap_insert(pos: vec3<i32>, normal: vec3<f32>, palette_index: u32) -> u32 {
    let hashmap_size = gbuffer_params.hashmap_size;
    let hash_key = hash_pos_norm_pcg(pos, normal);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_xxhash32(pos, normal), 1);
    for (var i: i32 = 0; i < 32; i++) {
        let result = atomicCompareExchangeWeak(&voxel_hashmap_keys[hash_idx], 0u, check_sum);
        if result.exchanged {
            let voxel_idx = atomicAdd(&gbuffer_params.queue_counter, 1);
            queue[voxel_idx] = QueuedVoxel(pos, normal, hash_idx, palette_index, vec4<f32>(0.0));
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

const TTL: u32 = 120;

fn patch_hashmap_insert(patch_pos: vec3<i32>, normal: vec3<f32>, hit_pos: vec3<i32>, scale: u32) -> u32 {
    let hashmap_size = gbuffer_params.hashmap_size;
    let hash_key = hash_pos_norm_scale_pcg(patch_pos, normal, scale);
    var hash_idx = min(hash_key % hashmap_size, 0xFFFFFFFF);
    let check_sum = min(max(hash_pos_norm_scale_xxhash32(patch_pos, normal, scale), 1), 0xFFFFFFFF);
    for (var i: i32 = 0; i < 32; i++) {
        let result = atomicCompareExchangeWeak(&patch_hashmap_keys[hash_idx], 0u, check_sum);
        if result.exchanged {
            atomicStore(&patch_ttl[hash_idx], TTL);
            let patch_idx = atomicAdd(&patch_count, 1);
            patches[patch_idx] = RadiancePatch(hit_pos, normal, hash_idx, scale);
            return hash_idx;
        }
        if result.old_value == check_sum {
            let old_ttl = atomicExchange(&patch_ttl[hash_idx], TTL);
            if old_ttl != TTL {
                let patch_idx = atomicAdd(&patch_count, 1);
                patches[patch_idx] = RadiancePatch(hit_pos, normal, hash_idx, scale);
            }
            return hash_idx;
        } else {
            let ttl = atomicCompareExchangeWeak(&patch_ttl[hash_idx], 0, TTL);
            if ttl.exchanged {
                let patch_idx = atomicAdd(&patch_count, 1);
                patches[patch_idx] = RadiancePatch(hit_pos, normal, hash_idx, scale);
                return hash_idx;
            }
        }
        hash_idx++;
        if hash_idx > hashmap_size - 1 {
            hash_idx = hash_idx % hashmap_size;
        }
    }
    return 0xFFFFFFFF;
}

//fn get_voxel(pos: vec3<i32>) -> u32 {
//    let render_distance = u32(globals.chunk_render_distance);
//    let pos_u = vec3<u32>(pos);
//    let chunk_pos = pos_u / 64;
//    let chunk_idx = chunk_pos.x + chunk_pos.y * render_distance + chunk_pos.z * render_distance * render_distance;
//    let chunk_pointer = map[chunk_idx];
//    if chunk_pointer == 0xFFFFFFFF {
//        return 0;
//    }
//    var brick = bricks[chunk_pointer];
//    var scale = 4u;
//    var child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
//    var child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);
//    var occupancy = check_occupancy(brick, child_idx);
//    while (brick.is_leaf & 1) != 1 && occupancy.occupied {
//        brick = bricks[occupancy.offset + brick.child_offset];
//        scale -= 2;
//        child_pos = vec3<u32>(pos >> vec3<u32>(scale)) & vec3<u32>(3u);
//        child_idx = u32(child_pos.x + child_pos.y * 4 + child_pos.z * 16);
//        occupancy = check_occupancy(brick, child_idx);
//    }
//    if (brick.is_leaf & 1) == 1 && occupancy.occupied {
//        return 1;
//    }
//    return 0;
//}
//
//fn is_empty(pos: vec3<i32>) -> u32 {
//    let v = get_voxel(pos);
//    return u32(v == 0);
//}
//
//fn calc_normal(pos: vec3<i32>) -> vec3<f32> {
//    var n = vec3<f32>(0.0);
//    for (var x = -2; x <= 2; x++) {
//        for (var y = -2; y <= 2; y++) {
//            for (var z = -2; z <= 2; z++) {
//                if x == 0 && y == 0 && z == 0 { continue; }
//                let offset = vec3<i32>(x, y, z);
//                if is_empty(pos + offset) == 1 {
//                    n += normalize(vec3<f32>(offset));
//                };
//            }
//        }
//    }
//    if dot(n, n) > 0.01 {
//        return normalize(n);
//    }
//    return vec3<f32>(0.0);
//}


@compute @workgroup_size(8,8)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let target_size = textureDimensions(voxel_hashmap_idx);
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
    let ray_origin = (camera.origin).xyz;
    let trace_start = ray_origin + dir.xyz * depth_t;
    var hit = trace_map(ray_origin, dir.xyz, i32(globals.chunk_render_distance));
    var voxel_idx = 0xFFFFFFFFu;
    var patch_idx = 0xFFFFFFFFu;
    if hit.hit {
        voxel_idx = voxel_hashmap_insert(hit.pos, hit.normal, hit.palette_index);
        let patch_size = 2;
        let patch_pos = (hit.pos / patch_size) * patch_size;
        patch_idx = patch_hashmap_insert(patch_pos, hit.normal, hit.pos, u32(patch_size));
    }
    textureStore(voxel_hashmap_idx, vec2<u32>(id.xy), vec4<u32>(voxel_idx));
    textureStore(patch_hashmap_idx, vec2<u32>(id.xy), vec4<u32>(patch_idx));
}


