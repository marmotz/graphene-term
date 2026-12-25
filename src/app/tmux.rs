//! The tmux control mode of the panes (`tmux -CC`): the events of their gateways, the tabs
//! of the tmux windows, and the card of the control panes.

use std::collections::HashSet;
use std::time::Instant;

use crate::i18n::{self, Msg};
use crate::platform::opener;
use crate::renderer::UiFont;
use crate::renderer::chrome::pane_bar;
use crate::renderer::chrome::tab_bar::TabBarHit;
use crate::renderer::chrome::tmux_card::{
    TmuxButton, TmuxCardContent, TmuxCardHit, TmuxCardLayout,
};
use crate::terminal::layout::GridLayout;
use crate::terminal::pane::Pane;
use crate::terminal::tmux::command::{self, Window};
use crate::terminal::tmux::pane::grid_size;
use crate::terminal::tmux::session::{ControlSession, Step};
use crate::terminal::tmux::{self, Notification, Request, TmuxEvent, layout};
use crate::terminal::{EventProxy, PaneId, Terminal};
use crate::workspace::Workspace;
use crate::workspace::tmux::WindowLayout;
use crate::workspace::tree::{Geometry, Layout};

use super::application::earliest;
use super::{Drag, Overlay, Session};

impl Session {
    /// Handles an event from the control mode of the pane `id`; events of a pane already
    /// closed, or whose control mode was left, are dropped.
    pub(super) fn handle_tmux_event(&mut self, id: PaneId, event: &TmuxEvent) {
        if *event == TmuxEvent::Nested {
            self.leave_nested_tmux(id);
            return;
        }
        if matches!(event, TmuxEvent::Started | TmuxEvent::Exited(_)) {
            self.close_tmux_tabs(id);
        }
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        let steps = match event {
            TmuxEvent::Started => {
                let font_offset = std::mem::take(&mut pane.tmux_font_offset);
                pane.tmux = Some(ControlSession::new(font_offset));
                // What the mouse and the search were doing in the pane is over.
                pane.clear_selection();
                pane.close_search();
                if !pane.terminal.tmux.greet() {
                    log::debug!("tmux left its control mode at once");
                }
                Vec::new()
            }
            TmuxEvent::Exited(reason) => {
                if pane.tmux.take().is_none() {
                    return;
                }
                log::debug!("tmux left the control mode: {reason:?}");
                Vec::new()
            }
            event => match pane.tmux.as_mut() {
                Some(session) => session.apply(event),
                None => return,
            },
        };
        if *event == TmuxEvent::Started {
            self.measure_tmux_cells();
            self.want_tmux_size(self.geometry());
        }
        self.run_tmux_steps(id, steps);
        if let TmuxEvent::Notification(notification) = event {
            self.tmux_notified(id, notification);
        }
        self.tmux_card_changed(id);
    }

    /// `tmux -CC` was started in the pane `id`, itself one of tmux: its protocol would never
    /// show, and what is typed would be read as its commands. It is left, and the user told.
    fn leave_nested_tmux(&mut self, id: PaneId) {
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        // An empty line detaches a client in control mode.
        pane.terminal.write(b"\n".to_vec());
        pane.show_message(&i18n::text(self.lang, &Msg::TmuxNested));
    }

