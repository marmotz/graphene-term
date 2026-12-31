//! The saved session: what each window shows (tabs, split trees, current directories),
//! written to `<state_dir>/sessions/<instance>.json` while it runs, so that a later
//! launch can reopen it (`window.startup`).
//!
//! Each participating instance also holds an exclusive `flock` on
//! `sessions/<instance>.lock` for its whole life: an instance is alive while its lock
//! cannot be taken. The kernel releases it when the process dies, crash included.
//! Errors are only logged: the session is a convenience, never a reason to fail.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config;
use crate::platform::atomic_file;
use crate::platform::file_lock::lock;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::state::window_state::WindowState;
use crate::theme::tab_color::TabColor;
use crate::workspace::groups::TabGroup;
use crate::workspace::tree::Axis;

/// Version of the format written; a file of another version is ignored and removed.
pub const SESSION_VERSION: u32 = 1;
/// Folder of the session files inside the state directory.
pub const SESSIONS_DIR: &str = "sessions";
/// Shortest time between two checks of the window for changes to save.
pub const SESSION_SAVE_INTERVAL: Duration = Duration::from_secs(2);
/// Longest time the file of a live instance goes without its modification date being
/// updated, so that the date tells when an instance that crashed died.
pub const HEARTBEAT: Duration = Duration::from_secs(10);
/// Longest time between the end of a window and the end of the last one for both to
/// be reopened: windows closed together (logout, shutdown) come back, a window closed
/// while others stayed open does not.
pub const GRACE: Duration = Duration::from_secs(15);
/// Lock held while a launch picks the snapshot it reopens, so that two launches at
/// once never reopen the same window.
pub const RESTORE_LOCK: &str = ".restore.lock";
/// Prefix of the snapshots kept for another process to reopen; never picked here.
const PENDING_PREFIX: &str = "pending-";

/// Kind of window a snapshot belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WindowKind {
    /// An ordinary window.
    #[default]
    Normal,
    /// The quick terminal of `graphene --quick`.
    Quick,
}

/// Everything saved about one window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowSnapshot {
    /// [`SESSION_VERSION`].
    pub version: u32,
    pub kind: WindowKind,
    pub window: WindowState,
    /// Outer position in physical pixels and name of the screen; `None` where the
    /// platform does not tell (Wayland).
    pub placement: Option<Placement>,
    /// Tabs in order. Empty when the window closed because its last shell exited:
    /// nothing is left to reopen.
    pub tabs: Vec<TabSnapshot>,
    /// Groups of the tabs; none in a file without them.
    #[serde(default)]
    pub groups: Vec<TabGroup>,
    /// Index of the shown tab in `tabs`.
    pub active_tab: usize,
    /// Unix seconds of the clean exit; `None` while the window runs, or after a crash.
    pub closed_at: Option<u64>,
}

/// Where a window was on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub monitor: Option<String>,
}

/// A tab: its split tree and the pane with the focus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabSnapshot {
    /// The id of the tab, kept wherever its snapshot goes. A new one is drawn for a
    /// snapshot written before it existed.
    #[serde(default = "Uuid::now_v7")]
    pub id: Uuid,
    /// Title given by the user; `None` for the automatic title.
    pub title: Option<String>,
    /// Color given by the user; `None` for the default look, as in a file without it.
    #[serde(default)]
    pub color: Option<TabColor>,
    /// Icon given by the user; `None` for the automatic one, as in a file without it.
    #[serde(default)]
    pub icon: Option<TabIcon>,
    /// Id of the group of the tab, one of [`WindowSnapshot::groups`].
    #[serde(default)]
    pub group: Option<Uuid>,
    pub tree: NodeSnapshot,
    /// Rank of the active pane among the leaves of `tree`, depth first.
    pub active: usize,
    pub zoomed: bool,
}

