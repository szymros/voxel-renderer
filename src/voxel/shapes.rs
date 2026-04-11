use glam::IVec3;

pub fn sphere(pos: IVec3, radius: u32, scale: u32) -> Vec<u32> {
    let mut voxels = Vec::with_capacity(4096);
    let sd = |point: IVec3| (point.as_vec3() - pos.as_vec3()).length() - radius as f32;
    for i in 0..4096 {
        let voxel_pos = IVec3::new(i % 16, (i / 16) % 16, (i / 256) % 16);
        if sd(voxel_pos) <= 0.5 {
            voxels.push(1);
        } else {
            voxels.push(0);
        }
    }
    return voxels;
}
