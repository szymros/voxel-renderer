use glam::IVec3;

pub fn sphere(pos: IVec3, radius: i32) -> Vec<(IVec3, u32)> {
    let side_len = radius * 2;
    let span = (side_len * side_len * side_len) as i32;
    let mut voxels = Vec::with_capacity(span as usize);
    let sd = |point: IVec3| (point.as_vec3() - pos.as_vec3()).length() - radius as f32;
    for i in 0..span {
        let voxel_pos = IVec3::new(
            i % side_len,
            (i / side_len) % side_len,
            (i / (side_len * side_len)) % side_len,
        );
        if sd(voxel_pos) <= 0.5 {
            voxels.push((voxel_pos, 4));
        }
    }
    return voxels;
}
