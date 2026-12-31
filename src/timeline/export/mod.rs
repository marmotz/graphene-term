//! Content of exported blocks: a copy of finished blocks taken from the timeline, rendered
//! as Markdown, HTML or ANSI text. Pure: no window, clipboard or file access.

pub mod ansi;
pub mod html;
pub mod markdown;

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::platform::notifications::format_duration;
use crate::renderer::graphics::placeholder::PLACEHOLDER;
use crate::state::history::Finished;
use crate::timeline::{Block, BlockId, Status, Timeline};

/// Attributes of a cell an export keeps.
const STYLE_FLAGS: Flags = Flags::BOLD
    .union(Flags::DIM)
    .union(Flags::ITALIC)
    .union(Flags::ALL_UNDERLINES)
    .union(Flags::INVERSE)
    .union(Flags::HIDDEN)
    .union(Flags::STRIKEOUT);

/// What a document is exported as.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Markdown,
    Html,
    Ansi,
    Png,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Markdown, Format::Html, Format::Ansi, Format::Png];
}

/// Whether one of the blocks `ids` can be exported: a finished command.
pub fn exportable(timeline: &Timeline, ids: &[BlockId]) -> bool {
    ids.iter()
        .any(|id| timeline.block(*id).is_some_and(finished))
}

fn finished(block: &Block) -> bool {
    matches!(
        block.status,
        Status::Success | Status::Failure(_) | Status::Unknown
    )
}

/// How many of the blocks `ids` can be exported.
pub fn exportable_count(timeline: &Timeline, ids: &[BlockId]) -> usize {
    ids.iter()
        .filter(|id| timeline.block(**id).is_some_and(finished))
        .count()
}

/// Consecutive cells of a line drawn alike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    /// Colors as the program set them, so a named color stays relative to the theme.
    pub fg: Color,
    pub bg: Color,
    pub flags: Flags,
}

/// One exported block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBlock {
    /// The block it was copied from.
    pub id: BlockId,
    /// Command line sent by the shell, without the prompt: `None` when it sent none.
    pub command: Option<String>,
    pub status: Status,
    pub duration: Option<Duration>,
    /// Output lines, those cut by the width joined again.
    pub lines: Vec<Vec<Span>>,
}

/// The blocks of an export, in terminal order. A copy: what the terminal does next does
/// not change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub blocks: Vec<ExportBlock>,
}

impl Document {
    /// Copies the finished commands among `ids`: the current block, cancelled and empty
    /// command lines are left out. `None` when nothing is left to export.
    pub fn capture(timeline: &Timeline, ids: &[BlockId]) -> Option<Self> {
        let blocks: Vec<ExportBlock> = ids
            .iter()
            .filter_map(|id| timeline.block(*id))
            .filter(|block| finished(block))
            .map(ExportBlock::capture)
            .collect();
        (!blocks.is_empty()).then_some(Document { blocks })
    }

    /// Lines the document holds at least, before the width wraps any.
    pub fn line_count(&self) -> usize {
        self.blocks
            .iter()
            .map(|block| block.lines.len() + usize::from(block.command.is_some()))
            .sum()
    }

    /// The document without any style, replacing the HTML where only text can be pasted.
    pub fn plain_text(&self, lang: Lang) -> String {
        let blocks: Vec<String> = self
            .blocks
            .iter()
            .map(|block| {
                let mut lines = block.text_lines();
                lines.extend(block.status_line(lang));
                lines.iter().map(|line| format!("{line}\n")).collect()
            })
            .collect();
        blocks.join("\n")
    }
}

impl ExportBlock {
    fn capture(block: &Block) -> Self {
        Self::new(
            block.id,
            &block.command,
            block.status,
            block.duration,
            lines(&block.output),
        )
    }

    /// A block of the history, `lines` being its stored output replayed. Its identifier
    /// is that of no block of a timeline.
    pub fn recorded(
        command: &str,
        exit_code: Option<i32>,
        duration: Option<Duration>,
        lines: Vec<Vec<Span>>,
    ) -> Self {
        let status = match exit_code {
            Some(0) => Status::Success,
            Some(code) => Status::Failure(code),
            None => Status::Unknown,
        };
        Self::new(BlockId(0), command, status, duration, lines)
    }

