use crate::config::BuiltinEffect;
use alacritty_terminal::vte::ansi::{CursorShape, Rgb};

use super::*;

#[test]
fn frame_interval_is_the_monitor_refresh_period() {
    assert_eq!(
        frame_interval(Some(120_000)),
        Duration::from_secs_f64(1.0 / 120.0)
    );
    assert_eq!(frame_interval(None), Duration::from_secs_f64(1.0 / 60.0));
    assert_eq!(frame_interval(Some(0)), Duration::from_secs_f64(1.0 / 60.0));
}

#[test]
fn a_frame_waits_one_interval_after_the_last() {
    let start = Instant::now();
    let interval = Duration::from_millis(8);
    assert_eq!(next_frame(None, interval, start), None);
    assert_eq!(
        next_frame(Some(start), interval, start + Duration::from_millis(3)),
        Some(start + interval)
    );
    assert_eq!(next_frame(Some(start), interval, start + interval), None);
    assert_eq!(
        next_frame(Some(start), interval, start + Duration::from_millis(20)),
        None
    );
}

#[test]
fn only_an_opaque_window_skips_the_x11_presentation() {
    assert!(presents_directly(1.0, true));
    assert!(!presents_directly(0.99, true));
    assert!(!presents_directly(0.0, true));
    assert!(
        !presents_directly(1.0, false),
        "the surface format must fit"
    );
}

#[test]
fn alpha_mode_prefers_premultiplied_and_recognizes_other_modes() {
    use wgpu::CompositeAlphaMode::*;
    assert_eq!(
        alpha_mode(&[Opaque, Inherit, PreMultiplied]),
        (PreMultiplied, SurfaceAlphaMode::Premultiplied)
    );
    assert_eq!(
        alpha_mode(&[Opaque, Inherit]),
        (Inherit, SurfaceAlphaMode::Inherit)
    );
    assert_eq!(
        alpha_mode(&[Opaque, PostMultiplied]),
        (PostMultiplied, SurfaceAlphaMode::PostMultiplied)
    );
    assert_eq!(alpha_mode(&[Opaque]), (Opaque, SurfaceAlphaMode::Opaque));
    assert_eq!(alpha_mode(&[]), (Auto, SurfaceAlphaMode::Opaque));
}

#[test]
fn clear_alpha_respects_surface_representation_at_opacity_endpoints_and_midpoint() {
    let color = [0.8, 0.4, 0.2, 1.0];
    for (opacity, alpha) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)] {
        assert_eq!(
            background_clear(color, opacity, SurfaceAlphaMode::Premultiplied),
            [color[0] * alpha, color[1] * alpha, color[2] * alpha, alpha]
        );
        assert_eq!(
            background_clear(color, opacity, SurfaceAlphaMode::PostMultiplied),
            [color[0], color[1], color[2], alpha]
        );
        assert_eq!(
            background_clear(color, opacity, SurfaceAlphaMode::Inherit),
            [color[0] * alpha, color[1] * alpha, color[2] * alpha, alpha]
        );
    }
}

#[test]
fn a_pane_of_the_window_color_needs_no_fill() {
    let rect = Rect {
        x: 1.0,
        y: 2.0,
        width: 3.0,
        height: 4.0,
    };
    let red = [1.0, 0.0, 0.0, 1.0];
    let black = [0.0, 0.0, 0.0, 1.0];
    let mode = SurfaceAlphaMode::Premultiplied;
    assert!(pane_fill(rect, red, red, 0.5, mode).is_empty());
    let fill = pane_fill(rect, red, black, 0.5, mode);
    assert_eq!(fill.len(), 1);
    assert_eq!(fill[0].position, [1.0, 2.0]);
    assert_eq!(fill[0].size, [3.0, 4.0]);
    assert_eq!(fill[0].color, [0.5, 0.0, 0.0, 0.5]);
}

#[test]
fn opaque_surface_ignores_configured_background_opacity() {
    assert_eq!(
        background_clear([0.8, 0.4, 0.2, 1.0], 0.25, SurfaceAlphaMode::Opaque),
        [0.8, 0.4, 0.2, 1.0]
    );
}
use crate::renderer::frame::{BlockColors, FrameCell};
use crate::terminal::layout::Rect;

const SIZE: u32 = 64;
const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};

fn cell(c: char) -> FrameCell {
    FrameCell {
        c,
        fg: WHITE,
        bg: BLACK,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        spacer: false,
        image: None,
    }
}

