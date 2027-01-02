//! What a session does with its comparison tabs: opening, showing and closing them,
//! their keys, and the thread computing them.

use winit::event::KeyEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::input::platform::event_shortcut_key;
use crate::state::compare::{self as compare_state, CompareState};
use crate::terminal::pane;
use crate::terminal::{PaneId, UserEvent};
use crate::timeline::compare::{Comparison, compare, markable};
use crate::timeline::{BlockId, block_actions};

use super::super::Session;
use super::super::toast::ToastNotice;
use super::{Ask, Job, Jump, Scroll, Side, Source};

/// The scroll a key asks of the comparison, when no shortcut takes it.
fn scroll_of(key: &Key) -> Option<Scroll> {
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(Scroll::Lines(-1)),
        Key::Named(NamedKey::ArrowDown) => Some(Scroll::Lines(1)),
        Key::Named(NamedKey::ArrowLeft) => Some(Scroll::Sideways(-8)),
        Key::Named(NamedKey::ArrowRight) => Some(Scroll::Sideways(8)),
        Key::Named(NamedKey::PageUp) => Some(Scroll::Pages(-1)),
        Key::Named(NamedKey::PageDown) => Some(Scroll::Pages(1)),
        Key::Named(NamedKey::Home) => Some(Scroll::Top),
        Key::Named(NamedKey::End) => Some(Scroll::Bottom),
        _ => None,
    }
}

/// The difference a key asks to move to, when no shortcut takes it.
fn jump_of(key: &Key, modifiers: ModifiersState) -> Option<Jump> {
    if modifiers.control_key() || modifiers.alt_key() || modifiers.super_key() {
        return None;
    }
    match key {
        Key::Character(c) if c.eq_ignore_ascii_case("n") => Some(Jump::Next),
        Key::Character(c) if c.eq_ignore_ascii_case("p") => Some(Jump::Previous),
        _ => None,
    }
}

/// Computes `job` on a thread of its own, which sends the comparison back.
fn spawn(job: Job, proxy: EventLoopProxy<UserEvent>) {
    let thread = std::thread::Builder::new()
        .name("compare".to_owned())
        .spawn(move || {
            let comparison = compare(&job.old, &job.new, job.ignore_noise);
            // Only fails once the window is closed.
            #[expect(
                clippy::let_underscore_must_use,
                reason = "nobody is left to show the comparison"
            )]
            let _ = proxy.send_event(UserEvent::Compared(job.id, job.generation, comparison));
        });
    if let Err(error) = thread {
        log::warn!("cannot start the comparison thread: {error}");
    }
}

/// Keeps the choices made in a comparison for the next ones.
fn remember(state: CompareState) {
    if let Some(file) = compare_state::path()
        && let Err(error) = state.save(&file)
    {
        log::warn!("cannot remember the choices of the comparisons: {error}");
    }
}

impl Session {
    /// Whether a comparison covers the panes.
    pub(in crate::app) fn comparing(&self) -> bool {
        self.compares.shown().is_some()
    }

