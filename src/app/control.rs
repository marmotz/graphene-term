//! The window side of the remote control: the actions the multiplexing server asks for
//! `graphene ctl`, done on the UI thread.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alacritty_terminal::term::TermMode;
use uuid::Uuid;
use winit::event_loop::ActiveEventLoop;

use crate::config::{self, OnClose};
use crate::mux::client::{ControlCommand, Watching};
use crate::mux::control::events::{Change, Shape, changes};
use crate::mux::control::typing::{key_presses, typed_text};
use crate::mux::control::{
    Action, ControlError, Created, CreatedTab, Focused, Kind, PaneInfo, PaneLaunch, Reply, Share,
    SplitSide, TabInfo, Target, TextRange, WindowInfo, named, text,
};
use crate::quick_terminal::QuickCommand;
use crate::renderer::chrome::dialog;
use crate::settings::is_wayland;
use crate::terminal::PaneId;
use crate::terminal::pane::{Pane, lock};
use crate::timeline::{Phase, Status};
use crate::workspace::tree::Axis;
use crate::workspace::{Tab, TitleSource, Workspace};

use super::panes::PaneStart;
use super::quick::WindowMode;
use super::{Drag, Session};

impl Session {
    /// Does `command` in this window of `mode` and answers the server.
    pub(super) fn control(
        &mut self,
        command: ControlCommand,
        mode: WindowMode,
        event_loop: &ActiveEventLoop,
    ) {
        let place = || {
            place(&self.workspace, &command.target, |pane| {
                pane.terminal.uuid()
            })
        };
        let result = match command.action {
            Action::Describe => Ok(Reply::Described(self.describe(mode))),
            Action::NewTab { title, launch } => self.remote_new_tab(title.as_deref(), &launch),
            Action::OpenLayout { name } => self.remote_open_layout(&name),
            Action::Split {
                side,
                share,
                launch,
            } => place().and_then(|place| self.remote_split(place, side, share, &launch)),
            Action::Close => place().map(|place| self.remote_close(place, event_loop)),
            Action::Focus => place().map(|place| self.remote_focus(place, event_loop)),
            Action::SendText { text } => place().and_then(|place| {
                self.remote_type(place, |_, _| Ok(vec![typed_text(&text).into_bytes()]))
            }),
            Action::SendKey { keys } => place().and_then(|place| {
                self.remote_type(place, |mode, level| key_presses(&keys, mode, level))
            }),
            Action::GetText { range, ansi } => {
                place().and_then(|place| self.remote_read(place, range, ansi))
            }
            // Done by the application, which holds the state of the quick terminal.
            Action::Show | Action::Hide if self.quick => Ok(Reply::Done),
            Action::Show
            | Action::Hide
            | Action::List
            | Action::NewWindow { .. }
            | Action::Watch { .. }
            | Action::Unknown => Err(ControlError::Unsupported),
        };
        if let Some(connection) = self.host.connection() {
            connection.command_done(command.request, result);
        }
    }

    /// Opens a tab as the shortcut does, titled `title`, its pane started by `launch`.
    fn remote_new_tab(
        &mut self,
        title: Option<&str>,
        launch: &PaneLaunch,
    ) -> Result<Reply, ControlError> {
        let start = pane_start(launch, Path::is_dir)?;
        self.end_drag();
        let id = self.new_tab_with(start).ok_or(ControlError::SpawnFailed)?;
        if let Some(title) = title {
            self.workspace
                .rename_tab(self.workspace.active_index(), title);
            self.refresh_title();
        }
        self.created(id)
    }

    /// Opens the tabs of the layout `name` as the command palette does.
    fn remote_open_layout(&mut self, name: &str) -> Result<Reply, ControlError> {
        let (dir, home) = (config::config_dir(), home());
        let (layout, errors) = named::load_layout(dir.as_deref(), name, home.as_deref())?;
        self.end_drag();
        let tabs = self.append_layout(name, &layout, errors, false);
        created_tabs(&self.workspace, &tabs, |pane| pane.terminal.uuid())
            .map(Reply::Created)
            .ok_or(ControlError::SpawnFailed)
    }

