//! Panes and tabs of a session: focus, split, creation and closing.

use std::path::{Path, PathBuf};
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;

use crate::config::{self, profiles};
use crate::input::mouse;
use crate::mux::control::PaneLaunch;
use crate::platform::editor::Launch;
use crate::renderer::chrome::dialog::{Answer, CloseRequest, Target};
use crate::state::session::{Placement, SESSION_VERSION, WindowKind, WindowSnapshot};
use crate::state::window_state::{self, WindowState};
use crate::terminal::layout::GridLayout;
use crate::terminal::pane::Pane;
use crate::terminal::tmux;
use crate::terminal::{EventProxy, PaneId, SpawnSpec, Terminal};
use crate::workspace::tree::Axis;
use crate::workspace::{self, Workspace};

use super::tmux_actions::{TmuxAction, program_to_kill};
use super::{Drag, Overlay, Session};

impl Session {
    /// Gives the keyboard focus to the pane `id`.
    pub(super) fn focus_pane(&mut self, id: PaneId) {
        let old = self.workspace.active_pane_id();
        if self.workspace.focus(id) {
            self.focus_changed(old);
        }
    }

    /// After the active pane may have changed from `old`: reports the focus change to
    /// both panes when they asked for it and the window has the focus, lays the tabs
    /// out again (a focus change unzooms) and refreshes the title and the pointer.
    pub(super) fn focus_changed(&mut self, old: Option<PaneId>) {
        let new = self.workspace.active_pane_id();
        if old != new && self.focused {
            for (id, focused) in [(old, false), (new, true)] {
                if let Some(pane) = id.and_then(|id| self.workspace.pane(id))
                    && let Some(bytes) = mouse::focus_report(focused, pane.mode())
                {
                    pane.terminal.write(bytes);
                }
            }
        }
        self.select_tmux_pane();
        self.relayout();
        self.refresh_title();
        self.update_pointer();
        // The new active pane is now watched.
        self.clear_watched();
    }

    /// What a new pane placed at `place` is spawned from: the directory its shell starts
    /// in (the active pane's, else the home directory), a first layout, the active
    /// pane's (the new pane is laid out for real by `relayout`), and its font offset.
    /// `None` without active pane.
    pub(super) fn new_pane_start(
        &self,
        place: NewPane,
    ) -> Option<(Option<PathBuf>, GridLayout, f32)> {
        let active = self.workspace.active_pane()?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let cwd = workspace::start_dir(active.terminal.current_dir(), home);
        Some((cwd, active.layout, place.font_offset(active.font_offset)))
    }

    /// A closure spawning the pane of a given id as `start` asks, else with the default
    /// profile, starting in the profile's directory, else in `cwd`, with `layout`, its
    /// font `font_offset` points away from the configured size.
    pub(super) fn pane_spawner(
        &self,
        start: PaneStart<'_>,
        cwd: Option<PathBuf>,
        layout: GridLayout,
        font_offset: f32,
    ) -> impl FnOnce(PaneId) -> Option<Pane> + use<> {
        let (proxy, config) = (self.proxy.clone(), self.term_config.clone());
        let host = self.host.clone();
        let (spec, profile) = launch_spec(
            config::config_dir().as_deref(),
            start.profile,
            self.default_profile.as_deref(),
            cwd,
            std::env::var_os("HOME").map(PathBuf::from),
        );
        let spec = start.over(spec);
        move |id| match Terminal::spawn(
            &host,
            EventProxy::new(proxy, id),
            layout.window_size(),
            config,
            spec,
        ) {
            Ok(terminal) => {
                let mut pane = Pane::new(id, terminal, layout, font_offset);
                pane.profile = profile;
                Some(pane)
            }
            Err(error) => {
                log::error!("cannot start a shell for the new pane: {error:#}");
                None
            }
        }
    }

    /// Splits the active pane along `axis`; the new pane takes the focus. tmux splits its
    /// own ones.
    pub(super) fn split(&mut self, axis: Axis) {
        if let Some(id) = self.active_tmux_pane() {
            self.act_on_tmux(id, &TmuxAction::Split(id, axis));
            return;
        }
        self.split_with(axis, 0.5, PaneStart::default());
    }

