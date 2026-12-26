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
mod tests;