    /// Splits the pane at `place` as the shortcut does once it has the focus.
    fn remote_split(
        &mut self,
        place: Place,
        side: SplitSide,
        share: Share,
        launch: &PaneLaunch,
    ) -> Result<Reply, ControlError> {
        let start = pane_start(launch, Path::is_dir)?;
        // tmux starts the programs of its panes, which have no id here.
        let tmux = match place {
            Place::Pane(id) => self.workspace.is_tmux_pane(id),
            Place::Tab(index) => self.workspace.tabs().get(index).is_some_and(Tab::is_tmux),
            Place::Window => self.active_tmux_pane().is_some(),
        };
        if tmux {
            return Err(ControlError::Unsupported);
        }
        let axis = match side {
            SplitSide::Right => Axis::Horizontal,
            SplitSide::Down => Axis::Vertical,
        };
        let before = self.workspace.active_pane_id();
        self.show_place(place);
        let opened = if self
            .workspace
            .can_split_at(axis, share.ratio(), self.geometry())
        {
            self.split_with(axis, share.ratio(), start)
                .ok_or(ControlError::SpawnFailed)
        } else {
            Err(ControlError::NoRoom)
        };
        match opened {
            Ok(id) => self.created(id),
            Err(error) => {
                if let Some(before) = before {
                    self.focus_pane(before);
                }
                Err(error)
            }
        }
    }

    /// The ids of the new pane `id` and of its tab.
    fn created(&self, id: PaneId) -> Result<Reply, ControlError> {
        let tab = self
            .workspace
            .tab_of(id)
            .and_then(|index| self.workspace.tabs().get(index));
        let pane = self
            .workspace
            .pane(id)
            .and_then(|pane| pane.terminal.uuid());
        match (tab, pane) {
            (Some(tab), Some(pane)) => Ok(Reply::Created(Created {
                tab: tab.id,
                pane,
                ..Created::default()
            })),
            _ => Err(ControlError::SpawnFailed),
        }
    }

    /// Closes what is at `place` without asking.
    fn remote_close(&mut self, place: Place, event_loop: &ActiveEventLoop) -> Reply {
        let target = match place {
            Place::Pane(id) => dialog::Target::Pane(id),
            Place::Tab(index) => match dialog::Target::tab(&self.workspace, index) {
                Some(target) => target,
                None => return Reply::Done,
            },
            Place::Window => dialog::Target::Window,
        };
        // As `request_close`: nothing goes on in the background without a program.
        let background = place == Place::Window
            && !self.quick
            && !self.host.is_local()
            && self
                .workspace
                .panes()
                .any(|(_, pane)| pane.program_to_end().is_some());
        if keeps_programs(self.on_close, background) {
            self.close_keeping(event_loop);
        } else {
            self.close(&target, event_loop);
        }
        Reply::Done
    }

    /// Shows what is at `place`, gives it the focus and brings the window to the front.
    fn remote_focus(&mut self, place: Place, event_loop: &ActiveEventLoop) -> Reply {
        self.show_place(place);
        let minimized = self.window.is_minimized() == Some(true);
        if minimized {
            self.window.set_minimized(false);
        }
        self.window.focus_window();
        Reply::Focused(Focused {
            raised: self.focused || !(minimized || is_wayland(event_loop)),
        })
    }

    /// Shows the tab or the pane at `place` in the window, with the focus.
    fn show_place(&mut self, place: Place) {
        if place == Place::Window {
            return;
        }
        self.end_drag();
        match place {
            Place::Pane(id) => {
                self.leave_settings();
                self.focus_pane(id);
            }
            Place::Tab(index) => self.change_tab(|workspace| workspace.select(index)),
            Place::Window => {}
        }
    }

    /// Gives up a gesture on the tabs or the panes, about to change under it.
    pub(super) fn end_drag(&mut self) {
        match self.drag {
            Some(Drag::Pane { .. }) => self.cancel_pane_drag(),
            Some(Drag::Tab { .. } | Drag::Divider { .. } | Drag::TmuxBorder { .. }) => {
                self.drag = None;
            }
            _ => {}
        }
    }

    /// Types in the pane at `place`, and in no other, what `bytes` makes for its mode and
    /// its modifyOtherKeys level.
    fn remote_type(
        &mut self,
        place: Place,
        bytes: impl FnOnce(TermMode, u8) -> Result<Vec<Vec<u8>>, ControlError>,
    ) -> Result<Reply, ControlError> {
        let Place::Pane(id) = place else {
            return Err(ControlError::Unsupported);
        };
        let pane = self.workspace.pane_mut(id).ok_or(ControlError::NotFound)?;
        if pane.terminal.tmux.active() {
            return Err(ControlError::TmuxControl);
        }
        for bytes in bytes(pane.mode(), pane.modify_other_keys())? {
            pane.type_bytes(bytes);
        }
        self.window.request_redraw();
        Ok(Reply::Done)
    }

