//! Mouse selection logic: click counting, selection kind, capture rule, the live
//! selection snapshot, copied text cleanup and the images inside a selection. No window
//! or clipboard access.

use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{Term, TermMode};
use winit::keyboard::ModifiersState;

use crate::input::platform::Platform;
use crate::renderer::graphics::placeholder::{self, PLACEHOLDER};

/// Maximum delay between two clicks of the same series.
const MULTI_CLICK_DELAY: Duration = Duration::from_millis(400);

/// Counts consecutive clicks on the same spot (single, double, triple click). The spot
/// is a grid cell by default; the pane bars count clicks per pane.
#[derive(Debug)]
pub struct ClickTracker<K = Point> {
    last: Option<(K, Instant)>,
    count: u8,
}

impl<K> Default for ClickTracker<K> {
    fn default() -> Self {
        Self {
            last: None,
            count: 0,
        }
    }
}

impl<K: PartialEq + Copy> ClickTracker<K> {
    /// Registers a click on `spot` at `now` and returns its rank in the series: 1, 2 or 3.
    /// A click on another spot, after the delay, or after a triple click starts over at 1.
    pub fn click(&mut self, spot: K, now: Instant) -> u8 {
        let continues = self.last.is_some_and(|(last_spot, last_time)| {
            last_spot == spot && now.saturating_duration_since(last_time) <= MULTI_CLICK_DELAY
        });
        self.count = if continues && self.count < 3 {
            self.count + 1
        } else {
            1
        };
        self.last = Some((spot, now));
        self.count
    }

    /// Rank of the last click in its series, 0 before the first click.
    pub fn count(&self) -> u8 {
        self.count
    }
}

/// Selection kind for a click series: 1 = character (block with `Ctrl`, `Option` on
/// macOS), 2 = word, 3 = line.
pub fn selection_type(clicks: u8, mods: ModifiersState, platform: Platform) -> SelectionType {
    match clicks {
        2 => SelectionType::Semantic,
        3 => SelectionType::Lines,
        _ if platform.block_select(mods) => SelectionType::Block,
        _ => SelectionType::Simple,
    }
}

/// Whether a press that selected nothing may move the shell cursor to the pointer. On
/// macOS not the one that starts a rectangle: `Option` + click is not a plain click.
pub fn click_places_cursor(kind: SelectionType, platform: Platform) -> bool {
    platform != Platform::Mac || kind != SelectionType::Block
}

/// Whether left and middle clicks are reserved for the application: it enabled mouse
/// reporting and `Shift` is not held to force a local selection.
pub fn mouse_reserved(mode: TermMode, mods: ModifiersState) -> bool {
    mode.intersects(TermMode::MOUSE_MODE) && !mods.shift_key()
}

/// Whether a left press with `Ctrl` (`Cmd` on macOS) in the content of a pane is the broadcast click:
/// anywhere but on a link, which opens as before. It is Graphene's even where the
/// application captures the mouse.
pub fn is_broadcast_press(mods: ModifiersState, on_link: bool, platform: Platform) -> bool {
    platform.mouse_command(mods) && !on_link
}

/// What a pointer move does to a pending broadcast click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BroadcastMove {
    /// Still a possible click: nothing happens yet.
    Pending,
    /// The click became a rectangular selection (outside the captured areas).
    Select,
    /// The pointer left the click while the application owns the area: nothing happens.
    Ignore,
}

/// The pointer moved with a broadcast click pending; `past_threshold` tells whether it
/// is farther from the press than a click allows, `captured` whether the press was in
/// an area the application owns.
pub fn broadcast_move(past_threshold: bool, captured: bool) -> BroadcastMove {
    match (past_threshold, captured) {
        (false, _) => BroadcastMove::Pending,
        (true, false) => BroadcastMove::Select,
        (true, true) => BroadcastMove::Ignore,
    }
}

/// Whether the release of a pending broadcast click toggles the pane: the pointer did
/// not leave the click.
pub fn broadcast_release_toggles(past_threshold: bool) -> bool {
    !past_threshold
}

/// Maximum number of lines scrolled per auto-scroll step.
pub const AUTO_SCROLL_MAX_LINES: i32 = 10;

/// Delay between two auto-scroll steps while dragging past the grid edges.
pub const AUTO_SCROLL_INTERVAL: Duration = Duration::from_millis(50);

/// Lines to scroll the display by during a selection drag, as a `Scroll::Delta` count
/// (positive scrolls up into history). `overflow` is `GridLayout::vertical_overflow` of the
/// cursor: 1 line just past the edge, plus 1 per cell height further, capped at
/// `AUTO_SCROLL_MAX_LINES`. The alternate screen has no history: always 0 there.
pub fn auto_scroll_delta(overflow: i32, mode: TermMode) -> i32 {
    if mode.contains(TermMode::ALT_SCREEN) {
        return 0;
    }
    -overflow.clamp(-AUTO_SCROLL_MAX_LINES, AUTO_SCROLL_MAX_LINES)
}