/// A node of a split tree. Pane ids are not saved: they are allocated again when the
/// tree is rebuilt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NodeSnapshot {
    Pane {
        cwd: Option<PathBuf>,
        /// Points added by the user to the configured font size in this pane. Left out
        /// of the file at 0, and read as 0 from a file without it.
        #[serde(default, skip_serializing_if = "is_zero")]
        font_offset: f32,
        /// Profile the pane was opened with.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        /// Nothing of the pane goes to the block history. Left out of the file when off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        private: bool,
    },
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<NodeSnapshot>,
        second: Box<NodeSnapshot>,
    },
}

/// Whether a font offset is the default one, left out of the session file.
fn is_zero(offset: &f32) -> bool {
    *offset == 0.0
}

/// The leading field of a session file, read before the rest to tell a known format.
#[derive(Deserialize)]
struct Versioned {
    version: u32,
}

impl WindowSnapshot {
    /// Reads `file`. A missing file gives `None`; an unreadable, corrupt or unknown
    /// version one gives `None`, is logged and removed.
    pub fn load(file: &Path) -> Option<WindowSnapshot> {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(error) => {
                log::warn!("cannot read {}: {error}", file.display());
                remove(file);
                return None;
            }
        };
        let snapshot = match serde_json::from_str::<Versioned>(&text) {
            Ok(Versioned {
                version: SESSION_VERSION,
            }) => serde_json::from_str(&text)
                .map_err(|error| log::warn!("ignoring corrupt {}: {error}", file.display()))
                .ok(),
            Ok(Versioned { version }) => {
                log::warn!(
                    "ignoring {}: unknown session version {version}",
                    file.display()
                );
                None
            }
            Err(error) => {
                log::warn!("ignoring corrupt {}: {error}", file.display());
                None
            }
        };
        if snapshot.is_none() {
            remove(file);
        }
        snapshot
    }
}

/// The `kind` field of a session file, read without the rest.
#[derive(Deserialize)]
struct Kinded {
    #[serde(default)]
    kind: WindowKind,
}

/// Kind of the live instance whose session file is `file`: [`WindowKind::Normal`] when
/// the file is missing or unreadable, as at the very start of an instance, before its
/// first write. Never removes the file: it belongs to a running instance.
fn live_kind(file: &Path) -> WindowKind {
    fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Kinded>(&text).ok())
        .map_or(WindowKind::Normal, |kinded| kinded.kind)
}

/// When the window of `snapshot`, saved in a file last modified at `modified`, ended:
/// its clean exit, else the last write or heartbeat (a crash).
fn ended_at(snapshot: &WindowSnapshot, modified: SystemTime) -> SystemTime {
    snapshot.closed_at.map_or(modified, |seconds| {
        UNIX_EPOCH + Duration::from_secs(seconds)
    })
}

/// Splits `candidates`, each with its end, into the ones ended less than [`GRACE`]
/// before the last end, latest first, and the others.
fn select<T>(mut candidates: Vec<(T, SystemTime)>) -> (Vec<T>, Vec<T>) {
    candidates.sort_by_key(|&(_, end)| std::cmp::Reverse(end));
    let Some(&(_, latest)) = candidates.first() else {
        return (Vec::new(), Vec::new());
    };
    let (kept, dropped): (Vec<_>, Vec<_>) = candidates
        .into_iter()
        .partition(|(_, end)| latest.duration_since(*end).unwrap_or_default() < GRACE);
    (
        kept.into_iter().map(|(item, _)| item).collect(),
        dropped.into_iter().map(|(item, _)| item).collect(),
    )
}

