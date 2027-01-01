use egui::{Event, PointerButton, Pos2, Rect, pos2};

use super::*;
use crate::i18n::TerminalMsg;

/// Draws the window on a screen of `screen` points: what it asked for, the texts
/// drawn with their bounds, and the bounds of every shape.
fn frame(
    ctx: &egui::Context,
    screen: egui::Vec2,
    events: Vec<Event>,
    format: Format,
    preview: &mut Preview,
) -> (Option<Request>, Vec<(String, Rect)>, Vec<Rect>) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        ..Default::default()
    };
    let mut request = None;
    let mut output = ctx.run_ui(input, |ui| {
        let redaction = Redaction {
            secrets: true,
            ..Redaction::default()
        };
        request = request.or(show(ui, Lang::EnUs, 2, format, &redaction, preview, None));
    });
    output.textures_delta.clear();
    let mut texts = Vec::new();
    let mut bounds = Vec::new();
    for clipped in &output.shapes {
        let rect = clipped
            .shape
            .visual_bounding_rect()
            .intersect(clipped.clip_rect);
        if !rect.is_positive() {
            continue;
        }
        if let egui::Shape::Text(text) = &clipped.shape {
            texts.push((text.galley.text().to_owned(), rect));
        }
        bounds.push(rect);
    }
    (request, texts, bounds)
}

fn plain(lines: usize) -> Preview {
    Preview::Plain((0..lines).map(|line| format!("line {line}")).collect())
}

/// Frames until the box is shown: its first pass only measures it.
fn settled(
    ctx: &egui::Context,
    screen: egui::Vec2,
    preview: &mut Preview,
) -> (Vec<(String, Rect)>, Vec<Rect>) {
    for _ in 0..3 {
        frame(ctx, screen, Vec::new(), Format::Markdown, preview);
    }
    let (_, texts, bounds) = frame(ctx, screen, Vec::new(), Format::Markdown, preview);
    (texts, bounds)
}

fn find(texts: &[(String, Rect)], text: &str) -> Rect {
    texts
        .iter()
        .find(|(drawn, _)| drawn == text)
        .unwrap_or_else(|| panic!("{text} not drawn in {texts:?}"))
        .1
}

fn click(
    ctx: &egui::Context,
    screen: egui::Vec2,
    preview: &mut Preview,
    at: Pos2,
) -> Option<Request> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    [
        vec![Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ]
    .into_iter()
    .find_map(|events| frame(ctx, screen, events, Format::Markdown, preview).0)
}

#[test]
fn the_formats_the_preview_and_the_buttons_are_stacked_inside_the_window() {
    for screen in [vec2(1200.0, 800.0), vec2(420.0, 320.0)] {
        let ctx = egui::Context::default();
        let mut preview = plain(500);
        let (texts, bounds) = settled(&ctx, screen, &mut preview);
        let title = find(&texts, "Export 2 blocks");
        let format = find(&texts, "Markdown");
        let line = find(&texts, "line 0");
        let copy = find(&texts, "Copy");
        let close = find(&texts, "Close");
        assert!(title.bottom() <= format.top(), "{screen}");
        let mask = find(&texts, "Hide secrets");
        let identity = find(&texts, "Hide my identity");
        // Both checkboxes on one row.
        assert!(mask.right() < identity.left(), "{screen}");
        assert!(
            (mask.center().y - identity.center().y).abs() < 4.0,
            "{screen}"
        );
        let hint = texts
            .iter()
            .find(|(text, _)| text.starts_with("Detection does not"))
            .expect("the mention drawn")
            .1;
        assert!(format.bottom() <= mask.top(), "{screen}");
        assert!(mask.bottom() <= hint.top(), "{screen}");
        assert!(hint.bottom() <= line.top(), "{screen}");
        assert!(line.bottom() <= copy.top(), "{screen}");
        let save = find(&texts, "Save…");
        assert!(close.right() < save.left(), "{screen}");
        assert!(save.right() < copy.left(), "{screen}");
        for format in ["HTML", "ANSI text", "PNG image"] {
            find(&texts, format);
        }
        // Only the visible lines are laid out.
        assert!(!texts.iter().any(|(text, _)| text == "line 400"));
        let window = Rect::from_min_size(Pos2::ZERO, screen).expand(1.0);
        assert!(bounds.iter().all(|rect| window.contains_rect(*rect)));
    }
}

