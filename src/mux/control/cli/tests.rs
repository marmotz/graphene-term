use super::*;
use crate::mux::control::CreatedTab;
use crate::mux::control::tests::{pane, tab, window};

const ID: &str = "00000000-0000-0000-0000-00000000000a";

fn parsed(args: &[&str]) -> Result<Invocation, String> {
    parsed_in(args, None)
}

fn parsed_in(args: &[&str], pane: Option<&str>) -> Result<Invocation, String> {
    let args: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let env = Env {
        home: Some("/home/me".into()),
        pane: pane.map(str::to_owned),
        cwd: Some("/work".into()),
    };
    parse(&args, &env)
}

fn list(target: Target, json: bool) -> Result<Invocation, String> {
    Ok(Invocation::Run {
        action: Action::List,
        target,
        json,
        stdin: false,
    })
}

/// The action read from `args`, and whether its text comes from the input.
fn action(args: &[&str]) -> (Action, bool) {
    match parsed(args) {
        Ok(Invocation::Run { action, stdin, .. }) => (action, stdin),
        other => panic!("{args:?}: {other:?}"),
    }
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn a_new_window_takes_a_directory_and_a_program_but_no_target() {
    let args = ["new-window", "--title", "-e", "--cwd", "a", "--", "top"];
    assert_eq!(
        action(&args).0,
        Action::NewWindow {
            title: Some("-e".into()),
            layout: None,
            launch: PaneLaunch {
                profile: None,
                cwd: Some("/work/a".into()),
                command: Some(words(&["top"])),
            },
        }
    );
    for target in [["--pane", ID], ["--match", "kind:quick"]] {
        let error = parsed(&["new-window", target[0], target[1]]).unwrap_err();
        assert!(error.contains("takes no target"), "{error}");
    }
    // The pane the command runs in is not one.
    assert!(parsed_in(&["new-window"], Some(ID)).is_ok());
    assert!(parsed(&["new-window", "--ratio", "0.5"]).is_err());
    let help = |action| match parsed(&[action, "--help"]) {
        Ok(Invocation::Help(text)) => text,
        other => panic!("{other:?}"),
    };
    assert!(!help("new-window").contains("--pane <id>"));
    assert!(help("new-tab").contains("--pane <id>"));
}

#[test]
fn new_panes_take_a_directory_and_a_program() {
    let new_tab = |title: Option<&str>, cwd: Option<&str>, command: Option<&[&str]>| {
        let launch = PaneLaunch {
            profile: None,
            cwd: cwd.map(str::to_owned),
            command: command.map(words),
        };
        let title = title.map(str::to_owned);
        (Action::NewTab { title, launch }, false)
    };
    assert_eq!(action(&["new-tab"]), new_tab(None, None, None));
    let args = [
        "new-tab", "--title", "logs", "--cwd", "./a", "--", "tail", "--help",
    ];
    assert_eq!(
        action(&args),
        new_tab(Some("logs"), Some("/work/a"), Some(&["tail", "--help"]))
    );
    assert_eq!(
        action(&["new-tab", "--cwd", "/tmp"]),
        new_tab(None, Some("/tmp"), None)
    );
    let (split, _) = action(&["split"]);
    assert_eq!(
        split,
        Action::Split {
            side: SplitSide::Right,
            share: Share::default(),
            launch: PaneLaunch::default(),
        }
    );
    let args = [
        "split",
        "--direction",
        "down",
        "--ratio",
        "0.25",
        "--",
        "top",
    ];
    let (split, _) = action(&args);
    assert_eq!(
        split,
        Action::Split {
            side: SplitSide::Down,
            share: Share::parse("0.25").unwrap(),
            launch: PaneLaunch {
                command: Some(words(&["top"])),
                ..PaneLaunch::default()
            },
        }
    );
}

#[test]
fn panes_take_a_profile_and_windows_a_layout() {
    let profile = |action| match action {
        Action::NewWindow { launch, .. }
        | Action::NewTab { launch, .. }
        | Action::Split { launch, .. } => launch.profile,
        other => panic!("{other:?}"),
    };
    for verb in ["new-window", "new-tab", "split"] {
        let (action, _) = action(&[verb, "--profile", "my work", "--cwd", "/", "--", "top"]);
        assert_eq!(profile(action).as_deref(), Some("my work"), "{verb}");
    }
    assert_eq!(
        action(&["new-window", "--layout", "dev", "--cwd", "a"]).0,
        Action::NewWindow {
            title: None,
            layout: Some("dev".into()),
            launch: PaneLaunch {
                cwd: Some("/work/a".into()),
                ..PaneLaunch::default()
            },
        }
    );
    let open = |name: &str| (Action::OpenLayout { name: name.into() }, false);
    assert_eq!(action(&["open-layout", "my dev"]), open("my dev"));
    assert_eq!(action(&["open-layout", "--", "-dev"]), open("-dev"));
    for (args, excluded) in [
        (&["--title", "a"][..], "--title"),
        (&["--profile", "a"], "--profile"),
        (&["--", "top"], "a program"),
    ] {
        let args = [&["new-window", "--layout", "dev"], args].concat();
        let error = parsed(&args).unwrap_err();
        assert_eq!(
            error,
            format!("--layout cannot be combined with {excluded}")
        );
    }
}

#[test]
fn a_layout_prints_the_ids_of_all_it_opened() {
    let id = Uuid::from_u128;
    let tab = |tab, panes: &[u128]| CreatedTab {
        tab: id(tab),
        panes: panes.iter().copied().map(id).collect(),
    };
    let reply = Reply::Created(Created {
        window: id(1),
        tab: id(3),
        pane: id(6),
        tabs: vec![tab(2, &[4]), tab(3, &[5, 6])],
    });
    let text = output(reply.clone(), false);
    assert_eq!(
        text.replace("00000000-0000-0000-0000-00000000000", ""),
        "window 1\ntab 2\npane 4\ntab 3\npane 5\npane 6\n"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&output(reply, true)).unwrap(),
        serde_json::json!({
            "window": id(1),
            "tab": id(3),
            "pane": id(6),
            "tabs": [
                { "tab": id(2), "panes": [id(4)] },
                { "tab": id(3), "panes": [id(5), id(6)] },
            ],
        })
    );
}

