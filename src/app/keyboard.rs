//! Key presses and the actions they run.

use crate::theme::tab_color::{TabColor, TabColorChoice};
use std::time::Instant;

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{Ime, KeyEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use crate::assistant::Action as Asked;
use crate::easter_eggs::honeycomb::Honeycomb;
use crate::input::ime;
use crate::input::keybindings::{Binding, Command};
use crate::input::keyboard_protocol::{KeyInput, SentKeys};
use crate::input::line_edit::{self, FieldKey, LineEdit};
use crate::input::platform::{Platform, event_shortcut_key};
use crate::input::{self, Action, Delivery, input_editor};
use crate::platform::clipboard;
use crate::renderer::chrome::context_menu::BlockTarget;
use crate::renderer::chrome::dialog::Target;
use crate::search::pane_search::{self, BarContext, BarKey};
use crate::settings::OpenRequest;
use crate::terminal::PaneId;
use crate::terminal::pane::{Hold, Pane};
use crate::timeline::block_actions::{Direction, Part};
use crate::workspace::RESIZE_STEP_CELLS;
use crate::workspace::tree::Axis;

use crate::renderer::chrome::dialog::{ReplaceLayout, SshModeRequest};

use super::key_state::Routed;
use super::tmux_actions::TmuxAction;
use super::{Overlay, Session};

impl Session {
    #[expect(clippy::too_many_lines, reason = "one arm per action")]
    pub(super) fn run_action(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        if let Some(pane) = self.workspace.active_pane() {
            let page = pane.page_lines();
            match action {
                Action::ScrollPageUp => self.tips.scrolled(page as isize, page),
                Action::ScrollPageDown | Action::ScrollToBottom => self.tips.scrolled(-1, page),
                Action::ScrollLineUp => self.tips.scrolled(1, page),
                Action::ScrollLineDown => self.tips.scrolled(-1, page),
                _ => {}
            }
        }
        if self.comparing() && !action.acts_while_comparing() {
            return;
        }
        match action {
            Action::NewWindow => self.new_window(),
            Action::CompareBlocks => self.compare_selected_blocks(),
            Action::ComparePrevious => self.compare_targeted_with_previous(),
            Action::MarkForCompare => self.mark_targeted_for_compare(),
            Action::CompareWithMarked => self.compare_targeted_with_marked(),
            Action::ToggleFullscreen => self.toggle_fullscreen(),
            Action::TogglePresentationMode => self.toggle_presentation_mode(),
            Action::ReopenClosed => self.reopen_closed(),
            Action::NewTab => self.new_tab(),
            Action::CloseTab => {
                if let Some(shown) = self.compares.shown() {
                    self.close_comparison(shown);
                } else if let Some(target) =
                    Target::tab(&self.workspace, self.workspace.active_index())
                {
                    self.request_close(target, event_loop);
                }
            }
            Action::Quit => self.request_close(Target::Window, event_loop),
            Action::QuitQuickTerminal => {
                if self.quick {
                    self.request_close(Target::QuickTerminal, event_loop);
                }
            }
            Action::Restart => self.restart_from_action(event_loop),
            Action::CommandPalette => self.open_palette(),
            Action::Snippets => self.open_snippets(),
            Action::OpenSettings => self.settings_requested = Some(OpenRequest::default()),
            Action::CreateTrigger => {
                if let Some(pattern) = self.workspace.active_pane().and_then(Pane::trigger_pattern)
                {
                    self.settings_requested = Some(OpenRequest::new_trigger(pattern));
                }
            }
            Action::ToggleHelp => self.toggle_help(),
            Action::ToggleAssistant => self.toggle_assistant(),
            Action::AssistantExplain => self.ask_about(Asked::Explain, None),
            Action::AssistantFix => self.ask_about(Asked::Fix, None),
            Action::AssistantSuggest => self.ask_about(Asked::Suggest, None),
            Action::ShowShortcuts => self.toggle_shortcuts(),
            Action::ShowWelcome => self.show_welcome(),
            Action::ShowOnboarding => self.open_onboarding(),
            Action::Changelog => self.show_changelog(None),
            Action::NextTab if !self.compares.tabs().is_empty() => self.cycle_tabs(true),
            Action::PreviousTab if !self.compares.tabs().is_empty() => self.cycle_tabs(false),
            Action::NextTab => self.change_tab(|workspace| {
                workspace.next();
                true
            }),
            Action::PreviousTab => self.change_tab(|workspace| {
                workspace.previous();
                true
            }),
            Action::MoveTabLeft => self.change_tab(|workspace| workspace.move_active_tab(-1)),
            Action::MoveTabRight => self.change_tab(|workspace| workspace.move_active_tab(1)),
            Action::MoveTabToNewWindow => {
                self.move_tab_away(self.workspace.active_index(), None, None, event_loop);
            }
            Action::MoveTabToWindow => self.open_move_list(),
            Action::GoToTab(number) => {
                self.go_to_tab(usize::from(number).saturating_sub(1));
            }
            Action::SplitRight => self.split(Axis::Horizontal),
            Action::SplitDown => self.split(Axis::Vertical),
            Action::ClosePane => {
                if let Some(id) = self.workspace.active_pane_id() {
                    self.request_close(Target::Pane(id), event_loop);
                }
            }
            Action::FocusPane(direction) => {
                if let Some(id) = self.workspace.neighbour(direction, self.geometry()) {
                    self.focus_pane(id);
                }
            }
            Action::NextPane => {
                if let Some(id) = self.workspace.next_pane() {
                    self.focus_pane(id);
                }
            }
            Action::PreviousPane => {
                if let Some(id) = self.workspace.previous_pane() {
                    self.focus_pane(id);
                }
            }
            Action::ResizePane(direction) => {
                let geometry = self.geometry();
                if self
                    .workspace
                    .resize_active(direction, RESIZE_STEP_CELLS, geometry)
                {
                    self.relayout();
                } else if let Some(size) = self.workspace.tmux_resize(direction, RESIZE_STEP_CELLS)
                {
                    self.act_on_tmux(size.pane, &TmuxAction::Resize(size));
                }
            }
            Action::ToggleZoom => self.toggle_zoom(),
            Action::ToggleBroadcastAll => {
                if self.workspace.toggle_broadcast_all() {
                    self.window.request_redraw();
                }
            }
            Action::OpenHistory => self.open_history(),
            Action::TogglePanePrivate => self.toggle_pane_private(),
            Action::ToggleTabPrivate => self.toggle_tab_private(),
            Action::EqualisePanes => self.equalise(),
            Action::DetachPane => self.detach_active_pane(),
            Action::RenameTab => self.open_rename_tab(self.workspace.active_index()),
            Action::TabIcon(icon) => self.set_tab_icon(self.workspace.active_index(), icon),
            Action::TabColor(choice) => {
                let index = self.workspace.active_index();
                match choice {
                    TabColorChoice::Named(named) => {
                        self.set_tab_color(index, Some(TabColor::Named(named)));
                    }
                    TabColorChoice::Custom => self.open_tab_color(index),
                    TabColorChoice::Default => self.set_tab_color(index, None),
                }
            }
            Action::NewTabGroup => self.open_new_group(self.workspace.active_index()),
            Action::RemoveTabFromGroup => {
                self.remove_tab_from_group(self.workspace.active_index());
            }
            Action::RenameTabGroup => {
                if let Some(id) = self.active_group() {
                    self.open_rename_group(id);
                }
            }
            Action::CollapseTabGroup => {
                if let Some(id) = self.active_group() {
                    self.set_group_collapsed(id, true);
                }
            }
            Action::UngroupTabs => {
                if let Some(id) = self.active_group() {
                    self.ungroup(id);
                }
            }
            Action::TabGroupColor(color) => {
                if let Some(id) = self.active_group() {
                    match color {
                        Some(named) => self.set_group_color(id, TabColor::Named(named)),
                        None => self.open_group_color(id),
                    }
                }
            }
            Action::NameBookmark => {
                if let Some(block) = self
                    .workspace
                    .active_pane()
                    .and_then(|pane| pane.bookmark_name_target())
                {
                    self.open_name_bookmark(block);
                }
            }
            Action::ListBookmarks => self.open_bookmarks(),
            Action::Copy => self.copy(),
            Action::Hints => self.open_hints(),
            Action::CopyMode => self.open_copy_mode(),
            Action::CopyMove(motion) => self.move_copy_cursor(motion),
            Action::CopySelect(kind) => self.select_copy(kind),
            Action::CopyExtend(arrow) => self.extend_copy_selection(arrow),
            Action::Paste => self.paste(),
            Action::FontSizeIncrease => self.step_active_pane_font(1.0),
            Action::FontSizeDecrease => self.step_active_pane_font(-1.0),
            Action::FontSizeReset => {
                if let Some(id) = self.workspace.active_pane_id() {
                    self.set_pane_font_offset(id, 0.0);
                }
            }
            Action::FontSizeResetAll => self.reset_all_pane_fonts(),
            Action::CopyCommand => self.copy_block_part(Part::Command),
            Action::CopyOutput => self.copy_block_part(Part::Output),
            Action::ExportBlock => self.open_export(BlockTarget::Selection),
            Action::RerunBlock => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.rerun_block(pane, None);
                }
            }
            Action::SshReconnect => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.reconnect(pane);
                }
            }
            Action::WatchBlock => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.open_watch_box(pane, None);
                }
            }
            Action::StopWatch => {
                if let Some(pane) = self.workspace.active_pane_id() {
                    self.stop_watch(pane);
                }
            }
            _ => {
                if let Some(pane) = self.workspace.active_pane_mut() {
                    run_pane_action(pane, action);
                }
            }
        }
    }

    pub(super) fn key_press(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) {
        // winit sends no key during a composition; one that comes anyway belongs to the
        // input method, not to the terminal.
        if self.ime.is_composing() {
            return;
        }
        let consumed = self.dispatch_key(event, event_loop);
        self.record_key(event, consumed);
    }

    /// Gives a key press to what has the keyboard. Returns whether a shortcut, a
    /// sequence or a mode took it.
    #[expect(
        clippy::too_many_lines,
        reason = "key handlers tried in priority order"
    )]
    fn dispatch_key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) -> bool {
        self.reset_blink();
        // The one line fields of the overlays copy, cut and paste.
        if matches!(
            self.overlay,
            Some(
                Overlay::Palette { .. }
                    | Overlay::Name(_)
                    | Overlay::SnippetPopup(_)
                    | Overlay::History(_)
                    | Overlay::Watch(_)
            )
        ) {
            let key = event_shortcut_key(event, self.modifiers);
            let action = self
                .keybindings
                .action(&key, event.physical_key, self.modifiers);
            let op = line_edit::classify(
                &key,
                event.physical_key,
                self.modifiers,
                action,
                self.keybindings.platform(),
            );
            if op != FieldKey::Edit {
                self.overlay_field_key(op);
                return false;
            }
        }
        // While an overlay is open, keys go to it only.
        match &mut self.overlay {
            Some(Overlay::Confirm(confirm)) => {
                match confirm.key(&event.logical_key) {
                    Some(answer) => self.answer_dialog(answer, event_loop),
                    // "Don't ask again" may have been toggled.
                    None => self.window.request_redraw(),
                }
                return false;
            }
            Some(Overlay::SshMode(_)) => {
                if let Some(answer) = SshModeRequest::key(&event.logical_key) {
                    self.answer_dialog(answer, event_loop);
                }
                return false;
            }
            Some(Overlay::Guard(request)) => {
                match request.key(&event.logical_key) {
                    Some(answer) => self.answer_dialog(answer, event_loop),
                    // The focus or the box may have changed.
                    None => self.window.request_redraw(),
                }
                return false;
            }
            Some(Overlay::Palette { palette, .. }) => {
                match palette.key(&event.logical_key, event.text.as_deref(), self.modifiers) {
                    Some(outcome) => self.palette_outcome(outcome, event_loop),
                    None => self.window.request_redraw(),
                }
                return false;
            }
            Some(Overlay::RerunDirectory(request)) => {
                if let Some(answer) = request.key(&event.logical_key) {
                    self.answer_dialog(answer, event_loop);
                }
                return false;
            }
            Some(Overlay::ReplaceLayout(_)) => {
                if let Some(answer) = ReplaceLayout::key(&event.logical_key) {
                    self.answer_dialog(answer, event_loop);
                }
                return false;
            }
            Some(Overlay::Name(rename)) => {
                match rename.key(&event.logical_key, event.text.as_deref(), self.modifiers) {
                    Some(outcome) => self.name_box_outcome(outcome),
                    None => self.window.request_redraw(),
                }
                return false;
            }
            Some(Overlay::Watch(watch)) => {
                let outcome = watch.key(
                    &event.logical_key,
                    event.text.as_deref(),
                    self.modifiers,
                    super::watch::is_directory,
                );
                match outcome {
                    Some(outcome) => self.watch_box_outcome(outcome),
                    None => self.window.request_redraw(),
                }
                return false;
            }
            Some(Overlay::SnippetPopup(fill)) => {
                match fill.key(
                    &event.logical_key,
                    event.text.as_deref(),
                    self.modifiers,
                    Platform::current(),
                ) {
                    Some(outcome) => self.snippet_popup_outcome(outcome),
                    None => self.window.request_redraw(),
                }
                return false;
            }
            Some(Overlay::Menu(_)) => {
                if self.hints.menu.is_some() && self.hint_menu_key(event) {
                    return false;
                }
                let Some(Overlay::Menu(menu)) = &mut self.overlay else {
                    return false;
                };
                if let Some(outcome) = menu.key(&event.logical_key, event.text.as_deref()) {
                    self.menu_outcome(outcome, event_loop);
                } else {
                    self.window.request_redraw();
                }
                return false;
            }
            Some(Overlay::Art) => {
                if matches!(
                    event.logical_key,
                    Key::Named(NamedKey::Escape | NamedKey::Enter)
                ) {
                    self.close_art();
                }
                return false;
            }
            Some(Overlay::History(window)) => {
                let asked = window.key(
                    &event.logical_key,
                    event.text.as_deref(),
                    self.modifiers,
                    Platform::current(),
                );
                match asked {
                    Some(ask) => self.history_ask(ask),
                    None => self.window.request_redraw(),
                }
                return false;
            }
            // Their keys go to the egui layer: see `egui_window_event`.
            Some(Overlay::Export(_) | Overlay::Onboarding(_)) => return false,
            None => {}
        }
        // While a pane is dragged, `Escape` cancels the drag and no other key acts, so
        // nothing changes the workspace under it.
        if self.pane_dragging() {
            if event.logical_key == Key::Named(NamedKey::Escape) {
                self.cancel_pane_drag();
            }
            return false;
        }
        // Nothing of the panes is reached under a comparison.
        if self.comparing() {
            return self.comparison_key(event, event_loop);
        }
        // `-E`: once the program ended, any key but a modifier alone closes the pane,
        // shortcuts included.
        if let Some(id) = self.workspace.active_pane_id()
            && self
                .workspace
                .active_pane()
                .is_some_and(|pane| pane.hold == Hold::Waiting)
            && closes_hold(&event.logical_key)
        {
            self.close_pane(id, event_loop);
            return false;
        }
        // The hint mode takes every key: none reaches the program or a shortcut.
        if self.hint_press(event) {
            return true;
        }
        // Sequences and modes: what they take never reaches the search bar, the editor
        // or the program, so it is not broadcast and owes no release.
        // In copy mode, the search bar it opened has the keys first.
        if !self.copy_search_focused()
            && let Some(used) = self.route_key(event, event_loop)
        {
            return used;
        }
        if self.search_key(event, event_loop) {
            return false;
        }
        if self.filter_key(event, event_loop) {
            return false;
        }
        let modifiers = self.modifiers;
        self.watch_konami(&event.logical_key, modifiers);
        let key = event_shortcut_key(event, modifiers);
        let binding = self
            .keybindings
            .binding(&key, event.physical_key, modifiers)
            .cloned();
        let action = match &binding {
            Some(Binding::Action(action)) => Some(*action),
            _ => None,
        };
        // With several panes, the pane focus wins over the editor's `Ctrl+Shift+Arrow`.
        if let Some(action @ Action::FocusPane(_)) = action
            && self
                .workspace
                .active_tab()
                .is_some_and(|tab| !tab.is_single())
        {
            self.tips.shortcut_used(action);
            self.run_action(action, event_loop);
            return true;
        }
        // The active pane decides whether the key is a shortcut (run once, never
        // broadcast); otherwise every target types it in its own state.
        let active = self.workspace.active_pane_id();
        let key_input = KeyInput::from_event(event, modifiers);
        for id in self.workspace.input_targets() {
            let delivery = self.deliver_key(id, &key_input, binding.is_some());
            if delivery == Delivery::Shortcut
                && Some(id) == active
                && let Some(binding) = &binding
            {
                self.run_binding(binding.clone(), event_loop);
                return true;
            }
        }
        false
    }

    /// Gives the key to the sequences and the modes. `None` when they did not take it,
    /// otherwise whether it did something there: ran a command or went on with a
    /// sequence. A key they swallow without effect may be typed text.
    pub(super) fn route_key(
        &mut self,
        event: &KeyEvent,
        event_loop: &ActiveEventLoop,
    ) -> Option<bool> {
        let before = self.keys.clone();
        let key = event_shortcut_key(event, self.modifiers);
        let routed = self.keys.route(
            &self.keybindings,
            &key,
            event.physical_key,
            self.modifiers,
            event.repeat,
            Instant::now(),
        );
        if self.keys != before {
            self.window.request_redraw();
        }
        match routed {
            Routed::Pass => None,
            Routed::Swallow => {
                let advanced = self.keys.went_on_from(&before);
                // `Escape` leaves the copy mode.
                self.sync_copy_mode();
                Some(advanced)
            }
            Routed::Run(command) => {
                self.run_command(command, event_loop);
                Some(true)
            }
        }
    }

    /// Runs what a shortcut, a sequence or a key of a mode is bound to.
    pub(super) fn run_command(&mut self, command: Command, event_loop: &ActiveEventLoop) {
        match command {
            Command::Binding(binding) => self.run_binding(binding, event_loop),
            Command::SwitchMode(id) => self.keys.enter(id, Instant::now()),
            Command::ExitMode => self.keys.reset(),
        }
        self.sync_copy_mode();
        self.window.request_redraw();
    }

    pub(super) fn run_binding(&mut self, binding: Binding, event_loop: &ActiveEventLoop) {
        match binding {
            Binding::Action(action) => {
                self.tips.shortcut_used(action);
                self.run_action(action, event_loop);
            }
            Binding::Launch(launch) => self.run_launch(launch),
        }
    }

    /// Drops the sequence being typed and leaves the mode.
    pub(super) fn reset_keys(&mut self) {
        if !self.keys.is_normal() {
            self.keys.reset();
            self.window.request_redraw();
        }
        self.sync_copy_mode();
    }

    /// Leaves the sequence or the mode once something else has the keyboard (an
    /// overlay), gives up a sequence left unfinished and shows the list of the
    /// next keys. Returns when to call again.
    pub(super) fn keys_tick(&mut self, now: Instant) -> Option<Instant> {
        if self.overlay.is_some() {
            self.reset_keys();
        }
        let before = self.keys.clone();
        self.sync_copy_mode();
        let abandon = self.keys.expire(now, self.sequence_timeout_ms);
        let hints = self.keys.show_hints(now, self.key_hints_delay_ms);
        let deadline = abandon.into_iter().chain(hints).min();
        if self.keys != before {
            self.window.request_redraw();
        }
        deadline
    }

    /// Runs a copy, cut, paste or select all on the field of the open palette, name
    /// box or snippet popup. A copy or cut without selection leaves the clipboard untouched.
    fn overlay_field_key(&mut self, op: FieldKey) {
        self.apply_field_op(op, |session, edit| match &mut session.overlay {
            Some(Overlay::Palette { palette, .. }) => palette.edit(edit),
            Some(Overlay::Name(rename)) => rename.edit(edit),
            Some(Overlay::Watch(watch)) => watch.edit(edit),
            Some(Overlay::SnippetPopup(fill)) => {
                fill.edit(edit);
            }
            Some(Overlay::History(window)) => {
                window.edit(edit);
            }
            _ => {}
        });
        self.window.request_redraw();
    }

    /// Runs a copy, cut, paste or select all with the clipboard: `run` gives the edit to
    /// the field that has the keyboard. Returns what `run` returns.
    fn apply_field_op<R>(
        &mut self,
        op: FieldKey,
        run: impl FnOnce(&mut Self, &mut dyn FnMut(&mut LineEdit) -> bool) -> R,
    ) -> R {
        let pasted = self.field_paste(op);
        let (result, copied) = run_field_op(op, pasted.as_deref(), |edit| run(self, edit));
        self.set_clipboard(copied);
        result
    }

    /// The clipboard text `op` pastes, `None` when it pastes nothing.
    fn field_paste(&mut self, op: FieldKey) -> Option<String> {
        if op != FieldKey::Paste {
            return None;
        }
        self.clipboard
            .as_mut()
            .and_then(|c| clipboard::text_or_log(c.get_text(), log::Level::Warn))
    }

    /// What has the keyboard now, which a composition of the input method belongs to.
    pub(super) fn ime_target(&self) -> ImeTarget {
        match &self.overlay {
            Some(Overlay::Palette { .. }) => return ImeTarget::Palette,
            Some(Overlay::SnippetPopup(_) | Overlay::Watch(_)) => return ImeTarget::Form,
            Some(Overlay::Name(_)) => return ImeTarget::Name,
            Some(Overlay::History(_)) => return ImeTarget::History,
            Some(_) => return ImeTarget::Other,
            None => {}
        }
        if self.assistant.panel.focused || self.comparing() {
            return ImeTarget::Other;
        }
        match self.workspace.active_pane_id() {
            Some(id)
                if self
                    .workspace
                    .pane(id)
                    .is_some_and(|pane| pane.hints.is_some()) =>
            {
                ImeTarget::Other
            }
            Some(id) if self.workspace.pane(id).is_some_and(Pane::search_focused) => {
                ImeTarget::Search(id)
            }
            Some(id) if self.workspace.pane(id).is_some_and(Pane::filter_focused) => {
                ImeTarget::Filter(id)
            }
            Some(id) => ImeTarget::Pane(id),
            None => ImeTarget::Other,
        }
    }

    /// The text being composed by the input method for what has the keyboard now.
    pub(super) fn preedit(&self) -> Option<&ime::Preedit> {
        self.ime.preedit()
    }

    /// Handles an event of the input method: the composition is shown, the committed
    /// text delivered.
    pub(super) fn ime_event(&mut self, event: Ime) {
        let target = self.ime_target();
        let effect = self.ime.event(event, target);
        if let Some(text) = effect.commit {
            self.reset_blink();
            self.commit_text(&text);
        }
        if effect.redraw {
            self.window.request_redraw();
        }
    }

    /// Gives the input method where its composition starts, for its candidate window,
    /// when it changed since it was given last: the cell in the active pane, or the
    /// field of the open palette, snippet form, name box or search bar. Nothing is given while the
    /// input method is off, or something else has the keyboard.
    pub(super) fn place_ime_area(&mut self) {
        let target = self.ime_target();
        if !self.ime_allowed {
            return;
        }
        let area = match target {
            ImeTarget::Pane(id) => self
                .frames
                .get(id)
                .zip(self.workspace.pane(id))
                .and_then(|(frame, pane)| ime::CursorArea::of_cursor(frame, &pane.layout)),
            ImeTarget::Palette
            | ImeTarget::Name
            | ImeTarget::Form
            | ImeTarget::History
            | ImeTarget::Search(_) => self.field_ime_area.map(ime::CursorArea::of_rect),
            ImeTarget::Filter(_) | ImeTarget::Other => None,
        };
        if let Some(area) = area
            && area.replace(&mut self.ime_area)
        {
            self.window.set_ime_cursor_area(
                PhysicalPosition::new(area.x, area.y),
                PhysicalSize::new(area.width, area.height),
            );
        }
    }

    /// Drops the composition of the input method, if any, and redraws without it.
    pub(super) fn clear_composition(&mut self) {
        if self.ime.clear() {
            self.window.request_redraw();
        }
    }

    /// Drops the composition once what it was typed into lost the keyboard: another
    /// pane, an overlay opened or closed, the search bar.
    pub(super) fn follow_ime_target(&mut self) {
        let target = self.ime_target();
        if self.ime.follow(&target) {
            self.window.request_redraw();
        }
    }

    /// Allows the input method in the terminal or not (`[keyboard] ime`).
    pub(super) fn set_ime_allowed(&mut self, allowed: bool) {
        self.ime_allowed = allowed;
        self.ime_area = None;
        if !self.assistant.panel.focused {
            self.window.set_ime_allowed(allowed);
        }
        if !allowed {
            self.clear_composition();
        }
    }

    /// Delivers `text`, committed by the input method, as typed text: to the search
    /// field of the active pane when it has the keyboard, otherwise to every input target
    /// (see [`ime::commit_to_panes`]). It runs no shortcut. The overlays without a text
    /// field take no text from the input method.
    pub(super) fn commit_text(&mut self, text: &str) {
        if let Some(Overlay::Palette { palette, .. }) = &mut self.overlay {
            palette.insert(text);
            self.window.request_redraw();
            return;
        }
        if let Some(Overlay::SnippetPopup(fill)) = &mut self.overlay {
            fill.insert(text);
            self.window.request_redraw();
            return;
        }
        if let Some(Overlay::Watch(watch)) = &mut self.overlay {
            watch.edit(|field| field.insert(text));
            self.window.request_redraw();
            return;
        }
        if let Some(Overlay::Name(rename)) = &mut self.overlay {
            rename.edit(|field| field.insert(text));
            self.window.request_redraw();
            return;
        }
        if let Some(Overlay::History(window)) = &mut self.overlay {
            window.edit(|field| field.insert(text));
            self.window.request_redraw();
            return;
        }
        // A sequence or a mode takes the keys: what the input method commits is dropped.
        if self.overlay.is_some()
            || self.comparing()
            || self.pane_dragging()
            || (!self.keys.is_normal() && !self.copy_search_focused())
        {
            return;
        }
        if let ImeTarget::Search(id) = self.ime_target() {
            if self.edit_search(id, |field| field.insert(text)) {
                let revision = self.workspace.revision(id);
                self.with_pane(id, |pane| pane.search_edited(revision));
            }
            return;
        }
        if let ImeTarget::Filter(id) = self.ime_target() {
            self.with_pane(id, |pane| pane.edit_filter(|field| field.insert(text)));
            return;
        }
        ime::commit_to_panes(&mut self.workspace, text, self.modifiers);
        self.window.request_redraw();
    }

    /// What a key means in the search bar or a filter of the active pane, whose field
    /// has a selection or not. A launch shortcut runs here and gives `None`.
    fn resolve_bar_key(&mut self, event: &KeyEvent, selection: bool) -> Option<BarKey> {
        let modifiers = self.modifiers;
        let key = event_shortcut_key(event, modifiers);
        let binding = self
            .keybindings
            .binding(&key, event.physical_key, modifiers)
            .cloned();
        let action = match binding {
            Some(Binding::Action(action)) => Some(action),
            Some(Binding::Launch(launch)) => {
                self.run_launch(launch);
                return None;
            }
            None => None,
        };
        let context = BarContext {
            selection,
            single_pane: self
                .workspace
                .active_tab()
                .is_none_or(|tab| tab.is_single()),
            platform: self.keybindings.platform(),
        };
        Some(pane_search::bar_key(
            &event.logical_key,
            event.physical_key,
            modifiers,
            action,
            context,
        ))
    }

    /// Handles a key while the search bar of the active pane has the keyboard: `Enter`
    /// and `Shift+Enter` go to the older and the more recent match, `Escape` closes the
    /// bar, the search, copy, cut, paste and select all keys act on the field, the
    /// other shortcuts run as usual and the other keys edit the field. The copy
    /// shortcut without a selection in the field runs as usual. Nothing reaches the
    /// shell. Returns
    /// whether the bar took the key.
    fn search_key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) -> bool {
        let Some(id) = self.workspace.active_pane_id() else {
            return false;
        };
        if !self.workspace.pane(id).is_some_and(Pane::search_focused) {
            return false;
        }
        let selection = self
            .workspace
            .pane(id)
            .and_then(|pane| pane.search.as_ref())
            .is_some_and(|search| search.field.selection().is_some());
        let Some(bar) = self.resolve_bar_key(event, selection) else {
            return true;
        };
        let modifiers = self.modifiers;
        let platform = self.keybindings.platform();
        let changed = match bar {
            BarKey::Close => {
                self.with_pane(id, Pane::close_search);
                false
            }
            BarKey::Older => {
                self.with_pane(id, |pane| pane.search_step(true));
                false
            }
            BarKey::Newer => {
                self.with_pane(id, |pane| pane.search_step(false));
                false
            }
            BarKey::SelectAll => {
                self.with_pane(id, |pane| {
                    pane.open_search();
                });
                false
            }
            BarKey::Field(op) => {
                self.apply_field_op(op, |session, edit| session.edit_search(id, edit))
            }
            BarKey::Shortcut(action) => {
                self.run_action(action, event_loop);
                false
            }
            BarKey::Edit => self.edit_search(id, |field| {
                field.key(
                    &event.logical_key,
                    event.text.as_deref(),
                    modifiers,
                    platform,
                )
            }),
        };
        if changed {
            let revision = self.workspace.revision(id);
            self.with_pane(id, |pane| pane.search_edited(revision));
        }
        true
    }

    /// Handles a key while the filter of a view of the active pane has the keyboard:
    /// `Escape` and `Enter` give it back to the shell, the view shortcut closes that
    /// view, the other keys act as in the search bar. Returns whether the filter took
    /// the key.
    fn filter_key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) -> bool {
        let Some(id) = self.workspace.active_pane_id() else {
            return false;
        };
        let Some(pane) = self.workspace.pane(id) else {
            return false;
        };
        let Some(block) = pane.structured_focused() else {
            return self.text_filter_key(id, event, event_loop);
        };
        let selection = pane.filter_has_selection();
        let Some(bar) = self.resolve_bar_key(event, selection) else {
            return true;
        };
        let modifiers = self.modifiers;
        let platform = self.keybindings.platform();
        match filter_command(bar) {
            FilterCommand::Blur => {
                self.with_pane(id, |pane| {
                    pane.blur_filter();
                });
            }
            FilterCommand::CloseView => {
                self.with_pane(id, |pane| pane.toggle_structured_view_of(block));
            }
            FilterCommand::Run(action) => self.run_action(action, event_loop),
            FilterCommand::Field(op) => self.apply_field_op(op, |session, edit| {
                session.with_pane(id, |pane| pane.edit_filter(edit));
            }),
            FilterCommand::Edit => self.with_pane(id, |pane| {
                pane.edit_filter(|field| {
                    field.key(
                        &event.logical_key,
                        event.text.as_deref(),
                        modifiers,
                        platform,
                    )
                });
            }),
        }
        true
    }

    /// [`Self::filter_key`] for the filter of an output of pane `id`: `Escape` gives the
    /// keyboard back to the shell, `Tab` goes to the next field, `Enter` adds a text
    /// step.
    fn text_filter_key(
        &mut self,
        id: PaneId,
        event: &KeyEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        let Some(pane) = self.workspace.pane(id) else {
            return false;
        };
        let Some(block) = pane.text_filter_focused() else {
            return false;
        };
        let selection = pane.filter_has_selection();
        let modifiers = self.modifiers;
        if event.logical_key == Key::Named(NamedKey::Tab)
            && !(modifiers.control_key() || modifiers.alt_key() || modifiers.super_key())
        {
            self.with_pane(id, |pane| pane.next_filter_field(modifiers.shift_key()));
            return true;
        }
        let Some(bar) = self.resolve_bar_key(event, selection) else {
            return true;
        };
        let platform = self.keybindings.platform();
        match text_filter_command(bar) {
            TextFilterCommand::Blur => {
                self.with_pane(id, |pane| {
                    pane.blur_filter();
                });
            }
            TextFilterCommand::AddStep => self.with_pane(id, Pane::add_filter_step),
            TextFilterCommand::Close => {
                self.with_pane(id, |pane| pane.toggle_filter_of(block));
            }
            TextFilterCommand::Run(action) => self.run_action(action, event_loop),
            TextFilterCommand::Field(op) => self.apply_field_op(op, |session, edit| {
                session.with_pane(id, |pane| pane.edit_filter(edit));
            }),
            TextFilterCommand::Edit => self.with_pane(id, |pane| {
                pane.edit_filter(|field| {
                    field.key(
                        &event.logical_key,
                        event.text.as_deref(),
                        modifiers,
                        platform,
                    )
                });
            }),
        }
        true
    }

    /// Edits the search field of the pane `id` with `edit`, which tells whether the
    /// text changed, then redraws.
    fn edit_search(&mut self, id: PaneId, edit: impl FnOnce(&mut LineEdit) -> bool) -> bool {
        let Some(pane) = self.workspace.pane_mut(id) else {
            return false;
        };
        let Some(search) = pane.search.as_mut() else {
            return false;
        };
        let changed = edit(&mut search.field);
        self.window.request_redraw();
        changed
    }

    /// Runs `f` on the pane `id`, then redraws.
    pub(super) fn with_pane(&mut self, id: PaneId, f: impl FnOnce(&mut Pane)) {
        if let Some(pane) = self.workspace.pane_mut(id) {
            f(pane);
            self.window.request_redraw();
        }
    }

    /// Feeds the Konami detector with a key typed at the prompt of the active pane,
    /// and starts the honeycomb over that pane when the code is complete. Any other
    /// key (with `Ctrl`, `Alt` or `Super`, or outside the prompt) starts the code over.
    /// The key itself is handled as usual.
    fn watch_konami(&mut self, key: &Key, modifiers: ModifiersState) {
        let plain = !(modifiers.control_key() || modifiers.alt_key() || modifiers.super_key());
        let at_prompt = plain
            && self
                .workspace
                .active_pane()
                .is_some_and(|pane| pane.rich_mode(modifiers));
        if !at_prompt {
            self.konami.reset();
            return;
        }
        if self.konami.feed(key) {
            self.start_honeycomb(Instant::now());
        }
    }

    /// Shows the honeycomb over the active pane from `now`, from the start when it is
    /// already shown.
    pub(super) fn start_honeycomb(&mut self, now: Instant) {
        let active = self.workspace.active_pane_id();
        let area = self
            .shown_layout()
            .panes
            .into_iter()
            .find(|&(id, _)| Some(id) == active)
            .map(|(_, rect)| rect);
        if let Some(area) = area {
            self.honeycomb = Some(Honeycomb::new(now, area));
            self.window.request_redraw();
        }
    }

    /// Makes the pane `id` handle a key in its own state and returns what it was.
    /// A shortcut is not run here.
    pub(super) fn deliver_key(
        &mut self,
        id: PaneId,
        key_input: &KeyInput,
        is_shortcut: bool,
    ) -> Delivery {
        let platform = self.keybindings.platform();
        let Some(pane) = self.workspace.pane_mut(id) else {
            return Delivery::Shortcut;
        };
        let rich = pane.rich_mode(key_input.mods);
        let delivery = input::resolve_key(
            key_input,
            rich,
            pane.mode(),
            pane.modify_other_keys(),
            is_shortcut,
            platform,
        );
        match &delivery {
            Delivery::Editor(command) => {
                let replaced = input_editor::command_replacing_text(*command)
                    .is_some_and(|typed| pane.replace_selection(typed));
                if !replaced {
                    pane.run_editor_command(*command);
                }
            }
            Delivery::Shortcut => {}
            Delivery::Input { replacing, .. } => {
                let replaced = replacing
                    .as_ref()
                    .is_some_and(|typed| pane.replace_selection(typed));
                if let Some(bytes) = delivery.written(replaced) {
                    pane.type_bytes(bytes.to_vec());
                    pane.press_sent(key_input.physical);
                }
            }
        }
        delivery
    }

    /// A key comes up: its release goes to each pane that sent its press to the
    /// program, even when the focus moved since, and nowhere else. Overlays, the pane
    /// drag and shortcuts only act on presses.
    pub(super) fn key_release(&mut self, event: &KeyEvent) {
        let input = KeyInput::from_event(event, self.modifiers);
        let owed = release_targets(
            self.workspace
                .panes()
                .map(|(id, pane)| (id, pane.sent_keys())),
            input.physical,
        );
        for id in owed {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.release_key(&input);
            }
        }
    }

    /// Forgets the keys every pane sent to its program: once the window lost the
    /// focus, their releases go elsewhere and no key must stay down for the program.
    pub(super) fn forget_sent_keys(&mut self) {
        let kept: Vec<PaneId> = self
            .workspace
            .panes()
            .filter(|(_, pane)| !pane.sent_keys().is_empty())
            .map(|(id, _)| id)
            .collect();
        for id in kept {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.forget_sent_keys();
            }
        }
    }
}

