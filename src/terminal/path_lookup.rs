//! The file paths under the pointer: what to look up for a cell, and the `path-lookup`
//! thread that checks on disk which candidate is a file and chooses the application
//! that opens one. Nothing here touches the disk on the UI thread, so that a stalled
//! network mount only freezes that thread.

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use alacritty_terminal::index::Point;
use alacritty_terminal::term::Term;
use percent_encoding::percent_decode_str;
use winit::event_loop::EventLoopProxy;

use super::UserEvent;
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

enum Request {
    Find(PathKey),
    Open(OpenRequest),
}

/// The candidates and directories of the cell at `point` of the grid shown by `source`;
/// `None` where no path is detected: headers and fold summaries, the prompt being
/// edited, remote sessions, or no candidate. `foreground` and `current_dir` are only
/// read when the shell integration says nothing.
pub fn request<L>(
    live: &Term<L>,
    timeline: &Timeline,
    source: RowSource,
    point: Point,
    foreground: impl FnOnce() -> Option<String>,
    current_dir: impl FnOnce() -> Option<PathBuf>,
) -> Option<(Vec<PathCandidate>, Vec<PathBuf>)> {
    let (candidates, command, directories, host) = match source {
        RowSource::Live => {
            let current = timeline.current();
            if current.editing {
                return None;
            }
            (
                paths::candidates_at(live, point),
                current.command.as_str(),
                [&current.directory, &current.end_directory],
                &current.host,
            )
        }
        RowSource::Output(id) => {
            let block = timeline.block(id)?;
            (
                paths::candidates_at(view::frozen_term(timeline, source)?, point),
                block.command.as_str(),
                [&block.directory, &block.end_directory],
                &block.host,
            )
        }
        RowSource::Header(_) | RowSource::Summary(_) => return None,
    };
    if candidates.is_empty() || host.is_some() {
        return None;
    }
    let remote = if command.is_empty() {
        foreground().is_some_and(|program| paths::is_remote_program(&program))
    } else {
        paths::runs_remote_session(command)
    };
    if remote {
        return None;
    }
    let mut known: Vec<PathBuf> = directories.into_iter().flatten().cloned().collect();
    known.dedup();
    if known.is_empty() {
        known.extend(current_dir());
    }
    Some((candidates, known))
}

