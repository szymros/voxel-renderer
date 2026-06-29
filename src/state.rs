use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use glam::{IVec3, Vec2, Vec3, Vec4};
use winit::window::Window;

use crate::{
    camera::{Camera, CameraController},
    gui::Gui,
    input::InputState,
    renderer::{
        binding::{BindLayouts, Binding, BindingType, Bindings, Globals, Lights},
        pipelines::{MainPipeline, PipelineSt},
        renderer_context::RenderContext,
    },
    scene::create_scene,
    voxel::chunk::{RENDER_DISTANCE, WorldMap},
};

pub const WORLD_BUFFER_ORIGIN: IVec3 = IVec3 {
    x: -4,
    y: -4,
    z: -4,
};

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 60);

pub struct State {
    pub window: Arc<Window>,
    pub render_context: RenderContext,
    pub globals: Globals,
    pub camera: Camera,
    pub main_pipeline: MainPipeline,
    pub last_updated: Instant,
    pub lights: Lights,
    pub gui: Gui,
    pub bindings: Bindings,
    pub bind_layouts: BindLayouts,
    time_accum: Duration,
    pub input_state: InputState,
    pub camera_controller: CameraController,
    // pub pipeline: PipelineSt,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        let input_state = InputState::new();
        let render_context = RenderContext::new(window.clone()).await;
        let gui = Gui::new(window.clone(), &render_context);
        let camera = Camera::new(Vec3::new(1.5, -3.0, -1.0));
        let camera_controller = CameraController::new(camera.clone());
        let screen_size = window.inner_size();
        let globals = Globals::new(&camera, screen_size.width, screen_size.height);
        let lights = Lights::new(Vec3::new(-1.0, -1.0, -1.0));
        let mut world_map = WorldMap::new();
        let pallete = create_scene(&mut world_map, camera.origin, camera.forward);
        let bind_layouts = BindLayouts::new(&render_context.device);
        let (chunk_buffer, brick_buffer, voxel_buffer) =
            world_map.build_buffers(WORLD_BUFFER_ORIGIN);

        let storage_buffers = Binding::new_multi_entry_buffer_bind_init(
            &render_context.device,
            vec![
                bytemuck::cast_slice(&chunk_buffer),
                bytemuck::cast_slice(&brick_buffer),
                bytemuck::cast_slice(&voxel_buffer),
            ],
            &bind_layouts.storage_buffers,
            &[
                BindingType::Storage,
                BindingType::Storage,
                BindingType::Storage,
            ],
            &"1",
        );

        let globals_bind = Binding::new_multi_entry_buffer_bind_init(
            &render_context.device,
            vec![
                bytemuck::cast_slice(&[globals]),
                bytemuck::cast_slice(&[lights]),
            ],
            &bind_layouts.base_uniform_layout,
            &[BindingType::Uniform, BindingType::Uniform],
            &"bind",
        );
        let pallete_bind = Binding::new_buffer_bind_init(
            &render_context.device,
            bytemuck::cast_slice(&pallete),
            &bind_layouts.base_storage_layout,
            BindingType::Storage,
        );
        let bindings = Bindings {
            storage_buffers,
            globals: globals_bind,
            pallete: pallete_bind,
        };
        let main_pipeline = MainPipeline::new(&render_context, "", &bindings);

        println!("globals {:?}", globals.world_buffer_origin);
        println!("camera origin {:?}", globals.camera_origin);
        let world_buffer_origin = (Vec3::ZERO - (RENDER_DISTANCE) as f32)
            .extend(0.0)
            .to_array();
        println!("world origin  {:?}", world_buffer_origin);
        println!(
            "camera - world buffer origin {:?}",
            (Vec4::from_array(globals.camera_origin)).floor()
                - Vec4::from_array(world_buffer_origin)
        );

        let state = State {
            camera,
            window,
            render_context,
            globals,
            main_pipeline,
            last_updated: Instant::now(),
            gui,
            lights,
            bindings,
            bind_layouts,
            time_accum: Duration::ZERO,
            input_state,
            camera_controller,
        };
        return state;
    }

    pub fn fixed_step_update(&mut self) {
        self.camera_controller.update_camera(
            &mut self.camera,
            &self.input_state,
            FRAME_TIME.as_secs_f32(),
        );
        self.update_camera_uniform(self.camera);
    }

    pub fn interpolate(&mut self, time_alpha: f32) {
        let interpolated_camera = self.camera_controller.interpolate(&self.camera, time_alpha);
        self.update_camera_uniform(interpolated_camera);
    }

    pub fn update_camera_uniform(&mut self, camera: Camera) {
        self.globals.update_camera(&camera);
        self.bindings.globals.update_buffer_entry(
            0,
            bytemuck::cast_slice(&[self.globals]),
            &self.render_context.queue,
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
            self.main_pipeline.draw(&mut render_pass, &self.bindings);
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
