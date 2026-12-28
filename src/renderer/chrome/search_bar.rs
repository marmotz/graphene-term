//! Search bar of a pane (pure, no GPU access): a compact strip floating at the top
//! right of the pane content, over its rows, holding the search field, the match
//! counter, the case, regex and whole word toggles, the zone and status selectors, the
//! buttons going to the older and the more recent match, and the close button.
//!
//! A narrow pane drops the selectors first, then the toggles, so the field keeps room
//! for its text; the counter and the buttons always stay.

use std::ops::Range;

use super::tab_bar::UiMetrics;
use crate::i18n::UiText;
use crate::input::line_edit;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;

/// Widest bar, in logical pixels.
pub const MAX_WIDTH: f32 = 420.0;
/// Gap between the bar and the edges of the pane content, in logical pixels.
pub const MARGIN: f32 = 6.0;
/// Room above and below a line of text in the bar, in logical pixels.
pub const ROW_PADDING: f32 = 3.0;
/// Room on each side of a label in its button or field, in logical pixels.
pub const TEXT_PADDING: f32 = 5.0;
/// Narrowest field kept before the toggles and selectors are dropped, in logical pixels.
pub const MIN_FIELD: f32 = 90.0;

/// Labels of the toggles and buttons, the same in every language.
pub const CASE_LABEL: &str = "Aa";
pub const REGEX_LABEL: &str = ".*";
pub const WORD_LABEL: &str = "ab";
pub const OLDER_LABEL: &str = "↑";
pub const NEWER_LABEL: &str = "↓";
pub const CLOSE_LABEL: &str = "×";

/// What the mouse is over in a search bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchBarHit {
    Field,
    CaseSensitive,
    Regex,
    WholeWord,
    Zone,
    Status,
    /// The button going to the older match, like `Enter`.
    Older,
    /// The button going to the more recent match, like `Shift+Enter`.
    Newer,
    Close,
    /// The rest of the bar: the counter, the gaps.
    Bar,
}

/// What the bar shows, read from the pane's search state.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchBarView {
    pub text: String,
    /// Byte offset of the caret in `text`.
    pub caret: usize,
    /// The selected bytes of `text`.
    pub selection: Option<Range<usize>>,
    /// The bar has the keyboard: its caret is shown.
    pub focused: bool,
    /// Shown in the empty field.
    pub placeholder: UiText,
    /// Match counter, or the invalid regex message.
    pub counter: UiText,
    /// The query is not a valid regex: the counter and the border take the error color.
    pub invalid: bool,
    pub case_sensitive: bool,
    pub regex: bool,
    pub whole_word: bool,
    /// Labels of the zone and status selectors.
    pub zone: UiText,
    pub status: UiText,
    /// The selectors filter something: the history is split into blocks. Greyed out
    /// otherwise.
    pub filters: bool,
    /// A selector is not at its default: it is highlighted like an active toggle.
    pub zone_active: bool,
    pub status_active: bool,
}

/// A toggle, a selector or a button of the bar.
#[derive(Debug, Clone, PartialEq)]
pub struct BarButton {
    pub hit: SearchBarHit,
    pub rect: Rect,
    pub label: String,
    /// Left edge of the label.
    pub label_x: f32,
    /// Highlighted: an active toggle or a selector off its default.
    pub active: bool,
    /// Greyed out and inert: a selector without blocks to filter.
    pub enabled: bool,
}

/// The search bar of one pane, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchBarLayout {
    pub pane: PaneId,
    pub rect: Rect,
    /// The text field.
    pub field: Rect,
    /// Text shown in the field: its end when it does not fit before the caret, or the
    /// placeholder.
    pub text: String,
    pub placeholder: bool,
    /// Byte offset in the query of the first shown character.
    pub text_start: usize,
    pub text_x: f32,
    /// Top of every line of text in the bar.
    pub text_y: f32,
    pub text_width: f32,
    /// The text cursor, while the bar has the keyboard.
    pub caret: Option<Rect>,
    /// Highlight behind a selected text.
    pub selection: Option<Rect>,
    pub counter: String,
    pub counter_x: f32,
    pub invalid: bool,
    pub focused: bool,
    pub buttons: Vec<BarButton>,
}

