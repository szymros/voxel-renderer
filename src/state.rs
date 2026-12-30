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
    model::{Material, PaletteEntry, load_dot_vox_model},
    render_resources::RenderResources,
    renderer::{renderer_context::RenderContext, resources::STORAGE_BUFFER_USAGES},
    scene::Scene,
};

pub const WORLD_BUFFER_ORIGIN: IVec3 = IVec3 {
    x: -4,
    y: -4,
    z: -4,
};

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 60);

pub struct State {
    pub window: Arc<Window>,
    pub input_state: InputState,
    render_context: RenderContext,
    camera: Camera,
    last_updated: Instant,
    pub gui: Gui,
    time_accum: Duration,
    camera_controller: CameraController,
    pub render_resources: RenderResources,
    scene: Scene,
    render_gui: bool,
    frame: u32,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        let model_path = std::env::args().nth(1).unwrap_or(format!(
            "{}/{}",
            env!("CARGO_MANIFEST_DIR"),
            "cornell_box.vox".to_string()
        ));
        let input_state = InputState::new();
        let mut render_context = RenderContext::new(window.clone()).await;
        let gui = Gui::new(window.clone(), &render_context);
        let camera = Camera::new(
            Vec3::new(15.0, 15.0, 15.0),
            &mut render_context.gpu_resources,
        );
        let camera_controller = CameraController::new(camera.clone());
        let screen_size = window.inner_size();
        let mut palette = Vec::new();
        let mut light_palette = vec![PaletteEntry { color: [0.0; 4] }; 256];
        light_palette[0] = PaletteEntry {
            color: [1.0, 0.0, 0.0, 1.0],
        };
        light_palette[1] = PaletteEntry {
            color: [1.0, 1.0, 0.0, 1.0],
        };
        light_palette[2] = PaletteEntry {
            color: [1.0, 1.0, 1.0, 1.0],
        };
        palette.extend_from_slice(&light_palette);
        let mut materials = Vec::new();
        materials.push(Material {
            palette_offset: 0,
            ambient: 0.0,
            diffuse: 0.0,
            specular: 0.0,
            emissive: 0.0,
        });
        let voxel_volume = load_dot_vox_model(&model_path, &mut materials, &mut palette);
        let palette_buffer_handle = render_context.gpu_resources.create_buffer(
            16 * palette.len() as u64 + 64,
            "palette_buffer",
            STORAGE_BUFFER_USAGES,
        );
        render_context.gpu_resources.write_buffer(
            &palette_buffer_handle,
            bytemuck::cast_slice(&palette),
            0,
        );
        let material_buffer_handle = render_context.gpu_resources.create_buffer(
            64 * std::mem::size_of::<Material>() as u64,
            "material_buffer",
            STORAGE_BUFFER_USAGES,
        );
        render_context.gpu_resources.write_buffer(
            &material_buffer_handle,
            bytemuck::cast_slice(&materials),
            0,
        );
        let mut scene = Scene::new(&mut render_context.gpu_resources);
        scene.load_voxel_volume(&voxel_volume, voxel_volume.bbox.0.abs() + 64);
        scene.flush(&render_context.gpu_resources);

        let render_resources = RenderResources::new(
            &render_context.device,
            &mut render_context.gpu_resources,
            screen_size.into(),
            render_context.surface_format,
            camera.buffer_handle.clone(),
            palette_buffer_handle,
            material_buffer_handle,
            &scene,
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
            render_resources,
            scene,
            render_gui: true,
            frame: 0,
        };
        return state;
    }

    pub fn fixed_step_update(&mut self) {
        if !self.render_gui {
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
        }
        if self.input_state.mouse_buttons.contains(&MouseButton::Right) {
            self.scene
                .raycast_edit(&self.camera, true, &self.render_context.gpu_resources);
        }
        if self.input_state.mouse_buttons.contains(&MouseButton::Left) {
            self.scene
                .raycast_edit(&self.camera, false, &self.render_context.gpu_resources);
        }
        if self
            .input_state
            .mouse_buttons
            .contains(&MouseButton::Middle)
        {
            self.scene
                .add_light(self.camera.origin, &self.render_context.gpu_resources);
        }
        if self
            .input_state
            .pressed
            .contains(&winit::keyboard::KeyCode::Tab)
        {
            self.render_gui = !self.render_gui;
            self.window.set_cursor_visible(self.render_gui);
            let grab_mode = match self.render_gui {
                true => winit::window::CursorGrabMode::None,
                false => winit::window::CursorGrabMode::Confined,
            };
            self.window.set_cursor_grab(grab_mode).unwrap();
        }
        self.scene.update(&self.render_context.gpu_resources);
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
        self.frame = self.frame.overflowing_add(1).0;
        self.render_resources.globals.update(
            &self.render_context.gpu_resources,
            delta.as_secs_f32(),
            self.frame,
            Vec3::new(
                self.gui.gui_state.light_angle_x,
                self.gui.gui_state.light_angle_y,
                self.gui.gui_state.light_angle_z,
            )
            .normalize(),
        );
        self.gui.gui_state.num_bricks = self.scene.brick_buffer.data.len() as u64;
        self.gui.gui_state.num_voxels = self.scene.voxel_buffer.data.len() as u64;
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
        self.render_resources.gbuffer.clear(
            &self.render_context.queue,
            &mut encoder,
            &mut self.render_context.gpu_resources,
        );
        self.render_resources
            .patch_buffers
            .clear(&mut encoder, &self.render_context.gpu_resources);
        {
            let mut compute_pass = &mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            self.render_resources
                .pipelines
                .depth_prepass
                .compute(&mut compute_pass, &self.render_context.gpu_resources);
            self.render_resources
                .pipelines
                .geometry
                .compute(&mut compute_pass, &self.render_context.gpu_resources);
            self.render_resources
                .pipelines
                .indirect_args_preparation
                .compute(&mut compute_pass, &self.render_context.gpu_resources);
            self.render_resources
                .pipelines
                .shade_voxel
                .compute_indirect(
                    &mut compute_pass,
                    &self.render_context.gpu_resources,
                    self.render_resources.indirect_args.clone(),
                    0,
                );
            self.render_resources
                .pipelines
                .patch_cleanup_pipeline
                .compute(&mut compute_pass, &self.render_context.gpu_resources);
            self.render_resources
                .pipelines
                .patch_gi_pipeline
                .compute_indirect(
                    &mut compute_pass,
                    &self.render_context.gpu_resources,
                    self.render_resources.indirect_args.clone(),
                    12,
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
        if self.render_gui {
            self.gui.render(
                self.window.clone(),
                &self.render_context,
                &mut encoder,
                &texture_view,
                delta_time,
            );
        }
        self.render_context.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.render_context.queue.present(surface_texture);
    }
}
