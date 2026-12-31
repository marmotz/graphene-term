//! The filter of a block: chained text steps applied to its output, shown in place of it
//! under one row per step. The output itself is left untouched.
//!
//! The steps of a finished block apply at once. Those of a running command apply on the
//! `filter` thread ([`worker`]): to its complete lines as they arrive, at the pace of
//! [`LiveScan`], and each time the steps change. When the command ends, the thread
//! applies them once more to the whole output.

pub mod apply;
pub mod command;
pub mod render;
pub mod worker;

use std::sync::Arc;
use std::time::Instant;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::{Term, TermMode};

use crate::i18n::Lang;
use crate::input::line_edit::LineEdit;
use crate::terminal::PaneId;
use crate::timeline::filter::apply::{FilterResult, LogicalLine};
use crate::timeline::filter::command::Shell;
use crate::timeline::filter::render::{Action, Drawing, Zone};
use crate::timeline::filter::worker::{Answer, Request};
use crate::timeline::live_scan::LiveScan;
use crate::timeline::structured::render::filter_offset;
use crate::timeline::{BlockId, BlockKind, Phase, Timeline, view};

/// Whether the lines matching a text step are the ones shown, or the ones left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Keep,
    Exclude,
}

/// A step matching a text or a regex, like `grep`.
#[derive(Debug, Clone, Default)]
pub struct TextStep {
    pub pattern: LineEdit,
    pub regex: bool,
    /// The case matters.
    pub case: bool,
    pub mode: Mode,
    /// Lines of context shown before each match, as typed: digits only.
    pub before: LineEdit,
    /// Lines of context shown after each match.
    pub after: LineEdit,
}

impl TextStep {
    fn new() -> Self {
        Self {
            before: LineEdit::new("0"),
            after: LineEdit::new("0"),
            ..Self::default()
        }
    }

    pub fn before(&self) -> usize {
        count(&self.before)
    }

    pub fn after(&self) -> usize {
        count(&self.after)
    }
}

/// The number typed in `field`, 0 when empty.
fn count(field: &LineEdit) -> usize {
    let text = field.text();
    if text.is_empty() {
        0
    } else {
        text.parse().unwrap_or(usize::MAX)
    }
}

/// A step of a filter.
#[derive(Debug, Clone)]
pub enum Step {
    Text(TextStep),
}

/// What a step does to the lines: its result only depends on it.
#[derive(Debug, PartialEq, Eq)]
pub enum Criteria {
    Text {
        pattern: String,
        regex: bool,
        case: bool,
        mode: Mode,
        before: usize,
        after: usize,
    },
}

impl Step {
    pub fn criteria(&self) -> Criteria {
        let Step::Text(step) = self;
        Criteria::Text {
            pattern: step.pattern.text().to_owned(),
            regex: step.regex,
            case: step.case,
            mode: step.mode,
            before: step.before(),
            after: step.after(),
        }
    }
}

/// A field of a text step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Pattern,
    Before,
    After,
}

/// The fields of a text step, in the order `Tab` goes through them.
const FIELDS: [Field; 3] = [Field::Pattern, Field::Before, Field::After];

/// The field which has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Focus {
    pub step: usize,
    pub field: Field,
}

/// What is copied from an open filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterCopy {
    /// The lines shown, as text.
    Result,
    /// The command of the block, followed by what the steps do to its output.
    Command,
}

/// The filter of a block. The steps stay when it is closed, as long as the block.
#[derive(Default)]
pub struct Filter {
    pub steps: Vec<Step>,
    pub focus: Option<Focus>,
    /// What is shown in place of the output, `None` while the filter is closed.
    pub view: Option<FilterView>,
    /// Changes each time the steps do something else, to tell the answers of the
    /// `filter` thread which are outdated.
    generation: u64,
}

/// An open filter, drawn.
pub struct FilterView {
    /// The controls, then the result.
    pub grid: Term<VoidListener>,
    /// The zones of each row of the controls.
    pub controls: Vec<Vec<Zone>>,
    /// The logical lines of the output: the complete ones while the command runs.
    input: Vec<Arc<LogicalLine>>,
    pub result: Arc<FilterResult>,
    lang: Lang,
    /// When the lines are sent to the `filter` thread.
    scan: LiveScan<Vec<Arc<LogicalLine>>>,
    /// The generation of the last request sent.
    requested: Option<u64>,
    /// The steps changed since the last answer: the next one is shown from its start.
    edited: bool,
}

