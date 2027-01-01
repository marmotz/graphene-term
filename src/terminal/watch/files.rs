//! The `watch-files` thread of a watch: reports the changes of the files of a directory,
//! without `.git` and the ones its `.gitignore` files or the patterns of the user ignore.
//!
//! On Linux each directory which is not ignored has its own watch, so that `target/` or
//! `node_modules/` cost none. macOS watches the tree at once and filters the events.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use notify::event::{AccessKind, AccessMode, CreateKind, Event, EventKind, RemoveKind};
use notify::{ErrorKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::End;
use crate::config::watcher::Debounce;

/// Quiet time after the last change before it is reported.
pub const DEBOUNCE: Duration = Duration::from_millis(200);

const GITIGNORE: &str = ".gitignore";

/// What the thread tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// The files are watched.
    Ready,
    /// Files changed.
    Changed,
    /// The thread stopped: nothing is watched anymore.
    Failed(End),
}

enum Message {
    Notified(notify::Result<Event>),
    Stop,
}

/// A running watch of files, stopped when dropped.
pub struct FileWatcher {
    sender: Sender<Message>,
}

impl Drop for FileWatcher {
    fn drop(&mut self) {
        // The thread may have stopped by itself.
        if self.sender.send(Message::Stop).is_err() {
            log::debug!("the file watch had already stopped");
        }
    }
}

/// Watches the files of `root`, ignoring those of `patterns` (`.gitignore` syntax) too.
/// `on_signal` is called on the thread.
pub fn spawn(
    root: PathBuf,
    patterns: Vec<String>,
    on_signal: impl Fn(Signal) + Send + 'static,
) -> std::io::Result<FileWatcher> {
    let (sender, receiver) = mpsc::channel();
    let events = sender.clone();
    std::thread::Builder::new()
        .name("watch-files".into())
        .spawn(move || {
            if let Err(end) = watch(&root, &patterns, events, &receiver, &on_signal) {
                log::warn!("no longer watching {}: {end:?}", root.display());
                on_signal(Signal::Failed(end));
            }
        })?;
    Ok(FileWatcher { sender })
}

/// Runs the watch until it is stopped.
fn watch(
    root: &Path,
    patterns: &[String],
    events: Sender<Message>,
    receiver: &Receiver<Message>,
    on_signal: &impl Fn(Signal),
) -> Result<(), End> {
    // FSEvents reports resolved paths.
    let root = root.canonicalize().map_err(|_| End::DirectoryGone)?;
    let mut ignores = Ignores::new(&root, patterns);
    let mut watcher = notify::recommended_watcher(move |event| {
        // The receiver is gone once the thread stops.
        if events.send(Message::Notified(event)).is_err() {
            log::debug!("a file event came after the end of its watch");
        }
    })
    .map_err(end_of)?;
    // macOS watches a tree at once.
    let recursive = cfg!(target_os = "macos");
    if recursive {
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(end_of)?;
    } else {
        watch_tree(&mut watcher, &mut ignores, &root)?;
    }
    on_signal(Signal::Ready);
    let mut debounce = Debounce::new(DEBOUNCE);
    loop {
        let received = match debounce.wait(Instant::now()) {
            Some(timeout) => receiver.recv_timeout(timeout),
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(Message::Notified(Ok(event))) => {
                // Events were lost: something changed.
                if event.need_rescan() {
                    debounce.touch(Instant::now());
                }
                if changes(event.kind) {
                    let folder = matches!(
                        event.kind,
                        EventKind::Create(CreateKind::Folder)
                            | EventKind::Remove(RemoveKind::Folder)
                    );
                    for path in &event.paths {
                        let is_dir = folder || path.is_dir();
                        if ignores.ignored(path, is_dir) {
                            continue;
                        }
                        debounce.touch(Instant::now());
                        let rules = path.file_name().is_some_and(|name| name == GITIGNORE);
                        if rules {
                            ignores.reload();
                        }
                        if !recursive && (rules || path.is_dir()) {
                            let tree = if rules { &root } else { path };
                            watch_tree(&mut watcher, &mut ignores, tree)?;
                        }
                    }
                }
            }
            Ok(Message::Notified(Err(error))) => {
                if matches!(error.kind, ErrorKind::MaxFilesWatch) {
                    return Err(End::Limit);
                }
                log::warn!("file watch: {error}");
            }
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !root.is_dir() {
            return Err(End::DirectoryGone);
        }
        if debounce.fire(Instant::now()) {
            on_signal(Signal::Changed);
        }
    }
}

fn end_of(error: notify::Error) -> End {
    match error.kind {
        ErrorKind::MaxFilesWatch => End::Limit,
        _ => End::Failed(error.to_string()),
    }
}

/// Whether `kind` says a file changed. Reading does not: a run reading the files would
/// otherwise start the next one.
fn changes(kind: EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_)
            | EventKind::Modify(_)
            | EventKind::Remove(_)
            | EventKind::Access(AccessKind::Close(AccessMode::Write))
    )
}

