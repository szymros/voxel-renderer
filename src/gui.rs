use std::sync::Arc;

use egui_wgpu::RendererOptions;
use winit::window::{Theme, Window};

use crate::renderer::renderer_context::RenderContext;

use egui::ClippedPrimitive;
use egui_wgpu::ScreenDescriptor;
use wgpu::{CommandEncoder, TextureView};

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
        let mut slider = 0.0;
        self.egui_state.egui_ctx().begin_pass(raw_input);
        egui::Window::new("FPS").show(self.egui_state.egui_ctx(), |ui| {
            ui.label(format!("FPS {:1}", (1.0 / dt).round()));
            ui.add(egui::Slider::new(&mut slider, 0.0..=1.0));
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
            multiview_mask: None,
        });

        self.egui_renderer.render(
            &mut render_pass.forget_lifetime(),
            &paint_jobs,
            &screen_descriptor,
        );
        return (paint_jobs, screen_descriptor);
    }
}
