use std::sync::Arc;

use wgpu::{BackendOptions, Backends, InstanceFlags, MemoryBudgetThresholds};
use winit::window::Window;

use crate::renderer::resources::GpuResources;

pub struct RenderContext {
    pub window: Arc<Window>,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub surface: wgpu::Surface<'static>,
    pub surface_format: wgpu::TextureFormat,
    pub gpu_resources: GpuResources,
}

impl RenderContext {
    pub async fn new(window: Arc<Window>) -> RenderContext {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: Backends::VULKAN,
            flags: InstanceFlags::default(),
            memory_budget_thresholds: MemoryBudgetThresholds::default(),
            backend_options: BackendOptions::default(),
            display: None,
        });
        println!("instance {:?}", instance);
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptionsBase {
                ..Default::default()
            })
            .await
            .unwrap();
        println!("adapter {:?}", adapter);
        let info = adapter.get_info();
        println!("info {:?}", info);
        let (device, queue) = adapter
            .request_device(&wgpu::wgt::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    max_storage_buffers_per_shader_stage: 16,
                    max_buffer_size: 1024 * 1024 * 512,
                    max_storage_buffer_binding_size: 1024 * 1024 * 512,
                    ..Default::default()
                },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .unwrap();
        let device_arc = Arc::new(device);
        let queue_arc = Arc::new(queue);
        let surface = instance.create_surface(window.clone()).unwrap();
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps.formats[0];
        let gpu_resources = GpuResources::new(device_arc.clone(), queue_arc.clone());
        let context = RenderContext {
            window,
            device: device_arc,
            queue: queue_arc,
            surface,
            surface_format,
            gpu_resources,
        };
        context.configure_surface();
        return context;
    }

    pub fn configure_surface(&self) {
        let size = self.window.inner_size();
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.surface_format,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![self.surface_format.add_srgb_suffix()],
            color_space: wgpu::SurfaceColorSpace::Srgb,
        };
        self.surface.configure(&self.device, &surface_config);
    }
}