    /// Opens the comparison of the two blocks selected in the active pane.
    pub(in crate::app) fn compare_selected_blocks(&mut self) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let Some(sides) = self.workspace.pane(id).and_then(|pane| {
            let timeline = pane::lock(&pane.terminal.timeline);
            let ids = pane.block_selection.present(&timeline);
            super::sides(&timeline, id, &ids)
        }) else {
            return;
        };
        self.open_comparison(sides);
    }

    /// Shows the comparison of `sides`, computing it unless its tab is open already.
    pub(super) fn open_comparison(&mut self, sides: [Side; 2]) {
        let over = self.workspace.active_pane_id();
        self.cover_panes();
        if let Some(file) = compare_state::path() {
            self.compares.remember(CompareState::load(&file));
        }
        // Another window may have changed the choice.
        self.recompare();
        if let Some(job) = self.compares.open(sides, over) {
            spawn(job, self.proxy.clone());
        }
        self.comparison_changed();
    }

    /// The block a shortcut or a palette entry acts on in the active pane: the focused
    /// one of its selection, else its last finished one.
    fn targeted_block(&self) -> Option<(PaneId, BlockId)> {
        let id = self.workspace.active_pane_id()?;
        let pane = self.workspace.pane(id)?;
        let timeline = pane::lock(&pane.terminal.timeline);
        let block = block_actions::focused_target(&timeline, &pane.block_selection)?;
        Some((id, block))
    }

    /// Compares the targeted block with its previous run.
    pub(in crate::app) fn compare_targeted_with_previous(&mut self) {
        if let Some((_, block)) = self.targeted_block() {
            self.compare_with_previous(block);
        }
    }

    /// Compares the block `block` of the active pane with its previous run, of the pane
    /// or else of the history; a toast says there is none.
    pub(in crate::app) fn compare_with_previous(&mut self, block: BlockId) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let Some((sides, recall)) = self.workspace.pane(id).map(|pane| {
            let timeline = pane::lock(&pane.terminal.timeline);
            let sides = super::previous_sides(&timeline, id, block);
            (sides, super::recorded::recall(&timeline, id, block))
        }) else {
            return;
        };
        match (sides, recall.filter(|_| self.history_searchable())) {
            (Some(sides), _) => self.open_comparison(sides),
            (None, Some(recall)) => self.search_previous_run(recall),
            (None, None) => self.show_toast(ToastNotice::NoPreviousRun),
        }
    }

    /// Marks the targeted block to be compared with another one.
    pub(in crate::app) fn mark_targeted_for_compare(&mut self) {
        if let Some((_, block)) = self.targeted_block() {
            self.mark_for_compare(block);
        }
    }

    /// Marks the block `block` of the active pane, if it is a finished command.
    pub(in crate::app) fn mark_for_compare(&mut self, block: BlockId) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let finished = self
            .workspace
            .pane(id)
            .is_some_and(|pane| markable(&pane::lock(&pane.terminal.timeline), block));
        if finished {
            self.compares.mark(Source::Block { pane: id, block });
            self.show_toast(ToastNotice::MarkedForComparison);
        }
    }

    /// The marked block the block `block` of the pane `pane` can be compared with.
    fn marked_for(&self, pane: PaneId, block: BlockId) -> Option<Source> {
        self.compares
            .marked_for(Source::Block { pane, block }, |marked| {
                self.mark_exists(marked)
            })
    }

    /// Whether the marked block is still there.
    pub(super) fn mark_exists(&self, marked: Source) -> bool {
        match marked {
            Source::Block { pane, block } => self
                .workspace
                .pane(pane)
                .is_some_and(|pane| markable(&pane::lock(&pane.terminal.timeline), block)),
            Source::History(fingerprint) => self.compares.recorded(fingerprint).is_some(),
        }
    }

    /// Whether the block `block` of the pane `pane` can be compared with the marked one.
    pub(in crate::app) fn can_compare_with_marked(&self, pane: PaneId, block: BlockId) -> bool {
        self.marked_for(pane, block).is_some()
            && self
                .workspace
                .pane(pane)
                .is_some_and(|pane| markable(&pane::lock(&pane.terminal.timeline), block))
    }

    /// Whether the targeted block can be compared with the marked one.
    pub(in crate::app) fn targeted_can_compare_with_marked(&self) -> bool {
        self.targeted_block()
            .is_some_and(|(pane, block)| self.can_compare_with_marked(pane, block))
    }

    /// Compares the targeted block with the marked one.
    pub(in crate::app) fn compare_targeted_with_marked(&mut self) {
        if let Some((_, block)) = self.targeted_block() {
            self.compare_with_marked(block);
        }
    }

    /// Compares the block `block` of the active pane with the marked one, which is on
    /// the left when their times do not tell.
    pub(in crate::app) fn compare_with_marked(&mut self, block: BlockId) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let Some(marked) = self.marked_for(id, block) else {
            return;
        };
        let target = Source::Block { pane: id, block };
        if let (Some(marked), Some(target)) = (self.side_of(marked), self.side_of(target)) {
            self.open_comparison(super::older_first([marked, target]));
        }
    }

    /// The copy of what `source` designates, when it is still there.
    pub(super) fn side_of(&self, source: Source) -> Option<Side> {
        match source {
            Source::Block { pane: id, block } => {
                let pane = self.workspace.pane(id)?;
                super::side(&pane::lock(&pane.terminal.timeline), id, block)
            }
            Source::History(fingerprint) => self.compares.recorded(fingerprint).cloned(),
        }
    }

    /// Shows the comparison tab `index`.
    pub(in crate::app) fn show_comparison(&mut self, index: usize) {
        self.cover_panes();
        let active = self.workspace.active_pane_id();
        self.compares.show(index, active);
        self.comparison_changed();
    }

    /// Gives the panes their place back, when a comparison covers them.
    pub(in crate::app) fn leave_comparison(&mut self) {
        if self.comparing() {
            self.compares.leave();
            self.comparison_changed();
        }
    }

    /// Closes the comparison tab `index`: nothing is lost, so nothing is asked.
    pub(in crate::app) fn close_comparison(&mut self, index: usize) {
        self.compares.close(index);
        self.comparison_changed();
    }

    /// Takes the result of a comparison thread.
    pub(in crate::app) fn compared(&mut self, id: u64, generation: u64, comparison: Comparison) {
        self.compares.set_comparison(id, generation, comparison);
        self.window.request_redraw();
    }

    /// Does what a button of the shown comparison asks.
    pub(in crate::app) fn compare_asked(&mut self, ask: Ask) {
        match ask {
            Ask::View(view) => {
                let remembered = self.compares.set_view(view);
                remember(remembered);
            }
            Ask::IgnoreNoise(ignore_noise) => {
                let remembered = self.compares.set_ignore_noise(ignore_noise);
                remember(remembered);
                self.recompare();
            }
            Ask::Copy => self.copy_comparison(),
            Ask::Swap => {
                if let Some(job) = self.compares.swap() {
                    spawn(job, self.proxy.clone());
                }
            }
        }
        self.window.request_redraw();
    }

    /// Copies the shown comparison as a unified diff; a toast says it did.
    fn copy_comparison(&mut self) {
        let lang = self.lang;
        let diff = self.compares.shown_mut().and_then(|tab| tab.diff(lang));
        if self.set_clipboard(diff) {
            self.show_toast(ToastNotice::Copied);
        }
    }

    /// Computes again the comparisons made with another choice about the noise.
    fn recompare(&mut self) {
        for job in self.compares.refresh() {
            spawn(job, self.proxy.clone());
        }
    }

    /// Leaves the comparison once another pane became active.
    pub(in crate::app) fn follow_comparison(&mut self) {
        let active = self.workspace.active_pane_id();
        let workspace = &self.workspace;
        self.compares
            .follow(active, |id| workspace.pane(id).is_some());
    }

    /// Ends what is in progress on the panes before they are covered.
    fn cover_panes(&mut self) {
        self.close_hints();
        self.close_copy_mode();
        self.reset_keys();
        self.clear_composition();
    }

    /// Brings the window up to date once a comparison was shown, left or closed.
    fn comparison_changed(&mut self) {
        self.release_egui_views();
        self.update_hover(false);
        self.update_pointer();
        self.window.request_redraw();
    }

    /// Goes to the next tab of the bar, or to the previous one, comparisons included,
    /// wrapping around.
    pub(in crate::app) fn cycle_tabs(&mut self, forward: bool) {
        let bar = self.tab_bar();
        let shown: Vec<usize> = bar.tabs.iter().map(|tab| tab.index).collect();
        let Some(current) = bar.tabs.iter().position(|tab| tab.active) else {
            return;
        };
        let step = if forward { 1 } else { shown.len() - 1 };
        let index = shown[(current + step) % shown.len()];
        self.go_to_tab(index);
    }

    /// Shows the tab `index` of the bar, the comparisons following those of the
    /// workspace.
    pub(in crate::app) fn go_to_tab(&mut self, index: usize) {
        match index.checked_sub(self.workspace.tabs().len()) {
            Some(comparison) => self.show_comparison(comparison),
            None => {
                self.leave_comparison();
                self.change_tab(|workspace| workspace.select(index));
            }
        }
    }

    /// A key while a comparison covers the panes: sequences, modes and shortcuts run as
    /// usual, the arrows and the paging keys scroll it, `n` and `p` move to the next and
    /// previous differences. Nothing reaches a program. Returns whether the key did
    /// something.
    pub(in crate::app) fn comparison_key(
        &mut self,
        event: &KeyEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        if let Some(used) = self.route_key(event, event_loop) {
            return used;
        }
        let modifiers = self.modifiers;
        let key = event_shortcut_key(event, modifiers);
        if let Some(binding) = self
            .keybindings
            .binding(&key, event.physical_key, modifiers)
            .cloned()
        {
            self.run_binding(binding, event_loop);
            return true;
        }
        let Some(tab) = self.compares.shown_mut() else {
            return false;
        };
        let mut used = true;
        if let Some(scroll) = scroll_of(&event.logical_key) {
            tab.scroll = Some(scroll);
        } else if let Some(jump) = jump_of(&key, modifiers) {
            tab.jump = Some(jump);
        } else {
            used = false;
        }
        self.window.request_redraw();
        used
    }
}

#[cfg(test)]
mod tests;