impl FilterView {
    /// The rows of the grid taken by the controls.
    pub fn control_rows(&self) -> usize {
        self.controls.len()
    }
}

impl Filter {
    /// Opens the filter over the lines `input`, `columns` wide: with one empty step the
    /// first time, the last pattern having the keyboard.
    fn open(&mut self, input: Vec<Arc<LogicalLine>>, columns: usize, lang: Lang) {
        if self.steps.is_empty() {
            self.steps.push(Step::Text(TextStep::new()));
        }
        self.focus = Some(Focus {
            step: self.steps.len() - 1,
            field: Field::Pattern,
        });
        // An answer still on its way was asked for an earlier view.
        self.generation += 1;
        let result = Arc::new(apply::apply(&input, &self.steps));
        let Drawing { grid, controls } =
            render::draw(&self.steps, self.focus, &result, columns, lang);
        self.view = Some(FilterView {
            grid,
            controls,
            input,
            result,
            lang,
            scan: LiveScan::default(),
            requested: None,
            edited: false,
        });
    }

    fn close(&mut self) {
        self.view = None;
        self.focus = None;
    }

    /// Applies the steps and draws again. Returns whether the result changed.
    fn refresh(&mut self, columns: usize, lang: Lang) -> bool {
        let Some(view) = self.view.as_ref() else {
            return false;
        };
        let result = apply::apply(&view.input, &self.steps);
        let changed = *view.result != result;
        if changed && let Some(view) = self.view.as_mut() {
            view.result = Arc::new(result);
        }
        self.draw(columns, lang);
        changed
    }

