use crate::renderer::binding::{BindLayoutManager, BindManager};

pub struct RenderContext {
    pub window: std::sync::Arc<winit::window::Window>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub surface_format: wgpu::TextureFormat,
    pub bind_manager: BindManager,
    pub bind_layout_manager: BindLayoutManager,
}

impl RenderContext {
    pub async fn new(window: std::sync::Arc<winit::window::Window>) -> RenderContext {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        println!("instance {:?}", instance);
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptionsBase::default())
            .await
            .unwrap();
        println!("adapter {:?}", adapter);
        let info = adapter.get_info();
        println!("info {:?}", info);
        let (device, queue) = adapter
            .request_device(&wgpu::wgt::DeviceDescriptor::default())
            .await
            .unwrap();
        println!("device {:?}", device);
        let surface = instance.create_surface(window.clone()).unwrap();
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps.formats[0];
        let bind_manager = BindManager::new();
        let bind_layout_manager = BindLayoutManager::new(&device);
        let context = RenderContext {
            window,
            device,
            queue,
            surface,
            surface_format,
            bind_manager,
            bind_layout_manager,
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
        };
        self.surface.configure(&self.device, &surface_config);
    }
}