    /// Applies a change of the session of the control pane `id` to its tabs. The windows
    /// without tab are those of other sessions, or not listed yet.
    fn tmux_notified(&mut self, id: PaneId, notification: &Notification) {
        match notification {
            Notification::LayoutChange {
                window,
                layout,
                visible,
                ..
            } => {
                if self.workspace.tmux_tab(id, *window).is_some() {
                    self.change_tmux_tabs(id, |workspace, session, spawn| {
                        show_window(
                            workspace,
                            session,
                            id,
                            *window,
                            None,
                            (layout, visible),
                            spawn,
                        );
                    });
                }
            }
            Notification::WindowClose(window) | Notification::UnlinkedWindowClose(window) => {
                if self.workspace.tmux_tab(id, *window).is_some() {
                    self.change_tmux_tabs(id, |workspace, session, _| {
                        workspace.remove_tmux_tab(id, *window);
                        forget_panes(workspace, session);
                    });
                }
            }
            Notification::WindowRenamed { window, name } => {
                if let Some(index) = self.workspace.tmux_tab(id, *window) {
                    self.workspace.set_tmux_name(index, name);
                    self.refresh_title();
                    self.window.request_redraw();
                }
            }
            Notification::WindowPaneChanged { pane, .. } => {
                let shown = self
                    .workspace
                    .pane(id)
                    .and_then(|control| control.tmux.as_ref()?.panes.get(pane).copied());
                if let Some(shown) = shown {
                    let old = self.workspace.active_pane_id();
                    self.workspace.activate_tmux_pane(shown);
                    self.focus_changed(old);
                }
            }
            Notification::SubscriptionChanged {
                pane: Some(pane), ..
            } => self.tell_tmux_facts(id, Some(*pane)),
            _ => {}
        }
    }

    /// Changes the tabs of the session of the control pane `control` with `change`, which
    /// gets what opens the pane of a tmux one, then lays the window out again.
    fn change_tmux_tabs(
        &mut self,
        control: PaneId,
        change: impl FnOnce(&mut Workspace<Pane>, &mut ControlSession, &mut Spawn<'_, Pane>),
    ) {
        let Some(pane) = self.workspace.pane_mut(control) else {
            return;
        };
        let Some(mut session) = pane.tmux.take() else {
            return;
        };
        let gateway = pane.terminal.tmux.clone();
        let here = session
            .summary
            .as_ref()
            .is_some_and(|summary| opener::hostname().as_deref() == Some(&summary.host));
        let (proxy, config) = (self.proxy.clone(), self.term_config.clone());
        let geometry = self.geometry();
        let (cell, font_offset) = (session.cell.unwrap_or(geometry.cell), session.font_offset);
        let mut spawn = |id: PaneId, tmux_pane: u32, (columns, lines): (usize, usize)| {
            let layout = GridLayout::exact(geometry.area, cell, columns, lines);
            let terminal = Terminal::of_tmux(
                &gateway,
                tmux_pane,
                here,
                EventProxy::of_tmux(proxy.clone(), id),
                layout.window_size(),
                config.clone(),
            );
            Pane::new(id, terminal, layout, font_offset)
        };
        let old = self.workspace.active_pane_id();
        let tabs = tab_ids(&self.workspace);
        change(&mut self.workspace, &mut session, &mut spawn);
        if let Some(pane) = self.workspace.pane_mut(control) {
            pane.tmux = Some(session);
        }
        self.tmux_tabs_changed(old, tabs != tab_ids(&self.workspace));
        self.tell_tmux_facts(control, None);
    }

    /// After panes of tmux came or went, and tabs when `tabs`: what is done with the tabs
    /// by their place stops. `old` was the active pane.
    fn tmux_tabs_changed(&mut self, old: Option<PaneId>, tabs: bool) {
        if tabs {
            match self.drag {
                Some(Drag::Pane { .. }) => self.cancel_pane_drag(),
                Some(Drag::Tab { .. } | Drag::Divider { .. } | Drag::TmuxBorder { .. }) => {
                    self.drag = None;
                }
                _ => {}
            }
            if matches!(self.overlay, Some(Overlay::Menu(_))) {
                if self.hint_menu.is_some() {
                    self.close_hints();
                }
                self.overlay = None;
            }
        }
        self.forget_closed_panes();
        self.focus_changed(old);
    }

    /// Gives the panes of tmux what runs in them: `only` one, or all those of the session of
    /// `control`.
    fn tell_tmux_facts(&mut self, control: PaneId, only: Option<u32>) {
        let Some(session) = self
            .workspace
            .pane(control)
            .and_then(|pane| pane.tmux.as_ref())
        else {
            return;
        };
        let told: Vec<_> = session
            .panes
            .iter()
            .filter(|(tmux_pane, _)| only.is_none_or(|only| only == **tmux_pane))
            .filter_map(|(tmux_pane, id)| Some((*id, session.facts(*tmux_pane)?.clone())))
            .collect();
        for (id, facts) in told {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.terminal.set_tmux_command(&facts.command);
                pane.terminal.set_tmux_dir(&facts.dir);
            }
        }
    }

