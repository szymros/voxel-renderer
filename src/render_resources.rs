use glam::Vec3;

use crate::{
    renderer::{
        pipelines::{ComputePipeline, RenderPipeline},
        resources::{
            Binding, BufferHandle, GpuResources, STORAGE_BUFFER_USAGES, TextureBindingType,
            TextureResource, UNIFORM_BUFFER_USAGES,
        },
        shaders::{
            INDIRECT_ARGS_BUILDER, PATCH_CLEANUP, compose_blit, compose_depth_prepass,
            compose_geometry_pass, compose_gi_shader, compose_shade_voxel_pass,
        },
    },
    scene::{RENDER_DISTANCE, Scene},
    state::WORLD_BUFFER_ORIGIN,
};

pub struct Pipelines {
    pub depth_prepass: ComputePipeline,
    pub geometry: ComputePipeline,
    pub indirect_args_preparation: ComputePipeline,
    pub shade_voxel: ComputePipeline,
    pub blit: RenderPipeline,
    pub patch_gi_pipeline: ComputePipeline,
    pub patch_cleanup_pipeline: ComputePipeline,
}

impl Pipelines {
    pub fn new(
        device: &wgpu::Device,
        gpu_resources: &GpuResources,
        surface_format: wgpu::TextureFormat,
        screen_size: (u32, u32),
    ) -> Pipelines {
        let depth_prepass = ComputePipeline::new(
            device,
            compose_depth_prepass(),
            "depth_prepass",
            &["globals", "geometry", "gbuffer"],
            &gpu_resources,
            (screen_size.0 / 16, screen_size.1 / 16, 1),
        );
        let geometry = ComputePipeline::new(
            device,
            compose_geometry_pass(),
            "compute",
            &["globals", "geometry", "gbuffer", "gi"],
            &gpu_resources,
            (screen_size.0 / 8, screen_size.1 / 8, 1),
        );
        let indirect_args_preparation = ComputePipeline::new(
            &device,
            INDIRECT_ARGS_BUILDER,
            "indirect_prepare_shader",
            &["indirect_args"],
            &gpu_resources,
            (1, 1, 1),
        );
        let shade_voxel = ComputePipeline::new(
            &device,
            compose_shade_voxel_pass(),
            "shade_voxel",
            &["globals", "geometry", "gbuffer"],
            &gpu_resources,
            (1, 1, 1),
        );
        let patch_gi_pipeline = ComputePipeline::new(
            device,
            compose_gi_shader(),
            "patch_gi_pipeline",
            &["gi", "geometry", "gbuffer", "globals"],
            &gpu_resources,
            (1, 1, 1),
        );
        let patch_cleanup_pipeline = ComputePipeline::new(
            device,
            PATCH_CLEANUP,
            "patch_cleanup",
            &["gi", "gbuffer"],
            &gpu_resources,
            ((screen_size.0 * screen_size.1 * 2) / 64 + 1, 1, 1),
        );
        let blit = RenderPipeline::new(
            &device,
            compose_blit(),
            "blit",
            &["blit_bg", "globals"],
            &gpu_resources,
            surface_format,
        );
        return Pipelines {
            depth_prepass,
            geometry,
            indirect_args_preparation,
            shade_voxel,
            blit,
            patch_gi_pipeline,
            patch_cleanup_pipeline,
        };
    }
}

pub struct PatchBuffers {
    pub patch_queue: BufferHandle,
    pub hash_idx_tex: TextureResource,
    pub hash_keys: BufferHandle,
    pub radiance: BufferHandle,
    pub ttl: BufferHandle,
    pub msme: BufferHandle,
    pub guide: BufferHandle,
}

impl PatchBuffers {
    pub fn new(gpu_resources: &mut GpuResources, screen_size: (u32, u32)) -> PatchBuffers {
        let patch_queue = gpu_resources.create_buffer(
            (screen_size.0 * screen_size.1 * 48) as u64,
            "patches_queue",
            STORAGE_BUFFER_USAGES,
        );
        let hashmap_size = screen_size.0 * screen_size.1 * 2;
        let hash_keys = gpu_resources.create_buffer(
            hashmap_size as u64 * std::mem::size_of::<u32>() as u64,
            "path_hashmap_keys",
            STORAGE_BUFFER_USAGES,
        );
        let radiance = gpu_resources.create_buffer(
            hashmap_size as u64 * std::mem::size_of::<[u8; 64]>() as u64 * 2 + 256,
            "patch_radiance",
            STORAGE_BUFFER_USAGES,
        );
        let ttl = gpu_resources.create_buffer(
            hashmap_size as u64 * std::mem::size_of::<u32>() as u64,
            "patch_ttl",
            STORAGE_BUFFER_USAGES,
        );
        let msme = gpu_resources.create_buffer(
            hashmap_size as u64 * std::mem::size_of::<[u8; 64]>() as u64,
            "MSME",
            STORAGE_BUFFER_USAGES,
        );
        let guide = gpu_resources.create_buffer(
            (hashmap_size as u64 / 2) * std::mem::size_of::<[u32; 64]>() as u64,
            "guide",
            STORAGE_BUFFER_USAGES,
        );
        let hash_idx_tex = gpu_resources.create_texture(screen_size, wgpu::TextureFormat::R32Uint);
        return PatchBuffers {
            hash_idx_tex,
            patch_queue,
            hash_keys,
            radiance,
            ttl,
            msme,
            guide,
        };
    }
    pub fn clear(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        // queue: &wgpu::Queue,
        gpu_resources: &GpuResources,
    ) {
        let buffer = gpu_resources.get_buffer(&self.patch_queue);
        encoder.clear_buffer(buffer, 0, None);
    }
}
pub struct RenderResources {
    pub pipelines: Pipelines,
    pub gbuffer: Gbuffer,
    pub indirect_args: BufferHandle,
    pub globals: Globals,
    pub patch_buffers: PatchBuffers,
}

