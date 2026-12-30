use crate::renderer::resources::{BufferHandle, GpuResources, LayoutHandle};

pub struct ComputePipeline {
    pipeline: wgpu::ComputePipeline,
    bind_groups: Vec<&'static str>,
    pub work_groups: (u32, u32, u32),
}

impl ComputePipeline {
    pub fn new(
        device: &wgpu::Device,
        shader_descriptor: wgpu::ShaderModuleDescriptor,
        label: &str,
        bind_groups: &[&'static str],
        gpu_resources: &GpuResources,
        work_groups: (u32, u32, u32),
    ) -> ComputePipeline {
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
        let layouts: Vec<Option<&wgpu::BindGroupLayout>> = layout_handles
            .iter()
            .map(|handle| {
                Some(
                    gpu_resources
                        .layouts
                        .get(handle)
                        .expect("hanging layout handle"),
                )
            })
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        return ComputePipeline {
            pipeline,
            bind_groups: bind_groups.to_vec(),
            work_groups,
        };
    }

    pub fn compute(&mut self, compute_pass: &mut wgpu::ComputePass, gpu_resources: &GpuResources) {
        for (idx, bind_group_name) in self.bind_groups.iter().enumerate() {
            let bind_group = gpu_resources
                .bind_groups
                .get(bind_group_name)
                .expect(&format!("Bind group {} missing", bind_group_name));
            compute_pass.set_bind_group(idx as u32, &bind_group.bind_group, &[]);
        }
        compute_pass.set_pipeline(&self.pipeline);
        compute_pass.dispatch_workgroups(
            self.work_groups.0,
            self.work_groups.1,
            self.work_groups.2,
        );
    }

    pub fn compute_indirect(
        &mut self,
        compute_pass: &mut wgpu::ComputePass,
        gpu_resources: &GpuResources,
        indirect_handle: BufferHandle,
        indirect_offset: u64,
    ) {
        for (idx, bind_group_name) in self.bind_groups.iter().enumerate() {
            let bind_group = gpu_resources
                .bind_groups
                .get(bind_group_name)
                .expect(&format!("Bind group {} missing", bind_group_name));
            compute_pass.set_bind_group(idx as u32, &bind_group.bind_group, &[]);
        }
        let indirect_buffer = gpu_resources.buffers.get(&indirect_handle).expect("");
        compute_pass.set_pipeline(&self.pipeline);
        compute_pass.dispatch_workgroups_indirect(indirect_buffer, indirect_offset);
    }
}

pub struct RenderPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_groups: Vec<&'static str>,
}

impl RenderPipeline {
    pub fn new(
        device: &wgpu::Device,
        shader_descriptor: wgpu::ShaderModuleDescriptor,
        label: &str,
        bind_groups: &[&'static str],
        gpu_resources: &GpuResources,
        surface_format: wgpu::TextureFormat,
    ) -> RenderPipeline {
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
        let layouts: Vec<Option<&wgpu::BindGroupLayout>> = layout_handles
            .iter()
            .map(|handle| {
                Some(
                    gpu_resources
                        .layouts
                        .get(handle)
                        .expect("dangling layout handle"),
                )
            })
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("name"),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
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
            multiview_mask: None,
            cache: None,
        });
        return RenderPipeline {
            pipeline,
            bind_groups: bind_groups.to_vec(),
        };
    }

    pub fn draw(&self, render_pass: &mut wgpu::RenderPass, gpu_resources: &GpuResources) {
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
