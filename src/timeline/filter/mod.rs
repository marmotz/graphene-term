//! The filter of a block: chained text and jq steps applied to its output, shown in
//! place of it under one row per step. The output itself is left untouched.
//!
//! The text steps of a finished block apply at once. Those of a running command, and
//! every chain with a jq step, apply on the `filter` thread ([`worker`]): to the complete
//! lines of a running command as they arrive, at the pace of [`LiveScan`], and each time
//! the steps change. When the command ends, the thread applies them once more to the
//! whole output.
//!
//! A JSON result opens in the structured view, which stands in for the filter until it
//! is closed.

pub mod apply;
pub mod command;
pub mod jq;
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
use crate::timeline::filter::apply::{FilterResult, LogicalLine, Note};
use crate::timeline::filter::command::Shell;
use crate::timeline::filter::render::{Action, Drawing, Zone};
use crate::timeline::filter::worker::{Answer, Request};
use crate::timeline::live_scan::LiveScan;
use crate::timeline::structured::render::filter_offset;
use crate::timeline::structured::tree::Node;
use crate::timeline::structured::{Data, Detection, Format};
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

/// A step running a jq program on JSON.
#[derive(Debug, Clone, Default)]
pub struct JqStep {
    pub program: LineEdit,
}

/// A step of a filter.
#[derive(Debug, Clone)]
pub enum Step {
    Text(TextStep),
    Jq(JqStep),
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
    Jq {
        program: String,
    },
}

impl Step {
    pub fn criteria(&self) -> Criteria {
        match self {
            Step::Text(step) => Criteria::Text {
                pattern: step.pattern.text().to_owned(),
                regex: step.regex,
                case: step.case,
                mode: step.mode,
                before: step.before(),
                after: step.after(),
            },
            Step::Jq(step) => Criteria::Jq {
                program: step.program.text().to_owned(),
            },
        }
    }

    /// The fields of the step, in the order `Tab` goes through them.
    fn fields(&self) -> &'static [Field] {
        match self {
            Step::Text(_) => &[Field::Pattern, Field::Before, Field::After],
            Step::Jq(_) => &[Field::Program],
        }
    }

    fn field(&self, field: Field) -> Option<&LineEdit> {
        match (self, field) {
            (Step::Text(step), Field::Pattern) => Some(&step.pattern),
            (Step::Text(step), Field::Before) => Some(&step.before),
            (Step::Text(step), Field::After) => Some(&step.after),
            (Step::Jq(step), Field::Program) => Some(&step.program),
            _ => None,
        }
    }

    fn field_mut(&mut self, field: Field) -> Option<&mut LineEdit> {
        match (self, field) {
            (Step::Text(step), Field::Pattern) => Some(&mut step.pattern),
            (Step::Text(step), Field::Before) => Some(&mut step.before),
            (Step::Text(step), Field::After) => Some(&mut step.after),
            (Step::Jq(step), Field::Program) => Some(&mut step.program),
            _ => None,
        }
    }
}

