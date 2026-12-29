use egui::epaint::RectShape;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape};

use super::*;
use crate::config::SshMode;
use crate::renderer::chrome::dialog::{ConfirmClose, GuardRequest, SshModeRequest, Target};
use crate::renderer::egui_layer::fonts::Faces;
use crate::terminal::PaneId;
use crate::theme::palette::Palette;

/// Colors told apart.
fn colors() -> UiColors {
    let rgb = |n| Rgb { r: n, g: n, b: n };
    UiColors {
        palette_background: rgb(10),
        palette_text: rgb(200),
        tab_inactive_text: rgb(120),
        tab_bar_background: rgb(30),
        pane_border: rgb(70),
        palette_match: rgb(250),
        ..Palette::blank().ui
    }
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    // The fill of the box, as the layer recolors it.
    ctx.all_styles_mut(|style| style.visuals.window_fill = color(colors().palette_background));
    ctx
}

/// What a frame drew: its texts with their color, and its rects.
#[derive(Debug)]
struct Drawn {
    clicked: Option<DialogClick>,
    texts: Vec<(Rect, String, Color32)>,
    rects: Vec<RectShape>,
}

impl Drawn {
    fn text(&self, text: &str) -> (Rect, Color32) {
        let found = self.texts.iter().find(|t| t.1 == text);
        let (rect, _, ink) = found.unwrap_or_else(|| panic!("{text}: {self:?}"));
        (*rect, *ink)
    }

    /// The smallest filled or framed rect around `inner`.
    fn around(&self, inner: Rect) -> &RectShape {
        self.rects
            .iter()
            .filter(|shape| shape.rect.contains_rect(inner))
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .expect("a rect")
    }

    /// The box of the dialog.
    fn frame(&self) -> Rect {
        let title = self.texts[0].0;
        self.rects
            .iter()
            .filter(|shape| shape.fill == color(colors().palette_background))
            .find(|shape| shape.rect.contains_rect(title))
            .expect("the box")
            .rect
    }

    fn lines(&self, line: &str) -> usize {
        self.texts.iter().filter(|t| t.1 == line).count()
    }
}

fn run(
    ctx: &egui::Context,
    content: &DialogContent,
    size: (f32, f32),
    events: Vec<Event>,
) -> Drawn {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1))),
        events,
        ..RawInput::default()
    };
    let mut clicked = None;
    let mut output = ctx.run_ui(input, |ui| {
        clicked = dialog_box(ui.ctx(), content, Lang::EnUs, &colors());
    });
    output.textures_delta.clear();
    let mut drawn = Drawn {
        clicked,
        texts: Vec::new(),
        rects: Vec::new(),
    };
    for clipped in output.shapes {
        collect(clipped.shape, &mut drawn);
    }
    drawn
}

/// Adds the texts and rects of `shape` to `drawn`.
fn collect(shape: Shape, drawn: &mut Drawn) {
    match shape {
        Shape::Text(text) => {
            let ink = text
                .override_text_color
                .unwrap_or_else(|| text.galley.job.sections[0].format.color);
            drawn.texts.push((
                text.galley.rect.translate(text.pos.to_vec2()),
                // What is left once the line is cut.
                text.galley.rows.iter().map(|row| row.text()).collect(),
                ink,
            ));
        }
        Shape::Rect(rect) => drawn.rects.push(rect),
        // A frame with a shadow.
        Shape::Vec(shapes) => {
            for shape in shapes {
                collect(shape, drawn);
            }
        }
        _ => {}
    }
}

const WINDOW: (f32, f32) = (1000.0, 600.0);

fn settle(ctx: &egui::Context, content: &DialogContent, size: (f32, f32)) -> Drawn {
    run(ctx, content, size, Vec::new());
    run(ctx, content, size, Vec::new());
    run(ctx, content, size, Vec::new())
}

fn shown(content: &DialogContent, size: (f32, f32)) -> Drawn {
    settle(&context(), content, size)
}

fn click(ctx: &egui::Context, content: &DialogContent, at: Pos2) -> Option<DialogClick> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    run(
        ctx,
        content,
        WINDOW,
        vec![Event::PointerMoved(at), button(true)],
    );
    run(ctx, content, WINDOW, vec![button(false)]).clicked
}

