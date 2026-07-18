use glam::Vec3;
use wgpu::wgc::device::queue;

use crate::{
    renderer::resources::{
        BufferHandle, GpuResources, STORAGE_BUFFER_USAGES, SamplerHandle, TextureHandle,
        TextureResource, TextureViewHandle, UNIFORM_BUFFER_USAGES,
    },
    state::WORLD_BUFFER_ORIGIN,
    voxel::world::RENDER_DISTANCE,
};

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

pub struct GBuffer {
    pub albedo: TextureResource,
    pub normals: TextureResource,
    pub depth: TextureResource,
}

impl GBuffer {
    pub fn new(
        device: &wgpu::Device,
        gpu_resources: &mut GpuResources,
        screen_size: (u32, u32),
    ) -> GBuffer {
        let albedo =
            gpu_resources.create_texture(device, screen_size, wgpu::TextureFormat::Rgba8Unorm);
        let normals =
            gpu_resources.create_texture(device, screen_size, wgpu::TextureFormat::Rgba8Snorm);
        let depth = gpu_resources.create_texture(device, screen_size, wgpu::TextureFormat::R32Uint);
        return GBuffer {
            albedo,
            normals,
            depth,
        };
    }
}

pub struct SpatialHash {
    pub hashmap_keys: BufferHandle,
    pub hashmap_values: BufferHandle,
    pub hashmap_size: BufferHandle,
    pub queue: BufferHandle,
    pub queue_count: BufferHandle,
}

impl SpatialHash {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu_resources: &mut GpuResources,
        hashmap_size: u32,
    ) -> SpatialHash {
        let hashmap_keys = gpu_resources.create_buffer(
            &device,
            hashmap_size as u64 * 4,
            "hashmap",
            STORAGE_BUFFER_USAGES,
        );
        let hashmap_values = gpu_resources.create_buffer(
            &device,
            hashmap_size as u64 * 4,
            "hashmap_values",
            STORAGE_BUFFER_USAGES,
        );
        let hashmap_size_buffer =
            gpu_resources.create_buffer(device, 12, "hashmap_size", STORAGE_BUFFER_USAGES);
        gpu_resources.write_buffer(
            queue,
            &hashmap_size_buffer,
            bytemuck::cast_slice(&[hashmap_size as u32]),
        );
        let voxel_queue = gpu_resources.create_buffer(
            device,
            hashmap_size as u64 * 16,
            "queue",
            STORAGE_BUFFER_USAGES,
        );
        let voxel_queue_count =
            gpu_resources.create_buffer(device, 12, "queue_count", STORAGE_BUFFER_USAGES);

        return SpatialHash {
            hashmap_keys,
            hashmap_values,
            hashmap_size: hashmap_size_buffer,
            queue: voxel_queue,
            queue_count: voxel_queue_count,
        };
    }

    pub fn clear(&self, encoder: &mut wgpu::CommandEncoder, gpu_resources: &mut GpuResources) {
        let hashmap_keys = gpu_resources.buffers.get(&self.hashmap_keys).expect("");
        let hashmap_values = gpu_resources.buffers.get(&self.hashmap_keys).expect("");
        let hit_record_buffer = gpu_resources.buffers.get(&self.queue).expect("");
        let hit_record_counter = gpu_resources.buffers.get(&self.queue_count).expect("");
        encoder.clear_buffer(hashmap_keys, 0, None);
        encoder.clear_buffer(hashmap_values, 0, None);
        encoder.clear_buffer(hit_record_buffer, 0, None);
        encoder.clear_buffer(hit_record_counter, 0, None);
    }
}
