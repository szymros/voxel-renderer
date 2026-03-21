use std::{sync::Arc, time::Instant};

use glam::{IVec3, Vec2, Vec3, Vec4};
use winit::window::Window;

use crate::{
    camera::Camera,
    renderer::{
        binding::{BindingType, Globals},
        pipelines::MainPipeline,
        renderer_context::RenderContext,
    },
    voxel::{
        brick::{Brick, build_bricks},
        chunk::{Chunk, ChunkManager, ChunkRaw, WorldMap},
    },
};

pub struct State {
    pub window: Arc<Window>,
    pub render_context: RenderContext,
    pub chunk_manager: ChunkManager,
    pub globals: Globals,
    pub camera: Camera,
    pub main_pipeline: MainPipeline,
    pub voxel_buffer: Vec<u32>,
    pub brick_buffer: Vec<Brick>,
    pub last_updated: Instant,
    pub cursor_pos: Vec2,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        let mut render_context = RenderContext::new(window.clone()).await;
        let mut camera = Camera::new(Vec3::new(1.0, 1.0, 0.0));
        let screen_size = window.inner_size();
        let globals = Globals::new(&camera, screen_size.width, screen_size.height);
        let mut chunk_manager = ChunkManager::new();
        let mut model = Vec::new();
        for i in 0..4096 {
            if i < 64 {
                model.push(1);
            } else {
                model.push(0);
            }
        }
        let mut chunk = Chunk::new();
        chunk.add_model([2, 2, 2], &model, 16);
        chunk_manager.add_chunk([0, 0, 0], chunk.clone());
        let (mut chunk_buffer, mut brick_buffer, mut voxel_buffer) =
            chunk_manager.create_chunk_buffer(Vec3::ZERO);
        let brick = build_bricks(
            &model,
            16,
            [0, 0, 0],
            &mut brick_buffer,
            &mut voxel_buffer,
            16,
        );
        brick_buffer.push(brick);

        // let mut world_map = WorldMap::new();
        // world_map.add_model(IVec3::new() , model, model_size);

        render_context.bind_manager.create_binding(
            &render_context.device,
            &[globals],
            render_context
                .bind_layout_manager
                .base_uniform_layout
                .clone(),
            BindingType::Uniform,
        );
        render_context.bind_manager.create_binding(
            &render_context.device,
            &brick_buffer,
            render_context
                .bind_layout_manager
                .base_storage_layout
                .clone(),
            BindingType::Storage,
        );
        render_context.bind_manager.create_binding(
            &render_context.device,
            &voxel_buffer,
            render_context
                .bind_layout_manager
                .base_storage_layout
                .clone(),
            BindingType::Storage,
        );
        render_context.bind_manager.create_binding(
            &render_context.device,
            &chunk_buffer,
            render_context
                .bind_layout_manager
                .base_storage_layout
                .clone(),
            BindingType::Storage,
        );
        render_context.bind_manager.create_binding(
            &render_context.device,
            &chunk_manager.gpu_hash_map.storage,
            render_context
                .bind_layout_manager
                .base_storage_layout
                .clone(),
            BindingType::Storage,
        );
        render_context
            .bind_manager
            .create_multi_entry_binding::<(Brick, u32, ChunkRaw, u64)>(
                &render_context.device,
                vec![
                    bytemuck::cast_slice(&brick_buffer),
                    bytemuck::cast_slice(&voxel_buffer),
                    bytemuck::cast_slice(&chunk_buffer),
                    bytemuck::cast_slice(&chunk_manager.gpu_hash_map.storage),
                ],
                &[
                    BindingType::Storage,
                    BindingType::Storage,
                    BindingType::Storage,
                    BindingType::Storage,
                ],
                render_context.bind_layout_manager.storage_buffers.clone(),
            );

        let main_pipeline = MainPipeline::new(&render_context, "");

        return State {
            camera,
            window,
            render_context,
            globals,
            main_pipeline,
            brick_buffer,
            voxel_buffer,
            chunk_manager,
            last_updated: Instant::now(),
            cursor_pos: Vec2::ZERO,
        };
    }

    pub fn render(&self) {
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
        let mut renderpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &texture_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        self.main_pipeline
            .draw(&mut renderpass, &self.render_context.bind_manager);

        drop(renderpass);
        self.render_context.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        surface_texture.present();
    }
}
