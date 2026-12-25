//! Opening a layout in the window and saving the window as one.

use std::path::{Path, PathBuf};

use crate::config::layouts::{self, LayoutFile, LeafSpec};
use crate::config::{self, Config, ConfigError, ConfigErrorKind, WindowStartup, profiles};
use crate::i18n::{ConfigMsg, Lang, Msg};
use crate::renderer::banner::Banner;
use crate::renderer::chrome::command_palette::{self, CommandPalette, StartupChoice};
use crate::renderer::chrome::name_box::NameBox;
use crate::state::session::{self, WindowKind, nearest_existing_dir};
use crate::terminal::PaneId;
use crate::terminal::layout::GridLayout;
use crate::terminal::pane::Pane;
use crate::terminal::{EventProxy, Host, SpawnSpec, Terminal};
use crate::workspace::SavedPane;
use alacritty_terminal::term::Config as TermConfig;
use uuid::Uuid;

use super::application::spawn_restored_window;
use super::panes::{NewPane, launch_spec};
use super::{Overlay, Session};

impl Session {
    /// Reads the layout `name` and opens it as [`Self::append_layout`] does, or says in
    /// the banner that there is none. Whether a tab opened.
    pub(super) fn open_layout(&mut self, name: &str, replace_fresh: bool) -> bool {
        let config_dir = config::config_dir();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let Some((layout, errors)) = config_dir
            .as_deref()
            .and_then(|dir| layouts::load(dir, name, home.as_deref()))
        else {
            let file = config_dir.unwrap_or_default().join(layouts::LAYOUTS_DIR);
            let detail = ConfigMsg::UnknownLayout(name.to_owned());
            self.show_layout_errors(&[layout_error(file, detail)]);
            return false;
        };
        !self
            .append_layout(name, &layout, errors, replace_fresh)
            .is_empty()
    }

    /// Opens `layout`, named `name`, in new tabs after the last one, and shows its active
    /// tab. With `replace_fresh`, a window still holding its single unused pane loses
    /// it; nothing else is closed. A pane that cannot start is left out; what goes
    /// wrong shows in the banner, after the `errors` of the file. The ids of the tabs
    /// opened.
    pub(super) fn append_layout(
        &mut self,
        name: &str,
        layout: &LayoutFile,
        mut errors: Vec<ConfigError>,
        replace_fresh: bool,
    ) -> Vec<Uuid> {
        let config_dir = config::config_dir();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let file = config_dir
            .as_deref()
            .and_then(|dir| layouts::file(dir, name))
            .unwrap_or_default();
        self.leave_settings();
        let Some((cwd, pane_layout, _)) = self.new_pane_start(NewPane::Tab) else {
            return Vec::new();
        };
        let first = self.workspace.tabs().len();
        let opened = layout.open();
        let mut leaves = opened.leaves.into_iter();
        let old = self.workspace.active_pane_id();
        let fresh = replace_fresh.then(|| self.fresh_pane()).flatten();
        let (proxy, term_config, host) = (&self.proxy, &self.term_config, &self.host);
        let default = self.default_profile.as_deref();
        let added = self
            .workspace
            .append(&opened.tabs, opened.active_tab, |id, saved| {
                let leaf = leaves.next().unwrap_or_default();
                let spawn = leaf_spawn(
                    config_dir.as_deref(),
                    &leaf,
                    default,
                    cwd.clone(),
                    home.clone(),
                );
                if let Some(missing) = spawn.missing_profile {
                    let detail = ConfigMsg::UnknownLayoutProfile(missing);
                    errors.push(layout_error(file.clone(), detail));
                }
                match Terminal::spawn(
                    host,
                    EventProxy::new(proxy.clone(), id),
                    pane_layout.window_size(),
                    term_config.clone(),
                    spawn.spec,
                ) {
                    Ok(terminal) => {
                        let mut pane = Pane::new(id, terminal, pane_layout, saved.font_offset);
                        pane.profile = spawn.profile;
                        pane.startup_line = spawn.line;
                        // Without shell integration nothing tells when the shell reads.
                        pane.type_startup_line();
                        Some(pane)
                    }
                    Err(error) => {
                        log::error!("cannot start a pane of the layout: {error:#}");
                        None
                    }
                }
            });
        // A file without any tab already says what is wrong with it, if anything does.
        if !added && errors.is_empty() {
            let detail = ConfigMsg::LayoutNotOpened(name.to_owned());
            errors.push(layout_error(file, detail));
        }
        self.show_layout_errors(&errors);
        let opened = self.workspace.tabs()[first..]
            .iter()
            .map(|tab| tab.id)
            .collect();
        if added {
            self.focus_changed(old);
            self.close_fresh_pane(fresh);
            self.tips.tab_opened(self.workspace.tabs().len());
        }
        opened
    }