#[test]
fn close_and_focus_only_take_a_target() {
    assert_eq!(action(&["close", "--tab", ID]).0, Action::Close);
    assert_eq!(action(&["focus"]).0, Action::Focus);
}

#[test]
fn texts_and_keys_are_read_as_they_are() {
    let text = |text: &str| Action::SendText { text: text.into() };
    assert_eq!(action(&["send-text", "ls\n"]), (text("ls\n"), false));
    assert_eq!(
        action(&["send-text", "--", "--help"]),
        (text("--help"), false)
    );
    assert_eq!(action(&["send-text", "--stdin"]), (text(""), true));
    let keys = |keys: &[&str]| (Action::SendKey { keys: words(keys) }, false);
    assert_eq!(
        action(&["send-key", "ctrl+c", "--json", "enter"]),
        keys(&["ctrl+c", "enter"])
    );
    assert_eq!(action(&["send-key", "-"]), keys(&["-"]));
}

#[test]
fn get_text_reads_the_screen_unless_told_otherwise() {
    let get = |range, ansi| (Action::GetText { range, ansi }, false);
    assert_eq!(action(&["get-text"]), get(TextRange::Screen, false));
    assert_eq!(
        action(&["get-text", "--screen", "--ansi"]),
        get(TextRange::Screen, true)
    );
    assert_eq!(
        action(&["get-text", "--pane", ID, "--history"]),
        get(TextRange::History, false)
    );
    assert_eq!(
        action(&["get-text", "--block", "2"]),
        get(TextRange::Block { number: 2 }, false)
    );
}

#[test]
fn watch_takes_the_types_of_the_events_and_no_target() {
    let watch = |events: &[EventKind]| Action::Watch {
        events: events.to_vec(),
    };
    assert_eq!(action(&["watch"]).0, watch(&[]));
    assert_eq!(
        action(&["watch", "--event", "tab-opened", "--event", "pane-exited"]).0,
        watch(&[EventKind::TabOpened, EventKind::PaneExited])
    );
    let error = parsed(&["watch", "--event", "tab"]).unwrap_err();
    assert!(
        error.contains("unknown event 'tab'") && error.contains("command-finished"),
        "{error}"
    );
    assert!(parsed(&["watch", "--event"]).is_err());
    assert!(parsed(&["list", "--event", "tab-opened"]).is_err());
    let error = parsed(&["watch", "--pane", ID]).unwrap_err();
    assert!(error.contains("takes no target"), "{error}");
    let Ok(Invocation::Help(help)) = parsed(&["watch", "--help"]) else {
        panic!("no help");
    };
    for kind in EventKind::ALL {
        assert!(help.contains(kind.name()), "{}", kind.name());
    }
}