impl SearchBarLayout {
    /// The bar of `pane` showing `view`, at the top right of `content`, the pane's
    /// content under its title bar. Texts are measured by `measure` in pixels.
    #[expect(
        clippy::too_many_lines,
        reason = "geometry of every part of the component"
    )]
    pub fn new(
        pane: PaneId,
        content: Rect,
        view: &SearchBarView,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let scale = metrics.scale;
        let line = metrics.line_height;
        let (margin, row_padding, text_padding) =
            (MARGIN * scale, ROW_PADDING * scale, TEXT_PADDING * scale);
        let width = (MAX_WIDTH * scale)
            .min(content.width - 2.0 * margin)
            .max(0.0)
            .round();
        let height = (line + 2.0 * row_padding).round();
        let rect = Rect {
            x: (content.x + content.width - margin - width).round(),
            y: (content.y + margin).round(),
            width,
            height,
        };
        let text_y = rect.y + row_padding;

        let mut button = |hit, label: &str, active, enabled| {
            let label_width = measure(label);
            let width = (label_width + 2.0 * text_padding).max(line).round();
            (hit, label.to_owned(), active, enabled, width, label_width)
        };
        let fixed = [
            button(SearchBarHit::Older, OLDER_LABEL, false, true),
            button(SearchBarHit::Newer, NEWER_LABEL, false, true),
            button(SearchBarHit::Close, CLOSE_LABEL, false, true),
        ];
        let toggles = [
            button(
                SearchBarHit::CaseSensitive,
                CASE_LABEL,
                view.case_sensitive,
                true,
            ),
            button(SearchBarHit::Regex, REGEX_LABEL, view.regex, true),
            button(SearchBarHit::WholeWord, WORD_LABEL, view.whole_word, true),
        ];
        let selectors = [
            button(
                SearchBarHit::Zone,
                &view.zone,
                view.zone_active && view.filters,
                view.filters,
            ),
            button(
                SearchBarHit::Status,
                &view.status,
                view.status_active && view.filters,
                view.filters,
            ),
        ];
        let counter_width = if view.counter.is_empty() {
            0.0
        } else {
            (measure(&view.counter) + 2.0 * text_padding).round()
        };
        let sum = |group: &[(SearchBarHit, String, bool, bool, f32, f32)]| -> f32 {
            group.iter().map(|b| b.4).sum()
        };
        let min_field = MIN_FIELD * scale;
        let with_fixed = sum(&fixed) + counter_width;
        let mut shown: Vec<_> = Vec::new();
        let with_toggles = with_fixed + sum(&toggles);
        let with_all = with_toggles + sum(&selectors);
        if width - with_all >= min_field {
            shown.extend(toggles);
            shown.extend(selectors);
        } else if width - with_toggles >= min_field {
            shown.extend(toggles);
        }
        shown.extend(fixed);

        let used = counter_width + sum(&shown);
        let field = Rect {
            x: rect.x,
            y: rect.y,
            width: (width - used).max(0.0),
            height,
        };
        let counter_x = field.x + field.width + text_padding;
        let mut x = field.x + field.width + counter_width;
        let buttons = shown
            .into_iter()
            .map(|(hit, label, active, enabled, button_width, label_width)| {
                let rect = Rect {
                    x,
                    y: rect.y,
                    width: button_width,
                    height,
                };
                x += button_width;
                BarButton {
                    hit,
                    label_x: (rect.x + (button_width - label_width) / 2.0).round(),
                    rect,
                    label,
                    active,
                    enabled,
                }
            })
            .collect();

        let text_x = field.x + text_padding;
        let text_width = (field.width - 2.0 * text_padding).max(0.0);
        let placeholder = view.text.is_empty();
        let (text, text_start, caret_offset, selected) = if placeholder {
            (view.placeholder.to_string(), 0, 0.0, None)
        } else {
            let shown = line_edit::view(
                &view.text,
                view.caret,
                view.selection.clone(),
                text_width,
                &mut measure,
            );
            (
                view.text[shown.start..].to_owned(),
                shown.start,
                shown.caret,
                shown.selection,
            )
        };
        let caret = view.focused.then(|| Rect {
            x: (text_x + caret_offset).round(),
            y: text_y,
            width: scale.round().max(1.0),
            height: line,
        });
        let selection = selected.map(|(from, to)| Rect {
            x: (text_x + from).round(),
            y: text_y,
            width: (to - from).round(),
            height: line,
        });
        Self {
            pane,
            rect,
            field,
            text,
            placeholder,
            text_start,
            text_x,
            text_y,
            text_width,
            caret,
            selection,
            counter: view.counter.to_string(),
            counter_x,
            invalid: view.invalid,
            focused: view.focused,
            buttons,
        }
    }

    /// The byte offset in the query that a click at the pixel `x` of the field points
    /// to, texts measured by `measure`.
    pub fn caret_at(&self, x: f32, measure: impl FnMut(&str) -> f32) -> usize {
        if self.placeholder {
            return 0;
        }
        self.text_start + line_edit::offset_at(&self.text, x - self.text_x, measure)
    }

    /// What is under the pixel `(x, y)`: a button, the field, the rest of the bar. A
    /// greyed out selector is the bar.
    pub fn hit(&self, x: f32, y: f32) -> Option<SearchBarHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        if self.field.contains(x, y) {
            return Some(SearchBarHit::Field);
        }
        let hit = self
            .buttons
            .iter()
            .find(|button| button.rect.contains(x, y))
            .filter(|button| button.enabled)
            .map_or(SearchBarHit::Bar, |button| button.hit);
        Some(hit)
    }
}

#[cfg(test)]
mod tests;