#[test]
fn nothing_leaves_a_narrow_window_in_any_language() {
    let screen = vec2(420.0, 320.0);
    let window = Rect::from_min_size(Pos2::ZERO, screen).expand(1.0);
    for lang in [
        Lang::EnUs,
        Lang::EnGb,
        Lang::Fr,
        Lang::FrCa,
        Lang::Es,
        Lang::De,
        Lang::It,
    ] {
        let ctx = egui::Context::default();
        let mut preview = plain(50);
        let mut bounds = Vec::new();
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let redaction = Redaction::default();
                show(
                    ui,
                    lang,
                    2,
                    Format::Markdown,
                    &redaction,
                    &mut preview,
                    None,
                );
            });
            output.textures_delta.clear();
            bounds = output
                .shapes
                .iter()
                .map(|clipped| {
                    let rect = clipped.shape.visual_bounding_rect();
                    rect.intersect(clipped.clip_rect)
                })
                .filter(|rect| rect.is_positive())
                .collect();
        }
        assert!(
            bounds.iter().all(|rect| window.contains_rect(*rect)),
            "{lang:?}"
        );
    }
}

#[test]
fn the_buttons_and_the_formats_ask_for_their_effect() {
    let screen = vec2(1000.0, 700.0);
    let ctx = egui::Context::default();
    let mut preview = plain(3);
    let (texts, _) = settled(&ctx, screen, &mut preview);
    let at = |text| find(&texts, text).center();
    assert_eq!(
        click(&ctx, screen, &mut preview, at("Copy")),
        Some(Request::Copy)
    );
    assert_eq!(
        click(&ctx, screen, &mut preview, at("Save…")),
        Some(Request::Save)
    );
    assert_eq!(
        click(&ctx, screen, &mut preview, at("Close")),
        Some(Request::Close)
    );
    assert_eq!(
        click(&ctx, screen, &mut preview, at("HTML")),
        Some(Request::Select(Format::Html))
    );
    assert_eq!(
        click(&ctx, screen, &mut preview, at("Hide secrets")),
        Some(Request::MaskSecrets(false))
    );
    assert_eq!(
        click(&ctx, screen, &mut preview, at("Hide my identity")),
        Some(Request::MaskIdentity(true))
    );
    // Outside the box.
    assert_eq!(
        click(&ctx, screen, &mut preview, pos2(3.0, 3.0)),
        Some(Request::Close)
    );
}

#[test]
fn a_picture_too_large_says_why_and_copies_nothing() {
    let screen = vec2(1000.0, 700.0);
    let ctx = egui::Context::default();
    let why = i18n::text(
        Lang::EnUs,
        &Msg::Terminal(TerminalMsg::ExportTooLarge { max: 8192 }),
    );
    let mut preview = Preview::Unavailable(why);
    let (texts, _) = settled(&ctx, screen, &mut preview);
    assert!(texts.iter().any(|(text, _)| text.contains("pixels")));
    let copy = find(&texts, "Copy").center();
    assert_eq!(click(&ctx, screen, &mut preview, copy), None);
}

#[test]
fn a_selection_can_start_far_right_of_a_line() {
    let screen = vec2(1000.0, 700.0);
    let ctx = egui::Context::default();
    let mut preview = plain(3);
    let (texts, _) = settled(&ctx, screen, &mut preview);
    let first = find(&texts, "line 0");
    let last = find(&texts, "line 2");
    let from = pos2(last.right() + 300.0, last.center().y);
    let to = pos2(first.left() + 0.5, first.center().y);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut copied = String::new();
    for events in [
        vec![Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![Event::PointerMoved(to)],
        vec![button(to, false)],
        vec![Event::Copy],
    ] {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(
                ui,
                Lang::EnUs,
                2,
                Format::Markdown,
                &Redaction::default(),
                &mut preview,
                None,
            );
        });
        output.textures_delta.clear();
        for command in output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                copied = text;
            }
        }
    }
    assert_eq!(copied, "line 0\nline 1\nline 2");
}

#[test]
fn the_content_is_kept_away_from_the_edges_of_the_box() {
    let screen = vec2(1200.0, 800.0);
    let ctx = egui::Context::default();
    let mut preview = plain(3);
    let (texts, bounds) = settled(&ctx, screen, &mut preview);
    let title = find(&texts, "Export 2 blocks");
    // The box is the smallest wide shape around the title.
    let frame = bounds
        .iter()
        .filter(|rect| rect.contains_rect(title) && rect.width() > SIZE.x / 2.0)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("box drawn");
    assert!(title.left() - frame.left() >= f32::from(PADDING));
    assert!(title.top() - frame.top() >= f32::from(PADDING));
}

#[test]
fn colored_lines_keep_their_colors() {
    let font = FontId::monospace(12.0);
    let job = job(
        &[Piece {
            text: "x".into(),
            fg: Color32::RED,
            bg: Color32::BLUE,
            italic: true,
            underline: true,
            strikethrough: false,
        }],
        &font,
    );
    let format = &job.sections[0].format;
    assert_eq!(
        (format.color, format.background),
        (Color32::RED, Color32::BLUE)
    );
    assert!(format.italics);
    assert_eq!(format.underline.color, Color32::RED);
    assert_eq!(format.strikethrough, Stroke::NONE);
}
