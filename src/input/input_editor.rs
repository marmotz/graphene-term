//! Rich input editor: editor shortcuts at the prompt, the Graphene private key sequences
//! the shell integration binds, and buffer distances read from the grid (pure).
//!
//! The shell keeps ownership of the command line: Graphene only translates editor
//! shortcuts, clicks and selections into private sequences the integration scripts bind
//! to the shell's line editor. Distances are read from the grid, every edit is done by
//! the shell.

use std::time::{Duration, Instant};

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Term, TermMode};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::input::platform::Platform;
use crate::search::selection;
use crate::search::timeline_selection::{End, TimelineSelection};
use crate::timeline::view::RowSource;
use crate::timeline::{Phase, Timeline};

/// Whether the rich input editor is active: the shell's line editor reads a command
/// line with Graphene's key bindings (`prompt` signalled, no command running), the
/// terminal is not on the alternate screen, and the mouse is not reserved for an
/// application.
pub fn rich_mode(phase: Phase, editing: bool, mode: TermMode, mods: ModifiersState) -> bool {
    phase == Phase::Prompt
        && editing
        && !mode.contains(TermMode::ALT_SCREEN)
        && !selection::mouse_reserved(mode, mods)
}

/// Editor command a key press runs at the prompt: `None` outside the rich mode, or when
/// the key is not an editor shortcut, so the key follows the normal path.
pub fn prompt_command(
    key: &Key,
    mods: ModifiersState,
    rich: bool,
    platform: Platform,
) -> Option<EditorCommand> {
    if rich {
        editor_command(key, mods, platform)
    } else {
        None
    }
}

/// Bytes an editor command writes to the PTY: the motion of a move or an extension,
/// the move to the buffer start for `SelectAll` (its move to the buffer end follows,
/// see [`SelectAllWait`]).
pub fn command_bytes(command: EditorCommand) -> &'static [u8] {
    match command {
        EditorCommand::Move(motion) | EditorCommand::Extend(motion) => motion_bytes(motion),
        EditorCommand::SelectAll => Sequence::BufferStart.bytes(),
        EditorCommand::InsertNewline => Sequence::InsertNewline.bytes(),
        EditorCommand::DeleteWord(direction) => delete_word_bytes(direction),
    }
}

/// An `Extend` or a `SelectAll` written to the shell, waiting for the cursor move it
/// causes: the live cursor when the sequence was written, its line counted from the top
/// of the live history so the screen scrolling is not taken for a move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingExtend {
    line: i32,
    column: Column,
}

impl PendingExtend {
    /// Waits for the cursor of the live grid `term` to leave where it stands now.
    pub fn at<L>(term: &Term<L>) -> Self {
        let (line, column) = absolute_cursor(term);
        PendingExtend { line, column }
    }

    /// The cursor point of `term` once it moved, `None` while it has not.
    pub fn moved<L>(self, term: &Term<L>) -> Option<Point> {
        (absolute_cursor(term) != (self.line, self.column)).then(|| term.grid().cursor.point)
    }
}

fn absolute_cursor<L>(term: &Term<L>) -> (i32, Column) {
    let grid = term.grid();
    let cursor = grid.cursor.point;
    (grid.history_size() as i32 + cursor.line.0, cursor.column)
}

/// Selection end at the live grid point `point`, before its cell: a keyboard selection
/// covers the characters between the two cursor positions.
pub fn cursor_end(point: Point) -> End {
    End {
        source: RowSource::Live,
        point,
        side: Side::Left,
    }
}

/// Selection an `Extend` grows: `selection` while it covers the content of the live
/// grid, otherwise an empty one at the cursor of `term`. Successive extensions keep
/// the first one's anchor.
pub fn extend_selection<L>(
    selection: Option<TimelineSelection>,
    timeline: &Timeline,
    term: &Term<L>,
) -> TimelineSelection {
    match selection {
        Some(selection) if selection.covers_live(timeline) && !selection.is_stale(timeline) => {
            selection
        }
        _ => {
            let cursor = cursor_end(term.grid().cursor.point);
            TimelineSelection::new(SelectionType::Simple, cursor, timeline, term)
        }
    }
}

/// How long `SelectAll` waits for the cursor to reach the buffer start before taking it
/// for already there: the shell writes nothing when it does not move.
pub const SELECT_ALL_DELAY: Duration = Duration::from_millis(100);

/// First step of `SelectAll` written to the shell (the move to the buffer start),
/// waiting for the cursor to get there so the selection is anchored at the start of the
/// command, never in the prompt text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectAllWait {
    pending: PendingExtend,
    deadline: Instant,
}

