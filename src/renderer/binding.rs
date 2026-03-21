use crate::{camera::Camera, renderer::binding, voxel::chunk::RENDER_DISTANCE};
use std::any::type_name;
use std::collections::HashMap;
use wgpu::{BindGroupEntry, BindGroupLayout, util::DeviceExt, wgc::device};

pub struct BindManager {
    pub bindings: HashMap<&'static str, Binding>,
}

impl BindManager {
    pub fn new() -> BindManager {
        return BindManager {
            bindings: HashMap::new(),
        };
    }

    pub fn create_binding<T: bytemuck::Pod + bytemuck::Zeroable>(
        &mut self,
        device: &wgpu::Device,
        resource: &[T],
        layout: BindGroupLayout,
        binding_type: BindingType,
    ) {
        let binding = Binding::new(
            device,
            bytemuck::cast_slice(resource),
            &layout,
            binding_type,
        );
        self.bindings.insert(type_name::<T>(), binding);
    }

    pub fn update_binding<T: bytemuck::Pod + bytemuck::Zeroable>(
        &mut self,
        resource: T,
        queue: &wgpu::Queue,
    ) {
        let binding = self.bindings.get_mut(type_name::<T>()).unwrap();
        binding.update(vec![bytemuck::cast_slice(&[resource])], queue);
    }

    pub fn update_multi_entry_binding<T>(&mut self, resources: Vec<&[u8]>, queue: &wgpu::Queue) {
        let binding = self.bindings.get_mut(type_name::<T>()).unwrap();
        binding.update(resources, queue);
    }

    pub fn create_multi_entry_binding<T>(
        &mut self,
        device: &wgpu::Device,
        resources: Vec<&[u8]>,
        binding_types: &[BindingType],
        bind_group_layout: BindGroupLayout,
    ) {
        let binding =
            Binding::new_multi_entry(device, resources, &bind_group_layout, &binding_types);
        self.bindings.insert(type_name::<T>(), binding);
    }
}

pub struct BindLayoutManager {
    pub base_uniform_layout: wgpu::BindGroupLayout,
    pub base_storage_layout: wgpu::BindGroupLayout,
    pub storage_buffers: wgpu::BindGroupLayout,
}

impl BindLayoutManager {
    pub fn new(device: &wgpu::Device) -> BindLayoutManager {
        let base_uniform_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Base uniform layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(80),
                    },
                    count: None,
                }],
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
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
        return BindLayoutManager {
            base_uniform_layout,
            base_storage_layout,
            storage_buffers,
        };
    }
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub buffers: Vec<wgpu::Buffer>,
}

pub enum BindingType {
    Uniform,
    Storage,
}

impl Binding {
    pub fn new(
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
        };
    }

    pub fn update(&mut self, resources: Vec<&[u8]>, queue: &wgpu::Queue) {
        for (bind_idx, resource) in resources.iter().enumerate() {
            queue.write_buffer(&self.buffers[bind_idx], 0, resource);
        }
    }

    pub fn new_multi_entry(
        device: &wgpu::Device,
        resources: Vec<&[u8]>,
        bind_group_layout: &wgpu::BindGroupLayout,
        binding_types: &[BindingType],
    ) -> Binding {
        let mut buffers: Vec<wgpu::Buffer> = Vec::new();
        for (binding_idx, resource) in resources.iter().enumerate() {
            let binding_usages = match binding_types[binding_idx] {
                BindingType::Uniform => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                BindingType::Storage => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            };
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: resource,
                usage: binding_usages,
            });
            buffers.push(buffer);
        }

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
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
        };
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Globals {
    pub camera_origin: [f32; 4],
    pub camera_front: [f32; 4],
    pub camera_up: [f32; 4],
    pub camera_rigth: [f32; 4],
    pub resolution: f32,
    pub chunk_render_distance: f32,
    _padding: [f32; 2],
}

impl Globals {
    pub fn update_camera(&mut self, camera: &Camera) {
        self.camera_origin = camera.origin.extend(0.0).to_array();
        self.camera_front = camera.forward.extend(0.0).to_array();
        self.camera_up = camera.up.extend(0.0).to_array();
        self.camera_rigth = camera.right.extend(0.0).to_array();
    }

    pub fn new(camera: &Camera, screen_width: u32, screen_height: u32) -> Globals {
        return Globals {
            camera_origin: camera.origin.extend(0.0).to_array(),
            camera_front: camera.forward.extend(0.0).to_array(),
            camera_up: camera.up.extend(0.0).to_array(),
            camera_rigth: camera.right.extend(0.0).to_array(),
            resolution: screen_width as f32 / screen_height as f32,
            chunk_render_distance: RENDER_DISTANCE as f32,
            _padding: [0.0; 2],
        };
    }
}