#[test]
fn renderer_draws_with_the_glyphs_it_is_given() {
    let glyphs = Glyphs::new(&FontOptions::default(), 30.0);
    let expected = glyphs.cell_size();
    let Some(renderer) = Headless::new(SIZE, SIZE, glyphs) else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    assert_eq!(renderer.cell_size(), expected);
    assert_ne!(
        expected,
        Glyphs::new(&FontOptions::default(), 14.0).cell_size()
    );
}

#[test]
fn content_painter_gets_the_size_of_the_drawn_target() {
    let (width, height) = (SIZE, SIZE / 2);
    let Some(mut renderer) =
        Headless::new(width, height, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let prepared = renderer.layers.prepare(
        &renderer.device,
        &renderer.queue,
        renderer.screen,
        &[],
        &UiLayer::default(),
    );
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let mut received = Vec::new();
    let mut paint = |stage, _: &mut wgpu::CommandEncoder, _: &wgpu::TextureView, size| {
        received.push((stage, size));
    };
    renderer.layers.draw(
        &mut encoder,
        &renderer.target.view,
        &prepared,
        Some(&mut paint),
    );
    renderer.queue.submit(Some(encoder.finish()));
    assert_eq!((width, height), renderer.target.size);
    assert_eq!(
        received,
        [
            (ContentStage::Chrome, (width, height)),
            (ContentStage::Views, (width, height)),
        ]
    );
}

#[test]
fn an_uncaptured_gpu_error_does_not_panic_once_the_handler_is_installed() {
    let Some(renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    install_error_handler(&renderer.device);
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut pass = begin_pass(
            &mut encoder,
            &renderer.target.view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        );
        // Twice the width of the target: a validation error.
        pass.set_scissor_rect(0, 0, SIZE * 2, SIZE);
    }
    renderer.queue.submit(Some(encoder.finish()));
    let _ = renderer.device.poll(wgpu::PollType::wait_indefinitely());
}

#[test]
fn x11_presentation_packs_the_drawn_pixels_as_argb() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), renderer.cell_size(), 0.0);
    let frame = Frame {
        badges: Vec::new(),
        rows: vec![vec![cell('M')]],
        decorations: Vec::new(),
        cards: Vec::new(),
        row_tops: vec![0],
        block_colors: BlockColors {
            success: WHITE,
            failure: WHITE,
            running: WHITE,
            dim: WHITE,
            card_tint: WHITE,
        },
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: BLACK,
        banners: Vec::new(),
        lang: crate::i18n::Lang::EnUs,
        images: Vec::new(),
        progress_colors: crate::terminal::progress::ProgressColors {
            normal: WHITE,
            error: WHITE,
            paused: WHITE,
            track: WHITE,
        },
        progress_thickness: 0.0,
    };
    let packed = renderer.present_x11(&frame, &layout).unwrap().to_vec();
    let rgba = renderer.read_pixels();
    assert_eq!(packed.len(), rgba.len());
    // Little endian ARGB: blue, green, red, alpha in memory.
    let swapped: Vec<u8> = rgba
        .chunks(4)
        .flat_map(|px| [px[2], px[1], px[0], px[3]])
        .collect();
    assert_eq!(packed, swapped);
    assert!(packed.chunks(4).any(|px| px[2] > 0));
}

#[test]
fn x11_readback_finishes_once_and_one_at_a_time() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), renderer.cell_size(), 0.0);
    let frame = Frame {
        badges: Vec::new(),
        rows: vec![vec![cell('M')]],
        decorations: Vec::new(),
        cards: Vec::new(),
        row_tops: vec![0],
        block_colors: BlockColors {
            success: WHITE,
            failure: WHITE,
            running: WHITE,
            dim: WHITE,
            card_tint: WHITE,
        },
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: BLACK,
        banners: Vec::new(),
        lang: crate::i18n::Lang::EnUs,
        images: Vec::new(),
        progress_colors: crate::terminal::progress::ProgressColors {
            normal: WHITE,
            error: WHITE,
            paused: WHITE,
            track: WHITE,
        },
        progress_thickness: 0.0,
    };
    assert!(!renderer.finish_x11(false).unwrap(), "nothing to finish");
    renderer.start_x11(&frame, &layout).unwrap();
    assert!(
        renderer.start_x11(&frame, &layout).is_err(),
        "one read at a time"
    );
    renderer.wait_gpu().unwrap();
    assert!(renderer.finish_x11(false).unwrap());
    assert!(!renderer.finish_x11(true).unwrap(), "finished once");
    let synchronous = renderer.present_x11(&frame, &layout).unwrap().to_vec();
    renderer.start_x11(&frame, &layout).unwrap();
    assert!(renderer.finish_x11(true).unwrap());
    assert_eq!(renderer.pixels, synchronous);
}

