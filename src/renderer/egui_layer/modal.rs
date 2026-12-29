//! The modal box shared by the egui views: the window dimmed behind it, a framed box of
//! a given width, centered or near the top, and the clicks beside it reported.

use egui::{Align2, Color32, Context, Frame, Id, LayerId, Modal, Order, Ui, vec2};

use crate::renderer::chrome::command_palette::{MARGIN, TOP};

/// Opacity of the black dimming the window behind a box.
const DIM_ALPHA: u8 = 100;

/// The layer under a box and over the rest of the window: the dimming, then what is
/// added to it, which stays readable.
pub fn beneath() -> LayerId {
    LayerId::new(Order::Middle, Id::unique("beneath modal"))
}

/// Where the box sits in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Center,
    /// Its top at [`TOP`] of the window height, like the command palette.
    Top,
}

/// How a box is shown.
#[derive(Debug, Clone, Copy)]
pub struct ModalBox {
    /// Tells this box from the others.
    pub id: &'static str,
    /// Width of the box in points, padding included; a narrow window makes it smaller.
    pub width: f32,
    /// Room between the edges of the box and what it holds, in points.
    pub padding: i8,
    pub placement: Placement,
}

/// What a frame of a box gave.
pub struct Outcome<T> {
    /// What its content returned.
    pub inner: T,
    /// The user clicked beside the box, or pressed `Escape` when egui has the keyboard.
    pub closed: bool,
}

impl ModalBox {
    /// Shows the box, `content` filling it.
    pub fn show<T>(self, ctx: &Context, content: impl FnOnce(&mut Ui) -> T) -> Outcome<T> {
        let id = Id::unique(self.id);
        let window = ctx.content_rect();
        let width = self.width.min(window.width() - 2.0 * MARGIN).max(0.0);
        // No fade: the box appears at once and asks for no more frames.
        let area = Modal::default_area(id).fade_in(false);
        let area = match self.placement {
            Placement::Center => area,
            Placement::Top => area.anchor(
                Align2::CENTER_TOP,
                vec2(0.0, (window.height() * TOP).round()),
            ),
        };
        let frame = Frame::popup(&ctx.global_style()).inner_margin(self.padding);
        // The dimming is painted apart, so the bubbles can go between it and the box.
        ctx.layer_painter(beneath())
            .rect_filled(window, 0.0, Color32::from_black_alpha(DIM_ALPHA));
        let response = Modal::new(id)
            .area(area)
            .frame(frame)
            .backdrop_color(Color32::TRANSPARENT)
            .show(ctx, |ui| {
                ui.set_width((width - 2.0 * f32::from(self.padding)).max(0.0));
                content(ui)
            });
        let closed = response.should_close();
        Outcome {
            inner: response.inner,
            closed,
        }
    }
}

#[cfg(test)]
mod tests;
