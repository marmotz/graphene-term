//! A pane of a detached window, replayed without one: its journal parsed into a terminal
//! and its command blocks, as the window that takes it back would, then dropped once the
//! action is done.

use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{VoidListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};

use super::typing::key_presses;
use super::{Action, ControlError, Reply, text};
use crate::input::keyboard_protocol::ModifyOtherKeys;
use crate::mux::client::{PaneOutput, ReplayGate};
use crate::mux::journal::{JournalSlice, Segment};
use crate::mux::layout::PaneLayout;
use crate::mux::protocol::PtySize;
use crate::renderer::graphics::ImageStore;
use crate::terminal::pane::lock;
use crate::terminal::pty::OutputReader;
use crate::timeline::Timeline;

/// The size of a pane whose PTY does not tell its own.
const DEFAULT_SIZE: (u16, u16) = (80, 24);

/// What the server keeps of a pane, copied to be replayed.
#[derive(Debug, Clone)]
pub struct Recording {
    /// The ranges kept apart from the journal, oldest first.
    pub kept: Vec<Segment>,
    pub journal: JournalSlice,
    /// The size of the PTY, which the journal is replayed at: the sizes it had before are
    /// not recorded.
    pub size: PtySize,
    /// What the layout of the window keeps of the pane: the token of its block signals
    /// and its bookmarks, which hold on to their blocks.
    pub saved: PaneLayout,
}

/// What an action on a replayed pane comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The action is done.
    Answer(Reply),
    /// These bytes are to be written to the program of the pane.
    Type(Vec<u8>),
}

/// A pane as a window would show it.
struct Replayed {
    output: PaneOutput<VoidListener>,
    modify_other_keys: ModifyOtherKeys,
}

/// Replays `recording` in a terminal of `config`, cutting blocks at the standard marks
/// when `standard_marks` (`scrollback.standard_marks`), then does `action` on it.
pub fn run(
    recording: &Recording,
    config: Config,
    standard_marks: bool,
    action: &Action,
) -> Result<Outcome, ControlError> {
    let Replayed {
        output,
        modify_other_keys,
    } = replay(recording, config, standard_marks);
    // Lock order: the terminal, then the timeline.
    let term = output.term.lock();
    match action {
        Action::GetText { range, ansi } => {
            text::read(&lock(&output.timeline), &term, *range, *ansi).map(Outcome::Answer)
        }
        Action::SendKey { keys } => key_presses(keys, *term.mode(), modify_other_keys.level())
            .map(|presses| Outcome::Type(presses.concat())),
        _ => Err(ControlError::Unsupported),
    }
}

fn replay(recording: &Recording, config: Config, standard_marks: bool) -> Replayed {
    let size = window_size(recording.size);
    let dims = TermSize::new(size.num_cols.into(), size.num_lines.into());
    let scrollback = config.scrolling_history;
    let images = Arc::new(Mutex::new(ImageStore::new()));
    let modify_other_keys = ModifyOtherKeys::default();
    let mut reader = OutputReader::new(&recording.saved.token, images, size)
        .with_modify_other_keys(modify_other_keys.clone());
    // The window that takes the pane back shows its images.
    reader.keep_image_sources();
    let mut timeline = Timeline::new(scrollback);
    timeline.set_standard_marks(standard_marks);
    let mut output = PaneOutput {
        term: Arc::new(FairMutex::new(Term::new(config, &dims, VoidListener))),
        timeline: Arc::new(Mutex::new(timeline)),
        reader,
        listener: VoidListener,
        gate: ReplayGate::default(),
        size,
        recorded: None,
        folds: Vec::new(),
        bookmarks: recording.saved.bookmarks.clone(),
        tmux_control: recording.saved.tmux_control,
        links: recording.saved.links.clone(),
    };
    for segment in &recording.kept {
        output.replay_kept(segment.start, &segment.bytes);
    }
    let journal = &recording.journal;
    // What a window sends back to the server, about images and evicted blocks, is dropped:
    // the journal stays as it is.
    output.replay(journal.from_offset, journal.truncated, &journal.bytes);
    if output.reader.sync_deadline().is_some() {
        // A window shows what a synchronized update holds back once it times out.
        let mut term = output.term.lock();
        output
            .reader
            .stop_sync(&mut term, &mut lock(&output.timeline));
    }
    Replayed {
        output,
        modify_other_keys,
    }
}

/// The size of the grid of a PTY of `size`.
fn window_size(size: PtySize) -> WindowSize {
    let (num_cols, num_lines) = match (size.cols, size.rows) {
        (0, _) | (_, 0) => DEFAULT_SIZE,
        // The smallest grid of `alacritty_terminal`.
        (cols, rows) => (cols.max(2), rows),
    };
    WindowSize {
        num_lines,
        num_cols,
        cell_width: size.cell_width,
        cell_height: size.cell_height,
    }
}

#[cfg(test)]
mod tests;
