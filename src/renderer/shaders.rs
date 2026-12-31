use std::borrow::Cow;

pub const INDIRECT_ARGS_BUILDER: wgpu::ShaderModuleDescriptor =
    wgpu::include_wgsl!("./shaders/indirect.wgsl");

pub const PATCH_CLEANUP: wgpu::ShaderModuleDescriptor =
    wgpu::include_wgsl!("./shaders/cleanup_patches.wgsl");

pub fn compose_blit() -> wgpu::ShaderModuleDescriptor<'static> {
    let blit = include_str!("./shaders/blit.wgsl");
    let hashmap_common = include_str!("./shaders/hashmap_common.wgsl");
    let concated = format!("{}{}", hashmap_common, blit);
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("blit_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}
pub fn compose_depth_prepass() -> wgpu::ShaderModuleDescriptor<'static> {
    let lookup_masks = include_str!("./shaders/lookup_masks.wgsl");
    let raymarch = include_str!("./shaders/raymarch.wgsl");
    let compute_shader = include_str!("./shaders/depth_prepass.wgsl");
    let concated = format!("{}{}{}", lookup_masks, raymarch, compute_shader);
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("depth_prepass_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}

pub fn compose_geometry_pass() -> wgpu::ShaderModuleDescriptor<'static> {
    let lookup_masks = include_str!("./shaders/lookup_masks.wgsl");
    let raymarch = include_str!("./shaders/raymarch.wgsl");
    let hashmap_common = include_str!("./shaders/hashmap_common.wgsl");
    let compute_shader = include_str!("./shaders/geometry.wgsl");
    let concated = format!(
        "{}{}{}{}",
        lookup_masks, raymarch, hashmap_common, compute_shader
    );
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("geometry_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}

pub fn compose_gi_shader() -> wgpu::ShaderModuleDescriptor<'static> {
    let hashmap_common = include_str!("./shaders/hashmap_common.wgsl");
    let compute_shader = include_str!("./shaders/gi.wgsl");
    let raymarch = include_str!("./shaders/raymarch.wgsl");
    let direct_light = include_str!("./shaders/direct_light.wgsl");
    let concated = format!(
        "{}{}{}{}",
        hashmap_common, raymarch, direct_light, compute_shader
    );
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("gi_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}

pub fn compose_shade_voxel_pass() -> wgpu::ShaderModuleDescriptor<'static> {
    let lookup_masks = include_str!("./shaders/lookup_masks.wgsl");
    let raymarch = include_str!("./shaders/raymarch.wgsl");
    let hashmap_common = include_str!("./shaders/hashmap_common.wgsl");
    let direct_light = include_str!("./shaders/direct_light.wgsl");
    let shade_voxel = include_str!("./shaders/shade_voxel.wgsl");
    let concated = format!(
        "{}{}{}{}{}",
        lookup_masks, raymarch, hashmap_common, direct_light, shade_voxel
    );
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("shade_voxel_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}

// use glam::IVec3;
// fn generate_lookup_tables() {
//     let directions: [IVec3; 8] = [
//         IVec3::new(-1, -1, -1),
//         IVec3::new(1, -1, -1),
//         IVec3::new(-1, 1, -1),
//         IVec3::new(1, 1, -1),
//         IVec3::new(-1, -1, 1),
//         IVec3::new(1, -1, 1),
//         IVec3::new(-1, 1, 1),
//         IVec3::new(1, 1, 1),
//     ];
//     let mut masks: Vec<u64> = Vec::new();
//     for dir in directions.iter() {
//         for i in 0..64 {
//             let pos = IVec3::new(i % 4, (i / 4) % 4, i / 16);
//             let mut mask = 0u64;
//             for j in 0..64 {
//                 let inner_pos = IVec3::new(j % 4, (j / 4) % 4, j / 16);
//                 let offset_pos = pos + inner_pos * dir;
//                 if offset_pos.cmplt(IVec3::splat(4)).all()
//                     && offset_pos.cmpge(IVec3::splat(0)).all()
//                 {
//                     let offset_idx = offset_pos.x + offset_pos.y * 4 + offset_pos.z * 16;
//                     mask |= 1u64 << offset_idx;
//                 }
//             }
//             masks.push(mask);
//         }
//     }
//     for mask in masks.iter() {
//         let upper = (mask >> 32) as u32;
//         let lower = *mask as u32;
//         println!("array<u32,2>({},{}),", lower, upper)
//     }
//     println!("len {:?}", masks.len());
// }
