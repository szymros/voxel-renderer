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
    model::PalleteEntry,
    renderer::{
        pipelines::{ComputePipeline, RenderPipeline},
        renderer_context::RenderContext,
        resources::{Binding, BufferHandle, STORAGE_BUFFER_USAGES, TextureBindingType},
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

pub struct State {
    pub window: Arc<Window>,
    render_context: RenderContext,
    globals: Globals,
    camera: Camera,
    last_updated: Instant,
    gui: Gui,
    time_accum: Duration,
    pub input_state: InputState,
    camera_controller: CameraController,
    world: WorldMap,
    compute: ComputePipeline,
    blit: RenderPipeline,
    hashmap_shader: ComputePipeline,
    indirect_prepare_shader: ComputePipeline,
    spatial_hash: SpatialHash,
    indirect: BufferHandle,
    gbuffer: GBuffer,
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
        let gbuffer = GBuffer::new(
            &render_context.device,
            &mut render_context.gpu_resources,
            (screen_size.width, screen_size.height),
        );
        let globals = Globals::new(
            screen_size.width,
            screen_size.height,
            Vec3::new(-1.1, -1.1, -1.1),
            &render_context.device,
            &mut render_context.gpu_resources,
            &render_context.queue,
        );
        render_context.gpu_resources.create_bind_group(
            &render_context.device,
            "globals",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: camera.buffer_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Uniform,
                },
                Binding::Buffer {
                    binding: 1,
                    handle: globals.buffer_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Uniform,
                },
            ],
        );
        let mut world_map =
            WorldMap::new(&render_context.device, &mut render_context.gpu_resources);
        let pallete = create_scene(&mut world_map, camera.origin, camera.forward);
        let pallete_buffer_handle = render_context.gpu_resources.create_buffer(
            &render_context.device,
            std::mem::size_of::<PalleteEntry>() as u64 * 500,
            "pallete_buffer",
            STORAGE_BUFFER_USAGES,
        );
        let pallete_buffer = render_context
            .gpu_resources
            .buffers
            .get(&pallete_buffer_handle)
            .expect("hanging buffer handle");
        render_context
            .queue
            .write_buffer(pallete_buffer, 0, bytemuck::cast_slice(&pallete));
        world_map.build_map(
            WORLD_BUFFER_ORIGIN.div_euclid(IVec3::splat(4)),
            &render_context.gpu_resources,
            &render_context.queue,
        );

        render_context.gpu_resources.create_bind_group(
            &render_context.device,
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
                    handle: pallete_buffer_handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
                Binding::Buffer {
                    binding: 4,
                    handle: world_map.chunk_buffer.handle.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
            ],
        );

        let spatial_hash = SpatialHash::new(
            &render_context.device,
            &render_context.queue,
            &mut render_context.gpu_resources,
            1920 * 1080 * 4,
        );
        let indirect = render_context.gpu_resources.create_buffer(
            &render_context.device,
            12,
            "indirect",
            STORAGE_BUFFER_USAGES | wgpu::BufferUsages::INDIRECT,
        );
        render_context.gpu_resources.create_bind_group(
            &render_context.device,
            "indirect",
            vec![
                Binding::Buffer {
                    binding: 0,
                    handle: indirect.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: false },
                },
                Binding::Buffer {
                    binding: 1,
                    handle: spatial_hash.queue_count.clone(),
                    buffer_type: wgpu::BufferBindingType::Storage { read_only: true },
                },
            ],
        );
        render_context.gpu_resources.create_bind_group(
            &render_context.device,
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
                    handle: gbuffer.depth.texture_view_handle.clone(),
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
        let compute = ComputePipeline::new(
            &render_context.device,
            compose_geometry_pass(),
            "compute",
            vec!["globals", "storage", "gbuffer"],
            &render_context.gpu_resources,
            (screen_size.width / 8, screen_size.height / 8, 1),
        );
        let hashmap_shader = ComputePipeline::new(
            &render_context.device,
            compose_shade_voxel_pass(),
            "hashmap_shader",
            vec!["globals", "storage", "gbuffer"],
            &render_context.gpu_resources,
            (screen_size.width / 8, screen_size.height / 8, 1),
        );

        render_context.gpu_resources.create_bind_group(
            &render_context.device,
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
                    handle: gbuffer.depth.texture_view_handle.clone(),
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
        let blit = RenderPipeline::new(
            &render_context.device,
            BLIT_SHADER,
            "blit",
            vec!["blit_bg", "globals"],
            &render_context.gpu_resources,
            render_context.surface_format,
        );
        let indirect_prepare_shader = ComputePipeline::new(
            &render_context.device,
            INDIRECT_ARGS_BUILDER,
            "indirect_prepare_shader",
            vec!["indirect"],
            &render_context.gpu_resources,
            (1, 1, 1),
        );

        let state = State {
            camera,
            window,
            render_context,
            globals,
            last_updated: Instant::now(),
            gui,
            time_accum: Duration::ZERO,
            input_state,
            camera_controller,
            world: world_map,
            compute,
            blit,
            hashmap_shader,
            spatial_hash,
            indirect_prepare_shader,
            indirect,
            gbuffer,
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
        self.spatial_hash
            .clear(&mut encoder, &mut self.render_context.gpu_resources);
        let texture = self
            .render_context
            .gpu_resources
            .textures
            .get(&self.gbuffer.depth.texture_handle)
            .expect("");
        let width = self.window.inner_size().width;
        let height = self.window.inner_size().height;
        let clear_size = (width * height * 4) as usize;
        self.render_context.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &vec![0u8; clear_size],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * self.window.inner_size().width),
                rows_per_image: Some(self.window.inner_size().height),
            },
            wgpu::Extent3d {
                width: self.window.inner_size().width,
                height: self.window.inner_size().height,
                depth_or_array_layers: 1,
            },
        );
        {
            let mut compute_pass = &mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            self.compute.compute(
                &mut compute_pass,
                self.compute.work_groups,
                &self.render_context.gpu_resources,
            );
            self.indirect_prepare_shader.compute(
                &mut compute_pass,
                (1, 1, 1),
                &self.render_context.gpu_resources,
            );
            self.hashmap_shader.compute_indirect(
                &mut compute_pass,
                &self.render_context.gpu_resources,
                self.indirect.clone(),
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
            self.blit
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
