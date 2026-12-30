//! The explanation shown under the last failed command: which block has one, its text
//! wrapped for the columns, and the place of the suggested command and of its buttons.
//! The diagnosis itself is that of [`diagnosis`](crate::timeline::diagnosis).

use unicode_width::UnicodeWidthChar;

use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input::hidden;
use crate::timeline::diagnosis::{Diagnosis, Problem, System};
use crate::timeline::{Block, BlockId, Phase, Status, Timeline};

/// Columns left of the text and of the command, under the accent bar of the panel.
pub const INDENT: usize = 2;
/// Columns between the command and its buttons.
const GAP: usize = 2;
/// Columns between two buttons.
const BUTTON_GAP: usize = 1;
/// Columns of the button around its label.
const BUTTON_PADDING: usize = 2;
/// Most rows the text takes: a very long path is cut.
const MAX_TEXT_ROWS: usize = 4;

/// What the view shows under a failed block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    /// The explained block.
    pub block: BlockId,
    /// The sentences, wrapped for the columns of the pane.
    pub lines: Vec<String>,
    /// The suggested command and its buttons, on the row after the text.
    pub command: Option<CommandRow>,
}

impl Explanation {
    /// View rows the explanation takes.
    pub fn rows(&self) -> usize {
        self.lines.len() + usize::from(self.command.is_some())
    }
}

/// What a button of the suggested command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Puts the command at the prompt, without running it.
    Insert,
    /// Runs the command at once.
    Run,
}

/// A button after the suggested command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub kind: ButtonKind,
    /// First column of the button.
    pub column: usize,
    /// Columns of the button.
    pub width: usize,
    pub label: String,
}

impl Button {
    fn new(kind: ButtonKind, column: usize, label: String) -> Self {
        let width = text_width(&label) + BUTTON_PADDING;
        Self {
            kind,
            column,
            width,
            label,
        }
    }
}

/// The row of the suggested command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRow {
    /// The line the buttons send, with no line break.
    pub command: String,
    /// The command as shown from column [`INDENT`]: hidden characters written out, cut
    /// to leave room for the buttons.
    pub shown: String,
    pub buttons: Vec<Button>,
}

impl CommandRow {
    /// The row of `command` with a button inserting it, labelled `insert`, and one
    /// running it, labelled `run`, in `columns` cells. The command is only run when it
    /// is shown as a whole and as it is: with `run` at `None`, or without room for
    /// that, only the first button shows. `None` when there is no room for any of the
    /// command beside it.
    fn new(command: String, insert: String, run: Option<String>, columns: usize) -> Option<Self> {
        let insert_width = text_width(&insert) + BUTTON_PADDING;
        // At least one column of the command.
        let room = columns
            .checked_sub(INDENT + GAP + insert_width)
            .filter(|room| *room > 0)?;
        let revealed = hidden::reveal(&command);
        let run = run.filter(|run| {
            let needed = text_width(&revealed) + BUTTON_GAP + text_width(run) + BUTTON_PADDING;
            revealed == command.as_str() && needed <= room
        });
        let shown = cut(&revealed, room);
        let column = INDENT + text_width(&shown) + GAP;
        let mut buttons = vec![Button::new(ButtonKind::Insert, column, insert)];
        if let Some(run) = run {
            let column = column + insert_width + BUTTON_GAP;
            buttons.push(Button::new(ButtonKind::Run, column, run));
        }
        Some(Self {
            command,
            shown,
            buttons,
        })
    }

    /// The button column `column` is on, if any.
    pub fn button_at(&self, column: usize) -> Option<ButtonKind> {
        self.buttons
            .iter()
            .find(|button| (button.column..button.column + button.width).contains(&column))
            .map(|button| button.kind)
    }
}

impl Timeline {
    /// Shows the explanations of the failures in `lang`, or none with `None`
    /// (`help.tips` off).
    pub fn set_explanations(&mut self, lang: Option<Lang>) {
        self.explanations = lang;
    }

    /// The finished block to explain: the last one which ran a command line (empty and
    /// cancelled ones do not count), when it failed with a known problem and is not
    /// folded.
    fn explained(&self) -> Option<(&Block, &Diagnosis)> {
        let block = self
            .blocks()
            .iter()
            .rev()
            .find(|block| !matches!(block.status, Status::Empty | Status::Cancelled))?;
        if !matches!(block.status, Status::Failure(_)) || block.folded {
            return None;
        }
        Some((block, block.diagnosis.as_ref()?))
    }

