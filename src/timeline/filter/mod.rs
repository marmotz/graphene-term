//! The filter of a finished block: chained text steps applied to its output, shown in
//! place of it under one row per step. The output itself is left untouched.

pub mod apply;
pub mod command;
pub mod render;

use std::sync::Arc;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::Term;

use crate::i18n::Lang;
use crate::input::line_edit::LineEdit;
use crate::timeline::filter::apply::{FilterResult, LogicalLine};
use crate::timeline::filter::command::Shell;
use crate::timeline::filter::render::{Action, Drawing, Zone};
use crate::timeline::structured::render::filter_offset;
use crate::timeline::{BlockId, BlockKind, Timeline};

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
}

/// An open filter, drawn.
pub struct FilterView {
    /// The controls, then the result.
    pub grid: Term<VoidListener>,
    /// The zones of each row of the controls.
    pub controls: Vec<Vec<Zone>>,
    /// The logical lines of the output.
    input: Vec<Arc<LogicalLine>>,
    pub result: Arc<FilterResult>,
    lang: Lang,
}

impl FilterView {
    /// The rows of the grid taken by the controls.
    pub fn control_rows(&self) -> usize {
        self.controls.len()
    }
}

impl Filter {
    /// Opens the filter over `output`, `columns` wide: with one empty step the first
    /// time, the last pattern having the keyboard.
    fn open(&mut self, output: &Term<VoidListener>, columns: usize, lang: Lang) {
        if self.steps.is_empty() {
            self.steps.push(Step::Text(TextStep::new()));
        }
        self.focus = Some(Focus {
            step: self.steps.len() - 1,
            field: Field::Pattern,
        });
        let input = apply::logical_lines(output);
        let result = Arc::new(apply::apply(&input, &self.steps));
        let Drawing { grid, controls } =
            render::draw(&self.steps, self.focus, &result, columns, lang);
        self.view = Some(FilterView {
            grid,
            controls,
            input,
            result,
            lang,
        });
    }

    fn close(&mut self) {
        self.view = None;
        self.focus = None;
    }

    /// Applies the steps and draws again. Returns whether the result changed.
    fn refresh(&mut self, columns: usize, lang: Lang) -> bool {
        let Some(view) = self.view.as_mut() else {
            return false;
        };
        let result = apply::apply(&view.input, &self.steps);
        let changed = *view.result != result;
        if changed {
            view.result = Arc::new(result);
        }
        view.lang = lang;
        let Drawing { grid, controls } =
            render::draw(&self.steps, self.focus, &view.result, columns, lang);
        view.grid = grid;
        view.controls = controls;
        changed
    }

    /// Draws again when the width or the language changed. Returns whether it did.
    pub(super) fn redraw(&mut self, columns: usize, lang: Lang) -> bool {
        let stale = self
            .view
            .as_ref()
            .is_some_and(|view| view.grid.columns() != columns.max(2) || view.lang != lang);
        if stale {
            self.refresh(columns, lang);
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

    /// The filter of the finished block `id`.
    pub fn filter(&self, id: BlockId) -> Option<&Filter> {
        self.block(id).map(|block| &block.filter)
    }

    /// The open filter of block `id`.
    pub fn filter_view(&self, id: BlockId) -> Option<&FilterView> {
        self.filter(id)?.view.as_ref()
    }

    /// The open filter of block `id`, when it shows: not folded.
    pub fn shown_filter(&self, id: BlockId) -> Option<&Filter> {
        if self.is_folded(id) {
            return None;
        }
        self.filter(id).filter(|filter| filter.view.is_some())
    }

    /// Whether the output of block `id` can be filtered: a finished command which
    /// printed something.
    pub fn filterable(&self, id: BlockId) -> bool {
        self.block(id)
            .is_some_and(|block| block.kind != BlockKind::Note && !block.output_is_empty())
    }

    /// Opens the filter of block `id`, `columns` wide, or closes it. Returns whether it
    /// did. An opened filter replaces the structured view, unfolds its block and shows
    /// its top.
    pub fn toggle_filter(&mut self, id: BlockId, columns: usize) -> bool {
        if !self.filterable(id) {
            return false;
        }
        let lang = self.filter_lang;
        let Some(block) = self.block_mut(id) else {
            return false;
        };
        if block.filter.view.is_some() {
            block.filter.close();
            block.scroll = 0;
            return true;
        }
        block.structured.view = None;
        block.filter.open(&block.output, columns, lang);
        block.folded = false;
        // Clamped to the top by the view.
        block.scroll = usize::MAX;
        true
    }

    /// Closes the filter of block `id`, its steps kept.
    pub(super) fn close_filter(&mut self, id: BlockId) {
        if let Some(block) = self.block_mut(id) {
            block.filter.close();
        }
    }

    /// The text `what` of the open filter of block `id` copies, the command written for
    /// `shell`; POSIX for a remote block, whose shell is not known. `None` when there is
    /// nothing to copy: no line shown, or no command known.
    pub fn filter_copy(&self, id: BlockId, what: FilterCopy, shell: Shell) -> Option<String> {
        let block = self.block(id)?;
        let result = &block.filter.view.as_ref()?.result;
        match what {
            FilterCopy::Result => (!result.lines.is_empty()).then(|| {
                let lines: Vec<&str> = result.lines.iter().map(|line| line.text.as_str()).collect();
                lines.join("\n")
            }),
            FilterCopy::Command => {
                let shell = if block.host.is_some() {
                    Shell::Posix
                } else {
                    shell
                };
                command::equivalent(&block.command, &block.filter.steps, &result.errors, shell)
            }
        }
    }

    /// Changes the open filter of block `id` with `change`, then applies and draws it
    /// again, `columns` wide. A new result is shown from its top. Returns what `change`
    /// returned, `None` without an open filter.
    pub fn change_filter<R>(
        &mut self,
        id: BlockId,
        columns: usize,
        change: impl FnOnce(&mut Filter) -> R,
    ) -> Option<R> {
        let lang = self.filter_lang;
        let block = self.block_mut(id)?;
        block.filter.view.as_ref()?;
        let changed = change(&mut block.filter);
        if block.filter.refresh(columns, lang) {
            block.scroll = usize::MAX;
        }
        Some(changed)
    }
}

#[cfg(test)]
mod tests;