#[test]
fn grid_glyph_pixels_reach_the_target_inside_their_cell() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), cell_size, 0.0);
    let frame = Frame {
        badges: Vec::new(),
        rows: vec![vec![cell(' '), cell('M'), cell(' ')]],
        decorations: Vec::new(),
        cards: Vec::new(),
        row_tops: vec![0],
        block_colors: BlockColors {
            success: WHITE,
            failure: WHITE,
            running: WHITE,
            dim: WHITE,
            card_tint: WHITE,
        },
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: BLACK,
        banners: Vec::new(),
        lang: crate::i18n::Lang::EnUs,
        images: Vec::new(),
        progress_colors: crate::terminal::progress::ProgressColors {
            normal: WHITE,
            error: WHITE,
            paused: WHITE,
            track: WHITE,
        },
        progress_thickness: 0.0,
    };
    renderer.render(&frame, &layout).unwrap();
    let pixels = renderer.read_pixels();

    let lit = |x: u32, y: u32| pixels[((y * SIZE + x) * 4) as usize] > 0;
    let lit_columns: Vec<u32> = (0..SIZE)
        .filter(|&x| (0..SIZE).any(|y| lit(x, y)))
        .collect();
    let (first, last) = (lit_columns[0], *lit_columns.last().unwrap());
    // Only the 'M' of the second cell is drawn, inside that cell, after the margin
    // and the card padding (one pixel of antialiasing slack on each side).
    assert!(first as f32 >= layout.cell_x(1) - 1.0, "{lit_columns:?}");
    assert!(last as f32 <= layout.cell_x(2) + 1.0, "{lit_columns:?}");
    assert!((0..SIZE).all(|x| !lit(x, cell_size.height as u32 + 1)));
    // Full coverage somewhere: the mask is tinted with the cell color.
    assert!(pixels.chunks(4).any(|px| px[0] == 255));
}

#[test]
fn rounded_card_leaves_its_corner_pixel_at_the_background() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), cell_size, 0.0);
    let frame = Frame {
        badges: Vec::new(),
        rows: vec![vec![cell(' ')]],
        decorations: Vec::new(),
        cards: vec![crate::renderer::frame::Card {
            rows: 0..1,
            clipped_top: false,
            bar: None,
            buttons: None,
            status: None,
            chevron: None,
            bookmark: None,
            assistant: None,
            fold_progress: 1.0,
            selected: false,
            scroll: None,
            progress: None,
            host: None,
        }],
        row_tops: vec![0],
        block_colors: BlockColors {
            success: WHITE,
            failure: WHITE,
            running: WHITE,
            dim: WHITE,
            card_tint: WHITE,
        },
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: BLACK,
        banners: Vec::new(),
        lang: crate::i18n::Lang::EnUs,
        images: Vec::new(),
        progress_colors: crate::terminal::progress::ProgressColors {
            normal: WHITE,
            error: WHITE,
            paused: WHITE,
            track: WHITE,
        },
        progress_thickness: 0.0,
    };
    renderer.render(&frame, &layout).unwrap();
    let pixels = renderer.read_pixels();
    let red = |x: f32, y: f32| pixels[((y as u32 * SIZE + x as u32) * 4) as usize];
    let left = layout.grid_left() - layout.card_pad;
    // The top-left corner pixel is outside the rounded corner; the card middle is
    // covered by the translucent tint: lighter than the background, not opaque.
    assert_eq!(red(left, 0.0), 0);
    let middle = red(left + 6.0, cell_size.height / 2.0);
    assert!((1..255).contains(&middle), "card middle: {middle}");
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn scissor_covers_the_pane_in_whole_pixels() {
    assert_eq!(
        scissor(rect(10.5, 20.2, 30.0, 40.0), (800, 600)),
        Some([10, 20, 31, 41])
    );
    assert_eq!(
        scissor(rect(0.0, 0.0, 800.0, 600.0), (800, 600)),
        Some([0, 0, 800, 600])
    );
}

#[test]
fn scissor_stays_inside_the_screen() {
    assert_eq!(
        scissor(rect(-5.0, 590.0, 100.0, 50.0), (800, 600)),
        Some([0, 590, 95, 10])
    );
    assert_eq!(scissor(rect(900.0, 0.0, 10.0, 10.0), (800, 600)), None);
    assert_eq!(scissor(rect(10.0, 10.0, 0.0, 10.0), (800, 600)), None);
}

