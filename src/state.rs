use std::{collections::HashMap, sync::Arc, time::Instant};

use dot_vox::{self, Voxel};
use egui::{ClippedPrimitive, epaint::ClippedShape};
use egui_wgpu::{RendererOptions, ScreenDescriptor};
use glam::{IVec3, UVec3, Vec2, Vec3, Vec4};
use wgpu::{CommandEncoder, RenderPass, TextureView, naga::proc::HashableLiteral};
use winit::window::{Theme, Window};

use crate::{
    camera::Camera,
    model::{PalleteEntry, load_dot_vox_model},
    renderer::{
        binding::{BindingType, Globals},
        pipelines::MainPipeline,
        renderer_context::RenderContext,
    },
    voxel::{
        brick::Brick,
        chunk::{RENDER_DISTANCE, WorldMap},
        shapes,
    },
};

pub const WORLD_BUFFER_ORIGIN: IVec3 = IVec3 {
    x: -4,
    y: -4,
    z: -4,
};

pub struct State {
    pub window: Arc<Window>,
    pub render_context: RenderContext,
    pub globals: Globals,
    pub camera: Camera,
    pub main_pipeline: MainPipeline,
    pub last_updated: Instant,
    pub cursor_pos: Vec2,
    pub chunk_pos: IVec3,
    pub egui_state: egui_winit::State,
    pub egui_renderer: egui_wgpu::Renderer,
    pub last_render: Instant,
    pub gui: Gui,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        let egui_context = egui::Context::default();
        let viewport_id = egui_context.viewport_id();
        let egui_state = egui_winit::State::new(
            egui_context,
            viewport_id,
            &window,
            Some(window.scale_factor() as _),
            Some(Theme::Dark),
            None,
        );
        let (model, pallete) = load_dot_vox_model("teapot.vox", 16);
        let mut render_context = RenderContext::new(window.clone()).await;
        let mut gui = Gui::new(window.clone(), &render_context);
        let egui_renderer = egui_wgpu::Renderer::new(
            &render_context.device,
            render_context.surface_format,
            RendererOptions::default(),
        );
        let mut camera = Camera::new(Vec3::new(1.0, 1.0, 0.0));
        let screen_size = window.inner_size();
        let globals = Globals::new(&camera, screen_size.width, screen_size.height);
        let sphere = shapes::sphere(IVec3::new(7, 7, 7), 7, 1);
        let mut world_map = WorldMap::new();
        let mut m = HashMap::new();
        for i in 0..64 {
            m.insert(IVec3::new(i % 4, i / 4, i / 16), 255);
        }
        world_map.add_model_map_flat(IVec3::new(0, 0, 0), &sphere, 16);
        world_map.add_model_map_flat(IVec3::new(1, 1, 1), &sphere, 16);
        world_map.add_model_map_flat(IVec3::new(-1, 1, 1), &sphere, 16);
        world_map.add_model_map_flat(IVec3::new(-4, 4, 4), &sphere, 16);
        let start = Instant::now();
        world_map.add_model_map_sparse(IVec3::new(2, 2, 2), model.voxels, model.size_3d, 16);
        // world_map.add_model_map_sparse(IVec3::new(-2, -2, -2), c, 16, 16);
        println!("{}", start.elapsed().as_millis());
        // 21264
        let chunk_pos = IVec3::new(-4, -4, -4);
        let (chunk_buffer, brick_buffer) = world_map.build_buffers(WORLD_BUFFER_ORIGIN);

        render_context.bind_manager.create_binding(
            &render_context.device,
            &[globals],
            render_context
                .bind_layout_manager
                .base_uniform_layout
                .clone(),
            BindingType::Uniform,
        );
        render_context
            .bind_manager
            .create_multi_entry_binding::<(u32, Brick)>(
                &render_context.device,
                vec![
                    bytemuck::cast_slice(&chunk_buffer),
                    bytemuck::cast_slice(&brick_buffer),
                ],
                &[BindingType::Storage, BindingType::Storage],
                render_context.bind_layout_manager.storage_buffers.clone(),
            );

        render_context.bind_manager.create_binding::<PalleteEntry>(
            &render_context.device,
            &pallete,
            render_context
                .bind_layout_manager
                .base_storage_layout
                .clone(),
            BindingType::Storage,
        );

        let main_pipeline = MainPipeline::new(&render_context, "");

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

        return State {
            camera,
            window,
            render_context,
            globals,
            main_pipeline,
            last_updated: Instant::now(),
            cursor_pos: Vec2::ZERO,
            chunk_pos,
            egui_state,
            egui_renderer,
            last_render: Instant::now(),
            gui,
        };
    }

    pub fn render(&mut self) {
        let delta_time = self.last_render.elapsed().as_secs_f32();
        self.last_render = Instant::now();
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
            self.main_pipeline
                .draw(&mut render_pass, &self.render_context.bind_manager);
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

pub struct Gui {
    pub egui_state: egui_winit::State,
    pub egui_renderer: egui_wgpu::Renderer,
}

impl Gui {
    pub fn new(window: Arc<Window>, render_context: &RenderContext) -> Gui {
        let egui_context = egui::Context::default();
        let viewport_id = egui_context.viewport_id();
        let egui_state = egui_winit::State::new(
            egui_context,
            viewport_id,
            &window,
            Some(window.scale_factor() as _),
            Some(Theme::Dark),
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            &render_context.device,
            render_context.surface_format,
            RendererOptions::default(),
        );
        return Gui {
            egui_state,
            egui_renderer,
        };
    }

    pub fn render(
        &mut self,
        window: Arc<Window>,
        render_context: &RenderContext,
        encoder: &mut CommandEncoder,
        window_surface_view: &TextureView,
        dt: f32,
    ) -> (Vec<ClippedPrimitive>, ScreenDescriptor) {
        let raw_input = self.egui_state.take_egui_input(&window);
        let win_size = window.inner_size();
        self.egui_state.egui_ctx().begin_pass(raw_input);
        egui::Window::new("FPS").show(self.egui_state.egui_ctx(), |ui| {
            ui.label(format!("FPS {:4}", 1.0 / dt));
        });
        let full_output = self.egui_state.egui_ctx().end_pass();
        let paint_jobs = self
            .egui_state
            .egui_ctx()
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [win_size.width, win_size.height],
            pixels_per_point: window.scale_factor() as f32,
        };
        for (id, delta) in &full_output.textures_delta.set {
            self.egui_renderer.update_texture(
                &render_context.device,
                &render_context.queue,
                *id,
                delta,
            );
        }
        self.egui_renderer.update_buffers(
            &render_context.device,
            &render_context.queue,
            encoder,
            &paint_jobs,
            &screen_descriptor,
        );
        let render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: window_surface_view,
                resolve_target: None,
                ops: egui_wgpu::wgpu::Operations {
                    load: egui_wgpu::wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            label: Some("egui main render pass"),
            occlusion_query_set: None,
        });

        self.egui_renderer.render(
            &mut render_pass.forget_lifetime(),
            &paint_jobs,
            &screen_descriptor,
        );
        return (paint_jobs, screen_descriptor);
    }
}