/// Takes the place of this process in the session folder `dir`, as a window of
/// `kind`, and picks the snapshot it reopens:
///
/// - none while an instance of the same kind runs: the window opens fresh;
/// - else the latest of the snapshots of `kind` ended within [`GRACE`] of each other,
///   renamed to the file of this instance. The older ones are removed. Each other kept
///   one is renamed `pending-<n>.json` and handed to `reopen`, which starts the process
///   that reopens it (see [`adopt`]); a file `reopen` fails on is removed. Unreadable
///   files are removed.
///
/// There is a single quick terminal: for [`WindowKind::Quick`], the other kept
/// snapshots are removed, never handed to `reopen`. Snapshots of another kind are
/// always left alone.
///
/// Holds [`RESTORE_LOCK`] meanwhile, until the instance is claimed and the other
/// windows are handed over: a launch that follows sees it alive.
pub fn start(
    dir: &Path,
    kind: WindowKind,
    mut reopen: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<(Instance, Option<WindowSnapshot>)> {
    fs::create_dir_all(dir)?;
    let _restoring = lock(&dir.join(RESTORE_LOCK))?;
    let (kept, dropped) = select(ended_windows(dir, kind, None)?);
    for (file, _) in &dropped {
        remove(file);
    }
    let instance = Instance::claim(dir)?;
    let mut kept = kept.into_iter();
    let restored = match kept.next() {
        Some((file, snapshot)) => match fs::rename(&file, instance.file()) {
            Ok(()) => Some(snapshot),
            Err(error) => {
                log::warn!("cannot reopen {}: {error}", file.display());
                None
            }
        },
        None => None,
    };
    if kind == WindowKind::Quick {
        for (file, _) in kept {
            remove(&file);
        }
        return Ok((instance, restored));
    }
    for file in park(dir, kept.map(|(file, _)| file)) {
        if let Err(error) = reopen(&file) {
            log::warn!("cannot reopen {}: {error}", file.display());
            remove(&file);
        }
    }
    Ok((instance, restored))
}

/// A saved window and when it ended.
type Ended = ((PathBuf, WindowSnapshot), SystemTime);

/// The saved windows of `kind` that no process shows, with when they ended: none while
/// an instance of `kind` runs, other than the one of the lock file `own`. Removes the
/// locks of the instances that died and the unreadable files. Called under
/// [`RESTORE_LOCK`].
fn ended_windows(dir: &Path, kind: WindowKind, own: Option<&Path>) -> io::Result<Vec<Ended>> {
    let mut live = Vec::new();
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name == RESTORE_LOCK || name.starts_with(PENDING_PREFIX) || Some(path.as_path()) == own {
            continue;
        }
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("lock") if is_alive(&path) => live.push(live_kind(&path.with_extension("json"))),
            // The lock of an instance that died: its snapshot, if any, is read below.
            Some("lock") => remove(&path),
            Some("json") => files.push(path),
            _ => {}
        }
    }
    if live.contains(&kind) {
        // An instance of the same kind runs: the snapshots are left alone.
        return Ok(Vec::new());
    }
    let own_snapshot = own.map(|lock| lock.with_extension("json"));
    let mut candidates = Vec::new();
    for file in files {
        if Some(&file) == own_snapshot.as_ref() || is_alive(&file.with_extension("lock")) {
            continue;
        }
        let Ok(modified) = fs::metadata(&file).and_then(|metadata| metadata.modified()) else {
            continue;
        };
        let Some(snapshot) = WindowSnapshot::load(&file) else {
            continue;
        };
        if snapshot.kind == kind {
            let end = ended_at(&snapshot, modified);
            candidates.push(((file, snapshot), end));
        }
    }
    Ok(candidates)
}

/// Takes the place of this process in the session folder `dir`, as a window of `kind`
/// that restores nothing. The saved windows that the next restoring launch would drop
/// are removed, so that they do not pile up; the last ones stay for it.
pub fn start_unrestored(dir: &Path, kind: WindowKind) -> io::Result<Instance> {
    fs::create_dir_all(dir)?;
    let _restoring = lock(&dir.join(RESTORE_LOCK))?;
    let (_, dropped) = select(ended_windows(dir, kind, None)?);
    for (file, _) in &dropped {
        remove(file);
    }
    Instance::claim(dir)
}