impl SelectAllWait {
    /// Waits from `now` for the cursor of the live grid `term` to leave where it stands.
    pub fn start<L>(term: &Term<L>, now: Instant) -> Self {
        SelectAllWait {
            pending: PendingExtend::at(term),
            deadline: now + SELECT_ALL_DELAY,
        }
    }

    /// When the wait gives up and takes the cursor for the start of the command.
    pub fn deadline(self) -> Instant {
        self.deadline
    }

    /// Whether the selection can be anchored at the cursor: it moved, or the wait is over.
    pub fn ready<L>(self, term: &Term<L>, now: Instant) -> bool {
        now >= self.deadline || self.pending.moved(term).is_some()
    }
}

/// Direction of a motion or a word deletion: backward is left (or up), forward is right
/// (or down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Backward,
    Forward,
}

/// Cursor motion in the shell's buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// One character left or right.
    Char(Direction),
    /// One word left or right: the start of the previous or next word.
    Word(Direction),
    /// The end of the current word, or of the next one between words.
    WordEnd,
    /// Start or end of the current line.
    Line(Direction),
    /// Same column on the previous or next line of a multi-line input.
    LineVertical(Direction),
    /// Start or end of the whole buffer.
    Buffer(Direction),
}

/// Editor command bound to a shortcut at the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCommand {
    /// Move the cursor, clearing the selection.
    Move(Motion),
    /// Move the cursor, extending the selection.
    Extend(Motion),
    /// Select the whole input.
    SelectAll,
    /// Insert a new line in the buffer without running the command.
    InsertNewline,
    /// Erase the word before or after the cursor.
    DeleteWord(Direction),
}

/// Returns the editor command bound to a key combination at the prompt on `platform`
/// (v1 table).
///
/// Every other key returns `None` and follows the normal path: `Tab`, `Up` / `Down`,
/// `Enter` and `Backspace` reach the shell unchanged.
///
/// On Linux, `Ctrl+Shift+Left/Right` extend the selection to the start of the previous
/// word / the end of the word; `Ctrl+Shift+Up/Down` are not bound. On macOS, `Option`
/// works by word and `Cmd` goes to an end of the line or of the input, `Ctrl` keys go
/// to the shell; `Cmd+Shift+Up/Down` are not bound, they select command blocks.
pub fn editor_command(
    key: &Key,
    mods: ModifiersState,
    platform: Platform,
) -> Option<EditorCommand> {
    match key {
        Key::Named(named) => shared_command(*named, mods).or_else(|| match platform {
            Platform::Linux => linux_command(*named, mods),
            Platform::Mac => mac_command(*named, mods),
        }),
        Key::Character(c) if c.eq_ignore_ascii_case("a") => {
            let select_all = match platform {
                Platform::Linux => ModifiersState::CONTROL,
                Platform::Mac => ModifiersState::SUPER,
            };
            (mods == select_all).then_some(EditorCommand::SelectAll)
        }
        _ => None,
    }
}

/// The editor command of a named key that is the same on every platform.
fn shared_command(named: NamedKey, mods: ModifiersState) -> Option<EditorCommand> {
    use Direction::{Backward, Forward};
    use EditorCommand::{Extend, InsertNewline, Move};

    const NONE: ModifiersState = ModifiersState::empty();
    const SHIFT: ModifiersState = ModifiersState::SHIFT;

    let command = match (named, mods) {
        (NamedKey::Home, NONE) => Move(Motion::Line(Backward)),
        (NamedKey::End, NONE) => Move(Motion::Line(Forward)),
        (NamedKey::ArrowLeft, SHIFT) => Extend(Motion::Char(Backward)),
        (NamedKey::ArrowRight, SHIFT) => Extend(Motion::Char(Forward)),
        (NamedKey::ArrowUp, SHIFT) => Extend(Motion::LineVertical(Backward)),
        (NamedKey::ArrowDown, SHIFT) => Extend(Motion::LineVertical(Forward)),
        (NamedKey::Home, SHIFT) => Extend(Motion::Line(Backward)),
        (NamedKey::End, SHIFT) => Extend(Motion::Line(Forward)),
        (NamedKey::Enter, SHIFT) => InsertNewline,
        _ => return None,
    };
    Some(command)
}