    /// Reads `range` of the pane at `place`.
    fn remote_read(
        &self,
        place: Place,
        range: TextRange,
        ansi: bool,
    ) -> Result<Reply, ControlError> {
        let Place::Pane(id) = place else {
            return Err(ControlError::Unsupported);
        };
        let pane = self.workspace.pane(id).ok_or(ControlError::NotFound)?;
        // Lock order: the terminal, then the timeline.
        let term = pane.terminal.term.lock();
        let timeline = lock(&pane.terminal.timeline);
        text::read(&timeline, &term, range, ansi)
    }

    /// The state of this window. The server adds what it knows itself: the id of the
    /// window, the directories and the programs of its panes.
    fn describe(&self, mode: WindowMode) -> WindowInfo {
        let (kind, hidden) = match mode {
            WindowMode::Normal => (Kind::Normal, false),
            WindowMode::Quick(state) => (Kind::Quick, !state.shown),
        };
        let focused = self.has_focus(mode);
        let focused_at = if focused {
            Some(SystemTime::now())
        } else {
            self.focus_lost_at
        };
        WindowInfo {
            kind,
            hidden,
            focused,
            focused_at_ms: focused_at.map(unix_ms),
            tabs: tabs(&self.workspace, |pane| {
                Some((pane.terminal.uuid()?, running_command(pane)))
            }),
            ..WindowInfo::default()
        }
    }

    /// Whether the window has the keyboard focus, and shows.
    fn has_focus(&self, mode: WindowMode) -> bool {
        let shown = match mode {
            WindowMode::Normal => true,
            WindowMode::Quick(state) => state.shown,
        };
        self.focused && shown
    }

    /// Starts or stops telling what happens in the window. It starts from what is open
    /// now, the focus of a window that just opened apart.
    pub(super) fn set_watched(&mut self, watching: Watching, mode: WindowMode) {
        self.watched = watching.on.then(|| {
            let mut shape = self.shape(mode);
            if watching.opened {
                shape.focus = None;
            }
            shape
        });
    }

    /// Tells the tabs and panes opened or closed and the focus moved since the last call,
    /// when someone watches. Called after the events of the window, unless it closes: its
    /// end stands for the one of its tabs.
    pub(super) fn tell_changes(&mut self, mode: WindowMode) {
        if self.watched.is_none() {
            return;
        }
        let after = self.shape(mode);
        let Some(before) = self.watched.replace(after.clone()) else {
            return;
        };
        if let Some(connection) = self.host.connection() {
            for change in changes(&before, &after) {
                connection.tell(change);
            }
        }
    }

    /// Tells that `command` ended in the pane `id`, when someone watches.
    pub(super) fn tell_command(
        &self,
        id: PaneId,
        command: &str,
        status: Status,
        duration: Duration,
    ) {
        if self.watched.is_none() {
            return;
        }
        let tab = self
            .workspace
            .tab_of(id)
            .and_then(|index| self.workspace.tabs().get(index));
        let pane = self
            .workspace
            .pane(id)
            .and_then(|pane| pane.terminal.uuid());
        if let (Some(tab), Some(pane), Some(connection)) = (tab, pane, self.host.connection()) {
            connection.tell(Change::CommandFinished {
                tab: tab.id,
                pane,
                command: command.to_owned(),
                exit_code: exit_code(status),
                duration_ms: duration.as_millis() as u64,
            });
        }
    }

    fn shape(&self, mode: WindowMode) -> Shape {
        shape(&self.workspace, self.has_focus(mode), |pane| {
            pane.terminal.uuid()
        })
    }
}

/// What `action` first does to the quick terminal: hidden, it has nothing to give the
/// focus to.
pub(super) fn quick_command(action: &Action) -> Option<QuickCommand> {
    match action {
        Action::Focus | Action::Show => Some(QuickCommand::Show),
        Action::Hide => Some(QuickCommand::Hide),
        _ => None,
    }
}

/// The exit code of a finished command, `None` when the shell did not tell.
fn exit_code(status: Status) -> Option<i32> {
    match status {
        Status::Success => Some(0),
        Status::Failure(code) => Some(code),
        Status::Unknown | Status::Cancelled | Status::Empty | Status::Running => None,
    }
}

