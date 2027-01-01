//! The previous output of a reopened pane: the blocks of the closed one, read back from
//! the block history, shown above the ones of the new shell with a line between them.

use std::sync::Arc;

use alacritty_terminal::grid::Dimensions;

use crate::state::history::{Fingerprint, Record, replay};
use crate::timeline::diagnosis::Diagnosis;
use crate::timeline::filter::Filter;
use crate::timeline::structured::Structured;
use crate::timeline::{
    Block, BlockId, BlockKind, FINGERPRINTS_MAX, Status, Timeline, empty_term, last_lines,
};

/// SGR sequences around a note: a discreet line.
const NOTE_STYLE: (&str, &str) = ("\x1b[2m", "\x1b[0m");

impl Timeline {
    /// For the timeline of a reopened pane, just created: `fingerprints` are those of the
    /// blocks of the closed one. They stay with the pane, to be found again if it closes
    /// once more, and ids are left free before its blocks for [`Timeline::restore`].
    pub fn reopen(&mut self, fingerprints: &[Fingerprint]) {
        // One for each block and one for the line after them.
        let count = fingerprints.len() as u64 + 1;
        // The shell already runs: what it has done since moves after the free ids.
        for block in &mut self.blocks {
            block.id.0 += count;
        }
        self.current.id.0 += count;
        self.next_id += count;
        self.reserved = count;
        let oldest = fingerprints.len().saturating_sub(FINGERPRINTS_MAX);
        self.restored = fingerprints[oldest..].to_vec();
        for &fingerprint in fingerprints.iter().rev() {
            if self.fingerprints.len() == FINGERPRINTS_MAX {
                break;
            }
            self.fingerprints.push_front(fingerprint);
        }
    }

    /// Puts the blocks of `records`, the oldest first, above the blocks of a reopened
    /// pane, `columns` wide, then `separator`. The newest ones the scrollback has room
    /// for are kept. Without any, nothing changes.
    pub fn restore(&mut self, records: &[Record], separator: &str, columns: usize) {
        let free = std::mem::take(&mut self.reserved);
        // The line takes its rows too.
        let mut room = self
            .scrollback
            .saturating_sub(self.frozen_rows() + note_rows());
        let mut restored = Vec::new();
        let blocks = usize::try_from(free.saturating_sub(1)).unwrap_or(usize::MAX);
        for record in records.iter().rev().take(blocks) {
            let id = BlockId(free - 2 - restored.len() as u64);
            let block = restored_block(id, record, columns);
            let Some(left) = room.checked_sub(block.rows()) else {
                break;
            };
            room = left;
            restored.push(block);
        }
        if restored.is_empty() {
            return;
        }
        self.blocks
            .push_front(note(BlockId(free - 1), separator, columns));
        // Newest first, each above the one before.
        for block in restored {
            self.blocks.push_front(block);
        }
    }

    /// Puts the line `hint` above the blocks of a reopened pane, `columns` wide.
    pub fn restore_hint(&mut self, hint: &str, columns: usize) {
        let free = std::mem::take(&mut self.reserved);
        if free > 0 {
            self.blocks
                .push_front(note(BlockId(free - 1), hint, columns));
        }
    }
}

/// Frozen rows of a note: its line and its empty output.
fn note_rows() -> usize {
    2
}

fn note(id: BlockId, text: &str, columns: usize) -> Block {
    let (start, end) = NOTE_STYLE;
    let header = replay::screen(&format!("{start}{text}{end}"), columns);
    let output = empty_term(header.columns());
    Block {
        header,
        output,
        ..blank(id, BlockKind::Note)
    }
}

fn restored_block(id: BlockId, record: &Record, columns: usize) -> Block {
    let header = replay::screen(&record.header, columns);
    let output = replay::screen(&record.output, columns);
    let status = match record.exit_code {
        Some(0) => Status::Success,
        Some(code) => Status::Failure(code),
        None => Status::Unknown,
    };
    let host: Option<Arc<str>> = record.host.as_deref().map(Arc::from);
    // The history does not say whether an `ssh` ran in the block: its command does.
    let remote_output = record.command.split_whitespace().any(|word| word == "ssh");
    let diagnosis = match status {
        Status::Failure(code) => Diagnosis::of(
            code,
            &record.command,
            &last_lines(&output),
            host.is_some() || remote_output,
        ),
        _ => None,
    };
    Block {
        header,
        output,
        command: record.command.clone(),
        directory: record.directory.clone(),
        status,
        interrupted: record.interrupted,
        started_at: Some(record.date),
        duration: record.duration,
        host,
        remote_output,
        diagnosis,
        ..blank(id, BlockKind::Restored)
    }
}

/// A block with nothing in it, at no position in the output of the pane.
fn blank(id: BlockId, kind: BlockKind) -> Block {
    Block {
        id,
        kind,
        header: empty_term(2),
        output: empty_term(2),
        command: String::new(),
        directory: None,
        end_directory: None,
        status: Status::Empty,
        interrupted: false,
        started_at: None,
        duration: None,
        folded: false,
        scroll: 0,
        pin_top: false,
        opened: 0,
        closed: 0,
        bookmark: None,
        host: None,
        remote_output: false,
        reconnect: None,
        structured: Structured::default(),
        filter: Filter::default(),
        diagnosis: None,
    }
}

#[cfg(test)]
mod tests;
