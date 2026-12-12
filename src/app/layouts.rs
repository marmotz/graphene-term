//! Opening a layout in the window and saving the window as one.

use std::path::{Path, PathBuf};

use crate::config::layouts::{self, LayoutFile, LeafSpec};
use crate::config::{self, ConfigError, ConfigErrorKind};
use crate::i18n::{ConfigMsg, Lang};
use crate::renderer::banner::Banner;
use crate::renderer::chrome::rename_tab::RenameTab;
use crate::state::session::nearest_existing_dir;
use crate::terminal::pane::Pane;
use crate::terminal::{EventProxy, SpawnSpec, Terminal};

use super::panes::{NewPane, launch_spec};
use super::{Overlay, Session};

impl Session {
    /// Opens the layout `name` in new tabs after the last one, and shows its active
    /// tab. Nothing is closed. A pane that cannot start is left out; what goes wrong
    /// shows in the banner.
    #[expect(
        dead_code,
        reason = "reached from --layout (#383), the palette and the shortcuts (#384)"
    )]
    pub(super) fn open_layout(&mut self, name: &str) {
        let config_dir = config::config_dir();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let Some((layout, mut errors)) = config_dir
            .as_deref()
            .and_then(|dir| layouts::load(dir, name, home.as_deref()))
        else {
            let file = config_dir.unwrap_or_default().join(layouts::LAYOUTS_DIR);
            let detail = ConfigMsg::UnknownLayout(name.to_owned());
            self.show_layout_errors(&[layout_error(file, detail)]);
            return;
        };
        let file = config_dir
            .as_deref()
            .and_then(|dir| layouts::file(dir, name))
            .unwrap_or_default();
        self.leave_settings();
        let Some((cwd, pane_layout, _)) = self.new_pane_start(NewPane::Tab) else {
            return;
        };
        let opened = layout.open();
        let mut leaves = opened.leaves.into_iter();
        let old = self.workspace.active_pane_id();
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
        if added {
            self.focus_changed(old);
            self.tips.tab_opened(self.workspace.tabs().len());
        }
    }

    /// Opens the box asking the name the window is saved under, as a layout.
    #[expect(
        dead_code,
        reason = "reached from the palette and the shortcuts (#384)"
    )]
    pub(super) fn open_save_layout(&mut self) {
        self.leave_settings();
        self.overlay = Some(Overlay::RenameTab(RenameTab::save_layout()));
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
    if let Some(command) = &leaf.command {
        spec.program = Some(command.clone());
    }
    if let Some(dir) = &leaf.cwd {
        spec.cwd = nearest_existing_dir(dir, home).or(spec.cwd);
    }
    spec.env
        .retain(|(name, _)| leaf.env.iter().all(|(other, _)| other != name));
    spec.env.extend(leaf.env.iter().cloned());
    LeafSpawn {
        spec,
        // Kept even without its file, which may come back.
        profile: found.or_else(|| leaf.profile.clone()),
        missing_profile,
    }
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
        assert_eq!(spawn.spec.program, Some(vec!["htop".to_owned()]));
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