/// Whether there is a last session of `kind` for [`reopen_last`], `own` being the
/// snapshot file of this process.
pub fn has_last(dir: &Path, kind: WindowKind, own: &Path) -> bool {
    let found = lock(&dir.join(RESTORE_LOCK))
        .and_then(|_restoring| ended_windows(dir, kind, Some(&own.with_extension("lock"))));
    match found {
        Ok(candidates) => !candidates.is_empty(),
        Err(error) => {
            log::warn!("cannot read {}: {error}", dir.display());
            false
        }
    }
}

/// Takes the last session of `kind` for a process already in the session folder `dir`,
/// with the snapshot file `own`: the latest window is returned, to be opened by this
/// process, and each other one handed to `reopen`, as [`start`] does.
pub fn reopen_last(
    dir: &Path,
    kind: WindowKind,
    own: &Path,
    mut reopen: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<Option<WindowSnapshot>> {
    let _restoring = lock(&dir.join(RESTORE_LOCK))?;
    let candidates = ended_windows(dir, kind, Some(&own.with_extension("lock")))?;
    let (kept, dropped) = select(candidates);
    for (file, _) in &dropped {
        remove(file);
    }
    let mut kept = kept.into_iter();
    let restored = kept.next().map(|(file, snapshot)| {
        remove(&file);
        snapshot
    });
    for file in park(dir, kept.map(|(file, _)| file)) {
        if let Err(error) = reopen(&file) {
            log::warn!("cannot reopen {}: {error}", file.display());
            remove(&file);
        }
    }
    Ok(restored)
}

/// Renames each of `files` to a free `pending-<n>.json` of `dir`, for another process
/// to reopen, and returns the new names. A file that cannot be renamed is left alone.
/// Called under [`RESTORE_LOCK`], so that no other launch takes a name meanwhile.
fn park(dir: &Path, files: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut parked = Vec::new();
    for file in files {
        let pending = free_pending(dir);
        match fs::rename(&file, &pending) {
            Ok(()) => parked.push(pending),
            Err(error) => log::warn!("cannot keep {} to reopen: {error}", file.display()),
        }
    }
    parked
}

/// The first `pending-<n>.json` of `dir` that does not exist. Called under
/// [`RESTORE_LOCK`].
fn free_pending(dir: &Path) -> PathBuf {
    let mut next = 0_usize;
    loop {
        let pending = dir.join(format!("{PENDING_PREFIX}{next}.json"));
        if !pending.exists() {
            return pending;
        }
        next += 1;
    }
}

/// Writes `snapshot` in the session folder `dir` for the process that takes the place of
/// this one (`--restore-session`), and returns its file.
pub fn hand_over(dir: &Path, snapshot: &WindowSnapshot) -> io::Result<PathBuf> {
    let json = serde_json::to_string_pretty(snapshot)?;
    fs::create_dir_all(dir)?;
    let _restoring = lock(&dir.join(RESTORE_LOCK))?;
    let file = free_pending(dir);
    atomic_file::write_atomic(&file, &json)?;
    Ok(file)
}

/// Makes `file`, handed over to a process that could not start, the one of a window that
/// ended: the next launch that restores the session reopens it. Returns its new name.
pub fn give_back(file: &Path) -> io::Result<PathBuf> {
    let dir = file.parent().unwrap_or(Path::new(""));
    let _restoring = lock(&dir.join(RESTORE_LOCK))?;
    let instance = Instance::claim(dir)?;
    fs::rename(file, instance.file())?;
    Ok(instance.file().to_path_buf())
}

/// Reads then removes `file`, a window handed over (`--restore-session`) to a launch that
/// does not save its own. `None`, a fresh window, when it
/// cannot be read or is not a `pending-<n>.json` of `dir`.
pub fn take(dir: &Path, file: &Path) -> Option<WindowSnapshot> {
    if !is_pending(dir, file) {
        log::warn!("{} is not a window to reopen", file.display());
        return None;
    }
    let snapshot = WindowSnapshot::load(file);
    if snapshot.is_none() {
        log::warn!("cannot reopen {}", file.display());
    }
    remove(file);
    snapshot
}

/// Takes the place of this process in the session folder `dir` and reopens `file`, a
/// window handed over by [`start`] (`--restore-session`): renamed to the file of this
/// instance, without looking for live instances nor sorting snapshots. `None`, a fresh
/// window, when `file` is missing, unreadable or not a `pending-<n>.json` of `dir`.
///
/// Holds [`RESTORE_LOCK`] meanwhile, as [`start`] does.
pub fn adopt(dir: &Path, file: &Path) -> io::Result<(Instance, Option<WindowSnapshot>)> {
    fs::create_dir_all(dir)?;
    let _restoring = lock(&dir.join(RESTORE_LOCK))?;
    let instance = Instance::claim(dir)?;
    if !is_pending(dir, file) {
        log::warn!("{} is not a window to reopen", file.display());
        return Ok((instance, None));
    }
    let restored = match fs::rename(file, instance.file()) {
        Ok(()) => WindowSnapshot::load(instance.file()),
        Err(error) => {
            log::warn!("cannot reopen {}: {error}", file.display());
            None
        }
    };
    Ok((instance, restored))
}

/// Whether `file` is a `pending-<n>.json` of `dir`: [`adopt`] never takes another file.
fn is_pending(dir: &Path, file: &Path) -> bool {
    file.parent() == Some(dir)
        && file
            .extension()
            .is_some_and(|extension| extension == "json")
        && file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(PENDING_PREFIX))
}