    fn new(
        id: BlockId,
        command: &str,
        status: Status,
        duration: Option<Duration>,
        lines: Vec<Vec<Span>>,
    ) -> Self {
        // Control characters typed in a command must not reach a terminal or a page.
        let command: String = command
            .chars()
            .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
            .collect();
        ExportBlock {
            id,
            command: Some(command).filter(|command| !command.is_empty()),
            status,
            duration,
            lines,
        }
    }

    /// The command after a bare `$`, `None` without a command.
    pub(crate) fn prompted_command(&self) -> Option<String> {
        self.command.as_ref().map(|command| format!("$ {command}"))
    }

    /// The command and the output as unstyled lines.
    fn text_lines(&self) -> Vec<String> {
        let output = self.lines.iter().map(|spans| {
            let line: String = spans.iter().map(|span| span.text.as_str()).collect();
            line.trim_end().to_owned()
        });
        self.prompted_command().into_iter().chain(output).collect()
    }

    /// Status then duration, an unknown one left out: `None` when both are.
    pub(crate) fn status_line(&self, lang: Lang) -> Option<String> {
        let status = match self.status {
            Status::Success => Some(i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::ExportSucceeded),
            )),
            Status::Failure(code) => Some(i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::ExportFailed { code }),
            )),
            _ => None,
        };
        let duration = self
            .duration
            .map(|duration| format_duration(duration, lang));
        let parts: Vec<String> = [status, duration]
            .into_iter()
            .flatten()
            .map(String::from)
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// The finished `block` of the pane of session `token`, as the history takes it: a copy
/// of its styled lines, with what the shell said of the command.
pub(crate) fn finished_block(
    block: &Block,
    token: String,
    shell_time: Option<SystemTime>,
    shell_duration: Option<Duration>,
    replayed: bool,
) -> Finished {
    Finished {
        token,
        replayed,
        interrupted: false,
        shell_time,
        shell_duration,
        // A command whose start was replayed without a time, ended live: now.
        date: block.started_at.unwrap_or_else(SystemTime::now),
        duration: block.duration,
        exit_code: match block.status {
            Status::Success => Some(0),
            Status::Failure(code) => Some(code),
            _ => None,
        },
        command: block.command.clone(),
        directory: block.directory.clone(),
        host: block.host.as_deref().map(str::to_owned),
        header: lines(&block.header),
        output: lines(&block.output),
    }
}

/// Lines of a frozen output, without the blank ones at its end.
fn lines<L>(term: &Term<L>) -> Vec<Vec<Span>> {
    let mut lines = styled_lines(term, term.topmost_line(), term.bottommost_line());
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

/// The lines of the rows `first` to `last` of `term`, those cut by the width joined
/// again. A blank one has no span.
pub(crate) fn styled_lines<L>(term: &Term<L>, first: Line, last: Line) -> Vec<Vec<Span>> {
    let grid = term.grid();
    let mut lines = Vec::new();
    let mut cells: Vec<&Cell> = Vec::new();
    for line in first.0..=last.0 {
        let row = &grid[Line(line)];
        cells.extend((0..grid.columns()).map(|column| &row[Column(column)]));
        let wrapped = cells
            .last()
            .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE));
        if !wrapped {
            lines.push(spans(&cells));
            cells.clear();
        }
    }
    if !cells.is_empty() {
        lines.push(spans(&cells));
    }
    lines
}

/// The spans of a line, without the blanks nothing shows at its end.
fn spans(cells: &[&Cell]) -> Vec<Span> {
    let visible = |cell: &&Cell| {
        !matches!(cell.c, ' ' | '\t' | PLACEHOLDER)
            || cell.bg != Color::Named(NamedColor::Background)
            || cell
                .flags
                .intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
    };
    let end = cells.iter().rposition(visible).map_or(0, |last| last + 1);
    let mut spans: Vec<Span> = Vec::new();
    for cell in &cells[..end] {
        if cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            continue;
        }
        // A tab is followed by the blanks it spans; images only appear in a picture.
        let c = match cell.c {
            '\t' | PLACEHOLDER => ' ',
            c => c,
        };
        let flags = cell.flags & STYLE_FLAGS;
        if spans
            .last()
            .is_none_or(|span| (span.fg, span.bg, span.flags) != (cell.fg, cell.bg, flags))
        {
            spans.push(Span {
                text: String::new(),
                fg: cell.fg,
                bg: cell.bg,
                flags,
            });
        }
        if let Some(span) = spans.last_mut() {
            span.text.push(c);
            if cell.c != PLACEHOLDER {
                span.text.extend(cell.zerowidth().into_iter().flatten());
            }
        }
    }
    spans
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
