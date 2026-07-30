use std::any::type_name;
use std::collections::{HashMap, HashSet};

use crate::renderer::store::{Handle, Slab};

pub const UNIFORM_BUFFER_USAGES: wgpu::BufferUsages =
    wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::COPY_DST);
pub const STORAGE_BUFFER_USAGES: wgpu::BufferUsages =
    wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);

pub const MAX_STORAGE_BUFF_SIZE: u64 = 134217728;

pub type BufferHandle = Handle<wgpu::Buffer>;
pub type TextureViewHandle = Handle<wgpu::TextureView>;
pub type TextureHandle = Handle<wgpu::Texture>;
pub type SamplerHandle = Handle<wgpu::Sampler>;
pub type LayoutHandle = Handle<wgpu::BindGroupLayout>;

pub enum TextureBindingType {
    Storage,
    Texture,
}

pub enum Binding {
    Buffer {
        binding: u32,
        handle: BufferHandle,
        buffer_type: wgpu::BufferBindingType,
    },
    Texture {
        binding: u32,
        handle: TextureViewHandle,
        format: wgpu::TextureFormat,
        bind_type: TextureBindingType,
        sample_type: wgpu::TextureSampleType,
    },
    Sampler {
        binding: u32,
        handle: SamplerHandle,
    },
}

pub struct BindGroupBuilder {
    bindings: Vec<Binding>,
    next_slot: u32,
}

impl BindGroupBuilder {
    pub fn new() -> BindGroupBuilder {
        return BindGroupBuilder {
            bindings: Vec::new(),
            next_slot: 0,
        };
    }

    pub fn storage_ro(mut self, buffer_handle: BufferHandle) -> BindGroupBuilder {
        self.bindings.push(Binding::Buffer {
            binding: self.next_slot,
            handle: buffer_handle.clone(),
            buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
        });
        self.next_slot += 1;
        return self;
    }

    pub fn storage_rw(mut self, buffer_handle: BufferHandle) -> BindGroupBuilder {
        self.bindings.push(Binding::Buffer {
            binding: self.next_slot,
            handle: buffer_handle.clone(),
            buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
        });
        self.next_slot += 1;
        return self;
    }

    pub fn uniform(mut self, buffer_handle: BufferHandle) -> BindGroupBuilder {
        self.bindings.push(Binding::Buffer {
            binding: self.next_slot,
            handle: buffer_handle,
            buffer_type: wgpu::BufferBindingType::Uniform,
        });
        self.next_slot += 1;
        return self;
    }

    pub fn storage_texture(
        mut self,
        texture_view_handle: TextureViewHandle,
        texture_format: wgpu::TextureFormat,
        sample_type: wgpu::TextureSampleType,
    ) -> BindGroupBuilder {
        self.bindings.push(Binding::Texture {
            binding: self.next_slot,
            handle: texture_view_handle.clone(),
            format: texture_format,
            bind_type: TextureBindingType::Storage,
            sample_type,
        });
        self.next_slot += 1;
        return self;
    }

    pub fn texture(
        mut self,
        texture_view_handle: TextureViewHandle,
        texture_format: wgpu::TextureFormat,
        sample_type: wgpu::TextureSampleType,
    ) -> BindGroupBuilder {
        self.bindings.push(Binding::Texture {
            binding: self.next_slot,
            handle: texture_view_handle.clone(),
            format: texture_format,
            bind_type: TextureBindingType::Texture,
            sample_type,
        });
        self.next_slot += 1;
        return self;
    }

    pub fn build(
        self,
        device: &wgpu::Device,
        gpu_resources: &mut GpuResources,
        name: &'static str,
    ) {
        gpu_resources.create_bind_group(device, name, self.bindings);
    }
}

pub struct StoredBindGroup {
    pub layout_handle: LayoutHandle,
    pub bindings: Vec<Binding>,
    pub bind_group: wgpu::BindGroup,
}

pub struct GpuResources {
    pub buffers: Slab<wgpu::Buffer>,
    pub texture_views: Slab<wgpu::TextureView>,
    pub textures: Slab<wgpu::Texture>,
    pub samplers: Slab<wgpu::Sampler>,
    pub layouts: Slab<wgpu::BindGroupLayout>,
    pub bind_groups: HashMap<&'static str, StoredBindGroup>,
}