    /// Closes the tabs of the session of the control pane `control`, whose programs go on in
    /// tmux.
    pub(super) fn close_tmux_tabs(&mut self, control: PaneId) {
        let old = self.workspace.active_pane_id();
        if self.workspace.remove_tmux_tabs(control) {
            self.tmux_tabs_changed(old, true);
        }
    }

    /// Tells tmux the active pane when it is one of its own.
    pub(super) fn select_tmux_pane(&mut self) {
        let selected = self.workspace.active_tab().and_then(|tab| {
            let (control, window) = tab.tmux_window()?;
            let pane = self.workspace.pane(tab.active)?.terminal.tmux_pane()?;
            Some((control, window, pane))
        });
        let Some((control, window, pane)) = selected else {
            return;
        };
        let step = self
            .workspace
            .pane_mut(control)
            .and_then(|control| control.tmux.as_mut())
            .and_then(|session| session.select(window, pane));
        self.run_tmux_steps(control, step.into_iter().collect());
    }

    /// The windows of tmux have the room of `geometry`, in cells of the font of their session.
    pub(super) fn want_tmux_size(&mut self, geometry: Geometry) {
        let now = Instant::now();
        for (_, pane) in self.workspace.panes_mut() {
            if let Some(session) = &mut pane.tmux {
                session.want_room(geometry, now);
            }
        }
    }