fn blank_frame(rows: Vec<Vec<FrameCell>>) -> Frame {
    Frame {
        badges: Vec::new(),
        row_tops: (0..rows.len() as u32).map(|row| 2 * row).collect(),
        decorations: vec![Default::default(); rows.len()],
        rows,
        cards: Vec::new(),
        block_colors: BlockColors {
            success: WHITE,
            failure: WHITE,
            running: WHITE,
            dim: WHITE,
            card_tint: WHITE,
        },
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: BLACK,
        banners: Vec::new(),
        lang: crate::i18n::Lang::EnUs,
        images: Vec::new(),
        progress_colors: crate::terminal::progress::ProgressColors {
            normal: WHITE,
            error: WHITE,
            paused: WHITE,
            track: WHITE,
        },
        progress_thickness: 0.0,
    }
}

/// Pixels of an empty pane with the cursor `effect` painting an underline or block
/// cursor of `shape` moving from the left to the right edge.
fn cursor_effect_pixels(
    effect: BuiltinEffect,
    shape: CursorShape,
    cursor_changed: f32,
    opacity: f32,
) -> Option<Vec<u8>> {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return None;
    };
    renderer
        .layers
        .set_cursor_effect(&renderer.device, Some(&ShaderEffect::Builtin(effect)))
        .unwrap();
    renderer.layers.effect_frame = Some(EffectFrame {
        zone: Rect::from_size(SIZE, SIZE),
        cursor: [SIZE as f32 - 12.0, 4.0, 8.0, 16.0],
        previous_cursor: [4.0, 4.0, 8.0, 16.0],
        color: [1.0; 4],
        block: [0.0, 0.0, SIZE as f32, SIZE as f32],
        shape,
        opacity,
        time: 1.0,
        cursor_changed,
        last_key: 1.0,
    });
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), cell_size, 0.0);
    let frame = blank_frame(vec![vec![cell(' ')]]);
    renderer.render(&frame, &layout).unwrap();
    Some(renderer.read_pixels())
}

#[test]
fn a_user_shader_paints_the_pane_and_a_broken_one_paints_nothing() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let white = ShaderEffect::User(
        "fn effect(uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(1.0); }".to_owned(),
    );
    renderer.layers.effect_frame = Some(EffectFrame {
        zone: Rect::from_size(SIZE, SIZE),
        cursor: [4.0, 4.0, 8.0, 16.0],
        previous_cursor: [4.0, 4.0, 8.0, 16.0],
        color: [1.0; 4],
        block: [0.0, 0.0, SIZE as f32, SIZE as f32],
        shape: CursorShape::Block,
        opacity: 1.0,
        time: 1.0,
        cursor_changed: 1.0,
        last_key: 1.0,
    });
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), cell_size, 0.0);
    let frame = blank_frame(vec![vec![cell(' ')]]);
    renderer
        .layers
        .set_cursor_effect(&renderer.device, Some(&white))
        .unwrap();
    renderer.render(&frame, &layout).unwrap();
    assert_eq!(red_at(&renderer.read_pixels(), SIZE / 2, SIZE / 2), 255);

    // The previous pipeline is not kept.
    let broken = ShaderEffect::User("nonsense".to_owned());
    assert!(
        renderer
            .layers
            .set_cursor_effect(&renderer.device, Some(&broken))
            .is_err()
    );
    renderer.render(&frame, &layout).unwrap();
    assert_eq!(red_at(&renderer.read_pixels(), SIZE / 2, SIZE / 2), 0);
}

#[test]
fn a_pane_of_another_color_than_the_window_fills_its_own_background() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE / 2, SIZE / 2), cell_size, 0.0);
    let mut frame = blank_frame(vec![vec![cell(' ')]]);
    frame.background = WHITE;
    frame.rows[0][0].bg = WHITE;
    let ui = UiLayer {
        background: Some(scene::gpu_color(BLACK, renderer.layers.srgb)),
        ..UiLayer::default()
    };
    let font_size = renderer.layers.glyphs.font_size();
    let pane = PaneFrame {
        frame: &frame,
        layout: &layout,
        font: font_size.into(),
    };
    let prepared = renderer.layers.prepare(
        &renderer.device,
        &renderer.queue,
        renderer.screen,
        &[pane],
        &ui,
    );
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    renderer
        .layers
        .draw(&mut encoder, &renderer.target.view, &prepared, None);
    renderer.queue.submit(Some(encoder.finish()));
    let pixels = renderer.read_pixels();
    let red = |x: u32, y: u32| pixels[((y * SIZE + x) * 4) as usize];
    assert_eq!(red(1, 1), 255, "inside the pane");
    assert_eq!(red(SIZE - 2, SIZE - 2), 0, "beside the pane");
}

