use std::{borrow::Cow, collections::HashMap};
use wgpu::naga;
pub const COMPUTE_SHADER: wgpu::ShaderModuleDescriptor =
    wgpu::include_wgsl!("./shaders/compute.wgsl");
pub const BLIT_SHADER: wgpu::ShaderModuleDescriptor = wgpu::include_wgsl!("./shaders/blit.wgsl");
pub const INDIRECT_ARGS_BUILDER: wgpu::ShaderModuleDescriptor =
    wgpu::include_wgsl!("./shaders/indirect.wgsl");

pub fn compose_geometry_pass() -> wgpu::ShaderModuleDescriptor<'static> {
    let raymarch = include_str!("./shaders/raymarch.wgsl");
    let hashmap_common = include_str!("./shaders/hashmap_common.wgsl");
    let compute_shader = include_str!("./shaders/compute.wgsl");
    let concated = format!("{}{}{}", raymarch, hashmap_common, compute_shader);
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("compute_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}

pub fn compose_shade_voxel_pass() -> wgpu::ShaderModuleDescriptor<'static> {
    let raymarch = include_str!("./shaders/raymarch.wgsl");
    let hashmap_common = include_str!("./shaders/hashmap_common.wgsl");
    let shade_voxel = include_str!("./shaders/shade_voxel.wgsl");
    let concated = format!("{}{}{}", raymarch, hashmap_common, shade_voxel);
    let shader_module = wgpu::ShaderModuleDescriptor {
        label: Some("shade_voxel_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(concated)),
    };
    return shader_module;
}