#[test]
fn an_event_is_printed_on_one_line() {
    let id = Uuid::from_u128;
    let line = |change, json| {
        let window = id(1);
        event_line(&Event { change, window }, json)
    };
    let short = |line: String| line.replace("00000000-0000-0000-0000-00000000000", "");
    let finished = |exit_code| Change::CommandFinished {
        tab: id(2),
        pane: id(3),
        command: "echo a\n\x1b[31mb".into(),
        exit_code,
        duration_ms: 1250,
    };
    let text = short(line(finished(Some(2)), false));
    assert!(
        text.starts_with("command-finished  window 1  tab 2  pane 3  [exit code 2]  1.2s  echo a"),
        "{text}"
    );
    assert!(!text.contains('\x1b'), "{text:?}");
    assert_eq!(text.matches('\n').count(), 1, "{text:?}");
    assert!(line(finished(None), false).contains("[unknown exit code]"));
    let exited = |exit_code| Change::PaneExited {
        pane: id(3),
        exit_code,
    };
    assert_eq!(
        short(line(exited(Some(0)), false)),
        "pane-exited  window 1  pane 3  [exit code 0]\n"
    );
    assert_eq!(
        short(line(exited(None), false)),
        "pane-exited  window 1  pane 3  [ended by a signal]\n"
    );
    assert_eq!(
        short(line(Change::WindowOpened, false)),
        "window-opened  window 1\n"
    );
    let json = line(finished(None), true);
    assert_eq!(json.matches('\n').count(), 1, "{json:?}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json).unwrap(),
        serde_json::json!({
            "type": "command-finished",
            "window": id(1),
            "tab": id(2),
            "pane": id(3),
            "command": "echo a\n\x1b[31mb",
            "exit_code": null,
            "duration_ms": 1250,
        })
    );
}

#[test]
fn show_takes_a_target_and_no_option() {
    assert_eq!(action(&["show", "--window", ID]), (Action::Show, false));
    assert_eq!(output(Reply::Done, false), "");
    let quick = action(&["hide", "--match", "kind:quick"]);
    assert_eq!(quick, (Action::Hide, false));
    assert!(parsed(&["hide", "--title", "a"]).is_err());
}

#[test]
fn texts_are_printed_as_they_are_or_as_json() {
    let json = |reply| -> serde_json::Value { serde_json::from_str(&output(reply, true)).unwrap() };
    let text = |text: &str| Reply::Text { text: text.into() };
    assert_eq!(output(text("a\n\x1b[31mb"), false), "a\n\x1b[31mb\n");
    assert_eq!(output(text(""), false), "");
    assert_eq!(json(text("a\nb")), serde_json::json!({ "text": "a\nb" }));

    let block = |command: Option<&str>, output: &str, status, exit_code| {
        Reply::Block(BlockText {
            command: command.map(str::to_owned),
            output: output.into(),
            status,
            exit_code,
        })
    };
    let failed = block(Some("make"), "a\nb", BlockStatus::Failure, Some(2));
    assert_eq!(output(failed.clone(), false), "make\na\nb\n[exit code 2]\n");
    assert_eq!(
        json(failed),
        serde_json::json!({
            "command": "make",
            "output": "a\nb",
            "status": "failure",
            "exit_code": 2,
        })
    );
    for (status, expected) in [
        (BlockStatus::Unknown, "[unknown exit code]\n"),
        (BlockStatus::Cancelled, "[cancelled]\n"),
        (BlockStatus::Empty, "[no command]\n"),
    ] {
        assert_eq!(output(block(None, "", status, None), false), expected);
    }
}