    /// Gives every pane of the session of `control`, those to come included, the font offset
    /// `offset`. `false` when they have it.
    pub(super) fn set_tmux_font_offset(&mut self, control: PaneId, offset: f32) -> bool {
        let Some(session) = self
            .workspace
            .pane_mut(control)
            .and_then(|pane| pane.tmux.as_mut())
        else {
            return false;
        };
        if session.font_offset == offset {
            return false;
        }
        session.font_offset = offset;
        let shown: Vec<_> = session.panes.values().copied().collect();
        for id in shown {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.font_offset = offset;
            }
        }
        true
    }

    /// Tells tmux the size of the window once it has settled. When to come back.
    pub(super) fn tmux_tick(&mut self, now: Instant) -> Option<Instant> {
        let mut deadline = None;
        let mut due = Vec::new();
        for (id, pane) in self.workspace.panes_mut() {
            if let Some(session) = &mut pane.tmux {
                due.extend(session.size.tick(now).map(|step| (id, step)));
                deadline = earliest(deadline, session.size.deadline());
            }
        }
        for (id, step) in due {
            self.run_tmux_steps(id, vec![step]);
        }
        deadline
    }

    /// The control pane of the tmux tab under the mouse.
    pub(super) fn tmux_tab_under_mouse(&self) -> Option<PaneId> {
        if self.overlay.is_some() || self.drag.is_some() {
            return None;
        }
        let (x, y) = self.mouse_pixel();
        match self.tab_bar().hit(x, y)? {
            TabBarHit::Tab(index) => self.workspace.tabs().get(index)?.tmux_control(),
            _ => None,
        }
    }

    /// The session and the host of the tmux tab under the mouse.
    pub(super) fn tmux_tab_tooltip(&self) -> Option<String> {
        let control = self.workspace.pane(self.hovered_tmux_tab?)?;
        let summary = control.tmux.as_ref()?.summary.as_ref()?;
        let message = Msg::TmuxTab {
            session: summary.name.clone(),
            host: summary.host.clone(),
        };
        Some(i18n::text(self.lang, &message).to_string())
    }

    pub(super) fn run_tmux_steps(&mut self, id: PaneId, steps: Vec<Step>) {
        for step in steps {
            match step {
                Step::Send(command, request) => {
                    if let Some(pane) = self.workspace.pane(id)
                        && !pane.terminal.tmux.send(&command, request)
                    {
                        log::debug!("tmux is leaving, command not sent: {command}");
                    }
                }
                Step::TooOld(version) => {
                    log::warn!("tmux is too old for its control mode: {version:?}");
                    self.tmux_too_old = Some(version);
                    // The banner takes a strip above the panes.
                    self.relayout();
                }
                Step::Windows(windows) => {
                    self.change_tmux_tabs(id, |workspace, session, spawn| {
                        show_windows(workspace, session, id, &windows, spawn);
                    });
                }
                Step::Resume(tmux_pane) => self.resume_tmux_pane(id, tmux_pane),
                Step::Show(window) => {
                    let session = self.workspace.pane_mut(id).and_then(|p| p.tmux.as_mut());
                    if let Some(session) = session {
                        session.awaited = Some(window);
                    }
                    self.change_tmux_tabs(id, |workspace, session, _| {
                        show_awaited(workspace, session, id);
                    });
                }
            }
        }
    }

    /// tmux paused `tmux_pane`, a pane of the session of `control`, whose output was read too
    /// slowly: it goes on, from what the pane now shows.
    fn resume_tmux_pane(&self, control: PaneId, tmux_pane: u32) {
        let Some(control) = self.workspace.pane(control) else {
            return;
        };
        let shown = control
            .tmux
            .as_ref()
            .and_then(|session| self.workspace.pane(*session.panes.get(&tmux_pane)?));
        match shown {
            Some(pane) => pane.terminal.resume_tmux(),
            // It is captured once it is shown.
            None => {
                control
                    .terminal
                    .tmux
                    .send(&command::continue_pane(tmux_pane), Request::Done);
            }
        }
    }

    /// Detaches the tmux sessions of the window before its programs stop.
    pub(super) fn leave_tmux_sessions(&self) {
        tmux::leave(self.workspace.panes().map(|(_, pane)| &pane.terminal.tmux));
    }

    /// The card of the pane `id` appears, changes or goes away.
    fn tmux_card_changed(&mut self, id: PaneId) {
        if self.workspace.is_visible(id) {
            self.window.request_redraw();
        }
    }

    /// The cards of the control panes of `layout`.
    pub(super) fn tmux_cards(&mut self, layout: &Layout) -> Vec<TmuxCardLayout> {
        let chrome = self.ui_metrics(UiFont::Chrome);
        let title = self.ui_metrics(UiFont::Palette);
        let lang = self.lang;
        let renderer = &mut self.renderer;
        layout
            .panes
            .iter()
            .filter_map(|&(id, rect)| {
                let session = self.workspace.pane(id)?.tmux.as_ref()?;
                let (_, content) = pane_bar::split(rect, pane_bar::height(chrome));
                Some(TmuxCardLayout::new(
                    id,
                    content,
                    &TmuxCardContent::new(session, lang),
                    chrome,
                    title,
                    |font, text| renderer.ui_text_width(font, text),
                ))
            })
            .collect()
    }

    /// What of the cards drawn last is under the mouse, with the pane it is in.
    pub(super) fn tmux_card_under_mouse(&self) -> Option<(PaneId, TmuxCardHit)> {
        let (x, y) = self.mouse_pixel();
        self.tmux_cards_drawn
            .iter()
            // The session may have ended since.
            .filter(|card| {
                self.workspace.is_visible(card.pane)
                    && self
                        .workspace
                        .pane(card.pane)
                        .is_some_and(|pane| pane.tmux.is_some())
            })
            .find_map(|card| Some((card.pane, card.hit(x, y)?)))
    }

    /// A left press on `hit` in the control pane `id`.
    pub(super) fn tmux_card_press(&mut self, id: PaneId, hit: TmuxCardHit) {
        if self.workspace.active_pane_id() != Some(id) {
            self.focus_pane(id);
        }
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        match hit {
            TmuxCardHit::Button(TmuxButton::Detach) => {
                let step = pane.tmux.as_mut().and_then(ControlSession::detach);
                self.run_tmux_steps(id, step.into_iter().collect());
            }
            TmuxCardHit::Button(TmuxButton::ForceExit) => {
                pane.terminal.tmux.force_exit();
                pane.tmux = None;
                self.close_tmux_tabs(id);
            }
            TmuxCardHit::Backdrop => return,
        }
        self.tmux_card_changed(id);
        self.update_pointer();
    }
}