    /// [`Self::split`], the new pane started as `start` asks and taking the `share` of
    /// the active one, between 0 and 1. The new pane, `None` when it did not open: never in a
    /// tab of tmux, which starts the programs of its panes itself.
    pub(super) fn split_with(
        &mut self,
        axis: Axis,
        share: f32,
        start: PaneStart<'_>,
    ) -> Option<PaneId> {
        let (cwd, layout, font_offset) = self.new_pane_start(NewPane::Split)?;
        let old = self.workspace.active_pane_id();
        let spawn = self.pane_spawner(start, cwd, layout, font_offset);
        let id = self
            .workspace
            .split_at(axis, share, self.geometry(), spawn)?;
        self.focus_changed(old);
        self.tips_split();
        Some(id)
    }

    /// Runs the editor of `launch` next to the pane `beside` (see
    /// [`Workspace::open_beside`]); the pane closes when the editor ends.
    pub(super) fn open_editor(&mut self, beside: PaneId, launch: Launch) {
        let Some((spec, name)) = editor_spec(launch) else {
            return;
        };
        let Some((layout, font_offset)) = self
            .workspace
            .pane(beside)
            .map(|pane| (pane.layout, NewPane::Split.font_offset(pane.font_offset)))
        else {
            return;
        };
        self.leave_settings();
        let (proxy, config) = (self.proxy.clone(), self.term_config.clone());
        let host = self.host.clone();
        let spawn = move |id| match Terminal::spawn(
            &host,
            EventProxy::new(proxy, id),
            layout.window_size(),
            config,
            spec,
        ) {
            Ok(mut terminal) => {
                terminal.runs_editor(name);
                Some(Pane::new(id, terminal, layout, font_offset))
            }
            Err(error) => {
                log::warn!("cannot start the editor {name}: {error:#}");
                None
            }
        };
        let old = self.workspace.active_pane_id();
        let geometry = self.geometry();
        if self
            .workspace
            .open_beside(beside, geometry, spawn)
            .is_some()
        {
            self.focus_changed(old);
        }
    }

    /// Opens a tab after the last one and shows it; from a tab of tmux, a window of its
    /// session.
    pub(super) fn new_tab(&mut self) {
        if let Some(id) = self.active_tmux_pane() {
            self.leave_settings();
            self.act_on_tmux(id, &TmuxAction::NewWindow(id));
            return;
        }
        self.new_tab_with(PaneStart::default());
    }

    /// [`Self::new_tab`], its pane started as `start` asks. The new pane, `None` when it
    /// did not open.
    pub(super) fn new_tab_with(&mut self, start: PaneStart<'_>) -> Option<PaneId> {
        self.leave_settings();
        let (cwd, layout, font_offset) = self.new_pane_start(NewPane::Tab)?;
        let old = self.workspace.active_pane_id();
        let id = self.workspace.allocate_id();
        let pane = self.pane_spawner(start, cwd, layout, font_offset)(id)?;
        self.workspace.new_tab(id, pane);
        self.focus_changed(old);
        self.tips.tab_opened(self.workspace.tabs().len());
        Some(id)
    }

    /// Shows the tab chosen by `select` on the workspace, when it changes the shown tab;
    /// the settings tab is left for it in any case.
    pub(super) fn change_tab(&mut self, select: impl FnOnce(&mut Workspace<Pane>) -> bool) {
        self.leave_settings();
        let (old, index) = (
            self.workspace.active_pane_id(),
            self.workspace.active_index(),
        );
        if select(&mut self.workspace) && self.workspace.active_index() != index {
            self.focus_changed(old);
        }
    }

    /// Writes the window size and maximized state to `window.json`, whatever the startup
    /// mode, so that switching to `remember` later restores the last window. A failure
    /// is only logged. The position is not saved.
    pub(super) fn save_window_state(&self) {
        let Some(file) = window_state::path() else {
            return;
        };
        let state = self.window_state();
        if let Err(error) = state.save(&file) {
            log::warn!("cannot write {}: {error}", file.display());
        }
    }

    /// Size and maximized state of the window; the size is the last one seen while not
    /// maximized.
    fn window_state(&self) -> WindowState {
        WindowState {
            width: self.restore_size.width,
            height: self.restore_size.height,
            maximized: self.window.is_maximized(),
        }
    }

    /// What the session saves of this window, `closed_at` being the Unix seconds of a
    /// clean exit. The placement is `None` where the platform does not give the
    /// position (Wayland).
    pub(super) fn window_snapshot(&self, closed_at: Option<u64>) -> WindowSnapshot {
        let (tabs, active_tab) = self.workspace.snapshot();
        let placement = self.window.outer_position().ok().map(|position| Placement {
            x: position.x,
            y: position.y,
            monitor: self
                .window
                .current_monitor()
                .and_then(|monitor| monitor.name()),
        });
        WindowSnapshot {
            version: SESSION_VERSION,
            kind: if self.quick {
                WindowKind::Quick
            } else {
                WindowKind::Normal
            },
            window: self.window_state(),
            placement,
            tabs,
            active_tab,
            closed_at,
        }
    }