/// The first file among the candidates of `key`, each tried in every directory; `~/` is
/// expanded with `home`. Symbolic links are followed.
pub fn find(key: &PathKey, home: Option<&Path>) -> Option<FoundPath> {
    let is_file = |path: &Path| path.metadata().is_ok_and(|metadata| metadata.is_file());
    key.candidates.iter().find_map(|candidate| {
        let expanded = match (candidate.path.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(&candidate.path),
        };
        let path = if expanded.is_absolute() {
            Some(expanded).filter(|path| is_file(path))
        } else {
            key.directories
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

/// The requests waiting, blocking for the first one: every click, and only the last
/// lookup, the pointer having left the others. `None` once the window is gone.
fn next_batch(receiver: &Receiver<Request>) -> Option<Vec<Request>> {
    let mut batch = vec![receiver.recv().ok()?];
    batch.extend(receiver.try_iter());
    let last_find = batch
        .iter()
        .rposition(|request| matches!(request, Request::Find(_)));
    Some(
        batch
            .into_iter()
            .enumerate()
            .filter(|(index, request)| {
                matches!(request, Request::Open(_)) || Some(*index) == last_find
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
mod tests {
    use std::fs;

    use alacritty_terminal::index::{Column, Line};

    use super::*;
    use crate::timeline::BlockId;
    use crate::timeline::testing::{Session, base64, end, signal, start};

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-lookup-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temporary directory");
        dir
    }

    fn session(bytes: &str) -> Session {
        let mut session = Session::sized(60, 5, 100);
        session.feed(bytes);
        session
    }

    fn cwd(path: &str) -> String {
        signal(&format!("cwd;{}", base64(path.as_bytes())))
    }

    /// The request for the first cell of line 0 of the output of block 0.
    fn output(session: &Session) -> Option<(Vec<PathCandidate>, Vec<PathBuf>)> {
        request(
            &session.term,
            &session.timeline,
            RowSource::Output(BlockId(0)),
            Point::new(Line(0), Column(0)),
            || None,
            || Some(PathBuf::from("/fallback")),
        )
    }

    fn directories(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    fn block(command: &str, before: &str, after: &str) -> Session {
        session(&format!(
            "{before}$ x\r\n{}a.rs:3\r\n{after}{}",
            start(command),
            end(0)
        ))
    }

    #[test]
    fn a_finished_block_is_looked_up_in_its_start_then_end_directory() {
        let session = block("cd b && make", &cwd("/a"), &cwd("/a/b"));
        let (candidates, found) = output(&session).expect("request");
        assert_eq!(candidates[0].path, "a.rs:3");
        assert_eq!(found, directories(&["/a", "/a/b"]));
    }

    #[test]
    fn without_a_known_directory_the_current_one_is_used() {
        let session = block("make", "", "");
        assert_eq!(
            output(&session).expect("request").1,
            directories(&["/fallback"])
        );
    }

    #[test]
    fn a_remote_command_or_program_has_no_path() {
        assert_eq!(output(&block("ssh host cat a", &cwd("/a"), "")), None);

        let mut session = session("a.rs:3");
        let live = |session: &Session, program: &str| {
            request(
                &session.term,
                &session.timeline,
                RowSource::Live,
                Point::new(Line(0), Column(0)),
                || Some(program.to_owned()),
                || None,
            )
        };
        assert!(live(&session, "make").is_some());
        assert!(live(&session, "ssh").is_none());
        session.timeline.current_mut().editing = true;
        assert!(live(&session, "make").is_none());
    }

    #[test]
    fn headers_and_summaries_have_no_path() {
        let session = block("make", "", "");
        for source in [
            RowSource::Header(BlockId(0)),
            RowSource::Summary(BlockId(0)),
        ] {
            assert_eq!(
                request(
                    &session.term,
                    &session.timeline,
                    source,
                    Point::new(Line(0), Column(0)),
                    || None,
                    || None,
                ),
                None
            );
        }
    }

    fn key(paths: &[&str], directories: &[&Path]) -> PathKey {
        let candidate = |path: &str| PathCandidate {
            range: Point::new(Line(0), Column(0))..=Point::new(Line(0), Column(1)),
            path: path.to_owned(),
            line: Some(2),
            column: None,
        };
        PathKey {
            pane: PaneId(0),
            source: RowSource::Live,
            candidates: paths.iter().map(|path| candidate(path)).collect(),
            directories: directories.iter().map(|d| d.to_path_buf()).collect(),
        }
    }

    #[test]
    fn the_first_candidate_that_is_a_file_is_found_in_the_directories_in_order() {
        let root = temp_dir("find");
        let (first, second) = (root.join("first"), root.join("second"));
        fs::create_dir_all(first.join("folder")).expect("folder");
        fs::create_dir_all(&second).expect("folder");
        fs::write(second.join("a.rs"), "").expect("file");
        let directories = [first.as_path(), second.as_path()];

        let found = find(&key(&["a.rs:2", "a.rs"], &directories), None).expect("found");
        assert_eq!(found.path, second.join("a.rs"));
        assert_eq!(found.line, Some(2));
        // A folder and a missing file are not files.
        assert_eq!(find(&key(&["folder", "b.rs"], &directories), None), None);

        fs::write(first.join("a.rs"), "").expect("file");
        let found = find(&key(&["a.rs"], &directories), None).expect("found");
        assert_eq!(found.path, first.join("a.rs"));

        let home = find(&key(&["~/a.rs"], &[]), Some(&second)).expect("found");
        assert_eq!(home.path, second.join("a.rs"));
        let absolute = second.join("a.rs").to_string_lossy().into_owned();
        assert!(find(&key(&[&absolute], &[]), None).is_some());
    }

    #[test]
    fn a_file_uri_is_decoded() {
        for (uri, path) in [
            ("file:///tmp/a%20b", Some("/tmp/a b")),
            ("file://localhost/tmp/a", Some("/tmp/a")),
            ("FILE:/tmp/a", Some("/tmp/a")),
            ("file:a", None),
            ("file://host", None),
            ("https://a", None),
        ] {
            assert_eq!(file_of_uri(uri), path.map(PathBuf::from), "{uri}");
        }
    }

    fn open(target: OpenTarget) -> OpenRequest {
        OpenRequest {
            pane: PaneId(0),
            target,
            rules: Vec::new(),
            variables: ShellEnv {
                path: Some(String::new()),
                visual: None,
                editor: Some("vim".to_owned()),
            },
            directories: Vec::new(),
        }
    }

    #[test]
    fn a_file_link_follows_the_editor_and_a_folder_stays_with_the_desktop() {
        let root = temp_dir("uri");
        let file = root.join("a b");
        fs::write(&file, "text").expect("file");
        let uri = |path: &Path| format!("file://{}", path.display()).replace(' ', "%20");

        let Some(Plan::Pane(launch)) = plan_of(&open(OpenTarget::Uri(uri(&file)))) else {
            panic!("the editor in a pane");
        };
        assert_eq!(launch.name, "vim");
        assert_eq!(launch.args.last(), Some(&file.clone().into_os_string()));
        assert_eq!(plan_of(&open(OpenTarget::Uri(uri(&root)))), None);
        assert_eq!(
            plan_of(&open(OpenTarget::Uri("file:///no/such/file".to_owned()))),
            None
        );
    }

    #[test]
    fn a_path_is_opened_at_its_line() {
        let root = temp_dir("line");
        let file = root.join("a.rs");
        fs::write(&file, "text").expect("file");
        let mut request = open(OpenTarget::File {
            path: file,
            line: Some(7),
            column: None,
        });
        request.directories = vec![root.join("gone"), root.clone()];
        let Some(Plan::Pane(launch)) = plan_of(&request) else {
            panic!("the editor in a pane");
        };
        assert_eq!(launch.args[0], "+7");
        assert_eq!(launch.directory.as_deref(), Some(root.as_path()));
    }

    #[test]
    fn a_compiler_line_opens_the_editor_at_its_line() {
        let root = temp_dir("chain");
        fs::create_dir_all(root.join("src")).expect("folder");
        fs::write(root.join("src/a.rs"), "text").expect("file");
        let output_of = session(&format!(
            "{}$ make\r\n{}src/a.rs:12:5: error\r\n{}",
            cwd(&root.to_string_lossy()),
            start("make"),
            end(1)
        ));
        let (candidates, directories) = output(&output_of).expect("request");
        let found = find(
            &PathKey {
                pane: PaneId(0),
                source: RowSource::Output(BlockId(0)),
                candidates,
                directories: directories.clone(),
            },
            None,
        )
        .expect("found");
        assert_eq!(found.range.end().column, Column(12));

        let mut request = open(OpenTarget::File {
            path: found.path,
            line: found.line,
            column: found.column,
        });
        request.directories = directories;
        let Some(Plan::Pane(launch)) = plan_of(&request) else {
            panic!("the editor in a pane");
        };
        assert_eq!(launch.args[0], "+12");
        assert_eq!(launch.directory, Some(root));
    }

    #[test]
    fn only_the_last_lookup_is_kept_and_every_click() {
        let (sender, receiver) = mpsc::channel();
        for request in [
            Request::Find(key(&["a"], &[])),
            Request::Open(open(OpenTarget::Uri("file:///a".to_owned()))),
            Request::Find(key(&["b"], &[])),
            Request::Open(open(OpenTarget::Uri("file:///b".to_owned()))),
        ] {
            assert!(sender.send(request).is_ok());
        }
        let batch = next_batch(&receiver).expect("batch");
        let names: Vec<&str> = batch
            .iter()
            .map(|request| match request {
                Request::Find(key) => key.candidates[0].path.as_str(),
                Request::Open(_) => "open",
            })
            .collect();
        assert_eq!(names, ["open", "b", "open"]);
        drop(sender);
        assert!(next_batch(&receiver).is_none());
    }
}
