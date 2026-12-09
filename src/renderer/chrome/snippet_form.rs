//! Form filling the parameters of a snippet before it is inserted (pure, no GPU access):
//! one text field per parameter, the keys that move between them, the preview of the
//! command once filled, and where everything sits, centered like the command palette.

use std::collections::BTreeMap;

use winit::keyboard::{Key, NamedKey};

use super::command_palette::{MARGIN, MAX_WIDTH, PADDING, ROW_PADDING, TEXT_PADDING, TOP};
use super::tab_bar::UiMetrics;
use super::text_field::TextField;
use crate::renderer::UiFont;
use crate::snippets::template;
use crate::snippets::{Param, Snippet};
use crate::terminal::layout::Rect;

/// Most fields shown at once; the active one is always among them.
pub const MAX_FIELDS: usize = 6;
/// Most lines of the command shown in the preview, the rest being cut.
pub const PREVIEW_LINES: usize = 4;

/// What a key asks of the open form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormOutcome {
    /// Close the form and insert this text, the command with its parameters filled.
    Insert(String),
    /// Close the form and insert nothing.
    Cancel,
}

/// The open form of a snippet: a field per parameter of its command, each starting with
/// the default of the parameter and all selected, so that typing replaces it.
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetForm {
    name: String,
    description: String,
    command: String,
    params: Vec<Param>,
    fields: Vec<TextField>,
    active: usize,
}

impl SnippetForm {
    /// A form for the parameters of `snippet`, the first field active.
    pub fn new(snippet: &Snippet) -> Self {
        let params = snippet.fields();
        let fields = params
            .iter()
            .map(|param| TextField::with_selected(&param.default))
            .collect();
        Self {
            name: snippet.name.clone(),
            description: snippet.description.clone(),
            command: snippet.command.clone(),
            params,
            fields,
            active: 0,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The description of the snippet, on one line.
    pub fn description(&self) -> String {
        self.description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn params(&self) -> &[Param] {
        &self.params
    }

    /// The index of the field that takes the typed text.
    pub fn active(&self) -> usize {
        self.active
    }

    /// Makes the field `index` the active one. Returns whether it changed.
    pub fn focus(&mut self, index: usize) -> bool {
        if index >= self.fields.len() || index == self.active {
            return false;
        }
        self.active = index;
        true
    }

    /// The command with each parameter replaced by the text of its field.
    pub fn filled(&self) -> String {
        let values: BTreeMap<String, String> = self
            .params
            .iter()
            .zip(&self.fields)
            .map(|(param, field)| (param.name.clone(), field.text().to_owned()))
            .collect();
        template::fill(&self.command, &values)
    }

    /// Handles a key: `Tab` and `Down` go to the next field, `Shift+Tab` and `Up` to
    /// the previous one, both wrapping around, `Enter` inserts, `Escape` cancels, the
    /// other keys edit the active field (see [`TextField::key`]). `None` while the form
    /// stays open.
    pub fn key(&mut self, key: &Key, text: Option<&str>, shift: bool) -> Option<FormOutcome> {
        match key {
            Key::Named(NamedKey::Escape) => Some(FormOutcome::Cancel),
            Key::Named(NamedKey::Enter) => Some(FormOutcome::Insert(self.filled())),
            Key::Named(NamedKey::Tab) if shift => {
                self.step(-1);
                None
            }
            Key::Named(NamedKey::Tab | NamedKey::ArrowDown) => {
                self.step(1);
                None
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.step(-1);
                None
            }
            _ => {
                if let Some(field) = self.fields.get_mut(self.active) {
                    field.key(key, text);
                }
                None
            }
        }
    }

    /// Appends `typed`, committed by the input method, to the active field.
    pub fn insert(&mut self, typed: &str) {
        if let Some(field) = self.fields.get_mut(self.active) {
            field.insert(typed);
        }
    }

    fn step(&mut self, delta: isize) {
        let count = self.fields.len() as isize;
        if count > 0 {
            self.active = (self.active as isize + delta).rem_euclid(count) as usize;
        }
    }

    /// Index of the first field shown when at most [`MAX_FIELDS`] fit.
    fn first_shown(&self) -> usize {
        (self.active + 1).saturating_sub(MAX_FIELDS)
    }
}

/// A line of small text and where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub max_width: f32,
}

/// A parameter laid out: its name, its field and its help.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldRow {
    /// Index of the parameter in the form.
    pub index: usize,
    pub active: bool,
    pub label: Line,
    pub input: Rect,
    /// The text of the field, with the composition of the input method after it on the
    /// active one.
    pub text: Line,
    pub help: Option<Line>,
}

/// What is under a pixel of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormHit {
    /// The field of this parameter.
    Field(usize),
    /// The rest of the box.
    Box,
}

