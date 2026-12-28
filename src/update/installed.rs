//! The installed executable of Graphene: its path and its file, remembered at startup.
//! On Linux, once an update replaced the file, `current_exe()` names the old one
//! (` (deleted)`), which cannot be launched any more. [`Monitor`] tells when the file
//! was replaced by a newer version. No network access: it does not depend on
//! `updates.check`.

use std::ffi::OsString;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use semver::Version;

/// Time between two looks at the file of the executable.
const CHECK_INTERVAL: Duration = Duration::from_secs(60);

/// How long [`Monitor::newer_now`] waits for the version of a file just replaced: one
/// `--version`, which an AppImage mounts itself for.
const READ_WAIT: Duration = Duration::from_secs(1);

static EXECUTABLE: OnceLock<Executable> = OnceLock::new();

/// The executable as it was when the process started.
struct Executable {
    path: PathBuf,
    /// `None` when the file could not be read.
    identity: Option<Identity>,
}

/// What tells a file from the one that replaces it at the same path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    dev: u64,
    ino: u64,
    size: u64,
    /// Seconds and nanoseconds.
    modified: (i64, i64),
}

impl Identity {
    fn of(path: &Path) -> io::Result<Self> {
        let metadata = std::fs::metadata(path)?;
        Ok(Self {
            dev: metadata.dev(),
            ino: metadata.ino(),
            size: metadata.size(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
        })
    }
}

/// The path to launch Graphene again, the same for the whole life of the process: it
/// runs the new version once an update replaced the file.
pub fn executable() -> io::Result<&'static Path> {
    remembered().map(|executable| executable.path.as_path())
}

fn remembered() -> io::Result<&'static Executable> {
    if let Some(executable) = EXECUTABLE.get() {
        return Ok(executable);
    }
    let path = executable_from(
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
        std::env::current_exe(),
    )?;
    let identity = Identity::of(&path)
        .inspect_err(|error| log::debug!("cannot read {}: {error}", path.display()))
        .ok();
    Ok(EXECUTABLE.get_or_init(|| Executable { path, identity }))
}

/// Remembers the executable while its file is still the one this process runs. To call
/// before anything else in a process that stays.
pub fn remember() {
    if let Err(error) = executable() {
        log::warn!("no path to this binary: {error}");
    }
}

/// The stable path of the running executable: the `.AppImage` file when running from
/// one (`current` is then in its temporary mount point, `appdir`), else `current`. The
/// programs run from an AppImage inherit both variables: they only count for an
/// executable inside the mount point.
fn executable_from(
    appimage: Option<OsString>,
    appdir: Option<OsString>,
    current: io::Result<PathBuf>,
) -> io::Result<PathBuf> {
    let current = current?;
    let mounted = appdir
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        // `current_exe()` has no symbolic link left.
        .map(|dir| dir.canonicalize().unwrap_or(dir))
        .is_some_and(|dir| current.starts_with(dir));
    Ok(appimage
        .map(PathBuf::from)
        .filter(|path| mounted && path.is_file())
        .unwrap_or(current))
}

/// Runs `<path> --version` and reads its answer.
fn read_version(path: &Path) -> io::Result<Version> {
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!("it stopped ({})", output.status)));
    }
    parse_version(&output.stdout)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "its version is unreadable"))
}

/// The version in `graphene <version>`, the output of `--version`.
fn parse_version(output: &[u8]) -> Option<Version> {
    let version = std::str::from_utf8(output)
        .ok()?
        .strip_prefix("graphene ")?;
    Version::parse(version.trim_end()).ok()
}

type Read = dyn Fn(&Path) -> io::Result<Version> + Send + Sync;
type Notify = dyn Fn(Option<Version>) + Send + Sync;

