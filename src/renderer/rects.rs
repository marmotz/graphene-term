//! Instanced rendering of solid shapes (cell backgrounds, cursor, underlines, cards,
//! chevrons, hexagons): rectangles, optionally with rounded corners, chevron strokes and
//! hexagon outlines, antialiased by a signed distance in the fragment shader.

use std::borrow::Cow;
use std::mem;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use super::pipeline::{
    InstanceBuffer, ScreenUniform, blended_pipeline, instanced_pipeline, uniform_entry,
};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RectInstance {
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// Linear RGBA color.
    pub color: [f32; 4],
    /// Corner radius in pixels, for [`Shape::Rect`]. 0 for square corners. Half the
    /// stroke width, for [`Shape::Chevron`].
    pub radius: f32,
    /// A [`Shape`] as `u32`.
    pub shape: u32,
    /// Bend of a [`Shape::Chevron`], from -1 (a V pointing up) through 0 (a straight
    /// line) to 1 (a V pointing down).
    pub bend: f32,
    _padding: u32,
}

/// What a [`RectInstance`] draws inside its box.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// The whole box, corners rounded by the instance's radius.
    Rect = 0,
    /// A stroke with round ends across the box, bent into a V by the instance's bend:
    /// its ends at the box's left and right edges, its middle at the box's horizontal
    /// center, the bend spanning the box's height. The stroke is the instance's radius
    /// on each side of that line, inside the box.
    Chevron = 1,
    /// The outline of a regular hexagon with a vertex at the middle of the box's top
    /// and bottom edges, its flat sides on the box's left and right edges: a box
    /// `sqrt(3)` sides wide and 2 sides high holds it exactly. The stroke is twice the
    /// instance's radius, inside the box.
    Hexagon = 2,
    /// A bookmark ribbon filling the box, a notch cut in its bottom edge: filled when
    /// the instance's radius is 0, otherwise an outline twice the radius wide, inside.
    Bookmark = 4,
    /// The icon copying a command, filling the box: two sheets, a prompt on the front
    /// one. The stroke is twice the instance's radius.
    CopyCommand = 5,
    /// The icon copying an output: the two sheets of [`Shape::CopyCommand`], lines of
    /// text on the front one.
    CopyOutput = 6,
    /// An unchecked box filling the square: the outline of a rounded square, twice the
    /// instance's radius wide, inside.
    Checkbox = 7,
    /// A checked box filling the square: a filled rounded square, a check mark twice
    /// the instance's radius wide cut out of it.
    CheckedBox = 8,
    /// The icon running a command again, filling the box: an open circle ending in an
    /// arrow head. The stroke is twice the instance's radius.
    Rerun = 9,
}

impl RectInstance {
    /// A plain rectangle with square corners, drawn exactly as the rasterizer covers it.
    pub fn new(position: [f32; 2], size: [f32; 2], color: [f32; 4]) -> Self {
        Self {
            position,
            size,
            color,
            radius: 0.0,
            shape: Shape::Rect as u32,
            bend: 0.0,
            _padding: 0,
        }
    }

    /// The same box with its corners rounded by `radius` pixels.
    pub fn with_radius(self, radius: f32) -> Self {
        Self { radius, ..self }
    }

    /// The same box drawing a [`Shape::Chevron`] `stroke` pixels wide, bent by `bend`.
    pub fn chevron(self, stroke: f32, bend: f32) -> Self {
        Self {
            radius: stroke / 2.0,
            shape: Shape::Chevron as u32,
            bend,
            ..self
        }
    }

    /// The same box drawing the outline of a [`Shape::Hexagon`], `stroke` pixels wide.
    pub fn hexagon(self, stroke: f32) -> Self {
        Self {
            radius: stroke / 2.0,
            ..self.with_shape(Shape::Hexagon)
        }
    }

    /// The same box drawing a [`Shape::Bookmark`], outlined `stroke` pixels wide, or
    /// filled with a `stroke` of 0.
    pub fn bookmark(self, stroke: f32) -> Self {
        Self {
            radius: stroke / 2.0,
            ..self.with_shape(Shape::Bookmark)
        }
    }

    /// The same box drawing `shape`, a copy icon, its lines `stroke` pixels wide.
    pub fn copy_icon(self, shape: Shape, stroke: f32) -> Self {
        Self {
            radius: stroke / 2.0,
            ..self.with_shape(shape)
        }
    }

    /// The same box drawing a [`Shape::Rerun`], its lines `stroke` pixels wide.
    pub fn rerun_icon(self, stroke: f32) -> Self {
        Self {
            radius: stroke / 2.0,
            ..self.with_shape(Shape::Rerun)
        }
    }

    /// The same box drawing a [`Shape::Checkbox`], or a [`Shape::CheckedBox`] when
    /// `checked`, its lines `stroke` pixels wide.
    pub fn checkbox(self, stroke: f32, checked: bool) -> Self {
        let shape = if checked {
            Shape::CheckedBox
        } else {
            Shape::Checkbox
        };
        Self {
            radius: stroke / 2.0,
            ..self.with_shape(shape)
        }
    }

    /// The same box drawing `shape`.
    pub fn with_shape(self, shape: Shape) -> Self {
        Self {
            shape: shape as u32,
            ..self
        }
    }
}

pub struct RectRenderer {
    pipeline: wgpu::RenderPipeline,
    /// Writes its color over the pixels, translucency included.
    replacing: wgpu::RenderPipeline,
    uniform_buffer: ScreenUniform,
    bind_group: wgpu::BindGroup,
    instance_buffer: InstanceBuffer<RectInstance>,
}

const INITIAL_CAPACITY: usize = 1024;

impl RectRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rect shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("rect.wgsl"))),
        });

        let uniform_buffer = ScreenUniform::new(device, "rect uniforms");

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rect bind group layout"),
            entries: &[uniform_entry(0)],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rect bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rect pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            ..Default::default()
        });

        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<RectInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x2,
                1 => Float32x2,
                2 => Float32x4,
                3 => Float32,
                4 => Uint32,
                5 => Float32
            ],
        };

        let replacing = blended_pipeline(
            device,
            "replacing rect pipeline",
            &pipeline_layout,
            &shader,
            format,
            instance_layout.clone(),
            wgpu::BlendState::REPLACE,
        );
        let pipeline = instanced_pipeline(
            device,
            "rect pipeline",
            &pipeline_layout,
            &shader,
            format,
            instance_layout,
        );

        let instance_buffer = InstanceBuffer::new(device, "rect instances", INITIAL_CAPACITY);

        Self {
            pipeline,
            replacing,
            uniform_buffer,
            bind_group,
            instance_buffer,
        }
    }

    /// Uploads all rectangles for the frame.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: (u32, u32),
        rects: &[RectInstance],
    ) {
        self.uniform_buffer.write(queue, screen);
        self.instance_buffer.write(device, queue, rects);
    }

    /// Draws a range of the rectangles uploaded by [`Self::prepare`].
    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>, range: Range<u32>) {
        self.draw_with(&self.pipeline, pass, range);
    }

    /// [`Self::render`] replacing the pixels instead of blending over them.
    pub fn render_replacing(&self, pass: &mut wgpu::RenderPass<'_>, range: Range<u32>) {
        self.draw_with(&self.replacing, pass, range);
    }

    fn draw_with(
        &self,
        pipeline: &wgpu::RenderPipeline,
        pass: &mut wgpu::RenderPass<'_>,
        range: Range<u32>,
    ) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice());
        pass.draw(0..4, range);
    }
}

#[cfg(test)]
mod tests;