    /// Draws the controls and the result held again.
    fn draw(&mut self, columns: usize, lang: Lang) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        view.lang = lang;
        let Drawing { grid, controls } =
            render::draw(&self.steps, self.focus, &view.result, columns, lang);
        view.grid = grid;
        view.controls = controls;
    }

    /// Draws the controls after a change of the steps, whose result the `filter` thread
    /// is left to compute when `edited`: the result held stays until then.
    fn draw_pending(&mut self, edited: bool, columns: usize, lang: Lang) {
        if edited {
            self.generation += 1;
            if let Some(view) = self.view.as_mut() {
                view.edited = true;
                view.scan.invalidate();
            }
        }
        self.draw(columns, lang);
    }

    fn criteria(&self) -> Vec<Criteria> {
        self.steps.iter().map(Step::criteria).collect()
    }

    /// New output arrived for the running command.
    pub(super) fn output_arrived(&mut self) {
        if let Some(view) = self.view.as_mut() {
            view.scan.bytes_arrived();
        }
    }

    /// The command ended with the logical lines `input`, which the `filter` thread is
    /// left to filter.
    fn finished(&mut self, input: Vec<Arc<LogicalLine>>) {
        if let Some(view) = self.view.as_mut() {
            view.input = input;
            view.scan.invalidate();
        }
    }

    /// The request to send to the `filter` thread for the lines held, when one is due.
    fn request(&mut self, pane: PaneId, block: BlockId, now: Instant) -> Option<Request> {
        let view = self.view.as_mut()?;
        let lines = view.scan.send(view.input.clone(), now)?;
        view.requested = Some(self.generation);
        Some(Request {
            pane,
            block,
            generation: self.generation,
            lines,
            steps: self.steps.clone(),
        })
    }

    /// Draws again when the width or the language changed. Returns whether it did.
    pub(super) fn redraw(&mut self, columns: usize, lang: Lang) -> bool {
        let stale = self
            .view
            .as_ref()
            .is_some_and(|view| view.grid.columns() != columns.max(2) || view.lang != lang);
        if stale {
            self.draw(columns, lang);
        }
        stale
    }

    /// The action of the cell `column` of the row `line` of the grid.
    pub fn action_at(&self, line: usize, column: usize) -> Option<Action> {
        self.zone_at(line, column).map(|zone| zone.action)
    }

    fn zone_at(&self, line: usize, column: usize) -> Option<&Zone> {
        self.view
            .as_ref()?
            .controls
            .get(line)?
            .iter()
            .find(|zone| zone.columns.contains(&column))
    }

    /// Applies a click on the cell `column` of the row `line`. Returns the action of the
    /// cell, if it has one.
    pub fn click(&mut self, line: usize, column: usize) -> Option<Action> {
        let zone = self.zone_at(line, column)?;
        let (action, cell) = (zone.action, zone.offset + column - zone.columns.start);
        match action {
            Action::Mode(step) => {
                if let Some(Step::Text(step)) = self.steps.get_mut(step) {
                    step.mode = match step.mode {
                        Mode::Keep => Mode::Exclude,
                        Mode::Exclude => Mode::Keep,
                    };
                }
            }
            Action::Regex(step) => {
                if let Some(Step::Text(step)) = self.steps.get_mut(step) {
                    step.regex = !step.regex;
                }
            }
            Action::Case(step) => {
                if let Some(Step::Text(step)) = self.steps.get_mut(step) {
                    step.case = !step.case;
                }
            }
            Action::Field(focus) => {
                self.focus = Some(focus);
                if let Some(field) = self.focused_mut() {
                    if focus.field == Field::Pattern {
                        let at = filter_offset(field.text(), cell);
                        field.click(at);
                    } else {
                        // A number is typed over.
                        field.select_all();
                    }
                }
            }
            Action::Remove(step) => self.remove(step),
            Action::AddText => self.add_text(),
        }
        Some(action)
    }

    /// Keeps the keyboard in the filter after a click on a control which is no field:
    /// on the pattern of its step, or of the one left in the place of a removed step.
    pub fn focus_after(&mut self, action: Action) {
        let (Action::Mode(step) | Action::Regex(step) | Action::Case(step) | Action::Remove(step)) =
            action
        else {
            return;
        };
        let last = self.steps.len().checked_sub(1);
        self.focus = self.focus.or_else(|| {
            last.map(|last| Focus {
                step: step.min(last),
                field: Field::Pattern,
            })
        });
    }

    /// Adds an empty text step, whose pattern takes the keyboard.
    pub fn add_text(&mut self) {
        self.steps.push(Step::Text(TextStep::new()));
        self.focus = Some(Focus {
            step: self.steps.len() - 1,
            field: Field::Pattern,
        });
    }

    fn remove(&mut self, index: usize) {
        if index >= self.steps.len() {
            return;
        }
        self.steps.remove(index);
        self.focus = self.focus.and_then(|focus| {
            if focus.step < index {
                return Some(focus);
            }
            let step = focus.step.saturating_sub(1);
            (!self.steps.is_empty()).then_some(Focus { step, ..focus })
        });
    }

    /// Gives the keyboard to the next field, the previous one with `back`.
    pub fn next_field(&mut self, back: bool) {
        let count = self.steps.len() * FIELDS.len();
        let Some(focus) = self.focus.filter(|_| count > 0) else {
            return;
        };
        let field = FIELDS.iter().position(|field| *field == focus.field);
        let at = focus.step * FIELDS.len() + field.unwrap_or(0);
        let at = (at + if back { count - 1 } else { 1 }) % count;
        self.focus = Some(Focus {
            step: at / FIELDS.len(),
            field: FIELDS[at % FIELDS.len()],
        });
        if let Some(field) = self.focused_mut() {
            field.select_all();
        }
    }

    /// The field which has the keyboard.
    pub fn focused(&self) -> Option<&LineEdit> {
        let focus = self.focus?;
        let Step::Text(step) = self.steps.get(focus.step)?;
        Some(match focus.field {
            Field::Pattern => &step.pattern,
            Field::Before => &step.before,
            Field::After => &step.after,
        })
    }

    fn focused_mut(&mut self) -> Option<&mut LineEdit> {
        let focus = self.focus?;
        let Step::Text(step) = self.steps.get_mut(focus.step)?;
        Some(match focus.field {
            Field::Pattern => &mut step.pattern,
            Field::Before => &mut step.before,
            Field::After => &mut step.after,
        })
    }

    /// Edits the field which has the keyboard with `edit`. A number field keeps its
    /// digits only.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        let number = self
            .focus
            .is_some_and(|focus| focus.field != Field::Pattern);
        let Some(field) = self.focused_mut() else {
            return;
        };
        let before = field.clone();
        if edit(field) && number && !field.text().bytes().all(|byte| byte.is_ascii_digit()) {
            *field = before;
        }
    }
}

impl Timeline {
    /// The language the open filters are drawn in.
    pub fn set_filter_lang(&mut self, lang: Lang) {
        self.filter_lang = lang;
    }

