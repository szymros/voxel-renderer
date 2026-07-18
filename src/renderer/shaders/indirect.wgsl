@group(0)
@binding(0)
var<storage, read_write> indirect_args: array<u32, 3>;

@group(0)
@binding(1)
var<storage, read> queue_count: u32;

const WORKGROUP_SIZE: u32 = 64u;

@compute @workgroup_size(1)
fn main() {
    let count = queue_count;
    let workgroups_x = (count + WORKGROUP_SIZE - 1u) / WORKGROUP_SIZE;
    indirect_args[0] = workgroups_x;
    indirect_args[1] = 1u;
    indirect_args[2] = 1u;
}
