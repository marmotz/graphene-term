//! The file paths under the pointer: what to look up for a cell, and the `path-lookup`
//! thread that checks on disk which candidate is a file and chooses the application
//! that opens one. Nothing here touches the disk on the UI thread, so that a stalled
//! network mount only freezes that thread.

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use alacritty_terminal::index::{Line, Point};
use alacritty_terminal::term::Term;
use percent_encoding::percent_decode_str;
use winit::event_loop::EventLoopProxy;

use super::UserEvent;
use super::links::Link;
use super::paths::{self, PathCandidate};
use crate::config::OpenRule;
use crate::platform::editor::{self, FileTarget, Plan, Variables};
use crate::platform::opener;
use crate::terminal::PaneId;
use crate::timeline::view::{self, RowSource};
use crate::timeline::{ShellEnv, Timeline};

/// What is looked up for the word under the pointer. Two equal keys give the same
/// answer, so the answer of a key that is no longer the hovered one is dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathKey {
    pub pane: PaneId,
    pub source: RowSource,
    pub candidates: Vec<PathCandidate>,
    /// Where a relative path is looked for, in order.
    pub directories: Vec<PathBuf>,
}

/// The first candidate of a key that is a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundPath {
    /// Cells of the path and its position.
    pub range: RangeInclusive<Point>,
    /// Absolute path of the file.
    pub path: PathBuf,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// What a click opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    File {
        path: PathBuf,
        line: Option<u32>,
        column: Option<u32>,
    },
    /// A `file:` link.
    Uri(String),
}

/// A click to turn into a plan.
#[derive(Debug, Clone)]
pub struct OpenRequest {
    /// Pane clicked, next to which an editor opens.
    pub pane: PaneId,
    pub target: OpenTarget,
    pub rules: Vec<OpenRule>,
    pub variables: ShellEnv,
    /// The editor starts in the first of these that exists.
    pub directories: Vec<PathBuf>,
}

/// One entry in the hint mode, whose words are looked up together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchKey {
    pub pane: PaneId,
    /// Number of the entry: the answer of an earlier one is dropped.
    pub entry: u64,
}

/// A word on screen that may be a path: its candidates, and where to look for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathWord {
    pub source: RowSource,
    pub candidates: Vec<PathCandidate>,
    pub directories: Vec<PathBuf>,
}

enum Request {
    Find(PathKey),
    Batch(BatchKey, Vec<PathWord>),
    Open(OpenRequest),
}

/// The candidates and directories of the cell at `point` of the grid shown by `source`;
/// `None` where no path is detected (see [`directories_for`]) or with no candidate.
pub fn request<L>(
    live: &Term<L>,
    timeline: &Timeline,
    source: RowSource,
    point: Point,
    foreground: impl FnOnce() -> Option<String>,
    current_dir: impl FnOnce() -> Option<PathBuf>,
) -> Option<(Vec<PathCandidate>, Vec<PathBuf>)> {
    let candidates = match source {
        RowSource::Live => paths::candidates_at(live, point),
        source => paths::candidates_at(view::frozen_term(timeline, source)?, point),
    };
    if candidates.is_empty() {
        return None;
    }
    let directories = directories_for(timeline, source, foreground, current_dir)?;
    Some((candidates, directories))
}

/// The words that may be paths on the lines `first..=last` of the grid shown by `source`;
/// none where no path is detected.
pub fn words<L>(
    live: &Term<L>,
    timeline: &Timeline,
    source: RowSource,
    (first, last): (Line, Line),
    foreground: impl FnOnce() -> Option<String>,
    current_dir: impl FnOnce() -> Option<PathBuf>,
) -> Vec<PathWord> {
    let found = match source {
        RowSource::Live => paths::candidates_in(live, first, last),
        source => view::frozen_term(timeline, source)
            .map_or_else(Vec::new, |term| paths::candidates_in(term, first, last)),
    };
    if found.is_empty() {
        return Vec::new();
    }
    let Some(directories) = directories_for(timeline, source, foreground, current_dir) else {
        return Vec::new();
    };
    found
        .into_iter()
        .map(|candidates| PathWord {
            source,
            candidates,
            directories: directories.clone(),
        })
        .collect()
}

