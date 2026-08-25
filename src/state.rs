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
    model::PaletteEntry,
    render_resources::RenderResources,
    renderer::{renderer_context::RenderContext, resources::STORAGE_BUFFER_USAGES},
    scene::create_scene,
    voxel::world::WorldMap,
};

pub const WORLD_BUFFER_ORIGIN: IVec3 = IVec3 {
    x: -4,
    y: -4,
    z: -4,
};

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 60);

struct LightColorPalette {
    red: u32,
    green: u32,
    blue: u32,
}
impl LightColorPalette {
    pub fn new(palette: &mut Vec<PaletteEntry>) -> LightColorPalette {
        let red = palette.len() as u32;
        palette.push(PaletteEntry {
            color: [1.0, 0.0, 0.0, 1.0],
        });
        let green = palette.len() as u32;
        palette.push(PaletteEntry {
            color: [0.0, 1.0, 0.0, 1.0],
        });
        let blue = palette.len() as u32;
        palette.push(PaletteEntry {
            color: [0.0, 0.0, 1.0, 1.0],
        });
        return LightColorPalette { red, green, blue };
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
    light_color_palette: LightColorPalette,
    pub render_resources: RenderResources,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        let input_state = InputState::new();
        let mut render_context = RenderContext::new(window.clone()).await;
        let gui = Gui::new(window.clone(), &render_context);
        let camera = Camera::new(
            Vec3::new(64.0, 64.0, 64.0),
            &mut render_context.gpu_resources,
        );
        let camera_controller = CameraController::new(camera.clone());
        let screen_size = window.inner_size();
        let mut world_map = WorldMap::new(&mut render_context.gpu_resources);
        let mut palette = create_scene(&mut world_map);
        let light_color_palette = LightColorPalette::new(&mut palette);
        world_map.add_light(
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            light_color_palette.blue,
            8.0,
            &mut render_context.gpu_resources,
        );
        let palette_buffer_handle = render_context.gpu_resources.create_buffer(
            16 * palette.len() as u64 + 64,
            "palette_buffer",
            STORAGE_BUFFER_USAGES,
        );
        render_context
            .gpu_resources
            .write_buffer(&palette_buffer_handle, bytemuck::cast_slice(&palette));
        world_map.build_map(
            WORLD_BUFFER_ORIGIN.div_euclid(IVec3::splat(4)),
            &render_context.gpu_resources,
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
            light_color_palette,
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
        if self
            .input_state
            .mouse_buttons
            .contains(&MouseButton::Middle)
        {
            let (pos, _) = self.world.dda(self.camera.origin, self.camera.forward);
            self.world.add_light(
                pos.as_vec3() / 16.0,
                Vec3::new(0.0, 0.0, 1.0),
                self.light_color_palette.blue,
                8.0,
                &mut self.render_context.gpu_resources,
            );
        }
        self.world.update(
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
        self.render_resources.gbuffer.clear(
            &self.render_context.queue,
            &mut encoder,
            &mut self.render_context.gpu_resources,
        );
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