    /// The pane of a window that holds only it, with no command run yet.
    fn fresh_pane(&self) -> Option<PaneId> {
        let [tab] = self.workspace.tabs() else {
            return None;
        };
        let id = tab.active;
        let unused = tab.is_single()
            && self.workspace.pane(id).is_some_and(|pane| {
                crate::terminal::pane::lock(&pane.terminal.timeline)
                    .blocks()
                    .is_empty()
            });
        unused.then_some(id)
    }

    /// Closes the pane `fresh`, replaced by the tabs just opened.
    fn close_fresh_pane(&mut self, fresh: Option<PaneId>) {
        // Other tabs exist: the workspace cannot end up empty.
        if let Some(id) = fresh
            && self.workspace.close_pane(id).is_ok()
        {
            self.relayout();
            self.window.request_redraw();
        }
    }

    /// Says in the banner that `window.startup` asks for a layout, and none is set.
    pub(super) fn show_no_default_layout(&mut self) {
        let file = config::config_file().unwrap_or_default();
        self.show_layout_errors(&[ConfigError {
            key: Some("layouts.default".into()),
            ..layout_error(file, ConfigMsg::NoDefaultLayout)
        }]);
    }

    /// Opens the list asking what to open: the last session, a layout or nothing. With
    /// neither a session nor a layout, there is nothing to ask.
    pub(super) fn open_startup_picker(&mut self) {
        let layouts = config::config_dir()
            .map(|dir| layouts::list(&dir))
            .unwrap_or_default();
        let session = self
            .session_file
            .as_deref()
            .zip(session::sessions_dir())
            .is_some_and(|(own, dir)| session::has_last(&dir, self.window_kind(), own));
        if !session && layouts.is_empty() {
            return;
        }
        let entries = command_palette::startup_entries(self.lang, session, &layouts);
        let palette = CommandPalette::new(self.lang, entries, Vec::new())
            .with_placeholder(Msg::StartupPlaceholder);
        self.overlay = Some(Overlay::Palette {
            palette: Box::new(palette),
            snippets: Vec::new(),
            picker: Some(layouts),
        });
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Whether the list asking what to open at launch is shown.
    pub(super) fn picker_open(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::Palette {
                picker: Some(_),
                ..
            })
        )
    }

    /// Opens what was chosen in that list, its layouts being `layouts`.
    pub(super) fn run_startup_choice(&mut self, choice: StartupChoice, layouts: &[String]) {
        match choice {
            StartupChoice::LastSession => self.restore_last_session(),
            StartupChoice::Layout(index) => {
                if let Some(name) = layouts.get(index) {
                    self.open_layout(name, true);
                }
            }
            StartupChoice::EmptyWindow => {}
        }
    }

    fn window_kind(&self) -> WindowKind {
        if self.quick {
            WindowKind::Quick
        } else {
            WindowKind::Normal
        }
    }

    /// Reopens the last session in this window, in place of its unused pane, and starts
    /// a process for each of its other windows.
    fn restore_last_session(&mut self) {
        let Some((own, dir)) = self.session_file.clone().zip(session::sessions_dir()) else {
            return;
        };
        let snapshot =
            match session::reopen_last(&dir, self.window_kind(), &own, spawn_restored_window) {
                Ok(Some(snapshot)) => snapshot,
                Ok(None) => return,
                Err(error) => {
                    log::warn!("cannot restore the session of {}: {error}", dir.display());
                    return;
                }
            };
        let Some((_, pane_layout, _)) = self.new_pane_start(NewPane::Tab) else {
            return;
        };
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let old = self.workspace.active_pane_id();
        let fresh = self.fresh_pane();
        let (proxy, term_config, host) = (&self.proxy, &self.term_config, &self.host);
        let added = self
            .workspace
            .append(&snapshot.tabs, snapshot.active_tab, |id, saved| {
                restored_pane(
                    host,
                    EventProxy::new(proxy.clone(), id),
                    pane_layout,
                    term_config.clone(),
                    home.clone(),
                    id,
                    saved,
                )
            });
        if added {
            self.focus_changed(old);
            self.close_fresh_pane(fresh);
            self.relayout();
        }
    }

    /// Opens the box asking the name the window is saved under, as a layout.
    pub(super) fn open_save_layout(&mut self) {
        self.leave_settings();
        self.overlay = Some(Overlay::Name(NameBox::save_layout()));
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Saves the window as the layout `name`, asking first when there is one already.
    /// An empty name saves nothing.
    pub(super) fn save_layout(&mut self, name: &str) {
        if name.is_empty() {
            return;
        }
        let exists = config::config_dir()
            .and_then(|dir| layouts::file(&dir, name))
            .is_some_and(|file| file.exists());
        if exists {
            self.overlay = Some(Overlay::ReplaceLayout(name.to_owned()));
            self.window.request_redraw();
            self.update_pointer();
        } else {
            self.write_layout(name);
        }
    }

    /// Writes the window to the file of the layout `name`. A failure shows in the
    /// banner.
    pub(super) fn write_layout(&mut self, name: &str) {
        let Some(dir) = config::config_dir() else {
            let detail = ConfigMsg::NoConfigDir;
            self.show_config_error(ConfigError::read(PathBuf::from(name), detail));
            return;
        };
        let Some(file) = layouts::file(&dir, name) else {
            let detail = ConfigMsg::InvalidLayoutName(name.to_owned());
            self.show_config_error(layout_error(dir.join(layouts::LAYOUTS_DIR), detail));
            return;
        };
        let (tabs, active_tab) = self.workspace.snapshot();
        let layout = LayoutFile::capture(&tabs, active_tab);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if let Err(error) = layouts::save(&file, &layout, home.as_deref()) {
            self.show_config_error(ConfigError {
                kind: ConfigErrorKind::Write,
                ..layout_error(file, ConfigMsg::CannotWrite(error.to_string()))
            });
        }
    }

    /// Shows the errors met while opening a layout in the configuration banner.
    fn show_layout_errors(&mut self, errors: &[ConfigError]) {
        if errors.is_empty() {
            return;
        }
        for error in errors {
            log::warn!("{}", error.text(Lang::EnUs));
        }
        self.config_banner = Banner::config_errors(errors, self.lang);
        self.relayout();
    }
}

