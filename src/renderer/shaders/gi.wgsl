// include hashmap_common.wgsl
// include raymarch.wgsl
// include direct_light.wgsl

struct RadiancePatch {
    pos: vec3<i32>,
    normal: vec3<f32>,
    hash_idx: u32,
    scale: u32,
}

@group(0)
@binding(0)
var<storage,read_write> patches: array<RadiancePatch>;

@group(0)
@binding(1)
var<storage,read_write> patch_count: u32;

@group(0)
@binding(3)
var<storage,read_write> patch_hashmap_keys: array<u32>;

struct PatchValue {
    pos: vec4<i32>,
    normal: vec4<f32>,
    radiance: vec4<f32>,
    scale: vec2<u32>,
}

@group(0)
@binding(4)
var<storage,read_write> patch_hashmap_values: array<vec4<f32>>;

struct Globals {
    light_dir: vec4<f32>,
    world_buffer_origin_offset: vec4<f32>,
    aspect_ratio: f32,
    chunk_render_distance: i32,
    dt: f32,
    frame: u32,
}

struct Camera {
    origin: vec4<f32>,
    forward: vec4<f32>,
    up: vec4<f32>,
    right: vec4<f32>,
}

@group(3)
@binding(0)
var<uniform> camera: Camera;
@group(3)
@binding(1)
var<uniform> globals: Globals;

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

struct GbufferParams {
    hashmap_size: u32,
    queue_counter: atomic<u32>,
}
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

@group(2)
@binding(1)
var<storage,read_write> voxel_hashmap_keys: array<u32>;

@group(2)
@binding(2)
var<storage,read_write> voxel_hashmap_values: array<vec4<f32>>;

@group(2)
@binding(4)
var<storage,read_write> gbuffer_params: GbufferParams;

// raytracing gems chapter 25
//struct Msme {
//    mean: vec4<f32>,
//    short_mean: vec4<f32>,
//    variance: vec4<f32>,
//    vbbr: vec2<f32>,
//    inconsistency: vec2<f32>,
//}
//@group(0) @binding(6)
//var<storage, read_write> patch_msme: array<Msme>;
//
//@group(0) @binding(7)
//var<storage, read_write> guide: array<array<f32,64>>;
//
//fn msme(y_in: vec3<f32>, d: ptr<function, Msme>) -> vec4<f32> {
//    var y = y_in;
//    let blend = 0.08;
//    var dev = sqrt(max(vec3(1e-5), (*d).variance.xyz));
//    y -= max(vec3(0.0), y - (0.1 + (*d).short_mean.xyz + dev * 8.0));
//
//    let delta = y - (*d).short_mean.xyz;
//    (*d).short_mean = vec4<f32>(mix((*d).short_mean.xyz, y, blend), 0.0);
//    let delta2 = y - (*d).short_mean.xyz;
//    (*d).variance = vec4<f32>(mix((*d).variance.xyz, delta * delta2, blend * 0.5), 0.0);
//    dev = sqrt(max(vec3(1e-5), (*d).variance.xyz));
//
//    let lum = vec3<f32>(0.299, 0.587, 0.114);
//    let rel = dot(lum, abs((*d).mean.xyz - (*d).short_mean.xyz) / max(vec3(1e-5), dev));
//    (*d).inconsistency = vec2<f32>(mix((*d).inconsistency.x, rel, 0.08), 0.0);
//
//    let vbbr_target = clamp(dot(lum, 0.5 * (*d).short_mean.xyz / max(vec3(1e-5), dev)), 1.0 / 32.0, 1.0);
//    var catch_up = clamp(smoothstep(0.0, 1.0, rel * max(0.02, (*d).inconsistency.x - 0.2)), 1.0 / 256.0, 1.0);
//    catch_up *= (*d).vbbr.x;
//    (*d).vbbr = vec2<f32>(mix((*d).vbbr.x, vbbr_target, 0.1), 0.0);
//    (*d).mean = vec4<f32>(mix((*d).mean.xyz, y, saturate(catch_up)), 0.0);
//    return (*d).mean;
//}

fn rand_pcg(rng_state: ptr<function,u32>) -> u32 {
    let state = *rng_state;
    *rng_state = *rng_state * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return word;
}

fn rand_f32(state: ptr<function, u32>) -> f32 {
    return f32(rand_pcg(state) >> 9u) * (1.0 / 16777216.0);   // [0,1)
}

// Malley's method
fn cos_hemisphere(uv: vec2<f32>) -> vec3<f32> {
    let r = sqrt(uv.x);
    let phi = 6.28318530718 * uv.y;
    return vec3<f32>(r * cos(phi), r * sin(phi), sqrt(1.0 - uv.x));
}

// transform to world space with tangent and bitangent
fn to_world(local: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let s = select(-1.0, 1.0, normal.z >= 0.0);
    let a = -1.0 / (s + normal.z);
    let b = normal.x * normal.y * a;
    let t = vec3<f32>(1.0 + s * normal.x * normal.x * a, s * b, -s * normal.x);
    let bt = vec3<f32>(b, s + normal.y * normal.y * a, -normal.y);
    return normalize(local.x * t + local.y * bt + local.z * normal);
}

