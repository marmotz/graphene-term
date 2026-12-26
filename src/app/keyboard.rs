//! Key presses and the actions they run.

use super::SettingsRequest;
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
use crate::input::{self, Action, Delivery, input_editor};
use crate::platform::clipboard;
use crate::renderer::chrome::context_menu::BlockTarget;
use crate::renderer::chrome::dialog::Target;
use crate::search::pane_search::{self, BarContext, BarKey};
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
        match action {
            Action::NewTab => self.new_tab(),
            Action::CloseTab => {
                if let Some(target) = Target::tab(&self.workspace, self.workspace.active_index()) {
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
            Action::OpenSettings => self.settings_requested = Some(SettingsRequest::Open),
            Action::CreateTrigger => {
                if let Some(pattern) = self.workspace.active_pane().and_then(Pane::trigger_pattern)
                {
                    self.settings_requested = Some(SettingsRequest::NewTrigger { pattern });
                }
            }
            Action::ToggleHelp => self.toggle_help(event_loop),
            Action::ToggleAssistant => self.toggle_assistant(event_loop),
            Action::AssistantExplain => self.ask_about(event_loop, Asked::Explain, None),
            Action::AssistantFix => self.ask_about(event_loop, Asked::Fix, None),
            Action::AssistantSuggest => self.ask_about(event_loop, Asked::Suggest, None),
            Action::ShowShortcuts => self.toggle_shortcuts(event_loop),
            Action::ShowWelcome => self.show_welcome(event_loop),
            Action::Changelog => self.show_changelog(event_loop, None),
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
            Action::GoToTab(number) => {
                let index = usize::from(number).saturating_sub(1);
                self.change_tab(|workspace| workspace.select(index));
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
            Action::EqualisePanes => self.equalise(),
            Action::DetachPane => self.detach_active_pane(),
            Action::RenameTab => self.open_rename_tab(self.workspace.active_index()),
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
            Action::ExportBlock => self.open_export(BlockTarget::Selection, event_loop),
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
        self.reset_blink();
        // The one line fields of the overlays copy, cut and paste.
        if matches!(
            self.overlay,
            Some(Overlay::Palette { .. } | Overlay::Name(_) | Overlay::SnippetPopup(_))
        ) {
            let action =
                self.keybindings
                    .action(&event.logical_key, event.physical_key, self.modifiers);
            let op = line_edit::classify(
                &event.logical_key,
                event.physical_key,
                self.modifiers,
                action,
            );
            if op != FieldKey::Edit {
                self.overlay_field_key(op);
                return;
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
                return;
            }
            Some(Overlay::SshMode(_)) => {
                if let Some(answer) = SshModeRequest::key(&event.logical_key) {
                    self.answer_dialog(answer, event_loop);
                }
                return;
            }
            Some(Overlay::Palette { palette, .. }) => {
                match palette.key(&event.logical_key, event.text.as_deref(), self.modifiers) {
                    Some(outcome) => self.palette_outcome(outcome, event_loop),
                    None => self.window.request_redraw(),
                }
                return;
            }
            Some(Overlay::ReplaceLayout(_)) => {
                if let Some(answer) = ReplaceLayout::key(&event.logical_key) {
                    self.answer_dialog(answer, event_loop);
                }
                return;
            }
            Some(Overlay::Name(rename)) => {
                match rename.key(&event.logical_key, event.text.as_deref(), self.modifiers) {
                    Some(outcome) => self.name_box_outcome(outcome),
                    None => self.window.request_redraw(),
                }
                return;
            }
            Some(Overlay::SnippetPopup(fill)) => {
                match fill.key(&event.logical_key, event.text.as_deref(), self.modifiers) {
                    Some(outcome) => self.snippet_popup_outcome(outcome),
                    None => self.window.request_redraw(),
                }
                return;
            }
            Some(Overlay::Menu(_)) => {
                if self.hint_menu.is_some() && self.hint_menu_key(event) {
                    return;
                }
                let Some(Overlay::Menu(menu)) = &mut self.overlay else {
                    return;
                };
                if let Some(outcome) = menu.key(&event.logical_key, event.text.as_deref()) {
                    self.menu_outcome(outcome, event_loop);
                } else {
                    self.window.request_redraw();
                }
                return;
            }
            Some(Overlay::Art) => {
                if matches!(
                    event.logical_key,
                    Key::Named(NamedKey::Escape | NamedKey::Enter)
                ) {
                    self.close_art();
                }
                return;
            }
            // Its keys go to the egui layer: see `egui_window_event`.
            Some(Overlay::Export(_)) => return,
            None => {}
        }
        // While a pane is dragged, `Escape` cancels the drag and no other key acts, so
        // nothing changes the workspace under it.
        if self.pane_dragging() {
            if event.logical_key == Key::Named(NamedKey::Escape) {
                self.cancel_pane_drag();
            }
            return;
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
            return;
        }
        // The hint mode takes every key: none reaches the program or a shortcut.
        if self.hint_press(event) {
            return;
        }
        // Sequences and modes: what they take never reaches the search bar, the editor
        // or the program, so it is not broadcast and owes no release.
        if self.route_key(event, event_loop) {
            return;
        }
        if self.search_key(event, event_loop) {
            return;
        }
        if self.filter_key(event, event_loop) {
            return;
        }
        let modifiers = self.modifiers;
        self.watch_konami(&event.logical_key, modifiers);
        let binding = self
            .keybindings
            .binding(&event.logical_key, event.physical_key, modifiers)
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
            return;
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
                return;
            }
        }
    }

    /// Gives the key to the sequences and the modes. Returns whether they took it.
    fn route_key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) -> bool {
        let before = self.keys.clone();
        let routed = self.keys.route(
            &self.keybindings,
            &event.logical_key,
            event.physical_key,
            self.modifiers,
            event.repeat,
            Instant::now(),
        );
        if self.keys != before {
            self.window.request_redraw();
        }
        match routed {
            Routed::Pass => false,
            Routed::Swallow => true,
            Routed::Run(command) => {
                self.run_command(command, event_loop);
                true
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
        self.window.request_redraw();
    }

    fn run_binding(&mut self, binding: Binding, event_loop: &ActiveEventLoop) {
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
    }

    /// Leaves the sequence or the mode once something else has the keyboard (an overlay,
    /// the settings tab), gives up a sequence left unfinished and shows the list of the
    /// next keys. Returns when to call again.
    pub(super) fn keys_tick(&mut self, now: Instant) -> Option<Instant> {
        if self.overlay.is_some() || self.settings_shown() {
            self.reset_keys();
        }
        let before = self.keys.clone();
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
        let pasted = self.field_paste(op);
        let mut copied = None;
        let edit = |field: &mut LineEdit| {
            let applied = field.apply(op, pasted.as_deref());
            copied = applied.copied;
            applied.changed
        };
        match &mut self.overlay {
            Some(Overlay::Palette { palette, .. }) => palette.edit(edit),
            Some(Overlay::Name(rename)) => rename.edit(edit),
            Some(Overlay::SnippetPopup(fill)) => {
                fill.edit(edit);
            }
            _ => {}
        }
        self.set_clipboard(copied);
        self.window.request_redraw();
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
            Some(Overlay::SnippetPopup(_)) => return ImeTarget::Form,
            Some(_) => return ImeTarget::Other,
            None => {}
        }
        if self.settings_shown() || self.assistant.panel.focused {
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
            Some(id)
                if self
                    .workspace
                    .pane(id)
                    .is_some_and(|pane| pane.structured_focused().is_some()) =>
            {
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
    /// search field of the command palette while it is open. Nothing is given while the
    /// input method is off, the settings tab has it, or something else has the keyboard.
    pub(super) fn place_ime_area(&mut self) {
        if !self.ime_allowed || self.settings_shown() {
            return;
        }
        let area = match self.ime_target() {
            ImeTarget::Pane(id) => self
                .frames
                .get(id)
                .zip(self.workspace.pane(id))
                .and_then(|(frame, pane)| ime::CursorArea::of_cursor(frame, &pane.layout)),
            ImeTarget::Palette => self
                .palette_layout()
                .map(|layout| ime::CursorArea::of_rect(layout.ime_area())),
            ImeTarget::Form => self
                .snippet_popup_layout()
                .map(|layout| ime::CursorArea::of_rect(layout.ime_area())),
            ImeTarget::Search(_) | ImeTarget::Filter(_) | ImeTarget::Other => None,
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

    /// Allows the input method in the terminal or not (`[keyboard] ime`). The settings
    /// tab, while shown, keeps it until it is left.
    pub(super) fn set_ime_allowed(&mut self, allowed: bool) {
        self.ime_allowed = allowed;
        self.ime_area = None;
        if !self.settings_shown() && !self.assistant.panel.focused {
            self.window.set_ime_allowed(allowed);
        }
        if !allowed {
            self.clear_composition();
        }
    }

    /// Delivers `text`, committed by the input method, as typed text: to the search
    /// field of the active pane when it has the keyboard, otherwise to every input target
    /// (see [`ime::commit_to_panes`]). It runs no shortcut. The overlays take no text
    /// from the input method.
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
        // A sequence or a mode takes the keys: what the input method commits is dropped.
        if self.overlay.is_some() || self.pane_dragging() || !self.keys.is_normal() {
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
        let modifiers = self.modifiers;
        let binding = self
            .keybindings
            .binding(&event.logical_key, event.physical_key, modifiers)
            .cloned();
        let action = match binding {
            Some(Binding::Action(action)) => Some(action),
            Some(Binding::Launch(launch)) => {
                self.run_launch(launch);
                return true;
            }
            None => None,
        };
        let context = BarContext {
            selection: self
                .workspace
                .pane(id)
                .and_then(|pane| pane.search.as_ref())
                .is_some_and(|search| search.field.selection().is_some()),
            single_pane: self
                .workspace
                .active_tab()
                .is_none_or(|tab| tab.is_single()),
        };
        let bar = pane_search::bar_key(
            &event.logical_key,
            event.physical_key,
            modifiers,
            action,
            context,
        );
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
                let pasted = self.field_paste(op);
                let mut copied = None;
                let changed = self.edit_search(id, |field| {
                    let applied = field.apply(op, pasted.as_deref());
                    copied = applied.copied;
                    applied.changed
                });
                self.set_clipboard(copied);
                changed
            }
            BarKey::Shortcut(action) => {
                self.run_action(action, event_loop);
                false
            }
            BarKey::Edit => self.edit_search(id, |field| {
                field.key(&event.logical_key, event.text.as_deref(), modifiers)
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
            return false;
        };
        let selection = pane.filter_has_selection();
        let modifiers = self.modifiers;
        let binding = self
            .keybindings
            .binding(&event.logical_key, event.physical_key, modifiers)
            .cloned();
        let action = match binding {
            Some(Binding::Action(action)) => Some(action),
            Some(Binding::Launch(launch)) => {
                self.run_launch(launch);
                return true;
            }
            None => None,
        };
        let context = BarContext {
            selection,
            single_pane: self
                .workspace
                .active_tab()
                .is_none_or(|tab| tab.is_single()),
        };
        let bar = pane_search::bar_key(
            &event.logical_key,
            event.physical_key,
            modifiers,
            action,
            context,
        );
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
            FilterCommand::Field(op) => {
                let pasted = self.field_paste(op);
                let mut copied = None;
                self.with_pane(id, |pane| {
                    pane.edit_filter(|field| {
                        let applied = field.apply(op, pasted.as_deref());
                        copied = applied.copied;
                        applied.changed
                    });
                });
                self.set_clipboard(copied);
            }
            FilterCommand::Edit => self.with_pane(id, |pane| {
                pane.edit_filter(|field| {
                    field.key(&event.logical_key, event.text.as_deref(), modifiers)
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
    /// The filter of a structured view of a pane.
    Filter(PaneId),
    /// The command palette.
    Palette,
    /// The snippet form, its active field.
    Form,
    /// Something that takes no text: a dialog, a menu, the settings tab, no pane.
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
        Action::ToggleFold => pane.toggle_fold(),
        Action::ToggleBookmark => pane.toggle_bookmark(),
        Action::ToggleStructuredView => pane.toggle_structured_view(),
        Action::PreviousBookmark => pane.navigate_bookmark(Direction::Previous),
        Action::NextBookmark => pane.navigate_bookmark(Direction::Next),
        Action::ToggleFoldAll => pane.change_folds(|timeline, _| timeline.toggle_fold_all()),
        Action::OpenSearch => {
            pane.open_search();
        }
        Action::Copy
        | Action::Paste
        | Action::Hints
        | Action::FontSizeIncrease
        | Action::FontSizeDecrease
        | Action::FontSizeReset
        | Action::FontSizeResetAll
        | Action::CopyCommand
        | Action::CopyOutput
        | Action::ExportBlock
        | Action::SplitRight
        | Action::SplitDown
        | Action::ClosePane
        | Action::FocusPane(_)
        | Action::ResizePane(_)
        | Action::NextPane
        | Action::PreviousPane
        | Action::ToggleZoom
        | Action::ToggleBroadcastAll
        | Action::EqualisePanes
        | Action::DetachPane
        | Action::RenameTab
        | Action::NameBookmark
        | Action::ListBookmarks
        | Action::CreateTrigger
        | Action::NewTab
        | Action::CloseTab
        | Action::NextTab
        | Action::PreviousTab
        | Action::MoveTabLeft
        | Action::MoveTabRight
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
        | Action::Changelog
        | Action::Quit
        | Action::QuitQuickTerminal
        | Action::Restart => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{self, Delivery};
    use alacritty_terminal::term::TermMode;
    use winit::keyboard::{KeyCode, ModifiersState};

    const EVENTS: TermMode = TermMode::DISAMBIGUATE_ESC_CODES.union(TermMode::REPORT_EVENT_TYPES);
    const ESCAPE: PhysicalKey = PhysicalKey::Code(KeyCode::Escape);

    #[test]
    fn the_filter_keeps_the_keys_until_escape_or_enter() {
        for bar in [BarKey::Close, BarKey::Older, BarKey::Newer] {
            assert_eq!(filter_command(bar), FilterCommand::Blur);
        }
        assert_eq!(filter_command(BarKey::Edit), FilterCommand::Edit);
        assert_eq!(
            filter_command(BarKey::Field(FieldKey::Paste)),
            FilterCommand::Field(FieldKey::Paste)
        );
        assert_eq!(
            filter_command(BarKey::SelectAll),
            FilterCommand::Run(Action::OpenSearch)
        );
        assert_eq!(
            filter_command(BarKey::Shortcut(Action::ToggleStructuredView)),
            FilterCommand::CloseView
        );
        assert_eq!(
            filter_command(BarKey::Shortcut(Action::NewTab)),
            FilterCommand::Run(Action::NewTab)
        );
    }

    /// What `deliver_key` notes for the press `delivery`: the key when it was written.
    fn note(sent: &mut SentKeys, delivery: &Delivery, replaced: bool) {
        if delivery.written(replaced).is_some() {
            sent.press(ESCAPE, EVENTS);
        }
    }

    #[test]
    fn a_press_taken_by_a_shortcut_or_the_editor_owes_no_release() {
        let mut press = KeyInput::new(Key::Named(NamedKey::Escape), None, ModifiersState::empty());
        press.physical = ESCAPE;
        let shortcut = input::resolve_key(&press, false, EVENTS, 0, true);
        assert_eq!(shortcut, Delivery::Shortcut);
        let mut sent = SentKeys::default();
        note(&mut sent, &shortcut, false);
        assert!(release_targets([(PaneId(1), &sent)], ESCAPE).is_empty());
        // The same key typed reaches the program, and owes it its release.
        let typed = input::resolve_key(&press, false, EVENTS, 0, false);
        note(&mut sent, &typed, false);
        assert_eq!(
            release_targets([(PaneId(1), &sent)], ESCAPE),
            vec![PaneId(1)]
        );
        // Typed over an input selection, it never reaches the program.
        let mut replaced = SentKeys::default();
        note(&mut replaced, &typed, true);
        assert!(replaced.is_empty());
    }

    #[test]
    fn a_release_goes_to_the_pane_that_got_the_press() {
        // The press went to pane 1; the focus then moved to pane 2.
        let mut first = SentKeys::default();
        first.press(ESCAPE, EVENTS);
        let second = SentKeys::default();
        let panes = [(PaneId(1), &first), (PaneId(2), &second)];
        assert_eq!(release_targets(panes, ESCAPE), vec![PaneId(1)]);
        // A broadcast press owes its release to every pane that typed it.
        let mut both = SentKeys::default();
        both.press(ESCAPE, EVENTS);
        let panes = [(PaneId(1), &first), (PaneId(2), &both)];
        assert_eq!(release_targets(panes, ESCAPE), vec![PaneId(1), PaneId(2)]);
    }

    #[test]
    fn losing_the_focus_owes_no_release() {
        let mut sent = SentKeys::default();
        sent.press(ESCAPE, EVENTS);
        sent.clear();
        assert!(release_targets([(PaneId(1), &sent)], ESCAPE).is_empty());
    }

    #[test]
    fn any_key_but_a_modifier_alone_closes_a_waiting_pane() {
        for key in [
            Key::Character("a".into()),
            Key::Character("C".into()),
            Key::Named(NamedKey::Enter),
            Key::Named(NamedKey::Escape),
            Key::Named(NamedKey::Space),
            Key::Named(NamedKey::F5),
        ] {
            assert!(closes_hold(&key), "{key:?}");
        }
        for key in [
            NamedKey::Shift,
            NamedKey::Control,
            NamedKey::Alt,
            NamedKey::Super,
            NamedKey::CapsLock,
        ] {
            assert!(!closes_hold(&Key::Named(key)), "{key:?}");
        }
    }
}