impl RenderResources {
    pub fn new(
        device: &wgpu::Device,
        gpu_resources: &mut GpuResources,
        screen_size: (u32, u32),
        surface_format: wgpu::TextureFormat,
        camera_handle: BufferHandle,
        palette_handle: BufferHandle,
        material_handle: BufferHandle,
        scene: &Scene,
    ) -> RenderResources {
        let globals = Globals::new(
            screen_size.0,
            screen_size.1,
            Vec3::new(-0.1, -0.9, -0.2).normalize(),
            gpu_resources,
        );
        gpu_resources.create_bind_group(
            "globals",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: camera_handle,
                    buffer_type: wgpu::BufferBindingType::Uniform,
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: globals.buffer_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Uniform,
                    offset: 0,
                },
            ],
        );
        let gbuffer = Gbuffer::new(gpu_resources, screen_size);
        gpu_resources.create_bind_group(
            "gbuffer",
            vec![
                Binding::Texture {
                    binding: 0,
                    handle: gbuffer.hashmap_idx.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Uint,
                    bind_type: TextureBindingType::Storage,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Buffer {
                    binding: 1,
                    handle: gbuffer.hashmap_keys.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 2,
                    handle: gbuffer.hashmap_values.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 3,
                    handle: gbuffer.queue.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 4,
                    handle: gbuffer.gbuffer_params_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Texture {
                    binding: 5,
                    handle: gbuffer.depth_tex.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Float,
                    bind_type: TextureBindingType::Storage,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
            ],
        );
        gpu_resources.create_bind_group(
            "geometry",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: scene.map_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: scene.brick_buffer.handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 2,
                    handle: scene.voxel_buffer.handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 3,
                    handle: palette_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 4,
                    handle: material_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 5,
                    handle: scene.lights.lights_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 6,
                    handle: scene.lights.light_bin_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 7,
                    handle: scene.lights.light_indices_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
            ],
        );
        let patch_buffers = PatchBuffers::new(gpu_resources, screen_size);
        gpu_resources.create_bind_group(
            "gi",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: patch_buffers.patch_queue.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 256,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: patch_buffers.patch_queue.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Texture {
                    binding: 2,
                    handle: patch_buffers.hash_idx_tex.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Uint,
                    bind_type: TextureBindingType::Storage,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Buffer {
                    binding: 3,
                    handle: patch_buffers.hash_keys.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 4,
                    handle: patch_buffers.radiance.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 5,
                    handle: patch_buffers.ttl.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 6,
                    handle: patch_buffers.msme.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 7,
                    handle: patch_buffers.guide.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
            ],
        );
        gpu_resources.create_bind_group(
            "blit_bg",
            vec![
                Binding::Texture {
                    binding: 0,
                    handle: gbuffer.hashmap_idx.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Uint,
                    bind_type: TextureBindingType::Texture,
                    sample_type: wgpu::TextureSampleType::Uint,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: gbuffer.hashmap_values.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Texture {
                    binding: 2,
                    handle: patch_buffers.hash_idx_tex.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Uint,
                    bind_type: TextureBindingType::Texture,
                    sample_type: wgpu::TextureSampleType::Uint,
                },
                Binding::Buffer {
                    binding: 3,
                    handle: patch_buffers.radiance.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 4,
                    handle: palette_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 5,
                    handle: patch_buffers.hash_keys.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 6,
                    handle: gbuffer.queue.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 7,
                    handle: gbuffer.gbuffer_params_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
            ],
        );
        let indirect_args = gpu_resources.create_buffer(
            24,
            "indirect",
            STORAGE_BUFFER_USAGES | wgpu::BufferUsages::INDIRECT,
        );
        gpu_resources.create_bind_group(
            "indirect_args",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: indirect_args.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: gbuffer.gbuffer_params_buffer.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
                Binding::Buffer {
                    binding: 2,
                    handle: patch_buffers.patch_queue.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                    offset: 0,
                },
            ],
        );
        let pipelines = Pipelines::new(device, gpu_resources, surface_format, screen_size);
        return RenderResources {
            pipelines,
            gbuffer,
            indirect_args,
            globals,
            patch_buffers,
        };
    }
}

#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GlobalsUniform {
    pub light_dir: [f32; 4],
    pub world_buffer_origin: [f32; 4],
    pub aspect_ratio: f32,
    pub chunk_render_distance: i32,
    pub dt: f32,
    pub frame: u32,
}

impl GlobalsUniform {
    pub fn new(screen_width: u32, screen_height: u32, light_dir: Vec3) -> GlobalsUniform {
        let world_buffer_origin = WORLD_BUFFER_ORIGIN.as_vec3().extend(0.0).to_array();
        return GlobalsUniform {
            aspect_ratio: screen_width as f32 / screen_height as f32,
            chunk_render_distance: RENDER_DISTANCE as i32,
            world_buffer_origin,
            frame: 0,
            light_dir: light_dir.extend(0.0).to_array(),
            dt: 0.0,
        };
    }

    pub fn update(&mut self, dt: f32, frame: u32) {
        self.dt = dt;
        self.frame = frame;
    }
}
pub struct Globals {
    pub uniform: GlobalsUniform,
    pub buffer_handle: BufferHandle,
}

impl Globals {
    pub fn new(
        screen_width: u32,
        screen_height: u32,
        light_dir: Vec3,
        gpu_resources: &mut GpuResources,
    ) -> Globals {
        let buffer_handle = gpu_resources.create_buffer(
            std::mem::size_of::<GlobalsUniform>() as u64,
            "globals",
            UNIFORM_BUFFER_USAGES,
        );
        let uniform = GlobalsUniform::new(screen_width, screen_height, light_dir);
        gpu_resources.write_buffer(&buffer_handle, bytemuck::cast_slice(&[uniform]), 0);
        return Globals {
            uniform,
            buffer_handle,
        };
    }
    pub fn update(&mut self, gpu_resources: &GpuResources, dt: f32, frame: u32) {
        self.uniform.update(dt, frame);
        gpu_resources.write_buffer(
            &self.buffer_handle,
            bytemuck::cast_slice(&[self.uniform]),
            0,
        );
    }
}

#[repr(C)]
#[derive(Debug, bytemuck::Pod, bytemuck::Zeroable, Clone, Copy)]
struct GBufferParams {
    hashmap_size: u32,
    queue_count: u32,
    _padding: [u32; 2],
}

pub struct Gbuffer {
    pub hashmap_keys: BufferHandle,
    pub hashmap_values: BufferHandle,
    pub gbuffer_params_buffer: BufferHandle,
    pub hashmap_idx: TextureResource,
    pub queue: BufferHandle,
    pub depth_tex: TextureResource,
    gbuffer_params: GBufferParams,
}

impl Gbuffer {
    pub fn new(gpu_resources: &mut GpuResources, screen_size: (u32, u32)) -> Gbuffer {
        let hashmap_size = screen_size.0 * screen_size.1 * 2;
        let hashmap_idx = gpu_resources.create_texture(screen_size, wgpu::TextureFormat::R32Uint);
        let hashmap_keys =
            gpu_resources.create_buffer(hashmap_size as u64 * 4, "hashmap", STORAGE_BUFFER_USAGES);
        let hashmap_values = gpu_resources.create_buffer(
            hashmap_size as u64 * 16,
            "hashmap_values",
            STORAGE_BUFFER_USAGES,
        );
        let gbuffer_params = GBufferParams {
            hashmap_size,
            queue_count: 0,
            _padding: [0; 2],
        };
        let gbuffer_params_handle = gpu_resources.create_buffer(
            std::mem::size_of::<GBufferParams>() as u64,
            "gbuffer_params",
            STORAGE_BUFFER_USAGES,
        );
        gpu_resources.write_buffer(
            &gbuffer_params_handle,
            bytemuck::cast_slice(&[gbuffer_params]),
            0,
        );
        let voxel_queue =
            gpu_resources.create_buffer(hashmap_size as u64 * 16, "queue", STORAGE_BUFFER_USAGES);
        let depth_tex = gpu_resources.create_texture(
            (screen_size.0 / 2, screen_size.1 / 2),
            wgpu::TextureFormat::R32Float,
        );
        gpu_resources.create_bind_group(
            "depth_tex",
            vec![Binding::Texture {
                binding: 0,
                handle: depth_tex.texture_view_handle.clone(),
                format: wgpu::TextureFormat::R32Float,
                bind_type: TextureBindingType::Storage,
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
            }],
        );

        return Gbuffer {
            hashmap_keys,
            hashmap_values,
            queue: voxel_queue,
            hashmap_idx,
            gbuffer_params_buffer: gbuffer_params_handle,
            gbuffer_params,
            depth_tex,
        };
    }

    pub fn clear(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        gpu_resources: &mut GpuResources,
    ) {
        let hashmap_keys = gpu_resources.get_buffer(&self.hashmap_keys);
        let gbuffer_params = gpu_resources.get_buffer(&self.gbuffer_params_buffer);
        self.gbuffer_params.queue_count = 0;
        encoder.clear_buffer(hashmap_keys, 0, None);
        queue.write_buffer(
            gbuffer_params,
            0,
            bytemuck::cast_slice(&[self.gbuffer_params]),
        );
    }
}
