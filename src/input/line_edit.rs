//! Text editing shared by the fields Graphene draws itself (pure, no GPU
//! access): a caret, a partial selection, moves by character and by word, erasing on
//! both sides, and what the copy, cut and paste keys do. [`view`] places the text, the
//! caret and the selection in a field too narrow for the text. A field holds one line,
//! unless it is made with [`LineEdit::multiline`].

use std::ops::Range;

use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use crate::input::Action;
use crate::input::keybindings::Shortcut;
use crate::input::platform::Platform;

/// The text of a field, its caret and its selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    /// Byte offset of the caret in `text`, always on a character boundary.
    caret: usize,
    /// Byte offset of the other end of the selection, on a character boundary.
    anchor: Option<usize>,
    /// Whether the text holds line breaks.
    multiline: bool,
}

impl LineEdit {
    /// A field holding `text`, the caret after it, nothing selected.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            caret: text.len(),
            anchor: None,
            multiline: false,
        }
    }

    /// An empty field of several lines.
    pub fn multiline() -> Self {
        Self {
            multiline: true,
            ..Self::default()
        }
    }

    /// A field holding `text`, all selected, the caret after it.
    pub fn with_selected(text: &str) -> Self {
        let mut field = Self::new(text);
        field.select_all();
        field
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Byte offset of the caret in [`Self::text`].
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// The selected bytes of [`Self::text`], `None` when nothing is selected.
    pub fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        (anchor != self.caret).then(|| anchor.min(self.caret)..anchor.max(self.caret))
    }

    /// The selected text, `None` when nothing is selected.
    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|range| &self.text[range])
    }

    /// Places the caret at the byte offset `at`, or on the character boundary before it,
    /// and drops the selection, as a click does.
    pub fn click(&mut self, at: usize) {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        self.caret = at;
        self.anchor = None;
    }

    /// Selects the whole text, the caret after it.
    pub fn select_all(&mut self) {
        self.anchor = (!self.text.is_empty()).then_some(0);
        self.caret = self.text.len();
    }

    /// Inserts `typed` at the caret, over the selection. Line breaks are replaced by
    /// spaces, trailing ones dropped, and the other control characters left out, so a
    /// paste stays on one line. A field of several lines keeps them. Returns whether the
    /// text changed.
    pub fn insert(&mut self, typed: &str) -> bool {
        let clean: String = if self.multiline {
            let lines = typed.replace("\r\n", "\n").replace('\r', "\n");
            lines
                .chars()
                .filter(|&c| c == '\n' || !c.is_control())
                .collect()
        } else {
            let line = typed.lines().collect::<Vec<_>>().join(" ");
            line.chars().filter(|c| !c.is_control()).collect()
        };
        if clean.is_empty() {
            return false;
        }
        self.erase_selection();
        self.text.insert_str(self.caret, &clean);
        self.caret += clean.len();
        self.anchor = None;
        true
    }

    /// Erases the selection and returns it, `None` when nothing is selected.
    pub fn cut(&mut self) -> Option<String> {
        let cut = self.selected_text()?.to_owned();
        self.erase_selection();
        Some(cut)
    }

    /// Applies a key: `text` is what it types, `mods` the modifiers held. The arrows,
    /// `Home`, `End`, `PageUp` and `PageDown` move the caret, extending the selection
    /// with `Shift`, `Backspace` and `Delete` erase, and any other key types its text
    /// unless `Ctrl` or `Super` is held. On Linux, `Ctrl` moves and erases by word and
    /// `Ctrl+A` selects all. On macOS, `Option` does the former, `Cmd+A` the latter,
    /// and `Cmd` with an arrow goes to an end of the text. Returns whether the text
    /// changed; the caret and the selection may change without it. In a field of several
    /// lines, `Up` and `Down` change the line, and `Home` and `End` (`Cmd` with a side
    /// arrow on macOS) go to the ends of the line.
    pub fn key(
        &mut self,
        key: &Key,
        text: Option<&str>,
        mods: ModifiersState,
        platform: Platform,
    ) -> bool {
        let shift = mods.shift_key();
        // By word, to an end of the text, and the modifier of select all.
        let (word, to_end, command) = match platform {
            Platform::Linux => (mods.control_key(), false, mods.control_key()),
            Platform::Mac => (mods.alt_key(), mods.super_key(), mods.super_key()),
        };
        let whole = word || to_end;
        match key {
            Key::Named(NamedKey::ArrowLeft) => {
                let to = match self.selection() {
                    Some(range) if !shift && !whole => range.start,
                    _ if to_end => line_range(&self.text, self.caret).start,
                    _ if word => word_start(&self.text, self.caret),
                    _ => previous_boundary(&self.text, self.caret),
                };
                self.move_to(to, shift)
            }
            Key::Named(NamedKey::ArrowRight) => {
                let to = match self.selection() {
                    Some(range) if !shift && !whole => range.end,
                    _ if to_end => line_range(&self.text, self.caret).end,
                    _ if word => word_end(&self.text, self.caret),
                    _ => next_boundary(&self.text, self.caret),
                };
                self.move_to(to, shift)
            }
            Key::Named(NamedKey::ArrowUp) if to_end => self.move_to(0, shift),
            Key::Named(NamedKey::ArrowDown) if to_end => self.move_to(self.text.len(), shift),
            Key::Named(NamedKey::ArrowUp) if self.multiline => {
                self.move_to(line_above(&self.text, self.caret), shift)
            }
            Key::Named(NamedKey::ArrowDown) if self.multiline => {
                self.move_to(line_below(&self.text, self.caret), shift)
            }
            Key::Named(NamedKey::Home) if !mods.control_key() => {
                self.move_to(line_range(&self.text, self.caret).start, shift)
            }
            Key::Named(NamedKey::End) if !mods.control_key() => {
                self.move_to(line_range(&self.text, self.caret).end, shift)
            }
            Key::Named(NamedKey::Home | NamedKey::PageUp) => self.move_to(0, shift),
            Key::Named(NamedKey::End | NamedKey::PageDown) => self.move_to(self.text.len(), shift),
            Key::Named(NamedKey::Backspace) => {
                if self.erase_selection() {
                    return true;
                }
                let start = if word {
                    word_start(&self.text, self.caret)
                } else {
                    previous_boundary(&self.text, self.caret)
                };
                self.erase(start..self.caret)
            }
            Key::Named(NamedKey::Delete) => {
                if self.erase_selection() {
                    return true;
                }
                let end = if word {
                    word_end(&self.text, self.caret)
                } else {
                    next_boundary(&self.text, self.caret)
                };
                self.erase(self.caret..end)
            }
            Key::Character(letter) if command && letter.eq_ignore_ascii_case("a") => {
                self.select_all();
                false
            }
            // `Ctrl+Alt` types on the layouts that use it as `AltGr`.
            _ if (mods.control_key() && !mods.alt_key()) || mods.super_key() => false,
            _ => self.insert(text.unwrap_or_default()),
        }
    }

    /// Runs `op` on the field, `pasted` being the clipboard text of a paste.
    pub fn apply(&mut self, op: FieldKey, pasted: Option<&str>) -> Applied {
        let mut applied = Applied::default();
        match op {
            FieldKey::Copy => applied.copied = self.selected_text().map(str::to_owned),
            FieldKey::Cut => {
                applied.copied = self.cut();
                applied.changed = applied.copied.is_some();
            }
            FieldKey::Paste => applied.changed = pasted.is_some_and(|text| self.insert(text)),
            FieldKey::SelectAll => self.select_all(),
            FieldKey::Edit => {}
        }
        applied
    }

    /// Moves the caret to `to`, keeping the selection from where it started when
    /// `extend`. Returns `false`: the text does not change.
    fn move_to(&mut self, to: usize, extend: bool) -> bool {
        self.anchor = extend.then(|| self.anchor.unwrap_or(self.caret));
        self.caret = to;
        false
    }

    /// Erases the selection; whether there was one.
    fn erase_selection(&mut self) -> bool {
        let selection = self.selection();
        self.anchor = None;
        selection.is_some_and(|range| self.erase(range))
    }

    /// Erases the bytes of `range`, the caret going to its start.
    fn erase(&mut self, range: Range<usize>) -> bool {
        self.anchor = None;
        if range.is_empty() {
            return false;
        }
        self.caret = range.start;
        self.text.replace_range(range, "");
        true
    }

    /// Byte offset in the text that a click `x` pixels from the left of a field `width`
    /// wide points to, the field showing the text up to its caret as [`view`] does.
    pub fn offset_at(&self, x: f32, width: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
        let shown = view(&self.text, self.caret, None, width, &mut measure);
        shown.start + offset_at(&self.text[shown.start..], x, measure)
    }
}