/// The ids of the tabs and panes of `workspace`, `identify` telling the one of a pane,
/// and the pane that has the keyboard focus in a `focused` window.
fn shape<P>(
    workspace: &Workspace<P>,
    focused: bool,
    identify: impl Fn(&P) -> Option<Uuid>,
) -> Shape {
    let uuid = |id: PaneId| identify(workspace.pane(id)?);
    let tabs = workspace.tabs();
    Shape {
        tabs: tabs
            .iter()
            .filter(|tab| !tab.is_tmux())
            .map(|tab| {
                let panes = tab.tree.leaves().into_iter().filter_map(uuid).collect();
                (tab.id, panes)
            })
            .collect(),
        focus: tabs
            .get(workspace.active_index())
            .filter(|_| focused)
            .and_then(|tab| Some((tab.id, uuid(tab.active)?))),
    }
}

/// What a relayed target designates in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Window,
    /// The tab of this index.
    Tab(usize),
    Pane(PaneId),
}

/// Where `target`, whose ids the server found, is in `workspace`: it may have closed
/// since. `identify` tells the id of a pane.
fn place<P>(
    workspace: &Workspace<P>,
    target: &Target,
    identify: impl Fn(&P) -> Option<Uuid>,
) -> Result<Place, ControlError> {
    let found = match (target.pane, target.tab) {
        (Some(uuid), _) => workspace
            .panes()
            .find(|(_, pane)| identify(pane) == Some(uuid))
            .map(|(id, _)| Place::Pane(id)),
        (None, Some(uuid)) => workspace
            .tabs()
            .iter()
            .position(|tab| tab.id == uuid)
            .map(Place::Tab),
        (None, None) => Some(Place::Window),
    };
    found.ok_or(ControlError::NotFound)
}

/// The ids of the new tabs `opened` of `workspace`, which shows one of them, and of their
/// panes; `None` when none opened. `identify` tells the id of a pane.
fn created_tabs<P>(
    workspace: &Workspace<P>,
    opened: &[Uuid],
    identify: impl Fn(&P) -> Option<Uuid>,
) -> Option<Created> {
    let uuid = |id: PaneId| identify(workspace.pane(id)?);
    let shown = workspace.tabs().get(workspace.active_index())?;
    let tabs: Vec<_> = workspace
        .tabs()
        .iter()
        .filter(|tab| opened.contains(&tab.id))
        .map(|tab| CreatedTab {
            tab: tab.id,
            panes: tab.tree.leaves().into_iter().filter_map(uuid).collect(),
        })
        .collect();
    (!tabs.is_empty()).then_some(Created {
        tab: shown.id,
        pane: uuid(shown.active)?,
        tabs,
        ..Created::default()
    })
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// What a new pane asked by `launch` starts with, refused when its directory is not one
/// for `is_dir` or when its profile has no file.
fn pane_start(
    launch: &PaneLaunch,
    is_dir: impl Fn(&Path) -> bool,
) -> Result<PaneStart<'_>, ControlError> {
    if let Some(path) = &launch.cwd
        && !is_dir(Path::new(path))
    {
        return Err(ControlError::NoDirectory { path: path.clone() });
    }
    named::check_profile(
        config::config_dir().as_deref(),
        launch.profile.as_deref(),
        home().as_deref(),
    )?;
    Ok(PaneStart::of(launch))
}

