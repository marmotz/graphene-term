//! Drawing of the export window: a box over the whole window holding the format choice,
//! what to hide, a scrollable preview and the buttons.

mod text;

pub use text::Selection;

use crate::i18n::ActionMsg;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Color32, ColorImage, FontId, Layout, ScrollArea, Sense, Stroke, TextStyle,
    TextureHandle, TextureOptions, Ui, vec2,
};

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::timeline::export::Format;
use crate::timeline::export::lines::{Position, Source};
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Select(Format),
    /// Hide the detected secrets, or show them.
    MaskSecrets(bool),
    /// Hide the user, the machine and the home directory, or show them.
    MaskIdentity(bool),
    /// Show a hidden value, everywhere.
    Restore(String),
    /// Hide a restored value again.
    HideAgain(String),
    /// Hide what is selected between two positions of the preview, everywhere.
    Mask {
        from: Position,
        to: Position,
    },
    Copy,
    /// Write the shown format to a file chosen in the system dialog.
    Save,
    Close,
}

/// What the window shows.
pub struct Content<'a> {
    /// How many blocks are exported.
    pub blocks: usize,
    pub format: Format,
    pub redaction: &'a Redaction,
    pub preview: &'a mut Preview,
    /// Where each line of a text preview comes from.
    pub sources: &'a [Option<Source>],
    pub selection: &'a mut Option<Selection>,
    /// Why the last copy or save failed.
    pub error: Option<&'a UiText>,
}

/// Draws the window showing `content`.
pub fn show(ui: &mut Ui, lang: Lang, content: Content<'_>) -> Option<Request> {
    let Content {
        blocks,
        format,
        redaction,
        preview,
        sources,
        selection,
        error,
    } = content;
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
        // The picture takes no correction: say where they are made.
        let mut note = 0.0;
        if format == Format::Png {
            let text = i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportPictureCorrections));
            note = ui.show_label(text.weak().small()).rect.height() + ui.spacing().item_spacing.y;
        }
        ui.add_space(4.0);
        // A narrow window gives the button hiding the selection a row of its own, taken
        // from the preview so that its lines stay in place.
        let own_row = !fits_one_row(ui, lang);
        let mut taken = note;
        if own_row && offered(preview, selection.as_ref()).is_some() {
            taken += ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        }
        let height = (size.y - CHROME - taken).max(40.0);
        let marked = Marked {
            format,
            sources,
            selection: &mut *selection,
        };
        if let Some(asked) = show_preview(ui, lang, preview, marked, height) {
            request = Some(asked);
        }
        if let Some(error) = error {
            let color = ui.visuals().error_fg_color;
            ui.show_label(error.clone().small().color(color));
        }
        ui.add_space(8.0);
        let offered = offered(preview, selection.as_ref());
        if let Some(asked) = show_buttons(ui, lang, preview, offered, own_row) {
            request = Some(asked);
        }
    });
    request.or_else(|| modal.closed.then_some(Request::Close))
}

/// The buttons of the window, from the right one: what each says, and what it asks.
const BUTTONS: [(Msg, Request); 3] = [
    (Msg::Action(ActionMsg::Copy), Request::Copy),
    (Msg::Terminal(TerminalMsg::ExportSave), Request::Save),
    (Msg::Terminal(TerminalMsg::Close), Request::Close),
];

/// What the button hiding the selection would hide: the ends of a selection which is
/// not blank.
fn offered(preview: &Preview, selection: Option<&Selection>) -> Option<(Position, Position)> {
    selection
        .filter(|selection| selects_text(preview, selection))
        .map(Selection::ends)
}

