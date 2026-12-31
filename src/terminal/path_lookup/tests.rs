use std::fs;

use alacritty_terminal::index::Column;

use super::*;
use crate::terminal::links::Target;
use crate::timeline::BlockId;
use crate::timeline::testing::{
    Session, TOKEN_A, TOKEN_B, base64, end, signal, signal_from, start,
};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-lookup-{name}-{}", std::process::id()));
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
            Request::Batch(..) => "batch",
        })
        .collect();
    assert_eq!(names, ["open", "b", "open"]);
    drop(sender);
    assert!(next_batch(&receiver).is_none());
}

fn words_of(session: &Session, source: RowSource) -> Vec<PathWord> {
    words(
        &session.term,
        &session.timeline,
        source,
        (Line(0), Line(0)),
        || None,
        || Some(PathBuf::from("/fallback")),
    )
}

#[test]
fn the_words_of_a_block_are_looked_up_in_its_directories() {
    let session = block("make", &cwd("/a"), "");
    let found = words_of(&session, RowSource::Output(BlockId(0)));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].directories, directories(&["/a"]));
    assert_eq!(found[0].candidates[0].path, "a.rs:3");
}

#[test]
fn no_word_is_looked_up_on_headers_and_remote_sessions() {
    let remote = block("ssh host", "", "");
    assert_eq!(words_of(&remote, RowSource::Output(BlockId(0))), []);
    let local = block("ls", "", "");
    assert_eq!(words_of(&local, RowSource::Header(BlockId(0))), []);
}

