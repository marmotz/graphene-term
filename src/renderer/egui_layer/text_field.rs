//! The egui drawing of a [`LineEdit`]: its text, caret, selection and the composition of
//! the input method. It never takes the keyboard of egui: the window handles the keys and
//! the input method, and edits the model.

use std::ops::Range;

use egui::{
    Color32, Context, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke,
    TextStyle, Ui, Vec2, pos2, vec2,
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

/// The colors of a field.
pub(super) struct FieldColors {
    pub(super) text: Color32,
    /// The text of the hint.
    pub(super) hint: Color32,
    pub(super) background: Color32,
    pub(super) selection: Color32,
}

/// The box of a field and what it shows.
pub(super) struct FieldView<'a> {
    pub(super) rect: Rect,
    /// Room left and right, and above and below the text, in points.
    pub(super) padding: Vec2,
    pub(super) field: &'a LineEdit,
    pub(super) preedit: Option<&'a str>,
    /// Shown dimmed while the field and the composition are empty.
    pub(super) hint: &'a str,
    pub(super) font: FontId,
    pub(super) colors: FieldColors,
    /// Corner radius of the background, in points.
    pub(super) radius: u8,
    /// Whether the caret is drawn: the field has the keyboard.
    pub(super) caret: bool,
}

/// What [`field_shapes`] drew: its shapes, to clip to the field, and where the input
/// method places its candidate window.
pub(super) struct Painted {
    pub(super) shapes: Vec<Shape>,
    pub(super) ime_area: Rect,
}

/// Width of `text` in `font`.
fn width(ctx: &Context, font: &FontId, text: &str) -> f32 {
    ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE))
        .size()
        .x
}

/// The shapes of the field `view`, with the fonts of `ctx`, during one of its passes.
pub(super) fn field_shapes(ctx: &Context, view: &FieldView<'_>) -> Painted {
    let FieldView {
        rect,
        padding,
        field,
        preedit,
        hint,
        ref font,
        ref colors,
        radius,
        caret: shows_caret,
    } = *view;
    let line = ctx.fonts_mut(|fonts| fonts.row_height(font));
    let inner = Rect::from_center_size(
        rect.center(),
        vec2((rect.width() - 2.0 * padding.x).max(0.0), line),
    );
    let mut measure = |text: &str| width(ctx, font, text);
    let shown = Shown::new(field, preedit);
    let line_view = line_edit::view(
        &shown.text,
        shown.caret,
        shown.selection.clone(),
        inner.width(),
        &mut measure,
    );
    let visible = &shown.text[line_view.start..];
    let composition = shown.composition.map(|range| {
        let offset = |at: usize| {
            measure(&shown.text[line_view.start..at.max(line_view.start)]).min(inner.width())
        };
        (offset(range.start), offset(range.end))
    });
    let caret = Rect::from_min_size(
        pos2(inner.left() + line_view.caret, inner.top()),
        vec2(1.0, line),
    );

    let mut shapes = vec![Shape::rect_filled(
        rect,
        CornerRadius::same(radius),
        colors.background,
    )];
    if let Some((from, to)) = line_view.selection {
        shapes.push(Shape::rect_filled(
            Rect::from_min_max(
                pos2(inner.left() + from, inner.top()),
                pos2(inner.left() + to, inner.bottom()),
            ),
            CornerRadius::ZERO,
            colors.selection,
        ));
    }
    let (text, color) = if shown.text.is_empty() {
        (hint, colors.hint)
    } else {
        (visible, colors.text)
    };
    let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), color));
    shapes.push(Shape::galley(inner.min, galley, color));
    if let Some((from, to)) = composition {
        let y = inner.bottom() - 0.5;
        shapes.push(Shape::line_segment(
            [pos2(inner.left() + from, y), pos2(inner.left() + to, y)],
            Stroke::new(1.0, colors.text),
        ));
    }
    if shows_caret {
        shapes.push(Shape::rect_filled(caret, CornerRadius::ZERO, colors.text));
    }
    let ime_area = composition.map_or(caret, |(from, _)| {
        Rect::from_min_size(Pos2::new(inner.left() + from, inner.top()), caret.size())
    });
    Painted { shapes, ime_area }
}

/// Draws `field`, as wide as `ui`, with the text being composed by the input method;
/// `hint` is shown dimmed while both are empty.
pub fn text_field(ui: &mut Ui, field: &LineEdit, preedit: Option<&str>, hint: &str) -> TextField {
    field_with_caret(ui, field, preedit, hint, true)
}

/// [`text_field`] of a box with several fields: only the one with the keyboard shows its
/// `caret`.
pub fn field_with_caret(
    ui: &mut Ui,
    field: &LineEdit,
    preedit: Option<&str>,
    hint: &str,
    caret: bool,
) -> TextField {
    let font = TextStyle::Body.resolve(ui.style());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    // Not focusable: egui must not take the keyboard from the window.
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), line + 2.0 * ROW_PADDING),
        Sense::click() - Sense::FOCUSABLE,
    );
    let response = response.on_hover_cursor(CursorIcon::Text);
    let painted = field_shapes(
        ui.ctx(),
        &FieldView {
            rect,
            padding: vec2(TEXT_PADDING, ROW_PADDING),
            field,
            preedit,
            hint,
            font: font.clone(),
            colors: FieldColors {
                text: ui.visuals().text_color(),
                hint: ui.visuals().weak_text_color(),
                background: ui.visuals().extreme_bg_color,
                selection: ui.visuals().selection.bg_fill,
            },
            radius: 4,
            caret,
        },
    );
    // What is shown while composing is not the text of the model.
    let composing = preedit.is_some_and(|text| !text.is_empty());
    let clicked = response
        .interact_pointer_pos()
        .filter(|_| response.clicked() && !composing)
        .map(|at| {
            let inner = rect.width() - 2.0 * TEXT_PADDING;
            field.offset_at(at.x - rect.left() - TEXT_PADDING, inner, |text| {
                width(ui.ctx(), &font, text)
            })
        });
    ui.painter().with_clip_rect(rect).extend(painted.shapes);
    TextField {
        clicked,
        ime_area: painted.ime_area,
    }
}

#[cfg(test)]
mod tests;