/// Cleaned text of the current selection, `None` without selection.
pub fn selected_text<T>(term: &Term<T>) -> Option<String> {
    term.selection_to_string()
        .map(|text| clean_copied_text(&text))
}

/// Shadow copy of a finished selection and its cleaned text.
///
/// `Term` clears its selection on erase sequences (`ED`, `EL`, `RIS`) even when the same
/// text is redrawn right after, and keeps it when a cell is overwritten by a different
/// character. The snapshot restores the first case and clears the second: the selection
/// lives as long as its text is unchanged.
#[derive(Debug, Clone)]
pub struct SelectionSnapshot {
    selection: Selection,
    text: String,
}

impl SelectionSnapshot {
    /// Snapshot of the current non-empty selection of `term`, `None` without one.
    pub fn capture<T>(term: &Term<T>) -> Option<Self> {
        let selection = term.selection.clone().filter(|s| !s.is_empty())?;
        let text = selected_text(term)?;
        Some(Self { selection, text })
    }

    /// Checks the selection of `term` after new PTY output. Returns `false`, with the
    /// selection of `term` cleared, when the selected text changed: the snapshot must then
    /// be dropped.
    pub fn validate<T>(&mut self, term: &mut Term<T>) -> bool {
        match term.selection.as_ref() {
            // Carries the rotation applied by `Term` when the output scrolls.
            Some(selection) => self.selection = selection.clone(),
            None => term.selection = Some(self.selection.clone()),
        }
        if selected_text(term).is_some_and(|text| text == self.text) {
            return true;
        }
        term.selection = None;
        false
    }
}

/// Distinct image placements, as `(image, placement)`, with a placeholder cell inside
/// the selection of `term`, in reading order. Empty without selection.
pub fn selected_images<T>(term: &Term<T>) -> Vec<(u32, u32)> {
    let Some(range) = term.selection.as_ref().and_then(|s| s.to_range(term)) else {
        return Vec::new();
    };
    let grid = term.grid();
    let first = range.start.line.0.max(-(grid.history_size() as i32));
    let last = range.end.line.0.min(grid.screen_lines() as i32 - 1);
    let mut images = Vec::new();
    for line in first..=last {
        let cells = placeholder::row_cells(&grid[Line(line)]);
        for (column, cell) in cells.into_iter().enumerate() {
            let Some(cell) = cell else { continue };
            let ids = (cell.image, cell.placement);
            if range.contains(Point::new(Line(line), Column(column))) && !images.contains(&ids) {
                images.push(ids);
            }
        }
    }
    images
}

/// `text` without the image placeholder characters and the diacritics that follow them:
/// the cells of an image copy as nothing.
fn strip_placeholders(text: &str) -> String {
    let mut stripped = String::with_capacity(text.len());
    let mut in_placeholder = false;
    for c in text.chars() {
        if c == PLACEHOLDER {
            in_placeholder = true;
        } else if !(in_placeholder && placeholder::diacritic_value(c).is_some()) {
            in_placeholder = false;
            stripped.push(c);
        }
    }
    stripped
}

/// Cleans a selection before it reaches the clipboard: image placeholders removed,
/// trailing whitespace removed from every line, common indentation of non-blank lines
/// removed, no trailing newline.
pub fn clean_copied_text(text: &str) -> String {
    let text = trim_copied_text(text);
    let lines: Vec<&str> = text.split('\n').collect();

    let indent_of = |line: &str| line.len() - line.trim_start().len();
    let common = lines
        .iter()
        .filter(|line| !line.is_empty())
        .map(|line| &line[..indent_of(line)])
        .reduce(|acc, indent| common_prefix(acc, indent))
        .unwrap_or("");

    lines
        .iter()
        .map(|line| line.strip_prefix(common).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` without the image placeholders, the whitespace at the end of its lines and the
/// blank lines at its end; its indentation is kept.
pub fn trim_copied_text(text: &str) -> String {
    let text = strip_placeholders(text);
    let mut trimmed = String::with_capacity(text.len());
    for line in text.split('\n') {
        trimmed.push_str(line.trim_end());
        trimmed.push('\n');
    }
    trimmed.truncate(trimmed.trim_end_matches('\n').len());
    trimmed
}

/// Longest common prefix of two strings, compared character by character.
fn common_prefix<'a>(a: &'a str, b: &str) -> &'a str {
    let len = a
        .char_indices()
        .zip(b.chars())
        .find(|((_, ca), cb)| ca != cb)
        .map_or(a.len().min(b.len()), |((i, _), _)| i);
    &a[..len]
}

#[cfg(test)]
mod tests;
