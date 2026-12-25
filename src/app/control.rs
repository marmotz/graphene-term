//! The window side of the remote control: the actions the multiplexing server asks for
//! `graphene ctl`, done on the UI thread.

use std::time::{SystemTime, UNIX_EPOCH};

use uuid::Uuid;

use crate::mux::client::ControlCommand;
use crate::mux::control::{Action, ControlError, Kind, PaneInfo, Reply, TabInfo, WindowInfo};
use crate::terminal::pane::{Pane, lock};
use crate::timeline::Phase;
use crate::workspace::{TitleSource, Workspace};

use super::Session;
use super::quick::WindowMode;

impl Session {
    /// Does `command` in this window of `mode` and answers the server.
    pub(super) fn control(&mut self, command: ControlCommand, mode: WindowMode) {
        let result = match command.action {
            Action::Describe => Ok(Reply::Described(self.describe(mode))),
            Action::List | Action::Unknown => Err(ControlError::Unsupported),
        };
        if let Some(connection) = self.host.connection() {
            connection.command_done(command.request, result);
        }
    }

    /// The state of this window. The server adds what it knows itself: the id of the
    /// window, the directories and the programs of its panes.
    fn describe(&self, mode: WindowMode) -> WindowInfo {
        let (kind, shown) = match mode {
            WindowMode::Normal => (Kind::Normal, true),
            WindowMode::Quick(state) => (Kind::Quick, state.shown),
        };
        let focused = self.focused && shown;
        let focused_at = if focused {
            Some(SystemTime::now())
        } else {
            self.focus_lost_at
        };
        WindowInfo {
            kind,
            focused,
            focused_at_ms: focused_at.map(unix_ms),
            tabs: tabs(&self.workspace, |pane| {
                Some((pane.terminal.uuid()?, running_command(pane)))
            }),
            ..WindowInfo::default()
        }
    }
}

/// The command line running in `pane`, as its shell integration tells it.
fn running_command(pane: &Pane) -> Option<String> {
    let timeline = lock(&pane.terminal.timeline);
    let current = timeline.current();
    (current.phase == Phase::Running && !current.command.is_empty())
        .then(|| current.command.clone())
}

/// The tabs of `workspace`; `identify` tells the id of a pane and its running command,
/// `None` for a pane the server does not know, which is left out.
fn tabs<P: TitleSource>(
    workspace: &Workspace<P>,
    identify: impl Fn(&P) -> Option<(Uuid, Option<String>)>,
) -> Vec<TabInfo> {
    workspace
        .tabs()
        .iter()
        .enumerate()
        .map(|(index, tab)| TabInfo {
            id: tab.id,
            title: workspace.tab_title(index).unwrap_or_default(),
            active: index == workspace.active_index(),
            panes: tab
                .tree
                .leaves()
                .into_iter()
                .filter_map(|id| {
                    let (uuid, command) = identify(workspace.pane(id)?)?;
                    Some(PaneInfo {
                        id: uuid,
                        title: workspace.pane_title(id).unwrap_or_default(),
                        cwd: None,
                        command,
                        active: id == tab.active,
                    })
                })
                .collect(),
        })
        .collect()
}

/// `time` in milliseconds since the Unix epoch, `0` before it.
fn unix_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;

    /// A pane known by the server as `id`, with its title.
    struct Fake {
        id: Option<u128>,
        title: &'static str,
        command: Option<&'static str>,
    }

    impl TitleSource for Fake {
        fn osc_title(&self) -> Option<&str> {
            Some(self.title)
        }
        fn current_dir(&self) -> Option<PathBuf> {
            None
        }
        fn shell_name(&self) -> Option<String> {
            None
        }
    }

    fn described(workspace: &Workspace<Fake>) -> Vec<TabInfo> {
        tabs(workspace, |pane| {
            Some((Uuid::from_u128(pane.id?), pane.command.map(str::to_owned)))
        })
    }

    #[test]
    fn the_tabs_and_panes_are_described_with_their_ids_and_titles() {
        let mut workspace = Workspace::new();
        for (id, title, command) in [(1, "vim", Some("vim a.rs")), (2, "~", None)] {
            let pane = workspace.allocate_id();
            workspace.new_tab(
                pane,
                Fake {
                    id: Some(id),
                    title,
                    command,
                },
            );
        }
        workspace.select(0);
        let tabs = described(&workspace);
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs[0].id, workspace.tabs()[0].id);
        assert_eq!(tabs[0].title, "vim");
        assert!(tabs[0].active && !tabs[1].active);
        assert_eq!(
            tabs[0].panes,
            [PaneInfo {
                id: Uuid::from_u128(1),
                title: "vim".into(),
                cwd: None,
                command: Some("vim a.rs".into()),
                active: true,
            }]
        );
        assert_eq!(tabs[1].panes[0].command, None);
    }

    #[test]
    fn a_pane_unknown_to_the_server_is_left_out() {
        let mut workspace = Workspace::new();
        let pane = workspace.allocate_id();
        workspace.new_tab(
            pane,
            Fake {
                id: None,
                title: "local",
                command: None,
            },
        );
        assert!(described(&workspace)[0].panes.is_empty());
    }

    #[test]
    fn times_count_from_the_epoch() {
        assert_eq!(unix_ms(UNIX_EPOCH + Duration::from_millis(1500)), 1500);
        assert_eq!(unix_ms(UNIX_EPOCH - Duration::from_secs(1)), 0);
    }
}