#[test]
fn a_window_without_a_pane_draws_its_banners() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let cell_size = renderer.cell_size();
    let banner = banner::Banner::local_programs(crate::i18n::Lang::EnUs, None);
    let banners = banner::BannerLayout::stack(&[banner], cell_size, SIZE as f32)
        .into_iter()
        .map(|layout| frame::FrameBanner {
            layout,
            background: Rgb { r: 255, g: 0, b: 0 },
            text: Rgb { r: 255, g: 0, b: 0 },
        })
        .collect();
    let ui = UiLayer {
        background: Some(scene::gpu_color(BLACK, renderer.layers.srgb)),
        banners,
        ..UiLayer::default()
    };
    renderer.render_panes(&[], &ui).unwrap();
    let pixels = renderer.read_pixels();
    assert_eq!(red_at(&pixels, 1, 1), 255, "in the banner");
    assert_eq!(red_at(&pixels, 1, SIZE - 2), 0, "below the banner");
}

/// Pixels of a pane filling the top left quarter of a white background, with white
/// rects of the interface at the top right and of the overlay at the bottom right,
/// drawn with the window effect `setup` sets.
fn window_pixels(setup: impl FnOnce(&mut Layers, &wgpu::Device)) -> Option<Vec<u8>> {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return None;
    };
    setup(&mut renderer.layers, &renderer.device);
    let half = SIZE as f32 / 2.0;
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE / 2, SIZE / 2), cell_size, 0.0);
    let mut frame = blank_frame(vec![vec![cell(' ')]]);
    frame.background = WHITE;
    let white = |x, y| RectInstance::new([x, y], [half, half], [1.0; 4]);
    let ui = UiLayer {
        rects: vec![white(half, 0.0)],
        overlay_rects: vec![white(half, half)],
        ..UiLayer::default()
    };
    let font_size = renderer.layers.glyphs.font_size();
    let pane = PaneFrame {
        frame: &frame,
        layout: &layout,
        font: font_size.into(),
    };
    renderer.render_panes(&[pane], &ui).unwrap();
    Some(renderer.read_pixels())
}

/// Whether the quarter at `column` and `row` differs between the two pictures.
fn quarter_differs(a: &[u8], b: &[u8], column: u32, row: u32) -> bool {
    let half = SIZE / 2;
    (row * half..(row + 1) * half)
        .any(|y| (column * half..(column + 1) * half).any(|x| red_at(a, x, y) != red_at(b, x, y)))
}

const CRT: ShaderEffect = ShaderEffect::Builtin(BuiltinEffect::Crt);

#[test]
fn crt_changes_the_pixels_of_its_scope_only() {
    let Some(plain) = window_pixels(|_, _| {}) else {
        return;
    };
    for (scope, changed) in [
        // Pane, interface, overlay.
        (WindowScope::Terminal, [true, false, false]),
        (WindowScope::Interface, [true, true, false]),
        (WindowScope::Window, [true, true, true]),
    ] {
        let crt = window_pixels(|layers, device| {
            layers.window_scope = scope;
            layers.set_window_effect(device, Some(&CRT), true).unwrap();
        })
        .unwrap();
        let actual = [(0, 0), (1, 0), (1, 1)]
            .map(|(column, row)| quarter_differs(&plain, &crt, column, row));
        assert_eq!(actual, changed, "{scope:?}");
    }
}

#[test]
fn without_a_window_effect_the_frame_is_the_same_byte_for_byte() {
    let Some(plain) = window_pixels(|_, _| {}) else {
        return;
    };
    // Through the textures, with a shader returning the scene as it is.
    let copied = window_pixels(|layers, device| {
        layers.window_scope = WindowScope::Window;
        let same = ShaderEffect::User(
            "fn effect(uv: vec2<f32>) -> vec4<f32> { return sample_scene(uv); }".to_owned(),
        );
        layers.set_window_effect(device, Some(&same), true).unwrap();
    })
    .unwrap();
    assert_eq!(copied, plain);
    // An effect set then turned off.
    let off = window_pixels(|layers, device| {
        layers.set_window_effect(device, Some(&CRT), true).unwrap();
        layers.set_window_effect(device, None, false).unwrap();
    })
    .unwrap();
    assert_eq!(off, plain);
}