/// The form placed in a window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetFormLayout {
    pub rect: Rect,
    /// Name of the snippet, then its description when it has one.
    pub title: Line,
    pub description: Option<Line>,
    /// The fields shown, top to bottom.
    pub rows: Vec<FieldRow>,
    /// The text cursor in the active field, after its text and the composition.
    pub caret: Rect,
    /// Highlight behind the text of the active field while it is all selected.
    pub selection: Option<Rect>,
    /// The line under the composition of the input method, while there is one.
    pub composition: Option<Rect>,
    /// The frame of the preview of the filled command.
    pub preview: Rect,
    /// The lines of the preview, in a fixed-width font.
    pub preview_lines: Vec<Line>,
}

impl SnippetFormLayout {
    /// Lays `form` out in a `window`: centered and at most [`MAX_WIDTH`] wide like the
    /// palette, its top at [`TOP`] of the height. `composition` is the text being
    /// composed by the input method, shown after the text of the active field;
    /// `hint_line` is the line height of the small texts (descriptions and help);
    /// `measure` gives the width in pixels of a text in a font.
    pub fn new(
        form: &SnippetForm,
        composition: Option<&str>,
        window: Rect,
        metrics: UiMetrics,
        hint_line: f32,
        mut measure: impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let scale = metrics.scale;
        let line = metrics.line_height;
        let hint_line = hint_line.round();
        let (padding, row_padding, text_padding) =
            (PADDING * scale, ROW_PADDING * scale, TEXT_PADDING * scale);
        let width = (MAX_WIDTH * scale)
            .min(window.width - 2.0 * MARGIN * scale)
            .max(0.0)
            .round();
        let row_height = (line + 2.0 * row_padding).round();
        let x = (window.x + (window.width - width) / 2.0).round();
        let y = (window.y + window.height * TOP).round();
        let inner_x = x + padding;
        let inner_width = (width - 2.0 * padding).max(0.0);
        let text_width = (inner_width - 2.0 * text_padding).max(0.0);
        let thickness = scale.round().max(1.0);

        let mut cursor = y + padding;
        let title = Line {
            text: form.name().to_owned(),
            x: inner_x + text_padding,
            y: cursor + row_padding,
            max_width: text_width,
        };
        cursor += row_height;
        let description = Some(form.description())
            .filter(|description| !description.is_empty())
            .map(|text| {
                let described = Line {
                    text,
                    x: inner_x + text_padding,
                    y: cursor - row_padding,
                    max_width: text_width,
                };
                cursor += hint_line;
                described
            });
        cursor += padding;

        // The names share a column as wide as the longest one, within a third of the box.
        let label_width = form
            .params()
            .iter()
            .map(|param| measure(UiFont::Palette, &param.name))
            .fold(0.0_f32, f32::max)
            .min(inner_width / 3.0)
            .ceil();
        let input_x = inner_x + 2.0 * text_padding + label_width;
        let input_width = (inner_x + inner_width - input_x).max(0.0);
        let field_text_width = (input_width - 2.0 * text_padding).max(0.0);

        let first = form.first_shown();
        let mut rows = Vec::new();
        let mut caret = Rect {
            x: input_x + text_padding,
            y: cursor,
            width: thickness,
            height: line,
        };
        let mut selection = None;
        let mut composing = None;
        for (index, (param, field)) in form
            .params()
            .iter()
            .zip(&form.fields)
            .enumerate()
            .skip(first)
            .take(MAX_FIELDS)
        {
            let active = index == form.active();
            let input = Rect {
                x: input_x,
                y: cursor,
                width: input_width,
                height: row_height,
            };
            let text_x = input.x + text_padding;
            let text_y = input.y + row_padding;
            let composition = composition.filter(|text| active && !text.is_empty());
            let typed = format!("{}{}", field.text(), composition.unwrap_or_default());
            if active {
                let width_of = |measure: &mut dyn FnMut(UiFont, &str) -> f32, text: &str| {
                    if text.is_empty() {
                        0.0
                    } else {
                        measure(UiFont::Palette, text).min(field_text_width)
                    }
                };
                let field_end = width_of(&mut measure, field.text());
                let typed_end = width_of(&mut measure, &typed);
                caret = Rect {
                    x: (text_x + typed_end).round(),
                    y: text_y,
                    width: thickness,
                    height: line,
                };
                selection = (field.selected() && composition.is_none()).then(|| Rect {
                    x: text_x,
                    y: text_y,
                    width: field_end.round(),
                    height: line,
                });
                composing = composition.map(|_| {
                    let start = (text_x + field_end).round();
                    Rect {
                        x: start,
                        y: (text_y + line - thickness).round(),
                        width: (text_x + typed_end).round() - start,
                        height: thickness,
                    }
                });
            }
            cursor += row_height;
            let help = Some(param.description.split_whitespace().collect::<Vec<_>>())
                .filter(|words| !words.is_empty())
                .map(|words| {
                    let helped = Line {
                        text: words.join(" "),
                        x: text_x,
                        y: cursor,
                        max_width: field_text_width,
                    };
                    cursor += hint_line;
                    helped
                });
            rows.push(FieldRow {
                index,
                active,
                label: Line {
                    text: param.name.clone(),
                    x: inner_x + text_padding,
                    y: text_y,
                    max_width: label_width,
                },
                input,
                text: Line {
                    text: typed,
                    x: text_x,
                    y: text_y,
                    max_width: field_text_width,
                },
                help,
            });
            cursor += row_padding;
        }
        cursor += padding - row_padding;

        let filled = form.filled();
        let mut shown: Vec<&str> = filled.lines().take(PREVIEW_LINES).collect();
        if shown.is_empty() {
            shown.push("");
        }
        let cut = filled.lines().count() > PREVIEW_LINES;
        let preview = Rect {
            x: inner_x,
            y: cursor,
            width: inner_width,
            height: shown.len() as f32 * line + 2.0 * row_padding,
        };
        let last = shown.len() - 1;
        let preview_lines = shown
            .iter()
            .enumerate()
            .map(|(row, text)| Line {
                text: if cut && row == last {
                    format!("{text}…")
                } else {
                    (*text).to_owned()
                },
                x: preview.x + text_padding,
                y: preview.y + row_padding + row as f32 * line,
                max_width: text_width,
            })
            .collect();
        let bottom = preview.y + preview.height + padding;
        Self {
            rect: Rect {
                x,
                y,
                width,
                height: bottom - y,
            },
            title,
            description,
            rows,
            caret,
            selection,
            composition: composing,
            preview,
            preview_lines,
        }
    }

