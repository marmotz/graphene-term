//! The egui drawing of a [`TabBarLayout`]. It only paints: the window keeps the pointer,
//! which hits the layout, and the hover and drag it shows come with the layout. The
//! shapes are given back rather than added to egui's layers, so the layer can paint them
//! under the rest of the interface.

use alacritty_terminal::vte::ansi::Rgb;
use egui::emath::TSTransform;
use egui::epaint::{ClippedShape, RectShape};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, Context, CornerRadius, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use crate::renderer::UiFont;
use crate::renderer::chrome::badge::Pill;
use crate::renderer::chrome::scene::{BUTTON_HOVER, badge_colors};
use crate::renderer::chrome::tab_bar::{TabBarLayout, TabSlot};
use crate::terminal::layout::Rect as LayoutRect;
use crate::terminal::progress::{self, PROGRESS_TRACK_OPACITY, ProgressBar};
use crate::theme::palette::UiColors;

/// Character of the tab close buttons.
const CLOSE: &str = "\u{d7}";

/// Thickness of the strokes of the `+` button, relative to the bar height.
const PLUS_STROKE: f32 = 1.0 / 15.0;
/// Side of the settings tab's sliders icon, as a fraction of the smaller side of its
/// slot.
const ICON_SIZE: f32 = 0.6;

/// The shapes of `bar`, laid out in physical pixels, for a window of `scale`, with the
/// fonts of `ctx`, during one of its passes.
pub fn tab_bar(
    ctx: &Context,
    bar: &TabBarLayout,
    colors: &UiColors,
    line_height: f32,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut painter = Painter {
        ctx,
        colors,
        line_height,
        scale,
        shapes: Vec::new(),
    };
    painter.fill(bar.rect, color(colors.tab_bar_background));
    painter.settings_tab(bar);
    let lifted = bar.tabs.len().checked_sub(1).filter(|_| bar.lifted);
    for (index, tab) in bar.tabs.iter().enumerate() {
        painter.tab(tab, lifted == Some(index));
    }
    painter.new_tab_buttons(bar);
    let clip_rect = painter.rect(bar.rect);
    painter
        .shapes
        .into_iter()
        .map(|shape| ClippedShape {
            clip_rect,
            shape,
            transform_after_tessellation: TSTransform::IDENTITY,
        })
        .collect()
}

fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// `rgb` at `opacity`.
fn faded(rgb: Rgb, opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(rgb.r, rgb.g, rgb.b, (opacity * 255.0).round() as u8)
}

struct Painter<'a> {
    ctx: &'a Context,
    colors: &'a UiColors,
    /// Height of a line of the bar's text, in physical pixels.
    line_height: f32,
    scale: f32,
    shapes: Vec<Shape>,
}

