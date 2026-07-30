use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use glam::{IVec3, Vec3};
use winit::{event::MouseButton, window::Window};

use crate::{
    bindings::{GBuffer, Globals, SpatialHash},
    camera::{Camera, CameraController},
    gui::Gui,
    input::InputState,
    model::PaletteEntry,
    renderer::{
        pipelines::{ComputePipeline, RenderPipeline},
        renderer_context::RenderContext,
        resources::{
            Binding, BufferHandle, GpuResources, STORAGE_BUFFER_USAGES, TextureBindingType,
        },
        shaders::{
            BLIT_SHADER, INDIRECT_ARGS_BUILDER, compose_geometry_pass, compose_shade_voxel_pass,
        },
    },
    scene::create_scene,
    voxel::world::WorldMap,
};

pub const WORLD_BUFFER_ORIGIN: IVec3 = IVec3 {
    x: -4,
    y: -4,
    z: -4,
};

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 60);

struct Pipelines {
    geometry: ComputePipeline,
    indirect_args_preparation: ComputePipeline,
    shade_voxel: ComputePipeline,
    blit: RenderPipeline,
}

impl Pipelines {
    pub fn new(
        device: &wgpu::Device,
        gpu_resources: &GpuResources,
        surface_format: wgpu::TextureFormat,
        screen_size: (u32, u32),
    ) -> Pipelines {
        let geometry = ComputePipeline::new(
            device,
            compose_geometry_pass(),
            "compute",
            &["globals", "storage", "gbuffer"],
            &gpu_resources,
            (screen_size.0 / 8, screen_size.1 / 8, 1),
        );
        let shade_voxel = ComputePipeline::new(
            &device,
            compose_shade_voxel_pass(),
            "hashmap_shader",
            &["globals", "storage", "gbuffer"],
            &gpu_resources,
            (screen_size.0 / 8, screen_size.1 / 8, 1),
        );
        let blit = RenderPipeline::new(
            &device,
            BLIT_SHADER,
            "blit",
            &["blit_bg", "globals"],
            &gpu_resources,
            surface_format,
        );
        let indirect_args_preparation = ComputePipeline::new(
            &device,
            INDIRECT_ARGS_BUILDER,
            "indirect_prepare_shader",
            &["indirect_args"],
            &gpu_resources,
            (1, 1, 1),
        );
        return Pipelines {
            geometry,
            indirect_args_preparation,
            shade_voxel,
            blit,
        };
    }
}

struct RenderResources {
    pipelines: Pipelines,
    gbuffer: GBuffer,
    spatial_hash: SpatialHash,
    indirect_args: BufferHandle,
    globals: Globals,
}