/// Opens the pane of the workspace that shows a pane of tmux, of the size it has in cells.
pub(super) type Spawn<'a, P> = dyn FnMut(PaneId, u32, (usize, usize)) -> P + 'a;

fn tab_ids<P>(workspace: &Workspace<P>) -> Vec<uuid::Uuid> {
    workspace.tabs().iter().map(|tab| tab.id).collect()
}

/// Gives the session of the pane `control` one tab for each of `windows`, which are all it
/// has. The first time, its current window is shown, unless the user went elsewhere.
pub(super) fn show_windows<P>(
    workspace: &mut Workspace<P>,
    session: &mut ControlSession,
    control: PaneId,
    windows: &[Window],
    spawn: &mut Spawn<'_, P>,
) {
    let listed: HashSet<u32> = windows.iter().map(|window| window.id).collect();
    for window in workspace.tmux_windows(control) {
        if !listed.contains(&window) {
            workspace.remove_tmux_tab(control, window);
        }
    }
    for window in windows {
        let layouts = (window.layout.as_str(), window.visible.as_str());
        let name = Some(window.name.as_str());
        show_window(workspace, session, control, window.id, name, layouts, spawn);
    }
    forget_panes(workspace, session);
    if !std::mem::replace(&mut session.attached, true)
        && workspace.active_pane_id() == Some(control)
        && let Some(current) = windows.iter().find(|window| window.active)
        && let Some(index) = workspace.tmux_tab(control, current.id)
    {
        workspace.select(index);
    }
    show_awaited(workspace, session, control);
}

/// Shows the window the session of `control` waits for, once it has its tab.
fn show_awaited<P>(workspace: &mut Workspace<P>, session: &mut ControlSession, control: PaneId) {
    if let Some(window) = session.awaited
        && let Some(index) = workspace.tmux_tab(control, window)
    {
        workspace.select(index);
        session.awaited = None;
    }
}

/// Shows the window `window` with its layouts, whole then visible, in its tab, opened when
/// it has none. `name` is `None` when it did not change.
pub(super) fn show_window<P>(
    workspace: &mut Workspace<P>,
    session: &mut ControlSession,
    control: PaneId,
    window: u32,
    name: Option<&str>,
    (whole, visible): (&str, &str),
    spawn: &mut Spawn<'_, P>,
) {
    let (whole, visible) = match (layout::parse(whole), layout::parse(visible)) {
        (Ok(whole), Ok(visible)) => (whole, visible),
        (Err(error), _) | (_, Err(error)) => {
            log::warn!("unreadable layout of the tmux window {window}: {error:?}");
            return;
        }
    };
    let tab = workspace.tmux_tab(control, window);
    let mut added = Vec::new();
    for (tmux_pane, cell) in whole.panes() {
        // A pane that came from another window is opened again: the old one goes away with
        // the layout of its window.
        let shown = session
            .panes
            .get(&tmux_pane)
            .is_some_and(|id| tab.is_some() && workspace.tab_of(*id) == tab);
        if !shown {
            let id = workspace.allocate_id();
            let size = grid_size(cell.width as usize, cell.height as usize);
            added.push((id, spawn(id, tmux_pane, size)));
            session.panes.insert(tmux_pane, id);
        }
    }
    let panes = &session.panes;
    let Some(layout) = WindowLayout::new(&whole, &visible, &|pane| panes.get(&pane).copied())
    else {
        log::warn!("the layouts of the tmux window {window} do not match");
        return;
    };
    let active = session
        .selected
        .get(&window)
        .and_then(|pane| panes.get(pane))
        .copied();
    match tab {
        Some(index) => {
            workspace.set_tmux_layout(index, layout, added);
            if let Some(name) = name {
                workspace.set_tmux_name(index, name);
            }
            if let Some(active) = active {
                workspace.activate_tmux_pane(active);
            }
        }
        None => {
            let Some(active) = active.or_else(|| added.first().map(|(id, _)| *id)) else {
                return;
            };
            let name = name.unwrap_or_default();
            workspace.insert_tmux_tab((control, window), name, layout, active, added);
        }
    }
    forget_panes(workspace, session);
}

