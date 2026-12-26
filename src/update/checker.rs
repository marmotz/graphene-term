//! Background update check: the `update-check` thread wakes up when a check is due,
//! refreshes the shared state file, and reports the release to show to the UI thread.
//! The loop body is the pure [`tick`] function; the thread itself is a thin loop around it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use semver::Version;

use super::state::{self, State};
use super::{Channel, Release};
use crate::config::UpdatesConfig;

/// Delay before retrying after a failed check, capped by the interval.
const RETRY_DELAY: Duration = Duration::from_secs(3_600);

/// What one wake-up of the thread decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tick {
    /// The state was refreshed by a successful check and must be saved.
    pub state_changed: bool,
    /// Release to show, `None` when nothing is newer (or it is ignored).
    pub notice: Option<Release>,
    /// Unix time of the next wake-up.
    pub wake_at: u64,
}

/// One wake-up at `now`: checks GitHub with `fetch` when the last check is older than
/// `interval`, otherwise reuses `latest` from `state` (the cache lasts one interval and
/// is shared by every window). A last check dated in the future (a wrong system clock)
/// is caught up at once, as never checked, its cached release dropped. A failed check is
/// retried after [`RETRY_DELAY`].
pub fn tick(
    state: &mut State,
    now: u64,
    interval: Duration,
    current: &Version,
    fetch: impl FnOnce() -> anyhow::Result<Option<Release>>,
) -> Tick {
    // A check recorded in the future comes from a wrong system clock: no clock ever
    // catches up with it, so it counts as never checked and its release is dropped.
    if state.last_check > now {
        state.last_check = 0;
        state.latest = None;
    }
    let state_changed =
        now >= super::due(state.last_check, interval) && super::refresh(state, now, fetch);
    let due = super::due(state.last_check, interval);
    let wake_at = if due > now {
        due
    } else {
        now.saturating_add(RETRY_DELAY.min(interval).as_secs())
    };
    Tick {
        state_changed,
        notice: super::notice(current, state.latest.as_ref(), state.ignored.as_deref()),
        wake_at,
    }
}

/// Messages sent to the thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// New `[updates]` settings (config hot reload).
    Settings(UpdatesConfig),
    /// The user ignored this release tag: record it, then re-evaluate the notice.
    Ignore(String),
}

/// Owns the `update-check` thread: starts it when `check` is on, ends it when it is off.
pub struct Checker {
    sender: Option<Sender<Command>>,
    notify: Notify,
}

type Notify = std::sync::Arc<dyn Fn(Option<Release>) + Send + Sync>;

impl Checker {
    /// `notify` receives the release to show each time it changes, from the thread.
    pub fn new(notify: impl Fn(Option<Release>) + Send + Sync + 'static) -> Self {
        Self {
            sender: None,
            notify: std::sync::Arc::new(notify),
        }
    }

    /// Applies `[updates]` settings: `check = false` ends the thread and clears the
    /// notice, `true` starts it (again) or forwards the new interval to it.
    pub fn apply(&mut self, settings: &UpdatesConfig) {
        if !settings.check {
            if self.sender.take().is_some() {
                (self.notify)(None);
            }
            return;
        }
        if let Some(sender) = &self.sender
            && sender.send(Command::Settings(settings.clone())).is_ok()
        {
            return;
        }
        self.sender = spawn(settings.clone(), self.notify.clone());
    }

    /// Records `tag` as ignored in the state file. The running thread writes it and
    /// re-evaluates its notice; without a thread, the file is written directly.
    pub fn ignore(&self, tag: &str) {
        if let Some(sender) = &self.sender
            && sender.send(Command::Ignore(tag.to_owned())).is_ok()
        {
            return;
        }
        if let Some(path) = state::path() {
            write_ignored(&path, tag);
        }
    }
}

fn write_ignored(path: &Path, tag: &str) {
    if let Err(error) = state::ignore(path, tag) {
        log::warn!("cannot write {}: {error}", path.display());
    }
}

/// Starts the thread. `None` (logged) when the thread cannot be created.
fn spawn(settings: UpdatesConfig, notify: Notify) -> Option<Sender<Command>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("update-check".to_owned())
        .spawn(move || run(settings, &receiver, &*notify))
        .map_err(|error| log::warn!("cannot start the update check thread: {error}"))
        .ok()?;
    Some(sender)
}

fn run(
    mut settings: UpdatesConfig,
    receiver: &mpsc::Receiver<Command>,
    notify: &dyn Fn(Option<Release>),
) {
    let channel = Channel::current();
    let current = super::current_version();
    let path: Option<PathBuf> = state::path();
    let mut shown: Option<Option<Release>> = None;
    loop {
        // Reloaded on each wake-up: other instances share the file.
        let mut state = path.as_deref().map(State::load).unwrap_or_default();
        let interval = super::interval(settings.interval, channel);
        let tick = tick(&mut state, unix_now(), interval, &current, || {
            super::fetch_latest(channel)
        });
        if tick.state_changed
            && let Some(path) = &path
            && let Err(error) = state.save(path)
        {
            log::warn!("cannot write {}: {error}", path.display());
        }
        if shown.as_ref() != Some(&tick.notice) {
            notify(tick.notice.clone());
            shown = Some(tick.notice);
        }
        let wait = Duration::from_secs(tick.wake_at.saturating_sub(unix_now()));
        match receiver.recv_timeout(wait) {
            Ok(Command::Settings(new)) if new.check => settings = new,
            Ok(Command::Ignore(tag)) => {
                if let Some(path) = &path {
                    write_ignored(path, &tag);
                }
            }
            Ok(Command::Settings(_)) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests;