/// The pane `id` of a saved window, its shell started in its saved directory (or its
/// nearest parent still there) with `layout`, resized once the window lays it out. A
/// shell that fails is logged.
pub(super) fn restored_pane(
    host: &Host,
    events: EventProxy,
    layout: GridLayout,
    term_config: TermConfig,
    home: Option<PathBuf>,
    id: PaneId,
    saved: SavedPane,
) -> Option<Pane> {
    let found = profiles::resolve(
        config::config_dir().as_deref(),
        saved.profile.as_deref(),
        None,
        home.as_deref(),
    );
    let spec = SpawnSpec::reopened(found.as_ref().map(|(_, profile)| profile), saved.cwd, home);
    match Terminal::spawn(host, events, layout.window_size(), term_config, spec) {
        Ok(terminal) => {
            let mut pane = Pane::new(id, terminal, layout, saved.font_offset);
            // Kept even without its file, which may come back.
            pane.profile = saved.profile;
            Some(pane)
        }
        Err(error) => {
            log::error!("cannot start a shell of the restored session: {error:#}");
            None
        }
    }
}

/// What a window opens once it exists, instead of its single pane.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) enum Opening {
    #[default]
    Fresh,
    /// The layout of this name; `None` when the default one is asked for and unset.
    Layout(Option<String>),
    /// The list asking what to open.
    Picker,
}