    /// What is under the pixel (`x`, `y`): a field, the rest of the box, or `None`
    /// outside of it.
    pub fn hit(&self, x: f32, y: f32) -> Option<FormHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        Some(
            self.rows
                .iter()
                .find(|row| row.input.contains(x, y))
                .map_or(FormHit::Box, |row| FormHit::Field(row.index)),
        )
    }

    /// Where the input method places its candidate window: the start of the composition
    /// while there is one, so the window stays put while typing, else the text cursor.
    pub fn ime_area(&self) -> Rect {
        match self.composition {
            Some(line) => Rect {
                x: line.x,
                ..self.caret
            },
            None => self.caret,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snippets::Origin;

    fn snippet(command: &str, params: &[(&str, &str, &str)]) -> Snippet {
        Snippet {
            name: "Checkout".into(),
            command: command.into(),
            description: "Switch\nbranch".into(),
            tags: Vec::new(),
            author: None,
            url: None,
            mail: None,
            updated: None,
            params: params
                .iter()
                .map(|(name, default, help)| Param {
                    name: (*name).into(),
                    default: (*default).into(),
                    description: (*help).into(),
                })
                .collect(),
            origin: Origin::Global,
        }
    }

    fn form() -> SnippetForm {
        SnippetForm::new(&snippet(
            "git checkout {{branch}} && git pull {{remote}}",
            &[
                ("branch", "main", "Branch to switch to"),
                ("remote", "", ""),
            ],
        ))
    }

    fn typed(form: &mut SnippetForm, text: &str) -> Option<FormOutcome> {
        form.key(&Key::Character(text.into()), Some(text), false)
    }

    fn named(form: &mut SnippetForm, key: NamedKey, shift: bool) -> Option<FormOutcome> {
        form.key(&Key::Named(key), None, shift)
    }

    #[test]
    fn fields_start_with_the_defaults_selected() {
        let form = form();
        assert_eq!(form.params().len(), 2);
        assert_eq!(form.fields[0].text(), "main");
        assert!(form.fields[0].selected());
        assert_eq!(form.fields[1].text(), "");
        assert_eq!(form.active(), 0);
        assert_eq!(form.filled(), "git checkout main && git pull ");
    }

    #[test]
    fn typing_replaces_the_default_then_appends() {
        let mut form = form();
        typed(&mut form, "dev");
        typed(&mut form, "x");
        assert_eq!(form.fields[0].text(), "devx");
        assert_eq!(form.filled(), "git checkout devx && git pull ");
    }

    #[test]
    fn tab_moves_between_fields_and_wraps() {
        let mut form = form();
        assert_eq!(named(&mut form, NamedKey::Tab, false), None);
        assert_eq!(form.active(), 1);
        typed(&mut form, "origin");
        assert_eq!(form.fields[0].text(), "main", "the other is intact");
        named(&mut form, NamedKey::Tab, false);
        assert_eq!(form.active(), 0, "after the last comes the first");
        named(&mut form, NamedKey::Tab, true);
        assert_eq!(form.active(), 1, "before the first comes the last");
        named(&mut form, NamedKey::ArrowUp, false);
        assert_eq!(form.active(), 0);
        named(&mut form, NamedKey::ArrowDown, false);
        assert_eq!(form.active(), 1);
        assert_eq!(form.filled(), "git checkout main && git pull origin");
    }

    #[test]
    fn enter_inserts_the_filled_command_and_escape_cancels() {
        let mut form = form();
        typed(&mut form, "dev");
        assert_eq!(
            named(&mut form, NamedKey::Enter, false),
            Some(FormOutcome::Insert(
                "git checkout dev && git pull ".to_owned()
            ))
        );
        assert_eq!(
            named(&mut form, NamedKey::Escape, false),
            Some(FormOutcome::Cancel)
        );
    }

    #[test]
    fn a_parameter_used_twice_has_one_field() {
        let mut form = SnippetForm::new(&snippet("echo {{a}} {{a}}", &[]));
        assert_eq!(form.params().len(), 1);
        typed(&mut form, "x");
        assert_eq!(form.filled(), "echo x x");
    }

    #[test]
    fn committed_text_goes_to_the_active_field() {
        let mut form = form();
        form.focus(1);
        form.insert("日本\n");
        assert_eq!(form.fields[1].text(), "日本");
        assert!(!form.focus(1), "already active");
        assert!(!form.focus(9), "no such field");
        assert!(form.focus(0));
        assert_eq!(form.active(), 0);
    }

    #[test]
    fn the_description_is_one_line() {
        assert_eq!(form().description(), "Switch branch");
    }

    const METRICS: UiMetrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };

    fn laid_out(form: &SnippetForm, composition: Option<&str>, window: Rect) -> SnippetFormLayout {
        SnippetFormLayout::new(form, composition, window, METRICS, 14.0, |_, text| {
            text.chars().count() as f32 * 8.0
        })
    }

    #[test]
    fn layout_is_centered_like_the_palette_and_stacked() {
        let form = form();
        let layout = laid_out(&form, None, Rect::from_size(1000, 600));
        assert_eq!(layout.rect.width, 600.0);
        assert_eq!(layout.rect.x, 200.0);
        assert_eq!(layout.rect.y, 90.0);
        assert_eq!(layout.title.text, "Checkout");
        let description = layout.description.as_ref().unwrap();
        assert_eq!(description.text, "Switch branch");
        assert!(layout.title.y < description.y);
        assert_eq!(layout.rows.len(), 2);
        let (first, second) = (&layout.rows[0], &layout.rows[1]);
        assert!(description.y < first.input.y);
        // A help line sits right under its field, the field after it below that.
        let help = first.help.as_ref().unwrap();
        assert_eq!(help.text, "Branch to switch to");
        assert_eq!(help.y, first.input.y + first.input.height);
        assert!(second.input.y >= help.y + 14.0);
        assert_eq!(second.help, None);
        // The labels share a column and the fields are aligned.
        assert_eq!(first.label.x, second.label.x);
        assert_eq!(first.input.x, second.input.x);
        assert_eq!(first.input.width, second.input.width);
        assert!(first.label.x + first.label.max_width < first.input.x);
        // The preview comes last, all inside the box.
        assert!(layout.preview.y >= second.input.y + second.input.height);
        let bottom = layout.rect.y + layout.rect.height;
        assert!(layout.preview.y + layout.preview.height < bottom);
        assert!(layout.rect.contains(layout.preview.x, layout.preview.y));
        for row in &layout.rows {
            assert!(layout.rect.contains(row.input.x, row.input.y));
            assert!(layout.rect.contains(
                row.input.x + row.input.width - 1.0,
                row.input.y + row.input.height - 1.0
            ));
        }
    }

    #[test]
    fn the_active_field_has_the_caret_and_the_selection() {
        let mut form = form();
        let layout = laid_out(&form, None, Rect::from_size(1000, 600));
        let row = &layout.rows[0];
        assert!(row.active && !layout.rows[1].active);
        let selection = layout.selection.unwrap();
        assert_eq!(selection.x, row.text.x);
        assert_eq!(selection.width, 32.0);
        assert_eq!(layout.caret.x, row.text.x + 32.0);
        assert_eq!(layout.caret.y, row.text.y);

        // Once typed in, the selection goes; moving on puts the caret on the other.
        typed(&mut form, "a");
        named(&mut form, NamedKey::Tab, false);
        let layout = laid_out(&form, None, Rect::from_size(1000, 600));
        assert_eq!(layout.selection, None);
        assert_eq!(layout.caret.x, layout.rows[1].text.x);
        assert_eq!(layout.caret.y, layout.rows[1].text.y);
    }

    #[test]
    fn the_preview_follows_the_fields() {
        let mut form = form();
        typed(&mut form, "dev");
        let layout = laid_out(&form, None, Rect::from_size(1000, 600));
        let lines: Vec<&str> = layout
            .preview_lines
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(lines, ["git checkout dev && git pull "]);
    }

    #[test]
    fn a_long_command_is_cut_after_a_few_lines() {
        let form = SnippetForm::new(&snippet("a {{x}}\nb\nc\nd\ne\nf", &[]));
        let layout = laid_out(&form, None, Rect::from_size(1000, 600));
        let lines: Vec<&str> = layout
            .preview_lines
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(lines, ["a ", "b", "c", "d…"]);
        assert_eq!(layout.preview.height, 4.0 * 18.0 + 8.0);
        let short = SnippetForm::new(&snippet("a {{x}}\nb", &[]));
        let short = laid_out(&short, None, Rect::from_size(1000, 600));
        assert_eq!(short.preview_lines.len(), 2);
        assert_eq!(short.preview_lines[1].text, "b", "nothing cut, no ellipsis");
    }

    #[test]
    fn many_fields_scroll_to_keep_the_active_one_shown() {
        let command = (0..9).map(|i| format!("{{{{p{i}}}}}")).collect::<String>();
        let mut form = SnippetForm::new(&snippet(&command, &[]));
        let window = Rect::from_size(1000, 900);
        let layout_of = |form: &SnippetForm| laid_out(form, None, window);
        let shown = |layout: &SnippetFormLayout| -> Vec<usize> {
            layout.rows.iter().map(|row| row.index).collect()
        };
        assert_eq!(shown(&layout_of(&form)), [0, 1, 2, 3, 4, 5]);
        form.focus(6);
        assert_eq!(shown(&layout_of(&form)), [1, 2, 3, 4, 5, 6]);
        form.focus(8);
        let layout = layout_of(&form);
        assert_eq!(shown(&layout), [3, 4, 5, 6, 7, 8]);
        assert!(layout.rows.last().unwrap().active);
        assert_eq!(layout.caret.y, layout.rows.last().unwrap().text.y);
    }

    #[test]
    fn a_click_finds_a_field_or_the_box() {
        let form = form();
        let layout = laid_out(&form, None, Rect::from_size(1000, 600));
        let input = layout.rows[1].input;
        assert_eq!(
            layout.hit(input.x + 2.0, input.y + 2.0),
            Some(FormHit::Field(1))
        );
        assert_eq!(
            layout.hit(layout.rect.x + 1.0, layout.rect.y + 1.0),
            Some(FormHit::Box)
        );
        assert_eq!(layout.hit(10.0, 10.0), None);
    }

    #[test]
    fn composition_is_shown_after_the_text_of_the_active_field() {
        let form = form();
        let window = Rect::from_size(1000, 600);
        let plain = laid_out(&form, None, window);
        assert_eq!(plain.composition, None);
        assert_eq!(plain.ime_area(), plain.caret);
        let composing = laid_out(&form, Some("ab"), window);
        let line = composing.composition.expect("composition line");
        let row = &composing.rows[0];
        assert_eq!(row.text.text, "mainab");
        assert_eq!(line.x, row.text.x + 32.0);
        assert_eq!(line.width, 16.0);
        assert_eq!(composing.caret.x, row.text.x + 48.0);
        assert_eq!(
            composing.selection, None,
            "no highlight under a composition"
        );
        assert_eq!(composing.ime_area().x, line.x);
        assert_eq!(laid_out(&form, Some(""), window).composition, None);
    }

    #[test]
    fn a_narrow_window_keeps_the_margins() {
        let form = form();
        let layout = laid_out(&form, None, Rect::from_size(300, 600));
        assert_eq!(layout.rect.width, 268.0);
        assert!(layout.rows[0].input.width > 0.0);
    }
}
