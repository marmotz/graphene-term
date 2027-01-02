//! Comparison tabs: views beside the tabs of the workspace showing how the outputs of
//! two blocks differ. They stand outside the [`Workspace`](crate::workspace::Workspace),
//! so they are neither saved nor reopened. The shown one covers the panes.

mod recorded;
mod session;
mod view;

pub(super) use view::show;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::platform::clock;
use crate::renderer::frame::redact::ScreenMask;
use crate::state::compare::{CompareState, ViewMode};
use crate::state::history::Fingerprint;
use crate::terminal::PaneId;
use crate::timeline::compare::{
    Comparison, Texts, comparable, markable, previous_run, unified_diff,
};
use crate::timeline::export::Document;
use crate::timeline::{BlockId, Status, Timeline};

/// Where a side of a comparison comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Block {
        pane: PaneId,
        block: BlockId,
    },
    /// A block of the history, told by what identifies its command.
    History(Fingerprint),
}

/// One side of a comparison: a copy of a finished block, which outlives it.
#[derive(Debug, Clone)]
pub(super) struct Side {
    pub source: Source,
    pub command: Option<String>,
    /// The lines of the output, without their styles.
    pub lines: Vec<String>,
    pub status: Status,
    pub directory: Option<PathBuf>,
    pub host: Option<Arc<str>>,
    pub started_at: Option<SystemTime>,
    pub duration: Option<Duration>,
}

impl Side {
    /// The copy of the finished command `id` of the pane `pane`.
    fn capture(timeline: &Timeline, pane: PaneId, id: BlockId) -> Option<Self> {
        let block = timeline.block(id)?;
        let copy = Document::capture(timeline, &[id])?.blocks.pop()?;
        Some(Self {
            source: Source::Block { pane, block: id },
            command: copy.command,
            lines: copy
                .lines
                .iter()
                .map(|spans| spans.iter().map(|span| span.text.as_str()).collect())
                .collect(),
            status: copy.status,
            directory: block.directory.clone(),
            host: block.host.clone(),
            started_at: block.started_at,
            duration: block.duration,
        })
    }

    /// What the diff says of it: its command on one line, then when it ran.
    fn label(&self, lang: Lang) -> String {
        let command = match &self.command {
            Some(command) => command.replace(['\n', '\r', '\t'], " "),
            None => i18n::text(lang, &Msg::Terminal(TerminalMsg::CompareNoCommand)).into_string(),
        };
        match self.started_at.and_then(clock::local_datetime) {
            Some(at) => format!(
                "{command}\t{} {:02}:{:02}",
                at.date.iso(),
                at.hour,
                at.minute
            ),
            None => command,
        }
    }
}

/// The two sides of the comparison of the blocks `ids` of the pane `pane`, the older
/// one first; as given when a start time is unknown. `None` unless they are
/// [`comparable`].
pub(super) fn sides(timeline: &Timeline, pane: PaneId, ids: &[BlockId]) -> Option<[Side; 2]> {
    let &[first, second] = ids else {
        return None;
    };
    if !comparable(timeline, ids) {
        return None;
    }
    Some(older_first([
        Side::capture(timeline, pane, first)?,
        Side::capture(timeline, pane, second)?,
    ]))
}

/// The copy of the block `id` of the pane `pane`, when it is a finished command.
pub(super) fn side(timeline: &Timeline, pane: PaneId, id: BlockId) -> Option<Side> {
    if !markable(timeline, id) {
        return None;
    }
    Side::capture(timeline, pane, id)
}

/// The two sides of the comparison of the block `id` of the pane `pane` with its
/// [`previous_run`] in that pane.
pub(super) fn previous_sides(timeline: &Timeline, pane: PaneId, id: BlockId) -> Option<[Side; 2]> {
    let previous = previous_run(timeline, id)?;
    sides(timeline, pane, &[previous, id])
}

/// Puts the side which started first on the left, when both times are known, else keeps
/// them as given.
pub(super) fn older_first(mut sides: [Side; 2]) -> [Side; 2] {
    if let [Some(first), Some(second)] = [sides[0].started_at, sides[1].started_at]
        && second < first
    {
        sides.swap(0, 1);
    }
    sides
}

