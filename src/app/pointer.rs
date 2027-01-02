//! Mouse buttons, moves and wheel of a session.

use std::time::Instant;

use alacritty_terminal::index::Point;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::ModifiersState;

use crate::assistant::Action as Asked;
use crate::input::mouse;
use crate::input::platform::Platform;
use crate::renderer::chrome::context_menu::BlockTarget;
use crate::renderer::chrome::dialog::Target;
use crate::renderer::chrome::pane_bar::{self, PaneBarAction, PaneBarHit};
use crate::renderer::chrome::search_bar::SearchBarHit;
use crate::renderer::chrome::selection_bar::SelectionBarHit;
use crate::renderer::chrome::tab_bar::TabDrop;
use crate::search::selection;
use crate::terminal::PaneId;
use crate::terminal::layout::{BarButton, Hit};
use crate::terminal::links;
use crate::timeline::BlockId;
use crate::timeline::block_actions::Part;
use crate::timeline::explanation::ButtonKind;
use crate::workspace::tree::Axis;

use super::{Drag, LinkPress, Overlay, Session};

impl Session {
    pub(super) fn mouse_input(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) {
        let Some(button) = mouse::button_from(button) else {
            return;
        };
        match state {
            ElementState::Pressed => self.mouse_press(button, event_loop),
            ElementState::Released => self.mouse_release(button, event_loop),
        }
    }