impl RenderResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu_resources: &mut GpuResources,
        screen_size: (u32, u32),
        surface_format: wgpu::TextureFormat,
        camera_handle: BufferHandle,
        world_map: &WorldMap,
        palette_handle: BufferHandle,
    ) -> RenderResources {
        let globals = Globals::new(
            screen_size.0,
            screen_size.1,
            Vec3::new(-1.1, -1.1, -1.1),
            device,
            gpu_resources,
            queue,
        );
        gpu_resources.create_bind_group(
            device,
            "globals",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: camera_handle,
                    buffer_type: wgpu::BufferBindingType::Uniform,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: globals.buffer_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Uniform,
                },
            ],
        );
        let gbuffer = GBuffer::new(&device, gpu_resources, (screen_size.0, screen_size.1));
        let spatial_hash = SpatialHash::new(&device, &queue, gpu_resources, 1920 * 1080 * 4);
        gpu_resources.create_bind_group(
            &device,
            "gbuffer",
            vec![
                Binding::Texture {
                    binding: 0,
                    handle: gbuffer.albedo.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    bind_type: TextureBindingType::Storage,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Texture {
                    binding: 1,
                    handle: gbuffer.normals.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::Rgba8Snorm,
                    bind_type: TextureBindingType::Storage,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Texture {
                    binding: 2,
                    handle: gbuffer.hashmap_idx.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Uint,
                    bind_type: TextureBindingType::Storage,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Buffer {
                    binding: 3,
                    handle: spatial_hash.hashmap_keys.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                },
                Binding::Buffer {
                    binding: 4,
                    handle: spatial_hash.hashmap_values.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                },
                Binding::Buffer {
                    binding: 5,
                    handle: spatial_hash.queue.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                },
                Binding::Buffer {
                    binding: 6,
                    handle: spatial_hash.queue_count.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                },
            ],
        );
        gpu_resources.create_bind_group(
            &device,
            "blit_bg",
            vec![
                Binding::Texture {
                    binding: 0,
                    handle: gbuffer.albedo.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    bind_type: TextureBindingType::Texture,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Texture {
                    binding: 1,
                    handle: gbuffer.normals.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::Rgba8Snorm,
                    bind_type: TextureBindingType::Texture,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                Binding::Texture {
                    binding: 2,
                    handle: gbuffer.hashmap_idx.texture_view_handle.clone(),
                    format: wgpu::TextureFormat::R32Uint,
                    bind_type: TextureBindingType::Texture,
                    sample_type: wgpu::TextureSampleType::Uint,
                },
                Binding::Buffer {
                    binding: 3,
                    handle: spatial_hash.hashmap_keys.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 4,
                    handle: spatial_hash.hashmap_values.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 5,
                    handle: spatial_hash.hashmap_size.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
            ],
        );
        let indirect_args = gpu_resources.create_buffer(
            device,
            12,
            "indirect",
            STORAGE_BUFFER_USAGES | wgpu::BufferUsages::INDIRECT,
        );
        gpu_resources.create_bind_group(
            device,
            "indirect_args",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: indirect_args.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                },
                Binding::Buffer {
                    binding: 1,
                    handle: spatial_hash.queue_count.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
            ],
        );
        gpu_resources.create_bind_group(
            device,
            "storage",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: world_map.map_buffer_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 1,
                    handle: world_map.brick_buffer.handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 2,
                    handle: world_map.voxel_buffer.handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 3,
                    handle: palette_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 4,
                    handle: world_map.chunk_buffer.handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
            ],
        );
        let pipelines = Pipelines::new(device, gpu_resources, surface_format, screen_size);
        return RenderResources {
            pipelines,
            gbuffer,
            spatial_hash,
            indirect_args,
            globals,
        };
    }
}

pub struct State {
    pub window: Arc<Window>,
    pub input_state: InputState,
    render_context: RenderContext,
    camera: Camera,
    last_updated: Instant,
    gui: Gui,
    time_accum: Duration,
    camera_controller: CameraController,
    world: WorldMap,
    render_resources: RenderResources,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        let input_state = InputState::new();
        let mut render_context = RenderContext::new(window.clone()).await;
        let gui = Gui::new(window.clone(), &render_context);
        let camera = Camera::new(
            Vec3::new(1.5, -3.0, -1.0),
            &render_context.device,
            &mut render_context.gpu_resources,
        );
        let camera_controller = CameraController::new(camera.clone());
        let screen_size = window.inner_size();
        let mut world_map =
            WorldMap::new(&render_context.device, &mut render_context.gpu_resources);
        let palette = create_scene(&mut world_map, camera.origin, camera.forward);
        let palette_buffer_handle = render_context.gpu_resources.create_buffer(
            &render_context.device,
            std::mem::size_of::<PaletteEntry>() as u64 * 500,
            "palette_buffer",
            STORAGE_BUFFER_USAGES,
        );
        render_context.gpu_resources.write_buffer(
            &render_context.queue,
            &palette_buffer_handle,
            bytemuck::cast_slice(&palette),
        );
        world_map.build_map(
            WORLD_BUFFER_ORIGIN.div_euclid(IVec3::splat(4)),
            &render_context.gpu_resources,
            &render_context.queue,
        );

        let render_resources = RenderResources::new(
            &render_context.device,
            &render_context.queue,
            &mut render_context.gpu_resources,
            screen_size.into(),
            render_context.surface_format,
            camera.buffer_handle.clone(),
            &world_map,
            palette_buffer_handle,
        );

        let state = State {
            camera,
            window,
            render_context,
            last_updated: Instant::now(),
            gui,
            time_accum: Duration::ZERO,
            input_state,
            camera_controller,
            world: world_map,
            render_resources,
        };
        return state;
    }

    pub fn fixed_step_update(&mut self) {
        self.camera_controller.update_camera(
            &mut self.camera,
            &self.input_state,
            FRAME_TIME.as_secs_f32(),
        );
        self.camera.update_buffer(
            self.camera.uniform,
            &self.render_context.queue,
            &self.render_context.gpu_resources,
        );
        if self.input_state.mouse_buttons.contains(&MouseButton::Left) {
            self.world
                .cast_ray(self.camera.origin, self.camera.forward, true);
        }
        if self.input_state.mouse_buttons.contains(&MouseButton::Right) {
            self.world
                .cast_ray(self.camera.origin, self.camera.forward, false);
        }
        self.world.update(
            &self.render_context.queue,
            &mut self.render_context.gpu_resources,
        );
    }

    pub fn interpolate(&mut self, time_alpha: f32) {
        let interpolated_camera = self.camera_controller.interpolate(&self.camera, time_alpha);
        self.camera.update_buffer(
            interpolated_camera.uniform,
            &self.render_context.queue,
            &self.render_context.gpu_resources,
        );
    }

    pub fn update(&mut self) {
        let mut delta = self.last_updated.elapsed();
        self.last_updated = Instant::now();
        if delta > Duration::from_millis(250) {
            delta = Duration::from_millis(250);
        };
        self.time_accum += delta;
        while self.time_accum > FRAME_TIME {
            self.time_accum -= FRAME_TIME;
            self.fixed_step_update();
            self.input_state.clear();
        }
        let time_alpha = f32::clamp(
            self.time_accum.as_secs_f32() / FRAME_TIME.as_secs_f32(),
            0.0,
            1.0,
        );
        self.interpolate(time_alpha);
        self.render(delta.as_secs_f32());
    }

    pub fn render(&mut self, delta_time: f32) {
        let surface_texture = match self.render_context.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_texture) => surface_texture,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
                self.render_context.configure_surface();
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation => {
                panic!();
            }
        };
        let texture_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor {
                format: Some(self.render_context.surface_format),
                ..Default::default()
            });
        let mut encoder = self
            .render_context
            .device
            .create_command_encoder(&Default::default());
        self.render_resources
            .spatial_hash
            .clear(&mut encoder, &mut self.render_context.gpu_resources);
        {
            let mut compute_pass = &mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            self.render_resources.pipelines.geometry.compute(
                &mut compute_pass,
                self.render_resources.pipelines.geometry.work_groups,
                &self.render_context.gpu_resources,
            );
            self.render_resources
                .pipelines
                .indirect_args_preparation
                .compute(
                    &mut compute_pass,
                    (1, 1, 1),
                    &self.render_context.gpu_resources,
                );
            self.render_resources
                .pipelines
                .shade_voxel
                .compute_indirect(
                    &mut compute_pass,
                    &self.render_context.gpu_resources,
                    self.render_resources.indirect_args.clone(),
                );
        }
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &texture_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.2,
                            b: 0.3,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.render_resources
                .pipelines
                .blit
                .draw(&mut render_pass, &self.render_context.gpu_resources);
        }
        self.gui.render(
            self.window.clone(),
            &self.render_context,
            &mut encoder,
            &texture_view,
            delta_time,
        );
        self.render_context.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        surface_texture.present();
    }
}