#[test]
fn the_effect_of_the_user_wins_over_the_theme() {
    let Some(plain) = window_pixels(|_, _| {}) else {
        return;
    };
    let theme = window_pixels(|layers, device| {
        layers.set_theme_effect(device, Some(BuiltinEffect::Crt));
        assert_eq!(layers.theme_effect(), Some(BuiltinEffect::Crt));
    })
    .unwrap();
    assert_ne!(theme, plain);
    // The preview of the theme menu puts the effect, then the one from before.
    let restored = window_pixels(|layers, device| {
        let saved = layers.theme_effect();
        layers.set_theme_effect(device, Some(BuiltinEffect::Crt));
        layers.set_theme_effect(device, saved);
    })
    .unwrap();
    assert_eq!(restored, plain);
    let black = ShaderEffect::User(
        "fn effect(uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }"
            .to_owned(),
    );
    let user = window_pixels(|layers, device| {
        layers.set_theme_effect(device, Some(BuiltinEffect::Crt));
        layers
            .set_window_effect(device, Some(&black), true)
            .unwrap();
    })
    .unwrap();
    assert_eq!(red_at(&user, 8, 8), 0);
    // A user effect that fails leaves no effect, not the one of the theme.
    let broken = window_pixels(|layers, device| {
        layers.set_theme_effect(device, Some(BuiltinEffect::Crt));
        let broken = ShaderEffect::User("nonsense".to_owned());
        assert!(
            layers
                .set_window_effect(device, Some(&broken), true)
                .is_err()
        );
    })
    .unwrap();
    assert_eq!(broken, plain);
}

fn red_at(pixels: &[u8], x: u32, y: u32) -> u8 {
    pixels[((y * SIZE + x) * 4) as usize]
}

#[test]
fn glide_draws_the_cursor_on_its_way_then_in_place() {
    use CursorShape::Underline;
    let glide = |changed| cursor_effect_pixels(BuiltinEffect::Glide, Underline, changed, 1.0);
    let Some(start) = glide(0.0) else {
        return;
    };
    assert_eq!(red_at(&start, 8, 19), 255, "still at the old cell");
    assert_eq!(red_at(&start, SIZE - 8, 19), 0);
    assert_eq!(red_at(&start, 8, 8), 0, "only the underline is drawn");
    let end = glide(1.0).unwrap();
    assert_eq!(red_at(&end, SIZE - 8, 19), 255);
    assert_eq!(red_at(&end, 8, 19), 0);
}

#[test]
fn glide_leaves_the_destination_of_a_block_cursor_to_its_cell() {
    use CursorShape::Block;
    let Some(start) = cursor_effect_pixels(BuiltinEffect::Glide, Block, 0.0, 1.0) else {
        return;
    };
    assert_eq!(red_at(&start, 8, 8), 255);
    let end = cursor_effect_pixels(BuiltinEffect::Glide, Block, 1.0, 1.0).unwrap();
    assert_eq!(red_at(&end, SIZE - 8, 8), 0);
}

#[test]
fn fade_draws_the_cursor_with_its_opacity() {
    use CursorShape::Beam;
    let fade = |opacity| cursor_effect_pixels(BuiltinEffect::Fade, Beam, 1.0, opacity);
    let Some(full) = fade(1.0) else {
        return;
    };
    assert_eq!(red_at(&full, SIZE - 11, 8), 255);
    assert_eq!(red_at(&full, SIZE - 6, 8), 0, "only the beam");
    let half = red_at(&fade(0.5).unwrap(), SIZE - 11, 8);
    assert!((1..255).contains(&half), "half faded: {half}");
    assert_eq!(red_at(&fade(0.0).unwrap(), SIZE - 11, 8), 0);
}

#[test]
fn image_pixels_reach_the_target_centered_in_their_box() {
    use crate::renderer::frame::FrameImage;
    use crate::renderer::graphics::{ImageCell, Pixels, SourceRect};

    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let cell_size = renderer.cell_size();
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), cell_size, 0.0);
    let image_cell = |col| FrameCell {
        image: Some(ImageCell {
            image: 1,
            placement: 0,
            row: 0,
            col,
        }),
        ..cell(' ')
    };
    let mut frame = blank_frame(vec![vec![image_cell(0), image_cell(1), cell(' ')]]);
    // A red 1 x 1 image in a box of 2 x 1 cells: a square as high as the cell,
    // centered in the box.
    frame.images.push(FrameImage {
        image: 1,
        placement: 0,
        cols: 2,
        rows: 1,
        source: SourceRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        pixels: Pixels::new(1, 1, vec![255, 0, 0, 255]).unwrap(),
    });
    renderer.render(&frame, &layout).unwrap();
    let pixels = renderer.read_pixels();
    let at = |x: f32, y: f32| {
        let index = ((y as u32 * SIZE + x as u32) * 4) as usize;
        [pixels[index], pixels[index + 1], pixels[index + 2]]
    };
    let center_x = layout.cell_x(1);
    let center_y = layout.row_top(0) + cell_size.height / 2.0;
    assert_eq!(at(center_x, center_y), [255, 0, 0]);
    // The box sides beyond the square stay at the background.
    let side = (2.0 * cell_size.width - cell_size.height) / 2.0;
    if side >= 2.0 {
        assert_eq!(at(layout.cell_x(0) + 0.5, center_y), [0, 0, 0]);
    }
}

