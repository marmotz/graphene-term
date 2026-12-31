//! The egui drawing of a [`TabBarLayout`]. It only paints: the window keeps the pointer,
//! which hits the layout, and the hover and drag it shows come with the layout.

use alacritty_terminal::vte::ansi::Rgb;
use egui::epaint::{ClippedShape, RectShape};
use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Shape, Stroke, StrokeKind, vec2};

use super::canvas::{Canvas, color, faded};
use super::fonts;
use crate::renderer::UiFont;
use crate::renderer::chrome::scene::{BUTTON_HOVER, badge_colors};
use crate::renderer::chrome::tab_bar::{GroupSlot, TabBarLayout, TabSlot};
use crate::terminal::layout::Rect as LayoutRect;
use crate::theme::palette::UiColors;
use crate::theme::tab_color::tinted;

/// Character of the tab close buttons.
const CLOSE: &str = "\u{d7}";

/// Thickness of the strokes of the `+` button, relative to the bar height.
const PLUS_STROKE: f32 = 1.0 / 15.0;
/// Share of its color behind the title of the shown tab, and of the other tabs.
const ACTIVE_TINT: f32 = 0.45;
const INACTIVE_TINT: f32 = 0.22;
/// Space around the chip of a group label, in logical pixels.
const CHIP_INSET: f32 = 3.0;
/// Opacity of the number of tabs of a collapsed group.
const COUNT_OPACITY: f32 = 0.7;
/// Side of the settings button's sliders icon, as a fraction of the smaller side of its
/// slot.
const ICON_SIZE: f32 = 0.6;
/// Font size of the glyph of a tab icon, relative to its square: the glyphs of the icon
/// font leave a margin in their em box.
const ICON_GLYPH_SCALE: f32 = 1.3;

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
        canvas: Canvas::new(ctx, scale),
        colors,
        line_height,
    };
    painter.canvas.clip(bar.rect);
    painter
        .canvas
        .fill(bar.rect, color(colors.tab_bar_background));
    painter.settings_button(bar);
    let dragged = |group| bar.lifted_group.is_some() && bar.lifted_group == group;
    let lifted = bar.tabs.len().checked_sub(1).filter(|_| bar.lifted);
    // What is dragged is drawn last, over the rest.
    for group in bar.groups.iter().filter(|group| !dragged(Some(group.id))) {
        painter.label(group, false);
    }
    for (place, tab) in bar.tabs.iter().enumerate() {
        if !dragged(tab.group) {
            painter.tab(tab, lifted == Some(place));
        }
    }
    painter.new_tab_buttons(bar);
    for group in bar.groups.iter().filter(|group| dragged(Some(group.id))) {
        painter.label(group, true);
    }
    for tab in bar.tabs.iter().filter(|tab| dragged(tab.group)) {
        painter.tab(tab, true);
    }
    painter.canvas.finish()
}

struct Painter<'a> {
    canvas: Canvas<'a>,
    colors: &'a UiColors,
    /// Height of a line of the bar's text, in physical pixels.
    line_height: f32,
}

