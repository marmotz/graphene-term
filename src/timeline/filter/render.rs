//! Draws a filtered output into a terminal grid: one row per step, a row to add one with
//! the count of lines, then the result with its colors; and the map of the clickable
//! zones.

use std::ops::Range;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input::line_edit::LineEdit;
use crate::timeline::filter::apply::{FilterResult, LogicalLine, Note};
use crate::timeline::filter::{Field, Focus, Mode, Step};
use crate::timeline::structured::render::{char_width, text_width};

/// Least cells of the field of a pattern.
const PATTERN_WIDTH: usize = 20;
/// Least cells of the field of a jq program.
const PROGRAM_WIDTH: usize = 40;
/// The name of a jq step.
const JQ: &str = "jq";
/// Adds a jq step: the same in every language.
const ADD_JQ: &str = "+ jq";
/// Least cells of the field of a number of context lines.
const NUMBER_WIDTH: usize = 2;
/// Spaces between two controls of a step.
const GAP: &str = "  ";

/// What a click on a control does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Switches between keeping and excluding the matching lines.
    Mode(usize),
    /// Switches between literal text and regex.
    Regex(usize),
    /// Switches the case sensitivity.
    Case(usize),
    /// Types in a field.
    Field(Focus),
    /// Removes a step.
    Remove(usize),
    /// Adds a text step.
    AddText,
    /// Adds a jq step.
    AddJq,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub columns: Range<usize>,
    pub action: Action,
    /// Cells of the control before this zone: a field wraps on several rows.
    pub offset: usize,
}

/// The grid of a filtered output.
pub struct Drawing {
    pub grid: Term<VoidListener>,
    /// The zones of each row of the controls, which come first in the grid.
    pub controls: Vec<Vec<Zone>>,
}

/// How a character of the controls looks.
#[derive(Clone, Copy)]
struct Style {
    color: NamedColor,
    flags: Flags,
}

impl Style {
    fn new(color: NamedColor) -> Self {
        Self {
            color,
            flags: Flags::empty(),
        }
    }

    fn with(mut self, flags: Flags) -> Self {
        self.flags |= flags;
        self
    }
}

/// Rows of cells under construction, with the zones of each.
struct Canvas {
    columns: usize,
    rows: Vec<Vec<Cell>>,
    zones: Vec<Vec<Zone>>,
    column: usize,
}

impl Canvas {
    fn new(columns: usize) -> Self {
        Self {
            columns,
            rows: Vec::new(),
            zones: Vec::new(),
            column: 0,
        }
    }

    /// Starts a row on its own.
    fn row(&mut self) {
        self.rows.push(vec![Cell::default(); self.columns]);
        self.zones.push(Vec::new());
        self.column = 0;
    }

    /// Starts a row the previous one continues on.
    fn wrap(&mut self) {
        if let Some(cell) = self.rows.last_mut().and_then(|row| row.last_mut()) {
            cell.flags.insert(Flags::WRAPLINE);
        }
        self.row();
    }

    /// Room for `width` cells, wrapping when the row is full.
    fn room(&mut self, width: usize) {
        if self.column + width <= self.columns {
            return;
        }
        if width == 2
            && self.column + 1 == self.columns
            && let Some(cell) = self.rows.last_mut().and_then(|row| row.last_mut())
        {
            cell.flags.insert(Flags::LEADING_WIDE_CHAR_SPACER);
        }
        self.wrap();
    }

    /// Writes `cell`, `width` cells wide, at the current position.
    fn put(&mut self, mut cell: Cell, width: usize) {
        self.room(width);
        let column = self.column;
        if let Some(row) = self.rows.last_mut() {
            cell.flags.remove(Flags::WRAPLINE | Flags::WIDE_CHAR_SPACER);
            if width == 2 {
                cell.flags.insert(Flags::WIDE_CHAR);
                row[column + 1] = Cell {
                    flags: Flags::WIDE_CHAR_SPACER,
                    bg: cell.bg,
                    ..Cell::default()
                };
            }
            row[column] = cell;
        }
        self.column += width;
    }