/// Watches the file of the executable from the UI thread, and reads the version of a
/// file that replaced it in an `installed-version` thread.
pub struct Monitor {
    path: PathBuf,
    /// Version of this process.
    current: Version,
    seen: Arc<Mutex<Seen>>,
    /// Notified when `Seen::reading` ends.
    read_done: Arc<Condvar>,
    next: Instant,
    read: Arc<Read>,
    notify: Arc<Notify>,
}

struct Seen {
    /// The last file whose version is known, at first the one this process runs.
    identity: Option<Identity>,
    /// Whether a thread reads the version of a newer file.
    reading: bool,
    /// Whether the last version read is newer than this process.
    newer: bool,
}

impl Monitor {
    /// Watches the executable of this process from `now` on. `notify` receives, from a
    /// thread, the version of each file that replaces it when it is newer than this
    /// process, else `None`. `None` without a path to the executable.
    pub fn new(
        now: Instant,
        notify: impl Fn(Option<Version>) + Send + Sync + 'static,
    ) -> Option<Self> {
        // `remember` logged the error.
        let executable = remembered().ok()?;
        Some(Self::watching(
            executable.path.clone(),
            executable.identity,
            super::current_version(),
            now,
            Arc::new(read_version),
            Arc::new(notify),
        ))
    }

    fn watching(
        path: PathBuf,
        identity: Option<Identity>,
        current: Version,
        now: Instant,
        read: Arc<Read>,
        notify: Arc<Notify>,
    ) -> Self {
        Self {
            path,
            current,
            seen: Arc::new(Mutex::new(Seen {
                identity,
                reading: false,
                newer: false,
            })),
            read_done: Arc::new(Condvar::new()),
            next: now + CHECK_INTERVAL,
            read,
            notify,
        }
    }

    /// Looks at the file when it is time to; returns when to call it again.
    pub fn tick(&mut self, now: Instant) -> Instant {
        if now >= self.next {
            self.check(now);
        }
        self.next
    }

    /// Looks at the file now. A version that cannot be read (the file is being written)
    /// is read again at the next check.
    pub fn check(&mut self, now: Instant) {
        self.next = now + CHECK_INTERVAL;
        let identity = match Identity::of(&self.path) {
            Ok(identity) => identity,
            Err(error) => {
                log::debug!("cannot read {}: {error}", self.path.display());
                return;
            }
        };
        {
            let mut seen = lock(&self.seen);
            if seen.reading || seen.identity == Some(identity) {
                return;
            }
            seen.reading = true;
        }
        let path = self.path.clone();
        let current = self.current.clone();
        let seen = self.seen.clone();
        let read_done = self.read_done.clone();
        let read = self.read.clone();
        let notify = self.notify.clone();
        let spawned = std::thread::Builder::new()
            .name("installed-version".to_owned())
            .spawn(move || {
                let version = read(&path);
                {
                    let mut seen = lock(&seen);
                    seen.reading = false;
                    if let Ok(version) = &version {
                        seen.identity = Some(identity);
                        seen.newer = *version > current;
                    }
                }
                read_done.notify_all();
                match version {
                    Ok(version) => notify((version > current).then_some(version)),
                    Err(error) => {
                        log::debug!("cannot read the version of {}: {error}", path.display());
                    }
                }
            });
        if let Err(error) = spawned {
            lock(&self.seen).reading = false;
            log::debug!("cannot start the thread reading the installed version: {error}");
        }
    }

    /// Looks at the file now, and tells whether a newer version is installed. It only
    /// waits for the version of a file not read yet, for [`READ_WAIT`] at most.
    pub fn newer_now(&mut self, now: Instant) -> bool {
        self.newer_within(now, READ_WAIT)
    }

    fn newer_within(&mut self, now: Instant, wait: Duration) -> bool {
        self.check(now);
        let (seen, _) = self
            .read_done
            .wait_timeout_while(lock(&self.seen), wait, |seen| seen.reading)
            .unwrap_or_else(PoisonError::into_inner);
        seen.newer
    }
}

fn lock(seen: &Mutex<Seen>) -> MutexGuard<'_, Seen> {
    seen.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