fn confirm(background: bool, dont_ask: bool) -> DialogContent {
    let dialog = ConfirmClose {
        target: Target::Window,
        programs: vec!["vim".to_owned()],
        background,
        dont_ask,
    };
    DialogContent::confirm(&dialog, Lang::EnUs)
}

fn pasted(text: &str) -> DialogContent {
    let request = GuardRequest::paste(text.to_owned(), vec![PaneId(1)]);
    DialogContent::guard(&request, Lang::EnUs)
}

fn opening(address: &str) -> DialogContent {
    let request = GuardRequest::open_links(vec![address.to_owned()], PaneId(1));
    DialogContent::guard(&request, Lang::EnUs)
}

#[test]
fn the_box_is_centered_with_the_default_button_in_the_accent_color_at_the_right() {
    let drawn = shown(&confirm(false, false), WINDOW);
    let frame = drawn.frame();
    assert!((frame.center().x - 500.0).abs() < 2.0, "{frame:?}");
    assert!((frame.center().y - 300.0).abs() < 2.0, "{frame:?}");
    assert!(frame.width() >= MIN_WIDTH);
    let (title, _) = drawn.text("Close the window?");
    let (message, ink) = drawn.text("vim is still running");
    assert_eq!(ink, color(colors().palette_text));
    assert!(title.bottom() <= message.top());
    let (cancel, cancel_ink) = drawn.text("Cancel");
    let (close, close_ink) = drawn.text("Close");
    assert!(cancel.right() < close.left());
    assert!(message.bottom() < cancel.top());
    assert_eq!(drawn.around(close).fill, color(colors().palette_match));
    assert_eq!(close_ink, color(colors().palette_background));
    assert_eq!(
        drawn.around(cancel).fill,
        color(colors().tab_bar_background)
    );
    assert_eq!(cancel_ink, color(colors().palette_text));
    assert_eq!(
        drawn.around(cancel).rect.width(),
        drawn.around(close).rect.width()
    );
}

#[test]
fn a_click_answers_on_a_button_only() {
    let content = confirm(false, false);
    let ctx = context();
    let drawn = settle(&ctx, &content, WINDOW);
    for (label, answer) in [("Cancel", Answer::Cancel), ("Close", Answer::Stop)] {
        let at = drawn.text(label).0.center();
        assert_eq!(click(&ctx, &content, at), Some(DialogClick::Button(answer)));
    }
    assert_eq!(
        click(&ctx, &content, drawn.text("Close the window?").0.center()),
        None
    );
    assert_eq!(click(&ctx, &content, pos2(5.0, 5.0)), None);
}

#[test]
fn the_box_to_check_is_between_the_message_and_the_buttons() {
    let content = confirm(true, false);
    let ctx = context();
    let drawn = settle(&ctx, &content, WINDOW);
    let (message, _) = drawn.text("vim is still running");
    let (label, _) = drawn.text("Don't ask again");
    let (keep, _) = drawn.text("Keep in background");
    assert!(message.bottom() < label.top() && label.bottom() < keep.top());
    assert_eq!(
        click(&ctx, &content, label.center()),
        Some(DialogClick::DontAsk)
    );
    let accent = color(colors().palette_match);
    let marks = |drawn: &Drawn| {
        drawn
            .rects
            .iter()
            .filter(|r| r.fill == accent && r.rect.right() < label.left())
            .count()
    };
    assert_eq!(marks(&drawn), 0);
    assert_eq!(marks(&shown(&confirm(true, true), WINDOW)), 1);
}

#[test]
fn the_box_grows_with_its_text_up_to_the_window() {
    let mut content = confirm(false, false);
    let short = shown(&content, (2000.0, 600.0)).frame().width();
    content.title = content.message.clone();
    let names: Vec<String> = (0..10).map(|i| format!("program{i}")).collect();
    let dialog = ConfirmClose {
        target: Target::Window,
        programs: names,
        background: false,
        dont_ask: false,
    };
    let content = DialogContent::confirm(&dialog, Lang::EnUs);
    let wide = shown(&content, (2000.0, 600.0));
    assert!(wide.frame().width() > short);
    let (message, _) = wide.text(&content.message);
    assert!(message.right() <= wide.frame().right() - PADDING + 1.0);
    let narrow = shown(&content, (400.0, 600.0));
    assert!(narrow.frame().width() <= 400.0 - 2.0 * MARGIN + 2.0);
    // Cut with an ellipsis.
    assert!(
        narrow
            .texts
            .iter()
            .any(|t| t.1.starts_with("10 ") && t.1.ends_with('…'))
    );
}