/// The editor command of a named key on Linux only.
fn linux_command(named: NamedKey, mods: ModifiersState) -> Option<EditorCommand> {
    use Direction::{Backward, Forward};
    use EditorCommand::{DeleteWord, Extend, Move};

    const CTRL: ModifiersState = ModifiersState::CONTROL;
    let ctrl_shift = CTRL | ModifiersState::SHIFT;

    let command = match (named, mods) {
        (NamedKey::ArrowLeft, CTRL) => Move(Motion::Word(Backward)),
        (NamedKey::ArrowRight, CTRL) => Move(Motion::Word(Forward)),
        (NamedKey::Backspace, CTRL) => DeleteWord(Backward),
        (NamedKey::Delete, CTRL) => DeleteWord(Forward),
        (NamedKey::Home, CTRL) => Move(Motion::Buffer(Backward)),
        (NamedKey::End, CTRL) => Move(Motion::Buffer(Forward)),
        (NamedKey::ArrowLeft, m) if m == ctrl_shift => Extend(Motion::Word(Backward)),
        (NamedKey::ArrowRight, m) if m == ctrl_shift => Extend(Motion::WordEnd),
        _ => return None,
    };
    Some(command)
}

/// The editor command of a named key on macOS only.
fn mac_command(named: NamedKey, mods: ModifiersState) -> Option<EditorCommand> {
    use Direction::{Backward, Forward};
    use EditorCommand::{DeleteWord, Extend, Move};

    const OPTION: ModifiersState = ModifiersState::ALT;
    const CMD: ModifiersState = ModifiersState::SUPER;
    let shift = ModifiersState::SHIFT;

    let command = match (named, mods) {
        (NamedKey::ArrowLeft, OPTION) => Move(Motion::Word(Backward)),
        (NamedKey::ArrowRight, OPTION) => Move(Motion::Word(Forward)),
        (NamedKey::Backspace, OPTION) => DeleteWord(Backward),
        (NamedKey::Delete, OPTION) => DeleteWord(Forward),
        (NamedKey::ArrowLeft, CMD) => Move(Motion::Line(Backward)),
        (NamedKey::ArrowRight, CMD) => Move(Motion::Line(Forward)),
        (NamedKey::ArrowUp, CMD) => Move(Motion::Buffer(Backward)),
        (NamedKey::ArrowDown, CMD) => Move(Motion::Buffer(Forward)),
        (NamedKey::ArrowLeft, m) if m == OPTION | shift => Extend(Motion::Word(Backward)),
        (NamedKey::ArrowRight, m) if m == OPTION | shift => Extend(Motion::WordEnd),
        (NamedKey::ArrowLeft, m) if m == CMD | shift => Extend(Motion::Line(Backward)),
        (NamedKey::ArrowRight, m) if m == CMD | shift => Extend(Motion::Line(Forward)),
        _ => return None,
    };
    Some(command)
}

/// Graphene private key sequence, bound by the zsh, bash and fish integration scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sequence {
    CharLeft,
    CharRight,
    WordLeft,
    WordRight,
    DeleteWordLeft,
    DeleteWordRight,
    LineStart,
    LineEnd,
    LineUp,
    LineDown,
    BufferStart,
    BufferEnd,
    InsertNewline,
    WordEnd,
}

/// Every private sequence with its bytes: `CSI <code> u`, code points taken from the
/// Unicode private use area so no real key collides. Mirrored in the integration
/// scripts under `shell-integration/`.
pub const SEQUENCES: [(Sequence, &[u8]); 14] = [
    (Sequence::CharLeft, b"\x1b[59136u"),
    (Sequence::CharRight, b"\x1b[59137u"),
    (Sequence::WordLeft, b"\x1b[59138u"),
    (Sequence::WordRight, b"\x1b[59139u"),
    (Sequence::DeleteWordLeft, b"\x1b[59140u"),
    (Sequence::DeleteWordRight, b"\x1b[59141u"),
    (Sequence::LineStart, b"\x1b[59142u"),
    (Sequence::LineEnd, b"\x1b[59143u"),
    (Sequence::LineUp, b"\x1b[59144u"),
    (Sequence::LineDown, b"\x1b[59145u"),
    (Sequence::BufferStart, b"\x1b[59146u"),
    (Sequence::BufferEnd, b"\x1b[59147u"),
    (Sequence::InsertNewline, b"\x1b[59148u"),
    (Sequence::WordEnd, b"\x1b[59149u"),
];

/// Asks the shell to put the typed line aside before a command Graphene runs. Bound by
/// the three scripts; it answers with the `stashed` signal.
pub const STASH_LINE: &[u8] = b"\x1b[59150u";

/// Asks the shell to put that line back, after `prompt;restore` (bash).
pub const RESTORE_LINE: &[u8] = b"\x1b[59151u";
/// Asks the shell to go to the directory pasted on its empty command line, for the
/// next command only: it answers `entered;ok` or `entered;fail`.
pub const ENTER_DIRECTORY: &[u8] = b"\x1b[59152u";

