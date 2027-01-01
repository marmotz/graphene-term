//! The egui drawing of a [`ContextMenu`] and of its open submenus, over the window left
//! undimmed. It only paints, over everything egui draws: the window handles the keys and
//! the pointer, which hits the layout kept here by the model.

use alacritty_terminal::vte::ansi::Rgb;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, Context, CornerRadius, FontFamily, FontId, Id, LayerId, Order, Painter, Rect,
    Stroke, StrokeKind, TextStyle, pos2, vec2,
};

use crate::renderer::chrome::context_menu::{ContextMenu, MenuRow};
use crate::renderer::egui_layer::fonts;
use crate::renderer::frame::blend;
use crate::terminal::layout::Rect as LayoutRect;
use crate::theme::palette::UiColors;

/// Opacity of the background of the selected row, matching the shortcuts table in the
/// settings.
const HOVER_HIGHLIGHT: f32 = 0.45;
/// Space between the arrow of a submenu and the right edge of its row, in points.
const ARROW_PADDING: f32 = 12.0;
/// Widest line of the reason of a greyed out entry, and the space around it, in points.
const REASON_WIDTH: f32 = 280.0;
const REASON_PADDING: f32 = 8.0;

/// The colors of the rows, from the theme.
struct Colors {
    text: Color32,
    dim: Color32,
    accent: Color32,
    hovered: Color32,
    border: Color32,
}

impl Colors {
    fn new(colors: &UiColors) -> Self {
        let color = |rgb: Rgb| Color32::from_rgb(rgb.r, rgb.g, rgb.b);
        Self {
            text: color(colors.palette_text),
            dim: color(colors.tab_inactive_text),
            accent: color(colors.palette_match),
            hovered: color(blend(
                colors.palette_background,
                colors.palette_selection_background,
                HOVER_HIGHLIGHT,
            )),
            border: color(colors.pane_border),
        }
    }
}

/// Lays `menu` out in the window of `ctx` and paints it, its submenus over it.
pub fn context_menu(ctx: &Context, menu: &mut ContextMenu, colors: &UiColors) {
    let colors = Colors::new(colors);
    let style = ctx.global_style();
    let font = TextStyle::Body.resolve(&style);
    let window = ctx.content_rect();
    let window = LayoutRect {
        x: window.left(),
        y: window.top(),
        width: window.width(),
        height: window.height(),
    };
    let layout = menu.lay_out(window, |text| {
        ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    });
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("context_menu")));
    let menus = std::iter::once((layout.rect, &layout.rows)).chain(
        layout
            .submenus
            .iter()
            .map(|submenu| (submenu.rect, &submenu.rows)),
    );
    for (rect, rows) in menus {
        let rect = egui_rect(rect);
        let corner = style.visuals.menu_corner_radius;
        painter.add(style.visuals.popup_shadow.as_shape(rect, corner));
        painter.rect(
            rect,
            corner,
            style.visuals.window_fill,
            style.visuals.window_stroke,
            StrokeKind::Inside,
        );
        for row in rows {
            draw_row(&painter, row, &font, &colors);
        }
    }
    // Over every menu, the reason of the greyed out entry under the pointer.
    let pointed = std::iter::once((layout.rect, &layout.rows))
        .chain(
            layout
                .submenus
                .iter()
                .map(|submenu| (submenu.rect, &submenu.rows)),
        )
        .find_map(|(rect, rows)| {
            let row = rows
                .iter()
                .find(|row| row.hovered && row.reason.is_some())?;
            Some((egui_rect(rect), row))
        });
    if let Some((menu_rect, row)) = pointed
        && let Some(reason) = &row.reason
    {
        let galley = painter.layout(reason.to_string(), font.clone(), colors.text, REASON_WIDTH);
        let size = galley.size() + vec2(2.0 * REASON_PADDING, 2.0 * REASON_PADDING);
        let bounds = ctx.content_rect();
        // Right of the menu, else left of it.
        let left = if menu_rect.right() + size.x <= bounds.right() {
            menu_rect.right()
        } else {
            (menu_rect.left() - size.x).max(bounds.left())
        };
        let top = row.rect.y.min(bounds.bottom() - size.y).max(bounds.top());
        let card = Rect::from_min_size(pos2(left, top), size);
        painter.rect(
            card,
            style.visuals.menu_corner_radius,
            style.visuals.window_fill,
            style.visuals.window_stroke,
            StrokeKind::Inside,
        );
        painter.galley(
            card.min + vec2(REASON_PADDING, REASON_PADDING),
            galley,
            colors.text,
        );
    }
}

fn egui_rect(rect: LayoutRect) -> Rect {
    Rect::from_min_size(pos2(rect.x, rect.y), vec2(rect.width, rect.height))
}

/// A separator line, or the label of a row with its shortcut or submenu arrow, over a
/// highlight when it is selected.
fn draw_row(painter: &Painter, row: &MenuRow, font: &FontId, colors: &Colors) {
    let rect = egui_rect(row.rect);
    if row.separator {
        painter.hline(
            rect.x_range(),
            rect.center().y,
            Stroke::new(1.0, colors.border),
        );
        return;
    }
    if row.hovered {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.hovered);
    }
    let middle = rect.center().y;
    if let Some((color, square)) = row.swatch {
        painter.rect_filled(
            egui_rect(square),
            CornerRadius::same(2),
            Color32::from_rgb(color.r, color.g, color.b),
        );
    }
    let ink = if row.current {
        colors.accent
    } else if row.enabled {
        colors.text
    } else {
        colors.dim
    };
    if let Some((icon, square)) = row.icon {
        painter.text(
            egui_rect(square).center(),
            Align2::CENTER_CENTER,
            icon.glyph(),
            FontId::new(font.size, FontFamily::Name(fonts::ICONS.into())),
            ink,
        );
    }
    if let Some(label) = &row.label {
        let mut job =
            LayoutJob::single_section(label.to_string(), TextFormat::simple(font.clone(), ink));
        job.wrap = TextWrapping::truncate_at_width(row.max_width);
        let galley = painter.layout_job(job);
        let top = middle - galley.size().y / 2.0;
        painter.galley(pos2(row.text_x, top), galley, ink);
    }
    if let Some((shortcut, x)) = &row.shortcut {
        painter.text(
            pos2(*x, middle),
            Align2::LEFT_CENTER,
            shortcut,
            font.clone(),
            colors.dim,
        );
    }
    if row.submenu_arrow {
        painter.text(
            pos2(rect.right() - ARROW_PADDING, middle),
            Align2::RIGHT_CENTER,
            "\u{203a}",
            font.clone(),
            colors.dim,
        );
    }
}

#[cfg(test)]
mod tests;