/// Watches `dir` and the directories under it which are not ignored.
fn watch_tree(
    watcher: &mut RecommendedWatcher,
    ignores: &mut Ignores,
    dir: &Path,
) -> Result<(), End> {
    for dir in ignores.directories(dir) {
        if let Err(error) = watcher.watch(&dir, RecursiveMode::NonRecursive) {
            if matches!(error.kind, ErrorKind::MaxFilesWatch) {
                return Err(End::Limit);
            }
            // Removed meanwhile, or not readable.
            log::debug!("cannot watch {}: {error}", dir.display());
        }
    }
    Ok(())
}

/// The error of the first pattern of `patterns` which is not one of `.gitignore`.
pub fn check_patterns(patterns: &[String]) -> Result<(), String> {
    let mut builder = GitignoreBuilder::new("/");
    for pattern in patterns {
        builder
            .add_line(None, pattern)
            .map_err(|_| pattern.clone())?;
    }
    builder.build().map(drop).map_err(|error| error.to_string())
}

/// The files of a watched directory which are ignored.
#[derive(Debug)]
struct Ignores {
    root: PathBuf,
    /// The root of the git repository holding [`Self::root`], else the root itself: the
    /// `.gitignore` files from there down apply.
    base: PathBuf,
    /// The patterns of the user, relative to the root.
    extra: Gitignore,
    /// The rules of the `.gitignore` of each directory read so far.
    rules: HashMap<PathBuf, Gitignore>,
}

impl Ignores {
    fn new(root: &Path, patterns: &[String]) -> Self {
        let mut builder = GitignoreBuilder::new(root);
        for pattern in patterns {
            if let Err(error) = builder.add_line(None, pattern) {
                log::warn!("pattern {pattern} not applied: {error}");
            }
        }
        let extra = builder.build().unwrap_or_else(|error| {
            log::warn!("the ignored patterns are not applied: {error}");
            Gitignore::empty()
        });
        let base = root
            .ancestors()
            .find(|dir| dir.join(".git").exists())
            .unwrap_or(root);
        Self {
            root: root.to_path_buf(),
            base: base.to_path_buf(),
            extra,
            rules: HashMap::new(),
        }
    }

    /// Forgets the `.gitignore` files read: one of them changed.
    fn reload(&mut self) {
        self.rules.clear();
    }

    /// Whether `path`, under the root, is ignored, itself or by one of its directories.
    fn ignored(&mut self, path: &Path, is_dir: bool) -> bool {
        let Ok(relative) = path.strip_prefix(&self.root) else {
            return false;
        };
        let mut current = self.root.clone();
        let mut parts = relative.components().peekable();
        while let Some(part) = parts.next() {
            if part == Component::Normal(".git".as_ref()) {
                return true;
            }
            current.push(part);
            if self.matched(&current, is_dir || parts.peek().is_some()) {
                return true;
            }
        }
        false
    }

    /// Whether a rule ignores `path` itself: the patterns of the user first, then the
    /// `.gitignore` files from the nearest one.
    fn matched(&mut self, path: &Path, is_dir: bool) -> bool {
        match self.extra.matched(path, is_dir) {
            Match::Ignore(_) => return true,
            Match::Whitelist(_) => return false,
            Match::None => {}
        }
        for dir in path.ancestors().skip(1) {
            if !dir.starts_with(&self.base) {
                break;
            }
            let rules = self.rules.entry(dir.to_path_buf()).or_insert_with(|| {
                let file = dir.join(GITIGNORE);
                if !file.is_file() {
                    return Gitignore::empty();
                }
                let (rules, error) = Gitignore::new(&file);
                if let Some(error) = error {
                    log::warn!("{}: {error}", file.display());
                }
                rules
            });
            match rules.matched(path, is_dir) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => {}
            }
        }
        false
    }

    /// `dir` and the directories under it which are not ignored. Links are not followed.
    fn directories(&mut self, dir: &Path) -> Vec<PathBuf> {
        if self.ignored(dir, true) {
            return Vec::new();
        }
        let mut found = vec![dir.to_path_buf()];
        let mut next = 0;
        while next < found.len() {
            match std::fs::read_dir(&found[next]) {
                Ok(entries) => {
                    for entry in entries.filter_map(Result::ok) {
                        let path = entry.path();
                        if entry.file_type().is_ok_and(|kind| kind.is_dir())
                            && !self.ignored(&path, true)
                        {
                            found.push(path);
                        }
                    }
                }
                Err(error) => log::debug!("cannot read {}: {error}", found[next].display()),
            }
            next += 1;
        }
        found
    }
}

#[cfg(test)]
mod tests;
