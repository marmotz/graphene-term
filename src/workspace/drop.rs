//! Where a pane dragged by its title bar would land: the drop target under the
//! pointer and the rectangle highlighting it.
//!
//! Pure geometry over the pane layout of the shown tab and the tab bar, so it is
//! tested without a window.

use std::time::{Duration, Instant};

use crate::i18n::Direction;
use crate::renderer::chrome::tab_bar::{TabBarHit, TabBarLayout};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;

use super::tree::Layout;

/// Fraction of the width (or height) of a pane between each of its edges and its
/// center zone.
pub const CENTER_MARGIN: f32 = 0.25;

/// Part of a pane the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Near an edge, outside the center.
    Edge(Direction),
    /// The inner rectangle at [`CENTER_MARGIN`] from each edge.
    Center,
}

/// What a dragged pane is dropped onto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTarget {
    /// Split `pane` on `side`, the moved pane on that side.
    Edge { pane: PaneId, side: Direction },
    /// Swap with `pane`.
    Center { pane: PaneId },
    /// Into tab `index`, splitting its active pane.
    Tab(usize),
    /// Into a new tab, last.
    NewTab,
}

/// How long the dragged pane stays over another tab before that tab is shown.
pub const TAB_HOVER_DELAY: Duration = Duration::from_secs(1);

/// Tab hovered by the dragged pane and since when, after the pointer moved over the
/// tab `over` (`None` off the tabs) while tab `shown` is shown, at `now`. Staying over
/// the same tab keeps its start; the shown tab is never hovered.
pub fn tab_hover(
    current: Option<(usize, Instant)>,
    over: Option<usize>,
    shown: usize,
    now: Instant,
) -> Option<(usize, Instant)> {
    match (over, current) {
        (Some(index), _) if index == shown => None,
        (Some(index), Some((hovered, since))) if hovered == index => Some((index, since)),
        (Some(index), _) => Some((index, now)),
        (None, _) => None,
    }
}

/// When the tab of `hover` gets shown.
pub fn tab_hover_deadline(hover: Option<(usize, Instant)>) -> Option<Instant> {
    hover.map(|(_, since)| since + TAB_HOVER_DELAY)
}

/// Zone of `rect` the pixel `(x, y)` falls in: the center, else the nearest edge, the
/// distances to the edges normalised by the width or the height.
pub fn zone(rect: Rect, x: f32, y: f32) -> Zone {
    let fx = if rect.width > 0.0 {
        (x - rect.x) / rect.width
    } else {
        0.5
    };
    let fy = if rect.height > 0.0 {
        (y - rect.y) / rect.height
    } else {
        0.5
    };
    let inner = CENTER_MARGIN..1.0 - CENTER_MARGIN;
    if inner.contains(&fx) && inner.contains(&fy) {
        return Zone::Center;
    }
    [
        (fx, Direction::Left),
        (1.0 - fx, Direction::Right),
        (fy, Direction::Up),
        (1.0 - fy, Direction::Down),
    ]
    .into_iter()
    .fold(
        None::<(f32, Direction)>,
        |best, (distance, side)| match best {
            Some((nearest, _)) if nearest <= distance => best,
            _ => Some((distance, side)),
        },
    )
    .map_or(Zone::Center, |(_, side)| Zone::Edge(side))
}

/// Target under the pixel `(x, y)` for the pane `dragged`.
///
/// Over the tab bar: `Tab(i)` on a tab or its close button, `NewTab` on the `+`
/// button or the empty part of the bar. Over a pane of the shown tab (`panes`): `Edge`
/// or `Center` by [`zone`], none over `dragged` itself, and none for an `Edge`
/// `can_insert(pane, side)` refuses (the move would not fit).
pub fn target(
    panes: &Layout,
    tab_bar: Option<&TabBarLayout>,
    dragged: PaneId,
    x: f32,
    y: f32,
    can_insert: impl Fn(PaneId, Direction) -> bool,
) -> Option<DropTarget> {
    if let Some(bar) = tab_bar.filter(|bar| bar.rect.contains(x, y)) {
        return match bar.hit(x, y) {
            Some(TabBarHit::Tab(index) | TabBarHit::Close(index)) => Some(DropTarget::Tab(index)),
            Some(TabBarHit::NewTab | TabBarHit::NewTabMenu) | None => Some(DropTarget::NewTab),
            // A pane has no place on the settings button, a group label or a comparison.
            Some(
                TabBarHit::Settings
                | TabBarHit::Group(_)
                | TabBarHit::Comparison(_)
                | TabBarHit::CloseComparison(_),
            ) => None,
        };
    }
    let (pane, rect) = panes
        .panes
        .iter()
        .copied()
        .find(|(_, rect)| rect.contains(x, y))?;
    if pane == dragged {
        return None;
    }
    match zone(rect, x, y) {
        Zone::Center => Some(DropTarget::Center { pane }),
        Zone::Edge(side) => can_insert(pane, side).then_some(DropTarget::Edge { pane, side }),
    }
}

/// Rectangle highlighting `target`: the half of the pane on the side of an `Edge`,
/// the whole pane for `Center`, the slot of the tab for `Tab`, the `+` button for
/// `NewTab`. `None` when the pane or tab is not laid out.
pub fn highlight(
    target: DropTarget,
    panes: &Layout,
    tab_bar: Option<&TabBarLayout>,
) -> Option<Rect> {
    match target {
        DropTarget::Edge { pane, side } => panes.rect_of(pane).map(|rect| half(rect, side)),
        DropTarget::Center { pane } => panes.rect_of(pane),
        DropTarget::Tab(index) => tab_bar?.tab(index).map(|tab| tab.rect),
        DropTarget::NewTab => tab_bar.map(|bar| bar.new_tab),
    }
}

/// Half of `rect` on `side`.
fn half(rect: Rect, side: Direction) -> Rect {
    let (width, height) = (rect.width / 2.0, rect.height / 2.0);
    match side {
        Direction::Left => Rect { width, ..rect },
        Direction::Right => Rect {
            x: rect.x + rect.width - width,
            width,
            ..rect
        },
        Direction::Up => Rect { height, ..rect },
        Direction::Down => Rect {
            y: rect.y + rect.height - height,
            height,
            ..rect
        },
    }
}

#[cfg(test)]
mod tests;