/// A field of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Pattern,
    Before,
    After,
    Program,
}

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
    /// The view set aside while the structured view shows its JSON result.
    stash: Option<FilterView>,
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
    /// Whether `+ jq` is offered: the output of the block is JSON.
    offers_jq: bool,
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
    /// first time, the last field having the keyboard. With a jq step, the lines show
    /// as they are until the `filter` thread answers.
    fn open(&mut self, input: Vec<Arc<LogicalLine>>, columns: usize, lang: Lang, offers_jq: bool) {
        if self.steps.is_empty() {
            self.steps.push(Step::Text(TextStep::new()));
        }
        self.focus = self.first_field(self.steps.len() - 1);
        // An answer still on its way was asked for an earlier view.
        self.generation += 1;
        self.stash = None;
        let mut scan = LiveScan::default();
        let result = if self.has_jq() {
            scan.invalidate();
            FilterResult::unapplied(&input, self.steps.len())
        } else {
            apply::apply(&input, &self.steps)
        };
        let Drawing { grid, controls } =
            render::draw(&self.steps, self.focus, &result, offers_jq, columns, lang);
        self.view = Some(FilterView {
            grid,
            controls,
            input,
            result: Arc::new(result),
            lang,
            offers_jq,
            scan,
            requested: None,
            edited: false,
        });
    }

    /// Shows again the view set aside for the structured view, over the lines `input`,
    /// which are applied anew. Returns whether there was one.
    fn restore(&mut self, input: Vec<Arc<LogicalLine>>, columns: usize, lang: Lang) -> bool {
        let Some(mut view) = self.stash.take() else {
            return false;
        };
        view.input = input;
        // An answer which arrived meanwhile was dropped.
        view.scan = LiveScan::default();
        view.scan.invalidate();
        view.requested = None;
        self.view = Some(view);
        self.draw(columns, lang);
        true
    }

    fn close(&mut self) {
        self.view = None;
        self.stash = None;
        self.focus = None;
    }

    /// Sets the view aside, to be restored when the structured view closes.
    fn set_aside(&mut self) {
        self.stash = self.view.take();
        self.focus = None;
    }

    pub fn has_jq(&self) -> bool {
        self.steps.iter().any(|step| matches!(step, Step::Jq(_)))
    }

    /// The first field of the step `index`.
    fn first_field(&self, index: usize) -> Option<Focus> {
        let field = *self.steps.get(index)?.fields().first()?;
        Some(Focus { step: index, field })
    }

    /// The data of the result, when a jq step gave it and it is JSON: a single object or
    /// array, or several values shown as an array. With it, its text.
    fn json_result(&self) -> Option<(Format, Arc<Data>, String)> {
        let result = &self.view.as_ref()?.result;
        let applied = self.steps.iter().enumerate().any(|(index, step)| {
            matches!(step, Step::Jq(step) if !step.program.text().trim().is_empty())
                && result.errors.get(index).is_none_or(Option::is_none)
                && !matches!(
                    result.notes.get(index),
                    Some(Some(Note::NotJson | Note::Waiting))
                )
        });
        if !applied {
            return None;
        }
        let lines: Vec<&str> = result.lines.iter().map(|line| line.text.as_str()).collect();
        let text = lines.join("\n");
        let truncated = result.notes.contains(&Some(Note::Truncated));
        let mut values = Vec::new();
        for value in serde_json::Deserializer::from_str(&text).into_iter::<Node>() {
            match value {
                Ok(value) => values.push(value),
                // The last value of a truncated result is incomplete.
                Err(_) if truncated => break,
                Err(_) => return None,
            }
        }
        let (format, node) = match values.len() {
            0 => return None,
            1 => (Format::Json, values.pop()?),
            _ => (Format::JsonLines, Node::Array(values)),
        };
        matches!(node, Node::Array(_) | Node::Object(_))
            .then(|| (format, Arc::new(Data::Tree(node)), text))
    }

    /// Offers `+ jq` or not, as the output of the block was found JSON.
    pub(super) fn offer_jq(&mut self, offers_jq: bool) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if view.offers_jq != offers_jq {
            view.offers_jq = offers_jq;
            let (columns, lang) = (view.grid.columns(), view.lang);
            self.draw(columns, lang);
        }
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
        let Drawing { grid, controls } = render::draw(
            &self.steps,
            self.focus,
            &view.result,
            view.offers_jq,
            columns,
            lang,
        );
        view.grid = grid;
        view.controls = controls;
    }

    /// Draws the controls after a change of the steps, whose result the `filter` thread
    /// is left to compute when `edited`: the result held stays until then.
    fn draw_pending(&mut self, edited: bool, columns: usize, lang: Lang) {
        if edited && let Some(view) = self.view.as_mut() {
            view.edited = true;
            view.scan.invalidate();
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
    fn request(
        &mut self,
        pane: PaneId,
        block: BlockId,
        running: bool,
        now: Instant,
    ) -> Option<Request> {
        let view = self.view.as_mut()?;
        let lines = view.scan.send(view.input.clone(), now)?;
        view.requested = Some(self.generation);
        Some(Request {
            pane,
            block,
            generation: self.generation,
            lines,
            steps: self.steps.clone(),
            running,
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
                    if matches!(focus.field, Field::Pattern | Field::Program) {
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
            Action::AddJq => self.add_jq(),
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
        self.focus = self
            .focus
            .or_else(|| last.and_then(|last| self.first_field(step.min(last))));
    }

    /// Adds an empty text step, whose pattern takes the keyboard.
    pub fn add_text(&mut self) {
        self.add(Step::Text(TextStep::new()));
    }

    /// Adds an empty jq step, whose program takes the keyboard.
    pub fn add_jq(&mut self) {
        self.add(Step::Jq(JqStep::default()));
    }

    fn add(&mut self, step: Step) {
        self.steps.push(step);
        self.focus = self.first_field(self.steps.len() - 1);
    }

    fn remove(&mut self, index: usize) {
        if index >= self.steps.len() {
            return;
        }
        self.steps.remove(index);
        // The errors shown stay on their steps until the next result.
        if let Some(view) = self.view.as_mut() {
            Arc::make_mut(&mut view.result).remove_step(index);
        }
        self.focus = self.focus.and_then(|focus| {
            if focus.step < index {
                return Some(focus);
            }
            let step = focus.step.saturating_sub(1);
            let kept = self.steps.get(step)?.fields().contains(&focus.field);
            if kept {
                Some(Focus { step, ..focus })
            } else {
                self.first_field(step)
            }
        });
    }

    /// Gives the keyboard to the next field, the previous one with `back`.
    pub fn next_field(&mut self, back: bool) {
        let fields: Vec<Focus> = self
            .steps
            .iter()
            .enumerate()
            .flat_map(|(step, kind)| {
                kind.fields()
                    .iter()
                    .map(move |&field| Focus { step, field })
            })
            .collect();
        let Some(focus) = self.focus.filter(|_| !fields.is_empty()) else {
            return;
        };
        let at = fields.iter().position(|field| *field == focus).unwrap_or(0);
        let count = fields.len();
        self.focus = Some(fields[(at + if back { count - 1 } else { 1 }) % count]);
        if let Some(field) = self.focused_mut() {
            field.select_all();
        }
    }

    /// The field which has the keyboard.
    pub fn focused(&self) -> Option<&LineEdit> {
        let focus = self.focus?;
        self.steps.get(focus.step)?.field(focus.field)
    }

    fn focused_mut(&mut self) -> Option<&mut LineEdit> {
        let focus = self.focus?;
        self.steps.get_mut(focus.step)?.field_mut(focus.field)
    }

    /// Edits the field which has the keyboard with `edit`. A number field keeps its
    /// digits only.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        let number = self
            .focus
            .is_some_and(|focus| matches!(focus.field, Field::Before | Field::After));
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
        let offers_jq = self.offers_jq(id);
        if running {
            let input = live_lines(self, live);
            let current = &mut self.current;
            current.structured.view = None;
            if !current.filter.restore(input.clone(), columns, lang) {
                current.filter.open(input, columns, lang, offers_jq);
            }
            current.folded = false;
            current.scroll = 0;
        } else if let Some(block) = self.block_mut(id) {
            block.structured.view = None;
            let input = apply::logical_lines(&block.output);
            if !block.filter.restore(input.clone(), columns, lang) {
                block.filter.open(input, columns, lang, offers_jq);
            }
            block.folded = false;
            // Clamped to the top by the view.
            block.scroll = usize::MAX;
        }
        true
    }

    /// Whether the output of block `id` is JSON, on which a jq step can be added.
    fn offers_jq(&self, id: BlockId) -> bool {
        self.structured(id).is_some_and(|structured| {
            matches!(
                structured.detection,
                Detection::Found(Format::Json | Format::JsonLines, ..)
            )
        })
    }

    /// Draws the filter of block `id` again after its format was detected.
    pub(super) fn offer_jq(&mut self, id: BlockId) {
        let offers_jq = self.offers_jq(id);
        if let Some(filter) = self.filter_mut(id) {
            filter.offer_jq(offers_jq);
        }
    }

    /// Sets the filter of block `id` aside when its result is JSON, which the structured
    /// view is to show: the format, the data and the text of the result.
    pub(super) fn set_filter_aside(&mut self, id: BlockId) -> Option<(Format, Arc<Data>, String)> {
        let filter = self.filter_mut(id)?;
        let result = filter.json_result()?;
        filter.set_aside();
        Some(result)
    }

    /// Shows again the filter of block `id` set aside by [`Self::set_filter_aside`],
    /// `columns` wide. The lines of a running command are read again by
    /// [`Self::queue_filters`].
    pub(super) fn restore_filter(&mut self, id: BlockId, columns: usize) {
        let lang = self.filter_lang;
        if id == self.current.id {
            let input = self
                .current
                .filter
                .stash
                .as_ref()
                .map(|view| view.input.clone());
            if let Some(input) = input {
                self.current.filter.restore(input, columns, lang);
            }
        } else if let Some(block) = self.block_mut(id)
            && block.filter.stash.is_some()
        {
            let input = apply::logical_lines(&block.output);
            block.filter.restore(input, columns, lang);
        }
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
    /// `columns` wide. The text steps of a finished block apply at once, and a new result
    /// is shown from its top; those of the running command, and every chain with a jq
    /// step, are left to the `filter` thread.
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
        let edited = filter.criteria() != before;
        // Answers asked for other steps are outdated.
        if edited {
            filter.generation += 1;
        }
        if running || filter.has_jq() {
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
                && let Some(request) = block.filter.request(pane, block.id, false, now)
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
        requests.extend(self.current.filter.request(pane, id, true, now));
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
        let mut result = answer.result;
        // A jq step waiting for the rest of its input keeps the last result.
        let waiting = result.waiting();
        if waiting {
            result.lines.clone_from(&view.result.lines);
        }
        let edited = !waiting && std::mem::take(&mut view.edited);
        if *view.result == result {
            return false;
        }
        let changed = view.result.lines != result.lines;
        let before = view.grid.screen_lines() - view.control_rows();
        view.result = Arc::new(result);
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
