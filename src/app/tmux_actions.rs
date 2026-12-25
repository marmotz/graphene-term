//! What the user does to the tabs and panes of tmux: Graphene only asks tmux, whose
//! notifications then change the workspace.

use crate::i18n::Direction;
use crate::renderer::chrome::dialog::Target;
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;
use crate::terminal::tmux::Request;
use crate::terminal::tmux::command;
use crate::terminal::tmux::session::{ControlSession, Step};
use crate::workspace::Workspace;
use crate::workspace::drop::DropTarget;
use crate::workspace::tmux::PaneSize;
use crate::workspace::tree::{Axis, Geometry};

use super::{Drag, Session};

/// An action on the tabs and panes of a tmux session.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TmuxAction<'a> {
    /// Opens a window, in the directory of this pane.
    NewWindow(PaneId),
    Split(PaneId, Axis),
    /// Ends the programs of a pane or a tab: the only action that does. The window, the
    /// control pane and the end of the control mode never lead here.
    Close(&'a Target),
    /// Names the window of the tab of this index, automatically without a title.
    Rename(usize, &'a str),
    Resize(PaneSize),
    Equalise(PaneId),
    Zoom(PaneId),
    /// Moves a pane to where it was dropped.
    Drop(PaneId, DropTarget),
    /// Moves a pane to a window of its own.
    Detach(PaneId),
}

impl TmuxAction<'_> {
    /// The commands of the action; none when it does not apply to the panes of `session`.
    fn steps<P>(
        &self,
        workspace: &Workspace<P>,
        session: &ControlSession,
        geometry: Geometry,
    ) -> Vec<Step> {
        self.try_steps(workspace, session, geometry)
            .unwrap_or_default()
    }

    fn try_steps<P>(
        &self,
        workspace: &Workspace<P>,
        session: &ControlSession,
        geometry: Geometry,
    ) -> Option<Vec<Step>> {
        let done = |command| vec![Step::send(command, Request::Done)];
        let dir = |pane| session.facts(pane).map(|facts| facts.dir.as_str());
        let several = |id| {
            let tab = &workspace.tabs()[workspace.tab_of(id)?];
            (!tab.is_single()).then_some(())
        };
        Some(match *self {
            Self::NewWindow(from) => {
                let command = command::new_window(dir(session.number(from)?));
                vec![Step::send(command, Request::NewWindow)]
            }
            Self::Split(id, axis) => {
                let pane = session.number(id)?;
                done(command::split_window(pane, axis, dir(pane)))
            }
            Self::Close(target) => close(target, workspace, session)
                .into_iter()
                .flat_map(done)
                .collect(),
            Self::Rename(index, title) => {
                let (_, window) = workspace.tabs().get(index)?.tmux_window()?;
                done(command::rename_window(window, title))
            }
            Self::Resize(size) => {
                let pane = session.number(size.pane)?;
                done(command::resize_pane(pane, size.axis, size.cells))
            }
            Self::Equalise(id) => {
                several(id)?;
                done(command::spread_panes(session.number(id)?))
            }
            Self::Zoom(id) => {
                several(id)?;
                done(command::zoom_pane(session.number(id)?))
            }
            Self::Drop(id, target) => {
                if !workspace.can_drop(id, target) {
                    return None;
                }
                let pane = session.number(id)?;
                match target {
                    DropTarget::Edge { pane: other, side } => {
                        join(pane, session.number(other)?, side)
                    }
                    DropTarget::Center { pane: other } => vec![
                        Step::send(
                            command::swap_panes(pane, session.number(other)?),
                            Request::Done,
                        ),
                        Step::send(command::select_pane(pane), Request::Done),
                        // tmux 3.2 does not tell the layouts of two panes exchanged.
                        ControlSession::LIST,
                    ],
                    DropTarget::Tab(index) => {
                        if workspace.tab_of(id) == Some(index) {
                            return None;
                        }
                        let (other, side) = workspace.tmux_place_in(index, geometry)?;
                        let (_, window) = workspace.tabs().get(index)?.tmux_window()?;
                        let mut steps = join(pane, session.number(other)?, side);
                        steps.push(Step::Show(window));
                        steps
                    }
                    DropTarget::NewTab => break_out(pane, several(id)),
                }
            }
            Self::Detach(id) => break_out(session.number(id)?, several(id)),
        })
    }
}

