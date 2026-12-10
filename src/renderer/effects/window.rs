//! The window effect: the scene is drawn into a first texture, the effect reads it into
//! a second one over its zones, and that one is copied to the window.

use super::EffectFrame;
use super::pass::Uniform;

/// The two textures the scene goes through, of the size of the window.
pub struct SceneTextures {
    /// What the effect reads.
    pub before: wgpu::TextureView,
    /// What it writes, and the rest of the frame is drawn over.
    pub after: wgpu::TextureView,
    size: (u32, u32),
}

impl SceneTextures {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32)) -> Self {
        let texture = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0.max(1),
                        height: size.1.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            before: texture("scene before the window effect"),
            after: texture("scene after the window effect"),
            size,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }
}

/// What [`WindowPass::prepare`] bound for one frame.
pub struct WindowDraw {
    /// Each zone `[x, y, width, height]` of the effect, with its bindings.
    zones: Vec<([u32; 4], wgpu::BindGroup)>,
    copy: wgpu::RenderPipeline,
    /// The scene outside the zones.
    from_before: wgpu::BindGroup,
    from_after: wgpu::BindGroup,
}

impl WindowDraw {
    /// Copies the finished frame into `view`, alpha included.
    pub fn present(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut pass = full_pass(encoder, view);
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &self.from_after, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub struct WindowPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    copy: wgpu::RenderPipeline,
    copy_layout: wgpu::BindGroupLayout,
}

impl WindowPass {
    /// Pipeline of the effect `module` into a `format` target; see
    /// [`compile_window`](super::compile_window), which reports its errors.
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        module: &wgpu::ShaderModule,
    ) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("window effect bind group layout"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, texture),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let copy_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene copy bind group layout"),
            entries: &[entry(0, texture)],
        });
        let copy_module = device.create_shader_module(wgpu::include_wgsl!("copy.wgsl"));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline: pipeline(device, format, module, &layout),
            layout,
            sampler,
            copy: pipeline(device, format, &copy_module, &copy_layout),
            copy_layout,
        }
    }

    /// Binds the effect over each of `zones`, reading `scene`.
    pub fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &SceneTextures,
        frame: &EffectFrame,
        reduced_motion: bool,
        zones: &[[u32; 4]],
    ) -> WindowDraw {
        let bind = |zone: [u32; 4]| {
            let mut uniform = Uniform::new(frame, zone);
            uniform.reduced_motion = if reduced_motion { 1.0 } else { 0.0 };
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("window effect uniforms"),
                size: size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&uniform));
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("window effect bind group"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&scene.before),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            (zone, group)
        };
        let copy_from = |view| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene copy bind group"),
                layout: &self.copy_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                }],
            })
        };
        WindowDraw {
            zones: zones.iter().copied().map(bind).collect(),
            copy: self.copy.clone(),
            from_before: copy_from(&scene.before),
            from_after: copy_from(&scene.after),
        }
    }

    /// Writes the scene with the effect over its zones into the second texture.
    pub fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &SceneTextures,
        draw: &WindowDraw,
    ) {
        let mut pass = full_pass(encoder, &scene.after);
        pass.set_pipeline(&draw.copy);
        pass.set_bind_group(0, &draw.from_before, &[]);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.pipeline);
        for ([x, y, width, height], group) in &draw.zones {
            let [x, y, width, height] = [*x, *y, *width, *height];
            pass.set_scissor_rect(x, y, width, height);
            pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// A pipeline replacing the pixels it covers, alpha included.
fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    module: &wgpu::ShaderModule,
    bindings: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("window effect pipeline layout"),
        bind_group_layouts: &[Some(bindings)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("window effect pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            targets: &[Some(format.into())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        cache: None,
        multiview_mask: None,
    })
}

/// A pass writing every pixel of `view`.
fn full_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("window effect pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