    /// The explanation shown in a pane of `columns` cells, if any.
    pub fn explanation(&self, columns: usize) -> Option<Explanation> {
        // A frozen view keeps the one it showed, whatever ran since.
        if let Some(frozen) = &self.frozen_view {
            return frozen.explanation.clone().filter(|explanation| {
                self.contains(explanation.block) && !self.is_folded(explanation.block)
            });
        }
        let lang = self.explanations?;
        let (block, diagnosis) = self.explained()?;
        let system = System::host(self.shell_env().path.as_deref());
        let room = columns.checked_sub(INDENT).filter(|room| *room > 0)?;
        let text = i18n::text(lang, &Msg::Terminal(message(&diagnosis.problem)));
        let command = diagnosis.suggestion(system).and_then(|command| {
            let label = |msg| i18n::text(lang, &Msg::Terminal(msg)).to_string();
            // Without a way to put the typed line aside, it would run with the command.
            let run = self
                .current()
                .runnable
                .then(|| label(TerminalMsg::FailureRun));
            CommandRow::new(command, label(TerminalMsg::FailureInsert), run, columns)
        });
        Some(Explanation {
            block: block.id,
            lines: wrap(&hidden::reveal(&text), room, MAX_TEXT_ROWS),
            command,
        })
    }

    /// Whether the suggested command can be inserted or run: the shell is at its prompt.
    pub fn can_use_suggestion(&self) -> bool {
        self.current().phase == Phase::Prompt
    }

    /// What a press on column `column` of row `line` of the explanation of `block` does,
    /// with the command it sends, in a pane of `columns` cells: `None` off the buttons,
    /// or while the shell is not at its prompt.
    pub fn suggestion_at(
        &self,
        block: BlockId,
        line: usize,
        column: usize,
        columns: usize,
    ) -> Option<(ButtonKind, String)> {
        if !self.can_use_suggestion() {
            return None;
        }
        let explanation = self
            .explanation(columns)
            .filter(|explanation| explanation.block == block && explanation.lines.len() == line)?;
        let command = explanation.command?;
        let kind = command.button_at(column)?;
        Some((kind, command.command))
    }
}

/// The sentences explaining `problem`.
fn message(problem: &Problem) -> TerminalMsg {
    match problem {
        Problem::CommandNotFound { name: Some(name) } => {
            TerminalMsg::FailureCommandNotFound { name: name.clone() }
        }
        Problem::CommandNotFound { name: None } => TerminalMsg::FailureCommandUnknown,
        Problem::PermissionDenied {
            path: Some(path),
            script: true,
        } => TerminalMsg::FailureNotExecutable { path: path.clone() },
        Problem::PermissionDenied {
            path: Some(path),
            script: false,
        } => TerminalMsg::FailurePermission { path: path.clone() },
        Problem::PermissionDenied { path: None, .. } => TerminalMsg::FailurePermissionUnknown,
        Problem::NoSuchFile { path: Some(path) } => {
            TerminalMsg::FailureNoSuchFile { path: path.clone() }
        }
        Problem::NoSuchFile { path: None } => TerminalMsg::FailureNoSuchFileUnknown,
        // As text: a port is not a quantity to format.
        Problem::PortInUse { port: Some(port) } => TerminalMsg::FailurePortInUse {
            port: port.to_string(),
        },
        Problem::PortInUse { port: None } => TerminalMsg::FailurePortInUseUnknown,
        Problem::DiskFull => TerminalMsg::FailureDiskFull,
    }
}

fn char_width(c: char) -> usize {
    c.width().unwrap_or(0)
}

/// Cells `text` takes.
fn text_width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// `text`, cut with an ellipsis to `width` cells (at least one).
fn cut(text: &str, width: usize) -> String {
    if text_width(text) <= width {
        return text.to_owned();
    }
    let mut shown = String::new();
    let mut taken = 1;
    for c in text.chars() {
        if taken + char_width(c) > width {
            break;
        }
        taken += char_width(c);
        shown.push(c);
    }
    shown.push('…');
    shown
}

/// `text` on lines of at most `width` cells (at least one), broken between words, a
/// word longer than a line being split. Past `rows` lines, the last one ends with an
/// ellipsis.
fn wrap(text: &str, width: usize, rows: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in text.split_whitespace() {
        let length = text_width(word);
        if used > 0 {
            if used + 1 + length <= width {
                line.push(' ');
                line.push_str(word);
                used += 1 + length;
                continue;
            }
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        for c in word.chars() {
            if used + char_width(c) > width && used > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            line.push(c);
            used += char_width(c);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.len() > rows {
        lines.truncate(rows);
        if let Some(last) = lines.last_mut() {
            *last = cut(&format!("{last}…"), width);
        }
    }
    lines
}

#[cfg(test)]
mod tests;
