//! The egui drawing of a [`LineEdit`]: its text, caret, selection and the composition of
//! the input method. It never takes the keyboard of egui: the window handles the keys and
//! the input method, and edits the model.

use std::ops::Range;

use egui::{
    Align2, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, TextStyle, Ui, pos2, vec2,
};

use crate::input::line_edit::{self, LineEdit};

/// Room left and right of the text in the field, in points.
pub const TEXT_PADDING: f32 = 12.0;
/// Room above and below the text in the field, in points.
pub const ROW_PADDING: f32 = 4.0;

/// What a frame of a field gave.
pub struct TextField {
    /// Byte offset in the text of the model that was clicked.
    pub clicked: Option<usize>,
    /// Where the input method places its candidate window, in points: the start of the
    /// composition while there is one, so the window stays put while typing, else the
    /// caret.
    pub ime_area: Rect,
}

/// The text a field shows: the text of the model, the composition taking the place of its
/// selection, as the commit will.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    text: String,
    caret: usize,
    selection: Option<Range<usize>>,
    composition: Option<Range<usize>>,
}

impl Shown {
    fn new(field: &LineEdit, preedit: Option<&str>) -> Self {
        let Some(preedit) = preedit.filter(|text| !text.is_empty()) else {
            return Self {
                text: field.text().to_owned(),
                caret: field.caret(),
                selection: field.selection(),
                composition: None,
            };
        };
        let replaced = field.selection().unwrap_or(field.caret()..field.caret());
        let mut text = field.text().to_owned();
        text.replace_range(replaced.clone(), preedit);
        let end = replaced.start + preedit.len();
        Self {
            text,
            caret: end,
            selection: None,
            composition: Some(replaced.start..end),
        }
    }
}

/// Draws `field`, as wide as `ui`, with the text being composed by the input method;
/// `hint` is shown dimmed while both are empty.
pub fn text_field(ui: &mut Ui, field: &LineEdit, preedit: Option<&str>, hint: &str) -> TextField {
    let font = TextStyle::Body.resolve(ui.style());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let color = ui.visuals().text_color();
    // Not focusable: egui must not take the keyboard from the window.
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), line + 2.0 * ROW_PADDING),
        Sense::click() - Sense::FOCUSABLE,
    );
    let response = response.on_hover_cursor(CursorIcon::Text);
    let inner = rect.shrink2(vec2(TEXT_PADDING, ROW_PADDING));
    let mut measure = |text: &str| {
        ui.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), color))
            .size()
            .x
    };
    let shown = Shown::new(field, preedit);
    let view = line_edit::view(
        &shown.text,
        shown.caret,
        shown.selection.clone(),
        inner.width(),
        &mut measure,
    );
    let visible = &shown.text[view.start..];
    let clicked = response
        .interact_pointer_pos()
        // What is shown while composing is not the text of the model.
        .filter(|_| response.clicked() && shown.composition.is_none())
        .map(|at| view.start + line_edit::offset_at(visible, at.x - inner.left(), &mut measure));
    let composition = shown.composition.map(|range| {
        let offset =
            |at: usize| measure(&shown.text[view.start..at.max(view.start)]).min(inner.width());
        (offset(range.start), offset(range.end))
    });

    let caret = Rect::from_min_size(
        pos2(inner.left() + view.caret, inner.top()),
        vec2(1.0, line),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, CornerRadius::same(4), ui.visuals().extreme_bg_color);
    if let Some((from, to)) = view.selection {
        painter.rect_filled(
            Rect::from_min_max(
                pos2(inner.left() + from, inner.top()),
                pos2(inner.left() + to, inner.bottom()),
            ),
            CornerRadius::ZERO,
            ui.visuals().selection.bg_fill,
        );
    }
    if shown.text.is_empty() {
        let dim = ui.visuals().weak_text_color();
        painter.text(inner.min, Align2::LEFT_TOP, hint, font, dim);
    } else {
        painter.text(inner.min, Align2::LEFT_TOP, visible, font, color);
    }
    if let Some((from, to)) = composition {
        let y = inner.bottom() - 0.5;
        painter.line_segment(
            [pos2(inner.left() + from, y), pos2(inner.left() + to, y)],
            Stroke::new(1.0, color),
        );
    }
    painter.rect_filled(caret, CornerRadius::ZERO, color);
    let ime_area = composition.map_or(caret, |(from, _)| {
        Rect::from_min_size(Pos2::new(inner.left() + from, inner.top()), caret.size())
    });
    TextField { clicked, ime_area }
}

#[cfg(test)]
mod tests;
