use wgpu::{
    BindGroupLayout, ComputePass, ComputePipeline, ComputePipelineDescriptor, Device,
    PipelineLayout, PipelineLayoutDescriptor, RenderPass, RenderPipeline, RenderPipelineDescriptor,
    ShaderModuleDescriptor, TextureFormat, include_wgsl,
};

use crate::renderer::{
    binding::Bindings,
    renderer_context::RenderContext,
    store::{GpuResources, LayoutHandle},
};

pub struct PipelineSt {
    pipeline: RenderPipeline,
    bind_groups: Vec<String>,
}

impl PipelineSt {
    pub fn new(
        device: &wgpu::Device,
        shader_descriptor: ShaderModuleDescriptor,
        bind_groups: Vec<String>,
        gpu_resources: GpuResources,
        surface_format: TextureFormat,
    ) -> PipelineSt {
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
        return PipelineSt {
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

pub struct MainComputePipeline {
    pipeline: ComputePipeline,
}

pub struct MainPipeline {
    pipeline: RenderPipeline,
}

impl MainPipeline {
    pub fn new(
        render_context: &RenderContext,
        shader_path: &str,
        binds: &Bindings,
    ) -> MainPipeline {
        let shader = render_context
            .device
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("MainPipelineShader"),
                // change this to load from param
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shader.wgsl"
                ))),
            });
        let pipeline_layout = MainPipeline::pipeline_layout(&render_context.device, binds);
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

    fn pipeline_layout(device: &wgpu::Device, binds: &Bindings) -> PipelineLayout {
        return device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("MainPipelineLayout"),
            bind_group_layouts: &[
                &binds.globals.bind_group_layout,
                &binds.storage_buffers.bind_group_layout,
                &binds.pallete.bind_group_layout,
            ],
            push_constant_ranges: &[],
        });
    }

    pub fn draw(&self, render_pass: &mut RenderPass, binds: &Bindings) {
        // sky color
        // r: 0.1,
        // g: 0.2,
        // b: 0.3,
        // a: 1.0,
        //
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &binds.globals.bind_group, &[]);
        render_pass.set_bind_group(1, &binds.storage_buffers.bind_group, &[]);
        render_pass.set_bind_group(2, &binds.pallete.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}
