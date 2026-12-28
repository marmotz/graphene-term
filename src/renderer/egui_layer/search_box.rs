//! The search field shared by the egui views: a magnifier, the text, and a button
//! emptying it.

use egui::{
    Color32, CornerRadius, CursorIcon, Id, Margin, Pos2, Rect, Response, Sense, Shape, Stroke,
    TextEdit, Ui, pos2, vec2,
};

use crate::i18n::{self, Lang, Msg, TerminalMsg};

/// Corner radius of the emptying button under the mouse.
const RADIUS: u8 = 6;

/// Colors of a search box.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    /// The magnifier, and the emptying button at rest.
    pub icon: Color32,
    /// The emptying button under the mouse.
    pub hovered: Color32,
    /// Behind the emptying button under the mouse.
    pub hover: Color32,
}

/// What a search box did in a frame.
pub struct SearchBox {
    pub response: Response,
    /// Its button emptied it.
    pub cleared: bool,
}

/// A one-line field with a magnifier on its left, `hint` while it is empty, and a button
/// emptying it on its right while it holds text; `id` tells it from the other fields.
pub fn search_box(
    ui: &mut Ui,
    text: &mut String,
    id: &str,
    lang: Lang,
    hint: Msg,
    colors: Colors,
) -> SearchBox {
    let output = TextEdit::singleline(text)
        .id_salt(id)
        .hint_text(i18n::text(lang, &hint))
        .margin(Margin {
            left: 32,
            right: 30,
            top: 7,
            bottom: 7,
        })
        .desired_width(f32::INFINITY)
        .show(ui);
    let response = output.response.response;
    let rect = response.rect;
    let painter = ui.painter();
    painter.extend(magnifier(
        pos2(rect.left() + 17.0, rect.center().y),
        colors.icon,
    ));
    let mut cleared = false;
    if !text.is_empty() {
        let clear =
            Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(22.0, 22.0));
        let button = ui
            .interact(clear, Id::unique((id, "clear")), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::HelpClearSearch),
            ));
        let color = if button.hovered() {
            ui.painter()
                .rect_filled(clear, CornerRadius::same(RADIUS), colors.hover);
            colors.hovered
        } else {
            colors.icon
        };
        ui.painter().extend(cross(clear.center(), color));
        if button.clicked() {
            text.clear();
            cleared = true;
        }
    }
    SearchBox { response, cleared }
}

/// A magnifier centered on `center`, about 14 points wide.
fn magnifier(center: Pos2, color: Color32) -> Vec<Shape> {
    let lens = center + vec2(-1.5, -1.5);
    vec![
        Shape::circle_stroke(lens, 4.6, Stroke::new(1.6, color)),
        Shape::line_segment(
            [lens + vec2(3.4, 3.4), lens + vec2(7.0, 7.0)],
            Stroke::new(1.8, color),
        ),
    ]
}

/// A closing cross centered on `center`.
pub fn cross(center: Pos2, color: Color32) -> Vec<Shape> {
    let stroke = Stroke::new(1.6, color);
    let half = 4.5;
    vec![
        Shape::line_segment(
            [center + vec2(-half, -half), center + vec2(half, half)],
            stroke,
        ),
        Shape::line_segment(
            [center + vec2(half, -half), center + vec2(-half, half)],
            stroke,
        ),
    ]
}
