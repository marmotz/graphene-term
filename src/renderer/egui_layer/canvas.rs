//! Shapes of the parts of the interface egui only paints (the tab bar, the pane title
//! bars, the search bars, the tmux cards, the banners and the bubbles), from layouts in
//! physical pixels. They are given back rather than added to egui's layers, so the layer
//! can paint them under or over the rest of the interface.

use alacritty_terminal::vte::ansi::Rgb;
use egui::emath::TSTransform;
use egui::epaint::{ClippedShape, RectShape, Shadow};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, Context, CornerRadius, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use crate::renderer::chrome::badge::Pill;
use crate::terminal::layout::Rect as LayoutRect;
use crate::terminal::progress::{self, PROGRESS_TRACK_OPACITY, ProgressBar, ProgressColors};

/// Opacity of the shadow of a floating card.
const SHADOW_ALPHA: u8 = 60;

pub(super) fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// `rgb` at `opacity`.
pub(super) fn faded(rgb: Rgb, opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(rgb.r, rgb.g, rgb.b, (opacity * 255.0).round() as u8)
}

pub(super) struct Canvas<'a> {
    pub(super) ctx: &'a Context,
    /// Physical pixels per point.
    pub(super) scale: f32,
    /// What the next shapes are clipped to, in points.
    clip: Rect,
    shapes: Vec<ClippedShape>,
}

impl<'a> Canvas<'a> {
    pub(super) fn new(ctx: &'a Context, scale: f32) -> Self {
        Self {
            ctx,
            scale,
            clip: Rect::EVERYTHING,
            shapes: Vec::new(),
        }
    }

    pub(super) fn finish(self) -> Vec<ClippedShape> {
        self.shapes
    }

    /// Clips the next shapes to `area`.
    pub(super) fn clip(&mut self, area: LayoutRect) {
        self.clip = self.rect(area);
    }

    pub(super) fn push(&mut self, shape: impl Into<Shape>) {
        self.shapes.push(ClippedShape {
            clip_rect: self.clip,
            shape: shape.into(),
            transform_after_tessellation: TSTransform::IDENTITY,
        });
    }

    pub(super) fn pos(&self, x: f32, y: f32) -> Pos2 {
        pos2(x / self.scale, y / self.scale)
    }

    pub(super) fn rect(&self, rect: LayoutRect) -> Rect {
        Rect::from_min_size(
            self.pos(rect.x, rect.y),
            vec2(rect.width / self.scale, rect.height / self.scale),
        )
    }

    pub(super) fn fill(&mut self, rect: LayoutRect, color: Color32) {
        self.round(rect, 0.0, color);
    }

