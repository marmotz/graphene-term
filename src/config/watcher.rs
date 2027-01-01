//! Hot reload: watches the configuration directory and reports changes to
//! `config.toml`, the user themes, profiles, layouts and shaders.
//!
//! The directory is watched rather than the file: editors save through a rename, which
//! replaces the watched inode. Bursts of events (an editor writes a temporary file,
//! renames it, changes its mode) are debounced into a single change.
//!
//! A watched file may be a symbolic link to a file elsewhere (a dotfiles repository):
//! its target is watched too.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::event::{Event, EventKind};
use notify::{RecursiveMode, Watcher};

use crate::config::layouts::LAYOUTS_DIR;
use crate::config::profiles::PROFILES_DIR;
use crate::config::{CONFIG_FILE, KEYBINDINGS_FILE, TRIGGERS_FILE};
use crate::platform::atomic_file::resolve_links;
use crate::theme::THEMES_DIR;

/// Folder of the configuration directory holding the user shaders.
pub const SHADERS_DIR: &str = "shaders";

/// Quiet time after the last event before the change is reported.
pub const DEBOUNCE: Duration = Duration::from_millis(100);

/// Starts the watcher thread on `dir`, the configuration directory. `on_change` is
/// called once per burst of changes. A directory that does not exist, or a watcher
/// that cannot start, is logged and leaves hot reload off.
pub fn spawn(dir: PathBuf, on_change: impl Fn() + Send + 'static) {
    spawn_debounced(dir, DEBOUNCE, on_change);
}

/// [`spawn`] with a given quiet time, shortened by the tests.
fn spawn_debounced(dir: PathBuf, delay: Duration, on_change: impl Fn() + Send + 'static) {
    if !dir.is_dir() {
        log::warn!(
            "{} does not exist: configuration hot reload is off",
            dir.display()
        );
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("config-watcher".into())
        .spawn(move || {
            if let Err(error) = watch(&dir, delay, on_change) {
                log::warn!(
                    "cannot watch {}: {error}: configuration hot reload is off",
                    dir.display()
                );
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot start the configuration watcher: {error}");
    }
}

/// Runs the watcher until its channel closes.
fn watch(dir: &Path, delay: Duration, on_change: impl Fn()) -> notify::Result<()> {
    let (sender, receiver) = mpsc::channel();
    // FSEvents can coalesce atomic editor renames on macOS without reporting the new
    // path reliably. Poll the small settings directory instead so replace saves reload.
    #[cfg(target_os = "macos")]
    let mut watcher = notify::PollWatcher::new(
        sender,
        notify::Config::default()
            .with_poll_interval(Duration::from_millis(100))
            .with_compare_contents(true),
    )?;
    #[cfg(not(target_os = "macos"))]
    let mut watcher = notify::recommended_watcher(sender)?;
    watcher.watch(dir, RecursiveMode::NonRecursive)?;
    let mut missing = vec![
        dir.join(THEMES_DIR),
        dir.join(SHADERS_DIR),
        dir.join(PROFILES_DIR),
        dir.join(LAYOUTS_DIR),
    ];
    let mut debounce = Debounce::new(delay);
    let mut links = Links::default();
    links.refresh(dir, &mut watcher);
    loop {
        // `themes/`, `shaders/`, `profiles/` and `layouts/` may be created after startup: watch them
        // as soon as they exist.
        let waiting = missing.len();
        missing.retain(|folder| {
            if !folder.is_dir() {
                return true;
            }
            let watched = watcher.watch(folder, RecursiveMode::NonRecursive);
            if let Err(error) = &watched {
                log::warn!("cannot watch {}: {error}", folder.display());
            }
            watched.is_err()
        });
        // A folder that just appeared may already hold links.
        if missing.len() != waiting {
            links.refresh(dir, &mut watcher);
        }
        let received = match debounce.wait(Instant::now()) {
            Some(timeout) => receiver.recv_timeout(timeout),
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(Ok(event)) => {
                if is_relevant(&event, dir, &links.targets) {
                    debounce.touch(Instant::now());
                }
            }
            Ok(Err(error)) => log::warn!("configuration watcher: {error}"),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if debounce.fire(Instant::now()) {
            // A link may have been created, removed or pointed elsewhere.
            links.refresh(dir, &mut watcher);
            on_change();
        }
    }
}

/// The symbolic links among the watched files.
#[derive(Debug, Default)]
struct Links {
    /// The files they point to, under the path their events carry.
    targets: HashSet<PathBuf>,
    /// The watches added for those files, outside the configuration folders.
    watches: HashSet<PathBuf>,
}

impl Links {
    /// Reads the links of `dir` again and moves the watches of `watcher` to their
    /// targets.
    fn refresh(&mut self, dir: &Path, watcher: &mut impl Watcher) {
        let folders: Vec<(PathBuf, PathBuf)> = std::iter::once(dir.to_path_buf())
            .chain([THEMES_DIR, SHADERS_DIR, PROFILES_DIR, LAYOUTS_DIR].map(|name| dir.join(name)))
            // A folder that does not exist holds no link and no target.
            .filter_map(|folder| Some((folder.canonicalize().ok()?, folder)))
            .collect();
        let mut targets = HashSet::new();
        let mut watches = HashSet::new();
        for file in linked_files(dir) {
            let target = match resolve_links(&file) {
                Ok(target) => target,
                Err(error) => {
                    log::warn!("cannot follow {}: {error}", file.display());
                    continue;
                }
            };
            let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
                continue;
            };
            let Ok(parent) = parent.canonicalize() else {
                log::debug!("{}: the folder of its target is missing", file.display());
                continue;
            };
            // A folder already watched keeps its path: watching it again under another
            // one would rename the paths of its events.
            if let Some((_, folder)) = folders.iter().find(|(canonical, _)| *canonical == parent) {
                targets.insert(folder.join(name));
                continue;
            }
            let target = parent.join(name);
            // The macOS watcher polls: give it the file, not a folder that may be large.
            #[cfg(target_os = "macos")]
            watches.insert(target.clone());
            #[cfg(not(target_os = "macos"))]
            watches.insert(parent);
            targets.insert(target);
        }
        for path in self.watches.difference(&watches) {
            if let Err(error) = watcher.unwatch(path) {
                log::debug!("cannot unwatch {}: {error}", path.display());
            }
        }
        // Added again every time: a removed and recreated path has lost its watch.
        watches.retain(|path| {
            if !path.exists() {
                return false;
            }
            let watched = watcher.watch(path, RecursiveMode::NonRecursive);
            if let Err(error) = &watched {
                log::warn!("cannot watch {}: {error}", path.display());
            }
            watched.is_ok()
        });
        self.targets = targets;
        self.watches = watches;
    }
}

/// The watched files of `dir` that are symbolic links.
fn linked_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = vec![
        dir.join(CONFIG_FILE),
        dir.join(KEYBINDINGS_FILE),
        dir.join(TRIGGERS_FILE),
    ];
    for folder in [THEMES_DIR, SHADERS_DIR, PROFILES_DIR, LAYOUTS_DIR] {
        // A missing or unreadable folder has no file to follow.
        let Ok(entries) = std::fs::read_dir(dir.join(folder)) else {
            continue;
        };
        files.extend(
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| watched_file(path, dir)),
        );
    }
    files.retain(|file| file.is_symlink());
    files
}

/// Whether `event` may change the configuration in `dir`: a creation, a change or a
/// removal of `config.toml`, of a `.toml` file of `themes/`, `profiles/` or `layouts/`,
/// of a shader of `shaders/` or of one of the `targets` of their links. Reads are not:
/// the reload reading the files would otherwise trigger the next one.
fn is_relevant(event: &Event, dir: &Path, targets: &HashSet<PathBuf>) -> bool {
    let changes = matches!(
        event.kind,
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) | EventKind::Any
    );
    changes
        && event
            .paths
            .iter()
            .any(|path| watched_file(path, dir) || targets.contains(path))
}

