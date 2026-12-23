//! Single-line text editing shared by the fields Graphene draws itself (pure, no GPU
//! access): a caret, a partial selection, moves by character and by word, erasing on
//! both sides, and what the copy, cut and paste keys do. [`view`] places the text, the
//! caret and the selection in a field too narrow for the text.

use std::ops::Range;

use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use crate::input::Action;
use crate::input::keybindings::Shortcut;

/// The text of a single-line field, its caret and its selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    /// Byte offset of the caret in `text`, always on a character boundary.
    caret: usize,
    /// Byte offset of the other end of the selection, on a character boundary.
    anchor: Option<usize>,
}

impl LineEdit {
    /// A field holding `text`, the caret after it, nothing selected.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            caret: text.len(),
            anchor: None,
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
    /// paste stays on one line. Returns whether the text changed.
    pub fn insert(&mut self, typed: &str) -> bool {
        let line = typed.lines().collect::<Vec<_>>().join(" ");
        let clean: String = line.chars().filter(|c| !c.is_control()).collect();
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
    /// `Home`, `End`, `PageUp` and `PageDown` move the caret (by word with `Ctrl`,
    /// extending the selection with `Shift`), `Backspace` and `Delete` erase (a word
    /// with `Ctrl`), `Ctrl+A` selects all, and any other key types its text unless
    /// `Ctrl` or `Super` is held. Returns whether the text changed; the caret and the
    /// selection may change without it.
    pub fn key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> bool {
        let ctrl = mods.control_key();
        let shift = mods.shift_key();
        match key {
            Key::Named(NamedKey::ArrowLeft) => {
                let to = match self.selection() {
                    Some(range) if !shift && !ctrl => range.start,
                    _ if ctrl => word_start(&self.text, self.caret),
                    _ => previous_boundary(&self.text, self.caret),
                };
                self.move_to(to, shift)
            }
            Key::Named(NamedKey::ArrowRight) => {
                let to = match self.selection() {
                    Some(range) if !shift && !ctrl => range.end,
                    _ if ctrl => word_end(&self.text, self.caret),
                    _ => next_boundary(&self.text, self.caret),
                };
                self.move_to(to, shift)
            }
            Key::Named(NamedKey::Home | NamedKey::PageUp) => self.move_to(0, shift),
            Key::Named(NamedKey::End | NamedKey::PageDown) => self.move_to(self.text.len(), shift),
            Key::Named(NamedKey::Backspace) => {
                if self.erase_selection() {
                    return true;
                }
                let start = if ctrl {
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
                let end = if ctrl {
                    word_end(&self.text, self.caret)
                } else {
                    next_boundary(&self.text, self.caret)
                };
                self.erase(self.caret..end)
            }
            Key::Character(letter) if ctrl && letter.eq_ignore_ascii_case("a") => {
                self.select_all();
                false
            }
            // `Ctrl+Alt` types on the layouts that use it as `AltGr`.
            _ if (ctrl && !mods.alt_key()) || mods.super_key() => false,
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
/// `Ctrl+V` and `Ctrl+A`, letters matched like those of the shortcuts.
pub fn classify(
    key: &Key,
    physical: PhysicalKey,
    mods: ModifiersState,
    action: Option<Action>,
) -> FieldKey {
    match action {
        Some(Action::Copy) => return FieldKey::Copy,
        Some(Action::Paste) => return FieldKey::Paste,
        Some(_) => return FieldKey::Edit,
        None => {}
    }
    let pressed = Shortcut::from_event(key, physical, mods);
    [
        ("Ctrl+C", FieldKey::Copy),
        ("Ctrl+X", FieldKey::Cut),
        ("Ctrl+V", FieldKey::Paste),
        ("Ctrl+A", FieldKey::SelectAll),
    ]
    .into_iter()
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
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    const NONE: ModifiersState = ModifiersState::empty();
    const CTRL: ModifiersState = ModifiersState::CONTROL;
    const SHIFT: ModifiersState = ModifiersState::SHIFT;

    fn typed(field: &mut LineEdit, text: &str) -> bool {
        field.key(&Key::Character(text.into()), Some(text), NONE)
    }

    fn held(field: &mut LineEdit, key: NamedKey, mods: ModifiersState) -> bool {
        field.key(&Key::Named(key), None, mods)
    }

    fn named(field: &mut LineEdit, key: NamedKey) -> bool {
        held(field, key, NONE)
    }

    fn field(text: &str) -> LineEdit {
        let mut field = LineEdit::default();
        field.insert(text);
        field
    }

    #[test]
    fn a_new_field_keeps_its_text_unselected_with_the_caret_after_it() {
        let field = LineEdit::new("ab");
        assert_eq!((field.text(), field.caret()), ("ab", 2));
        assert_eq!(field.selection(), None);
    }

    #[test]
    fn typing_goes_in_at_the_caret() {
        let mut field = field("ac");
        assert_eq!(field.caret(), 2);
        assert!(!named(&mut field, NamedKey::ArrowLeft));
        assert!(typed(&mut field, "b"));
        assert_eq!((field.text(), field.caret()), ("abc", 2));
        named(&mut field, NamedKey::Home);
        assert!(typed(&mut field, "é"));
        assert_eq!(field.text(), "éabc");
        named(&mut field, NamedKey::End);
        assert!(typed(&mut field, "!"));
        assert_eq!(field.text(), "éabc!");
    }

    #[test]
    fn arrows_move_by_one_character_and_stop_at_the_ends() {
        let mut field = field("éa");
        named(&mut field, NamedKey::ArrowLeft);
        assert_eq!(field.caret(), "é".len());
        named(&mut field, NamedKey::ArrowLeft);
        named(&mut field, NamedKey::ArrowLeft);
        assert_eq!(field.caret(), 0);
        named(&mut field, NamedKey::ArrowRight);
        assert_eq!(field.caret(), "é".len());
        named(&mut field, NamedKey::ArrowRight);
        named(&mut field, NamedKey::ArrowRight);
        assert_eq!(field.caret(), field.text().len());
    }

    #[test]
    fn page_keys_go_to_both_ends_like_home_and_end() {
        let mut field = field("abc");
        named(&mut field, NamedKey::PageUp);
        assert_eq!(field.caret(), 0);
        named(&mut field, NamedKey::PageDown);
        assert_eq!(field.caret(), 3);
        held(&mut field, NamedKey::PageUp, SHIFT);
        assert_eq!(field.selected_text(), Some("abc"));
    }

    #[test]
    fn shift_extends_the_selection_and_a_plain_arrow_collapses_it() {
        let mut field = field("hello");
        held(&mut field, NamedKey::ArrowLeft, SHIFT);
        held(&mut field, NamedKey::ArrowLeft, SHIFT);
        assert_eq!(field.selection(), Some(3..5));
        assert_eq!(field.selected_text(), Some("lo"));
        named(&mut field, NamedKey::ArrowLeft);
        assert_eq!((field.selection(), field.caret()), (None, 3));
        held(&mut field, NamedKey::Home, SHIFT);
        assert_eq!(field.selection(), Some(0..3));
        named(&mut field, NamedKey::ArrowRight);
        assert_eq!((field.selection(), field.caret()), (None, 3));
        held(&mut field, NamedKey::ArrowRight, SHIFT);
        held(&mut field, NamedKey::ArrowLeft, SHIFT);
        assert_eq!(field.selection(), None, "shrunk back to nothing");
        assert!(typed(&mut field, "-"));
        assert_eq!(field.text(), "hel-lo");
    }

    #[test]
    fn ctrl_arrows_move_by_word_and_shift_selects_it() {
        let mut field = field("git log  --oneline");
        held(&mut field, NamedKey::ArrowLeft, CTRL);
        assert_eq!(field.caret(), 9);
        held(&mut field, NamedKey::ArrowLeft, CTRL);
        assert_eq!(field.caret(), 4);
        held(&mut field, NamedKey::ArrowRight, CTRL);
        assert_eq!(field.caret(), 7);
        held(&mut field, NamedKey::ArrowRight, CTRL | SHIFT);
        assert_eq!(field.selected_text(), Some("  --oneline"));
        held(&mut field, NamedKey::ArrowRight, CTRL);
        assert_eq!((field.selection(), field.caret()), (None, 18));
    }

    #[test]
    fn backspace_and_delete_erase_around_the_caret() {
        let mut field = field("abé");
        assert!(named(&mut field, NamedKey::Backspace));
        assert_eq!(field.text(), "ab");
        named(&mut field, NamedKey::Home);
        assert!(!named(&mut field, NamedKey::Backspace), "nothing before");
        assert!(named(&mut field, NamedKey::Delete));
        assert_eq!(field.text(), "b");
        named(&mut field, NamedKey::End);
        assert!(!named(&mut field, NamedKey::Delete), "nothing after");
    }

    #[test]
    fn ctrl_backspace_and_ctrl_delete_erase_words() {
        let mut field = field("git log  --oneline  ");
        assert!(held(&mut field, NamedKey::Backspace, CTRL));
        assert_eq!(field.text(), "git log  ");
        named(&mut field, NamedKey::Home);
        assert!(held(&mut field, NamedKey::Delete, CTRL));
        assert_eq!(field.text(), " log  ");
        assert!(held(&mut field, NamedKey::Delete, CTRL));
        assert_eq!(field.text(), "  ");
        assert!(held(&mut field, NamedKey::Delete, CTRL));
        assert!(!held(&mut field, NamedKey::Delete, CTRL));
    }

    #[test]
    fn a_selection_is_replaced_by_the_next_edit() {
        let mut field = LineEdit::with_selected("~/dev");
        assert_eq!(field.selected_text(), Some("~/dev"));
        assert!(typed(&mut field, "x"));
        assert_eq!((field.text(), field.selection()), ("x", None));

        for key in [NamedKey::Backspace, NamedKey::Delete] {
            let mut field = LineEdit::with_selected("~/dev");
            assert!(held(&mut field, key, CTRL));
            assert_eq!(field.text(), "");
        }
        assert_eq!(LineEdit::with_selected("").selection(), None);
    }

    #[test]
    fn ctrl_a_selects_all_and_other_ctrl_keys_type_nothing() {
        let mut field = field("ab");
        assert!(!field.key(&Key::Character("a".into()), Some("\x01"), CTRL));
        assert_eq!(field.selected_text(), Some("ab"));
        assert!(!field.key(&Key::Character("p".into()), Some("p"), CTRL));
        assert!(!field.key(
            &Key::Character("p".into()),
            Some("p"),
            ModifiersState::SUPER
        ));
        assert!(!field.key(&Key::Character("c".into()), Some("\x03"), NONE));
        assert!(!held(&mut field, NamedKey::Shift, NONE));
        assert_eq!(field.text(), "ab");
        let altgr = CTRL | ModifiersState::ALT;
        assert!(field.key(&Key::Character("@".into()), Some("@"), altgr));
        assert_eq!(field.text(), "@");
    }

    #[test]
    fn inserted_text_stays_on_one_line() {
        let mut field = LineEdit::default();
        assert!(field.insert("cargo\ntest\r\n"));
        assert_eq!(field.text(), "cargo test");
        assert!(!field.insert("\n"));
        assert!(!field.insert(""));
        assert!(field.insert("\t日本"));
        assert_eq!(field.text(), "cargo test日本");

        let mut field = LineEdit::with_selected("keep");
        assert!(!field.insert("\n"), "nothing to insert keeps the selection");
        assert_eq!(field.selected_text(), Some("keep"));
    }

    #[test]
    fn copy_cut_paste_and_select_all_are_applied() {
        let mut field = field("abcd");
        assert_eq!(field.apply(FieldKey::Copy, None), Applied::default());
        assert_eq!(field.apply(FieldKey::Cut, None), Applied::default());
        held(&mut field, NamedKey::ArrowLeft, SHIFT);
        let copied = field.apply(FieldKey::Copy, None);
        assert_eq!(copied.copied.as_deref(), Some("d"));
        assert!(!copied.changed);
        let cut = field.apply(FieldKey::Cut, None);
        assert_eq!((cut.copied.as_deref(), cut.changed), (Some("d"), true));
        assert_eq!(field.text(), "abc");
        assert!(field.apply(FieldKey::Paste, Some("x\ny")).changed);
        assert_eq!(field.text(), "abcx y");
        assert!(!field.apply(FieldKey::Paste, None).changed);
        field.apply(FieldKey::SelectAll, None);
        assert_eq!(field.selected_text(), Some("abcx y"));
        assert_eq!(field.apply(FieldKey::Edit, None), Applied::default());
    }

    #[test]
    fn keys_are_classified_by_action_then_by_ctrl_letter() {
        let unknown = PhysicalKey::Code(KeyCode::F24);
        let of = |text: &str, mods, action| {
            classify(&Key::Character(text.into()), unknown, mods, action)
        };
        assert_eq!(of("c", CTRL, None), FieldKey::Copy);
        assert_eq!(of("x", CTRL, None), FieldKey::Cut);
        assert_eq!(of("v", CTRL, None), FieldKey::Paste);
        assert_eq!(of("a", CTRL, None), FieldKey::SelectAll);
        assert_eq!(of("c", NONE, None), FieldKey::Edit);
        assert_eq!(of("V", CTRL | SHIFT, None), FieldKey::Edit);
        assert_eq!(of("V", CTRL | SHIFT, Some(Action::Paste)), FieldKey::Paste);
        assert_eq!(of("y", CTRL, Some(Action::Copy)), FieldKey::Copy);
        assert_eq!(of("c", CTRL, Some(Action::NewTab)), FieldKey::Edit);
        // A non-Latin layout matches the physical key, like the shortcuts.
        assert_eq!(
            classify(
                &Key::Character("м".into()),
                PhysicalKey::Code(KeyCode::KeyV),
                CTRL,
                None
            ),
            FieldKey::Paste
        );
        assert_eq!(
            classify(&Key::Named(NamedKey::Shift), unknown, CTRL, None),
            FieldKey::Edit
        );
    }

    #[test]
    fn a_click_places_the_caret_on_a_boundary_and_drops_the_selection() {
        let mut field = LineEdit::with_selected("héllo");
        field.click(2);
        assert_eq!(field.caret(), 1, "inside `é`");
        assert_eq!(field.selection(), None);
        field.click(99);
        assert_eq!(field.caret(), "héllo".len());
    }

    #[test]
    fn a_position_gives_the_closest_boundary() {
        let measure = |text: &str| 10.0 * text.chars().count() as f32;
        let at = |x| offset_at("aé€", x, measure);
        assert_eq!(at(-5.0), 0);
        assert_eq!(at(4.0), 0);
        assert_eq!(at(6.0), 1);
        assert_eq!(at(16.0), 3, "after the two bytes of `é`");
        assert_eq!(at(99.0), 6);
        assert_eq!(offset_at("", 5.0, measure), 0);
    }

    #[test]
    fn a_view_scrolls_until_the_caret_fits() {
        let measure = |t: &str| t.chars().count() as f32 * 10.0;
        let short = view("abc", 1, Some(0..3), 100.0, measure);
        assert_eq!((short.start, short.caret), (0, 10.0));
        assert_eq!(short.selection, Some((0.0, 30.0)));

        let long = view("éééééé", 12, Some(0..4), 30.0, measure);
        assert_eq!((long.start, long.caret), (6, 30.0));
        assert_eq!(long.selection, None, "the selection scrolled out");

        let back = view("abcdef", 0, Some(0..6), 30.0, measure);
        assert_eq!((back.start, back.caret), (0, 0.0));
        assert_eq!(back.selection, Some((0.0, 30.0)), "cut at the width");
    }
}
