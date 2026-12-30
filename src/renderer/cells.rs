//! Instanced rendering of the glyphs (grid cells and banner text) from the glyph atlas.
//!
//! Each [`GlyphInstance`] of the scene is resolved through [`Glyphs`] into one quad
//! anchored at its cell origin plus the glyph placement, aligned on whole pixels. Each
//! [`TextRun`] is shaped as a whole, each of its glyphs anchored at the origin of the
//! cell it is drawn from. The
//! atlas pages live in two textures (`R8Unorm` masks tinted with the instance color,
//! RGBA color glyphs drawn as is) fed by the uploads of newly rasterized glyphs.

use std::borrow::Cow;
use std::mem;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use super::pipeline::{InstanceBuffer, ScreenUniform, instanced_pipeline, uniform_entry};

use super::atlas::Page;
use super::glyphs::{Glyph, GlyphKey, Glyphs, RunGlyph, Upload};
use super::scene::{GlyphInstance, TextRun};

/// One textured quad, as uploaded to the GPU.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct CellInstance {
    /// Top-left corner on screen, in whole pixels.
    pub position: [f32; 2],
    /// Size of the quad and of its atlas region, in pixels.
    pub size: [f32; 2],
    /// Top-left corner of the region in its atlas page, in pixels.
    pub uv: [f32; 2],
    /// Linear RGBA color, tinting mask glyphs.
    pub color: [f32; 4],
    /// 1 for a color glyph (color page), 0 for a mask.
    pub is_color: u32,
}

/// How many times a frame is resolved again when the atlas was reset while resolving it
/// (the glyphs resolved before the reset point to freed regions).
const MAX_RESOLVE_ATTEMPTS: usize = 2;

/// What one draw call shows: glyphs drawn one by one and runs shaped together.
#[derive(Debug, Clone, Copy, Default)]
pub struct GlyphGroup<'a> {
    pub glyphs: &'a [GlyphInstance],
    pub runs: &'a [TextRun],
}

impl<'a> From<&'a [GlyphInstance]> for GlyphGroup<'a> {
    fn from(glyphs: &'a [GlyphInstance]) -> Self {
        Self { glyphs, runs: &[] }
    }
}

/// The quad of `glyph` drawn from the cell at `origin`.
fn quad(glyph: Glyph, origin: [f32; 2], color: [f32; 4]) -> CellInstance {
    CellInstance {
        position: [
            (origin[0] + glyph.left as f32).round(),
            (origin[1] + glyph.top as f32).round(),
        ],
        size: [glyph.region.width as f32, glyph.region.height as f32],
        uv: [glyph.region.x as f32, glyph.region.y as f32],
        color,
        is_color: u32::from(glyph.page == Page::Color),
    }
}

/// Resolves `items` into quads appended to `out`. Glyphs with nothing to draw are
/// skipped.
pub fn resolve(glyphs: &mut Glyphs, items: &[GlyphInstance], out: &mut Vec<CellInstance>) {
    out.extend(items.iter().filter_map(|item| {
        let glyph = glyphs.get_at(item.key, item.origin[0])?;
        Some(quad(glyph, item.origin, item.color))
    }));
}

/// The cells of a run of `len` cells drawn as isolated characters around the cell
/// `cursor`: the longest stretch of ligated cells holding it, empty when the cursor
/// cell is not ligated. A cell belongs to the cluster of the last glyph drawn from a
/// cell before or at it.
fn ligature_break(shaped: &[RunGlyph], len: usize, cursor: usize) -> Range<usize> {
    let mut ligated = vec![false; len];
    let mut starts: Vec<usize> = shaped.iter().map(|g| usize::from(g.cell)).collect();
    starts.sort_unstable();
    starts.dedup();
    for glyph in shaped.iter().filter(|glyph| glyph.ligated) {
        let start = usize::from(glyph.cell);
        let end = starts
            .iter()
            .copied()
            .find(|&next| next > start)
            .unwrap_or(len)
            .min(len);
        for cell in ligated.iter_mut().take(end).skip(start) {
            *cell = true;
        }
    }
    if !ligated.get(cursor).copied().unwrap_or(false) {
        return cursor..cursor;
    }
    let start = (0..cursor)
        .rev()
        .take_while(|&i| ligated[i])
        .last()
        .unwrap_or(cursor);
    let end = (cursor..len)
        .take_while(|&i| ligated[i])
        .last()
        .unwrap_or(cursor)
        + 1;
    start..end
}

