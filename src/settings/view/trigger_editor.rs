//! The trigger editor of the triggers section: its fields, the actions of a match, and
//! the lines of the active pane the pattern matches.

use alacritty_terminal::vte::ansi::Rgb;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Color32, ComboBox, FontId, Frame, Grid, Label, Margin, Sense, TextEdit, TextStyle, Ui, Vec2,
};

use super::{Edits, FIELD_WIDTH, HINT_GAP, ROW_GAP, View, error_label, group};
use crate::i18n::{self, Lang, Msg, SettingsMsg, TerminalMsg};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::renderer::frame::{TRIGGER_TINT, blend};
use crate::settings::model::SettingsModel;
use crate::settings::trigger_editor::{Preview, Target, TriggerEditor};
use crate::theme::palette::Palette;
use crate::timeline::triggers::{HighlightMode, TriggerColor};

/// Space between the columns of the fields, in points.
const COLUMN_GAP: f32 = 16.0;
/// Height of the pattern field, in rows.
const PATTERN_ROWS: usize = 3;
/// Diameter of the color swatches, in points.
const SWATCH: f32 = 10.0;

const COLORS: [TriggerColor; 6] = [
    TriggerColor::Red,
    TriggerColor::Yellow,
    TriggerColor::Green,
    TriggerColor::Blue,
    TriggerColor::Magenta,
    TriggerColor::Cyan,
];

impl View {
    #[expect(clippy::too_many_lines, reason = "egui layout of one form")]
    pub(super) fn trigger_editor(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let Some(editor) = self.triggers.editor.as_mut() else {
            return;
        };
        let palette = editor
            .palette
            .get_or_insert_with(|| model.active_palette())
            .clone();
        let label = |msg: Msg| i18n::text(lang, &msg);
        let title = label(match editor.target {
            Target::Replace(_) => Msg::Settings(SettingsMsg::TriggerEditorExisting),
            Target::New | Target::Customize(_) => Msg::Settings(SettingsMsg::TriggerEditorNew),
        });
        let (mut save, mut cancel) = (false, false);
        group(ui, Some(title), |ui| {
            let right = ui.max_rect().right();
            Grid::new("trigger_editor_fields")
                .num_columns(2)
                .spacing([COLUMN_GAP, ROW_GAP])
                .show(ui, |ui| {
                    ui.show_label(label(Msg::Settings(SettingsMsg::TriggerName)));
                    ui.add(
                        TextEdit::singleline(&mut editor.name)
                            .id_salt("trigger_name")
                            .desired_width(FIELD_WIDTH),
                    );
                    ui.end_row();
                    ui.show_label(label(Msg::Settings(SettingsMsg::TriggerPattern)));
                    // The rest of the box, wrapped on several lines: a pattern may be long.
                    ui.add(
                        TextEdit::multiline(&mut editor.pattern)
                            .id_salt("trigger_pattern")
                            .font(TextStyle::Monospace)
                            .desired_rows(PATTERN_ROWS)
                            .return_key(None)
                            .desired_width(
                                right - ui.cursor().left() - ui.spacing().item_spacing.x,
                            ),
                    );
                    ui.end_row();
                    // A match stays on one line: pasted line breaks are dropped.
                    editor.pattern.retain(|c| !matches!(c, '\n' | '\r'));
                    ui.allocate_space(Vec2::ZERO);
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut editor.regex,
                            label(Msg::Settings(SettingsMsg::TriggerRegex)),
                        );
                        ui.checkbox(
                            &mut editor.case_sensitive,
                            label(Msg::Settings(SettingsMsg::TriggerCaseSensitive)),
                        );
                    });
                    ui.end_row();
                    if editor.invalid_regex() {
                        ui.allocate_space(Vec2::ZERO);
                        error_label(ui, label(Msg::Settings(SettingsMsg::TriggerInvalidRegex)));
                        ui.end_row();
                    }
                });
            ui.add_space(HINT_GAP);
            ui.checkbox(
                &mut editor.highlight,
                label(Msg::Settings(SettingsMsg::TriggerHighlight)),
            );
            if editor.highlight {
                ui.indent("trigger_highlight", |ui| {
                    ui.horizontal(|ui| {
                        for mode in [HighlightMode::Match, HighlightMode::Line] {
                            let text =
                                label(Msg::Settings(SettingsMsg::TriggerHighlightMode(mode)));
                            ui.radio_value(&mut editor.mode, mode, text);
                        }
                        ui.add_space(COLUMN_GAP);
                        color_choice(ui, lang, &palette, &mut editor.color);
                    });
                });
            }
            ui.checkbox(
                &mut editor.notify,
                label(Msg::Settings(SettingsMsg::TriggerNotify)),
            );
            ui.checkbox(
                &mut editor.bookmark,
                label(Msg::Settings(SettingsMsg::TriggerBookmark)),
            );
            ui.add_space(HINT_GAP);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(editor.valid(), |ui| {
                    save = ui
                        .show_button(label(Msg::Settings(SettingsMsg::TriggerSave)))
                        .clicked();
                });
                cancel = ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked();
            });
        });
        let preview = editor.preview().cloned();
        group(
            ui,
            Some(label(Msg::Settings(SettingsMsg::TriggerPreviewTitle))),
            |ui| {
                if let Some(preview) = &preview {
                    preview_lines(ui, lang, &palette, editor, preview);
                }
            },
        );
        if save {
            edits.trigger_ops.extend(editor.save());
        }
        if save || cancel {
            self.triggers.editor = None;
        }
    }
}