    /// Asks to close `target`: at once when none of its panes runs a program other
    /// than its shell, otherwise once the user confirms in a dialog.
    pub(super) fn request_close(&mut self, target: Target, event_loop: &ActiveEventLoop) {
        let tmux = self.tmux_target(&target).is_some();
        let programs: Vec<_> = target
            .panes(&self.workspace)
            .into_iter()
            .map(|id| {
                let pane = self.workspace.pane(id)?;
                if tmux {
                    program_to_kill(pane)
                } else {
                    pane.program_to_end()
                }
            })
            .collect();
        // The quick terminal starts over when it closes: its programs never go on.
        let background = target == Target::Window && !self.quick && !self.host.is_local();
        match CloseRequest::new(target.clone(), programs, self.on_close, background) {
            CloseRequest::Ask(confirm) => {
                self.overlay = Some(Overlay::Confirm(confirm));
                self.window.request_redraw();
                self.update_pointer();
            }
            CloseRequest::Now(Answer::Keep) => self.close_keeping(event_loop),
            CloseRequest::Now(_) => self.close(&target, event_loop),
        }
    }

    /// Closes the window, its programs left running on the server for the next window
    /// to take back (see [`App::exiting`](winit::application::ApplicationHandler::exiting)).
    pub(super) fn close_keeping(&mut self, event_loop: &ActiveEventLoop) {
        self.keep_programs = true;
        self.end_window(event_loop);
    }

    /// Closes `target` without asking: the window, the quick terminal process, the window
    /// another process reopens, or each of its panes still open; the window ends with the last pane (see [`Session::end_window`]).
    pub(super) fn close(&mut self, target: &Target, event_loop: &ActiveEventLoop) {
        match target {
            Target::Window => return self.end_window(event_loop),
            Target::QuickTerminal => return event_loop.exit(),
            Target::Restart => return self.restart_local(event_loop),
            Target::Pane(_) | Target::Tab(_) => {}
        }
        // The user closed them: tmux ends their programs, then its notifications close them
        // here. Nothing else ends a program of tmux.
        if let Some(id) = self.tmux_target(target) {
            self.act_on_tmux(id, &TmuxAction::Close(target));
            return;
        }
        for id in target.panes(&self.workspace) {
            if event_loop.exiting() || self.quick_closed {
                return;
            }
            self.close_pane(id, event_loop);
        }
    }

    /// The first pane of `target` when it is a pane or a tab of tmux.
    fn tmux_target(&self, target: &Target) -> Option<PaneId> {
        if target.whole_window() {
            return None;
        }
        target
            .panes(&self.workspace)
            .into_iter()
            .find(|&id| self.workspace.is_tmux_pane(id))
    }

    /// Closes the pane `id`; the window ends with the last one (see
    /// [`Session::end_window`]).
    pub(super) fn close_pane(&mut self, id: PaneId, event_loop: &ActiveEventLoop) {
        // The tabs of the session it controls go with it: tmux keeps them.
        if let Some(pane) = self.workspace.pane(id) {
            tmux::leave([&pane.terminal.tmux]);
        }
        self.close_tmux_tabs(id);
        // The closed pane's selection, and a divider of the tree it leaves, are dropped.
        // A dragged tab may be the one closing: the drag is dropped. A dragged pane is
        // put back, whichever pane closes: the tab indices it holds may shift.
        if matches!(self.drag, Some(Drag::Pane { .. })) {
            self.cancel_pane_drag();
        }
        let shown_tab = self.workspace.tab_of(id) == Some(self.workspace.active_index());
        match self.drag {
            Some(Drag::Divider { .. } | Drag::TmuxBorder { .. }) if shown_tab => self.drag = None,
            Some(Drag::Tab { .. }) => self.drag = None,
            _ => {}
        }
        let old = self.workspace.active_pane_id();
        if self.workspace.close_pane(id).is_err() {
            self.end_window(event_loop);
            return;
        }
        self.forget_closed_panes();
        // The new active pane gets the focus-in; the closed one is gone.
        self.focus_changed(old);
    }

