use wgpu::{
    BindGroupLayout, RenderPass, RenderPipeline,
    RenderPipelineDescriptor, ShaderModuleDescriptor, TextureFormat,
};

use crate::renderer::binding::{GpuResources, LayoutHandle};

pub struct Pipeline {
    pipeline: RenderPipeline,
    bind_groups: Vec<String>,
}

impl Pipeline {
    pub fn new(
        device: &wgpu::Device,
        shader_descriptor: ShaderModuleDescriptor,
        bind_groups: Vec<String>,
        gpu_resources: &GpuResources,
        surface_format: TextureFormat,
    ) -> Pipeline {
        let shader = device.create_shader_module(shader_descriptor);
        let layout_handles: Vec<LayoutHandle> = bind_groups
            .iter()
            .map(|handle| {
                gpu_resources
                    .bind_groups
                    .get(handle)
                    .expect(&format!("missing bind group {}", handle))
                    .layout_handle
                    .clone()
            })
            .collect();
        let layouts: Vec<&BindGroupLayout> = layout_handles
            .iter()
            .map(|handle| {
                gpu_resources
                    .layouts
                    .get(handle)
                    .expect("hanging layout handle")
            })
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("name"),
            bind_group_layouts: &layouts,
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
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
                targets: &[Some(surface_format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        return Pipeline {
            pipeline,
            bind_groups,
        };
    }

    pub fn draw(&self, render_pass: &mut RenderPass, gpu_resources: &GpuResources) {
        for (idx, bind_group_name) in self.bind_groups.iter().enumerate() {
            let bind_group = gpu_resources
                .bind_groups
                .get(bind_group_name)
                .expect(&format!("Bind group {} missing", bind_group_name));
            render_pass.set_bind_group(idx as u32, &bind_group.bind_group, &[]);
        }
        render_pass.set_pipeline(&self.pipeline);
        render_pass.draw(0..3, 0..1);
    }
}