#[test]
fn list_takes_a_target_and_the_json_flag() {
    assert_eq!(parsed(&["list"]), list(Target::default(), false));
    assert_eq!(parsed(&["list", "--json"]), list(Target::default(), true));
    let id = Some(Uuid::from_u128(10));
    let target = Target {
        window: id,
        tab: id,
        pane: id,
        filters: vec![
            Filter::Title("a:b".into()),
            Filter::Cwd("/home/me/app".into()),
            Filter::Cmd("cargo".into()),
            Filter::Kind(Kind::Quick),
        ],
        current: None,
    };
    let args = [
        "list",
        "--window",
        ID,
        "--tab",
        ID,
        "--pane",
        ID,
        "--match",
        "title:a:b",
        "--match",
        "cwd:~/app",
        "--match",
        "cmd:cargo",
        "--match",
        "kind:quick",
    ];
    assert_eq!(parsed(&args), list(target, false));
}

#[test]
fn the_pane_of_the_command_comes_from_the_environment() {
    let current = |pane| match parsed_in(&["list"], pane) {
        Ok(Invocation::Run { target, .. }) => target.current,
        other => panic!("{other:?}"),
    };
    assert_eq!(current(Some(ID)), Some(Uuid::from_u128(10)));
    // A pane its window runs itself, and a value Graphene did not set.
    assert_eq!(current(Some("")), None);
    assert_eq!(current(Some("%3")), None);
    assert_eq!(current(None), None);
}

#[test]
fn only_a_leading_home_is_expanded() {
    let home = Some("/home/me");
    assert_eq!(expand_home("~", home), "/home/me");
    assert_eq!(expand_home("~/a", home), "/home/me/a");
    assert_eq!(expand_home("~other/a", home), "~other/a");
    assert_eq!(expand_home("/a/~", home), "/a/~");
    assert_eq!(expand_home("~/a", None), "~/a");
}

#[test]
fn wrong_arguments_are_usage_errors() {
    for (args, expected) in [
        (&[][..], "requires an action"),
        (&["fly"], "unknown action 'fly'"),
        (&["--json", "list"], "unknown action '--json'"),
        (&["list", "extra"], "unknown argument 'extra'"),
        (&["list", "--window"], "--window requires a value"),
        (&["list", "--pane", "3"], "--pane requires an id"),
        (&["list", "--tab", ID, "--tab", ID], "--tab is given twice"),
        (&["list", "--match", "vim"], "--match requires"),
        (&["list", "--match", "cmd:"], "--match requires"),
        (&["list", "--match", "pid:3"], "--match requires"),
        (&["list", "--match", "kind:big"], "unknown kind 'big'"),
        (&["list", "--cwd", "/"], "unknown argument '--cwd'"),
        (&["close", "--", "x"], "unknown argument '--'"),
        (&["split", "--title", "x"], "unknown argument '--title'"),
        (&["new-tab", "vim"], "unknown argument 'vim'"),
        (&["new-tab", "--"], "nothing follows '--'"),
        (&["new-tab", "--cwd", ""], "--cwd requires a folder"),
        (&["split", "--direction", "up"], "requires right or down"),
        (&["split", "--ratio", "2"], "a number between 0 and 1"),
        (&["send-text"], "requires a text"),
        (&["send-text", "a", "b"], "a single text"),
        (&["send-text", "a", "--stdin"], "not both"),
        (&["send-key"], "requires a key"),
        (&["send-key", "enter", "foo"], "unknown key 'foo'"),
        (&["get-text", "--block", "0"], "a number from 1"),
        (&["get-text", "--block", "last"], "a number from 1"),
        (&["get-text", "--screen", "--history"], "takes one of"),
        (&["get-text", "--", "x"], "unknown argument '--'"),
        (&["list", "--ansi"], "unknown argument '--ansi'"),
        (&["show", "--cwd", "/"], "unknown argument '--cwd'"),
        (&["new-tab", "--layout", "a"], "unknown argument '--layout'"),
        (&["new-tab", "--profile"], "--profile requires a value"),
        (&["open-layout"], "requires the name of a layout"),
        (&["open-layout", "a", "b"], "a single name"),
        (&["open-layout", "a", "--profile", "b"], "unknown argument"),
    ] {
        let error = parsed(args).expect_err(expected);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
}

#[test]
fn every_help_shows_its_usage() {
    let help = |args: &[&str]| match parsed(args) {
        Ok(Invocation::Help(text)) => text,
        other => panic!("{args:?}: {other:?}"),
    };
    let general = help(&["--help"]);
    assert!(general.starts_with("Usage: graphene ctl <action>"));
    assert!(general.contains("Exit codes:"));
    for spec in &ACTIONS {
        assert!(general.contains(spec.name) && general.contains(spec.summary));
        let text = help(&[spec.name, "--window", "--help"]);
        assert!(text.starts_with(&format!("Usage: graphene ctl {} ", spec.name)));
        assert_eq!(text.contains("--match"), spec.verb.takes_target());
        assert!(text.contains("--json"));
    }
    assert!(general.lines().all(|line| line.chars().count() <= 90));
}

#[test]
fn the_other_answers_are_printed_for_the_user_or_as_json() {
    let id = Uuid::from_u128;
    let created = Reply::Created(Created {
        window: id(1),
        tab: id(2),
        pane: id(10),
        tabs: Vec::new(),
    });
    assert_eq!(
        output(created.clone(), false),
        format!("window {}\ntab {}\npane {ID}\n", id(1), id(2))
    );
    let json: serde_json::Value = serde_json::from_str(&output(created, true)).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "window": id(1), "tab": id(2), "pane": id(10) })
    );
    let focused = |raised| Reply::Focused(super::super::Focused { raised });
    assert_eq!(output(focused(true), false), "");
    assert!(output(focused(false), false).contains("behind the others"));
    assert_eq!(output(focused(false), true), "{\n  \"raised\": false\n}\n");
    assert_eq!(output(Reply::Done, false), "");
    assert_eq!(output(Reply::Done, true), "{}\n");
}

