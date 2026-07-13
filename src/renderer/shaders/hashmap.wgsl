@group(0) @binding(0)
var output_tex: texture_storage_2d<rgba8unorm, write>;

@group(1)
@binding(0)
var<storage,read_write> hashmap_keys: array<atomic<u32>>;
@group(1)
@binding(1)
var<storage,read_write> hashmap_values: array<atomic<u32>>;

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn xxhash32(v: u32) -> u32 {
    let PRIME32_2 = 2246822519u;
    let PRIME32_3 = 3266489917u;
    let PRIME32_4 = 668265263u;
    let PRIME32_5 = 374761393u;
    var h32 = v + PRIME32_5;
    h32 = PRIME32_4 * ((h32 << 17) | (h32 >> (32 - 17)));
    h32 = PRIME32_2 * (h32 ^ (h32 >> 15));
    h32 = PRIME32_3 * (h32 ^ (h32 >> 13));
    return h32 ^ (h32 >> 16);
}

fn hash_pos_norm_pcg(pos: vec3<f32>, normal: vec3<f32>) -> u32 {
    let pos_u = bitcast<vec3<u32>>(pos);
    let norm_u = bitcast<vec3<u32>>(normal);
    let hash_key = pcg(pos_u.x + pcg(pos_u.y + pcg(pos_u.z + pcg(norm_u.x + pcg(norm_u.y + pcg(norm_u.z))))));
    return hash_key;
}

fn hash_pos_norm_xxhash32(pos: vec3<f32>, normal: vec3<f32>) -> u32 {
    let pos_u = bitcast<vec3<u32>>(pos);
    let norm_u = bitcast<vec3<u32>>(normal);
    let hash_key = xxhash32(pos_u.x + xxhash32(pos_u.y + xxhash32(pos_u.z + xxhash32(norm_u.x + xxhash32(norm_u.y + xxhash32(norm_u.z))))));
    return hash_key;
}

fn hashmap_insert(pos: vec3<f32>, normal: vec3<f32>, value: u32) -> u32 {
    let hashmap_size = 1920u * 1080u * 4u * 2u;
    let hash_key = hash_pos_norm_pcg(pos, normal);
    var hash_index = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_xxhash32(pos, normal), 1);
    for (var i: i32 = 0; i < 1024; i++) {
        let result = atomicCompareExchangeWeak(&hashmap_keys[hash_index], 0u, check_sum);
        if result.exchanged {
            atomicStore(&hashmap_values[hash_index], value);
            return hash_index;
        }
        hash_index++;
        if hash_index > hashmap_size - 1 {
            break;
        }
    }
    return 0;
}

fn hashmap_read(pos: vec3<f32>, normal: vec3<f32>) -> u32 {
    let hashmap_size = 1920u * 1080u * 4u * 2u;
    let hash_key = hash_pos_norm_pcg(pos, normal);
    var hash_idx = hash_key % hashmap_size;
    let check_sum = max(hash_pos_norm_xxhash32(pos, normal), 1);
    loop {
        let stored_key = atomicLoad(&hashmap_keys[hash_idx]);
        if stored_key == check_sum {
            let stored_value = atomicLoad(&hashmap_values[hash_idx]);
            return stored_value;
        }
        if stored_key == 0 {
            return 0xFFFFFFFF;
        }
        hash_idx += 1;
        if hash_idx > hashmap_size - 1 {
            break;
        }
    }
    return 0xFFFFFFFF;
}

@compute @workgroup_size(8,8)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let test_pos = array<vec3<f32>,4>(
        vec3<f32>(1.5, 1.0, 0.0),
        vec3<f32>(0.0, -1.0, -1.0),
        vec3<f32>(2.0, 3.0, 0.0),
        vec3<f32>(8.0, 2.0, 5.0),
    );
    let test_normal = array<vec3<f32>,4>(
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0),
        vec3<f32>(1.0, 0.0, 0.0),
    );
    let test_color = array<vec4<f32>,4>(
        vec4<f32>(1.0, 0.0, 0.0, 1.0),
        vec4<f32>(0.0, 1.0, 0.0, 1.0),
        vec4<f32>(0.0, 0.0, 1.0, 1.0),
        vec4<f32>(1.0, 1.0, 0.0, 1.0),
    );

    let target_size = textureDimensions(output_tex);
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(target_size);
    var screen_pos = uv * 2.0 - 1.0;
    screen_pos.x *= f32(target_size.x) / f32(target_size.y);
    let color = f32((id.x * 8) % 128) / 255.0;
    hashmap_insert(test_pos[id.x % 4], test_normal[id.x % 4], id.x % 4);
    let v = test_color[hashmap_read(test_pos[id.x % 4], test_normal[id.x % 4])];
    textureStore(output_tex, vec2<u32>(id.xy), v);
}