pub struct TextureResource {
    pub texture_handle: TextureHandle,
    pub texture_view_handle: TextureViewHandle,
    pub sampler_handle: SamplerHandle,
}

impl GpuResources {
    pub fn new() -> GpuResources {
        return GpuResources {
            buffers: Slab::new(),
            texture_views: Slab::new(),
            textures: Slab::new(),
            samplers: Slab::new(),
            layouts: Slab::new(),
            bind_groups: HashMap::new(),
        };
    }

    pub fn create_buffer(
        &mut self,
        device: &wgpu::Device,
        size: u64,
        label: &str,
        usage: wgpu::BufferUsages,
    ) -> BufferHandle {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        });
        let handle = self.buffers.insert(buffer);
        return handle;
    }

    pub fn write_buffer(&self, queue: &wgpu::Queue, handle: &BufferHandle, data: &[u8]) {
        let buffer = self.buffers.get(handle).expect("dangling buffer handle");
        queue.write_buffer(buffer, 0, data);
    }

    pub fn get_buffer(&self, buffer_handle: &BufferHandle) -> &wgpu::Buffer {
        return self
            .buffers
            .get(buffer_handle)
            .expect("dangling buffer handle");
    }

    pub fn create_texture(
        &mut self,
        device: &wgpu::Device,
        tex_size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> TextureResource {
        let texture_size = wgpu::Extent3d {
            width: tex_size.0,
            height: tex_size.1,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(""),
            size: texture_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[format],
        });
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: None,
            format: Some(format),
            dimension: Some(wgpu::TextureViewDimension::D2),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let texture_handle = self.textures.insert(texture);
        let texture_view_handle = self.texture_views.insert(texture_view);
        let sampler_handle = self.samplers.insert(sampler);
        return TextureResource {
            texture_handle,
            texture_view_handle,
            sampler_handle,
        };
    }

    pub fn get_texture(&self, texture_handle: &TextureHandle) -> &wgpu::Texture {
        return self
            .textures
            .get(texture_handle)
            .expect("dangling texture_handle");
    }

    pub fn get_texture_view(&self, texture_view_handle: &TextureViewHandle) -> &wgpu::TextureView {
        return self
            .texture_views
            .get(texture_view_handle)
            .expect("dangling texture_view handle");
    }

    pub fn get_sampler(&self, sampler_handle: &SamplerHandle) -> &wgpu::Sampler {
        return self
            .samplers
            .get(sampler_handle)
            .expect("dangling sampler handle");
    }

    pub fn create_bind_group_layout(
        &mut self,
        device: &wgpu::Device,
        entries: &[Binding],
        name: &str,
    ) -> LayoutHandle {
        let layout_entries: Vec<wgpu::BindGroupLayoutEntry> = entries
            .iter()
            .map(|entry| match entry {
                Binding::Buffer {
                    binding,
                    buffer_type,
                    ..
                } => wgpu::BindGroupLayoutEntry {
                    binding: *binding,
                    visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: *buffer_type,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                Binding::Texture {
                    binding,
                    format,
                    bind_type,
                    sample_type,
                    ..
                } => wgpu::BindGroupLayoutEntry {
                    binding: *binding,
                    visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT,
                    ty: match bind_type {
                        TextureBindingType::Storage => wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: *format,
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        TextureBindingType::Texture => wgpu::BindingType::Texture {
                            sample_type: *sample_type,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    },
                    count: None,
                },
                Binding::Sampler { binding, .. } => wgpu::BindGroupLayoutEntry {
                    binding: *binding,
                    visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            })
            .collect();
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &layout_entries,
        });
        let handle = self.layouts.insert(bind_group_layout);
        return handle;
    }

    pub fn create_bind_group(
        &mut self,
        device: &wgpu::Device,
        name: &'static str,
        bindings: Vec<Binding>,
    ) {
        let layout_handle = self.create_bind_group_layout(device, &bindings, name);
        let stored_bind_group = self.build_bind_group(device, name, layout_handle, bindings);
        self.bind_groups.insert(name, stored_bind_group);
    }

    pub fn build_bind_group(
        &mut self,
        device: &wgpu::Device,
        name: &str,
        layout_handle: LayoutHandle,
        bindings: Vec<Binding>,
    ) -> StoredBindGroup {
        let layout = self
            .layouts
            .get(&layout_handle)
            .expect(&format!("hanging bind layout handle for {}", name));
        let bind_group_entires: Vec<wgpu::BindGroupEntry> = bindings
            .iter()
            .map(|(entry)| -> wgpu::BindGroupEntry<'_> {
                match entry {
                    Binding::Buffer {
                        binding, handle, ..
                    } => {
                        let buffer = self
                            .buffers
                            .get(handle)
                            .expect(&format!("dangling buffer handle for {}", name));
                        wgpu::BindGroupEntry {
                            binding: *binding,
                            resource: buffer.as_entire_binding(),
                        }
                    }
                    Binding::Texture {
                        binding, handle, ..
                    } => {
                        let texture = self
                            .texture_views
                            .get(handle)
                            .expect(&format!("dangling texture handle for {}", name));
                        wgpu::BindGroupEntry {
                            binding: *binding,
                            resource: wgpu::BindingResource::TextureView(texture),
                        }
                    }
                    Binding::Sampler { binding, handle } => {
                        let sampler = self
                            .samplers
                            .get(handle)
                            .expect(&format!("dangling texture handle for {}", name));
                        wgpu::BindGroupEntry {
                            binding: *binding,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        }
                    }
                }
            })
            .collect();

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout,
            entries: &bind_group_entires,
        });
        return StoredBindGroup {
            layout_handle,
            bindings,
            bind_group,
        };
    }
}