/// Applies `op`, pasting `pasted`, to the field `run` gives the edit to. Returns what
/// `run` returns and the text the field copied.
fn run_field_op<R>(
    op: FieldKey,
    pasted: Option<&str>,
    run: impl FnOnce(&mut dyn FnMut(&mut LineEdit) -> bool) -> R,
) -> (R, Option<String>) {
    let mut copied = None;
    let result = run(&mut |field| {
        let applied = field.apply(op, pasted);
        copied = applied.copied;
        applied.changed
    });
    (result, copied)
}

/// What a key does in the filter of a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterCommand {
    /// Gives the keyboard back to the shell.
    Blur,
    /// Closes the view of the filter.
    CloseView,
    /// Runs a shortcut as usual.
    Run(Action),
    /// Copy, cut, paste or select all in the field.
    Field(FieldKey),
    /// Edits the field.
    Edit,
}

/// What a key does in the filter of an output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextFilterCommand {
    /// Gives the keyboard back to the shell.
    Blur,
    /// Adds a text step.
    AddStep,
    /// Closes the filter.
    Close,
    /// Runs a shortcut as usual.
    Run(Action),
    /// Copy, cut, paste or select all in the field.
    Field(FieldKey),
    /// Edits the field.
    Edit,
}

/// What a key meaning `bar` in a search bar does in the filter of an output.
fn text_filter_command(bar: BarKey) -> TextFilterCommand {
    match bar {
        BarKey::Close => TextFilterCommand::Blur,
        BarKey::Older | BarKey::Newer => TextFilterCommand::AddStep,
        // The search shortcut: the search bar takes the keyboard.
        BarKey::SelectAll => TextFilterCommand::Run(Action::OpenSearch),
        BarKey::Shortcut(Action::ToggleFilter) => TextFilterCommand::Close,
        BarKey::Shortcut(action) => TextFilterCommand::Run(action),
        BarKey::Field(op) => TextFilterCommand::Field(op),
        BarKey::Edit => TextFilterCommand::Edit,
    }
}