    /// A rectangle with corners of `radius` pixels.
    pub(super) fn round(&mut self, rect: LayoutRect, radius: f32, color: Color32) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let radius = CornerRadius::same((radius / self.scale).round() as u8);
        let rect = self.rect(rect);
        self.push(Shape::rect_filled(rect, radius, color));
    }

    /// The soft shadow of a card with corners of `radius` pixels, `drop` pixels below
    /// it and `blur` pixels wide.
    pub(super) fn shadow(&mut self, rect: LayoutRect, radius: f32, drop: f32, blur: f32) {
        let points = |pixels: f32| (pixels / self.scale).round();
        let shadow = Shadow {
            offset: [0, points(drop) as i8],
            blur: points(blur) as u8,
            spread: 0,
            color: Color32::from_black_alpha(SHADOW_ALPHA),
        };
        let radius = CornerRadius::same(points(radius) as u8);
        let rect = self.rect(rect);
        self.push(shadow.as_shape(rect, radius));
    }

    /// The four sides of a `thickness` pixels border inside `r`.
    pub(super) fn border(&mut self, r: LayoutRect, thickness: f32, color: Color32) {
        let inner = (r.height - 2.0 * thickness).max(0.0);
        let side = |x, y, width, height| LayoutRect {
            x,
            y,
            width,
            height,
        };
        for side in [
            side(r.x, r.y, r.width, thickness),
            side(r.x, r.y + r.height - thickness, r.width, thickness),
            side(r.x, r.y + thickness, thickness, inner),
            side(r.x + r.width - thickness, r.y + thickness, thickness, inner),
        ] {
            self.fill(side, color);
        }
    }

    /// `text` of `size` points on the line `line` pixels high starting at `y`, from `x`,
    /// truncated past `width`.
    #[expect(clippy::too_many_arguments, reason = "the place and look of a text")]
    pub(super) fn text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        line: f32,
        width: f32,
        size: f32,
        color: Color32,
    ) {
        if width <= 0.0 {
            return;
        }
        let format = TextFormat::simple(FontId::proportional(size), color);
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        job.wrap = TextWrapping::truncate_at_width(width / self.scale);
        job.break_on_newline = false;
        let galley = self.ctx.fonts_mut(|fonts| fonts.layout_job(job));
        let top = (y + line / 2.0) / self.scale - galley.size().y / 2.0;
        let at = pos2(x / self.scale, top);
        self.push(Shape::galley(at, galley, color));
    }

    /// `text` centered across `rect`, on the line `line` pixels high starting at `y`.
    pub(super) fn centered(
        &mut self,
        text: &str,
        rect: LayoutRect,
        y: f32,
        line: f32,
        size: f32,
        color: Color32,
    ) {
        let galley = self.ctx.fonts_mut(|fonts| {
            fonts.layout_no_wrap(text.to_owned(), FontId::proportional(size), color)
        });
        let at = pos2(
            (rect.x + rect.width / 2.0) / self.scale - galley.size().x / 2.0,
            (y + line / 2.0) / self.scale - galley.size().y / 2.0,
        );
        self.push(Shape::galley(at, galley, color));
    }

    /// The glyph `glyph` of `font`, centered in `rect`.
    pub(super) fn glyph(&mut self, glyph: char, rect: LayoutRect, font: FontId, color: Color32) {
        let galley = self
            .ctx
            .fonts_mut(|fonts| fonts.layout_no_wrap(glyph.to_string(), font, color));
        let at = self.rect(rect).center() - galley.size() / 2.0;
        self.push(Shape::galley(at, galley, color));
    }

    /// A line `width` pixels wide with round ends through `points`, in pixels.
    pub(super) fn polyline(&mut self, points: &[(f32, f32)], width: f32, ink: Color32) {
        let path: Vec<Pos2> = points.iter().map(|&(x, y)| self.pos(x, y)).collect();
        let radius = width / 2.0 / self.scale;
        if let (Some(&first), Some(&last)) = (path.first(), path.last()) {
            self.push(Shape::circle_filled(first, radius, ink));
            self.push(Shape::circle_filled(last, radius, ink));
        }
        self.push(Shape::line(path, Stroke::new(width / self.scale, ink)));
    }

    /// A counter badge: its rounded pill in `fill`, then its label in `label`.
    pub(super) fn badge(&mut self, pill: &Pill, size: f32, fill: Color32, label: Color32) {
        self.round(pill.rect, pill.rect.height / 2.0, fill);
        self.centered(
            &pill.label,
            pill.rect,
            pill.rect.y,
            pill.rect.height,
            size,
            label,
        );
    }

    /// The badge of a private pane or tab: a padlock in `ink` on a rounded square in
    /// `fill`. Nothing in an empty `rect`.
    pub(super) fn lock_badge(&mut self, rect: LayoutRect, fill: Color32, ink: Color32) {
        if rect.width <= 0.0 {
            return;
        }
        self.round(rect, rect.width / 4.0, fill);
        let part = |x: f32, y: f32, width: f32, height: f32| LayoutRect {
            x: rect.x + rect.width * x,
            y: rect.y + rect.height * y,
            width: rect.width * width,
            height: rect.height * height,
        };
        // The body is drawn over the lower half of the shackle.
        let shackle = part(0.33, 0.17, 0.34, 0.5);
        let stroke = (rect.width * 0.1).round().max(1.0);
        let radius = (shackle.width / 2.0 / self.scale) as u8;
        let outline = RectShape::stroke(
            self.rect(shackle),
            CornerRadius {
                nw: radius,
                ne: radius,
                sw: 0,
                se: 0,
            },
            Stroke::new(stroke / self.scale, ink),
            StrokeKind::Inside,
        );
        self.push(Shape::from(outline));
        self.round(part(0.23, 0.47, 0.54, 0.37), rect.width * 0.08, ink);
    }

    /// A padlock in `ink` filling the square `rect`, its parts not overlapping so that a
    /// translucent `ink` stays even.
    pub(super) fn padlock(&mut self, rect: LayoutRect, ink: Color32) {
        if rect.width <= 0.0 {
            return;
        }
        let body = LayoutRect {
            x: rect.x + rect.width * 0.18,
            y: rect.y + rect.height * 0.46,
            width: rect.width * 0.64,
            height: rect.height * 0.46,
        };
        let frame = self.rect(rect);
        let body_top = self.rect(body).top();
        let (centre, radius) = (frame.center().x, frame.width() * 0.2);
        let arc_centre = frame.top() + frame.height() * 0.31;
        let steps = 24;
        let mut shackle = vec![pos2(centre - radius, body_top)];
        shackle.extend((0..=steps).map(|step| {
            let angle = std::f32::consts::PI * (1.0 + step as f32 / steps as f32);
            pos2(
                centre + radius * angle.cos(),
                arc_centre + radius * angle.sin(),
            )
        }));
        shackle.push(pos2(centre + radius, body_top));
        self.push(Shape::line(shackle, Stroke::new(frame.width() * 0.09, ink)));
        self.round(body, rect.width * 0.06, ink);
    }

    /// The track of a progress bar, then the pieces of the part its view fills (see
    /// [`progress::filled_pieces`]), in `colors`.
    pub(super) fn progress(&mut self, bar: &ProgressBar, colors: ProgressColors) {
        self.fill(bar.rect, faded(colors.track, PROGRESS_TRACK_OPACITY));
        let ink = color(colors.bar(bar.view.state));
        let LayoutRect {
            x, width, height, ..
        } = bar.rect;
        for (x, width) in progress::filled_pieces(x, width, height, bar.view) {
            self.fill(
                LayoutRect {
                    x,
                    width,
                    ..bar.rect
                },
                ink,
            );
        }
    }
}
