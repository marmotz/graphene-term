//! Panes and tabs of a session: focus, split, creation and closing.

use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;
use winit::window::Fullscreen;

use crate::config::{self, profiles};
use crate::i18n::{self, Msg, TerminalMsg};
use crate::input::mouse;
use crate::mux::control::PaneLaunch;
use crate::platform::editor::Launch;
use crate::renderer::chrome::command_palette::HostPlace;
use crate::renderer::chrome::dialog::{Answer, CloseRequest, Target};
use crate::state::session::{Placement, SESSION_VERSION, WindowKind, WindowSnapshot};
use crate::state::window_state::{self, WindowState};
use crate::terminal::layout::GridLayout;
use crate::terminal::pane::Pane;
use crate::terminal::tmux;
use crate::terminal::{EventProxy, PaneId, SpawnSpec, Terminal};
use crate::workspace::closed::PaneBlocks;
use crate::workspace::tree::Axis;
use crate::workspace::{self, Workspace};

use super::application::spawn_new_window;
use super::layouts::{self, restored_pane};
use super::tmux_actions::{TmuxAction, program_to_kill};
use super::toast::ToastNotice;
use super::{Drag, Overlay, Session};

impl Session {
    /// Gives the keyboard focus to the pane `id`.
    pub(super) fn focus_pane(&mut self, id: PaneId) {
        self.leave_comparison();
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

    /// Opens another window, its shell starting where a new split of the active pane
    /// would.
    pub(super) fn new_window(&self) {
        let cwd = self
            .new_pane_start(NewPane::Split)
            .and_then(|(cwd, ..)| cwd);
        if let Err(error) = spawn_new_window(cwd.as_deref()) {
            log::warn!("cannot open a new window: {error}");
        }
    }

    /// Puts the window in full screen on its screen, or gives it back its size.
    pub(super) fn toggle_fullscreen(&mut self) {
        if self.window.fullscreen().is_some() {
            self.window.set_fullscreen(None);
            return;
        }
        // Kept apart: a platform may not report it in full screen.
        self.restore.maximized = self.window.is_maximized();
        self.window
            .set_fullscreen(Some(Fullscreen::Borderless(None)));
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
        move |id| {
            let events = EventProxy::new(proxy, id);
            let failures = events.clone();
            match Terminal::spawn(&host, events, layout.window_size(), config, spec) {
                Ok(terminal) => {
                    let mut pane = Pane::new(id, terminal, layout, font_offset);
                    pane.profile = profile;
                    Some(pane)
                }
                Err(error) => {
                    log::error!("cannot start a shell for the new pane: {error:#}");
                    failures.shell_not_started(&error);
                    None
                }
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
        self.inherit_private(old, id);
        self.focus_changed(old);
        self.tips_split();
        Some(id)
    }

    /// Opens a shell of the default profile where `place` says and types `ssh <host>`
    /// in it: the integration of the shell follows the connection, and the pane stays
    /// once it ends.
    pub(super) fn open_host(&mut self, host: &str, place: HostPlace) {
        let start = PaneStart::shell();
        let id = match place {
            HostPlace::NewTab => self.new_tab_with(start),
            HostPlace::SplitRight => self.split_with(Axis::Horizontal, 0.5, start),
            HostPlace::SplitDown => self.split_with(Axis::Vertical, 0.5, start),
        };
        let Some(pane) = id.and_then(|id| self.workspace.pane_mut(id)) else {
            return;
        };
        pane.startup_line = Some(ssh_line(host));
        // Without shell integration nothing tells when the shell reads.
        pane.type_startup_line();
    }

    /// Runs the editor of `launch` next to the pane `beside` (see
    /// [`Workspace::open_beside`]); the pane closes when the editor ends.
    pub(super) fn open_editor(&mut self, beside: PaneId, launch: Launch) {
        let (spec, name) = match editor_spec(launch) {
            Ok(spec) => spec,
            Err(notice) => {
                self.show_toast(notice);
                return;
            }
        };
        let Some((layout, font_offset)) = self
            .workspace
            .pane(beside)
            .map(|pane| (pane.layout, NewPane::Split.font_offset(pane.font_offset)))
        else {
            return;
        };
        let (proxy, config) = (self.proxy.clone(), self.term_config.clone());
        let host = self.host.clone();
        let mut failure = None;
        let spawn = |id| match Terminal::spawn(
            &host,
            EventProxy::new(proxy, id),
            layout.window_size(),
            config,
            spec,
        ) {
            Ok(mut terminal) => {
                terminal.runs_editor(name.clone());
                Some(Pane::new(id, terminal, layout, font_offset))
            }
            Err(error) => {
                log::warn!("cannot start the editor {name}: {error:#}");
                failure = Some(format!("{error:#}"));
                None
            }
        };
        let old = self.workspace.active_pane_id();
        let geometry = self.geometry();
        if let Some(id) = self.workspace.open_beside(beside, geometry, spawn) {
            self.inherit_private(Some(beside), id);
            self.focus_changed(old);
        }
        if let Some(error) = failure {
            self.show_toast(ToastNotice::EditorNotStarted { name, error });
        }
    }

    /// Opens a tab after the last one and shows it; from a tab of tmux, a window of its
    /// session.
    pub(super) fn new_tab(&mut self) {
        if let Some(id) = self.active_tmux_pane() {
            self.act_on_tmux(id, &TmuxAction::NewWindow(id));
            return;
        }
        self.new_tab_with(PaneStart::default());
    }

    /// [`Self::new_tab`], its pane started as `start` asks. The new pane, `None` when it
    /// did not open.
    pub(super) fn new_tab_with(&mut self, start: PaneStart<'_>) -> Option<PaneId> {
        let (cwd, layout, font_offset) = self.new_pane_start(NewPane::Tab)?;
        let old = self.workspace.active_pane_id();
        let id = self.workspace.allocate_id();
        let pane = self.pane_spawner(start, cwd, layout, font_offset)(id)?;
        self.workspace.new_tab(id, pane);
        self.focus_changed(old);
        self.tips.tab_opened(self.workspace.tabs().len());
        Some(id)
    }

    /// Shows the tab chosen by `select` on the workspace, when it changes the shown tab.
    /// A change which leaves it shown only draws the bar again.
    pub(super) fn change_tab(&mut self, select: impl FnOnce(&mut Workspace<Pane>) -> bool) {
        let (old, index) = (
            self.workspace.active_pane_id(),
            self.workspace.active_index(),
        );
        if !select(&mut self.workspace) {
            return;
        }
        if self.workspace.active_index() == index {
            self.window.request_redraw();
        } else {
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

    /// Size and maximized state of the window; the size is the last one seen while
    /// neither maximized nor in full screen.
    fn window_state(&self) -> WindowState {
        self.restore.outside_fullscreen(
            self.window.is_maximized(),
            self.window.fullscreen().is_some(),
        )
    }

    /// What the session saves of this window, `closed_at` being the Unix seconds of a
    /// clean exit. The placement is `None` where the platform does not give the
    /// position (Wayland).
    pub(super) fn window_snapshot(&self, closed_at: Option<u64>) -> WindowSnapshot {
        let (tabs, groups, active_tab) = self.workspace.snapshot();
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
            groups,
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
        let panes = target.panes(&self.workspace);
        if let Target::Tab(_) = target {
            self.interrupt_commands(&panes);
        }
        // A tab closed at once is one entry, not one per pane.
        let tab = match target {
            Target::Tab(_) => self.workspace.closed_whole_tab(&panes),
            _ => None,
        };
        let record_panes = tab.is_none();
        self.closed.push(tab);
        for id in panes {
            if event_loop.exiting() || self.quick_closed {
                return;
            }
            self.remove_pane(id, record_panes, event_loop);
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

    /// Closes the pane `id`, kept to be opened again; the window ends with the last one
    /// (see [`Session::end_window`]).
    pub(super) fn close_pane(&mut self, id: PaneId, event_loop: &ActiveEventLoop) {
        self.remove_pane(id, true, event_loop);
    }

    /// [`Self::close_pane`], recorded in the closed stack only with `record`.
    fn remove_pane(&mut self, id: PaneId, record: bool, event_loop: &ActiveEventLoop) {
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
            Some(Drag::Tab { .. } | Drag::Group { .. }) => self.drag = None,
            _ => {}
        }
        if record {
            self.interrupt_commands(&[id]);
            self.closed.push(self.workspace.closed_pane(id));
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

    /// Records the commands still running in the panes `closing` which can be opened
    /// again, before what the closed stack keeps of them is read.
    fn interrupt_commands(&self, closing: &[PaneId]) {
        let now = Instant::now();
        for id in self.workspace.reopenable_panes(closing) {
            if let Some(pane) = self.workspace.pane(id) {
                pane.interrupt_command(now);
            }
        }
    }

    /// Opens the last closed tab or pane again, with new shells.
    pub(super) fn reopen_closed(&mut self) {
        let Some((_, layout, _)) = self.new_pane_start(NewPane::Tab) else {
            return;
        };
        // The tabs move: what is dragged is dropped, or put back.
        match self.drag {
            Some(Drag::Pane { .. }) => self.cancel_pane_drag(),
            Some(Drag::Tab { .. } | Drag::Group { .. } | Drag::Divider { .. }) => self.drag = None,
            _ => {}
        }
        let old = self.workspace.active_pane_id();
        let geometry = self.geometry();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let (host, proxy, config) = (&self.host, &self.proxy, &self.term_config);
        let spawn = |id, saved| {
            restored_pane(
                host,
                EventProxy::new(proxy.clone(), id),
                layout,
                config.clone(),
                home.clone(),
                id,
                saved,
            )
        };
        if let Some(blocks) = self.closed.reopen(&mut self.workspace, geometry, spawn) {
            self.focus_changed(old);
            self.restore_output(blocks);
        }
    }

    /// Gives the reopened panes their previous output back from the block history, or
    /// says that turning it on would keep it.
    fn restore_output(&mut self, blocks: PaneBlocks) {
        let enabled = self.history.sink().enabled();
        let hint = i18n::text(self.lang, &Msg::Terminal(TerminalMsg::RestoredOutputHint));
        for (id, fingerprints) in blocks {
            let Some(pane) = self.workspace.pane(id) else {
                continue;
            };
            if pane.reopen_output(&fingerprints, enabled, &hint) {
                self.restoring.push((id, self.history.fetch(fingerprints)));
            }
        }
    }

    /// Asks the history again for the previous output of the reopened panes among
    /// `ids`, just taken back from another window: their journal does not hold it.
    pub(super) fn fetch_restored(&mut self, ids: impl IntoIterator<Item = PaneId>) {
        for id in ids {
            let Some(pane) = self.workspace.pane(id) else {
                continue;
            };
            let fingerprints = pane.restored_fingerprints();
            if !fingerprints.is_empty() {
                self.restoring.push((id, self.history.fetch(fingerprints)));
            }
        }
    }

    /// Shows the previous output which came from the block history.
    pub(super) fn show_restored(&mut self) {
        let separator = i18n::text(self.lang, &Msg::Terminal(TerminalMsg::RestoredOutput));
        let workspace = &self.workspace;
        self.restoring
            .retain(|(id, replies)| match replies.try_recv() {
                Ok(records) => {
                    if let Some(pane) = workspace.pane(*id) {
                        pane.show_restored(&records, &separator);
                    }
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => false,
            });
        self.window.request_redraw();
    }

    /// Drops what the window still does with panes that are gone.
    pub(super) fn forget_closed_panes(&mut self) {
        if let Some(
            Drag::Selection { pane, .. }
            | Drag::HeaderClick { pane, .. }
            | Drag::BroadcastClick { pane, .. },
        ) = self.drag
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
        // A held action whose panes are all gone is dropped.
        if let Some(Overlay::Guard(request)) = &self.overlay
            && request.abandoned(|id| self.workspace.pane(id).is_some())
        {
            self.overlay = None;
        }
        // A closed pane cannot be watched.
        if let Some(Overlay::Watch(watch)) = &self.overlay
            && self.workspace.pane(watch.pane()).is_none()
        {
            self.overlay = None;
        }
        // A block of a closed pane cannot run.
        if let Some(Overlay::RerunDirectory(request)) = &self.overlay
            && self.workspace.pane(request.pane).is_none()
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
    /// The shell, whatever the program of the profile.
    pub shell: bool,
}

impl<'a> PaneStart<'a> {
    /// A pane running the profile `name`.
    pub(super) fn profile(name: &'a str) -> Self {
        Self {
            profile: Some(name),
            ..Self::default()
        }
    }

    /// A pane running the shell of the default profile, without its command.
    pub(super) fn shell() -> Self {
        Self {
            shell: true,
            ..Self::default()
        }
    }

    /// A pane started by `graphene ctl` as `launch` asks.
    pub(super) fn of(launch: &'a PaneLaunch) -> Self {
        Self {
            profile: launch.profile.as_deref(),
            cwd: launch.cwd.as_ref().map(PathBuf::from),
            program: launch.command.clone().filter(|command| !command.is_empty()),
            shell: false,
        }
    }

    /// `spec` with the directory and the program asked for.
    pub(super) fn over(self, mut spec: SpawnSpec) -> SpawnSpec {
        spec.cwd = self.cwd.or(spec.cwd);
        spec.program = if self.shell {
            None
        } else {
            self.program.or(spec.program)
        };
        spec
    }
}

/// The line connecting a shell to the SSH destination `host`.
fn ssh_line(host: &str) -> String {
    layouts::command_line(&["ssh".to_owned(), host.to_owned()])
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

/// What the pane of an editor is spawned with, and the name of the editor. The error,
/// logged, is the toast saying that the command cannot be passed to a terminal, which
/// takes UTF-8 only.
fn editor_spec(launch: Launch) -> Result<(SpawnSpec, String), ToastNotice> {
    let words = std::iter::once(launch.program.into_os_string())
        .chain(launch.args)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>();
    let program = match words {
        Ok(program) => program,
        Err(word) => {
            let error = format!("{} is not valid UTF-8", word.display());
            log::warn!("cannot start the editor {} in a pane: {error}", launch.name);
            return Err(ToastNotice::EditorNotStarted {
                name: launch.name,
                error,
            });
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
    Ok((spec, launch.name))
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
mod tests;