#[test]
fn the_ssh_dialog_dims_its_explanation_and_shows_who_asks() {
    let request = SshModeRequest {
        pane: PaneId(1),
        id: 1,
        host: "deploy@db".to_owned(),
        from: Some("deploy@prod".into()),
    };
    let content = DialogContent::ssh(&request, Lang::EnUs);
    let drawn = shown(&content, (1400.0, 600.0));
    let (title, _) = drawn.text(&content.title);
    let (origin, origin_ink) = drawn.text("Requested from deploy@prod");
    let (message, message_ink) = drawn.text(&content.message);
    assert!(title.bottom() <= origin.top() && origin.bottom() <= message.top());
    assert_eq!(origin_ink, color(colors().palette_text));
    assert_eq!(message_ink, color(colors().tab_inactive_text));
    let (default, _) = drawn.text("Keep cached");
    assert_eq!(drawn.around(default).fill, color(colors().palette_match));
    assert_eq!(content.default, Answer::Ssh(SshMode::Cache));
}

#[test]
fn a_paste_dialog_frames_its_preview_and_counts_the_lines_left_out() {
    let drawn = shown(&pasted(&"ls\n".repeat(20)), WINDOW);
    assert_eq!(drawn.lines("ls"), 8);
    let (notice, ink) = drawn.text("+ 12 lines");
    assert_eq!(ink, color(colors().tab_inactive_text));
    let preview = drawn.around(notice);
    assert_eq!(preview.fill, color(colors().tab_bar_background));
    assert!(
        drawn
            .texts
            .iter()
            .filter(|t| t.1 == "ls")
            .all(|t| preview.rect.contains_rect(t.0))
    );
    let (message, _) = drawn.text(&pasted("ls\n").message);
    assert!(message.bottom() <= preview.rect.top());
    let (label, _) = drawn.text("Don't ask again");
    assert!(preview.rect.bottom() <= label.top());
}

#[test]
fn a_short_window_shows_fewer_lines_and_counts_the_others() {
    let content = pasted(&"ls\n".repeat(8));
    let drawn = shown(&content, (1000.0, 300.0));
    let lines = drawn.lines("ls");
    assert!(lines > 0 && lines < 8);
    drawn.text(&format!("+ {} lines", 8 - lines));
    assert!(drawn.frame().height() <= 300.0);
    // Too short for any line: the dialog still asks.
    let tiny = shown(&content, (1000.0, 150.0));
    assert_eq!(tiny.lines("ls"), 0);
    tiny.text("Paste");
}

/// The lines of the preview of an address, those made of its characters.
fn address_lines(drawn: &Drawn) -> Vec<&str> {
    drawn
        .texts
        .iter()
        .map(|t| t.1.as_str())
        .filter(|t| t.starts_with("ssh://") || t.starts_with('h') || *t == "…")
        .collect()
}

#[test]
fn a_link_dialog_folds_its_address_within_the_window() {
    let address = format!("ssh://{}/end", "h".repeat(150));
    for width in [1000.0, 400.0] {
        let drawn = shown(&opening(&address), (width, 600.0));
        let lines = address_lines(&drawn);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), address);
    }
}

#[test]
fn a_short_window_cuts_the_middle_of_an_address_not_its_end() {
    let address = format!("ssh://{}/end", "h".repeat(2000));
    let drawn = shown(&opening(&address), (1000.0, 300.0));
    let lines = address_lines(&drawn);
    assert!(lines.len() < 12);
    assert!(lines[0].starts_with("ssh://"));
    assert!(lines.last().is_some_and(|line| line.ends_with("/end")));
    assert!(lines.contains(&"…"));
}