/// The commands ending the programs of `target`. Its whole window ends only when the target
/// holds all its panes: one opened since the user was asked goes on.
fn close<P>(target: &Target, workspace: &Workspace<P>, session: &ControlSession) -> Vec<String> {
    if target.whole_window() {
        return Vec::new();
    }
    let panes = target.panes(workspace);
    if let (Target::Tab(_), Some(first)) = (target, panes.first())
        && let Some(tab) = workspace
            .tab_of(*first)
            .and_then(|index| workspace.tabs().get(index))
        && let Some((_, window)) = tab.tmux_window()
        && session.number(*first).is_some()
        && tab.tree.leaves().iter().all(|id| panes.contains(id))
    {
        return vec![command::kill_window(window)];
    }
    panes
        .into_iter()
        .filter_map(|id| session.number(id))
        .map(command::kill_pane)
        .collect()
}

fn join(pane: u32, target: u32, side: Direction) -> Vec<Step> {
    vec![
        Step::send(command::join_pane(pane, target, side), Request::Done),
        ControlSession::LIST,
    ]
}

/// A pane alone in its window has one already.
fn break_out(pane: u32, several: Option<()>) -> Vec<Step> {
    several
        .map(|()| Step::send(command::break_pane(pane), Request::NewWindow))
        .into_iter()
        .collect()
}

impl Session {
    /// Asks `action` to the tmux session of the pane `id`, `false` when nothing was asked: `id`
    /// is not a pane of tmux, or the action does not apply.
    pub(super) fn act_on_tmux(&mut self, id: PaneId, action: &TmuxAction<'_>) -> bool {
        let Some(control) = self.workspace.tmux_control_of(id) else {
            return false;
        };
        let index = self.workspace.tab_of(id).unwrap_or_default();
        let geometry = self.tab_geometry(index);
        let steps = self
            .workspace
            .pane(control)
            .and_then(|pane| pane.tmux.as_ref())
            .map(|session| action.steps(&self.workspace, session, geometry))
            .unwrap_or_default();
        let asked = !steps.is_empty();
        self.run_tmux_steps(control, steps);
        asked
    }

    /// The active pane when it is one of tmux.
    pub(super) fn active_tmux_pane(&self) -> Option<PaneId> {
        self.workspace
            .active_pane_id()
            .filter(|&id| self.workspace.is_tmux_pane(id))
    }

    /// Zooms the active pane of the shown tab to the whole tab, or back.
    pub(super) fn toggle_zoom(&mut self) {
        if let Some(id) = self.active_tmux_pane() {
            self.act_on_tmux(id, &TmuxAction::Zoom(id));
        } else if self.workspace.toggle_zoom() {
            self.relayout();
            self.update_pointer();
        }
    }

    /// Gives the panes of the shown tab equal shares.
    pub(super) fn equalise(&mut self) {
        if let Some(id) = self.active_tmux_pane() {
            self.act_on_tmux(id, &TmuxAction::Equalise(id));
        } else if self.workspace.equalise() {
            self.relayout();
            self.update_pointer();
        }
    }

    /// Moves the active pane to a tab of its own.
    pub(super) fn detach_active_pane(&mut self) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        if self.workspace.is_tmux_pane(id) {
            self.act_on_tmux(id, &TmuxAction::Detach(id));
        } else if self.workspace.detach(id) {
            self.relayout();
            self.refresh_title();
            self.update_pointer();
        }
    }

    /// Names the tab `index`; an empty title goes back to the automatic one.
    pub(super) fn rename_tab(&mut self, index: usize, title: &str) {
        let Some(tab) = self.workspace.tabs().get(index) else {
            return;
        };
        if tab.is_tmux() {
            self.act_on_tmux(tab.active, &TmuxAction::Rename(index, title));
        } else if self.workspace.rename_tab(index, title) {
            self.refresh_title();
        }
    }

    /// The dragged border of tmux follows the pointer: its new place is asked for once for
    /// each cell.
    pub(super) fn tmux_border_moved(&mut self) {
        let (x, y) = self.mouse_pixel();
        let geometry = self.tab_geometry(self.workspace.active_index());
        let Some(Drag::TmuxBorder { border, asked }) = &mut self.drag else {
            return;
        };
        let size = border.dragged(x, y, geometry);
        if let Some(size) = size
            && asked.replace(size) != Some(size)
        {
            self.act_on_tmux(size.pane, &TmuxAction::Resize(size));
        }
    }

    /// Drops the pane `id` of tmux on `target`. `false` when nothing moves.
    pub(super) fn drop_tmux_pane(&mut self, id: PaneId, target: DropTarget) -> bool {
        let alone = self
            .workspace
            .tab_of(id)
            .is_some_and(|index| self.workspace.tabs()[index].is_single());
        if target == DropTarget::NewTab && alone {
            // The order of the tabs is the one of Graphene.
            return self.workspace.move_pane_to_new_tab(id);
        }
        self.act_on_tmux(id, &TmuxAction::Drop(id, target))
    }
}

