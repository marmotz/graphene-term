//! Drawing of the export window: a box over the whole window holding the format choice,
//! a scrollable preview and the buttons.

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Color32, ColorImage, FontId, Id, Label, Layout, Modal, ScrollArea, Sense, Stroke,
    TextStyle, TextureHandle, TextureOptions, Ui, vec2,
};

use crate::i18n::{self, Lang, Msg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::timeline::export::Format;

/// Largest size of the box, in points.
const SIZE: egui::Vec2 = vec2(760.0, 560.0);
/// Room left around the box, in points.
const MARGIN: f32 = 24.0;
/// Height the box takes besides its preview, in points.
const CHROME: f32 = 136.0;
const PREVIEW_PADDING: i8 = 8;

/// A run of preview text drawn alike.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub text: String,
    pub fg: Color32,
    pub bg: Color32,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
}

/// What the preview shows.
pub enum Preview {
    /// Text without any style.
    Plain(Vec<String>),
    /// Text in the colors of the theme of the pane.
    Colored {
        background: Color32,
        foreground: Color32,
        lines: Vec<Vec<Piece>>,
    },
    /// The picture, uploaded to egui by the first frame showing it.
    Picture {
        image: ColorImage,
        texture: Option<TextureHandle>,
    },
    /// Why there is nothing to show, and nothing to copy.
    Unavailable(UiText),
}

/// What a frame of the window asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Select(Format),
    Copy,
    /// Write the shown format to a file chosen in the system dialog.
    Save,
    Close,
}

/// Draws the window exporting `blocks` blocks as `format`, with the `error` of the last
/// copy under the preview.
pub fn show(
    ui: &mut Ui,
    lang: Lang,
    blocks: usize,
    format: Format,
    preview: &mut Preview,
    error: Option<&UiText>,
) -> Option<Request> {
    let mut request = None;
    let room = ui.ctx().content_rect().size() - vec2(2.0 * MARGIN, 2.0 * MARGIN);
    let size = room.min(SIZE).max(vec2(240.0, 200.0));
    let modal = Modal::new(Id::unique("export")).show(ui.ctx(), |ui| {
        ui.set_width(size.x);
        ui.show_heading(i18n::text(lang, &Msg::ExportTitle(blocks)));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for choice in Format::ALL {
                let label = i18n::text(lang, &Msg::ExportFormat(choice));
                if ui.show_selectable(choice == format, label).clicked() && choice != format {
                    request = Some(Request::Select(choice));
                }
            }
        });
        ui.add_space(4.0);
        show_preview(ui, format, preview, (size.y - CHROME).max(40.0));
        if let Some(error) = error {
            let color = ui.visuals().error_fg_color;
            ui.show_label(error.clone().small().color(color));
        }
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), ui.spacing().interact_size.y),
            Layout::right_to_left(Align::Center),
            |ui| {
                let copyable = !matches!(preview, Preview::Unavailable(_));
                ui.add_enabled_ui(copyable, |ui| {
                    if ui.show_button(i18n::text(lang, &Msg::Copy)).clicked() {
                        request = Some(Request::Copy);
                    }
                    if ui.show_button(i18n::text(lang, &Msg::ExportSave)).clicked() {
                        request = Some(Request::Save);
                    }
                });
                if ui.show_button(i18n::text(lang, &Msg::Close)).clicked() {
                    request = Some(Request::Close);
                }
            },
        );
    });
    request.or_else(|| modal.should_close().then_some(Request::Close))
}

/// The preview in a box `height` points high. Only the visible lines are laid out.
fn show_preview(ui: &mut Ui, format: Format, preview: &mut Preview, height: f32) {
    let visuals = ui.visuals();
    let (fill, text) = match preview {
        Preview::Colored {
            background,
            foreground,
            ..
        } => (*background, *foreground),
        _ => (visuals.extreme_bg_color, visuals.text_color()),
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(visuals.widgets.noninteractive.bg_stroke)
        .corner_radius(4)
        .inner_margin(PREVIEW_PADDING)
        .show(ui, |ui| {
            let inner = height - 2.0 * f32::from(PREVIEW_PADDING);
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), inner), Sense::hover());
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let ui = &mut ui;
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
            let area = ScrollArea::both()
                .id_salt(format!("{format:?}"))
                .auto_shrink([false, false]);
            let font = TextStyle::Monospace.resolve(ui.style());
            let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
            ui.spacing_mut().item_spacing.y = 0.0;
            match preview {
                Preview::Plain(lines) => {
                    area.show_rows(ui, row, lines.len(), |ui, range| {
                        for line in &lines[range] {
                            let mut job = LayoutJob::default();
                            job.append(line, 0.0, TextFormat::simple(font.clone(), text));
                            line_of(ui, job, row);
                        }
                    });
                }
                Preview::Colored { lines, .. } => {
                    area.show_rows(ui, row, lines.len(), |ui, range| {
                        for line in &lines[range] {
                            line_of(ui, job(line, &font), row);
                        }
                    });
                }
                Preview::Picture { image, texture } => {
                    let texture = texture.get_or_insert_with(|| {
                        ui.ctx().load_texture(
                            "export-preview",
                            image.clone(),
                            TextureOptions::LINEAR,
                        )
                    });
                    let size = texture.size_vec2() / ui.ctx().pixels_per_point();
                    let scale = (ui.available_width() / size.x).min(1.0);
                    let id = texture.id();
                    area.show(ui, |ui| {
                        ui.add(egui::Image::new((id, size * scale)));
                    });
                }
                Preview::Unavailable(why) => {
                    ui.centered_and_justified(|ui| {
                        ui.show_label(why.clone().weak());
                    });
                }
            }
        });
}

/// One preview line, never wrapped; an empty one keeps its height.
fn line_of(ui: &mut Ui, job: LayoutJob, row: f32) {
    if job.text.is_empty() {
        ui.allocate_space(vec2(1.0, row));
    } else {
        ui.add(Label::new(job).extend());
    }
}

fn job(pieces: &[Piece], font: &FontId) -> LayoutJob {
    let mut job = LayoutJob::default();
    for piece in pieces {
        let line = |drawn: bool| {
            if drawn {
                Stroke::new(1.0, piece.fg)
            } else {
                Stroke::NONE
            }
        };
        let format = TextFormat {
            italics: piece.italic,
            underline: line(piece.underline),
            strikethrough: line(piece.strikethrough),
            background: piece.bg,
            ..TextFormat::simple(font.clone(), piece.fg)
        };
        job.append(&piece.text, 0.0, format);
    }
    job
}

#[cfg(test)]
mod tests {
    use egui::{Event, PointerButton, Pos2, Rect, pos2};

    use super::*;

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
            request = request.or(show(ui, Lang::EnUs, 2, format, preview, None));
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
            assert!(format.bottom() <= line.top(), "{screen}");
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
        let why = i18n::text(Lang::EnUs, &Msg::ExportTooLarge(8192));
        let mut preview = Preview::Unavailable(why);
        let (texts, _) = settled(&ctx, screen, &mut preview);
        assert!(texts.iter().any(|(text, _)| text.contains("pixels")));
        let copy = find(&texts, "Copy").center();
        assert_eq!(click(&ctx, screen, &mut preview, copy), None);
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
}
