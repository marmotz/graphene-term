//! The sides which come from the block history: copies of its records, the search of a
//! previous run on the [reader thread](crate::state::history::reader), and the masking of
//! the other side, without which every secret would be a difference.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::SystemTime;

use crate::platform::keychain::SystemKeychain;
use crate::state::history::reader::{self, Preview, Reply, Request};
use crate::state::history::writer::{Event, Problem, State};
use crate::state::history::{history_dir, mask_text};
use crate::terminal::{PaneId, UserEvent, pane};
use crate::timeline::compare::markable;
use crate::timeline::export::ExportBlock;
use crate::timeline::{BlockId, Timeline, block_actions};

use super::super::Session;
use super::super::toast::ToastNotice;
use super::{Compares, Side, Source};

/// A block whose previous run can be searched in the history.
#[derive(Debug, Clone)]
pub(super) struct Recall {
    pub side: Side,
    pub request: Request,
}

/// A search the reader thread was asked.
#[derive(Debug)]
pub(super) struct Lookup {
    /// The block whose previous run is searched.
    side: Side,
    replies: Receiver<Reply>,
}

/// What a search gave: the block it was made for, and its previous run.
pub(super) type Found = (Side, Result<Option<Box<Preview>>, Problem>);

impl Side {
    /// The copy of a block of the history, its stored output replayed.
    pub(in crate::app) fn recorded(preview: &Preview) -> Self {
        let record = &preview.record;
        let copy = ExportBlock::recorded(&record.command, record.exit_code, preview.output.clone());
        Self {
            source: Source::History(record.fingerprint),
            command: copy.command,
            lines: copy
                .lines
                .iter()
                .map(|spans| spans.iter().map(|span| span.text.as_str()).collect())
                .collect(),
            status: copy.status,
            directory: record.directory.clone(),
            host: record.host.as_deref().map(Arc::from),
            started_at: Some(record.date),
            duration: record.duration,
        }
    }
}

/// When one side comes from the history, masks the secrets of the one which does not.
pub(super) fn hide_secrets(sides: &mut [Side; 2]) {
    if !sides
        .iter()
        .any(|side| matches!(side.source, Source::History(_)))
    {
        return;
    }
    for side in sides {
        if matches!(side.source, Source::Block { .. }) {
            let command = side.command.as_deref();
            let (masked, lines) = mask_text(command.unwrap_or_default(), &side.lines);
            side.command = command.map(|_| masked);
            side.lines = lines;
        }
    }
}

/// When the block `id` started, if the history can be searched for its previous run: a
/// finished command whose start is known, else the search would find the block itself.
pub(super) fn recallable(timeline: &Timeline, id: BlockId) -> Option<SystemTime> {
    let block = timeline
        .block(id)
        .filter(|block| !block.command.is_empty())?;
    block.started_at.filter(|_| markable(timeline, id))
}

/// What searching the history for the previous run of the block `id` of the pane `pane`
/// takes, when it is [`recallable`].
pub(super) fn recall(timeline: &Timeline, pane: PaneId, id: BlockId) -> Option<Recall> {
    let before = recallable(timeline, id)?;
    let block = timeline.block(id)?;
    let side = super::side(timeline, pane, id)?;
    // The history holds its commands masked.
    let (command, _) = mask_text(&block.command, &side.lines);
    let request = Request::Previous {
        command,
        directory: block.directory.clone(),
        host: block.host.as_deref().map(str::to_owned),
        before,
    };
    Some(Recall { side, request })
}

impl Compares {
    /// Waits for the answer of `replies` for the block `side`, in place of any search
    /// still running.
    pub(super) fn search(&mut self, side: Side, replies: Receiver<Reply>) {
        self.lookup = Some(Lookup { side, replies });
    }

    /// The answer of the search, once it came.
    pub(super) fn found(&mut self) -> Option<Found> {
        let lookup = self.lookup.take()?;
        match lookup.replies.try_recv() {
            Ok(Reply::Previous(previous)) => Some((lookup.side, previous)),
            // A former search told of its own answer.
            Err(TryRecvError::Empty) => {
                self.lookup = Some(lookup);
                None
            }
            Ok(_) | Err(TryRecvError::Disconnected) => None,
        }
    }
}

impl Session {
    /// Whether the history records and can be read without asking for the keychain.
    pub(super) fn history_searchable(&self) -> bool {
        self.history.sink().enabled() && self.history.status().state == State::Active
    }

    /// Whether the history can be searched for the previous run of the block `block` of
    /// the pane `pane`.
    pub(in crate::app) fn can_search_history(&self, pane: PaneId, block: BlockId) -> bool {
        self.history_searchable()
            && self.workspace.pane(pane).is_some_and(|pane| {
                recallable(&pane::lock(&pane.terminal.timeline), block).is_some()
            })
    }

    /// Whether the history can be searched for the previous run of the targeted block.
    pub(in crate::app) fn targeted_can_search_history(&self) -> bool {
        let Some(id) = self.workspace.active_pane_id() else {
            return false;
        };
        let block = self.workspace.pane(id).and_then(|pane| {
            let timeline = pane::lock(&pane.terminal.timeline);
            block_actions::focused_target(&timeline, &pane.block_selection)
        });
        block.is_some_and(|block| self.can_search_history(id, block))
    }

    /// Asks a reader thread for the previous run of `recall`;
    /// [`Event::Found`] tells that it answered.
    pub(super) fn search_previous_run(&mut self, recall: Recall) {
        let Some(dir) = history_dir() else {
            self.show_toast(ToastNotice::NoPreviousRun);
            return;
        };
        let proxy = self.proxy.clone();
        let started = reader::start(SystemKeychain, dir, move || {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "it only fails once the application is closing"
            )]
            let _ = proxy.send_event(UserEvent::History(Event::Found));
        });
        match started {
            Ok((requests, replies)) => {
                // The thread ends once it has answered.
                if requests.send(recall.request).is_err() {
                    log::warn!("the history reader does not run");
                }
                self.compares.search(recall.side, replies);
            }
            Err(error) => {
                log::warn!("cannot read the history: {error}");
                let problem = Problem::Failed(error.to_string());
                self.show_toast(ToastNotice::HistoryNotRead(problem));
            }
        }
    }

    /// Compares the block searched for with the previous run the history gave.
    pub(in crate::app) fn show_previous_run(&mut self) {
        match self.compares.found() {
            Some((side, Ok(Some(previous)))) => {
                self.open_comparison([Side::recorded(&previous), side]);
            }
            Some((_, Ok(None))) => self.show_toast(ToastNotice::NoRecordedRun),
            Some((_, Err(problem))) => {
                log::warn!("cannot search the history: {problem:?}");
                self.show_toast(ToastNotice::HistoryNotRead(problem));
            }
            None => {}
        }
    }

    /// The marked block, when it is still there.
    pub(in crate::app) fn marked_block(&self) -> Option<Source> {
        self.compares
            .marked()
            .filter(|&marked| self.mark_exists(marked))
    }

    /// Compares `side`, a block of the history, with the marked one, which is on the left
    /// when their times do not tell. `false` without another marked block.
    pub(in crate::app) fn compare_side_with_marked(&mut self, side: Side) -> bool {
        let marked = self
            .compares
            .marked_for(side.source, |marked| self.mark_exists(marked))
            .and_then(|marked| self.side_of(marked));
        let Some(marked) = marked else {
            return false;
        };
        self.open_comparison(super::older_first([marked, side]));
        true
    }
}

#[cfg(test)]
mod tests;