/// How the keyboard scrolls a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scroll {
    Lines(i32),
    Pages(i32),
    Top,
    Bottom,
    /// In columns.
    Sideways(i32),
}

/// Which difference a button or a key asks to move to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Jump {
    Previous,
    Next,
}

impl Jump {
    /// The difference reached from `current` among `count`, without going round.
    fn from(self, current: Option<usize>, count: usize) -> Option<usize> {
        let last = count.checked_sub(1)?;
        Some(match (current, self) {
            (None, Jump::Next) => 0,
            (None, Jump::Previous) => last,
            (Some(current), Jump::Next) => (current + 1).min(last),
            (Some(current), Jump::Previous) => current.saturating_sub(1),
        })
    }
}

/// What the buttons of a comparison ask of its session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    /// Lay the sides out this way, in every comparison and the next ones.
    View(ViewMode),
    /// Put each side in the place of the other.
    Swap,
    /// Leave dates, durations and identifiers out, or not, in every comparison and the
    /// next ones.
    IgnoreNoise(bool),
    /// Put the shown comparison in the clipboard as a unified diff.
    Copy,
}

/// What a comparison thread is given to do. Its result comes back with `id` and
/// `generation`.
#[derive(Debug)]
pub(super) struct Job {
    pub id: u64,
    pub generation: u64,
    pub old: Vec<String>,
    pub new: Vec<String>,
    pub ignore_noise: bool,
}

/// A comparison tab.
#[derive(Debug)]
pub(super) struct CompareTab {
    /// Tells it from the others, closed ones included: its result comes back with it.
    pub id: u64,
    /// Counts the computations asked: the result of an outdated one is dropped.
    pub generation: u64,
    /// The side on the left, the older one unless `swapped`.
    pub old: Side,
    pub new: Side,
    /// Whether the sides were swapped.
    pub swapped: bool,
    /// Whether its computation was asked without dates, durations and identifiers.
    pub ignore_noise: bool,
    /// `None` while it is computed.
    pub comparison: Option<Comparison>,
    /// The folds shown in full.
    pub unfolded: BTreeSet<usize>,
    /// The scroll a key asked for, applied by the next frame.
    pub scroll: Option<Scroll>,
    /// The difference reached last, indexing [`Comparison::differences`].
    pub current: Option<usize>,
    /// The move to another difference asked for, applied by the next frame.
    pub jump: Option<Jump>,
    /// The lines of its sides as shown while secrets are masked.
    masked: Option<Rc<MaskedSides>>,
}

/// The lines of both sides of a comparison with their secrets masked.
#[derive(Debug)]
pub(super) struct MaskedSides {
    /// The computation, the order of the sides and the number of secrets recognised
    /// they were masked with.
    made_of: (u64, bool, usize),
    pub old: Vec<String>,
    pub new: Vec<String>,
}

impl CompareTab {
    /// The lines of its sides as `mask` shows them, `None` while it is off. They are
    /// kept until the sides or the secrets recognised change.
    pub fn masked_sides(&mut self, mask: ScreenMask<'_>) -> Option<Rc<MaskedSides>> {
        let made_of = (self.generation, self.swapped, mask.known()?);
        if self
            .masked
            .as_ref()
            .is_none_or(|masked| masked.made_of != made_of)
        {
            // Each side as one text: a private key spans lines.
            let lines = |side: &Side| -> Vec<String> {
                mask.text(&side.lines.join("\n"))
                    .split('\n')
                    .map(str::to_owned)
                    .collect()
            };
            self.masked = Some(Rc::new(MaskedSides {
                made_of,
                old: lines(&self.old),
                new: lines(&self.new),
            }));
        }
        self.masked.clone()
    }

    /// Whether one of its sides comes from the history.
    fn has_recorded_side(&self) -> bool {
        [&self.old, &self.new]
            .iter()
            .any(|side| matches!(side.source, Source::History(_)))
    }