    /// Writes the characters of a control, each with its style, clickable with `action`.
    fn control(&mut self, chars: impl IntoIterator<Item = (char, Style)>, action: Option<Action>) {
        let mut written = 0;
        for (c, style) in chars {
            let c = if c.is_control() { ' ' } else { c };
            let width = char_width(c);
            if width == 0 {
                continue;
            }
            self.room(width);
            let start = self.column;
            self.put(
                Cell {
                    c,
                    fg: Color::Named(style.color),
                    flags: style.flags,
                    ..Cell::default()
                },
                width,
            );
            if let Some(action) = action
                && let Some(zones) = self.zones.last_mut()
            {
                match zones.last_mut() {
                    Some(zone) if zone.action == action && zone.columns.end == start => {
                        zone.columns.end = start + width;
                    }
                    _ => zones.push(Zone {
                        columns: start..start + width,
                        action,
                        offset: written,
                    }),
                }
            }
            written += width;
        }
    }

    fn text(&mut self, text: &str, style: Style, action: Option<Action>) {
        self.control(text.chars().map(|c| (c, style)), action);
    }

    /// The rows of the logical line `line` of the result.
    fn line(&mut self, line: &LogicalLine) {
        self.row();
        for cell in &line.cells {
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let width = if cell.flags.contains(Flags::WIDE_CHAR) {
                2
            } else {
                1
            };
            self.put(cell.clone(), width);
        }
    }
}

fn text(lang: Lang, msg: TerminalMsg) -> String {
    i18n::text(lang, &Msg::Terminal(msg)).to_string()
}

/// `value` then `text` padded to `width` cells.
fn padded(value: &str, width: usize) -> String {
    format!(
        "{value}{}",
        " ".repeat(width.saturating_sub(text_width(value)))
    )
}

/// Writes `field`, underlined like an input, at least `least` cells wide, with its caret
/// or selection when it has the keyboard.
fn field(canvas: &mut Canvas, field: &LineEdit, least: usize, focused: bool, focus: Focus) {
    let value = field.text();
    // A cell is left after the text for the caret: the field does not move with it.
    let shown = padded(value, least.max(text_width(value) + 1));
    let marked = focused.then(|| {
        let caret = field.caret();
        let next = value[caret..]
            .chars()
            .next()
            .map_or(caret + 1, |c| caret + c.len_utf8());
        field.selection().unwrap_or(caret..next)
    });
    let style = Style::new(NamedColor::Foreground).with(Flags::UNDERLINE);
    let chars = shown.char_indices().map(|(at, c)| {
        let inverse = marked.as_ref().is_some_and(|range| range.contains(&at));
        (
            c,
            if inverse {
                style.with(Flags::INVERSE)
            } else {
                style
            },
        )
    });
    canvas.control(chars, Some(Action::Field(focus)));
}

/// Writes an on / off switch.
fn switch(canvas: &mut Canvas, label: &str, on: bool, action: Action) {
    let style = if on {
        Style::new(NamedColor::Foreground).with(Flags::INVERSE)
    } else {
        Style::new(NamedColor::BrightBlack)
    };
    canvas.text(label, style, Some(action));
}