    /// A press goes to the first of: the overlay, the banner, the tab bar, a divider, a
    /// pane bar, a pane. While an overlay is open, it takes every press.
    #[expect(
        clippy::too_many_lines,
        reason = "click targets tried in priority order"
    )]
    pub(super) fn mouse_press(&mut self, button: mouse::Button, event_loop: &ActiveEventLoop) {
        if self.overlay.is_some() {
            self.overlay_press(button, event_loop);
            return;
        }
        // The other buttons do nothing while a pane is dragged.
        if self.pane_dragging() {
            return;
        }
        if button == mouse::Button::Left && self.banner_press(event_loop) {
            return;
        }
        // A toast is over everything on the panes: a click closes it.
        if let Some(id) = self.toast_under_mouse() {
            if button == mouse::Button::Left {
                self.close_toast(id);
            }
            return;
        }
        // The bubble of a tip is over the panes: it takes every press on it.
        if self.tip_under_mouse().is_some() {
            if button == mouse::Button::Left {
                self.tip_press();
            }
            return;
        }
        // Any other press leaves the hint mode, then acts as usual.
        self.close_hints();
        let left_copy = self.close_copy_mode();
        let (x, y) = self.mouse_pixel();
        let bar = self.tab_bar();
        if bar.rect.contains(x, y) {
            if let Some(hit) = bar.hit(x, y) {
                self.tab_bar_press(button, hit, &bar, event_loop);
            }
            return;
        }
        let layout = self.shown_layout();
        if button == mouse::Button::Left
            && let Some(divider) = layout.divider_at(x, y)
        {
            let geometry = self.tab_geometry(self.workspace.active_index());
            self.drag = Some(match self.workspace.tmux_border_at(x, y, geometry) {
                Some(border) => Drag::TmuxBorder {
                    border: border.clone(),
                    asked: None,
                },
                None => Drag::Divider {
                    node_path: divider.node_path.clone(),
                    axis: divider.axis,
                },
            });
            self.update_pointer();
            return;
        }
        if let Some((pane, hit)) = self.pane_bar_at(&layout, x, y) {
            self.pane_bar_press(button, pane, hit, event_loop);
            return;
        }
        // The search bar floats over the rows: a press on it never reaches them.
        if let Some((pane, hit)) = self.search_bar_at(&layout, x, y) {
            if button == mouse::Button::Left {
                self.search_bar_press(pane, hit);
            }
            return;
        }
        // So does the selection bar, at the bottom.
        if let Some((pane, hit)) = self.selection_bar_at(&layout, x, y) {
            if button == mouse::Button::Left {
                self.selection_bar_press(pane, hit);
            }
            return;
        }
        // The screen under the card of a tmux control pane is frozen.
        if let Some((pane, hit)) = self.tmux_card_under_mouse() {
            match button {
                mouse::Button::Left => self.tmux_card_press(pane, hit),
                mouse::Button::Right => self.open_pane_menu(pane, Hit::Blank),
                mouse::Button::Middle => {}
            }
            return;
        }
        // A press in an inactive pane makes it active, then acts as in the active one.
        let Some(target) = layout.pane_at(x, y) else {
            return;
        };
        if button == mouse::Button::Left
            && Platform::current().mouse_command(self.modifiers)
            && self.broadcast_press(target)
        {
            return;
        }
        if self.workspace.active_pane_id() != Some(target) {
            self.focus_pane(target);
        }
        // Leaving the copy mode moved the view to the bottom: the press must not act on
        // the rows now under the pointer.
        if left_copy == Some(target) {
            return;
        }
        let (position, modifiers, lang) = (self.mouse_position, self.modifiers, self.lang);
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        // A press in the content gives the keyboard back to the shell; the search bar
        // stays open.
        // The filter of a view too; a press on it takes it back.
        if pane.blur_search() | pane.blur_filter() {
            self.window.request_redraw();
        }
        if button == mouse::Button::Left
            && self.assistant.enabled()
            && let Some(block) = self
                .workspace
                .pane(target)
                .and_then(|pane| pane.assistant_button_at(position))
        {
            self.ask_about(Asked::Fix, Some(block));
            return;
        }
        if button == mouse::Button::Left
            && self
                .workspace
                .pane(target)
                .and_then(|pane| pane.reconnect_button_at(position, self.assistant.enabled()))
                .is_some()
        {
            self.reconnect(target);
            return;
        }
        if button == mouse::Button::Left
            && let Some((kind, command)) = self
                .workspace
                .pane(target)
                .and_then(|pane| pane.suggestion_button_at(position))
        {
            match kind {
                ButtonKind::Insert => self.insert_untyped(&command, &[target]),
                ButtonKind::Run => self.run_suggestion(&command, target),
            }
            return;
        }
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        let (hit, _) = pane.pointer_hit(position);
        let link = match hit {
            Hit::Cell {
                source,
                line,
                column,
                ..
            } if button == mouse::Button::Left => {
                let point = Point::new(line, alacritty_terminal::index::Column(column));
                self.link_under(target, source, point)
                    .map(|link| (source, point, link))
            }
            _ => None,
        };
        // A double click on a bookmark name opens its box; the first click goes on as
        // usual.
        if button == mouse::Button::Left
            && modifiers.is_empty()
            && let Some(block) = self
                .workspace
                .pane(target)
                .and_then(|pane| pane.bookmark_name_at(position))
            && self
                .bookmark_name_clicks
                .click((target, block), Instant::now())
                == 2
        {
            self.open_name_bookmark(block);
            return;
        }
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        // The margin, the card controls and the gaps are outside the application's grid:
        // always Graphene's.
        if button == mouse::Button::Left {
            match hit {
                Hit::Margin { row } => {
                    pane.margin_press(row, modifiers);
                    return;
                }
                Hit::Chevron { row } if pane.chevron_press(row) => return,
                Hit::Bookmark { row } if pane.bookmark_press(row) => return,
                Hit::Checkbox { block, .. } => {
                    pane.checkbox_press(block, modifiers);
                    return;
                }
                Hit::Gap => return,
                Hit::Button { row, block, button } => {
                    self.press_bar_button(target, row, block, button);
                    return;
                }
                Hit::Bookmark { .. } | Hit::Chevron { .. } | Hit::Cell { .. } | Hit::Blank => {}
            }
            // The release tells a click, which selects the block, from a drag.
            if let Some(block) = hit.header_block() {
                self.drag = Some(Drag::HeaderClick {
                    pane: target,
                    block,
                    press: position,
                    modifiers,
                });
                return;
            }
        }
        let mode = pane.mode();
        // Only the live rows are the application's: elsewhere the mouse is Graphene's.
        let captured = selection::mouse_reserved(mode, modifiers) && pane.reports_at(&hit);
        if captured
            && Platform::current().mouse_command(modifiers)
            && let Some((source, point, link)) = link
        {
            // `Ctrl` (`Cmd`) + press on a link: Graphene's, never reported; opened on release.
            self.link_press = Some(LinkPress {
                pane: target,
                press: links::Press {
                    cell: (source, point),
                    clicks: 1,
                    mods: modifiers,
                    captured: true,
                },
                link,
            });
            return;
        }
        if captured {
            // The gesture belongs to the application; a click clears the selection.
            pane.clear_selection();
            let cell = pane.mouse_cell(position);
            if let Some(bytes) = pane.app_mouse.press(button, cell, modifiers, mode) {
                pane.terminal.write(bytes);
            }
            return;
        }
        match button {
            mouse::Button::Left => {
                let id = pane.id;
                let dragging = pane.left_press(position, modifiers, lang);
                let clicks = pane.last_clicks();
                // The selection starts as usual: the release tells whether it was a click
                // on the link.
                self.link_press = link.map(|(source, point, link)| LinkPress {
                    pane: id,
                    press: links::Press {
                        cell: (source, point),
                        clicks,
                        mods: modifiers,
                        captured: false,
                    },
                    link,
                });
                if dragging {
                    self.drag = Some(Drag::Selection {
                        pane: id,
                        auto_scroll_deadline: None,
                    });
                }
            }
            mouse::Button::Middle => self.paste_primary(),
            mouse::Button::Right => self.open_pane_menu(target, hit),
        }
    }

    /// A left press on a button of the header bar of `block`: copies from this block
    /// alone, whatever is selected, or opens its menu under the button.
    fn press_bar_button(&mut self, pane_id: PaneId, row: usize, block: BlockId, button: BarButton) {
        let Some(pane) = self.workspace.pane(pane_id) else {
            return;
        };
        let part = match button {
            BarButton::StopWatch => {
                self.stop_watch(pane_id);
                return;
            }
            BarButton::Rerun => {
                self.rerun_block(pane_id, Some(block));
                return;
            }
            BarButton::CopyCommand => Part::Command,
            BarButton::CopyOutput => Part::Output,
            BarButton::Menu => {
                if let Some(anchor) = pane.bar_button_anchor(row, button) {
                    let hit = Hit::Button { row, block, button };
                    self.open_block_menu_at(pane_id, hit, anchor);
                }
                return;
            }
        };
        let text = pane.block_text_of(block, part);
        self.set_clipboard(text);
    }

    /// A left press on `hit` in the selection bar of `pane`: the pane takes the focus,
    /// then the button acts. Never reported to the application.
    fn selection_bar_press(&mut self, pane: PaneId, hit: SelectionBarHit) {
        if self.workspace.active_pane_id() != Some(pane) {
            self.focus_pane(pane);
        }
        match hit {
            SelectionBarHit::Copy => self.copy(),
            SelectionBarHit::Export => self.open_export(BlockTarget::Selection),
            SelectionBarHit::Cancel => {
                if let Some(pane) = self.workspace.pane_mut(pane) {
                    pane.clear_block_selection();
                }
                self.window.request_redraw();
            }
            SelectionBarHit::Bar => {}
        }
        // The bar may be gone: what was under it is hovered again on the next move.
        self.update_hover(false);
        self.update_pointer();
    }

    /// A left press with `Ctrl` (`Cmd` on macOS) in the content of `target`: when it is the broadcast
    /// click (see [`selection::is_broadcast_press`]), records it without focusing the
    /// pane or reporting it to the application. `false` when the press goes on as usual.
    pub(super) fn broadcast_press(&mut self, target: PaneId) -> bool {
        let (position, modifiers) = (self.mouse_position, self.modifiers);
        if !self.workspace.takes_broadcast_click(target) {
            return false;
        }
        let Some(pane) = self.workspace.pane(target) else {
            return false;
        };
        let (hit, _) = pane.pointer_hit(position);
        // The margin, the header lines, the chevrons and the gaps keep their own press.
        if hit.header_block().is_some() {
            return false;
        }
        let (on_link, plain) = match hit {
            Hit::Cell {
                source,
                line,
                column,
                ..
            } => {
                let point = Point::new(line, alacritty_terminal::index::Column(column));
                (self.link_under(target, source, point).is_some(), true)
            }
            Hit::Blank => (false, true),
            Hit::Margin { .. }
            | Hit::Chevron { .. }
            | Hit::Bookmark { .. }
            | Hit::Button { .. }
            | Hit::Checkbox { .. }
            | Hit::Gap => (false, false),
        };
        if !plain || !selection::is_broadcast_press(modifiers, on_link, Platform::current()) {
            return false;
        }
        let captured = selection::mouse_reserved(pane.mode(), modifiers) && pane.reports_at(&hit);
        self.drag = Some(Drag::BroadcastClick {
            pane: target,
            press: position,
            captured,
        });
        true
    }

    /// The pointer moved with a broadcast click pending.
    pub(super) fn broadcast_click_moved(&mut self) {
        let Some(Drag::BroadcastClick {
            pane,
            press,
            captured,
        }) = self.drag
        else {
            return;
        };
        let past = self.dragged_past(press);
        if selection::broadcast_move(past, captured) != selection::BroadcastMove::Select {
            return;
        }
        // The press becomes the start of a rectangular selection, as it was before.
        self.drag = None;
        if self.workspace.active_pane_id() != Some(pane) {
            self.focus_pane(pane);
        }
        self.start_selection_drag(pane, press, self.modifiers);
    }

    /// Whether the pointer left the place of `press` far enough for a drag.
    fn dragged_past(&self, press: PhysicalPosition<f64>) -> bool {
        let scale = self.window.scale_factor() as f32;
        pane_bar::drag_started((press.x as f32, press.y as f32), self.mouse_pixel(), scale)
    }

    /// Starts the text selection of a press held back at `press` in `pane`: the move
    /// that follows extends it to the pointer.
    fn start_selection_drag(
        &mut self,
        pane: PaneId,
        press: PhysicalPosition<f64>,
        modifiers: ModifiersState,
    ) {
        let lang = self.lang;
        if let Some(target) = self.workspace.pane_mut(pane)
            && target.left_press(press, modifiers, lang)
        {
            self.drag = Some(Drag::Selection {
                pane,
                auto_scroll_deadline: None,
            });
        }
    }

    /// The pointer moved with a click on a header line pending.
    pub(super) fn header_click_moved(&mut self) {
        let Some(Drag::HeaderClick {
            pane,
            press,
            modifiers,
            ..
        }) = self.drag
        else {
            return;
        };
        if self.dragged_past(press) {
            self.drag = None;
            self.start_selection_drag(pane, press, modifiers);
        }
    }

    /// The release of a click on the header line of `block`: selects it unless the
    /// pointer left the place of the press.
    fn header_click_released(
        &mut self,
        pane: PaneId,
        block: BlockId,
        press: PhysicalPosition<f64>,
        modifiers: ModifiersState,
    ) {
        if !self.dragged_past(press)
            && let Some(pane) = self.workspace.pane_mut(pane)
        {
            pane.block_press(block, modifiers);
        }
    }

    /// The release of a broadcast click: toggles the pane unless the pointer left it.
    pub(super) fn broadcast_click_released(&mut self, pane: PaneId, press: PhysicalPosition<f64>) {
        let past = self.dragged_past(press);
        if selection::broadcast_release_toggles(past) && self.workspace.toggle_broadcast_click(pane)
        {
            self.window.request_redraw();
        }
    }

    /// A press of `button` on `hit` in the bar of `pane`: never reported to the
    /// application (see [`pane_bar::press_action`]).
    pub(super) fn pane_bar_press(
        &mut self,
        button: mouse::Button,
        pane: PaneId,
        hit: PaneBarHit,
        event_loop: &ActiveEventLoop,
    ) {
        let clicks = if (button, hit) == (mouse::Button::Left, PaneBarHit::Title) {
            self.pane_bar_clicks.click(pane, Instant::now())
        } else {
            0
        };
        let command = Platform::current().mouse_command(self.modifiers);
        match pane_bar::press_action(button, hit, clicks, command) {
            Some(PaneBarAction::Broadcast) => {
                if self.workspace.toggle_broadcast_click(pane) {
                    self.window.request_redraw();
                }
            }
            Some(PaneBarAction::Close) => self.request_close(Target::Pane(pane), event_loop),
            Some(PaneBarAction::Menu) => self.open_pane_menu(pane, Hit::Blank),
            Some(PaneBarAction::Focus { zoom }) => {
                if self.workspace.active_pane_id() != Some(pane) {
                    self.focus_pane(pane);
                }
                if zoom {
                    self.toggle_zoom();
                }
                // The pane is dragged once the pointer moves past the threshold.
                self.drag = Some(Drag::Pane {
                    pane,
                    press: self.mouse_position,
                    started: false,
                    was_zoomed: false,
                    tab_hover: None,
                    target: None,
                });
            }
            None => {}
        }
    }

    /// Ends the gesture of `button`, then opens the link it was pressed on when the
    /// press and release make a click on it.
    /// A left press on `hit` in the search bar of `pane`: the bar takes the keyboard,
    /// then the toggle, selector or button acts.
    pub(super) fn search_bar_press(&mut self, pane: PaneId, hit: SearchBarHit) {
        if self.workspace.active_pane_id() != Some(pane) {
            self.focus_pane(pane);
        }
        let caret = (hit == SearchBarHit::Field)
            .then(|| self.search_caret_at_mouse(pane))
            .flatten();
        let revision = self.workspace.revision(pane);
        self.with_pane(pane, |pane| {
            pane.blur_filter();
            let Some(search) = pane.search.as_mut() else {
                return;
            };
            search.focused = true;
            let edited = match hit {
                SearchBarHit::CaseSensitive => {
                    search.case_sensitive = !search.case_sensitive;
                    true
                }
                SearchBarHit::Regex => {
                    search.regex = !search.regex;
                    true
                }
                SearchBarHit::WholeWord => {
                    search.whole_word = !search.whole_word;
                    true
                }
                SearchBarHit::Zone => {
                    search.next_zone();
                    true
                }
                SearchBarHit::Status => {
                    search.next_status();
                    true
                }
                SearchBarHit::Older => {
                    pane.search_step(true);
                    false
                }
                SearchBarHit::Newer => {
                    pane.search_step(false);
                    false
                }
                SearchBarHit::Close => {
                    pane.close_search();
                    false
                }
                SearchBarHit::Field => {
                    if let Some(at) = caret {
                        search.field.click(at);
                    }
                    false
                }
                SearchBarHit::Bar => false,
            };
            if edited {
                pane.search_edited(revision);
            }
        });
    }

    pub(super) fn mouse_release(&mut self, button: mouse::Button, event_loop: &ActiveEventLoop) {
        let link_press = match button {
            mouse::Button::Left => self.link_press.take(),
            _ => None,
        };
        self.release_gesture(button, event_loop);
        if let Some(press) = link_press {
            self.release_link(press);
        }
        self.update_hover(false);
        self.update_pointer();
    }

    pub(super) fn release_gesture(&mut self, button: mouse::Button, event_loop: &ActiveEventLoop) {
        if button == mouse::Button::Left
            && let Some(Drag::BroadcastClick { pane, press, .. }) = self.drag
        {
            self.drag = None;
            self.broadcast_click_released(pane, press);
            return;
        }
        if button == mouse::Button::Left
            && let Some(Drag::HeaderClick {
                pane,
                block,
                press,
                modifiers,
            }) = self.drag
        {
            self.drag = None;
            self.header_click_released(pane, block, press, modifiers);
            return;
        }
        if button == mouse::Button::Left && matches!(self.drag, Some(Drag::Pane { .. })) {
            self.drop_pane();
            return;
        }
        if button == mouse::Button::Left
            && matches!(
                self.drag,
                Some(Drag::Divider { .. } | Drag::TmuxBorder { .. })
            )
        {
            self.drag = None;
            self.update_pointer();
            return;
        }
        if button == mouse::Button::Left
            && let Some(Drag::Tab { index, grab_offset }) = self.drag
        {
            self.drag = None;
            self.drop_tab(index, grab_offset, event_loop);
            self.window.request_redraw();
            self.update_pointer();
            return;
        }
        if button == mouse::Button::Left && matches!(self.drag, Some(Drag::Group { .. })) {
            self.release_group();
            return;
        }
        let (position, modifiers) = (self.mouse_position, self.modifiers);
        let Some(pane) = self.workspace.active_pane_mut() else {
            return;
        };
        if pane.app_mouse.owns(button) {
            let cell = pane.mouse_cell(position);
            let mode = pane.mode();
            if let Some(bytes) = pane.app_mouse.release(button, cell, modifiers, mode) {
                pane.terminal.write(bytes);
            }
        } else if button == mouse::Button::Left
            && let Some(Drag::Selection { pane: id, .. }) = self.drag.take()
            && let Some(pane) = self.workspace.pane_mut(id)
        {
            pane.left_release(position, modifiers);
        }
    }

    /// Releases the dragged tab `index`: out of the window it gets a window of its own,
    /// when it can leave this one, else it takes its slot in the bar.
    fn drop_tab(&mut self, index: usize, grab_offset: f32, event_loop: &ActiveEventLoop) {
        if self.leaves_on_release(index) {
            self.move_tab_away(index, None, None, event_loop);
            return;
        }
        let mut bar = self.tab_bar();
        let (x, y) = self.mouse_pixel();
        match bar.dragged(index, bar.along(x, y) - grab_offset) {
            TabDrop::Place { to, group } => self.workspace.place_tab(index, to, group),
            TabDrop::Join(id) => self.workspace.add_to_group(index, id),
        };
    }

    /// Whether releasing the dragged tab `index` here gives it a window of its own.
    fn leaves_on_release(&mut self, index: usize) -> bool {
        outside_window(self.mouse_position, self.window.inner_size())
            && self.workspace.tabs().len() > 1
            && self.tab_can_leave(index)
    }

    /// Once the dragged tab `index` is out of the window, lets the window manager drag
    /// a window: this one for its only tab, else the new one the tab leaves for. `false`
    /// when the drag goes on, which is always the case outside X11.
    #[cfg(target_os = "linux")]
    fn hand_drag_to_window_manager(&mut self, index: usize, event_loop: &ActiveEventLoop) -> bool {
        use crate::platform::x11_window::{release_pointer, window_id};
        if self.quick
            || !outside_window(self.mouse_position, self.window.inner_size())
            || !matches!(window_id(&self.window), Ok(Some(_)))
        {
            return false;
        }
        if self.workspace.tabs().len() == 1 {
            self.drag = None;
            if let Err(error) = self.window.drag_window() {
                log::warn!("cannot drag the window: {error}");
            }
            self.watch_window_drag();
            return true;
        }
        if !self.tab_can_leave(index) {
            return false;
        }
        self.drag = None;
        if let Err(error) = release_pointer(&self.window) {
            log::warn!("cannot hand the dragged tab over: {error:#}");
        }
        let size = self.window.inner_size();
        self.move_tab_away(index, None, Some((size.width, size.height)), event_loop);
        true
    }

    pub(super) fn cursor_moved(
        &mut self,
        position: PhysicalPosition<f64>,
        #[cfg_attr(
            not(target_os = "linux"),
            expect(unused_variables, reason = "only X11 hands a dragged tab over")
        )]
        event_loop: &ActiveEventLoop,
    ) {
        self.mouse_position = position;
        let (x, y) = self.menu_pointer();
        if let Some(Overlay::Menu(menu)) = &mut self.overlay {
            menu.hover_at(x, y);
            self.window.request_redraw();
            self.update_pointer();
            return;
        }
        // Nothing under a modal box of egui follows the pointer.
        if self.egui_overlay_open() {
            self.update_pointer();
            return;
        }
        if std::mem::take(&mut self.hover.tooltip_hidden) && self.tooltip_uri().is_some() {
            self.window.request_redraw();
        }
        self.update_hover(false);
        self.update_pointer();
        if matches!(self.drag, Some(Drag::Pane { .. })) {
            self.pane_drag_moved();
            return;
        }
        #[cfg(target_os = "linux")]
        if let Some(Drag::Tab { index, .. }) = self.drag
            && self.hand_drag_to_window_manager(index, event_loop)
        {
            self.update_pointer();
            self.window.request_redraw();
            return;
        }
        if matches!(self.drag, Some(Drag::Tab { .. })) {
            self.window.request_redraw();
            return;
        }
        if matches!(self.drag, Some(Drag::Group { .. })) {
            self.group_drag_moved();
            return;
        }
        if matches!(self.drag, Some(Drag::HeaderClick { .. })) {
            self.header_click_moved();
            if !matches!(self.drag, Some(Drag::Selection { .. })) {
                return;
            }
        }
        if matches!(self.drag, Some(Drag::BroadcastClick { .. })) {
            self.broadcast_click_moved();
            if !matches!(self.drag, Some(Drag::Selection { .. })) {
                return;
            }
        }
        if let Some(Drag::Divider { node_path, axis }) = &self.drag {
            let along = match axis {
                Axis::Horizontal => position.x,
                Axis::Vertical => position.y,
            } as f32;
            let geometry = self.geometry();
            let node_path = node_path.clone();
            if self.workspace.set_divider(&node_path, along, geometry) {
                self.relayout();
            }
            return;
        }
        if matches!(self.drag, Some(Drag::TmuxBorder { .. })) {
            self.tmux_border_moved();
            return;
        }
        if let Some(Drag::Selection { pane: id, .. }) = self.drag
            && let Some(pane) = self.workspace.pane_mut(id)
            && !pane.app_mouse.active()
        {
            pane.update_selection(position);
            return;
        }
        let modifiers = self.modifiers;
        let over_active = self.pane_under_mouse() == self.workspace.active_pane_id()
            && self.hover.selection_bar.is_none();
        let Some(pane) = self.workspace.active_pane_mut() else {
            return;
        };
        // A gesture the application owns follows the pointer anywhere; a bare motion is
        // only reported over the application's rows of the active pane.
        if !pane.app_mouse.active()
            && !(over_active && pane.reports_at(&pane.pointer_hit(position).0))
        {
            return;
        }
        let cell = pane.mouse_cell(position);
        let mode = pane.mode();
        if let Some(bytes) = pane.app_mouse.motion(cell, modifiers, mode) {
            pane.terminal.write(bytes);
        }
    }

    pub(super) fn auto_scroll(&mut self, now: Instant) -> Option<Instant> {
        let position = self.mouse_position;
        let Some(Drag::Selection {
            pane: id,
            auto_scroll_deadline,
        }) = &mut self.drag
        else {
            return None;
        };
        let pane = self.workspace.pane_mut(*id)?;
        let delta = pane.auto_scroll_delta(position.y);
        if delta == 0 {
            *auto_scroll_deadline = None;
            return None;
        }
        match *auto_scroll_deadline {
            Some(deadline) if now < deadline => {}
            _ => {
                pane.scroll_timeline(delta as isize);
                pane.update_selection(position);
                *auto_scroll_deadline = Some(now + selection::AUTO_SCROLL_INTERVAL);
            }
        }
        *auto_scroll_deadline
    }

    pub(super) fn mouse_wheel(&mut self, delta: MouseScrollDelta) {
        // The menus fit in the window: "More..." pages long theme lists instead of a
        // scroll, and the wheel does nothing while a menu is open.
        if matches!(&self.overlay, Some(Overlay::Menu(_))) {
            return;
        }
        if self.overlay.is_some() {
            return;
        }
        // The screen is frozen in hint mode: scrolling under it would show nothing.
        if self
            .pane_under_mouse()
            .and_then(|id| self.workspace.pane(id))
            .is_some_and(|pane| pane.hints.is_some())
        {
            return;
        }
        let (position, modifiers) = (self.mouse_position, self.modifiers);
        if wheel_changes_font(modifiers, Platform::current()) {
            // Ctrl+wheel (Cmd+wheel on macOS) is Graphene's: the program never gets it, even in mouse mode.
            if let Some(id) = self.pane_under_mouse()
                && let Some(pane) = self.workspace.pane(id)
            {
                let cell_height = pane.layout.cell.height;
                let steps = font_wheel_steps(delta, &mut self.font_wheel_accumulator, cell_height);
                if steps != 0 {
                    self.step_pane_font(id, steps as f32);
                    self.window.request_redraw();
                }
            }
            return;
        }
        if let Some(id) = self.pane_under_mouse()
            && let Some(pane) = self.workspace.pane_mut(id)
        {
            let rows = pane.mouse_wheel(delta, position, modifiers);
            if rows != 0 {
                self.tips.scrolled(rows, pane.page_lines());
            }
        }
        // Scrolling moves another cell under the mouse, and hides the link tooltip.
        if !self.hover.tooltip_hidden && self.tooltip_uri().is_some() {
            self.window.request_redraw();
        }
        self.hover.tooltip_hidden = true;
        self.update_hover(false);
        self.update_pointer();
    }
}