    /// Whether it compares these two blocks, whatever their order.
    fn compares(&self, a: Source, b: Source) -> bool {
        let own = [self.old.source, self.new.source];
        own == [a, b] || own == [b, a]
    }

    /// The newer side, wherever a swap put it.
    pub fn newer(&self) -> &Side {
        if self.swapped { &self.old } else { &self.new }
    }

    /// Where an identical line is read, in the newer side: the two may differ by what
    /// the comparison leaves out. Whether it is the old side, and the line there.
    fn equal_line(&self, old: usize, new: usize) -> (bool, usize) {
        (self.swapped, if self.swapped { old } else { new })
    }

    /// Its difference as a unified diff, from the left side to the right one. `None`
    /// while it is computed and when there is none.
    fn diff(&self, lang: Lang) -> Option<String> {
        let labels = [self.old.label(lang), self.new.label(lang)];
        unified_diff(
            self.comparison.as_ref()?,
            &Texts {
                labels: [&labels[0], &labels[1]],
                old: &self.old.lines,
                new: &self.new.lines,
                context_of_old: self.swapped,
            },
        )
    }

    /// The computation of its sides as they are now.
    fn job(&self) -> Job {
        Job {
            id: self.id,
            generation: self.generation,
            old: self.old.lines.clone(),
            new: self.new.lines.clone(),
            ignore_noise: self.ignore_noise,
        }
    }

    /// Drops its result and what refers to it. Returns its new computation.
    fn recompute(&mut self) -> Job {
        self.generation += 1;
        self.comparison = None;
        // Folds and differences are counted from the former result.
        self.unfolded.clear();
        self.current = None;
        self.jump = None;
        self.job()
    }
}

/// The comparison tabs of a window, after the tabs of the workspace in the bar.
#[derive(Debug, Default)]
pub(super) struct Compares {
    tabs: Vec<CompareTab>,
    /// The one shown in place of the panes.
    shown: Option<usize>,
    /// The pane which was active when it was shown.
    over: Option<PaneId>,
    next_id: u64,
    /// The block marked to be compared with another one, which may be gone since.
    marked: Option<Source>,
    /// The copy of the marked block, when it is one of the history: reading it again
    /// would take a thread.
    recorded: Option<Box<Side>>,
    /// The previous run being searched in the history.
    lookup: Option<recorded::Lookup>,
    /// The choices made in a comparison, kept for the next ones.
    remembered: CompareState,
}

impl Compares {
    /// Drops what was masked: the masking changed.
    pub fn forget_masked(&mut self) {
        for tab in &mut self.tabs {
            tab.masked = None;
        }
    }

    /// Marks `source` in place of the former mark of the window.
    pub fn mark(&mut self, source: Source) {
        self.marked = Some(source);
        self.recorded = None;
    }

    /// The marked block, which may be gone since.
    pub fn marked(&self) -> Option<Source> {
        self.marked
    }

    /// Marks a block of the history, keeping its copy.
    pub fn mark_recorded(&mut self, side: Side) {
        self.marked = Some(side.source);
        self.recorded = Some(Box::new(side));
    }

    /// The copy of the marked block of the history `fingerprint`.
    pub fn recorded(&self, fingerprint: Fingerprint) -> Option<&Side> {
        self.recorded
            .as_deref()
            .filter(|side| side.source == Source::History(fingerprint))
    }

    /// Drops the mark of a block of the history which was erased: `erased`, or any
    /// without one.
    pub fn forget_recorded(&mut self, erased: Option<Fingerprint>) {
        if let Some(Source::History(marked)) = self.marked
            && erased.is_none_or(|erased| erased == marked)
        {
            self.marked = None;
            self.recorded = None;
        }
    }

    /// The marked block `target` can be compared with: another one, which still
    /// `exists`.
    pub fn marked_for(&self, target: Source, exists: impl Fn(Source) -> bool) -> Option<Source> {
        self.marked
            .filter(|&marked| marked != target && exists(marked))
    }

    pub fn tabs(&self) -> &[CompareTab] {
        &self.tabs
    }

    pub fn shown(&self) -> Option<usize> {
        self.shown
    }

    pub fn view(&self) -> ViewMode {
        self.remembered.view
    }