/// What the window of `kind` opens: the layout `requested` (`--layout`), else what
/// `window.startup` says. The quick terminal, a launch that asks for something else
/// (`own_content`: `-e`, `--no-restore`) and a window reopened by another one
/// (`reopened`) only open what they were asked for. The `session` value is handled
/// before the window exists.
pub(super) fn opening(
    config: &Config,
    requested: Option<String>,
    kind: WindowKind,
    own_content: bool,
    reopened: bool,
) -> Opening {
    if let Some(name) = requested {
        return Opening::Layout(Some(name));
    }
    if kind == WindowKind::Quick || own_content || reopened {
        return Opening::Fresh;
    }
    match config.window.startup {
        WindowStartup::Layout => Opening::Layout(config.layouts.default.clone()),
        WindowStartup::Picker => Opening::Picker,
        WindowStartup::Session | WindowStartup::Fresh => Opening::Fresh,
    }
}

/// An error about the layout of `file`.
fn layout_error(file: PathBuf, detail: ConfigMsg) -> ConfigError {
    ConfigError {
        file,
        line: None,
        key: None,
        kind: ConfigErrorKind::InvalidValue,
        detail: Box::new(detail),
    }
}

/// What the pane of a layout starts with.
#[derive(Debug)]
struct LeafSpawn {
    spec: SpawnSpec,
    /// The command of the leaf, typed in the shell once it runs.
    line: Option<String>,
    /// The base profile of the pane.
    profile: Option<String>,
    /// The profile the layout names and that has no file.
    missing_profile: Option<String>,
}

/// What `leaf` starts: its profile, else `default`, then its own command, directory
/// and variables over those of the profile; `cwd` is the directory of a pane that
/// gives none.
fn leaf_spawn(
    config_dir: Option<&Path>,
    leaf: &LeafSpec,
    default: Option<&str>,
    cwd: Option<PathBuf>,
    home: Option<PathBuf>,
) -> LeafSpawn {
    let requested = leaf.profile.as_deref();
    let (mut spec, found) = launch_spec(config_dir, requested, default, cwd, home.clone());
    // The default profile missing is not an error of the layout.
    let missing_profile = found.is_none().then(|| leaf.profile.clone()).flatten();
    // The command of the leaf runs in the shell, which stays once it ends; it takes
    // the place of the program of the profile.
    let line = leaf.command.as_deref().map(command_line);
    if line.is_some() {
        spec.program = None;
    }
    if let Some(dir) = &leaf.cwd {
        spec.cwd = nearest_existing_dir(dir, home).or(spec.cwd);
    }
    spec.env
        .retain(|(name, _)| leaf.env.iter().all(|(other, _)| other != name));
    spec.env.extend(leaf.env.iter().cloned());
    LeafSpawn {
        spec,
        line,
        // Kept even without its file, which may come back.
        profile: found.or_else(|| leaf.profile.clone()),
        missing_profile,
    }
}

