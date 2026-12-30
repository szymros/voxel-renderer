use std::{collections::VecDeque, sync::Arc, time::Instant};

use egui_plot::{Line, Plot};
use egui_wgpu::RendererOptions;
use winit::window::{Theme, Window};

use crate::renderer::renderer_context::RenderContext;

use egui::ClippedPrimitive;
use egui_wgpu::ScreenDescriptor;
use wgpu::{CommandEncoder, TextureView};

pub struct GuiState {
    pub frame_times: VecDeque<f64>,
    pub times_cap: u32,
    pub last_tick: Instant,
    pub num_bricks: u64,
    pub num_voxels: u64,
    pub light_angle_x: f32,
    pub light_angle_y: f32,
    pub light_angle_z: f32,
}

impl GuiState {
    pub fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick);
        self.last_tick = now;
        self.frame_times.push_back(dt.as_secs_f64() * 1000.0);
        if self.frame_times.len() > self.times_cap as usize {
            self.frame_times.pop_front();
        }
    }
}

pub struct Gui {
    pub egui_state: egui_winit::State,
    pub egui_renderer: egui_wgpu::Renderer,
    pub gui_state: GuiState,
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
        let gui_state = GuiState {
            frame_times: VecDeque::new(),
            times_cap: 256,
            last_tick: Instant::now(),
            num_bricks: 1,
            num_voxels: 1,
            light_angle_x: -0.2,
            light_angle_y: -0.9,
            light_angle_z: -0.2,
        };
        return Gui {
            egui_state,
            egui_renderer,
            gui_state,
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
        self.gui_state.tick();
        let raw_input = self.egui_state.take_egui_input(&window);
        let win_size = window.inner_size();
        self.egui_state.egui_ctx().begin_pass(raw_input);
        egui::Window::new("Debug").show(self.egui_state.egui_ctx(), |ui| {
            ui.label("TAB to close");
            ui.label(format!("FPS {:3}", (1.0 / dt).round()));
            let points = self
                .gui_state
                .frame_times
                .iter()
                .enumerate()
                .map(|(x, y)| [x as f64, *y])
                .collect::<Vec<_>>();
            Plot::new("stats")
                .y_axis_label("ms")
                .height(200.0)
                .show(ui, |plot_ui| {
                    plot_ui.line(Line::new("asdf", points));
                });
            ui.label(format!("brick buff size {}", self.gui_state.num_bricks));
            ui.label(format!("voxel buff size {}", self.gui_state.num_voxels));
            ui.add(
                egui::Slider::new(&mut self.gui_state.light_angle_x, -1.0..=1.0)
                    .text("sun angle x"),
            );
            ui.add(
                egui::Slider::new(&mut self.gui_state.light_angle_y, -1.0..=1.0)
                    .text("sun angle y"),
            );
            ui.add(
                egui::Slider::new(&mut self.gui_state.light_angle_z, -1.0..=1.0)
                    .text("sun angle z"),
            );
        });
        let mut full_output = self.egui_state.egui_ctx().end_pass();
        self.egui_state
            .handle_platform_output(&window, full_output.platform_output);
        let paint_jobs = self
            .egui_state
            .egui_ctx()
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [win_size.width, win_size.height],
            pixels_per_point: full_output.pixels_per_point,
        };
        for (id, deltas) in full_output.textures_delta.set.iter() {
            for delta in deltas.iter() {
                self.egui_renderer.update_texture(
                    &render_context.device,
                    &render_context.queue,
                    *id,
                    delta,
                );
            }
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
            multiview_mask: None,
        });

        self.egui_renderer.render(
            &mut render_pass.forget_lifetime(),
            &paint_jobs,
            &screen_descriptor,
        );
        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
        full_output.textures_delta.clear();
        return (paint_jobs, screen_descriptor);
    }
}