/// The directory a restored shell starts in: `path` when it still exists, else its
/// nearest parent that does, else `home`.
pub fn nearest_existing_dir(path: &Path, home: Option<PathBuf>) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| !dir.as_os_str().is_empty() && dir.is_dir())
        .map(Path::to_path_buf)
        .or(home)
}

/// Where a restored window is put: at its saved place, only when the screen it was on
/// is among `monitors` (the names of the screens plugged in). Elsewhere, or without a
/// saved place (Wayland), the window manager places it.
pub fn restored_position<'a>(
    placement: Option<&Placement>,
    mut monitors: impl Iterator<Item = &'a str>,
) -> Option<(i32, i32)> {
    let placement = placement?;
    let monitor = placement.monitor.as_deref()?;
    monitors
        .any(|name| name == monitor)
        .then_some((placement.x, placement.y))
}

/// Removes `file`, logging a failure.
fn remove(file: &Path) {
    if let Err(error) = fs::remove_file(file)
        && error.kind() != io::ErrorKind::NotFound
    {
        log::warn!("cannot remove {}: {error}", file.display());
    }
}

/// `sessions` in the state directory ([`config::state_dir`]).
pub fn sessions_dir() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(SESSIONS_DIR))
}

/// Whether a launch takes part in the session (saves its window): a window, ordinary or
/// the quick terminal, that neither runs a program (`-e`), nor is sized in cells
/// (`--columns`, `--lines`), nor was started with `--no-restore`. Every value of
/// `window.startup` saves; only `session` restores.
pub fn participates(program: bool, sized_by_grid: bool, no_restore: bool) -> bool {
    !program && !sized_by_grid && !no_restore
}

/// Whether the instance whose lock file is `lock` is alive: its lock is held by an
/// open file. A missing lock file is a dead instance.
pub fn is_alive(lock: &Path) -> bool {
    if !lock.exists() {
        return false;
    }
    match crate::quick_terminal::control::try_lock(lock) {
        Ok(Some(_released_on_drop)) => false,
        Ok(None) => true,
        Err(error) => {
            log::warn!("cannot check {}: {error}", lock.display());
            false
        }
    }
}

/// Seconds since the Unix epoch of `time`, 0 before it.
pub fn unix_seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// This process in the session folder: its name, and its lock, held as long as the
/// value lives.
#[derive(Debug)]
pub struct Instance {
    /// `<sessions>/<pid>-<start in ns>.json`.
    file: PathBuf,
    _lock: File,
}