/// What a key meaning `bar` in a search bar does in the filter of a view.
fn filter_command(bar: BarKey) -> FilterCommand {
    match bar {
        BarKey::Close | BarKey::Older | BarKey::Newer => FilterCommand::Blur,
        // The search shortcut: the search bar takes the keyboard.
        BarKey::SelectAll => FilterCommand::Run(Action::OpenSearch),
        BarKey::Shortcut(Action::ToggleStructuredView) => FilterCommand::CloseView,
        BarKey::Shortcut(action) => FilterCommand::Run(action),
        BarKey::Field(op) => FilterCommand::Field(op),
        BarKey::Edit => FilterCommand::Edit,
    }
}

/// What has the keyboard, which a composition of the input method belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImeTarget {
    /// The shell of a pane.
    Pane(PaneId),
    /// The search bar of a pane.
    Search(PaneId),
    /// The filter of a structured view, or of an output, of a pane.
    Filter(PaneId),
    /// The command palette.
    Palette,
    /// The snippet form, its active field.
    Form,
    /// The name box.
    Name,
    /// The search field of the history window.
    History,
    /// Something that takes no text: a dialog, a menu, no pane.
    Other,
}

/// The panes, among `panes` and their sent keys, that owe the release of `physical` to
/// their program: those that sent its press, whichever has the focus now.
pub(super) fn release_targets<'a>(
    panes: impl IntoIterator<Item = (PaneId, &'a SentKeys)>,
    physical: PhysicalKey,
) -> Vec<PaneId> {
    panes
        .into_iter()
        .filter(|(_, sent)| sent.owes(physical))
        .map(|(id, _)| id)
        .collect()
}