/// Drops the panes that are no longer shown from `session`.
fn forget_panes<P>(workspace: &Workspace<P>, session: &mut ControlSession) {
    session
        .panes
        .retain(|_, id| workspace.tab_of(*id).is_some());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::tmux::layout::testing::layout as text;

    /// A pane of the workspace: the one of tmux it shows, with its size.
    type Fake = (u32, (usize, usize));

    const CONTROL: PaneId = PaneId(0);

    fn workspace() -> Workspace<Fake> {
        let mut workspace = Workspace::new();
        for _ in 0..2 {
            let id = workspace.allocate_id();
            workspace.new_tab(id, (u32::MAX, (0, 0)));
        }
        workspace.select(0);
        workspace
    }

    fn window(id: u32, pane: u32, layout: &str, active: bool) -> Window {
        Window {
            id,
            pane,
            active,
            layout: text(layout),
            visible: text(layout),
            name: format!("w{id}"),
        }
    }

    fn spawn(_: PaneId, pane: u32, size: (usize, usize)) -> Fake {
        (pane, size)
    }

    fn list(workspace: &mut Workspace<Fake>, session: &mut ControlSession, windows: &[Window]) {
        session.selected = windows.iter().map(|w| (w.id, w.pane)).collect();
        show_windows(workspace, session, CONTROL, windows, &mut spawn);
    }

    fn change(workspace: &mut Workspace<Fake>, session: &mut ControlSession, id: u32, to: &str) {
        let layout = text(to);
        let layouts = (layout.as_str(), layout.as_str());
        show_window(workspace, session, CONTROL, id, None, layouts, &mut spawn);
    }

    /// The panes of tmux in the tab of the window `id`.
    fn shown(workspace: &Workspace<Fake>, id: u32) -> Vec<u32> {
        let tab = &workspace.tabs()[workspace.tmux_tab(CONTROL, id).unwrap()];
        let panes = tab.tree.leaves();
        panes
            .iter()
            .map(|id| workspace.pane(*id).unwrap().0)
            .collect()
    }

    #[test]
    fn each_window_gets_a_tab_and_the_current_one_is_shown() {
        let (mut ws, mut session) = (workspace(), ControlSession::default());
        let split = "80x24,0,0{40x24,0,0,1,39x24,41,0,2}";
        let windows = [
            window(1, 0, "80x24,0,0,0", false),
            window(2, 2, split, true),
        ];
        list(&mut ws, &mut session, &windows);
        assert_eq!(ws.tabs().len(), 4);
        assert_eq!(ws.active_index(), ws.tmux_tab(CONTROL, 2).unwrap());
        assert_eq!(shown(&ws, 2), [1, 2]);
        assert_eq!(ws.active_pane(), Some(&(2, (39, 24))));
        assert_eq!(session.panes.len(), 3);
        // Listed again, nothing is opened twice and the shown tab does not change.
        ws.select(0);
        let before = session.panes.clone();
        list(&mut ws, &mut session, &windows);
        assert_eq!((ws.active_index(), &session.panes), (0, &before));
        // A window gone meanwhile loses its tab, a new one gets its own.
        list(
            &mut ws,
            &mut session,
            &[
                window(2, 2, split, false),
                window(3, 5, "80x24,0,0,5", true),
            ],
        );
        assert_eq!(ws.tmux_windows(CONTROL), [2, 3]);
        assert_eq!(ws.active_index(), 0);
        assert!(!session.panes.contains_key(&0));
    }

    #[test]
    fn a_window_asked_for_is_shown_once_it_has_its_tab() {
        let (mut ws, mut session) = (workspace(), ControlSession::default());
        let first = window(1, 0, "80x24,0,0,0", true);
        list(&mut ws, &mut session, std::slice::from_ref(&first));
        ws.select(0);
        // Told before its tab is there, then after.
        session.awaited = Some(2);
        show_awaited(&mut ws, &mut session, CONTROL);
        assert_eq!((ws.active_index(), session.awaited), (0, Some(2)));
        let second = window(2, 1, "80x24,0,0,1", true);
        list(&mut ws, &mut session, &[first, second]);
        assert_eq!(Some(ws.active_index()), ws.tmux_tab(CONTROL, 2));
        assert_eq!(session.awaited, None);
        session.awaited = Some(1);
        show_awaited(&mut ws, &mut session, CONTROL);
        assert_eq!(Some(ws.active_index()), ws.tmux_tab(CONTROL, 1));
    }

    #[test]
    fn the_user_who_left_the_control_pane_stays_where_they_are() {
        let (mut ws, mut session) = (workspace(), ControlSession::default());
        ws.select(1);
        let shown = ws.active_pane_id();
        list(&mut ws, &mut session, &[window(1, 0, "80x24,0,0,0", true)]);
        assert_eq!(ws.active_pane_id(), shown);
    }

    #[test]
    fn a_new_layout_opens_and_closes_its_panes() {
        let (mut ws, mut session) = (workspace(), ControlSession::default());
        list(&mut ws, &mut session, &[window(1, 0, "80x24,0,0,0", true)]);
        let first = session.panes[&0];
        // tmux may name the active pane before its layout.
        session.selected.insert(1, 4);
        change(
            &mut ws,
            &mut session,
            1,
            "80x24,0,0[80x12,0,0,0,80x11,0,13,4]",
        );
        assert_eq!(shown(&ws, 1), [0, 4]);
        assert_eq!(session.panes[&0], first, "the pane there stays");
        assert_eq!(ws.active_pane(), Some(&(4, (80, 11))));
        change(&mut ws, &mut session, 1, "80x24,0,0,4");
        assert_eq!(shown(&ws, 1), [4]);
        assert!(ws.pane(first).is_none() && !session.panes.contains_key(&0));
        // An unreadable layout changes nothing.
        let layouts = ("nonsense", "nonsense");
        show_window(&mut ws, &mut session, CONTROL, 1, None, layouts, &mut spawn);
        assert_eq!(shown(&ws, 1), [4]);
    }

    #[test]
    fn a_pane_moved_to_another_window_is_opened_there() {
        let (mut ws, mut session) = (workspace(), ControlSession::default());
        list(
            &mut ws,
            &mut session,
            &[
                window(1, 0, "80x24,0,0[80x12,0,0,0,80x11,0,13,1]", true),
                window(2, 2, "80x24,0,0,2", false),
            ],
        );
        change(
            &mut ws,
            &mut session,
            2,
            "80x24,0,0[80x12,0,0,2,80x11,0,13,1]",
        );
        change(&mut ws, &mut session, 1, "80x24,0,0,0");
        assert_eq!((shown(&ws, 1), shown(&ws, 2)), (vec![0], vec![2, 1]));
        let moved = session.panes[&1];
        assert_eq!(ws.tab_of(moved), ws.tmux_tab(CONTROL, 2));
    }
}
