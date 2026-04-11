use std::any::type_name;
use wgpu::{
    BindGroupLayout, PipelineLayout, PipelineLayoutDescriptor, RenderPass, RenderPipeline,
    RenderPipelineDescriptor, ShaderModuleDescriptor,
};

use crate::{
    model::PalleteEntry,
    renderer::{
        binding::{BindManager, Globals},
        renderer_context::RenderContext,
    },
    voxel::brick::Brick,
};

pub struct MainPipeline {
    pipeline: RenderPipeline,
}

impl MainPipeline {
    pub fn new(render_context: &RenderContext, shader_path: &str) -> MainPipeline {
        let shader = render_context
            .device
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("MainPipelineShader"),
                // change this to load from param
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shader.wgsl"
                ))),
            });
        let pipeline_layout =
            MainPipeline::pipeline_layout(&render_context.device, &render_context.bind_manager);
        let pipeline = render_context
            .device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("MainPipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(render_context.surface_format.into())],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
        return MainPipeline { pipeline };
    }

    fn required_binds() -> Vec<&'static str> {
        return vec![
            type_name::<Globals>(),
            type_name::<(u32, Brick)>(),
            type_name::<PalleteEntry>(),
        ];
    }
    fn pipeline_layout(device: &wgpu::Device, bind_manager: &BindManager) -> PipelineLayout {
        let bind_group_layouts: Vec<&BindGroupLayout> = MainPipeline::required_binds()
            .iter()
            .map(|bind_name| {
                &bind_manager
                    .bindings
                    .get(bind_name)
                    .unwrap()
                    .bind_group_layout
            })
            .collect();
        return device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("MainPipelineLayout"),
            bind_group_layouts: &bind_group_layouts,
            push_constant_ranges: &[],
        });
    }

    pub fn draw(&self, render_pass: &mut RenderPass, bind_manager: &BindManager) {
        // sky color
        // r: 0.1,
        // g: 0.2,
        // b: 0.3,
        // a: 1.0,
        //
        render_pass.set_pipeline(&self.pipeline);
        for (bind_index, bind_name) in MainPipeline::required_binds().iter().enumerate() {
            let bind = bind_manager.bindings.get(bind_name).unwrap();
            render_pass.set_bind_group(bind_index as u32, &bind.bind_group, &[]);
        }
        render_pass.draw(0..3, 0..1);
    }
}