/// What a key press asks of a field besides [`LineEdit::key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKey {
    /// Copy the selection to the clipboard.
    Copy,
    /// Copy the selection to the clipboard and erase it.
    Cut,
    /// Insert the clipboard text.
    Paste,
    /// Select the whole text.
    SelectAll,
    /// Any other key: it goes to [`LineEdit::key`].
    Edit,
}

/// What [`LineEdit::apply`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// The text changed.
    pub changed: bool,
    /// The text to put in the clipboard.
    pub copied: Option<String>,
}

/// What a key asks of a field: the shortcuts bound to copy and paste (`action` being
/// what the key is bound to), then, for a key bound to nothing, `Ctrl+C`, `Ctrl+X`,
/// `Ctrl+V` and `Ctrl+A` (`Cmd` instead of `Ctrl` on macOS), letters matched like
/// those of the shortcuts.
pub fn classify(
    key: &Key,
    physical: PhysicalKey,
    mods: ModifiersState,
    action: Option<Action>,
    platform: Platform,
) -> FieldKey {
    match action {
        Some(Action::Copy) => return FieldKey::Copy,
        Some(Action::Paste) => return FieldKey::Paste,
        Some(_) => return FieldKey::Edit,
        None => {}
    }
    let pressed = Shortcut::from_event(key, physical, mods);
    let shortcuts = match platform {
        Platform::Linux => ["Ctrl+C", "Ctrl+X", "Ctrl+V", "Ctrl+A"],
        Platform::Mac => ["Cmd+C", "Cmd+X", "Cmd+V", "Cmd+A"],
    };
    let ops = [
        FieldKey::Copy,
        FieldKey::Cut,
        FieldKey::Paste,
        FieldKey::SelectAll,
    ];
    shortcuts
        .into_iter()
        .zip(ops)
        .find(|&(shortcut, _)| pressed.is_some() && pressed == Shortcut::parse(shortcut).ok())
        .map_or(FieldKey::Edit, |(_, op)| op)
}