impl Sequence {
    /// Bytes written to the PTY for this sequence.
    pub fn bytes(self) -> &'static [u8] {
        SEQUENCES[self as usize].1
    }
}

/// Private sequence moving the shell cursor by `motion`.
pub fn motion_sequence(motion: Motion) -> Sequence {
    use Direction::{Backward, Forward};
    match motion {
        Motion::Char(Backward) => Sequence::CharLeft,
        Motion::Char(Forward) => Sequence::CharRight,
        Motion::Word(Backward) => Sequence::WordLeft,
        Motion::Word(Forward) => Sequence::WordRight,
        Motion::WordEnd => Sequence::WordEnd,
        Motion::Line(Backward) => Sequence::LineStart,
        Motion::Line(Forward) => Sequence::LineEnd,
        Motion::LineVertical(Backward) => Sequence::LineUp,
        Motion::LineVertical(Forward) => Sequence::LineDown,
        Motion::Buffer(Backward) => Sequence::BufferStart,
        Motion::Buffer(Forward) => Sequence::BufferEnd,
    }
}

/// Bytes moving the shell cursor by `motion`.
pub fn motion_bytes(motion: Motion) -> &'static [u8] {
    motion_sequence(motion).bytes()
}

/// Bytes erasing the word before or after the shell cursor.
pub fn delete_word_bytes(direction: Direction) -> &'static [u8] {
    match direction {
        Direction::Backward => Sequence::DeleteWordLeft.bytes(),
        Direction::Forward => Sequence::DeleteWordRight.bytes(),
    }
}

/// `n` times `CharLeft` (backward) or `CharRight` (forward).
pub fn repeat(direction: Direction, n: usize) -> Vec<u8> {
    motion_bytes(Motion::Char(direction)).repeat(n)
}

/// Character moves covering a signed buffer distance: `CharRight` when positive,
/// `CharLeft` when negative, nothing when zero.
pub fn char_moves(distance: isize) -> Vec<u8> {
    let direction = if distance < 0 {
        Direction::Backward
    } else {
        Direction::Forward
    };
    repeat(direction, distance.unsigned_abs())
}

/// Number of buffer characters between two grid points, `from` included and `to`
/// excluded, negative when `to` is before `from`.
///
/// One per cell, wide-char spacers skipped; a line end without `WRAPLINE` counts as one
/// `\n` and its trailing blank cells are ignored, except on the line of `keep` (the
/// shell cursor) up to its column: the blanks typed before the cursor are in the
/// buffer. Cells for which `skip` returns true (the right prompt) are not counted nor
/// treated as line content.
pub fn buffer_distance<T: EventListener>(
    term: &Term<T>,
    from: Point,
    to: Point,
    skip: impl Fn(Point, &Cell) -> bool,
    keep: Option<Point>,
) -> isize {
    distance(term, from, to, &skip, keep)
}

/// Moves writing which brings the shell cursor, at the grid point `cursor`, to the
/// clicked point `click`: `CharLeft` or `CharRight` repeated over their buffer distance.
///
/// A click before `floor` (where the prompt starts) counts from `floor`. The blanks
/// before the cursor on its line are typed text, so they count. A click past the end of
/// the text gives too many moves, clamped by the shell at the buffer ends.
pub fn click_moves<T: EventListener>(
    term: &Term<T>,
    cursor: Point,
    click: Point,
    floor: Option<Point>,
) -> Vec<u8> {
    let click = floor.map_or(click, |floor| click.max(floor));
    char_moves(buffer_distance(
        term,
        cursor,
        click,
        skip_none,
        Some(cursor),
    ))
}

/// Grid points bounding a selection typing replaces: its first selected cell and the
/// point past its last one. `None` unless it lies on the live grid alone, from where
/// the prompt starts on (the cursor stands in the input), so a selection over the
/// output keeps the normal path. Block selections are never replaced.
pub fn input_selection<L>(
    selection: &TimelineSelection,
    timeline: &Timeline,
    term: &Term<L>,
) -> Option<(Point, Point)> {
    let floor = timeline.current().prompt_start(term)?;
    let (ty, upper, lower) = selection.live_ends(timeline, term)?;
    let (start, end) = match ty {
        SelectionType::Block => return None,
        // The ends of a keyboard or a dragged selection, as cell sides: a lower end
        // left of the first cell of a line takes the line break before it.
        SelectionType::Simple => (past(upper.point, upper.side), past(lower.point, lower.side)),
        // Words and lines grow from their ends: alacritty's range, inclusive.
        SelectionType::Semantic | SelectionType::Lines => {
            let mut grown = Selection::new(ty, upper.point, upper.side);
            grown.update(lower.point, lower.side);
            let range = grown.to_range(term)?;
            (range.start, past(range.end, Side::Right))
        }
    };
    (start >= floor && start < end).then_some((start, end))
}