#[test]
fn each_pane_is_clipped_to_its_rect_and_the_ui_drawn_over_all() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let cell_size = renderer.cell_size();
    let half = SIZE as f32 / 2.0;
    // The left pane's row of white backgrounds is far wider than its rect.
    let left = GridLayout::new(rect(0.0, 0.0, half, SIZE as f32), cell_size, 0.0);
    let right = GridLayout::new(rect(half, 0.0, half, SIZE as f32), cell_size, 0.0);
    let mut wide = vec![cell(' '); 20];
    for c in &mut wide {
        c.bg = WHITE;
    }
    let left_frame = blank_frame(vec![wide]);
    let right_frame = blank_frame(vec![vec![cell(' ')]]);
    // A full-width interface rect along the bottom row.
    let ui = UiLayer {
        rects: vec![RectInstance::new(
            [0.0, SIZE as f32 - 1.0],
            [SIZE as f32, 1.0],
            [1.0; 4],
        )],
        ..UiLayer::default()
    };
    renderer
        .render_panes(
            &[
                PaneFrame {
                    frame: &left_frame,
                    layout: &left,
                    font: renderer.layers.glyphs.font_size().into(),
                },
                PaneFrame {
                    frame: &right_frame,
                    layout: &right,
                    font: renderer.layers.glyphs.font_size().into(),
                },
            ],
            &ui,
        )
        .unwrap();
    let pixels = renderer.read_pixels();
    let red = |x: u32, y: u32| pixels[((y * SIZE + x) * 4) as usize];

    let y = (cell_size.height / 2.0) as u32;
    assert_eq!(
        red(half as u32 - 1, y),
        255,
        "left pane drawn up to its edge"
    );
    assert!(
        (half as u32..SIZE).all(|x| red(x, y) == 0),
        "left pane leaked into the right one"
    );
    assert!(
        (0..SIZE).all(|x| red(x, SIZE - 1) == 255),
        "ui rect clipped"
    );
}

#[test]
fn ui_text_is_drawn_over_the_panes_at_its_position() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), renderer.cell_size(), 0.0);
    let frame = blank_frame(vec![vec![cell(' ')]]);
    let line_height = renderer.layers.glyphs.ui_line_height(UiFont::Chrome);
    let ui = UiLayer {
        rects: Vec::new(),
        texts: vec![UiTextItem {
            text: "MM".to_owned(),
            x: 32.0,
            y: 16.0,
            color: [1.0; 4],
            max_width: 32.0,
            font: UiFont::Chrome,
        }],
        ..UiLayer::default()
    };
    renderer
        .render_panes(
            &[PaneFrame {
                frame: &frame,
                layout: &layout,
                font: renderer.layers.glyphs.font_size().into(),
            }],
            &ui,
        )
        .unwrap();
    let pixels = renderer.read_pixels();
    let lit: Vec<(u32, u32)> = (0..SIZE)
        .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
        .filter(|&(x, y)| pixels[((y * SIZE + x) * 4) as usize] > 0)
        .collect();
    assert!(!lit.is_empty(), "no ui text drawn");
    // Inside the line box, one pixel of antialiasing slack.
    assert!(
        lit.iter()
            .all(|&(x, y)| x + 1 >= 32 && y + 1 >= 16 && (y as f32) <= 16.0 + line_height),
        "{lit:?}"
    );
}

