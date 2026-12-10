//! Pipeline of a cursor effect, blended over the zone it covers.

use alacritty_terminal::vte::ansi::CursorShape;
use bytemuck::{Pod, Zeroable};

use crate::terminal::layout::Rect;

/// What an effect is painted with, for one frame. Rectangles are
/// `[x, y, width, height]` in window pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EffectFrame {
    /// Zone painted: the active pane.
    pub zone: Rect,
    pub cursor: [f32; 4],
    pub previous_cursor: [f32; 4],
    /// Color of the cursor, in the color space of the target.
    pub color: [f32; 4],
    pub block: [f32; 4],
    pub shape: CursorShape,
    /// How much of the cursor shows with its blink, from 0 to 1.
    pub opacity: f32,
    pub time: f32,
    pub cursor_changed: f32,
    pub last_key: f32,
}

/// The `Effect` uniform of `effect.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct Uniform {
    resolution: [f32; 2],
    time: f32,
    cursor_changed: f32,
    cursor: [f32; 4],
    previous_cursor: [f32; 4],
    cursor_color: [f32; 4],
    block: [f32; 4],
    last_key: f32,
    pub(super) reduced_motion: f32,
    cursor_style: f32,
    cursor_opacity: f32,
}

impl Uniform {
    /// `frame` relative to the top-left corner and size of the zone `scissor`.
    pub(super) fn new(frame: &EffectFrame, [x, y, width, height]: [u32; 4]) -> Self {
        let local = |rect: [f32; 4]| [rect[0] - x as f32, rect[1] - y as f32, rect[2], rect[3]];
        Self {
            resolution: [width as f32, height as f32],
            time: frame.time,
            cursor_changed: frame.cursor_changed,
            cursor: local(frame.cursor),
            previous_cursor: local(frame.previous_cursor),
            cursor_color: frame.color,
            block: local(frame.block),
            last_key: frame.last_key,
            // No cursor effect is painted with reduced motion; the window slot sets it.
            reduced_motion: 0.0,
            cursor_style: match frame.shape {
                CursorShape::Beam => 1.0,
                CursorShape::Underline => 2.0,
                CursorShape::HollowBlock => 3.0,
                CursorShape::Block | CursorShape::Hidden => 0.0,
            },
            cursor_opacity: frame.opacity,
        }
    }
}

pub struct EffectPass {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl EffectPass {
    /// Pipeline of the effect `module` into a `format` target; see
    /// [`compile`](super::compile), which reports its errors.
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        module: &wgpu::ShaderModule,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("effect uniforms"),
            size: size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effect bind group layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("effect bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("effect pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("effect pipeline"),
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
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::default(),
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            cache: None,
            multiview_mask: None,
        });
        Self {
            pipeline,
            buffer,
            bind_group,
        }
    }

    /// Uploads `frame` for the zone covering the pixels `scissor`.
    pub fn prepare(&self, queue: &wgpu::Queue, frame: &EffectFrame, scissor: [u32; 4]) {
        let uniform = Uniform::new(frame, scissor);
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&uniform));
    }

    /// Paints the zone `scissor`, and leaves the pass with that scissor and a viewport
    /// of the `screen`.
    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>, scissor: [u32; 4], screen: (u32, u32)) {
        let [x, y, width, height] = scissor;
        pass.set_scissor_rect(x, y, width, height);
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
        pass.set_viewport(0.0, 0.0, screen.0 as f32, screen.1 as f32, 0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uniform_is_relative_to_the_zone() {
        let frame = EffectFrame {
            zone: Rect::from_size(100, 100),
            cursor: [60.0, 70.0, 8.0, 16.0],
            previous_cursor: [52.0, 70.0, 8.0, 16.0],
            color: [1.0; 4],
            block: [50.0, 20.0, 100.0, 100.0],
            shape: CursorShape::Underline,
            opacity: 0.5,
            time: 2.0,
            cursor_changed: 0.5,
            last_key: 1.5,
        };
        let uniform = Uniform::new(&frame, [50, 20, 200, 300]);
        assert_eq!(uniform.resolution, [200.0, 300.0]);
        assert_eq!(uniform.cursor, [10.0, 50.0, 8.0, 16.0]);
        assert_eq!(uniform.previous_cursor, [2.0, 50.0, 8.0, 16.0]);
        assert_eq!(uniform.block, [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(uniform.cursor_style, 2.0);
        assert_eq!(uniform.cursor_opacity, 0.5);
        // The layout of the WGSL struct.
        assert_eq!(size_of::<Uniform>(), 96);
    }
}
