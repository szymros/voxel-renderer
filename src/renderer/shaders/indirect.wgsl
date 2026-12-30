@group(0)
@binding(0)
var<storage, read_write> indirect_args: array<u32, 6>;

struct GbufferParams {
    hashmap_size: u32,
    voxel_queue_count: u32,
}

@group(0)
@binding(1)
var<storage, read> gbuffer_params: GbufferParams;

@group(0)
@binding(2)
var<storage, read> patch_queue_count: u32;

const WORKGROUP_SIZE: u32 = 64u;

@compute @workgroup_size(1)
fn main() {
    let voxel_workgroups = (gbuffer_params.voxel_queue_count + WORKGROUP_SIZE - 1u) / WORKGROUP_SIZE;
    indirect_args[0] = voxel_workgroups;
    indirect_args[1] = 1u;
    indirect_args[2] = 1u;
    let patch_workgroups = (patch_queue_count + WORKGROUP_SIZE - 1u) / WORKGROUP_SIZE;
    indirect_args[3] = patch_workgroups;
    indirect_args[4] = 1u;
    indirect_args[5] = 1u;
}
