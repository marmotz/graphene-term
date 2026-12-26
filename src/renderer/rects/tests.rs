use super::*;

const SIZE: u32 = 64;
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// Draws `rects` over a black `SIZE` x `SIZE` target and reads it back as RGBA rows.
/// `None` when no GPU adapter is available.
fn draw(rects: &[RectInstance]) -> Option<Vec<u8>> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut renderer = RectRenderer::new(&device, format);
    renderer.prepare(&device, &queue, (SIZE, SIZE), rects);

    let bytes_per_row = SIZE * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(bytes_per_row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        renderer.render(&mut pass, 0..rects.len() as u32);
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let pixels = buffer.get_mapped_range(..).unwrap().to_vec();
    Some(pixels)
}

/// Red channel of the pixel at `(x, y)`.
fn red(pixels: &[u8], x: u32, y: u32) -> u8 {
    pixels[((y * SIZE + x) * 4) as usize]
}

#[test]
fn instance_stays_pod_and_aligned() {
    assert_eq!(mem::size_of::<RectInstance>(), 48);
    let rect = RectInstance::new([1.0, 2.0], [3.0, 4.0], WHITE);
    assert_eq!((rect.radius, rect.shape), (0.0, Shape::Rect as u32));
    let rounded = rect.with_radius(5.0);
    assert_eq!((rounded.radius, rounded.shape), (5.0, Shape::Rect as u32));
    let chevron = rect.chevron(3.0, -0.5);
    assert_eq!(
        (chevron.radius, chevron.shape, chevron.bend),
        (1.5, Shape::Chevron as u32, -0.5)
    );
    assert_eq!(chevron.position, rect.position);
    let hexagon = rect.hexagon(2.0);
    assert_eq!(
        (hexagon.radius, hexagon.shape),
        (1.0, Shape::Hexagon as u32)
    );
    let sliders = rect.sliders();
    assert_eq!(
        (sliders.shape, sliders.position),
        (Shape::Sliders as u32, rect.position)
    );
}

#[test]
fn sliders_have_two_bars_crossed_by_ring_knobs() {
    // A 64 pixel square at the origin.
    let sliders = RectInstance::new([0.0, 0.0], [64.0, 64.0], WHITE).sliders();
    let Some(pixels) = draw(&[sliders]) else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    // In pixels: design (x, y) maps to ((x - 400) * 64 / 680 + 32, ...).
    let at = |x: f32, y: f32| {
        let map = |v: f32| ((v - 400.0) * 64.0 / 680.0 + 32.0) as u32;
        red(&pixels, map(x), map(y))
    };
    // The holes of the knobs, top left and bottom right.
    assert_eq!(at(280.0, 260.0), 0, "top hole");
    assert_eq!(at(520.0, 540.0), 0, "bottom hole");
    // Their rings, above the holes.
    assert_eq!(at(280.0, 160.0), 255, "top ring");
    assert_eq!(at(520.0, 440.0), 255, "bottom ring");
    // The bars, away from the knobs.
    assert_eq!(at(600.0, 260.0), 255, "top bar");
    assert_eq!(at(220.0, 540.0), 255, "bottom bar");
    // Between the bars, and the corners of the box.
    assert_eq!(at(650.0, 400.0), 0, "between the bars");
    for (x, y) in [(1, 1), (62, 1), (1, 62), (62, 62)] {
        assert_eq!(red(&pixels, x, y), 0, "corner ({x}, {y})");
    }
}

#[test]
fn rounded_rect_leaves_its_corners_at_the_clear_color() {
    let rect = RectInstance::new([8.0, 8.0], [48.0, 48.0], WHITE).with_radius(12.0);
    let Some(pixels) = draw(&[rect]) else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    for (x, y) in [(8, 8), (55, 8), (8, 55), (55, 55)] {
        assert_eq!(red(&pixels, x, y), 0, "corner ({x}, {y})");
    }
    assert_eq!(red(&pixels, 32, 32), 255);
    // Straight edges stay filled away from the corners.
    assert_eq!(red(&pixels, 8, 32), 255);
    assert_eq!(red(&pixels, 32, 8), 255);
    // Antialiased curve: partial coverage somewhere along a corner.
    assert!((8..20).any(|i| matches!(red(&pixels, i, i), 1..=254)));
}