    /// The filter of block `id`, finished or current.
    pub fn filter(&self, id: BlockId) -> Option<&Filter> {
        if id == self.current.id {
            return Some(&self.current.filter);
        }
        self.block(id).map(|block| &block.filter)
    }

    /// The open filter of block `id`.
    pub fn filter_view(&self, id: BlockId) -> Option<&FilterView> {
        self.filter(id)?.view.as_ref()
    }

    /// The open filter of block `id`, when it shows: not folded, nor behind the
    /// alternate screen.
    pub fn shown_filter(&self, id: BlockId) -> Option<&Filter> {
        if self.is_folded(id) || (id == self.current.id && self.alternate) {
            return None;
        }
        self.filter(id).filter(|filter| filter.view.is_some())
    }

    /// Whether the output of block `id` can be filtered: a command which printed
    /// something, or the running one which printed a complete line, outside the
    /// alternate screen.
    pub fn filterable(&self, id: BlockId) -> bool {
        if id == self.current.id {
            return self.current_rows() > 0;
        }
        self.block(id)
            .is_some_and(|block| block.kind != BlockKind::Note && !block.output_is_empty())
    }

    /// The complete rows of output of the running command: none at the prompt or on the
    /// alternate screen.
    pub(crate) fn current_rows(&self) -> usize {
        if self.current.phase != Phase::Running || self.alternate {
            return 0;
        }
        self.current.printed
    }

    /// Opens the filter of block `id`, `columns` wide, or closes it, `live` being the
    /// terminal of the session. Returns whether it did. An opened filter replaces the
    /// structured view and unfolds its block; it shows the top of a finished output, and
    /// follows a running command.
    pub fn toggle_filter<L>(&mut self, id: BlockId, live: &Term<L>, columns: usize) -> bool {
        let lang = self.filter_lang;
        let running = id == self.current.id;
        if self.filter_view(id).is_some() {
            self.close_filter(id);
            if let Some(scroll) = self.block_scroll_mut(id) {
                *scroll = 0;
            }
            return true;
        }
        if !self.filterable(id) {
            return false;
        }
        if running {
            let input = live_lines(self, live);
            let current = &mut self.current;
            current.structured.view = None;
            current.filter.open(input, columns, lang);
            current.folded = false;
            current.scroll = 0;
        } else if let Some(block) = self.block_mut(id) {
            block.structured.view = None;
            let input = apply::logical_lines(&block.output);
            block.filter.open(input, columns, lang);
            block.folded = false;
            // Clamped to the top by the view.
            block.scroll = usize::MAX;
        }
        true
    }

    fn filter_mut(&mut self, id: BlockId) -> Option<&mut Filter> {
        if id == self.current.id {
            return Some(&mut self.current.filter);
        }
        self.block_mut(id).map(|block| &mut block.filter)
    }

    /// Closes the filter of block `id`, its steps kept.
    pub(super) fn close_filter(&mut self, id: BlockId) {
        if let Some(filter) = self.filter_mut(id) {
            filter.close();
        }
    }

    /// Hands the filter of the command which just ended, block `id`, its whole output.
    pub(super) fn finish_filter(&mut self, id: BlockId) {
        if let Some(block) = self.block_mut(id)
            && block.filter.view.is_some()
        {
            let input = apply::logical_lines(&block.output);
            block.filter.finished(input);
        }
    }

    /// The text `what` of the open filter of block `id` copies, the command written for
    /// `shell`; POSIX for a remote block, whose shell is not known. `None` when there is
    /// nothing to copy: no line shown, or no command known.
    pub fn filter_copy(&self, id: BlockId, what: FilterCopy, shell: Shell) -> Option<String> {
        let filter = self.filter(id)?;
        let result = &filter.view.as_ref()?.result;
        match what {
            FilterCopy::Result => (!result.lines.is_empty()).then(|| {
                let lines: Vec<&str> = result.lines.iter().map(|line| line.text.as_str()).collect();
                lines.join("\n")
            }),
            FilterCopy::Command => {
                let (command, host) = match self.block(id) {
                    Some(block) => (&block.command, &block.host),
                    None => (&self.current.command, &self.current.host),
                };
                let shell = if host.is_some() { Shell::Posix } else { shell };
                command::equivalent(command, &filter.steps, &result.errors, shell)
            }
        }
    }