fn patch_hashmap_get(pos: vec3<i32>, normal: vec3<f32>, scale: u32) -> u32 {
    let hashmap_size = gbuffer_params.hashmap_size;
    let hash_key = hash_pos_norm_scale_pcg(pos, normal, scale);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_scale_xxhash32(pos, normal, scale), 1);
    for (var i: i32 = 0; i < 32; i++) {
        let stored_hash = patch_hashmap_keys[hash_idx];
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

fn enocde_hemisphere(v: vec3<f32>) -> vec2<f32> {
    // l1 norm - this encodes the sphere to a octahedron
    var l1 = v / (abs(v.x) + abs(v.y) + abs(v.z));
    // this is  a hack to rotate by 45deg
    // rotation for 2d matrix is
    //x' = xcos - sin 
    //y' = sin + cos
    // sin/cos 45deg is sqrt(2)/2 so 
    // x' = sqrt(2)/2 * (x+y) 
    // y' = sqrt(2)/2 * (-x+y) 
    // we can skip sqrt(2)/2 because its a scalar and we will normalize anyway
    let oct = vec2<f32>(l1.x + l1.y, -l1.x + v.y);
    return 0.5 * oct + 0.5; // -1..1 to 0..1
}

fn decode_hemisphere(oct: vec2<f32>) -> vec3<f32> {
    var oct_pos = 2.0 * oct - 1.0; // 0..1 to -1..1;
    // rotate back by 45 deg
    // to compensate for not multiplying by sqrt(2)/2 we have to multiply twice by it and that is pretty much 0.5 
    let v = vec3<f32>(
        0.5 * (oct_pos.x - oct_pos.y),
        0.5 * (oct_pos.x + oct_pos.y),
        1.0 - abs(oct_pos.x) - abs(oct_pos.y)
    );
    return normalize(v);
}

fn voxel_hashmap_get(pos: vec3<i32>, normal: vec3<f32>, palette_index: u32) -> u32 {
    let hashmap_size = gbuffer_params.hashmap_size;
    let hash_key = hash_pos_norm_pcg(pos, normal);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_xxhash32(pos, normal), 1);
    for (var i: i32 = 0; i < 32; i++) {
        let stored_hash = voxel_hashmap_keys[hash_idx];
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

const SKY_COLOR = vec3<f32>(0.2);
const RAYS: i32 = 16;

@compute @workgroup_size(64,1,1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    var rays = RAYS;
    let idx = id.x;
    if idx >= patch_count { return; }
    let r_patch = patches[idx];
    let slot = r_patch.hash_idx;

    var seed = pcg(r_patch.hash_idx ^ (globals.frame * 9277u));
    let ray_origin = vec3<f32>(r_patch.pos) + 0.5 + r_patch.normal * 0.501;
    var prev = patch_hashmap_values[slot];
    if prev.w < 32 {
        rays *= 2;
    }

    var sum = vec3<f32>(0.0);
    for (var r = 0; r < rays; r++) {
        let u = vec2<f32>(rand_f32(&seed), rand_f32(&seed));
        let ray_dir = to_world(cos_hemisphere(u), r_patch.normal);
        let hit = trace_map(ray_origin / 16.0, ray_dir, i32(globals.chunk_render_distance));

        var radiance = SKY_COLOR;
        if hit.hit {
            let material_id = (hit.palette_index >> 8u) & 0xFFFFu;
            let palette_index = hit.palette_index & 0xFFFFu;
            let albedo = palette[materials[material_id].palette_offset + palette_index];

            var indirect = vec3<f32>(0.15, 0.2, 0.3);
            let patch_size = 2;
            let p_pos = (hit.pos / patch_size) * patch_size;
            let p_idx = patch_hashmap_get(p_pos, hit.normal, u32(patch_size));
            if p_idx != 0xFFFFFFFFu {
                let p = patch_hashmap_values[p_idx];
                if p.w > 0.0 {
                    indirect = p.xyz;
                }
            }
            var direct = vec3<f32>(0.0);
            //let v_idx = voxel_hashmap_get(hit.pos, hit.normal, hit.palette_index);
            // for some reason trying to sample from hit voxel storage caused some errors
            // if v_idx != 0xFFFFFFFFu {
            //     direct = voxel_hashmap_values[v_idx].xyz;
            let face_centre = vec3<f32>(hit.pos) + 0.5 + hit.normal * 0.5;
            direct = directional_light(face_centre, hit.normal) + point_light(face_centre, hit.normal);
            radiance = albedo.xyz * (indirect + direct);
        }
        // no weight here since sampling is consine weighted
        sum += radiance;
    }
    var acc = prev.xyz;
    let n = min(prev.w + f32(1), 128.0);

    let y = vec4<f32>(min(sum / f32(rays), vec3<f32>(32.0)), 0.0);
    //    var count = patch_hashmap_values[slot].w;
    //    var st = patch_msme[slot];
    //
    //    if prev.w < 0.5 {
    //        st.mean = y;
    //        st.short_mean = y;
    //        st.vbbr = vec2<f32>(1.0);
    //        st.variance = y * y * 0.25 + vec4<f32>(1e-3);
    //        st.inconsistency = vec2<f32>(0.0);
    //    } else {
    //        msme(y.xyz, &st);
    //    }
    //    patch_msme[slot] = st;
    //    patch_hashmap_values[slot] = vec4<f32>(st.mean.xyz, min(prev.w + 1.0, 512.0));
    patch_hashmap_values[slot] = vec4<f32>(mix(acc, y.xyz, 1.0 / n), n);
}