/// A text shown in a field of a given width.
#[derive(Debug, Clone, PartialEq)]
pub struct LineView {
    /// Byte offset of the first shown character.
    pub start: usize,
    /// Distance of the caret from the left of the text.
    pub caret: f32,
    /// Distances of both ends of the shown selection from the left of the text.
    pub selection: Option<(f32, f32)>,
}

/// Places `text` in a field `width` wide: characters are dropped from its start until
/// the text before `caret` fits. Texts are measured by `measure`.
pub fn view(
    text: &str,
    caret: usize,
    selection: Option<Range<usize>>,
    width: f32,
    mut measure: impl FnMut(&str) -> f32,
) -> LineView {
    let caret = caret.min(text.len());
    let mut start = 0;
    while start < caret && measure(&text[start..caret]) > width {
        start = next_boundary(text, start);
    }
    let mut offset = |at: usize| {
        if at <= start {
            0.0
        } else {
            measure(&text[start..at]).min(width)
        }
    };
    let caret = offset(caret);
    let selection = selection
        .map(|range| (offset(range.start), offset(range.end)))
        .filter(|(from, to)| to > from);
    LineView {
        start,
        caret,
        selection,
    }
}

/// Byte offset of the character boundary of `shown` closest to `x` pixels from its
/// left, texts being measured by `measure`. A field scrolled to [`LineView::start`] adds
/// it to the result.
pub fn offset_at(shown: &str, x: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
    let (mut at, mut left) = (0, 0.0);
    while at < shown.len() {
        let next = next_boundary(shown, at);
        let right = measure(&shown[..next]);
        if x < (left + right) / 2.0 {
            break;
        }
        (at, left) = (next, right);
    }
    at
}

/// Bytes of the line of `text` holding `at`, without its line break.
pub fn line_range(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    start..end
}

/// Offset in `line` after as many characters as `column`, its end when shorter.
fn column_offset(text: &str, line: Range<usize>, column: usize) -> usize {
    text[line.clone()]
        .char_indices()
        .nth(column)
        .map_or(line.end, |(i, _)| line.start + i)
}

/// Offset of the same column on the line above `at`, the start of the text from the
/// first line.
fn line_above(text: &str, at: usize) -> usize {
    let line = line_range(text, at);
    if line.start == 0 {
        return 0;
    }
    let column = text[line.start..at].chars().count();
    column_offset(text, line_range(text, line.start - 1), column)
}

/// Offset of the same column on the line below `at`, the end of the text from the last
/// line.
fn line_below(text: &str, at: usize) -> usize {
    let line = line_range(text, at);
    if line.end == text.len() {
        return text.len();
    }
    let column = text[line.start..at].chars().count();
    column_offset(text, line_range(text, line.end + 1), column)
}

/// Offset of the character before `at`, `0` at the start.
fn previous_boundary(text: &str, at: usize) -> usize {
    text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
}

/// Offset after the character at `at`, the end of the text at its end.
fn next_boundary(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
}

/// Start of the word before `at`: past the spaces before it, then past the word.
fn word_start(text: &str, at: usize) -> usize {
    text[..at]
        .trim_end()
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8())
}

/// End of the word after `at`: past the spaces after it, then past the word.
fn word_end(text: &str, at: usize) -> usize {
    let after = &text[at..];
    let word = after.trim_start();
    let end = word.find(char::is_whitespace).unwrap_or(word.len());
    at + (after.len() - word.len()) + end
}

#[cfg(test)]
mod tests;
