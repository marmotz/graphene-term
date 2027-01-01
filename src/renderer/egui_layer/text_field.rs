//! The egui drawing of a [`LineEdit`]: its text, caret, selection and the composition of
//! the input method. It never takes the keyboard of egui: the window handles the keys and
//! the input method, and edits the model.

use std::ops::Range;

use egui::{
    Color32, Context, CornerRadius, CursorIcon, Event, FontId, MouseWheelUnit, Pos2, Rect,
    Response, Sense, Shape, Stroke, TextStyle, Ui, Vec2, pos2, vec2,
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
#[derive(Clone, Copy)]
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
        ref font,
        ref colors,
        radius,
        ..
    } = *view;
    let line = ctx.fonts_mut(|fonts| fonts.row_height(font));
    let inner = Rect::from_center_size(
        rect.center(),
        vec2((rect.width() - 2.0 * padding.x).max(0.0), line),
    );
    let mut shapes = vec![Shape::rect_filled(
        rect,
        CornerRadius::same(radius),
        colors.background,
    )];
    let shown = Shown::new(field, preedit);
    let ime_area = line_shapes(ctx, view, inner, shown, &mut shapes);
    Painted { shapes, ime_area }
}

/// Adds to `shapes` the line of text `shown` in `inner`, with the hint, font, colors and
/// caret of `view`, and returns where the input method places its candidate window.
fn line_shapes(
    ctx: &Context,
    view: &FieldView<'_>,
    inner: Rect,
    shown: Shown,
    shapes: &mut Vec<Shape>,
) -> Rect {
    let FieldView {
        hint,
        ref font,
        ref colors,
        caret: shows_caret,
        ..
    } = *view;
    let line = inner.height();
    let mut measure = |text: &str| width(ctx, font, text);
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
    composition.map_or(caret, |(from, _)| {
        Rect::from_min_size(Pos2::new(inner.left() + from, inner.top()), caret.size())
    })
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

/// Rows a [`text_area`] shows at least and at most.
const AREA_ROWS: std::ops::RangeInclusive<usize> = 3..=12;

/// The part of `range` within `line`, from the start of the line.
fn within(range: &Range<usize>, line: &Range<usize>) -> Option<Range<usize>> {
    let (from, to) = (range.start.max(line.start), range.end.min(line.end));
    (from < to).then(|| from - line.start..to - line.start)
}

/// Where a [`text_area`] is scrolled, kept from one frame to the next.
#[derive(Clone, Copy, Default)]
struct AreaScroll {
    /// The first shown row, a fraction of a row being left by a touchpad.
    first: f32,
    /// The caret and the length of the text when last drawn: a change of either brings
    /// the line of the caret back into view.
    seen: (usize, usize),
}

/// The rows the wheel turns of the frame scroll by, a row being `line` points of a
/// touchpad and a page `page` rows. Positive goes down the text.
fn wheel_rows(ui: &Ui, line: f32, page: f32) -> f32 {
    ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => Some(match unit {
                    MouseWheelUnit::Line => -delta.y,
                    MouseWheelUnit::Point => -delta.y / line,
                    MouseWheelUnit::Page => -delta.y * page,
                }),
                _ => None,
            })
            .sum()
    })
}

/// Width of the scrollbar of a [`text_area`] and its distance from the right edge.
const BAR_WIDTH: f32 = 6.0;
const BAR_MARGIN: f32 = 3.0;

/// Where a [`text_area`] stands in its text.
struct Scrolled {
    /// The first shown row.
    first: usize,
    /// The thumb of the scrollbar, `None` when every line fits.
    thumb: Option<Rect>,
}

/// Scrolls a [`text_area`] of `total` lines drawn by `response`: where the wheel or the
/// scrollbar left it, brought back to the line of the caret when `seen` changed.
fn area_scroll(
    ui: &Ui,
    response: &Response,
    seen: (usize, usize),
    caret_line: usize,
    total: usize,
    line: f32,
) -> Scrolled {
    let rows = total.clamp(*AREA_ROWS.start(), *AREA_ROWS.end());
    let hidden = total.saturating_sub(rows) as f32;
    let mut scroll: AreaScroll = ui.data(|data| data.get_temp(response.id).unwrap_or_default());
    if scroll.seen != seen {
        // As little as needed to show the line of the caret.
        let lowest = (caret_line + 1).saturating_sub(rows);
        scroll.first = scroll.first.clamp(lowest as f32, caret_line as f32);
        scroll.seen = seen;
    }
    if response.contains_pointer() {
        scroll.first += wheel_rows(ui, line, rows as f32);
    }
    let rect = response.rect;
    let track = Rect::from_min_max(
        pos2(
            rect.right() - BAR_MARGIN - BAR_WIDTH,
            rect.top() + BAR_MARGIN,
        ),
        pos2(rect.right() - BAR_MARGIN, rect.bottom() - BAR_MARGIN),
    );
    let height = track.height() * rows as f32 / total.max(rows) as f32;
    let travel = track.height() - height;
    if hidden > 0.0 {
        // Over the text, so that a press on the bar does not move the caret.
        let bar = ui.interact(
            track.expand(BAR_MARGIN),
            response.id.with("scrollbar"),
            Sense::click_and_drag() - Sense::FOCUSABLE,
        );
        if let Some(at) = bar.interact_pointer_pos() {
            // The middle of the thumb follows the pointer.
            scroll.first = (at.y - track.top() - height / 2.0) / travel * hidden;
        }
    }
    scroll.first = scroll.first.clamp(0.0, hidden);
    ui.data_mut(|data| data.insert_temp(response.id, scroll));
    let first = scroll.first.round() as usize;
    let thumb = (hidden > 0.0).then(|| {
        let top = track.top() + travel * first as f32 / hidden;
        Rect::from_min_size(pos2(track.left(), top), vec2(BAR_WIDTH, height))
    });
    Scrolled { first, thumb }
}