/// Resolves `runs` into quads appended to `out`, each glyph in the color of the cell it
/// is drawn from. The ligature under the cursor of a run is broken: its cells are
/// drawn with the glyphs of their characters alone. `text` is a scratch buffer, reused
/// between calls.
pub fn resolve_runs(
    glyphs: &mut Glyphs,
    runs: &[TextRun],
    text: &mut String,
    out: &mut Vec<CellInstance>,
) {
    for run in runs {
        text.clear();
        text.extend(run.cells.iter().map(|cell| cell.c));
        let shaped = glyphs.shape_run(text, run.font, run.bold, run.italic);
        let broken = run.cursor.map_or(0..0, |cursor| {
            ligature_break(&shaped, run.cells.len(), cursor)
        });
        let origin = |index: usize| [run.origin[0] + index as f32 * run.advance, run.origin[1]];
        for run_glyph in shaped.iter() {
            let index = usize::from(run_glyph.cell);
            if broken.contains(&index) {
                continue;
            }
            let Some(cell) = run.cells.get(index) else {
                continue;
            };
            let Some(glyph) = glyphs.run_glyph(run_glyph) else {
                continue;
            };
            out.push(quad(glyph, origin(index), cell.color));
        }
        for index in broken {
            let cell = &run.cells[index];
            let key = GlyphKey::grid(cell.c, run.font, run.bold, run.italic);
            if let Some(glyph) = glyphs.get(key) {
                out.push(quad(glyph, origin(index), cell.color));
            }
        }
    }
}

/// Resolves each group of `groups` in order into `out` (cleared first): its glyphs,
/// then its runs. Returns the range of quads of each group. Starts over when the atlas
/// was reset meanwhile, so every quad points to a region of the current atlas.
pub fn resolve_groups(
    glyphs: &mut Glyphs,
    groups: &[GlyphGroup<'_>],
    out: &mut Vec<CellInstance>,
) -> Vec<Range<u32>> {
    let mut ranges = Vec::with_capacity(groups.len());
    let mut text = String::new();
    for _ in 0..MAX_RESOLVE_ATTEMPTS {
        let generation = glyphs.generation();
        out.clear();
        ranges.clear();
        for group in groups {
            let start = out.len() as u32;
            resolve(glyphs, group.glyphs, out);
            resolve_runs(glyphs, group.runs, &mut text, out);
            ranges.push(start..out.len() as u32);
        }
        if glyphs.generation() == generation {
            break;
        }
    }
    ranges
}

pub struct CellRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: ScreenUniform,
    bind_group: wgpu::BindGroup,
    mask_atlas: wgpu::Texture,
    color_atlas: wgpu::Texture,
    instance_buffer: InstanceBuffer<CellInstance>,
    /// Quads of the current frame, reused between frames.
    instances: Vec<CellInstance>,
    /// Quads of each group passed to [`Self::prepare`].
    groups: Vec<Range<u32>>,
}

const INITIAL_CAPACITY: usize = 4096;

fn create_atlas_texture(
    device: &wgpu::Device,
    label: &str,
    size: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl CellRenderer {
    /// `atlas_size` is the side of the [`Glyphs`] atlas pages.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, atlas_size: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cell shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("cell.wgsl"))),
        });

        let uniform_buffer = ScreenUniform::new(device, "cell uniforms");

        let mask_atlas = create_atlas_texture(
            device,
            "glyph mask atlas",
            atlas_size,
            wgpu::TextureFormat::R8Unorm,
        );
        // Emoji pixels are sRGB encoded: an sRGB view linearizes them for an sRGB target,
        // like the other colors of the scene.
        let color_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let color_atlas =
            create_atlas_texture(device, "glyph color atlas", atlas_size, color_format);

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cell bind group layout"),
            entries: &[uniform_entry(0), texture_entry(1), texture_entry(2)],
        });

        let mask_view = mask_atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let color_view = color_atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cell bind group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cell pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            ..Default::default()
        });

        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<CellInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x2,
                1 => Float32x2,
                2 => Float32x2,
                3 => Float32x4,
                4 => Uint32
            ],
        };

        let pipeline = instanced_pipeline(
            device,
            "cell pipeline",
            &pipeline_layout,
            &shader,
            format,
            instance_layout,
        );

        Self {
            pipeline,
            uniform_buffer,
            bind_group,
            mask_atlas,
            color_atlas,
            instance_buffer: InstanceBuffer::new(device, "cell instances", INITIAL_CAPACITY),
            instances: Vec::new(),
            groups: Vec::new(),
        }
    }

    /// Resolves the glyph groups of the frame, uploads the newly rasterized glyphs to
    /// the atlas and the quads to the instance buffer. Each group is then drawn on its
    /// own by [`Self::render`].
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: (u32, u32),
        glyphs: &mut Glyphs,
        groups: &[GlyphGroup<'_>],
    ) {
        self.uniform_buffer.write(queue, screen);

        self.groups = resolve_groups(glyphs, groups, &mut self.instances);
        for upload in glyphs.take_uploads() {
            self.upload(queue, &upload);
        }

        self.instance_buffer.write(device, queue, &self.instances);
    }

    fn upload(&self, queue: &wgpu::Queue, upload: &Upload) {
        let texture = match upload.page {
            Page::Mask => &self.mask_atlas,
            Page::Color => &self.color_atlas,
        };
        let region = upload.region;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: region.x,
                    y: region.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &upload.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(region.width * upload.page.bytes_per_pixel()),
                rows_per_image: Some(region.height),
            },
            wgpu::Extent3d {
                width: region.width,
                height: region.height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, range: Range<u32>) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice());
        pass.draw(0..4, range);
    }

    /// Draws the glyphs of the group `index` uploaded by [`Self::prepare`].
    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>, index: usize) {
        if let Some(range) = self.groups.get(index) {
            self.draw(pass, range.clone());
        }
    }
}

#[cfg(test)]
mod tests;
