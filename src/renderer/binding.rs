use crate::{
    camera::Camera, renderer::renderer_context::RenderContext, state::WORLD_BUFFER_ORIGIN,
    voxel::chunk::RENDER_DISTANCE,
};
use glam::Vec3;
use wgpu::{BindGroupLayout, util::DeviceExt, wgc::device};
use wgpu::BindGroupEntry;

pub struct Bindings {
    pub storage_buffers: Binding,
    pub globals: Binding,
    pub pallete: Binding,
}

pub struct BindLayouts {
    pub base_uniform_layout: wgpu::BindGroupLayout,
    pub base_storage_layout: wgpu::BindGroupLayout,
    pub storage_buffers: wgpu::BindGroupLayout,
}

impl BindLayouts {
    pub fn new(device: &wgpu::Device) -> BindLayouts {
        let base_uniform_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Globals uniform layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let base_storage_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Base storage layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let storage_buffers = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("storage_buffers"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        return BindLayouts {
            base_uniform_layout,
            base_storage_layout,
            storage_buffers,
        };
    }
}

pub struct Texture {
    pub texture: wgpu::Texture,
    pub texture_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl Texture {
    pub fn new(render_context: &RenderContext, size: (u32, u32)) -> Texture {
        let texture_size = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let texture = render_context
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: texture_size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::all(),
                view_formats: &[],
            });
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = render_context
            .device
            .create_sampler(&wgpu::SamplerDescriptor {
                label: None,
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Nearest,
                mipmap_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            });
        return Texture {
            texture,
            texture_view,
            sampler,
        };
    }
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub buffers: Vec<wgpu::Buffer>,
    pub texture_views: Vec<wgpu::TextureView>,
    pub texture_samplers: Vec<wgpu::Sampler>,
}

pub enum BindingType {
    Uniform,
    Storage,
}

impl Binding {
    pub fn new_texture_binding(
        device: &wgpu::Device,
        texture: &wgpu::Texture,
        bind_group_layout: wgpu::BindGroupLayout,
    ) -> Binding {
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        return Binding {
            bind_group,
            bind_group_layout,
            buffers: vec![],
            texture_views: vec![texture_view],
            texture_samplers: vec![sampler],
        };
    }