/// Where the relative paths shown by `source` are looked for; `None` where no path is
/// detected: headers and fold summaries, the prompt being edited and remote output
/// (see [`is_remote`]).
/// `foreground` and `current_dir` are only read when the shell integration says nothing.
fn directories_for(
    timeline: &Timeline,
    source: RowSource,
    foreground: impl FnOnce() -> Option<String>,
    current_dir: impl FnOnce() -> Option<PathBuf>,
) -> Option<Vec<PathBuf>> {
    if matches!(source, RowSource::Live) && timeline.current().editing {
        return None;
    }
    if is_remote(timeline, source, foreground) {
        return None;
    }
    let directories = match source {
        RowSource::Output(id) | RowSource::Structured(id) | RowSource::Filtered(id)
            if id != timeline.current().id =>
        {
            let block = timeline.block(id)?;
            [&block.directory, &block.end_directory]
        }
        _ => {
            let current = timeline.current();
            [&current.directory, &current.end_directory]
        }
    };
    let mut known: Vec<PathBuf> = directories.into_iter().flatten().cloned().collect();
    known.dedup();
    if known.is_empty() {
        known.extend(current_dir());
    }
    Some(known)
}

/// Whether what `source` shows may come from another machine: remote sessions and the
/// blocks where `ssh` ran. Also true where there is nothing to tell it from: headers,
/// fold summaries and blocks that are gone.
/// `foreground` is only read when the shell integration says nothing.
fn is_remote(
    timeline: &Timeline,
    source: RowSource,
    foreground: impl FnOnce() -> Option<String>,
) -> bool {
    let (command, host, remote_output) = match source {
        RowSource::Output(id) | RowSource::Structured(id) | RowSource::Filtered(id)
            if id != timeline.current().id =>
        {
            let Some(block) = timeline.block(id) else {
                return true;
            };
            (block.command.as_str(), &block.host, block.remote_output)
        }
        // The running command, on the live grid, in its view or filtered: the blocks
        // already finished were matched above.
        RowSource::Live | RowSource::Structured(_) | RowSource::Filtered(_) => {
            let current = timeline.current();
            (
                current.command.as_str(),
                &current.host,
                current.remote_output,
            )
        }
        RowSource::Output(id) => {
            let Some(block) = timeline.block(id) else {
                return true;
            };
            (block.command.as_str(), &block.host, block.remote_output)
        }
        RowSource::Bar(_)
        | RowSource::Header(_)
        | RowSource::Summary(_)
        | RowSource::Explanation(_) => return true,
    };
    if host.is_some() || remote_output {
        return true;
    }
    if command.is_empty() {
        foreground().is_some_and(|program| paths::is_remote_program(&program))
    } else {
        paths::runs_remote_session(command)
    }
}

/// Whether `link`, shown by `source`, is a `file:` link of remote output: it would open
/// a file of this machine chosen by another one, so it is not a link there.
pub fn blocks_link(
    timeline: &Timeline,
    source: RowSource,
    link: &Link,
    foreground: impl FnOnce() -> Option<String>,
) -> bool {
    let is_file = |uri: &str| {
        uri.get(..5)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"))
    };
    link.uri().is_some_and(is_file) && is_remote(timeline, source, foreground)
}

/// The first file among the candidates of `key`, each tried in every directory; `~/` is
/// expanded with `home`. Symbolic links are followed.
pub fn find(key: &PathKey, home: Option<&Path>) -> Option<FoundPath> {
    first_file(&key.candidates, &key.directories, home)
}

/// The first existing file of each word of a batch, with the grid it is in.
pub fn find_all(words: &[PathWord], home: Option<&Path>) -> Vec<(RowSource, FoundPath)> {
    words
        .iter()
        .filter_map(|word| {
            let found = first_file(&word.candidates, &word.directories, home)?;
            Some((word.source, found))
        })
        .collect()
}

fn first_file(
    candidates: &[PathCandidate],
    directories: &[PathBuf],
    home: Option<&Path>,
) -> Option<FoundPath> {
    let is_file = |path: &Path| path.metadata().is_ok_and(|metadata| metadata.is_file());
    candidates.iter().find_map(|candidate| {
        let expanded = match (candidate.path.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(&candidate.path),
        };
        let path = if expanded.is_absolute() {
            Some(expanded).filter(|path| is_file(path))
        } else {
            directories
                .iter()
                .map(|directory| directory.join(&expanded))
                .find(|path| is_file(path))
        }?;
        Some(FoundPath {
            range: candidate.range.clone(),
            path,
            line: candidate.line,
            column: candidate.column,
        })
    })
}