#[test]
fn overlay_is_drawn_over_the_interface_with_its_own_text() {
    let Some(mut renderer) = Headless::new(SIZE, SIZE, Glyphs::new(&FontOptions::default(), 14.0))
    else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let layout = GridLayout::new(Rect::from_size(SIZE, SIZE), renderer.cell_size(), 0.0);
    let frame = blank_frame(vec![vec![cell(' ')]]);
    let text = |x: f32, color: [f32; 4]| UiTextItem {
        text: "MM".to_owned(),
        x,
        y: 0.0,
        color,
        max_width: 32.0,
        font: UiFont::Chrome,
    };
    let half = SIZE as f32 / 2.0;
    // White interface text in both halves; the overlay covers the left half in
    // black and draws its own red text in the right half.
    let ui = UiLayer {
        texts: vec![text(0.0, [1.0; 4]), text(half, [1.0; 4])],
        overlay_rects: vec![RectInstance::new(
            [0.0, 0.0],
            [half, SIZE as f32],
            [0.0, 0.0, 0.0, 1.0],
        )],
        overlay_texts: vec![text(half, [1.0, 0.0, 0.0, 1.0])],
        ..UiLayer::default()
    };
    renderer
        .render_panes(
            &[PaneFrame {
                frame: &frame,
                layout: &layout,
                font: renderer.layers.glyphs.font_size().into(),
            }],
            &ui,
        )
        .unwrap();
    let pixels = renderer.read_pixels();
    let lit = |x: u32, y: u32, channel: u32| pixels[((y * SIZE + x) * 4 + channel) as usize] > 0;
    let left_lit = (0..SIZE)
        .flat_map(|y| (0..half as u32).map(move |x| (x, y)))
        .any(|(x, y)| lit(x, y, 0) || lit(x, y, 1));
    assert!(!left_lit, "interface text shows through the overlay");
    let right_red = (0..SIZE)
        .flat_map(|y| (half as u32..SIZE).map(move |x| (x, y)))
        .any(|(x, y)| lit(x, y, 0));
    assert!(right_red, "overlay text not drawn");
}

#[test]
#[cfg(target_os = "linux")]
fn vulkan_is_tried_before_opengl() {
    assert_eq!(
        BACKEND_ATTEMPTS,
        [wgpu::Backends::VULKAN, wgpu::Backends::GL]
    );
}

#[test]
#[cfg(not(target_os = "linux"))]
fn vulkan_is_tried_before_other_backends() {
    assert_eq!(
        BACKEND_ATTEMPTS,
        [wgpu::Backends::VULKAN, wgpu::Backends::all()]
    );
}

#[test]
fn first_transparent_prefers_transparency_over_a_working_opaque_backend() {
    let mut tried = Vec::new();
    let transparent_backend = BACKEND_ATTEMPTS[1];
    let result = pollster::block_on(first_transparent(&BACKEND_ATTEMPTS, false, |b| {
        tried.push(b);
        async move { Ok((b, b == transparent_backend)) }
    }));
    assert_eq!(result.unwrap(), (transparent_backend, true));
    assert_eq!(tried, BACKEND_ATTEMPTS);
}

#[test]
fn first_transparent_uses_opaque_backend_when_none_support_transparency() {
    let mut tried = Vec::new();
    let result = pollster::block_on(first_transparent(&BACKEND_ATTEMPTS, false, |b| {
        tried.push(b);
        async move { Ok((b, false)) }
    }));
    assert_eq!(result.unwrap(), (wgpu::Backends::VULKAN, false));
    assert_eq!(tried, BACKEND_ATTEMPTS);
}

#[test]
fn first_transparent_keeps_the_first_opaque_backend_when_opaque_is_enough() {
    let mut tried = Vec::new();
    let result = pollster::block_on(first_transparent(&BACKEND_ATTEMPTS, true, |b| {
        tried.push(b);
        async move { Ok((b, false)) }
    }));
    assert_eq!(result.unwrap(), (wgpu::Backends::VULKAN, false));
    assert_eq!(tried, [wgpu::Backends::VULKAN]);
}

#[test]
fn first_transparent_still_falls_back_when_opaque_is_enough_but_vulkan_fails() {
    let fallback_backend = BACKEND_ATTEMPTS[1];
    let result = pollster::block_on(first_transparent(&BACKEND_ATTEMPTS, true, |b| async move {
        if b == wgpu::Backends::VULKAN {
            anyhow::bail!("no Vulkan adapter")
        }
        Ok((b, false))
    }));
    assert_eq!(result.unwrap(), (fallback_backend, false));
}

#[test]
fn first_transparent_falls_back_when_vulkan_fails() {
    let fallback_backend = BACKEND_ATTEMPTS[1];
    let result = pollster::block_on(first_transparent(
        &BACKEND_ATTEMPTS,
        false,
        |b| async move {
            if b == wgpu::Backends::VULKAN {
                anyhow::bail!("no Vulkan adapter")
            }
            Ok((b, true))
        },
    ));
    assert_eq!(result.unwrap(), (fallback_backend, true));
}

#[test]
fn first_transparent_returns_the_last_error_when_all_fail() {
    let result: anyhow::Result<((), bool)> = pollster::block_on(first_transparent(
        &BACKEND_ATTEMPTS,
        false,
        |b| async move { anyhow::bail!("failed with {b:?}") },
    ));
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(&format!("{:?}", BACKEND_ATTEMPTS[1])),
        "{message}"
    );
}