    pub fn new_multi_entry_texture_bind(
        device: &wgpu::Device,
        textures: Vec<wgpu::Texture>,
        bind_group_layout: wgpu::BindGroupLayout,
    ) -> Binding {
        let mut texture_views: Vec<wgpu::TextureView> = Vec::new();
        let mut texture_samplers: Vec<wgpu::Sampler> = Vec::new();
        for texture in textures.iter() {
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: None,
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Nearest,
                mipmap_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            });
            texture_views.push(view);
            texture_samplers.push(sampler)
        }
        let mut bind_group_entires: Vec<wgpu::BindGroupEntry> = Vec::new();
        for i in 0..textures.len() {
            bind_group_entires.push(BindGroupEntry {
                binding: (i as u32) * 2,
                resource: wgpu::BindingResource::TextureView(&texture_views[i]),
            });
            bind_group_entires.push(BindGroupEntry {
                binding: (i as u32) * 2 + 1,
                resource: wgpu::BindingResource::Sampler(&texture_samplers[i]),
            });
        }
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &bind_group_entires,
        });
        return Binding {
            bind_group,
            bind_group_layout,
            texture_views,
            texture_samplers,
            buffers: Vec::new(),
        };
    }

    pub fn new_buffer_bind(
        device: &wgpu::Device,
        buffer_size: u64,
        bind_group_layout: &wgpu::BindGroupLayout,
        binding_type: BindingType,
        label: &str,
    ) -> Binding {
        let buffer_usages = match binding_type {
            BindingType::Uniform => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            BindingType::Storage => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: buffer_size,
            usage: buffer_usages,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        return Binding {
            bind_group,
            buffers: vec![buffer],
            bind_group_layout: bind_group_layout.clone(),
            texture_views: vec![],
            texture_samplers: vec![],
        };
    }
    pub fn new_buffer_bind_init(
        device: &wgpu::Device,
        resource: &[u8],
        bind_group_layout: &wgpu::BindGroupLayout,
        binding_type: BindingType,
    ) -> Binding {
        let binding_usages = match binding_type {
            BindingType::Uniform => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            BindingType::Storage => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        };
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: resource,
            usage: binding_usages,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        return Binding {
            bind_group,
            buffers: vec![buffer],
            bind_group_layout: bind_group_layout.clone(),
            texture_views: vec![],
            texture_samplers: vec![],
        };
    }

    pub fn update(&mut self, resources: Vec<&[u8]>, queue: &wgpu::Queue) {
        for (bind_idx, resource) in resources.iter().enumerate() {
            queue.write_buffer(&self.buffers[bind_idx], 0, resource);
        }
    }

    pub fn update_buffer_entry(&mut self, bind_idx: usize, resource: &[u8], queue: &wgpu::Queue) {
        queue.write_buffer(&self.buffers[bind_idx], 0, resource);
    }

    pub fn new_multi_entry_buffer_bind(
        device: &wgpu::Device,
        buffer_sizes: Vec<u64>,
        bind_group_layout: &wgpu::BindGroupLayout,
        binding_types: &[BindingType],
        bind_name: &str,
    ) -> Binding {
        let mut buffers: Vec<wgpu::Buffer> = Vec::new();
        for (binding_idx, buffer_size) in buffer_sizes.iter().enumerate() {
            let buffer_usages = match binding_types[binding_idx] {
                BindingType::Uniform => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                BindingType::Storage => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            };
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&binding_idx.to_string()),
                size: *buffer_size,
                usage: buffer_usages,
                mapped_at_creation: false,
            });
            buffers.push(buffer);
        }

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(bind_name),
            layout: bind_group_layout,
            entries: &buffers
                .iter()
                .enumerate()
                .map(|(bind_idx, buffer)| wgpu::BindGroupEntry {
                    binding: bind_idx as u32,
                    resource: buffer.as_entire_binding(),
                })
                .collect::<Vec<BindGroupEntry>>(),
        });
        return Binding {
            bind_group,
            bind_group_layout: bind_group_layout.clone(),
            buffers,
            texture_views: vec![],
            texture_samplers: vec![],
        };
    }
    pub fn new_multi_entry_buffer_bind_init(
        device: &wgpu::Device,
        resources: Vec<&[u8]>,
        bind_group_layout: &wgpu::BindGroupLayout,
        binding_types: &[BindingType],
        bind_name: &str,
    ) -> Binding {
        let mut buffers: Vec<wgpu::Buffer> = Vec::new();
        for (binding_idx, resource) in resources.iter().enumerate() {
            let binding_usages = match binding_types[binding_idx] {
                BindingType::Uniform => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                BindingType::Storage => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            };
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&binding_idx.to_string()),
                contents: resource,
                usage: binding_usages,
            });
            buffers.push(buffer);
        }

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(bind_name),
            layout: bind_group_layout,
            entries: &buffers
                .iter()
                .enumerate()
                .map(|(bind_idx, buffer)| wgpu::BindGroupEntry {
                    binding: bind_idx as u32,
                    resource: buffer.as_entire_binding(),
                })
                .collect::<Vec<BindGroupEntry>>(),
        });
        return Binding {
            bind_group,
            bind_group_layout: bind_group_layout.clone(),
            buffers,
            texture_views: vec![],
            texture_samplers: vec![],
        };
    }
}

#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Globals {
    pub camera_origin: [f32; 4],
    pub camera_front: [f32; 4],
    pub camera_up: [f32; 4],
    pub camera_right: [f32; 4],
    pub world_buffer_origin: [f32; 4],
    pub aspect_ratio: f32,
    pub chunk_render_distance: f32,
    pub padding: [u32;2],
}

impl Globals {
    pub fn update_camera(&mut self, camera: &Camera) {
        self.camera_origin = camera.origin.extend(0.0).to_array();
        self.camera_front = camera.forward.extend(0.0).to_array();
        self.camera_up = camera.up.extend(0.0).to_array();
        self.camera_right = camera.right.extend(0.0).to_array();
    }

    pub fn new(camera: &Camera, screen_width: u32, screen_height: u32) -> Globals {
        // let world_buffer_origin = (Vec3::ZERO - (RENDER_DISTANCE) as f32 ).extend(0.0).to_array();
        let world_buffer_origin = WORLD_BUFFER_ORIGIN.as_vec3().extend(0.0).to_array();
        //(camera.origin.extend(0.0) - (RENDER_DISTANCE * 4) as f32).to_array();
        return Globals {
            camera_origin: camera.origin.extend(0.0).to_array(),
            camera_front: camera.forward.extend(0.0).to_array(),
            camera_up: camera.up.extend(0.0).to_array(),
            camera_right: camera.right.extend(0.0).to_array(),
            aspect_ratio: screen_width as f32 / screen_height as f32,
            chunk_render_distance: RENDER_DISTANCE as f32,
            world_buffer_origin,
            padding: [0, 0],
        };
    }
}

#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Lights {
    pub dir: [f32; 4],
}

impl Lights {
    pub fn new(dir: Vec3) -> Lights {
        return Lights {
            dir: dir.extend(0.0).to_array(),
        };
    }
}