    /// Changes the open filter of block `id` with `change`, then draws it again,
    /// `columns` wide. The steps of a finished block apply at once, and a new result is
    /// shown from its top; those of the running command are left to the `filter` thread.
    /// Returns what `change` returned, `None` without an open filter.
    pub fn change_filter<R>(
        &mut self,
        id: BlockId,
        columns: usize,
        change: impl FnOnce(&mut Filter) -> R,
    ) -> Option<R> {
        let lang = self.filter_lang;
        let running = id == self.current.id;
        let filter = self.filter_mut(id)?;
        filter.view.as_ref()?;
        let before = filter.criteria();
        let changed = change(filter);
        if running {
            let edited = filter.criteria() != before;
            filter.draw_pending(edited, columns, lang);
        } else if filter.refresh(columns, lang)
            && let Some(block) = self.block_mut(id)
        {
            block.scroll = usize::MAX;
        }
        Some(changed)
    }

    /// The requests to send to the `filter` thread for the pane `pane`, `live` being the
    /// terminal of the session: the complete lines of the running command, when it is
    /// time to read them, and the whole output of one which just ended.
    pub fn queue_filters<L>(&mut self, pane: PaneId, live: &Term<L>, now: Instant) -> Vec<Request> {
        let mut requests = Vec::new();
        for block in &mut self.blocks {
            if let Some(view) = block.filter.view.as_mut()
                && view.scan.ready(now)
                && let Some(request) = block.filter.request(pane, block.id, now)
            {
                requests.push(request);
            }
        }
        if self.current.phase != Phase::Running
            || live.mode().contains(TermMode::ALT_SCREEN)
            || !self
                .current
                .filter
                .view
                .as_mut()
                .is_some_and(|view| view.scan.ready(now))
        {
            return requests;
        }
        let input = live_lines(self, live);
        let id = self.current.id;
        if let Some(view) = self.current.filter.view.as_mut() {
            view.input = input;
        }
        requests.extend(self.current.filter.request(pane, id, now));
        requests
    }

    /// When [`Self::queue_filters`] is to be asked again, for output that arrived too
    /// soon.
    pub fn filter_due(&self) -> Option<Instant> {
        self.current.filter.view.as_ref()?.scan.due()
    }

    /// Stores what the `filter` thread found for block `id`, ignored when the block is
    /// gone, its filter closed or its steps changed since. A block scrolled up keeps its
    /// rows in place, one at its bottom follows the output. The filter is drawn again,
    /// `columns` wide. Returns whether the lines shown changed.
    pub fn set_filtered(&mut self, id: BlockId, answer: Answer, columns: usize) -> bool {
        let lang = self.filter_lang;
        let running = id == self.current.id;
        // A frozen view shows its own copy: its scroll stays.
        let frozen = self.is_frozen_on(id);
        let Some(filter) = self.filter_mut(id) else {
            return false;
        };
        let generation = filter.generation;
        let Some(view) = filter.view.as_mut() else {
            return false;
        };
        if view.requested != Some(answer.generation) {
            return false;
        }
        view.scan.answered();
        if answer.generation != generation {
            return false;
        }
        let edited = std::mem::take(&mut view.edited);
        if *view.result == answer.result {
            return false;
        }
        let changed = view.result.lines != answer.result.lines;
        let before = view.grid.screen_lines() - view.control_rows();
        view.result = Arc::new(answer.result);
        filter.draw(columns, lang);
        let after = filter
            .view
            .as_ref()
            .map_or(0, |view| view.grid.screen_lines() - view.control_rows());
        if !frozen && let Some(scroll) = self.block_scroll_mut(id) {
            if edited {
                // The top of a finished output, the end of a running one.
                *scroll = if running { 0 } else { usize::MAX };
            } else if *scroll > 0 {
                *scroll = scroll.saturating_add_signed(after as isize - before as isize);
            }
        }
        changed
    }
}

/// The complete logical lines of the running command: those above the cursor.
fn live_lines<L>(timeline: &Timeline, live: &Term<L>) -> Vec<Arc<LogicalLine>> {
    let first = view::live_part(timeline, live).0;
    let last = Line(live.grid().cursor.point.line.0 - 1);
    if last < first {
        return Vec::new();
    }
    apply::complete_lines(live.grid(), first, last)
}

#[cfg(test)]
mod tests;
