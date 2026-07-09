use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use glam::{IVec3, Vec3};
use winit::{event::MouseButton, window::Window};

use crate::{
    camera::{Camera, CameraController},
    gui::Gui,
    input::InputState,
    model::PalleteEntry,
    renderer::{
        binding::{Binding, Globals, STORAGE_BUFFER_USAGES},
        pipelines::Pipeline,
        renderer_context::RenderContext,
        shaders::MAIN_SHADER,
        store,
    },
    scene::create_scene,
    voxel::world::{RENDER_DISTANCE, WorldMap},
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
    pipeline: Pipeline,
    world: WorldMap,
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
        let globals = Globals::new(
            screen_size.width,
            screen_size.height,
            Vec3::new(-1.0, -1.0, -1.0),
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
        world_map.build_buffer_pool_alloc(
            WORLD_BUFFER_ORIGIN,
            &render_context.queue,
            &render_context.gpu_resources,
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
            ],
        );

        let pipeline = Pipeline::new(
            &render_context.device,
            MAIN_SHADER,
            vec!["globals".to_string(), "storage".to_string()],
            &render_context.gpu_resources,
            render_context.surface_format,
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
            pipeline,
            world: world_map,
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
        // if self.input_state.mouse_buttons.contains(&MouseButton::Right) {
        //     self.world.dda(self.camera.origin * 16.0, self.camera.forward);
        // }
        self.render(delta.as_secs_f32());
    }

    pub fn render(&mut self, delta_time: f32) {
        let surface_texture = self.render_context.surface.get_current_texture().unwrap();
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
            });
            self.pipeline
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