/// [`field_with_caret`] for a field of several lines: it grows with its text, then
/// scrolls with the wheel over it or its scrollbar, and back to the line of the caret when that moves.
pub fn text_area(ui: &mut Ui, field: &LineEdit, preedit: Option<&str>, caret: bool) -> TextField {
    let font = TextStyle::Body.resolve(ui.style());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let shown = Shown::new(field, preedit);
    let mut start = 0;
    let lines: Vec<Range<usize>> = shown
        .text
        .split('\n')
        .map(|text| {
            let range = start..start + text.len();
            start = range.end + 1;
            range
        })
        .collect();
    let rows = lines.len().clamp(*AREA_ROWS.start(), *AREA_ROWS.end());
    let caret_line = lines
        .iter()
        .position(|range| shown.caret <= range.end)
        .unwrap_or(0);
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows as f32 * line + 2.0 * ROW_PADDING),
        Sense::click() - Sense::FOCUSABLE,
    );
    let response = response.on_hover_cursor(CursorIcon::Text);
    let seen = (shown.caret, shown.text.len());
    let Scrolled { first, thumb } = area_scroll(ui, &response, seen, caret_line, lines.len(), line);
    let colors = FieldColors {
        text: ui.visuals().text_color(),
        hint: ui.visuals().weak_text_color(),
        background: ui.visuals().extreme_bg_color,
        selection: ui.visuals().selection.bg_fill,
    };
    let inner_width = (rect.width() - 2.0 * TEXT_PADDING).max(0.0);
    let mut shapes = vec![Shape::rect_filled(
        rect,
        CornerRadius::same(4),
        colors.background,
    )];
    let mut ime_area = Rect::from_min_size(rect.min, vec2(1.0, line));
    for (row, (index, range)) in lines.iter().enumerate().skip(first).take(rows).enumerate() {
        let on_caret = index == caret_line;
        let inner = Rect::from_min_size(
            rect.min + vec2(TEXT_PADDING, ROW_PADDING + row as f32 * line),
            vec2(inner_width, line),
        );
        let part = Shown {
            text: shown.text[range.clone()].to_owned(),
            caret: if on_caret {
                shown.caret - range.start
            } else {
                0
            },
            selection: shown.selection.as_ref().and_then(|s| within(s, range)),
            composition: shown.composition.as_ref().and_then(|c| within(c, range)),
        };
        let view = FieldView {
            rect,
            padding: vec2(TEXT_PADDING, ROW_PADDING),
            field,
            preedit,
            hint: "",
            font: font.clone(),
            colors,
            radius: 4,
            caret: caret && on_caret,
        };
        let area = line_shapes(ui.ctx(), &view, inner, part, &mut shapes);
        if on_caret {
            ime_area = area;
        }
    }
    let composing = preedit.is_some_and(|text| !text.is_empty());
    let clicked = response
        .interact_pointer_pos()
        .filter(|_| response.clicked() && !composing)
        .map(|at| {
            let row = ((at.y - rect.top() - ROW_PADDING) / line).max(0.0) as usize;
            let range = &lines[(first + row).min(lines.len() - 1)];
            let text = &field.text()[range.clone()];
            // The line of the caret is scrolled to it, the others show their start.
            let on_caret = field.caret() >= range.start && field.caret() <= range.end;
            let mut row_field = LineEdit::new(text);
            row_field.click(if on_caret {
                field.caret() - range.start
            } else {
                0
            });
            range.start
                + row_field.offset_at(at.x - rect.left() - TEXT_PADDING, inner_width, |text| {
                    width(ui.ctx(), &font, text)
                })
        });
    if let Some(thumb) = thumb {
        shapes.push(Shape::rect_filled(
            thumb,
            CornerRadius::same(3),
            colors.hint,
        ));
    }
    ui.painter().with_clip_rect(rect).extend(shapes);
    TextField { clicked, ime_area }
}

#[cfg(test)]
mod tests;
