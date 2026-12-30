@group(0)
@binding(3)
var<storage,read_write> patch_hashmap_keys: array<u32>;

struct PatchHashMapValue {
    radiance: vec4<f32>,
    pos: vec4<f32>,
    normal: vec4<f32>,
    scale: u32}

@group(0)
@binding(4)
var<storage,read_write> patch_hashmap_values: array<vec4<f32>>;

@group(0)
@binding(5)
var<storage,read_write> patch_ttl: array<u32>;

struct GbufferParams {
    hashmap_size: u32,
    queue_counter: u32,
}
@group(1)
@binding(4)
var<storage,read_write> gbuffer_params: GbufferParams;

const DEAD_MARKER: u32 = 0xFFFFFFFFu;
const EMPTY: u32 = 0;

@compute @workgroup_size(64,1,1)
fn main(
    @builtin(global_invocation_id) id: vec3<u32>
) {
    let idx = id.x;
    if idx >= gbuffer_params.hashmap_size {
        return;
    }
    let hash = patch_hashmap_keys[idx];
    if hash == EMPTY {
        return;
    }
    let ttl = patch_ttl[idx];
    if ttl == 0 {
        return;
    }
    patch_ttl[idx] -= 1;
}