/// The row of each step.
fn steps_rows(
    canvas: &mut Canvas,
    steps: &[Step],
    focus: Option<Focus>,
    result: &FilterResult,
    lang: Lang,
) {
    let plain = Style::new(NamedColor::Foreground);
    let dim = Style::new(NamedColor::BrightBlack);
    let keep = text(lang, TerminalMsg::FilterKeep);
    let exclude = text(lang, TerminalMsg::FilterExclude);
    // The name of a jq step takes the same room, so that the fields line up.
    let mode_width = text_width(&keep)
        .max(text_width(&exclude))
        .max(text_width(JQ));
    for (index, step) in steps.iter().enumerate() {
        let focused = |wanted: Field| {
            focus
                == Some(Focus {
                    step: index,
                    field: wanted,
                })
        };
        let at = |field| Focus { step: index, field };
        canvas.row();
        match step {
            Step::Text(step) => {
                let (label, color) = match step.mode {
                    Mode::Keep => (&keep, NamedColor::Green),
                    Mode::Exclude => (&exclude, NamedColor::Red),
                };
                canvas.text(
                    &padded(label, mode_width),
                    Style::new(color).with(Flags::BOLD),
                    Some(Action::Mode(index)),
                );
                canvas.text(GAP, plain, None);
                field(
                    canvas,
                    &step.pattern,
                    PATTERN_WIDTH,
                    focused(Field::Pattern),
                    at(Field::Pattern),
                );
                canvas.text(GAP, plain, None);
                switch(canvas, ".*", step.regex, Action::Regex(index));
                canvas.text(GAP, plain, None);
                switch(canvas, "Aa", step.case, Action::Case(index));
                for (which, value, label) in [
                    (Field::Before, &step.before, TerminalMsg::FilterBefore),
                    (Field::After, &step.after, TerminalMsg::FilterAfter),
                ] {
                    canvas.text(GAP, plain, None);
                    canvas.text(
                        &format!("{} ", text(lang, label)),
                        dim,
                        Some(Action::Field(at(which))),
                    );
                    field(canvas, value, NUMBER_WIDTH, focused(which), at(which));
                }
            }
            Step::Jq(step) => {
                canvas.text(
                    &padded(JQ, mode_width),
                    Style::new(NamedColor::Magenta).with(Flags::BOLD),
                    None,
                );
                canvas.text(GAP, plain, None);
                field(
                    canvas,
                    &step.program,
                    PROGRAM_WIDTH,
                    focused(Field::Program),
                    at(Field::Program),
                );
            }
        }
        canvas.text(GAP, plain, None);
        canvas.text("×", dim, Some(Action::Remove(index)));
        if let Some(Some(error)) = result.errors.get(index) {
            canvas.text(GAP, plain, None);
            canvas.text(error, Style::new(NamedColor::Red), None);
        }
        if let Some(Some(note)) = result.notes.get(index) {
            let (message, color) = match note {
                Note::Waiting => (text(lang, TerminalMsg::FilterWaiting), NamedColor::Yellow),
                Note::NotJson => (text(lang, TerminalMsg::FilterNotJson), NamedColor::Red),
                Note::Truncated => (text(lang, TerminalMsg::FilterTruncated), NamedColor::Yellow),
                Note::Failed(error) => (error.clone(), NamedColor::Red),
            };
            canvas.text(GAP, plain, None);
            canvas.text(&message, Style::new(color), None);
        }
    }
}

/// The row adding a step, with the count of lines, closed by a rule which sets the
/// controls apart from the result. After a jq step, the lines are not those of the
/// output: their count stands alone.
fn footer_row(
    canvas: &mut Canvas,
    steps: &[Step],
    result: &FilterResult,
    offers_jq: bool,
    lang: Lang,
) {
    let dim = Style::new(NamedColor::BrightBlack);
    canvas.row();
    canvas.text(
        &text(lang, TerminalMsg::FilterAddText),
        Style::new(NamedColor::Blue),
        Some(Action::AddText),
    );
    if offers_jq {
        canvas.text(GAP, dim, None);
        canvas.text(ADD_JQ, Style::new(NamedColor::Blue), Some(Action::AddJq));
    }
    let count = if steps.iter().any(|step| matches!(step, Step::Jq(_))) {
        TerminalMsg::FilterLines {
            shown: result.shown(),
        }
    } else {
        TerminalMsg::FilterCount {
            shown: result.shown(),
            total: result.total,
        }
    };
    canvas.text(GAP, dim, None);
    canvas.text(&text(lang, count), dim, None);
    canvas.text(" ", dim, None);
    let rule = canvas.columns.saturating_sub(canvas.column);
    canvas.text(&"─".repeat(rule), dim, None);
}

/// Dimensions of the grid.
struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// Draws `result` under the controls of `steps`, `columns` wide, the field of `focus`
/// showing its caret, with `+ jq` when `offers_jq`.
pub fn draw(
    steps: &[Step],
    focus: Option<Focus>,
    result: &FilterResult,
    offers_jq: bool,
    columns: usize,
    lang: Lang,
) -> Drawing {
    let columns = columns.max(2);
    let mut canvas = Canvas::new(columns);
    steps_rows(&mut canvas, steps, focus, result, lang);
    footer_row(&mut canvas, steps, result, offers_jq, lang);
    let controls = canvas.rows.len();
    for line in &result.lines {
        canvas.line(line);
    }
    canvas.zones.truncate(controls);
    let config = alacritty_terminal::term::Config {
        scrolling_history: 0,
        ..Default::default()
    };
    let size = Size {
        columns,
        lines: canvas.rows.len(),
    };
    let mut grid = Term::new(config, &size, VoidListener);
    for (line, cells) in canvas.rows.into_iter().enumerate() {
        let row = &mut grid.grid_mut()[Line(line as i32)];
        for (column, cell) in cells.into_iter().enumerate() {
            row[Column(column)] = cell;
        }
    }
    Drawing {
        grid,
        controls: canvas.zones,
    }
}

#[cfg(test)]
mod tests;
