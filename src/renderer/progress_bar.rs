//! Drawing of a progress bar (pure, no GPU access): its translucent track and the
//! filled part over it, shared by the tabs, the pane bars and the block cards.

use super::rects::RectInstance;
use super::scene::gpu_color;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{self, PROGRESS_TRACK_OPACITY, ProgressColors, ProgressView};

/// The track filling `rect`, then the part of it `view` fills, in the color of its
/// state.
pub fn progress_rects(
    rect: Rect,
    view: ProgressView,
    colors: &ProgressColors,
    srgb_target: bool,
) -> [RectInstance; 2] {
    let [r, g, b, _] = gpu_color(colors.track, srgb_target);
    let track = RectInstance::new(
        [rect.x, rect.y],
        [rect.width, rect.height],
        [r, g, b, PROGRESS_TRACK_OPACITY],
    );
    let (x, width) = progress::filled_span(rect.x, rect.width, view);
    let bar = RectInstance::new(
        [x, rect.y],
        [width, rect.height],
        gpu_color(colors.bar(view.state), srgb_target),
    );
    [track, bar]
}

#[cfg(test)]
mod tests;