impl Painter<'_> {
    /// The background of a hovered button.
    fn hover(&mut self, rect: LayoutRect, text: Rgb) {
        self.canvas.fill(rect, faded(text, BUTTON_HOVER));
    }

    /// The settings button, first in the bar: a sliders icon.
    fn settings_button(&mut self, bar: &TabBarLayout) {
        let colors = self.colors;
        let slot = bar.settings;
        let text = colors.tab_inactive_text;
        let mut behind = color(colors.tab_bar_background);
        if bar.settings_hovered {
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
        let unit = side / 680.0 / self.canvas.scale;
        let center = self
            .canvas
            .pos(corner.0 + side / 2.0, corner.1 + side / 2.0);
        let at = |x: f32, y: f32| center + vec2(x - 400.0, y - 400.0) * unit;
        for (from, to, y) in [(100.0, 680.0, 260.0), (120.0, 700.0, 540.0)] {
            self.canvas.push(Shape::line_segment(
                [at(from, y), at(to, y)],
                Stroke::new(80.0 * unit, color),
            ));
            for end in [from, to] {
                self.canvas
                    .push(Shape::circle_filled(at(end, y), 40.0 * unit, color));
            }
        }
        for knob in [at(280.0, 260.0), at(520.0, 540.0)] {
            self.canvas
                .push(Shape::circle_filled(knob, 140.0 * unit, color));
            self.canvas
                .push(Shape::circle_filled(knob, 60.0 * unit, behind));
        }
    }

    /// The label of a group: its name on a chip of its color, and what its collapsed
    /// tabs have to tell. A `lifted` one, dragged, hides what is under it.
    fn label(&mut self, group: &GroupSlot, lifted: bool) {
        let colors = self.colors;
        if lifted {
            self.canvas
                .fill(group.rect, color(colors.tab_bar_background));
        }
        let text = colors.tab_active_text;
        let inset = (CHIP_INSET * self.canvas.scale).round();
        let chip = LayoutRect {
            x: group.rect.x + inset,
            y: group.rect.y + inset,
            width: group.rect.width - 2.0 * inset,
            height: group.rect.height - 2.0 * inset,
        };
        let fill = tinted(colors.tab_bar_background, group.color, text, ACTIVE_TINT);
        self.canvas.round(chip, 2.0 * inset, color(fill));
        self.canvas.fill(group.line, color(group.color));
        if group.target {
            self.canvas
                .border(chip, self.canvas.scale.round(), color(colors.palette_match));
        }
        let size = UiFont::Chrome.size();
        self.canvas.text(
            &group.name,
            group.name_x,
            group.title_y,
            self.line_height,
            group.name_width,
            size,
            color(text),
        );
        if let Some((count, x, width)) = &group.count {
            self.canvas.text(
                count,
                *x,
                group.title_y,
                self.line_height,
                *width,
                size,
                faded(text, COUNT_OPACITY),
            );
        }
        if let Some(pill) = &group.pill {
            let (fill, label) = badge_colors(colors, colors.palette_match);
            self.canvas.badge(pill, size, color(fill), color(label));
        }
        if let Some(bar) = &group.progress {
            self.canvas.progress(bar, bar.colors);
        }
    }

    /// One tab; a `lifted` one, dragged, hides what is under it.
    fn tab(&mut self, tab: &TabSlot, lifted: bool) {
        let colors = self.colors;
        if lifted && !tab.active {
            self.canvas.fill(tab.rect, color(colors.tab_bar_background));
        }
        let (background, text, strength) = if tab.active {
            (
                colors.tab_active_background,
                colors.tab_active_text,
                ACTIVE_TINT,
            )
        } else {
            (
                colors.tab_bar_background,
                colors.tab_inactive_text,
                INACTIVE_TINT,
            )
        };
        let tint = tab.color.map(|own| tinted(background, own, text, strength));
        if let Some(fill) = tint.or(tab.active.then_some(background)) {
            self.canvas.fill(tab.rect, color(fill));
        }
        if let Some((line, own)) = tab.line {
            self.canvas.fill(line, color(own));
        }
        if tab.close_hovered {
            self.hover(tab.close, text);
        }
        if let Some(icon) = tab.tmux_icon {
            self.tmux_icon(icon, color(text));
        }
        if let Some((icon, rect)) = tab.icon.filter(|(_, rect)| rect.width > 0.0) {
            let size = rect.width * ICON_GLYPH_SCALE / self.canvas.scale;
            let font = FontId::new(size, FontFamily::Name(fonts::ICONS.into()));
            self.canvas.glyph(icon.glyph(), rect, font, color(text));
        }
        if let Some(lock) = tab.private {
            let (fill, ink) = badge_colors(colors, colors.palette_match);
            self.canvas.lock_badge(lock, color(fill), color(ink));
        }
        let size = UiFont::Chrome.size();
        if let Some(pill) = &tab.pill {
            let (fill, label) = badge_colors(colors, colors.palette_match);
            self.canvas.badge(pill, size, color(fill), color(label));
        }
        if let Some(bar) = &tab.progress {
            self.canvas.progress(bar, bar.colors);
        }
        self.canvas.text(
            &tab.title,
            tab.title_x,
            tab.title_y,
            self.line_height,
            tab.title_width,
            size,
            color(text),
        );
        self.canvas.centered(
            CLOSE,
            tab.close,
            tab.title_y,
            self.line_height,
            size,
            color(text),
        );
    }

    /// The icon of a tmux tab: a window split in two panes, over its status line.
    fn tmux_icon(&mut self, icon: LayoutRect, color: Color32) {
        if icon.width <= 0.0 {
            return;
        }
        let stroke = (icon.width * PLUS_STROKE).round().max(1.0);
        let frame = RectShape::stroke(
            self.canvas.rect(icon),
            CornerRadius::ZERO,
            Stroke::new(stroke / self.canvas.scale, color),
            StrokeKind::Inside,
        );
        self.canvas.push(Shape::from(frame));
        let status = (icon.height / 4.0).round().max(stroke);
        let inner = LayoutRect {
            x: icon.x + stroke,
            y: icon.y + stroke,
            width: icon.width - 2.0 * stroke,
            height: icon.height - 2.0 * stroke - status,
        };
        self.canvas.fill(
            LayoutRect {
                x: (icon.x + (icon.width - stroke) / 2.0).round(),
                width: stroke,
                ..inner
            },
            color,
        );
        self.canvas.fill(
            LayoutRect {
                y: inner.y + inner.height,
                height: status,
                ..inner
            },
            color,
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
        self.canvas.fill(
            LayoutRect {
                x: cx - arm / 2.0,
                y: cy - stroke / 2.0,
                width: arm,
                height: stroke,
            },
            color(text),
        );
        self.canvas.fill(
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
            self.canvas.fill(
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
