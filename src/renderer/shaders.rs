// pub const MAIN_SHADER: wgpu::ShaderModuleDescriptor = wgpu::include_wgsl!("./shaders/shader.wgsl");
pub const COMPUTE_SHADER: wgpu::ShaderModuleDescriptor =
    wgpu::include_wgsl!("./shaders/compute.wgsl");
pub const BLIT_SHADER: wgpu::ShaderModuleDescriptor = wgpu::include_wgsl!("./shaders/blit.wgsl");
pub const HASHMAP_SHADER: wgpu::ShaderModuleDescriptor =
    wgpu::include_wgsl!("./shaders/hashmap.wgsl");