/// `command` as a line of a shell: the words it would change are quoted.
fn command_line(command: &[String]) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./:=,@%+".contains(c);
    let words: Vec<String> = command
        .iter()
        .map(|word| {
            if !word.is_empty() && word.chars().all(plain) {
                word.clone()
            } else {
                format!("'{}'", word.replace('\'', r"'\''"))
            }
        })
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A config directory holding the profile `work`.
    fn config_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("graphene-leaf-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        std::fs::write(
            dir.join("profiles/work.toml"),
            "command = [\"ssh\", \"work\"]\n[env]\nA = \"1\"\nB = \"2\"\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn the_startup_setting_decides_what_a_window_opens() {
        let opening_of = |startup| {
            let mut config = Config::default();
            config.window.startup = startup;
            config.layouts.default = Some("dev".into());
            opening(&config, None, WindowKind::Normal, false, false)
        };
        assert_eq!(opening_of(WindowStartup::Fresh), Opening::Fresh);
        assert_eq!(opening_of(WindowStartup::Session), Opening::Fresh);
        assert_eq!(
            opening_of(WindowStartup::Layout),
            Opening::Layout(Some("dev".into()))
        );
        assert_eq!(opening_of(WindowStartup::Picker), Opening::Picker);
    }

    #[test]
    fn a_requested_layout_wins_and_other_launches_ask_nothing() {
        let mut config = Config::default();
        config.window.startup = WindowStartup::Picker;
        let requested = opening(&config, Some("ops".into()), WindowKind::Normal, true, false);
        assert_eq!(requested, Opening::Layout(Some("ops".into())));
        for (kind, own_content, reopened) in [
            (WindowKind::Quick, false, false),
            (WindowKind::Normal, true, false),
            (WindowKind::Normal, false, true),
        ] {
            let found = opening(&config, None, kind, own_content, reopened);
            assert_eq!(found, Opening::Fresh, "{kind:?} {own_content} {reopened}");
        }
        config.window.startup = WindowStartup::Layout;
        let unset = opening(&config, None, WindowKind::Normal, false, false);
        assert_eq!(unset, Opening::Layout(None));
    }

    #[test]
    fn a_leaf_wins_over_its_profile() {
        let dir = config_dir("over");
        let leaf = LeafSpec {
            profile: Some("work".into()),
            command: Some(vec!["htop".into()]),
            cwd: Some(dir.join("gone")),
            env: vec![("B".into(), "3".into())],
            focus: false,
        };
        let spawn = leaf_spawn(Some(&dir), &leaf, None, Some("/".into()), None);
        assert_eq!(spawn.spec.program, None);
        assert_eq!(spawn.line.as_deref(), Some("htop"));
        // A directory that is gone gives its nearest parent.
        assert_eq!(spawn.spec.cwd.as_deref(), Some(dir.as_path()));
        assert_eq!(
            spawn.spec.env,
            [("A".into(), "1".into()), ("B".into(), "3".into())]
        );
        assert_eq!(spawn.profile.as_deref(), Some("work"));
        assert_eq!(spawn.missing_profile, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_leaf_without_profile_takes_the_default_one_and_the_current_directory() {
        let dir = config_dir("default");
        let spawn = leaf_spawn(
            Some(&dir),
            &LeafSpec::default(),
            Some("work"),
            Some("/".into()),
            None,
        );
        assert_eq!(
            spawn.spec.program,
            Some(vec!["ssh".to_owned(), "work".into()])
        );
        assert_eq!(spawn.spec.cwd, Some("/".into()));
        assert_eq!(spawn.profile.as_deref(), Some("work"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_command_of_a_leaf_is_a_line_of_the_shell() {
        let line = |words: &[&str]| {
            command_line(
                &words
                    .iter()
                    .map(|word| (*word).to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(line(&["ssh", "user@host"]), "ssh user@host");
        assert_eq!(
            line(&["echo", "a b", "it's", "", "$HOME"]),
            r"echo 'a b' 'it'\''s' '' '$HOME'"
        );
    }

    #[test]
    fn a_profile_without_file_is_reported_and_kept() {
        let dir = config_dir("missing");
        let leaf = LeafSpec {
            profile: Some("prod".into()),
            ..LeafSpec::default()
        };
        let spawn = leaf_spawn(Some(&dir), &leaf, Some("work"), None, None);
        assert_eq!(spawn.spec.program, None);
        assert_eq!(spawn.profile.as_deref(), Some("prod"));
        assert_eq!(spawn.missing_profile.as_deref(), Some("prod"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