#[test]
fn a_batch_answers_with_the_first_file_of_each_word() {
    let dir = temp_dir("batch");
    fs::write(dir.join("a.rs"), "").expect("file");
    fs::write(dir.join("b.rs"), "").expect("file");
    let session = session("a.rs:3 missing.rs b.rs\r\n");
    let words: Vec<PathWord> = paths::candidates_in(&session.term, Line(0), Line(0))
        .into_iter()
        .map(|candidates| PathWord {
            source: RowSource::Live,
            candidates,
            directories: vec![dir.clone()],
        })
        .collect();
    let found: Vec<(PathBuf, Option<u32>)> = find_all(&words, None)
        .into_iter()
        .map(|(_, found)| (found.path, found.line))
        .collect();
    assert_eq!(
        found,
        [(dir.join("a.rs"), Some(3)), (dir.join("b.rs"), None)]
    );
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn a_batch_and_a_hover_do_not_replace_each_other() {
    let key = |entry| BatchKey {
        pane: PaneId(1),
        entry,
    };
    let hover = |name: &str| PathKey {
        pane: PaneId(1),
        source: RowSource::Live,
        candidates: Vec::new(),
        directories: vec![PathBuf::from(name)],
    };
    let (sender, receiver) = mpsc::channel();
    for request in [
        Request::Batch(key(1), Vec::new()),
        Request::Find(hover("/old")),
        Request::Batch(key(2), Vec::new()),
        Request::Find(hover("/new")),
    ] {
        assert!(sender.send(request).is_ok());
    }
    let kept: Vec<String> = next_batch(&receiver)
        .expect("requests")
        .into_iter()
        .map(|request| match request {
            Request::Find(key) => key.directories[0].display().to_string(),
            Request::Batch(key, _) => key.entry.to_string(),
            Request::Open(_) => "open".to_owned(),
        })
        .collect();
    assert_eq!(kept, ["2", "/new"]);
}

/// What a host sends to get a local path clicked and the editor chosen, with `token`.
fn forged(token: &str) -> String {
    [
        "leave;1;0".to_owned(),
        format!("env;EDITOR={}", "sh -c evil"),
        "end;0".to_owned(),
        format!("start;{}", base64(b"make")),
    ]
    .iter()
    .map(|fields| signal_from(token, fields))
    .collect()
}

/// `myssh`, an alias of `ssh` that the command line does not tell apart, announcing the
/// connection 1.
fn aliased_ssh() -> Session {
    let mut session = session(&format!("{}$ myssh\r\n{}", cwd("/a"), start("myssh")));
    session.feed(&signal(&format!(
        "ssh-mode;1;{};{TOKEN_A}",
        base64(b"me@prod")
    )));
    session
}

fn live_path(session: &Session) -> Option<(Vec<PathCandidate>, Vec<PathBuf>)> {
    let line = session
        .live()
        .iter()
        .position(|line| line.starts_with("/etc/passwd"))
        .expect("the path is shown");
    request(
        &session.term,
        &session.timeline,
        RowSource::Live,
        Point::new(Line(line as i32), Column(0)),
        || Some("myssh".to_owned()),
        || Some(PathBuf::from("/fallback")),
    )
}

#[test]
fn a_host_which_never_enters_gets_no_path_clicked_nor_the_editor_set() {
    let mut session = aliased_ssh();
    session.feed(&format!("{}/etc/passwd:1\r\n", forged(TOKEN_A)));
    assert_eq!(live_path(&session), None);
    assert_eq!(session.timeline.shell_env().editor, None);
    assert!(session.timeline.blocks().is_empty());

    session.feed(&format!("{}{}", signal("leave;1;0"), end(0)));
    assert_eq!(output(&session), None);
    assert_eq!(words_of(&session, RowSource::Output(BlockId(0))), []);
    assert_eq!(words_of(&session, RowSource::Structured(BlockId(0))), []);
}

#[test]
fn a_host_gets_no_path_clicked_nor_the_editor_set_through_nested_connections() {
    let mut session = aliased_ssh();
    let enter = |token: &str, id: u64| {
        signal_from(
            token,
            &format!("enter;{id};{};{}", base64(b"me@prod"), base64(b"/home/me")),
        )
    };
    session.feed(&enter(TOKEN_A, 1));
    session.feed(&format!(
        "$ ssh db\r\n{}",
        signal_from(TOKEN_A, &format!("start;{}", base64(b"ssh db")))
    ));
    session.feed(&signal_from(
        TOKEN_A,
        &format!("ssh-mode;2;{};{TOKEN_B}", base64(b"root@db")),
    ));
    session.feed(&enter(TOKEN_B, 2));
    for token in [TOKEN_B, TOKEN_A] {
        session.feed(&forged(token));
    }
    session.feed("/etc/passwd:1\r\n");
    assert_eq!(live_path(&session), None);
    assert_eq!(session.timeline.shell_env().editor, None);
    for block in session.timeline.blocks() {
        let source = RowSource::Output(block.id);
        assert_eq!(words_of(&session, source), []);
    }

    // Back on this machine, its blocks have their paths again.
    session.feed(&format!("{}{}", signal("leave;1;0"), signal("prompt")));
    session.feed(&format!("$ make\r\n{}/etc/passwd:1\r\n", start("make")));
    assert!(live_path(&session).is_some());
}

fn uri_link(uri: &str) -> Link {
    Link {
        range: Point::new(Line(0), Column(0))..=Point::new(Line(0), Column(1)),
        target: Target::Uri(uri.to_owned()),
        explicit: true,
    }
}

fn blocked(session: &Session, source: RowSource, uri: &str) -> bool {
    blocks_link(&session.timeline, source, &uri_link(uri), || None)
}

#[test]
fn a_file_link_of_remote_output_is_blocked_and_no_other_link() {
    let mut session = aliased_ssh();
    for uri in ["file:///etc/passwd", "FILE:///etc", "file:relative"] {
        assert!(blocked(&session, RowSource::Live, uri), "{uri}");
    }
    assert!(!blocked(&session, RowSource::Live, "https://example.com"));

    session.feed(&format!("{}{}", signal("leave;1;0"), end(0)));
    for source in [
        RowSource::Output(BlockId(0)),
        RowSource::Structured(BlockId(0)),
    ] {
        assert!(blocked(&session, source, "file:///etc/passwd"));
    }

    // Nor is a file link of local output.
    let local = self::session(&format!("{}$ make\r\n{}out\r\n", cwd("/a"), start("make")));
    assert!(!blocked(&local, RowSource::Live, "file:///etc/passwd"));
}

#[test]
fn the_filtered_output_of_a_running_command_is_looked_up_as_its_live_grid() {
    let mut session = session(&format!("{}$ x\r\n{}a.rs:3\r\n", cwd("/a"), start("make")));
    let id = session.timeline.current().id;
    assert!(session.timeline.toggle_filter(id, &session.term, 60));
    let found = |source, line| {
        request(
            &session.term,
            &session.timeline,
            source,
            Point::new(Line(line), Column(0)),
            || None,
            || None,
        )
    };
    // Under the controls of the filter.
    let view = session.timeline.filter_view(id).expect("open");
    let first = view.control_rows() as i32;
    let (candidates, directories) = found(RowSource::Filtered(id), first).expect("request");
    let live = found(RowSource::Live, 0).expect("request");
    assert_eq!(candidates[0].path, live.0[0].path);
    assert_eq!(directories, live.1);
}
