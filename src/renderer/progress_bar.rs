//! Drawing of a progress bar (pure, no GPU access): its translucent track and the
//! filled part over it, shared by the tabs, the pane bars and the block cards.

use super::rects::RectInstance;
use super::scene::gpu_color;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{self, PROGRESS_TRACK_OPACITY, ProgressColors, ProgressView};

/// The track filling `rect`, then the pieces of the part of it `view` fills (see
/// [`progress::filled_pieces`]), in the color of its state.
pub fn progress_rects(
    rect: Rect,
    view: ProgressView,
    colors: &ProgressColors,
    srgb_target: bool,
) -> Vec<RectInstance> {
    let [r, g, b, _] = gpu_color(colors.track, srgb_target);
    let track = RectInstance::new(
        [rect.x, rect.y],
        [rect.width, rect.height],
        [r, g, b, PROGRESS_TRACK_OPACITY],
    );
    let color = gpu_color(colors.bar(view.state), srgb_target);
    let pieces = progress::filled_pieces(rect.x, rect.width, rect.height, view);
    let pieces = pieces
        .into_iter()
        .map(|(x, width)| RectInstance::new([x, rect.y], [width, rect.height], color));
    std::iter::once(track).chain(pieces).collect()
}

#[cfg(test)]
mod tests;
