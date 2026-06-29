use std::collections::HashMap;

#[derive(Copy, Clone)]
pub struct Handle<T> {
    index: u32,
    _marker: std::marker::PhantomData<T>,
}

pub struct Slab<T> {
    slots: Vec<Option<T>>,
    free_slots: Vec<u32>,
}

impl<T: Clone> Slab<T> {
    pub fn new() -> Slab<T> {
        return Slab {
            slots: Vec::new(),
            free_slots: Vec::new(),
        };
    }

    pub fn insert(&mut self, item: T) -> Handle<T> {
        if let Some(index) = self.free_slots.pop() {
            self.slots[index as usize] = Some(item);
            return Handle {
                index,
                _marker: Default::default(),
            };
        };
        let index = self.slots.len() as u32;
        self.slots.push(Some(item));
        return Handle {
            index,
            _marker: Default::default(),
        };
    }

    pub fn free(&mut self, handle: Handle<T>) -> Option<T> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.is_some() {
            self.free_slots.push(handle.index);
            return slot.take();
        }
        return None;
    }

    pub fn get(&self, handle: &Handle<T>) -> Option<&T> {
        let item = self.slots.get(handle.index as usize)?;
        if item.is_some() {
            return item.as_ref();
        }
        return None;
    }

    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        let item = self.slots.get_mut(handle.index as usize)?;
        if item.is_some() {
            return item.as_mut();
        }
        return None;
    }
}

pub type BufferHandle = Handle<wgpu::Buffer>;
pub type TextureHandle = Handle<wgpu::TextureView>;
pub type SamplerHandle = Handle<wgpu::Sampler>;
pub type LayoutHandle = Handle<wgpu::BindGroupLayout>;

pub enum Binding {
    Buffer { binding: u32, handle: BufferHandle },
    Texture { binding: u32, handle: TextureHandle },
    Sampler { binding: u32, handle: SamplerHandle },
}

pub struct StoredBindGroup {
  pub  layout_handle: LayoutHandle,
  pub  bindings: Vec<Binding>,
  pub  bind_group: wgpu::BindGroup,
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

    pub fn write_buffer(&mut self, queue: wgpu::Queue, handle: BufferHandle, data: &[u8]) {
        let buffer = self.buffers.get(&handle).expect("dangling buffer handle");
        queue.write_buffer(buffer, 0, data);
    }

    pub fn create_texture() {
        todo!();
    }
    pub fn create_layout() {
        todo!();
    }

    pub fn create_bind_group(
        &mut self,
        device: &wgpu::Device,
        name: &str,
        layout_handle: LayoutHandle,
        bindings: Vec<Binding>,
    ) {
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
            .map(|(entry)| match entry {
                Binding::Buffer { binding, handle } => {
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