/// Whether the button hiding the selection fits beside the others.
fn fits_one_row(ui: &mut Ui, lang: Lang) -> bool {
    let font = TextStyle::Button.resolve(ui.style());
    let padding = 2.0 * ui.spacing().button_padding.x;
    let spacing = ui.spacing().item_spacing.x;
    let hide = Msg::Terminal(TerminalMsg::ExportMaskSelection);
    let width: f32 = BUTTONS
        .iter()
        .map(|(msg, _)| msg)
        .chain([&hide])
        .map(|msg| {
            let text = i18n::text(lang, msg).to_string();
            let color = Color32::PLACEHOLDER;
            let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(text, font.clone(), color));
            galley.size().x + padding + spacing
        })
        .sum();
    width <= ui.available_width()
}

/// The buttons under the preview, with the one hiding what is `offered`, on a row of
/// its own above them when `own_row`.
fn show_buttons(
    ui: &mut Ui,
    lang: Lang,
    preview: &Preview,
    offered: Option<(Position, Position)>,
    own_row: bool,
) -> Option<Request> {
    let mut request = None;
    let hide = |ui: &mut Ui, request: &mut Option<Request>| {
        if let Some((from, to)) = offered {
            let label = i18n::text(lang, &Msg::Terminal(TerminalMsg::ExportMaskSelection));
            if ui.show_button(label).clicked() {
                *request = Some(Request::Mask { from, to });
            }
        }
    };
    if own_row {
        hide(ui, &mut request);
    }
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| {
            let copyable = !matches!(preview, Preview::Unavailable(_));
            for (msg, asked) in &BUTTONS {
                let enabled = copyable || *asked == Request::Close;
                let label = i18n::text(lang, msg);
                if ui
                    .add_enabled_ui(enabled, |ui| ui.show_button(label).clicked())
                    .inner
                {
                    request = Some(asked.clone());
                }
            }
            // At the other end of the row.
            if !own_row {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    hide(ui, &mut request);
                });
            }
        },
    );
    request
}

/// The characters of the line `number` of a text preview, `None` without one.
fn line_text(preview: &Preview, number: usize) -> Option<String> {
    match preview {
        Preview::Plain(lines) => lines.get(number).cloned(),
        Preview::Colored { lines, .. } => lines
            .get(number)
            .map(|line| line.iter().map(|piece| piece.text.as_str()).collect()),
        Preview::Picture { .. } | Preview::Unavailable(_) => None,
    }
}

/// Whether `selection` holds something else than blanks.
fn selects_text(preview: &Preview, selection: &Selection) -> bool {
    let (_, to) = selection.ends();
    let text = selection.text(to.line + 1, |number| {
        line_text(preview, number).unwrap_or_default()
    });
    !text.trim().is_empty()
}

/// What the preview shows over its lines.
struct Marked<'a> {
    format: Format,
    sources: &'a [Option<Source>],
    selection: &'a mut Option<Selection>,
}

/// The preview in a box `height` points high. Only the visible lines are laid out.
fn show_preview(
    ui: &mut Ui,
    lang: Lang,
    preview: &mut Preview,
    marked: Marked<'_>,
    height: f32,
) -> Option<Request> {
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
                .id_salt(format!("{:?}", marked.format))
                .auto_shrink([false, false]);
            let font = TextStyle::Monospace.resolve(ui.style());
            let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
            ui.spacing_mut().item_spacing.y = 0.0;
            let count = match preview {
                Preview::Plain(lines) => lines.len(),
                Preview::Colored { lines, .. } => lines.len(),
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
                    return None;
                }
                Preview::Unavailable(why) => {
                    ui.centered_and_justified(|ui| {
                        ui.show_label(why.clone().weak());
                    });
                    return None;
                }
            };
            let line = |number: usize| line_text(preview, number).unwrap_or_default();
            let drawn = |number: usize| match &*preview {
                Preview::Colored { lines, .. } => job(&lines[number], &font),
                _ => {
                    let mut drawn = LayoutJob::default();
                    let format = TextFormat::simple(font.clone(), text);
                    drawn.append(&line(number), 0.0, format);
                    drawn
                }
            };
            let lines = text::Lines {
                count,
                text: &line,
                job: &drawn,
                sources: marked.sources,
                color: text,
            };
            text::show(ui, area, row, &lines, marked.selection, lang)
        })
        .inner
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