    /// Drops what the window still does with panes that are gone.
    pub(super) fn forget_closed_panes(&mut self) {
        if let Some(Drag::Selection { pane, .. } | Drag::BroadcastClick { pane, .. }) = self.drag
            && self.workspace.pane(pane).is_none()
        {
            self.drag = None;
        }
        // The closed panes' unseen notices leave the window's total.
        self.sync_badge(Instant::now());
        // A dialog about panes that are all gone has nothing left to close.
        if let Some(Overlay::Confirm(confirm)) = &self.overlay
            && !confirm.target.whole_window()
            && confirm.target.panes(&self.workspace).is_empty()
        {
            self.overlay = None;
        }
        // Nothing waits for the mode in a closed pane.
        if let Some(Overlay::SshMode(request)) = &self.overlay
            && self.workspace.pane(request.pane).is_none()
        {
            self.overlay = None;
        }
    }
}

/// What a new pane is asked to start with, over the profile and the directory it takes
/// by default.
#[derive(Debug, Clone, Default)]
pub(super) struct PaneStart<'a> {
    /// The profile it runs, else the default one.
    pub profile: Option<&'a str>,
    /// Its directory, before the one of the profile.
    pub cwd: Option<PathBuf>,
    /// Its program and arguments, instead of those of the profile.
    pub program: Option<Vec<String>>,
}

impl<'a> PaneStart<'a> {
    /// A pane running the profile `name`.
    pub(super) fn profile(name: &'a str) -> Self {
        Self {
            profile: Some(name),
            ..Self::default()
        }
    }

    /// A pane started by `graphene ctl` as `launch` asks.
    pub(super) fn of(launch: &'a PaneLaunch) -> Self {
        Self {
            profile: launch.profile.as_deref(),
            cwd: launch.cwd.as_ref().map(PathBuf::from),
            program: launch.command.clone().filter(|command| !command.is_empty()),
        }
    }

    /// `spec` with the directory and the program asked for.
    pub(super) fn over(self, mut spec: SpawnSpec) -> SpawnSpec {
        spec.cwd = self.cwd.or(spec.cwd);
        spec.program = self.program.or(spec.program);
        spec
    }
}

/// What a new pane is spawned with, and the name of its profile: the profile
/// `requested`, else `default`, read from `config_dir`, over the directory `cwd` it
/// would start in without one.
pub(super) fn launch_spec(
    config_dir: Option<&Path>,
    requested: Option<&str>,
    default: Option<&str>,
    cwd: Option<PathBuf>,
    home: Option<PathBuf>,
) -> (SpawnSpec, Option<String>) {
    let found = profiles::resolve(config_dir, requested, default, home.as_deref());
    let spec = SpawnSpec::new(found.as_ref().map(|(_, profile)| profile), cwd, home);
    (spec, found.map(|(name, _)| name))
}

/// `spec` for the first pane of a `-e` launch: `program` replaces the command of the
/// profile, and runs in the directory of the launch.
pub(super) fn with_program(mut spec: SpawnSpec, program: Option<Vec<String>>) -> SpawnSpec {
    if program.is_some() {
        spec.program = program;
        spec.cwd = None;
    }
    spec
}

/// What the pane of an editor is spawned with, and the name of the editor. `None`,
/// logged, when the command cannot be passed to a terminal, which takes UTF-8 only.
fn editor_spec(launch: Launch) -> Option<(SpawnSpec, String)> {
    let words = std::iter::once(launch.program.into_os_string())
        .chain(launch.args)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>();
    let program = match words {
        Ok(program) => program,
        Err(word) => {
            log::warn!(
                "cannot start the editor {} in a pane: {} is not valid UTF-8",
                launch.name,
                word.display()
            );
            return None;
        }
    };
    let spec = SpawnSpec {
        cwd: launch.directory,
        program: Some(program),
        env: launch
            .path
            .map(|path| ("PATH".to_owned(), path))
            .into_iter()
            .collect(),
    };
    Some((spec, launch.name))
}

/// Where a new pane goes, which decides the font size it starts with.
#[derive(Debug, Clone, Copy)]
pub(super) enum NewPane {
    /// Next to the active pane, in its tab.
    Split,
    /// Alone in a new tab.
    Tab,
}