/// Whether closing the window keeps its programs, `background` telling whether it can:
/// only when the setting says so, for there is no one to ask.
fn keeps_programs(on_close: OnClose, background: bool) -> bool {
    background && on_close == OnClose::Keep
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
        // The server knows nothing of the panes of tmux.
        .filter(|(_, tab)| !tab.is_tmux())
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
    fn a_target_is_found_by_the_ids_of_the_server() {
        let mut workspace = Workspace::new();
        let mut open = |id| {
            let pane = workspace.allocate_id();
            let fake = Fake {
                id: Some(id),
                title: "",
                command: None,
            };
            workspace.new_tab(pane, fake);
            pane
        };
        let (_, second) = (open(1), open(2));
        let find = |target: Target| {
            place(&workspace, &target, |pane: &Fake| {
                pane.id.map(Uuid::from_u128)
            })
        };
        let by_pane = |id| Target {
            pane: Some(Uuid::from_u128(id)),
            ..Target::default()
        };
        let by_tab = |tab| Target {
            tab: Some(tab),
            ..Target::default()
        };
        assert_eq!(find(by_pane(2)), Ok(Place::Pane(second)));
        assert_eq!(find(by_pane(3)), Err(ControlError::NotFound));
        assert_eq!(find(by_tab(workspace.tabs()[1].id)), Ok(Place::Tab(1)));
        assert_eq!(find(by_tab(Uuid::nil())), Err(ControlError::NotFound));
        assert_eq!(find(Target::default()), Ok(Place::Window));
    }

    #[test]
    fn the_shape_holds_the_ids_and_the_pane_with_the_keyboard_focus() {
        let mut workspace = Workspace::new();
        let mut open = |id| {
            let pane = workspace.allocate_id();
            let fake = Fake {
                id,
                title: "",
                command: None,
            };
            workspace.new_tab(pane, fake);
        };
        open(Some(1));
        open(Some(2));
        // A pane that the server does not know yet.
        open(None);
        let id = Uuid::from_u128;
        let tabs: Vec<_> = workspace.tabs().iter().map(|tab| tab.id).collect();
        let shape_of = |workspace: &Workspace<Fake>, focused| {
            shape(workspace, focused, |pane| pane.id.map(id))
        };
        let shown = shape_of(&workspace, true);
        assert_eq!(
            shown.tabs,
            [
                (tabs[0], vec![id(1)]),
                (tabs[1], vec![id(2)]),
                (tabs[2], vec![])
            ]
        );
        assert_eq!(shown.focus, None);
        workspace.select(1);
        assert_eq!(shape_of(&workspace, true).focus, Some((tabs[1], id(2))));
        assert_eq!(shape_of(&workspace, false).focus, None);
    }

    #[test]
    fn the_exit_code_of_a_command_is_told_when_known() {
        assert_eq!(exit_code(Status::Success), Some(0));
        assert_eq!(exit_code(Status::Failure(2)), Some(2));
        assert_eq!(exit_code(Status::Unknown), None);
    }

    #[test]
    fn a_new_pane_starts_in_a_directory_that_exists() {
        let launch = PaneLaunch {
            cwd: Some("/work".into()),
            command: Some(vec!["top".into()]),
            ..PaneLaunch::default()
        };
        let start = pane_start(&launch, |_| true).unwrap();
        assert_eq!(start.cwd, Some(PathBuf::from("/work")));
        assert_eq!(start.program, Some(vec!["top".to_owned()]));
        assert_eq!(
            pane_start(&launch, |_| false).unwrap_err(),
            ControlError::NoDirectory {
                path: "/work".into()
            }
        );
        let launch = PaneLaunch::default();
        let start = pane_start(&launch, |_| false).unwrap();
        assert_eq!((start.cwd, start.program), (None, None));
    }

    #[test]
    fn a_layout_is_known_by_the_ids_of_its_tabs_and_panes() {
        let mut workspace = Workspace::new();
        for id in 1..=3 {
            let pane = workspace.allocate_id();
            let fake = Fake {
                id: Some(id),
                title: "",
                command: None,
            };
            workspace.new_tab(pane, fake);
        }
        workspace.select(1);
        let tabs: Vec<_> = workspace.tabs().iter().map(|tab| tab.id).collect();
        let created =
            |opened: &[Uuid]| created_tabs(&workspace, opened, |pane| pane.id.map(Uuid::from_u128));
        let tab = |index: usize, pane| CreatedTab {
            tab: tabs[index],
            panes: vec![Uuid::from_u128(pane)],
        };
        assert_eq!(
            created(&tabs[1..]),
            Some(Created {
                window: Uuid::nil(),
                tab: tabs[1],
                pane: Uuid::from_u128(2),
                tabs: vec![tab(1, 2), tab(2, 3)],
            })
        );
        assert_eq!(created(&[]), None);
    }

    #[test]
    fn a_window_closed_remotely_keeps_its_programs_only_when_the_setting_says_so() {
        assert!(keeps_programs(OnClose::Keep, true));
        assert!(!keeps_programs(OnClose::Keep, false));
        // No one is there to answer.
        assert!(!keeps_programs(OnClose::Ask, true));
        assert!(!keeps_programs(OnClose::Stop, true));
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

    #[test]
    fn only_what_shows_or_hides_the_quick_terminal_does() {
        assert_eq!(quick_command(&Action::Focus), Some(QuickCommand::Show));
        assert_eq!(quick_command(&Action::Show), Some(QuickCommand::Show));
        assert_eq!(quick_command(&Action::Hide), Some(QuickCommand::Hide));
        assert_eq!(quick_command(&Action::Close), None);
        assert_eq!(quick_command(&Action::Describe), None);
    }
}