fn snapshot() -> Snapshot {
    let mut shown = window(
        1,
        Some(5),
        vec![
            tab(
                2,
                "build",
                1,
                vec![
                    pane(3, "~/app", "/home/me/app", Some("cargo build")),
                    pane(4, "a\x1b[2Jb", "/tmp", None),
                ],
            ),
            tab(5, "~", 0, vec![pane(6, "~", "/home/me", None)]),
        ],
    );
    shown.focused = true;
    let mut kept = window(7, None, vec![tab(8, "", 0, vec![pane(9, "", "/", None)])]);
    kept.attached = false;
    kept.kind = Kind::Quick;
    let mut quick = window(
        11,
        None,
        vec![tab(12, "", 0, vec![pane(13, "", "/", None)])],
    );
    quick.kind = Kind::Quick;
    quick.hidden = true;
    let silent = WindowInfo {
        id: Uuid::from_u128(10),
        attached: true,
        controllable: true,
        ..WindowInfo::default()
    };
    Snapshot {
        windows: vec![shown, kept, silent, quick],
    }
}

#[test]
fn the_windows_are_printed_as_a_tree() {
    let text = output(Reply::Windows(snapshot()), false);
    let short = text.replace("00000000-0000-0000-0000-00000000000", "#");
    assert_eq!(
        short,
        "\
window #1  build  [focused]
├─ tab #2  build  [active]
│  ├─ pane #3  ~/app  cwd:/home/me/app  cmd:cargo build
│  └─ pane #4  a [2Jb  cwd:/tmp  [active]
└─ tab #5  ~
   └─ pane #6  ~  cwd:/home/me  [active]
window #7  [quick terminal, detached]
└─ tab #8  [active]
   └─ pane #9  cwd:/  [active]
window #a  [not responding]
window #b  [quick terminal, hidden]
└─ tab #c  [active]
   └─ pane #d  cwd:/  [active]
"
    );
    assert_eq!(output(Reply::Windows(Snapshot::default()), false), "");
}

#[test]
fn json_holds_every_field_under_its_documented_name() {
    let text = output(Reply::Windows(snapshot()), true);
    assert!(text.ends_with("}\n"));
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let window = &json["windows"][0];
    assert_eq!(window["id"], "00000000-0000-0000-0000-000000000001");
    assert_eq!(window["kind"], "normal");
    assert_eq!(window["title"], "build");
    assert_eq!(window["focused_at_ms"], 5);
    for key in ["attached", "focused", "controllable", "responding"] {
        assert_eq!(window[key], true, "{key}");
    }
    assert_eq!(window["tabs"][0]["active"], true);
    assert_eq!(
        window["tabs"][0]["panes"][0],
        serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000003",
            "title": "~/app",
            "cwd": "/home/me/app",
            "command": "cargo build",
            "active": false,
        })
    );
    assert_eq!(json["windows"][1]["kind"], "quick");
    assert_eq!(window["hidden"], false);
    assert_eq!(json["windows"][3]["hidden"], true);
}