/// The program that closing the pane of tmux ends, `None` for its shell. What tmux did not
/// tell yet counts as one: the user is asked rather than lose it.
pub(super) fn program_to_kill(pane: &Pane) -> Option<String> {
    let number = pane.terminal.tmux_pane()?;
    if pane.terminal.tmux_command_known() {
        pane.terminal.foreground_program()
    } else {
        Some(format!("tmux %{number}"))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::app::tmux::{show_window, show_windows};
    use crate::terminal::layout::{CellSize, Rect};
    use crate::terminal::pty::testing::{TmuxClient, TmuxServer, tmux_installed};
    use crate::terminal::tmux::command::Window;
    use crate::terminal::tmux::layout::testing::layout as text;
    use crate::terminal::tmux::{Notification, TmuxEvent};

    const CONTROL: PaneId = PaneId(0);
    const LOCAL: PaneId = PaneId(1);
    const PRINT: &str = "-P -F '#{window_id}'";

    fn geometry() -> Geometry {
        Geometry {
            area: Rect::from_size(800, 500),
            cell: CellSize {
                width: 10.0,
                height: 20.0,
            },
            divider: 1.0,
            title_bar: 20.0,
        }
    }

    /// A control pane then a local one, each in a tab; a pane is the one of tmux it shows.
    fn workspace() -> Workspace<u32> {
        let mut workspace = Workspace::new();
        for _ in 0..2 {
            let id = workspace.allocate_id();
            workspace.new_tab(id, u32::MAX);
        }
        workspace.select(0);
        workspace
    }

    /// The windows 1, of the panes 1 and 2 side by side, and 2, of the pane 3.
    fn attached() -> (Workspace<u32>, ControlSession) {
        let (mut ws, mut session) = (workspace(), ControlSession::default());
        let window = |id, pane, layout| Window {
            id,
            pane,
            active: id == 1,
            layout: text(layout),
            visible: text(layout),
            name: format!("w{id}"),
        };
        let windows = [
            window(1, 1, "80x24,0,0{40x24,0,0,1,39x24,41,0,2}"),
            window(2, 3, "80x24,0,0,3"),
        ];
        show_windows(&mut ws, &mut session, CONTROL, &windows, &mut |_, n, _| n);
        (ws, session)
    }

    /// The commands of `action`.
    fn commands(
        ws: &Workspace<u32>,
        session: &ControlSession,
        action: &TmuxAction<'_>,
    ) -> Vec<String> {
        let steps = action.steps(ws, session, geometry());
        steps
            .into_iter()
            .map(|step| match step {
                step if step == ControlSession::LIST => "list".to_owned(),
                Step::Send(command, Request::Done) => command.into_owned(),
                Step::Send(command, Request::NewWindow) => format!("{command} then show"),
                Step::Show(window) => format!("show {window}"),
                step => panic!("{step:?}"),
            })
            .collect()
    }

    #[test]
    fn each_action_sends_its_command() {
        let (ws, session) = attached();
        let id = |pane| session.panes[&pane];
        let size = PaneSize {
            pane: id(1),
            axis: Axis::Horizontal,
            cells: 42,
        };
        for (action, command) in [
            (
                TmuxAction::NewWindow(id(1)),
                format!("new-window {PRINT} then show"),
            ),
            (
                TmuxAction::Split(id(1), Axis::Horizontal),
                "split-window -h -t %1".into(),
            ),
            (
                TmuxAction::Split(id(3), Axis::Vertical),
                "split-window -v -t %3".into(),
            ),
            (
                TmuxAction::Rename(ws.tab_of(id(3)).unwrap(), "#(id)"),
                "rename-window -t @2 -- '##(id)'".into(),
            ),
            (TmuxAction::Resize(size), "resize-pane -x 42 -t %1".into()),
            (TmuxAction::Equalise(id(2)), "select-layout -E -t %2".into()),
            (TmuxAction::Zoom(id(2)), "resize-pane -Z -t %2".into()),
            (
                TmuxAction::Detach(id(2)),
                format!("break-pane {PRINT} -s %2 then show"),
            ),
        ] {
            assert_eq!(commands(&ws, &session, &action), [command], "{action:?}");
        }
        // A pane alone in its window.
        for action in [
            TmuxAction::Equalise(id(3)),
            TmuxAction::Zoom(id(3)),
            TmuxAction::Detach(id(3)),
        ] {
            assert!(commands(&ws, &session, &action).is_empty(), "{action:?}");
        }
    }

    #[test]
    fn a_program_starts_in_the_directory_of_the_active_pane() {
        let (ws, mut session) = attached();
        session.apply(&TmuxEvent::Notification(
            Notification::SubscriptionChanged {
                name: "graphene-dir".into(),
                session: 0,
                window: Some(1),
                pane: Some(1),
                value: "/srv/#(id)".into(),
            },
        ));
        let id = session.panes[&1];
        let split = TmuxAction::Split(id, Axis::Vertical);
        assert_eq!(
            commands(&ws, &session, &split),
            ["split-window -v -t %1 -c '/srv/##(id)'"]
        );
        assert_eq!(
            commands(&ws, &session, &TmuxAction::NewWindow(id)),
            [format!("new-window {PRINT} -c '/srv/##(id)' then show")]
        );
    }

    #[test]
    fn a_dropped_pane_is_moved_by_tmux() {
        let (ws, session) = attached();
        let id = |pane| session.panes[&pane];
        let dropped = |pane, target| commands(&ws, &session, &TmuxAction::Drop(id(pane), target));
        let edge = |pane, side| DropTarget::Edge {
            pane: id(pane),
            side,
        };
        assert_eq!(
            dropped(1, DropTarget::Center { pane: id(3) }),
            ["swap-pane -d -s %1 -t %3", "select-pane -t %1", "list"]
        );
        assert_eq!(
            dropped(1, edge(2, Direction::Up)),
            ["join-pane -v -b -s %1 -t %2", "list"]
        );
        assert_eq!(
            dropped(3, edge(2, Direction::Right)),
            ["join-pane -h -s %3 -t %2", "list"]
        );
        let tab = |pane| DropTarget::Tab(ws.tab_of(id(pane)).unwrap());
        assert_eq!(
            dropped(1, tab(3)),
            ["join-pane -h -s %1 -t %3", "list", "show 2"]
        );
        assert_eq!(
            dropped(1, DropTarget::NewTab),
            [format!("break-pane {PRINT} -s %1 then show")]
        );
        // On itself, its tab, a pane or a tab of Graphene.
        for target in [
            edge(1, Direction::Left),
            tab(2),
            DropTarget::Center { pane: LOCAL },
            DropTarget::Tab(ws.tab_of(LOCAL).unwrap()),
        ] {
            assert!(dropped(1, target).is_empty(), "{target:?}");
        }
    }

    #[test]
    fn only_closing_a_pane_or_a_tab_ends_its_programs() {
        let (mut ws, mut session) = attached();
        let id = |session: &ControlSession, pane| session.panes[&pane];
        let closed = |ws: &Workspace<u32>, session: &ControlSession, target: &Target| {
            commands(ws, session, &TmuxAction::Close(target))
        };
        let pane = Target::Pane(id(&session, 2));
        assert_eq!(closed(&ws, &session, &pane), ["kill-pane -t %2"]);
        let index = ws.tab_of(id(&session, 1)).unwrap();
        let tab = Target::tab(&ws, index).unwrap();
        assert_eq!(closed(&ws, &session, &tab), ["kill-window -t @1"]);
        // The window, the quick terminal, the control pane, a local one.
        for target in [
            Target::Window,
            Target::QuickTerminal,
            Target::Restart,
            Target::Pane(CONTROL),
            Target::Pane(LOCAL),
            Target::tab(&ws, 0).unwrap(),
        ] {
            let sent = closed(&ws, &session, &target);
            assert!(sent.is_empty(), "{target:?}: {sent:?}");
        }
        // A pane opened by tmux since the user was asked goes on.
        let layout = text("80x24,0,0{40x24,0,0,1,19x24,41,0,2,19x24,61,0,7}");
        let layouts = (layout.as_str(), layout.as_str());
        show_window(
            &mut ws,
            &mut session,
            CONTROL,
            1,
            None,
            layouts,
            &mut |_, n, _| n,
        );
        assert_eq!(
            closed(&ws, &session, &tab),
            ["kill-pane -t %1", "kill-pane -t %2"]
        );
        // The panes of a session that was left are gone: nothing more to end.
        ws.remove_tmux_tabs(CONTROL);
        assert!(closed(&ws, &session, &tab).is_empty());
        assert!(closed(&ws, &session, &pane).is_empty());
    }

    #[test]
    fn nothing_tmux_says_ends_a_program() {
        let (_, mut session) = attached();
        session.apply(&TmuxEvent::Reply {
            request: Request::Version,
            result: Ok(vec!["3.4".into()]),
        });
        let mut steps: Vec<Step> = session.detach().into_iter().collect();
        for event in [
            TmuxEvent::Notification(Notification::WindowClose(1)),
            TmuxEvent::Notification(Notification::UnlinkedWindowClose(2)),
            TmuxEvent::Notification(Notification::WindowAdd(3)),
            TmuxEvent::Exited(None),
            TmuxEvent::Nested,
        ] {
            steps.extend(session.apply(&event));
        }
        for step in steps {
            assert!(!format!("{step:?}").contains("kill"), "{step:?}");
        }
    }

    #[test]
    fn a_pane_of_another_session_is_left_alone() {
        let (ws, session) = attached();
        let other = ControlSession::default();
        let id = session.panes[&1];
        let target = Target::Pane(id);
        let index = ws.tab_of(id).unwrap();
        let tab = Target::tab(&ws, index).unwrap();
        for action in [
            TmuxAction::Close(&target),
            TmuxAction::Close(&tab),
            TmuxAction::Split(id, Axis::Vertical),
            TmuxAction::NewWindow(id),
        ] {
            assert!(commands(&ws, &other, &action).is_empty(), "{action:?}");
        }
    }

    /// The tabs of a real tmux session, as the window keeps them.
    struct Attached<'a> {
        client: &'a TmuxClient,
        ws: Workspace<u32>,
        session: ControlSession,
    }

    impl Attached<'_> {
        fn run(&mut self, steps: Vec<Step>) {
            for step in steps {
                match step {
                    Step::Send(command, request) => {
                        assert!(self.client.handle.send(&command, request), "{command}");
                    }
                    Step::TooOld(version) => panic!("tmux is too old: {version:?}"),
                    Step::Windows(windows) => show_windows(
                        &mut self.ws,
                        &mut self.session,
                        CONTROL,
                        &windows,
                        &mut |_, n, _| n,
                    ),
                    Step::Show(window) => self.session.awaited = Some(window),
                    Step::Resume(pane) => panic!("%{pane} was read too slowly"),
                }
            }
        }

        fn act(&mut self, action: &TmuxAction<'_>) {
            let steps = action.steps(&self.ws, &self.session, geometry());
            assert!(!steps.is_empty(), "{action:?}");
            self.run(steps);
        }

        /// The panes of tmux in each tab, in order.
        fn tabs(&self) -> Vec<Vec<u32>> {
            let tabs = self.ws.tabs().iter().filter(|tab| tab.is_tmux());
            tabs.map(|tab| {
                let panes = tab.tree.leaves();
                panes.iter().map(|id| *self.ws.pane(*id).unwrap()).collect()
            })
            .collect()
        }

        /// Follows tmux until `done`.
        fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
            let deadline = Instant::now() + Duration::from_secs(20);
            while !done(self) {
                assert!(
                    Instant::now() < deadline,
                    "{what}: {:?}, {:?}",
                    self.tabs(),
                    self.session
                );
                let wait = Duration::from_millis(50);
                let Ok(event) = self.client.events.recv_timeout(wait) else {
                    continue;
                };
                let steps = match &event {
                    TmuxEvent::Started => {
                        assert!(self.client.handle.greet());
                        Vec::new()
                    }
                    event => self.session.apply(event),
                };
                self.run(steps);
                let TmuxEvent::Notification(notification) = event else {
                    continue;
                };
                match notification {
                    Notification::LayoutChange {
                        window,
                        layout,
                        visible,
                        ..
                    } if self.ws.tmux_tab(CONTROL, window).is_some() => show_window(
                        &mut self.ws,
                        &mut self.session,
                        CONTROL,
                        window,
                        None,
                        (&layout, &visible),
                        &mut |_, n, _| n,
                    ),
                    Notification::WindowClose(window)
                    | Notification::UnlinkedWindowClose(window) => {
                        self.ws.remove_tmux_tab(CONTROL, window);
                    }
                    Notification::WindowRenamed { window, name } => {
                        if let Some(index) = self.ws.tmux_tab(CONTROL, window) {
                            self.ws.set_tmux_name(index, &name);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Splits, moves, names and closes the panes of a real tmux from both sides. Skipped
    /// without tmux.
    #[test]
    fn a_real_tmux_and_its_tabs_change_each_other() {
        if !tmux_installed() {
            return;
        }
        let server = TmuxServer::start("actions", "exec cat");
        let client = server.attach();
        let mut session = ControlSession::default();
        session.want_room(geometry(), Instant::now());
        let mut tmux = Attached {
            client: &client,
            ws: workspace(),
            session,
        };
        tmux.until("attached", |t| t.tabs() == [[0]]);
        let id = |t: &Attached<'_>, pane| t.session.panes[&pane];
        // From Graphene, then from tmux.
        let first = id(&tmux, 0);
        tmux.act(&TmuxAction::Split(first, Axis::Horizontal));
        tmux.until("split here", |t| t.tabs() == [[0, 1]]);
        server.run(&["split-window", "-v", "-t", "%1", "exec cat"]);
        tmux.until("split there", |t| t.tabs() == [[0, 1, 2]]);

        let size = PaneSize {
            pane: first,
            axis: Axis::Horizontal,
            cells: 25,
        };
        tmux.act(&TmuxAction::Resize(size));
        tmux.until("resized", |t| {
            let tab = &t.ws.tabs()[t.ws.tab_of(first).unwrap()];
            tab.tmux_size(first)
                .is_some_and(|(columns, _)| columns == 25)
        });
        let target = DropTarget::Center { pane: id(&tmux, 2) };
        tmux.act(&TmuxAction::Drop(first, target));
        tmux.until("swapped", |t| t.tabs() == [[2, 1, 0]]);
        tmux.act(&TmuxAction::Zoom(first));
        tmux.until("zoomed", |t| t.ws.tabs().iter().any(|tab| tab.zoomed));
        tmux.act(&TmuxAction::Detach(first));
        tmux.until("detached", |t| t.tabs() == [vec![2, 1], vec![0]]);
        let (moved, other) = (id(&tmux, 0), id(&tmux, 2));
        let side = Direction::Left;
        let edge = DropTarget::Edge { pane: other, side };
        tmux.act(&TmuxAction::Drop(moved, edge));
        tmux.until("joined", |t| t.tabs() == [[0, 2, 1]]);

        // Nothing of a name is run nor expanded.
        let name = "#(touch x) #{host} it's; kill-server";
        let index = tmux.ws.tab_of(other).unwrap();
        tmux.act(&TmuxAction::Rename(index, name));
        tmux.until("renamed", |t| {
            let mut tabs = t.ws.tabs().iter();
            tabs.any(|tab| tab.custom_title.as_deref() == Some(name))
        });

        let target = Target::Pane(id(&tmux, 0));
        tmux.act(&TmuxAction::Close(&target));
        tmux.until("closed here", |t| t.tabs() == [[2, 1]]);
        server.run(&["kill-pane", "-t", "%1"]);
        tmux.until("closed there", |t| t.tabs() == [[2]]);
        let from = id(&tmux, 2);
        tmux.act(&TmuxAction::NewWindow(from));
        tmux.until("new window", |t| t.tabs() == [[2], [3]]);
        let index = tmux.ws.tab_of(id(&tmux, 2)).unwrap();
        let tab = Target::tab(&tmux.ws, index).unwrap();
        tmux.act(&TmuxAction::Close(&tab));
        tmux.until("window closed", |t| t.tabs() == [[3]]);

        // Leaving ends nothing.
        let steps = tmux.session.detach().into_iter().collect();
        tmux.run(steps);
        let deadline = Instant::now() + Duration::from_secs(20);
        while client.handle.active() {
            assert!(Instant::now() < deadline, "tmux did not leave");
            std::thread::sleep(Duration::from_millis(20));
        }
        let left = server.run(&["list-panes", "-s", "-t", "work", "-F", "#{pane_id}"]);
        assert_eq!(left.trim(), "%3");
    }
}
