use egui::{Event, PointerButton, Pos2, Rect, pos2};

use super::*;
use crate::i18n::{ActionMsg, TerminalMsg};
use crate::timeline::export::markdown;
use crate::timeline::export::redact::{Identity, redact};
use crate::timeline::export::testing::document;
use crate::timeline::testing::Session as Shell;

/// A window of two blocks without marks.
fn content<'a>(
    format: Format,
    redaction: &'a Redaction,
    preview: &'a mut Preview,
    selection: &'a mut Option<Selection>,
) -> Content<'a> {
    Content {
        blocks: 2,
        format,
        redaction,
        preview,
        sources: &[],
        selection,
        error: None,
    }
}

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
    let mut selection = None;
    let mut output = ctx.run_ui(input, |ui| {
        let redaction = Redaction {
            secrets: true,
            ..Redaction::default()
        };
        let content = content(format, &redaction, preview, &mut selection);
        request = request.take().or(show(ui, Lang::EnUs, content));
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
                // Something selected, and the note of the picture: the widest rows.
                let mut selection = Some(Selection {
                    anchor: Position::default(),
                    head: Position { line: 1, column: 3 },
                });
                for format in [Format::Markdown, Format::Png] {
                    let content = content(format, &redaction, &mut preview, &mut selection);
                    ui.push_id(format!("{format:?}"), |ui| show(ui, lang, content));
                }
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
    let mut selection = None;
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
            let redaction = Redaction::default();
            let content = content(Format::Markdown, &redaction, &mut preview, &mut selection);
            show(ui, Lang::EnUs, content);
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

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

/// The Markdown preview of `cat token`, its secret hidden or restored.
struct Marked {
    preview: Preview,
    sources: Vec<Option<Source>>,
    selection: Option<Selection>,
}

fn marked(restored: bool) -> Marked {
    let mut session = Shell::new(1000);
    session.command("cat token", &[&format!("key {TOKEN}")], 0);
    let document = document(&session);
    let redaction = Redaction {
        secrets: true,
        restored: restored.then(|| TOKEN.to_owned()).into_iter().collect(),
        ..Redaction::default()
    };
    let redacted = redact(&document, &Identity::default(), &redaction);
    let lines = markdown::render(&redacted.document);
    Marked {
        preview: Preview::Plain(lines.lines().map(str::to_owned).collect()),
        sources: markdown::sources(&document, &redacted.marks),
        selection: None,
    }
}

/// One frame of the window over `marked`: what it asked for, its shapes and what it
/// copied.
fn marked_frame(
    ctx: &egui::Context,
    events: Vec<Event>,
    time: f64,
    marked: &mut Marked,
) -> (Option<Request>, Vec<egui::Shape>, Option<String>) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
        events,
        time: Some(time),
        ..Default::default()
    };
    let mut request = None;
    let mut output = ctx.run_ui(input, |ui| {
        let redaction = Redaction::default();
        let content = Content {
            sources: &marked.sources,
            ..content(
                Format::Markdown,
                &redaction,
                &mut marked.preview,
                &mut marked.selection,
            )
        };
        request = request.take().or(show(ui, Lang::EnUs, content));
    });
    output.textures_delta.clear();
    let copied = output.platform_output.commands.iter().find_map(|command| {
        if let egui::OutputCommand::CopyText(text) = command {
            Some(text.clone())
        } else {
            None
        }
    });
    let shapes = output.shapes.into_iter().map(|c| c.shape).collect();
    (request, shapes, copied)
}

fn texts_of(shapes: &[egui::Shape]) -> Vec<(String, Rect)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) => {
                Some((text.galley.text().to_owned(), shape.visual_bounding_rect()))
            }
            _ => None,
        })
        .collect()
}

fn underlines(shapes: &[egui::Shape]) -> Vec<[Pos2; 2]> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment { points, .. } => Some(*points),
            _ => None,
        })
        .collect()
}