/// Whether `position`, relative to the window surface, is out of it. While a button is
/// held, the pointer is still reported there, with negative or too large coordinates.
fn outside_window(position: PhysicalPosition<f64>, size: PhysicalSize<u32>) -> bool {
    position.x < 0.0
        || position.y < 0.0
        || position.x >= f64::from(size.width)
        || position.y >= f64::from(size.height)
}

/// Whether the wheel changes the font size of the pane under the mouse instead of going
/// to it: with `Ctrl` held (`Cmd` on macOS).
fn wheel_changes_font(modifiers: ModifiersState, platform: Platform) -> bool {
    platform.mouse_command(modifiers)
}

/// Font size steps of one wheel event, one point each: a line of `LineDelta` is a step,
/// and `PixelDelta` adds up in `accumulator` with a step per `cell_height`. Wheel up
/// (positive) makes the font bigger.
fn font_wheel_steps(delta: MouseScrollDelta, accumulator: &mut f64, cell_height: f32) -> i32 {
    *accumulator += match delta {
        MouseScrollDelta::LineDelta(_, y) => f64::from(y),
        MouseScrollDelta::PixelDelta(position) => position.y / f64::from(cell_height.max(1.0)),
    };
    let whole = accumulator.trunc();
    *accumulator -= whole;
    whole as i32
}

#[cfg(test)]
mod tests;