impl Instance {
    /// Creates the folder `dir` when missing and takes the lock of a new instance in it,
    /// named after the process id and the current time, so that a reused pid never
    /// takes the name of a dead instance.
    pub fn claim(dir: &Path) -> io::Result<Instance> {
        fs::create_dir_all(dir)?;
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let name = format!("{}-{started}", std::process::id());
        let lock = crate::quick_terminal::control::try_lock(&dir.join(format!("{name}.lock")))?
            .ok_or_else(|| io::Error::new(io::ErrorKind::WouldBlock, "instance lock is held"))?;
        Ok(Instance {
            file: dir.join(format!("{name}.json")),
            _lock: lock,
        })
    }

    /// The session file of this instance.
    pub fn file(&self) -> &Path {
        &self.file
    }
}

/// Saves the snapshot of a window while it runs: at most every
/// [`SESSION_SAVE_INTERVAL`], only when it changed, and touches the file at least every
/// [`HEARTBEAT`] otherwise.
#[derive(Debug)]
pub struct SessionSaver {
    instance: Instance,
    /// JSON last written, compared with the next snapshot.
    written: Option<String>,
    /// When the window is next checked for changes.
    next_check: Instant,
    /// When the file was last written or touched.
    touched: Instant,
}

impl SessionSaver {
    /// A saver for `instance`, whose first check is due at `now`.
    pub fn new(instance: Instance, now: Instant) -> Self {
        Self {
            instance,
            written: None,
            next_check: now,
            touched: now,
        }
    }

    /// The session file written.
    pub fn file(&self) -> &Path {
        self.instance.file()
    }

    /// Checks the window when due: writes `snapshot()` when it changed since the last
    /// write, else touches the file once [`HEARTBEAT`] passed. Returns when to call
    /// again.
    pub fn tick(&mut self, now: Instant, snapshot: impl FnOnce() -> WindowSnapshot) -> Instant {
        if now < self.next_check {
            return self.next_check;
        }
        self.next_check = now + SESSION_SAVE_INTERVAL;
        match serde_json::to_string_pretty(&snapshot()) {
            Ok(json) if self.written.as_ref() != Some(&json) => {
                self.write(json);
                self.touched = now;
            }
            Ok(_) if now.saturating_duration_since(self.touched) >= HEARTBEAT => {
                if let Err(error) = touch(self.file()) {
                    log::warn!("cannot touch {}: {error}", self.file().display());
                }
                self.touched = now;
            }
            Ok(_) => {}
            Err(error) => log::warn!("cannot serialize the session: {error}"),
        }
        self.next_check
    }

    /// Writes the final `snapshot`, at the clean exit.
    pub fn finish(&mut self, snapshot: &WindowSnapshot) {
        self.save(snapshot);
    }

    /// Removes the session file: another process reopens the window, which a launch must
    /// not reopen too.
    pub fn discard(self) {
        remove(self.file());
    }

    /// Writes `snapshot` now, without waiting for the next check: the quick terminal
    /// starting over with a fresh tab.
    pub fn save(&mut self, snapshot: &WindowSnapshot) {
        match serde_json::to_string_pretty(snapshot) {
            Ok(json) => self.write(json),
            Err(error) => log::warn!("cannot serialize the session: {error}"),
        }
    }

    fn write(&mut self, json: String) {
        match atomic_file::write_atomic(self.instance.file(), &json) {
            Ok(()) => self.written = Some(json),
            Err(error) => log::warn!("cannot write {}: {error}", self.file().display()),
        }
    }
}

/// Sets the modification date of `file` to now, without changing its contents.
fn touch(file: &Path) -> io::Result<()> {
    File::options()
        .write(true)
        .open(file)?
        .set_modified(SystemTime::now())
}

#[cfg(test)]
mod tests;