    /// Takes the choices made earlier, by this window or another.
    pub fn remember(&mut self, remembered: CompareState) {
        self.remembered = remembered;
    }

    /// Lays the sides out as `view`. Returns what is to be remembered.
    pub fn set_view(&mut self, view: ViewMode) -> CompareState {
        self.remembered.view = view;
        self.remembered
    }

    pub fn ignores_noise(&self) -> bool {
        self.remembered.ignore_noise
    }

    /// Leaves the noise out or not. Returns what is to be remembered; the tabs are then
    /// [`refresh`](Self::refresh)ed.
    pub fn set_ignore_noise(&mut self, ignore_noise: bool) -> CompareState {
        self.remembered.ignore_noise = ignore_noise;
        self.remembered
    }

    /// The computations of the tabs made with another choice than the remembered one.
    pub fn refresh(&mut self) -> Vec<Job> {
        let ignore_noise = self.remembered.ignore_noise;
        self.tabs
            .iter_mut()
            .filter(|tab| tab.ignore_noise != ignore_noise)
            .map(|tab| {
                tab.ignore_noise = ignore_noise;
                tab.recompute()
            })
            .collect()
    }

    /// Puts each side of the shown tab in the place of the other. Returns its
    /// computation, the difference being another one.
    pub fn swap(&mut self) -> Option<Job> {
        let tab = self.shown_mut()?;
        std::mem::swap(&mut tab.old, &mut tab.new);
        tab.swapped = !tab.swapped;
        Some(tab.recompute())
    }

    pub fn shown_mut(&mut self) -> Option<&mut CompareTab> {
        self.tabs.get_mut(self.shown?)
    }

    /// Shows the tab `index`, `over` being the active pane it covers.
    pub fn show(&mut self, index: usize, over: Option<PaneId>) {
        if index < self.tabs.len() {
            self.shown = Some(index);
            self.over = over;
        }
    }

    /// Shows the comparison of `old` and `new`: the tab of this pair when there is one,
    /// else a new one, whose computation is returned.
    pub fn open(&mut self, mut sides: [Side; 2], over: Option<PaneId>) -> Option<Job> {
        recorded::hide_secrets(&mut sides);
        let [old, new] = sides;
        let existing = self
            .tabs
            .iter()
            .position(|tab| tab.compares(old.source, new.source));
        if let Some(index) = existing {
            self.show(index, over);
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        let tab = CompareTab {
            id,
            generation: 0,
            old,
            new,
            swapped: false,
            ignore_noise: self.remembered.ignore_noise,
            comparison: None,
            unfolded: BTreeSet::new(),
            scroll: None,
            current: None,
            jump: None,
            masked: None,
        };
        let job = tab.job();
        self.tabs.push(tab);
        self.show(self.tabs.len() - 1, over);
        Some(job)
    }

    /// Gives the panes their place back.
    pub fn leave(&mut self) {
        self.shown = None;
    }

    /// Closes the tab `index`. When it was shown, the next one takes its place, else the
    /// previous one, else the panes.
    pub fn close(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        self.shown = match self.shown {
            Some(shown) if shown > index => Some(shown - 1),
            Some(shown) => self.tabs.len().checked_sub(1).map(|last| shown.min(last)),
            None => None,
        };
    }

    /// Stores the result of the tab `id`, unless it was closed or asked to compute
    /// anew since.
    pub fn set_comparison(&mut self, id: u64, generation: u64, comparison: Comparison) {
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id && tab.generation == generation)
        {
            tab.comparison = Some(comparison);
        }
    }

    /// Follows the active pane: another one gives the panes their place back, whatever
    /// brought it (a new tab, a command of `graphene ctl`, a tmux window). The covered
    /// pane closing on its own does not.
    pub fn follow(&mut self, active: Option<PaneId>, exists: impl Fn(PaneId) -> bool) {
        if self.shown.is_none() || self.over == active {
            return;
        }
        if self.over.is_some_and(exists) {
            self.leave();
        } else {
            self.over = active;
        }
    }
}

#[cfg(test)]
mod tests;