/// The point before the cell side `side` of `point`: the cell itself for its left
/// side, the next column for its right side (past the last column at a line end).
fn past(point: Point, side: Side) -> Point {
    match side {
        Side::Left => point,
        Side::Right => Point::new(point.line, point.column + 1),
    }
}

/// Text a key types in place of an input selection: nothing for `Backspace` and
/// `Delete`, the typed characters for a printable key (`Shift` allowed). `None` for any
/// other key or with `Ctrl`, `Alt` or `Super`, which keep the normal path.
pub fn replacing_text(key: &Key, text: Option<&str>, mods: ModifiersState) -> Option<Vec<u8>> {
    if mods.intersects(ModifiersState::CONTROL | ModifiersState::ALT | ModifiersState::SUPER) {
        return None;
    }
    match key {
        Key::Named(NamedKey::Backspace | NamedKey::Delete) => Some(Vec::new()),
        Key::Named(NamedKey::Space) => Some(b" ".to_vec()),
        _ => text
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
            .map(|text| text.as_bytes().to_vec()),
    }
}

/// What an editor command types in place of an input selection: nothing for a word
/// deletion (the selection is deleted instead of the word), the line break sequence for
/// `InsertNewline`. `None` for the moves and extensions, which keep their own path.
pub fn command_replacing_text(command: EditorCommand) -> Option<&'static [u8]> {
    match command {
        EditorCommand::DeleteWord(_) => Some(b""),
        EditorCommand::InsertNewline => Some(Sequence::InsertNewline.bytes()),
        EditorCommand::Move(_) | EditorCommand::Extend(_) | EditorCommand::SelectAll => None,
    }
}

/// Bytes replacing the input selection `(start, end)` by `typed`, the shell cursor at
/// the grid point `cursor`, in one write: the moves to the selection end, one `0x7f`
/// (`Backspace`) per selected character, then the typed text.
///
/// A selection starting on the prompt text counts its characters too: the extra
/// backspaces are absorbed by the shell at the buffer start.
pub fn replacement_bytes<T: EventListener>(
    term: &Term<T>,
    cursor: Point,
    (start, end): (Point, Point),
    typed: &[u8],
) -> Vec<u8> {
    let keep = Some(cursor);
    let moves = buffer_distance(term, cursor, end, skip_none, keep);
    let selected = buffer_distance(term, start, end, skip_none, keep);
    let mut bytes = char_moves(moves);
    bytes.extend(std::iter::repeat_n(0x7f, selected.unsigned_abs()));
    bytes.extend_from_slice(typed);
    bytes
}

/// Body of [`buffer_distance`], the skip predicate borrowed for the recursion.
fn distance<T: EventListener>(
    term: &Term<T>,
    from: Point,
    to: Point,
    skip: &impl Fn(Point, &Cell) -> bool,
    keep: Option<Point>,
) -> isize {
    if to < from {
        return -distance(term, to, from, skip, keep);
    }
    let grid = term.grid();
    let columns = grid.columns();
    let ignored = |point: Point, cell: &Cell| {
        cell.flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            || skip(point, cell)
    };

    let mut distance = 0;
    let mut line = from.line;
    while line <= to.line {
        let row = &grid[line];
        let wrapped = row[Column(columns - 1)].flags.contains(Flags::WRAPLINE);
        // First column past the line's content, trailing blanks of a hard break excluded.
        let content_end = if wrapped {
            columns
        } else {
            (0..columns)
                .rev()
                .find(|&column| {
                    let point = Point::new(line, Column(column));
                    let cell = &row[Column(column)];
                    !ignored(point, cell) && cell.c != ' '
                })
                .map_or(0, |column| column + 1)
                .max(
                    keep.filter(|keep| keep.line == line)
                        .map_or(0, |keep| keep.column.0),
                )
        };
        let start = if line == from.line { from.column.0 } else { 0 };
        let end = if line == to.line {
            to.column.0.min(content_end)
        } else {
            content_end
        };
        distance += (start..end)
            .filter(|&column| {
                let point = Point::new(line, Column(column));
                !ignored(point, &row[Column(column)])
            })
            .count() as isize;
        if line < to.line && !wrapped {
            distance += 1;
        }
        line += 1;
    }
    distance
}

/// Skip predicate for [`buffer_distance`] that skips no cell.
pub fn skip_none(_: Point, _: &Cell) -> bool {
    false
}

#[cfg(test)]
mod tests;