pub(super) fn color32(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// A dot of the color `fill`.
pub(super) fn swatch(ui: &mut Ui, fill: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), SWATCH / 2.0, fill);
}

fn color_choice(ui: &mut Ui, lang: Lang, palette: &Palette, color: &mut TriggerColor) {
    let label = |color| i18n::text(lang, &Msg::Settings(SettingsMsg::TriggerColor(color)));
    let fill = |color: TriggerColor| color32(palette.named(color.named()));
    swatch(ui, fill(*color));
    ComboBox::from_id_salt("trigger_color")
        .selected_text(label(*color))
        .show_ui(ui, |ui| {
            for choice in COLORS {
                ui.horizontal(|ui| {
                    swatch(ui, fill(choice));
                    if ui
                        .show_selectable(*color == choice, label(choice))
                        .clicked()
                    {
                        *color = choice;
                    }
                });
            }
        });
}

/// The number of matches, then the matching lines in the colors of the terminal.
fn preview_lines(
    ui: &mut Ui,
    lang: Lang,
    palette: &Palette,
    editor: &TriggerEditor,
    preview: &Preview,
) {
    let label = |msg: Msg| i18n::text(lang, &msg);
    if !preview.output {
        ui.show_label(label(Msg::Settings(SettingsMsg::TriggerPreviewNone)).weak());
        return;
    }
    if editor.pattern.is_empty() || editor.invalid_regex() {
        return;
    }
    let count = Msg::Settings(SettingsMsg::TriggerPreviewCount {
        count: preview.total,
        capped: preview.capped,
    });
    ui.show_label(label(count).weak().small());
    if preview.lines.is_empty() {
        return;
    }
    ui.add_space(ROW_GAP);
    let tint = color32(blend(
        palette.background,
        palette.named(editor.color.named()),
        TRIGGER_TINT,
    ));
    let whole = editor.highlight && editor.mode == HighlightMode::Line;
    let font = FontId::monospace(TextStyle::Monospace.resolve(ui.style()).size);
    let format = |background| TextFormat {
        font_id: font.clone(),
        color: color32(palette.foreground),
        background,
        ..TextFormat::default()
    };
    let plain = format(if whole { tint } else { Color32::TRANSPARENT });
    let marked = format(tint);
    Frame::new()
        .fill(color32(palette.background))
        .corner_radius(ui.visuals().widgets.noninteractive.corner_radius)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for line in &preview.lines {
                let mut job = LayoutJob::default();
                let mut at = 0;
                for range in &line.matches {
                    let start = range.start.max(at);
                    let end = range.end.max(start);
                    job.append(&line.text[at..start], 0.0, plain.clone());
                    job.append(&line.text[start..end], 0.0, marked.clone());
                    at = end;
                }
                job.append(&line.text[at..], 0.0, plain.clone());
                ui.add(Label::new(job).wrap());
            }
        });
}