impl Painter<'_> {
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        pos2(x / self.scale, y / self.scale)
    }

    fn rect(&self, rect: LayoutRect) -> Rect {
        Rect::from_min_size(
            self.pos(rect.x, rect.y),
            vec2(rect.width / self.scale, rect.height / self.scale),
        )
    }

    fn fill(&mut self, rect: LayoutRect, color: Color32) {
        self.round(rect, 0.0, color);
    }

    /// A rectangle with corners of `radius` pixels.
    fn round(&mut self, rect: LayoutRect, radius: f32, color: Color32) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let radius = CornerRadius::same((radius / self.scale).round() as u8);
        let rect = self.rect(rect);
        self.shapes.push(Shape::rect_filled(rect, radius, color));
    }

    /// The background of a hovered button.
    fn hover(&mut self, rect: LayoutRect, text: Rgb) {
        self.fill(rect, faded(text, BUTTON_HOVER));
    }

    fn font() -> FontId {
        FontId::proportional(UiFont::Chrome.size())
    }

    /// `text` on the line starting at `y`, from `x`, truncated past `width`.
    fn text(&mut self, text: &str, x: f32, y: f32, width: f32, color: Color32) {
        if width <= 0.0 {
            return;
        }
        let mut job =
            LayoutJob::single_section(text.to_owned(), TextFormat::simple(Self::font(), color));
        job.wrap = TextWrapping::truncate_at_width(width / self.scale);
        job.break_on_newline = false;
        let galley = self.ctx.fonts_mut(|fonts| fonts.layout_job(job));
        let top = (y + self.line_height / 2.0) / self.scale - galley.size().y / 2.0;
        let at = pos2(x / self.scale, top);
        self.shapes.push(Shape::galley(at, galley, color));
    }

    /// `text` centered in `rect`, on the line starting at `y`.
    fn centered(&mut self, text: &str, rect: LayoutRect, y: f32, color: Color32) {
        let galley = self
            .ctx
            .fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), Self::font(), color));
        let at = pos2(
            (rect.x + rect.width / 2.0) / self.scale - galley.size().x / 2.0,
            (y + self.line_height / 2.0) / self.scale - galley.size().y / 2.0,
        );
        self.shapes.push(Shape::galley(at, galley, color));
    }

    /// The settings tab, first in the bar: a sliders icon, on the shown tab's background
    /// when it is the one shown.
    fn settings_tab(&mut self, bar: &TabBarLayout) {
        let colors = self.colors;
        let slot = bar.settings;
        let (text, mut behind) = if bar.settings_active {
            self.fill(slot, color(colors.tab_active_background));
            (colors.tab_active_text, color(colors.tab_active_background))
        } else {
            (colors.tab_inactive_text, color(colors.tab_bar_background))
        };
        if bar.settings_hovered && !bar.settings_active {
            self.hover(slot, text);
            behind = behind.blend(faded(text, BUTTON_HOVER));
        }
        let side = (slot.width.min(slot.height) * ICON_SIZE).round();
        let corner = (
            (slot.x + (slot.width - side) / 2.0).round(),
            (slot.y + (slot.height - side) / 2.0).round(),
        );
        self.sliders(corner, side, color(text), behind);
    }

    /// Two horizontal bars with round ends, each crossed by a ring knob, the top one on
    /// the left, the bottom one on the right, in a square of `side` pixels at `corner`,
    /// drawn in a 680 wide design frame centered on (400, 400).
    fn sliders(&mut self, corner: (f32, f32), side: f32, color: Color32, behind: Color32) {
        let unit = side / 680.0 / self.scale;
        let center = self.pos(corner.0 + side / 2.0, corner.1 + side / 2.0);
        let at = |x: f32, y: f32| center + vec2(x - 400.0, y - 400.0) * unit;
        for (from, to, y) in [(100.0, 680.0, 260.0), (120.0, 700.0, 540.0)] {
            self.shapes.push(Shape::line_segment(
                [at(from, y), at(to, y)],
                Stroke::new(80.0 * unit, color),
            ));
            for end in [from, to] {
                self.shapes
                    .push(Shape::circle_filled(at(end, y), 40.0 * unit, color));
            }
        }
        for knob in [at(280.0, 260.0), at(520.0, 540.0)] {
            self.shapes
                .push(Shape::circle_filled(knob, 140.0 * unit, color));
            self.shapes
                .push(Shape::circle_filled(knob, 60.0 * unit, behind));
        }
    }

    /// One tab; a `lifted` one, dragged, hides what is under it.
    fn tab(&mut self, tab: &TabSlot, lifted: bool) {
        let colors = self.colors;
        if lifted && !tab.active {
            self.fill(tab.rect, color(colors.tab_bar_background));
        }
        let text = if tab.active {
            self.fill(tab.rect, color(colors.tab_active_background));
            colors.tab_active_text
        } else {
            colors.tab_inactive_text
        };
        if tab.close_hovered {
            self.hover(tab.close, text);
        }
        if let Some(icon) = tab.tmux_icon {
            self.tmux_icon(icon, color(text));
        }
        if let Some(pill) = &tab.pill {
            self.badge(pill);
        }
        if let Some(bar) = &tab.progress {
            self.progress(bar);
        }
        self.text(
            &tab.title,
            tab.title_x,
            tab.title_y,
            tab.title_width,
            color(text),
        );
        self.centered(CLOSE, tab.close, tab.title_y, color(text));
    }

    /// The icon of a tmux tab: a window split in two panes, over its status line.
    fn tmux_icon(&mut self, icon: LayoutRect, color: Color32) {
        if icon.width <= 0.0 {
            return;
        }
        let stroke = (icon.width * PLUS_STROKE).round().max(1.0);
        let frame = RectShape::stroke(
            self.rect(icon),
            CornerRadius::ZERO,
            Stroke::new(stroke / self.scale, color),
            StrokeKind::Inside,
        );
        self.shapes.push(frame.into());
        let status = (icon.height / 4.0).round().max(stroke);
        let inner = LayoutRect {
            x: icon.x + stroke,
            y: icon.y + stroke,
            width: icon.width - 2.0 * stroke,
            height: icon.height - 2.0 * stroke - status,
        };
        self.fill(
            LayoutRect {
                x: (icon.x + (icon.width - stroke) / 2.0).round(),
                width: stroke,
                ..inner
            },
            color,
        );
        self.fill(
            LayoutRect {
                y: inner.y + inner.height,
                height: status,
                ..inner
            },
            color,
        );
    }

    /// The counter of the unseen notifications of a tab.
    fn badge(&mut self, pill: &Pill) {
        let (fill, label) = badge_colors(self.colors, self.colors.palette_match);
        self.round(pill.rect, pill.rect.height / 2.0, color(fill));
        self.centered(&pill.label, pill.rect, pill.rect.y, color(label));
    }

    /// The track of a progress bar, then the part its view fills.
    fn progress(&mut self, bar: &ProgressBar) {
        self.fill(bar.rect, faded(bar.colors.track, PROGRESS_TRACK_OPACITY));
        let (x, width) = progress::filled_span(bar.rect.x, bar.rect.width, bar.view);
        self.fill(
            LayoutRect {
                x,
                width,
                ..bar.rect
            },
            color(bar.colors.bar(bar.view.state)),
        );
    }

    /// The `+` button, then the chevron opening the new tab menu: a small triangle
    /// pointing down, its rows narrowing by a stroke on each side.
    fn new_tab_buttons(&mut self, bar: &TabBarLayout) {
        let text = self.colors.tab_inactive_text;
        let plus = bar.new_tab;
        let stroke = (plus.height * PLUS_STROKE).round().max(1.0);
        let arm = (plus.height / 3.0).round();
        let (cx, cy) = (
            (plus.x + plus.width / 2.0).round(),
            (plus.y + plus.height / 2.0).round(),
        );
        if bar.new_tab_hovered {
            self.hover(plus, text);
        }
        self.fill(
            LayoutRect {
                x: cx - arm / 2.0,
                y: cy - stroke / 2.0,
                width: arm,
                height: stroke,
            },
            color(text),
        );
        self.fill(
            LayoutRect {
                x: cx - stroke / 2.0,
                y: cy - arm / 2.0,
                width: stroke,
                height: arm,
            },
            color(text),
        );

        let slot = bar.new_tab_menu;
        if bar.new_tab_menu_hovered {
            self.hover(slot, text);
        }
        let rows = (slot.width.min(slot.height) / (4.0 * stroke))
            .floor()
            .max(2.0);
        let (cx, cy) = (
            (slot.x + slot.width / 2.0).round(),
            (slot.y + slot.height / 2.0).round(),
        );
        let top = cy - (rows * stroke / 2.0).round();
        for row in 0..rows as u8 {
            let half = (rows - f32::from(row)) * stroke;
            self.fill(
                LayoutRect {
                    x: cx - half,
                    y: top + f32::from(row) * stroke,
                    width: 2.0 * half,
                    height: stroke,
                },
                color(text),
            );
        }
    }
}

#[cfg(test)]
mod tests;