/// Middle of the lit rows of column `x`.
fn lit_center(pixels: &[u8], x: u32) -> f32 {
    let lit: Vec<u32> = (0..SIZE).filter(|&y| red(pixels, x, y) > 127).collect();
    assert!(!lit.is_empty(), "column {x} unlit");
    lit.iter().sum::<u32>() as f32 / lit.len() as f32 + 0.5
}

#[test]
fn a_bookmark_is_a_notched_ribbon_filled_or_outlined() {
    // A 24 x 36 box at (20, 14): the notch goes 12 px up from the bottom edge.
    let ribbon = |stroke: f32| {
        draw(&[RectInstance::new([20.0, 14.0], [24.0, 36.0], WHITE).bookmark(stroke)])
    };
    let Some(filled) = ribbon(0.0) else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let outlined = ribbon(2.0).unwrap();
    assert_eq!(red(&filled, 32, 24), 255);
    assert_eq!(red(&filled, 22, 46), 255, "foot of the ribbon");
    assert_eq!(red(&filled, 32, 47), 0, "notch");
    assert_eq!(red(&outlined, 32, 24), 0, "hollow inside");
    assert_eq!(red(&outlined, 20, 24), 255, "left edge");
    assert_eq!(red(&outlined, 32, 14), 255, "top edge");
    assert_eq!(red(&outlined, 32, 47), 0, "notch");
}

#[test]
fn chevron_bends_from_a_v_pointing_down_to_a_v_pointing_up() {
    // A 48 x 16 box at (8, 24), a 4 px stroke: 12 px of bend room.
    let draw_bent =
        |bend: f32| draw(&[RectInstance::new([8.0, 24.0], [48.0, 16.0], WHITE).chevron(4.0, bend)]);
    let Some(down) = draw_bent(1.0) else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let flat = draw_bent(0.0).unwrap();
    let up = draw_bent(-1.0).unwrap();
    for pixels in [&down, &flat, &up] {
        for y in 0..SIZE {
            for x in 0..SIZE {
                if !(8..56).contains(&x) || !(24..40).contains(&y) {
                    assert_eq!(red(pixels, x, y), 0, "outside ({x}, {y})");
                }
            }
        }
    }
    // Middle (x 32) against an end (x 12): 12 px of bend room, 20 / 22 of it
    // between those columns.
    let drop = |pixels: &[u8]| lit_center(pixels, 32) - lit_center(pixels, 12);
    assert!((drop(&down) - 10.9).abs() < 1.0, "down {}", drop(&down));
    assert!(drop(&flat).abs() < 0.5, "flat {}", drop(&flat));
    assert!((lit_center(&flat, 32) - 32.0).abs() < 0.5);
    assert!((drop(&up) + 10.9).abs() < 1.0, "up {}", drop(&up));
}

#[test]
fn plain_rect_covers_whole_pixels_without_antialiasing() {
    // Off the pixel grid: the rasterizer covers rows and columns whose centers
    // fall inside, in full color, as before shapes existed.
    let rect = RectInstance::new([10.3, 10.3], [20.0, 1.0], WHITE);
    let Some(pixels) = draw(&[rect]) else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    for x in 0..SIZE {
        let expected = if (10..30).contains(&x) { 255 } else { 0 };
        assert_eq!(red(&pixels, x, 10), expected, "column {x}");
        assert_eq!(red(&pixels, x, 9), 0);
        assert_eq!(red(&pixels, x, 11), 0);
    }
}
