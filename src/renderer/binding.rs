use std::any::type_name;
use std::collections::{HashMap, HashSet};

use crate::renderer::store::{Handle, Slab};
use crate::{state::WORLD_BUFFER_ORIGIN, voxel::world::RENDER_DISTANCE};
use glam::Vec3;

pub const UNIFORM_BUFFER_USAGES: wgpu::BufferUsages =
    wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::COPY_DST);
pub const STORAGE_BUFFER_USAGES: wgpu::BufferUsages =
    wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);

pub const MAX_STORAGE_BUFF_SIZE: u64 = 134217728;

pub type BufferHandle = Handle<wgpu::Buffer>;
pub type TextureHandle = Handle<wgpu::TextureView>;
pub type SamplerHandle = Handle<wgpu::Sampler>;
pub type LayoutHandle = Handle<wgpu::BindGroupLayout>;

pub enum Binding {
    Buffer {
        binding: u32,
        handle: BufferHandle,
        buffer_type: wgpu::BufferBindingType,
    },
    Texture {
        binding: u32,
        handle: TextureHandle,
    },
    Sampler {
        binding: u32,
        handle: SamplerHandle,
    },
}

pub struct StoredBindGroup {
    pub layout_handle: LayoutHandle,
    pub bindings: Vec<Binding>,
    pub bind_group: wgpu::BindGroup,
}

pub struct GpuResources {
    pub buffers: Slab<wgpu::Buffer>,
    pub textures: Slab<wgpu::TextureView>,
    pub samplers: Slab<wgpu::Sampler>,
    pub layouts: Slab<wgpu::BindGroupLayout>,
    pub bind_groups: HashMap<String, StoredBindGroup>,
}

impl GpuResources {
    pub fn new() -> GpuResources {
        return GpuResources {
            buffers: Slab::new(),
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

    pub fn create_texture() {
        todo!();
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
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: *buffer_type,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                Binding::Texture { binding, handle } => todo!(),
                Binding::Sampler { binding, handle } => todo!(),
            })
            .collect();
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &layout_entries,
        });
        let handle = self.layouts.insert(bind_group_layout);
        return handle;
    }

    pub fn create_bind_group(&mut self, device: &wgpu::Device, name: &str, bindings: Vec<Binding>) {
        let layout_handle = self.create_bind_group_layout(device, &bindings, name);
        let stored_bind_group = self.build_bind_group(device, name, layout_handle, bindings);
        self.bind_groups.insert(name.to_string(), stored_bind_group);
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
                    Binding::Texture { binding, handle } => {
                        let texture = self
                            .textures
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

#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GlobalsUniform {
    pub light_dir: [f32; 4],
    pub world_buffer_origin: [f32; 4],
    pub aspect_ratio: f32,
    pub chunk_render_distance: f32,
    pub padding: [u32; 2],
}

impl GlobalsUniform {
    pub fn new(screen_width: u32, screen_height: u32, light_dir: Vec3) -> GlobalsUniform {
        // let world_buffer_origin = (Vec3::ZERO - (RENDER_DISTANCE) as f32 ).extend(0.0).to_array();
        let world_buffer_origin = WORLD_BUFFER_ORIGIN.as_vec3().extend(0.0).to_array();
        //(camera.origin.extend(0.0) - (RENDER_DISTANCE * 4) as f32).to_array();
        return GlobalsUniform {
            aspect_ratio: screen_width as f32 / screen_height as f32,
            chunk_render_distance: RENDER_DISTANCE as f32,
            world_buffer_origin,
            padding: [0, 0],
            light_dir: light_dir.extend(0.0).to_array(),
        };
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
        device: &wgpu::Device,
        gpu_resources: &mut GpuResources,
        queue: &wgpu::Queue,
    ) -> Globals {
        let buffer_handle = gpu_resources.create_buffer(
            device,
            std::mem::size_of::<GlobalsUniform>() as u64,
            "globals",
            UNIFORM_BUFFER_USAGES,
        );
        let uniform = GlobalsUniform::new(screen_width, screen_height, light_dir);
        let buffer = gpu_resources
            .buffers
            .get(&buffer_handle)
            .expect("hanging buffer handle");
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(&[uniform]));
        return Globals {
            uniform,
            buffer_handle,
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
