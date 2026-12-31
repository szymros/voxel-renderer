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

fn hash_pos_norm_pcg(pos: vec3<i32>, normal: vec3<f32>) -> u32 {
    let n = normal + vec3<f32>(0.0);
    let p = pos + vec3<i32>(0);
    let pos_u = bitcast<vec3<u32>>(p);
    let norm_u = bitcast<vec3<u32>>(n);
    let hash_key = pcg(pos_u.x + pcg(pos_u.y + pcg(pos_u.z + pcg(norm_u.x + pcg(norm_u.y + pcg(norm_u.z))))));
    return hash_key;
}

fn hash_pos_norm_xxhash32(pos: vec3<i32>, normal: vec3<f32>) -> u32 {
    let n = normal + vec3<f32>(0.0);
    let p = pos + vec3<i32>(0);
    let pos_u = bitcast<vec3<u32>>(p);
    let norm_u = bitcast<vec3<u32>>(n);
    let hash_key = xxhash32(pos_u.x + xxhash32(pos_u.y + xxhash32(pos_u.z + xxhash32(norm_u.x + xxhash32(norm_u.y + xxhash32(norm_u.z))))));
    return hash_key;
}

fn hash_pos_norm_scale_pcg(pos: vec3<i32>, normal: vec3<f32>, scale: u32) -> u32 {
    let n = normal + vec3<f32>(0.0);
    let p = pos + vec3<i32>(0);
    let pos_u = bitcast<vec3<u32>>(p);
    let norm_u = bitcast<vec3<u32>>(n);
    let hash_key = pcg(pos_u.x + pcg(pos_u.y + pcg(pos_u.z + pcg(norm_u.x + pcg(norm_u.y + pcg(norm_u.z + pcg(scale)))))));
    return hash_key;
}

fn hash_pos_norm_scale_xxhash32(pos: vec3<i32>, normal: vec3<f32>, scale: u32) -> u32 {
    let n = normal + vec3<f32>(0.0);
    let p = pos + vec3<i32>(0);
    let pos_u = bitcast<vec3<u32>>(p);
    let norm_u = bitcast<vec3<u32>>(n);
    let hash_key = xxhash32(pos_u.x + xxhash32(pos_u.y + xxhash32(pos_u.z + xxhash32(norm_u.x + xxhash32(norm_u.y + xxhash32(norm_u.z + xxhash32(scale)))))));
    return hash_key;
}
