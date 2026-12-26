//! The badge of the active mode or of the keys typed so far, in the bottom right corner
//! of the panes, and the list of the next keys at the bottom of them.

use super::tab_bar::UiMetrics;
use crate::terminal::layout::Rect;

/// Horizontal space between a box edge and its text, in logical pixels.
const PADDING: f32 = 8.0;
/// Vertical space between a box edge and its text, in logical pixels.
const VERTICAL_PADDING: f32 = 4.0;
/// Space between a box and the edges of the area, and between the two boxes.
const MARGIN: f32 = 8.0;
/// Space between a key and its label.
const KEY_GAP: f32 = 10.0;
/// Space between two columns.
const COLUMN_GAP: f32 = 24.0;
/// Lines of a column before another column is opened, the width allowing.
const COLUMN_LINES: usize = 10;

/// A box holding one line of text.
#[derive(Debug, Clone, PartialEq)]
pub struct BadgeLayout {
    pub rect: Rect,
    pub text: String,
    pub text_x: f32,
    pub text_y: f32,
    /// Width the text is truncated to.
    pub text_width: f32,
}

/// One line of the help: the keys, then what they run.
#[derive(Debug, Clone, PartialEq)]
pub struct HintLine {
    pub key: String,
    pub label: String,
    pub key_x: f32,
    pub label_x: f32,
    pub y: f32,
    pub key_width: f32,
    pub label_width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HelpLayout {
    pub rect: Rect,
    pub lines: Vec<HintLine>,
    /// Top-left corner of the `…` standing for the lines left out.
    pub more: Option<(f32, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyHintsLayout {
    pub badge: BadgeLayout,
    pub help: Option<HelpLayout>,
}

impl KeyHintsLayout {
    /// Lays the badge `badge` out in the bottom right corner of `area` (the panes), and
    /// the `entries` (keys and label) centered above it. The help takes as many columns
    /// as the width holds, once a column is longer than [`COLUMN_LINES`]; lines that do
    /// not fit are replaced by `…`. `None` when the area has no room for the badge.
    pub fn new(
        badge: &str,
        entries: &[(String, String)],
        area: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let (padding, vertical) = (PADDING * scale, VERTICAL_PADDING * scale);
        let margin = MARGIN * scale;
        let widest = area.width - 2.0 * margin;
        let line = metrics.line_height.round();
        let height = (line + 2.0 * vertical).round();
        if badge.is_empty() || widest <= 2.0 * padding || height > area.height - 2.0 * margin {
            return None;
        }
        // Rounded up: a width rounded down would cut the text it was measured for.
        let width = (measure(badge) + 2.0 * padding).min(widest).ceil();
        let rect = Rect {
            x: (area.x + area.width - margin - width).round(),
            y: (area.y + area.height - margin - height).round(),
            width,
            height,
        };
        let badge = BadgeLayout {
            rect,
            text: badge.to_owned(),
            text_x: rect.x + padding,
            text_y: rect.y + vertical,
            text_width: width - 2.0 * padding,
        };
        let above = Rect {
            height: rect.y - area.y,
            ..area
        };
        let help = help(entries, above, metrics, &mut measure);
        Some(Self { badge, help })
    }
}

/// The help panel at the bottom of `area`, `None` without entries or room.
fn help(
    entries: &[(String, String)],
    area: Rect,
    metrics: UiMetrics,
    measure: &mut impl FnMut(&str) -> f32,
) -> Option<HelpLayout> {
    let scale = metrics.scale;
    let (padding, vertical) = (PADDING * scale, VERTICAL_PADDING * scale);
    let (margin, key_gap, column_gap) = (MARGIN * scale, KEY_GAP * scale, COLUMN_GAP * scale);
    let line = metrics.line_height.round();
    let inner_width = area.width - 2.0 * (margin + padding);
    let inner_height = area.height - 2.0 * (margin + vertical);
    if entries.is_empty() || inner_width <= key_gap || inner_height < line {
        return None;
    }
    let most_lines = (inner_height / line) as usize;
    let key_width = entries.iter().map(|(k, _)| measure(k)).fold(0.0, f32::max);
    let label_width = entries.iter().map(|(_, l)| measure(l)).fold(0.0, f32::max);
    let key_width = key_width.min(inner_width - key_gap).ceil();
    let column = (key_width + key_gap + label_width).min(inner_width).ceil();
    let most_columns = (((inner_width + column_gap) / (column + column_gap)) as usize).max(1);

    let count = entries.len();
    let columns = count.div_ceil(COLUMN_LINES).min(most_columns);
    let lines = count.div_ceil(columns).min(most_lines);
    // The `…` takes the last place.
    let shown = if count > columns * lines {
        columns * lines - 1
    } else {
        count
    };
    let used = columns.min((shown + usize::from(shown < count)).div_ceil(lines));
    let width = used as f32 * column + (used - 1) as f32 * column_gap + 2.0 * padding;
    let height = lines as f32 * line + 2.0 * vertical;
    let rect = Rect {
        x: (area.x + (area.width - width) / 2.0).round(),
        y: (area.y + area.height - margin - height).round(),
        width: width.round(),
        height: height.round(),
    };
    let place = |index: usize| {
        let x = rect.x + padding + (index / lines) as f32 * (column + column_gap);
        let y = rect.y + vertical + (index % lines) as f32 * line;
        (x, y)
    };
    let drawn = entries
        .iter()
        .take(shown)
        .enumerate()
        .map(|(index, (key, label))| {
            let (x, y) = place(index);
            HintLine {
                key: key.clone(),
                label: label.clone(),
                key_x: x,
                label_x: x + key_width + key_gap,
                y,
                key_width,
                label_width: (column - key_width - key_gap).max(0.0),
            }
        })
        .collect();
    Some(HelpLayout {
        rect,
        lines: drawn,
        more: (shown < count).then(|| place(shown)),
    })
}

#[cfg(test)]
mod tests;
