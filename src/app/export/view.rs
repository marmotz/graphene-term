//! Drawing of the export window: a box over the whole window holding the format choice,
//! what to hide, a scrollable preview and the buttons.

use crate::i18n::ActionMsg;
use egui::text::{LayoutJob, TextFormat};
use egui::text_selection::LabelSelectionState;
use egui::{
    Align, Color32, ColorImage, FontId, Layout, ScrollArea, Sense, Stroke, TextStyle,
    TextureHandle, TextureOptions, Ui, vec2,
};

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::timeline::export::Format;
use crate::timeline::export::redact::Redaction;

/// Largest size of the box, in points.
const SIZE: egui::Vec2 = vec2(760.0, 560.0);
/// Room left around the box, in points.
const MARGIN: f32 = 24.0;
/// Room between the edges of the box and what it holds, in points.
const PADDING: i8 = 20;
/// Height the box takes besides its preview, in points.
const CHROME: f32 = 204.0;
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

impl Piece {
    /// The part of the run at `range`, a range of bytes of its text, drawn alike.
    pub fn cut(&self, range: std::ops::Range<usize>) -> Self {
        Self {
            text: self.text[range].to_owned(),
            fg: self.fg,
            bg: self.bg,
            italic: self.italic,
            underline: self.underline,
            strikethrough: self.strikethrough,
        }
    }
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
    /// Hide the detected secrets, or show them.
    MaskSecrets(bool),
    /// Hide the user, the machine and the home directory, or show them.
    MaskIdentity(bool),
    Copy,
    /// Write the shown format to a file chosen in the system dialog.
    Save,
    Close,
}

/// Draws the window exporting `blocks` blocks as `format`, hiding what `redaction`
/// says, with the `error` of the last copy under the preview.
pub fn show(
    ui: &mut Ui,
    lang: Lang,
    blocks: usize,
    format: Format,
    redaction: &Redaction,
    preview: &mut Preview,
    error: Option<&UiText>,
) -> Option<Request> {
    let mut request = None;
    let room = ui.ctx().content_rect().size() - vec2(2.0 * MARGIN, 2.0 * MARGIN);
    let size = room.min(SIZE).max(vec2(240.0, 200.0));
    let modal = ModalBox {
        id: "export",
        width: size.x,
        padding: PADDING,
        placement: Placement::Center,
    };
    let modal = modal.show(ui.ctx(), |ui| {
        ui.show_heading(i18n::text(
            lang,
            &Msg::Terminal(TerminalMsg::ExportTitle { count: blocks }),
        ));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for choice in Format::ALL {
                let label = i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportFormat(choice)));
                if ui.show_selectable(choice == format, label).clicked() && choice != format {
                    request = Some(Request::Select(choice));
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let mut secrets = redaction.secrets;
            let label = i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportMaskSecrets));
            if ui.checkbox(&mut secrets, label).changed() {
                request = Some(Request::MaskSecrets(secrets));
            }
            ui.add_space(8.0);
            let mut identity = redaction.identity;
            let label = i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportMaskIdentity));
            if ui.checkbox(&mut identity, label).changed() {
                request = Some(Request::MaskIdentity(identity));
            }
        });
        let hint = i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportMaskHint));
        ui.show_label(hint.weak().small());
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
                    if ui
                        .show_button(i18n::text(lang, &Msg::Action(ActionMsg::Copy)))
                        .clicked()
                    {
                        request = Some(Request::Copy);
                    }
                    if ui
                        .show_button(i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportSave)))
                        .clicked()
                    {
                        request = Some(Request::Save);
                    }
                });
                if ui
                    .show_button(i18n::text(lang, &Msg::Terminal(TerminalMsg::Close)))
                    .clicked()
                {
                    request = Some(Request::Close);
                }
            },
        );
    });
    request.or_else(|| modal.closed.then_some(Request::Close))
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

/// One preview line, never wrapped. It is selectable over the whole width of the
/// preview, so a selection can start right of its text or on an empty line.
fn line_of(ui: &mut Ui, mut job: LayoutJob, row: f32) {
    job.wrap.max_width = f32::INFINITY;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let size = vec2(
        ui.available_width().max(galley.size().x),
        row.max(galley.size().y),
    );
    // Not focusable: `Tab` must not walk through the lines.
    let sense = Sense::click_and_drag() - Sense::FOCUSABLE;
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let color = ui.visuals().text_color();
        LabelSelectionState::label_text_selection(
            ui,
            &response,
            rect.min,
            galley,
            color,
            Stroke::NONE,
        );
    }
}

pub(crate) fn job(pieces: &[Piece], font: &FontId) -> LayoutJob {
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
mod tests;