/// The absolute path of a `file:` URI, percent-decoded; its host is not checked here
/// (see [`super::links::may_open`]).
pub fn file_of_uri(uri: &str) -> Option<PathBuf> {
    let scheme = uri.get(..5).filter(|s| s.eq_ignore_ascii_case("file:"))?;
    let rest = &uri[scheme.len()..];
    let path = match rest.strip_prefix("//") {
        Some(authority) => &authority[authority.find('/')?..],
        None => rest,
    };
    let decoded: Vec<u8> = percent_decode_str(path).collect();
    Some(PathBuf::from(OsString::from_vec(decoded))).filter(|path| path.is_absolute())
}

/// How `request` is opened; `None` for a `file:` URI that names no file, such as a
/// folder, which the desktop opens as before.
pub fn plan_of(request: &OpenRequest) -> Option<Plan> {
    let (path, line, column) = match &request.target {
        OpenTarget::File { path, line, column } => (path.clone(), *line, *column),
        OpenTarget::Uri(uri) => (file_of_uri(uri).filter(|path| path.is_file())?, None, None),
    };
    let directory = request.directories.iter().find(|path| path.is_dir());
    Some(editor::plan(
        &request.rules,
        FileTarget {
            file: &path,
            line,
            column,
            directory: directory.map(PathBuf::as_path),
        },
        Variables {
            path: request.variables.path.as_deref(),
            visual: request.variables.visual.as_deref(),
            editor: request.variables.editor.as_deref(),
        },
    ))
}

/// The requests waiting, blocking for the first one: every click, the last lookup under
/// the pointer, which has left the others, and the last batch of the hint mode, neither
/// replacing the other. `None` once the window is gone.
fn next_batch(receiver: &Receiver<Request>) -> Option<Vec<Request>> {
    let mut batch = vec![receiver.recv().ok()?];
    batch.extend(receiver.try_iter());
    let last_find = batch
        .iter()
        .rposition(|request| matches!(request, Request::Find(_)));
    let last_batch = batch
        .iter()
        .rposition(|request| matches!(request, Request::Batch(..)));
    Some(
        batch
            .into_iter()
            .enumerate()
            .filter(|(index, request)| {
                let index = Some(*index);
                matches!(request, Request::Open(_)) || index == last_find || index == last_batch
            })
            .map(|(_, request)| request)
            .collect(),
    )
}

fn run(receiver: &Receiver<Request>, proxy: &EventLoopProxy<UserEvent>) {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    while let Some(batch) = next_batch(receiver) {
        for request in batch {
            let event = match request {
                Request::Find(key) => {
                    let found = find(&key, home.as_deref());
                    UserEvent::PathFound {
                        key: Box::new(key),
                        found,
                    }
                }
                Request::Batch(key, words) => UserEvent::PathsFound {
                    key,
                    found: find_all(&words, home.as_deref()),
                },
                Request::Open(request) => match plan_of(&request) {
                    Some(plan) => UserEvent::OpenFile {
                        pane: request.pane,
                        plan,
                    },
                    None => {
                        if let OpenTarget::Uri(uri) = &request.target {
                            opener::open(uri);
                        }
                        continue;
                    }
                },
            };
            if proxy.send_event(event).is_err() {
                return;
            }
        }
    }
}

/// The handle of the `path-lookup` thread of a window; the thread ends with it.
pub struct PathLookup {
    sender: Option<Sender<Request>>,
}

impl PathLookup {
    /// Starts the thread; without it, paths are not detected and it is only logged.
    pub fn spawn(proxy: EventLoopProxy<UserEvent>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("path-lookup".to_owned())
            .spawn(move || run(&receiver, &proxy));
        if let Err(error) = &spawned {
            log::warn!("cannot start the path-lookup thread: {error}");
        }
        PathLookup {
            sender: spawned.ok().map(|_| sender),
        }
    }

    /// Looks a key up; the answer is a [`UserEvent::PathFound`].
    pub fn find(&self, key: PathKey) {
        self.send(Request::Find(key));
    }

    /// Looks the words of the hint mode up; the answer is a [`UserEvent::PathsFound`].
    pub fn find_all(&self, key: BatchKey, words: Vec<PathWord>) {
        self.send(Request::Batch(key, words));
    }

    /// Chooses how to open a click; the answer is a [`UserEvent::OpenFile`].
    pub fn open(&self, request: OpenRequest) {
        self.send(Request::Open(request));
    }

    fn send(&self, request: Request) {
        if let Some(sender) = &self.sender
            && sender.send(request).is_err()
        {
            log::warn!("the path-lookup thread is gone");
        }
    }
}

#[cfg(test)]
mod tests;