impl NewPane {
    /// Font offset of the new pane, the active one being `active` points away from the
    /// configured size: a split keeps the active pane's size, a new tab starts at the
    /// configured size.
    fn font_offset(self, active: f32) -> f32 {
        match self {
            Self::Split => active,
            Self::Tab => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A config directory holding the profile `work`.
    fn launch(file: std::ffi::OsString) -> Launch {
        Launch {
            program: "/usr/bin/vim".into(),
            args: vec!["+3".into(), file],
            name: "vim".into(),
            path: Some("/opt/bin:/usr/bin".into()),
            directory: Some("/work".into()),
        }
    }

    #[test]
    fn an_editor_pane_runs_the_command_in_its_directory_with_its_path() {
        let (spec, name) = editor_spec(launch("/work/a b.rs".into())).unwrap();
        assert_eq!(name, "vim");
        assert_eq!(
            spec.program.unwrap(),
            ["/usr/bin/vim", "+3", "/work/a b.rs"]
        );
        assert_eq!(spec.cwd, Some(PathBuf::from("/work")));
        assert_eq!(
            spec.env,
            [("PATH".to_owned(), "/opt/bin:/usr/bin".to_owned())]
        );
    }

    #[test]
    fn an_editor_command_that_is_not_utf8_is_not_run() {
        use std::os::unix::ffi::OsStringExt;
        let file = std::ffi::OsString::from_vec(vec![b'/', 0xff]);
        assert!(editor_spec(launch(file)).is_none());
    }

    fn config_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-launch-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        std::fs::write(
            dir.join("profiles/work.toml"),
            format!(
                "command = [\"top\"]\ncwd = {:?}\n[env]\nA = \"1\"",
                dir.display().to_string()
            ),
        )
        .unwrap();
        dir
    }

    #[test]
    fn the_profile_gives_its_command_directory_and_variables() {
        let dir = config_dir("spec");
        let current = Some(PathBuf::from("/"));
        let (spec, name) = launch_spec(Some(&dir), Some("work"), None, current.clone(), None);
        assert_eq!(name.as_deref(), Some("work"));
        assert_eq!(spec.program, Some(vec!["top".to_owned()]));
        assert_eq!(spec.cwd, Some(dir.clone()));
        assert_eq!(spec.env, [("A".to_owned(), "1".to_owned())]);
        // The default applies without a requested profile.
        let (_, name) = launch_spec(Some(&dir), None, Some("work"), current, None);
        assert_eq!(name.as_deref(), Some("work"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn without_a_profile_the_pane_starts_as_before() {
        let current = Some(PathBuf::from("/"));
        for default in [None, Some("gone")] {
            let (spec, name) = launch_spec(None, None, default, current.clone(), None);
            assert_eq!(name, None);
            assert_eq!(
                spec,
                SpawnSpec {
                    cwd: current.clone(),
                    ..SpawnSpec::default()
                }
            );
        }
    }

    #[test]
    fn a_reopened_pane_keeps_its_saved_directory() {
        let dir = config_dir("reopened");
        let (_, profile) = profiles::resolve(Some(&dir), Some("work"), None, None).unwrap();
        let spec = SpawnSpec::reopened(Some(&profile), Some(PathBuf::from("/")), None);
        assert_eq!(spec.cwd, Some(PathBuf::from("/")));
        assert_eq!(spec.program, Some(vec!["top".to_owned()]));
        assert_eq!(
            SpawnSpec::reopened(Some(&profile), None, None).cwd,
            Some(dir.clone())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_program_of_the_command_line_wins_over_the_profile() {
        let dir = config_dir("program");
        let (spec, _) = launch_spec(Some(&dir), None, Some("work"), None, None);
        let program = with_program(spec.clone(), Some(vec!["vim".to_owned()]));
        assert_eq!(program.program, Some(vec!["vim".to_owned()]));
        assert_eq!(program.cwd, None);
        assert_eq!(program.env, spec.env);
        assert_eq!(with_program(spec.clone(), None), spec);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_a_pane_is_asked_to_start_with_wins_over_the_profile() {
        let dir = config_dir("start");
        let (spec, _) = launch_spec(Some(&dir), None, Some("work"), None, None);
        assert_eq!(PaneStart::default().over(spec.clone()), spec);
        let start = PaneStart {
            cwd: Some("/tmp".into()),
            program: Some(vec!["vim".to_owned()]),
            ..PaneStart::default()
        };
        let started = start.over(spec.clone());
        assert_eq!(started.cwd, Some(PathBuf::from("/tmp")));
        assert_eq!(started.program, Some(vec!["vim".to_owned()]));
        assert_eq!(started.env, spec.env);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn split_inherits_the_font_offset_of_the_active_pane() {
        assert_eq!(NewPane::Split.font_offset(3.0), 3.0);
        assert_eq!(NewPane::Split.font_offset(-2.0), -2.0);
    }

    #[test]
    fn new_tab_starts_at_the_configured_size() {
        assert_eq!(NewPane::Tab.font_offset(3.0), 0.0);
    }
}