/// Whether `path` is `config.toml`, `keybindings.toml`, a theme, a profile, a layout or a
/// shader of `dir`.
fn watched_file(path: &Path, dir: &Path) -> bool {
    if [CONFIG_FILE, KEYBINDINGS_FILE, TRIGGERS_FILE]
        .iter()
        .any(|file| path == dir.join(file))
    {
        return true;
    }
    let in_folder = |folder: &str, suffix: &str| {
        path.parent() == Some(&dir.join(folder))
            && path
                .extension()
                .is_some_and(|extension| extension == suffix)
    };
    in_folder(THEMES_DIR, "toml")
        || in_folder(SHADERS_DIR, "wgsl")
        || in_folder(PROFILES_DIR, "toml")
        || in_folder(LAYOUTS_DIR, "toml")
}

/// Merges a burst of events into one: fires `delay` after the last one.
#[derive(Debug)]
pub(crate) struct Debounce {
    delay: Duration,
    deadline: Option<Instant>,
}

impl Debounce {
    pub(crate) fn new(delay: Duration) -> Self {
        Self {
            delay,
            deadline: None,
        }
    }

    /// Records an event at `now`, pushing the deadline back.
    pub(crate) fn touch(&mut self, now: Instant) {
        self.deadline = Some(now + self.delay);
    }

    /// How long to wait for the next event before the deadline, `None` (forever)
    /// without pending event.
    pub(crate) fn wait(&self, now: Instant) -> Option<Duration> {
        self.deadline
            .map(|deadline| deadline.saturating_duration_since(now))
    }

    /// Whether the deadline has passed; clears it when it has.
    pub(crate) fn fire(&mut self, now: Instant) -> bool {
        match self.deadline {
            Some(deadline) if deadline <= now => {
                self.deadline = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
