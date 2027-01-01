//! Command blocks from the standard OSC 133 marks, for a shell without the integration
//! (nushell, a shell of a container, one started by hand).
//!
//! Only the start and the end of a command are read, never the prompt, which themes
//! rewrite. The marks are not authenticated: such a block has no command line, no editor
//! and no history entry, only its cut, its status and the duration Graphene measured.
//!
//! Once a pane received a signal of the integration, its marks are ignored: fish and
//! some prompt themes send their own in an integrated shell, which would cut the blocks
//! twice.

use std::time::Instant;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;

use crate::timeline::signals::Mark;
use crate::timeline::{Phase, Timeline};

/// What the marks of a pane do.
#[derive(Debug)]
pub(super) struct Marks {
    /// The `scrollback.standard_marks` setting.
    enabled: bool,
    /// A signal of the integration was received in the pane.
    integrated: bool,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            enabled: true,
            integrated: false,
        }
    }
}

impl Marks {
    /// The integration is active: it cuts the blocks from now on.
    pub(super) fn integrate(&mut self) {
        self.integrated = true;
    }
}

impl Timeline {
    /// Whether the marks of the next bytes cut blocks (`scrollback.standard_marks`).
    /// A block already opened by a mark is still closed by the next end mark.
    pub fn set_standard_marks(&mut self, enabled: bool) {
        self.marks.enabled = enabled;
    }

    /// Applies `mark`, whose sequence ends at the absolute offset `offset`.
    pub(super) fn mark<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        mark: Mark,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        if self.marks.integrated {
            return;
        }
        match (mark, self.current.phase) {
            (Mark::CommandStart, Phase::Prompt) if self.marks.enabled => {
                self.start_block(term, String::new(), offset, replayed, now);
            }
            // Without the integration, only a mark starts a command.
            (Mark::CommandEnd { status }, Phase::Running) => {
                self.end_block(term, status, offset, replayed, now);
            }
            // A start while running, an end at the prompt (an empty command line).
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