/// The shapes of the window once it is shown.
fn shown(ctx: &egui::Context, marked: &mut Marked) -> Vec<egui::Shape> {
    for _ in 0..3 {
        marked_frame(ctx, Vec::new(), 0.0, marked);
    }
    marked_frame(ctx, Vec::new(), 0.0, marked).1
}

fn button(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Presses at `from`, moves to `to` and releases: what was asked for.
fn drag(
    ctx: &egui::Context,
    marked: &mut Marked,
    from: Pos2,
    to: Pos2,
    time: f64,
) -> Option<Request> {
    let mut asked = None;
    for events in [
        vec![Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![Event::PointerMoved(to)],
        vec![button(to, false)],
    ] {
        asked = asked.or(marked_frame(ctx, events, time, marked).0);
    }
    asked
}

/// The point of the middle of the row of the underline `ends`.
fn above(ends: [Pos2; 2]) -> Pos2 {
    pos2((ends[0].x + ends[1].x) / 2.0, ends[0].y - 5.0)
}

#[test]
fn a_hidden_value_is_underlined_and_a_click_restores_it() {
    let ctx = egui::Context::default();
    let mut marked = marked(false);
    let shapes = shown(&ctx, &mut marked);
    let lines = underlines(&shapes);
    let line = find(&texts_of(&shapes), "key [secret 1]");
    let under = lines
        .iter()
        .find(|ends| (ends[0].y - line.bottom()).abs() < 4.0)
        .expect("the mark underlined");
    // Under the placeholder only.
    assert!(under[0].x > line.left() + 10.0);
    assert!((under[1].x - line.right()).abs() < 2.0);

    let at = above(*under);
    let asked = drag(&ctx, &mut marked, at, at, 1.0);
    assert_eq!(asked, Some(Request::Restore(TOKEN.to_owned())));
    // Beside the mark.
    let beside = pos2(line.left() + 3.0, at.y);
    assert_eq!(drag(&ctx, &mut marked, beside, beside, 2.0), None);
}

#[test]
fn a_restored_value_is_dashed_and_a_click_hides_it_again() {
    let ctx = egui::Context::default();
    let mut marked = marked(true);
    let shapes = shown(&ctx, &mut marked);
    let line = find(&texts_of(&shapes), &format!("key {TOKEN}"));
    let dashes: Vec<[Pos2; 2]> = underlines(&shapes)
        .into_iter()
        .filter(|ends| (ends[0].y - line.bottom()).abs() < 4.0)
        .collect();
    assert!(dashes.len() > 10, "dashes: {}", dashes.len());

    let at = above(dashes[3]);
    let asked = drag(&ctx, &mut marked, at, at, 1.0);
    assert_eq!(asked, Some(Request::HideAgain(TOKEN.to_owned())));
}

#[test]
fn the_tooltip_of_a_mark_gives_the_value() {
    let ctx = egui::Context::default();
    let mut marked = marked(false);
    let shapes = shown(&ctx, &mut marked);
    let line = find(&texts_of(&shapes), "key [secret 1]");
    let at = pos2(line.right() - 10.0, line.center().y);
    marked_frame(&ctx, vec![Event::PointerMoved(at)], 1.0, &mut marked);
    let mut texts = Vec::new();
    for step in 0..4 {
        let time = 3.0 + f64::from(step);
        texts = texts_of(&marked_frame(&ctx, Vec::new(), time, &mut marked).1);
    }
    find(&texts, TOKEN);
    find(&texts, "Click to show it");
}

#[test]
fn a_selection_is_copied_and_offered_to_be_hidden() {
    let ctx = egui::Context::default();
    let mut marked = marked(false);
    let shapes = shown(&ctx, &mut marked);
    let texts = texts_of(&shapes);
    assert!(!texts.iter().any(|(text, _)| text == "Hide selection"));
    let command = find(&texts, "$ cat token");
    let line = find(&texts, "key [secret 1]");
    let from = pos2(command.left() + 0.5, command.center().y);
    let to = pos2(line.right() + 100.0, line.center().y);

    assert_eq!(drag(&ctx, &mut marked, from, to, 1.0), None);

    let (_, shapes, copied) = marked_frame(&ctx, vec![Event::Copy], 2.0, &mut marked);
    assert_eq!(copied.as_deref(), Some("$ cat token\nkey [secret 1]"));
    let texts = texts_of(&shapes);
    let mask = find(&texts, "Hide selection");
    assert!(mask.right() < find(&texts, "Close").left());
    assert_eq!(
        drag(&ctx, &mut marked, mask.center(), mask.center(), 3.0),
        Some(Request::Mask {
            from: Position { line: 1, column: 0 },
            to: Position {
                line: 2,
                column: 14
            },
        })
    );
}

#[test]
fn a_blank_selection_offers_nothing() {
    let ctx = egui::Context::default();
    let mut marked = marked(false);
    marked.selection = Some(Selection {
        anchor: Position { line: 1, column: 1 },
        head: Position { line: 1, column: 2 },
    });
    let shapes = shown(&ctx, &mut marked);
    let texts = texts_of(&shapes);
    assert!(!texts.iter().any(|(text, _)| text == "Hide selection"));
}

#[test]
fn a_double_click_selects_a_word() {
    let ctx = egui::Context::default();
    let mut marked = marked(false);
    let shapes = shown(&ctx, &mut marked);
    let command = find(&texts_of(&shapes), "$ cat token");
    let at = pos2(command.right() - 10.0, command.center().y);
    drag(&ctx, &mut marked, at, at, 1.0);
    drag(&ctx, &mut marked, at, at, 1.05);

    assert_eq!(
        marked.selection.map(|selection| selection.ends()),
        Some((
            Position { line: 1, column: 6 },
            Position {
                line: 1,
                column: 11
            }
        ))
    );
}

#[test]
fn the_picture_says_where_to_correct_it() {
    let ctx = egui::Context::default();
    let mut preview = plain(3);
    let mut texts = Vec::new();
    for _ in 0..4 {
        texts = frame(
            &ctx,
            vec2(1000.0, 700.0),
            Vec::new(),
            Format::Png,
            &mut preview,
        )
        .1;
    }
    let note = texts
        .iter()
        .find(|(text, _)| text.starts_with("To correct what is hidden"))
        .expect("the note drawn")
        .1;
    let line = find(&texts, "line 0");
    assert!(note.bottom() <= line.top());
    assert!(line.bottom() <= find(&texts, "Copy").top());
}

#[test]
fn the_button_hiding_the_selection_fits_beside_the_others() {
    for screen in [vec2(1000.0, 700.0), vec2(420.0, 320.0)] {
        for lang in [Lang::EnUs, Lang::Fr, Lang::Es, Lang::De, Lang::It] {
            let ctx = egui::Context::default();
            let mut preview = plain(50);
            let mut selection = Some(Selection {
                anchor: Position::default(),
                head: Position { line: 1, column: 3 },
            });
            let mut buttons = Vec::new();
            for _ in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let redaction = Redaction::default();
                    let content =
                        content(Format::Markdown, &redaction, &mut preview, &mut selection);
                    show(ui, lang, content);
                });
                output.textures_delta.clear();
                let shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
                let texts = texts_of(&shapes);
                let label = |msg| i18n::text(lang, &msg).to_string();
                buttons = [
                    Msg::Terminal(TerminalMsg::ExportMaskSelection),
                    Msg::Terminal(TerminalMsg::Close),
                    Msg::Terminal(TerminalMsg::ExportSave),
                    Msg::Action(ActionMsg::Copy),
                ]
                .into_iter()
                .filter_map(|msg| {
                    let label = label(msg);
                    texts.iter().find(|(text, _)| *text == label).map(|t| t.1)
                })
                .collect();
            }
            assert_eq!(buttons.len(), 4, "{lang:?} {screen}");
            for (index, one) in buttons.iter().enumerate() {
                for other in &buttons[index + 1..] {
                    assert!(!one.intersects(*other), "{lang:?} {screen}: {buttons:?}");
                }
            }
            let window = Rect::from_min_size(Pos2::ZERO, screen);
            assert!(buttons.iter().all(|button| window.contains_rect(*button)));
        }
    }
}