/// Whether `key` closes a pane waiting after its program (`-E`): every key but a
/// modifier alone, so a combination is not cut at its first key.
pub(super) fn closes_hold(key: &Key) -> bool {
    !matches!(
        key,
        Key::Named(
            NamedKey::Shift
                | NamedKey::Control
                | NamedKey::Alt
                | NamedKey::AltGraph
                | NamedKey::Super
                | NamedKey::Meta
                | NamedKey::Hyper
                | NamedKey::CapsLock
                | NamedKey::NumLock
                | NamedKey::Fn
                | NamedKey::FnLock
        )
    )
}

/// Runs an action that only concerns `pane`; the other actions are ignored.
pub(super) fn run_pane_action(pane: &mut Pane, action: Action) {
    match action {
        Action::ScrollPageUp => pane.scroll_page(1),
        Action::ScrollPageDown => pane.scroll_page(-1),
        Action::ScrollLineUp => pane.scroll_line(1),
        Action::ScrollLineDown => pane.scroll_line(-1),
        Action::ScrollToTop => pane.scroll_to_top(),
        Action::ScrollToBottom => pane.scroll_to_bottom(),
        Action::PreviousBlock => pane.navigate_block(Direction::Previous),
        Action::NextBlock => pane.navigate_block(Direction::Next),
        Action::SelectAllBlocks => pane.select_all_blocks(),
        Action::ClearBlockSelection => pane.clear_block_selection(),
        Action::ToggleFold => pane.toggle_fold(),
        Action::ToggleBookmark => pane.toggle_bookmark(),
        Action::ToggleStructuredView => pane.toggle_structured_view(),
        Action::ToggleFilter => pane.toggle_filter(),
        Action::PreviousBookmark => pane.navigate_bookmark(Direction::Previous),
        Action::NextBookmark => pane.navigate_bookmark(Direction::Next),
        Action::ToggleFoldAll => pane.change_folds(|timeline, _| timeline.toggle_fold_all()),
        Action::OpenSearch => {
            pane.open_search();
        }
        Action::Copy
        | Action::Paste
        | Action::Hints
        | Action::CopyMode
        | Action::CopyMove(_)
        | Action::CopySelect(_)
        | Action::CopyExtend(_)
        | Action::FontSizeIncrease
        | Action::FontSizeDecrease
        | Action::FontSizeReset
        | Action::FontSizeResetAll
        | Action::CopyCommand
        | Action::CopyOutput
        | Action::ExportBlock
        | Action::CompareBlocks
        | Action::ComparePrevious
        | Action::MarkForCompare
        | Action::CompareWithMarked
        | Action::RerunBlock
        | Action::SshReconnect
        | Action::WatchBlock
        | Action::StopWatch
        | Action::SplitRight
        | Action::SplitDown
        | Action::ClosePane
        | Action::FocusPane(_)
        | Action::ResizePane(_)
        | Action::NextPane
        | Action::PreviousPane
        | Action::ToggleZoom
        | Action::ToggleBroadcastAll
        | Action::TogglePanePrivate
        | Action::OpenHistory
        | Action::ToggleTabPrivate
        | Action::EqualisePanes
        | Action::DetachPane
        | Action::RenameTab
        | Action::TabColor(_)
        | Action::TabIcon(_)
        | Action::NewTabGroup
        | Action::RemoveTabFromGroup
        | Action::RenameTabGroup
        | Action::CollapseTabGroup
        | Action::UngroupTabs
        | Action::TabGroupColor(_)
        | Action::NameBookmark
        | Action::ListBookmarks
        | Action::CreateTrigger
        | Action::NewTab
        | Action::NewWindow
        | Action::ToggleFullscreen
        | Action::TogglePresentationMode
        | Action::ReopenClosed
        | Action::CloseTab
        | Action::NextTab
        | Action::PreviousTab
        | Action::MoveTabLeft
        | Action::MoveTabRight
        | Action::MoveTabToNewWindow
        | Action::MoveTabToWindow
        | Action::GoToTab(_)
        | Action::CommandPalette
        | Action::Snippets
        | Action::OpenSettings
        | Action::ToggleHelp
        | Action::ToggleAssistant
        | Action::AssistantExplain
        | Action::AssistantFix
        | Action::AssistantSuggest
        | Action::ShowShortcuts
        | Action::ShowWelcome
        | Action::ShowOnboarding
        | Action::Changelog
        | Action::Quit
        | Action::QuitQuickTerminal
        | Action::Restart => {}
    }
}

#[cfg(test)]
mod tests;