pub struct PoolAllocBuffer<T> {
    pub data: Vec<T>,
    free_slots: HashMap<u32, Vec<u32>>,
    current_cap: u32,
    max_cap: u32,
    staged: HashSet<u32>,
    pub handle: BufferHandle,
}

impl<T: bytemuck::Pod + bytemuck::Zeroable + Clone + Copy + Default> PoolAllocBuffer<T> {
    pub fn new(
        device: &wgpu::Device,
        gpu_resources: &mut GpuResources,
        capacity: u32,
    ) -> PoolAllocBuffer<T> {
        let handle = gpu_resources.create_buffer(
            device,
            capacity as u64,
            &format!("pool_allocated_buffer_{}", type_name::<T>()),
            STORAGE_BUFFER_USAGES,
        );
        return PoolAllocBuffer {
            data: Vec::new(),
            free_slots: HashMap::new(),
            staged: HashSet::new(),
            handle,
            current_cap: 0,
            max_cap: capacity,
        };
    }

    pub fn alloc(&mut self, space: u32) -> u32 {
        let rounded_space = space.next_power_of_two();
        if let Some(idx) = self
            .free_slots
            .get_mut(&rounded_space)
            .and_then(|v| v.pop())
        {
            self.staged.insert(idx);
            return idx;
        }
        let idx = self.current_cap as u32;
        self.current_cap += rounded_space + 1;
        self.data.resize(self.current_cap as usize, T::default());
        return idx;
    }

    pub fn alloc_and_write(&mut self, data: &[T]) -> u32 {
        let idx = self.alloc(data.len() as u32);
        self.data[idx as usize..idx as usize + data.len()].copy_from_slice(data);
        return idx;
    }

    pub fn ensure_enough_cap() {
        todo!();
    }

    pub fn free(&mut self, idx: u32, space: u32) {
        let bucket = space.next_power_of_two();
        self.free_slots
            .entry(bucket)
            .and_modify(|v| v.push(idx))
            .or_insert(vec![idx]);
    }

    pub fn flush(&mut self, queue: &wgpu::Queue, gpu_resources: &GpuResources) {
        if self.current_cap > self.max_cap {
            // throw oom
            return;
        }
        gpu_resources.write_buffer(queue, &self.handle, bytemuck::cast_slice(&self.data));
    }
}
