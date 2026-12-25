//! The command line of `graphene ctl`: its arguments, its help and what it prints.
//! Pure, apart from the environment read by [`Env::current`].

use uuid::Uuid;

use super::{Action, Filter, Kind, PANE_ID_VAR, PaneInfo, Reply, Snapshot, Target, WindowInfo};

/// What `graphene ctl` was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// Prints this help.
    Help(String),
    Run {
        action: Action,
        target: Target,
        /// Prints JSON instead of a text for the user.
        json: bool,
    },
}

/// What the arguments are read with.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// The home directory, for `~` in `--match cwd:`.
    pub home: Option<String>,
    /// [`PANE_ID_VAR`].
    pub pane: Option<String>,
}

impl Env {
    pub fn current() -> Self {
        Self {
            home: std::env::var("HOME").ok(),
            pane: std::env::var(PANE_ID_VAR).ok(),
        }
    }
}

/// An action of the command line.
struct ActionSpec {
    name: &'static str,
    /// One line for the help of `graphene ctl`.
    summary: &'static str,
    /// What follows the usage line in the help of the action.
    help: &'static str,
    action: Action,
}

const ACTIONS: [ActionSpec; 1] = [ActionSpec {
    name: "list",
    summary: "List the windows, tabs and panes with their ids",
    help: "\
Lists the windows, tabs and panes with their ids, titles, directories and running
commands. With a target, only what matches is listed.
",
    action: Action::List,
}];

/// The options every action takes.
const OPTIONS: &str = "\
Target:
  --window <id>        The window <id>
  --tab <id>           The tab <id>
  --pane <id>          The pane <id>
  --match <filter>     What matches <filter>; with several, what matches them all:
                         title:<text>  in the title of the pane or its tab
                         cwd:<text>    in the directory of the pane (~ for home)
                         cmd:<text>    in the command running in the pane
                         kind:quick    the quick terminal (kind:normal: the others)

Options:
  --json               Print JSON, for scripts
  -h, --help           Print this help and exit
";

/// The end of the help of `graphene ctl`.
const EXIT_CODES: &str = "\
Exit codes:
  0  done
  1  refused: nothing matches, several targets match, the server cannot answer
  2  wrong arguments
  3  no Graphene server runs
  4  remote control is disabled (window.remote_control)
";

/// The help of `graphene ctl`.
fn help() -> String {
    let mut text = "\
Usage: graphene ctl <action> [target] [options]

Drives the running Graphene from the command line.

Actions:
"
    .to_owned();
    for spec in &ACTIONS {
        text.push_str(&format!("  {:<19}  {}\n", spec.name, spec.summary));
    }
    text.push_str("\nRun 'graphene ctl <action> --help' for the help of an action.\n\n");
    text.push_str(OPTIONS);
    text.push('\n');
    text.push_str(EXIT_CODES);
    text
}

/// The help of the action `spec`.
fn action_help(spec: &ActionSpec) -> String {
    format!(
        "Usage: graphene ctl {} [target] [options]\n\n{}\n{OPTIONS}",
        spec.name, spec.help
    )
}

/// Parses the arguments that follow `ctl`. The error is a usage error, to print.
pub fn parse(args: &[String], env: &Env) -> Result<Invocation, String> {
    let Some((name, options)) = args.split_first() else {
        return Err("ctl requires an action; run 'graphene ctl --help' for the list".to_owned());
    };
    if is_help(name) {
        return Ok(Invocation::Help(help()));
    }
    let Some(spec) = ACTIONS.iter().find(|spec| spec.name == name) else {
        return Err(format!(
            "unknown action '{name}'; run 'graphene ctl --help' for the list"
        ));
    };
    if options.iter().any(|option| is_help(option)) {
        return Ok(Invocation::Help(action_help(spec)));
    }
    let mut target = Target {
        // Empty in a pane that is not on the server; anything else than an id was not
        // set by Graphene.
        current: env
            .pane
            .as_ref()
            .and_then(|pane| Uuid::parse_str(pane).ok()),
        ..Target::default()
    };
    let mut json = false;
    let mut options = options.iter();
    while let Some(option) = options.next() {
        let mut value = || {
            options
                .next()
                .ok_or_else(|| format!("{option} requires a value"))
        };
        match option.as_str() {
            "--json" => json = true,
            "--window" => set_id(&mut target.window, option, value()?)?,
            "--tab" => set_id(&mut target.tab, option, value()?)?,
            "--pane" => set_id(&mut target.pane, option, value()?)?,
            "--match" => target.filters.push(filter(value()?, env.home.as_deref())?),
            _ => {
                return Err(format!(
                    "unknown argument '{option}'; run 'graphene ctl {name} --help' for the options"
                ));
            }
        }
    }
    Ok(Invocation::Run {
        action: spec.action.clone(),
        target,
        json,
    })
}

fn is_help(arg: &str) -> bool {
    arg == "--help" || arg == "-h"
}

/// Reads the id `value` of `option` into `id`.
fn set_id(id: &mut Option<Uuid>, option: &str, value: &str) -> Result<(), String> {
    if id.is_some() {
        return Err(format!("{option} is given twice"));
    }
    *id = Some(Uuid::parse_str(value).map_err(|_| {
        format!("{option} requires an id as 'graphene ctl list' shows it, not '{value}'")
    })?);
    Ok(())
}

/// Reads the `--match` condition `text`.
fn filter(text: &str, home: Option<&str>) -> Result<Filter, String> {
    let usage = || {
        format!(
            "--match requires title:<text>, cwd:<text>, cmd:<text> or kind:<kind>, not '{text}'"
        )
    };
    let (by, value) = text.split_once(':').ok_or_else(usage)?;
    if value.is_empty() {
        return Err(usage());
    }
    match by {
        "title" => Ok(Filter::Title(value.to_owned())),
        "cwd" => Ok(Filter::Cwd(expand_home(value, home))),
        "cmd" => Ok(Filter::Cmd(value.to_owned())),
        "kind" => match value {
            "normal" => Ok(Filter::Kind(Kind::Normal)),
            "quick" => Ok(Filter::Kind(Kind::Quick)),
            _ => Err(format!("unknown kind '{value}': expected normal or quick")),
        },
        _ => Err(usage()),
    }
}

/// `path` with a leading `~` replaced by `home`.
fn expand_home(path: &str, home: Option<&str>) -> String {
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            format!("{home}{rest}")
        }
        _ => path.to_owned(),
    }
}

/// What to print for `reply`, with its last line break.
pub fn output(reply: Reply, json: bool) -> String {
    let snapshot = match reply {
        Reply::Windows(snapshot) => snapshot,
        // Never sent to the command: the server asks it to the windows.
        Reply::Described(window) => Snapshot {
            windows: vec![window],
        },
    };
    if json {
        to_json(&snapshot)
    } else {
        tree(&snapshot)
    }
}

#[expect(
    clippy::expect_used,
    reason = "a snapshot only holds types that serialize to JSON"
)]
fn to_json(snapshot: &Snapshot) -> String {
    let mut text = serde_json::to_string_pretty(snapshot).expect("the snapshot serializes");
    text.push('\n');
    text
}

/// `text` without the control characters a program may have put in it, which would act
/// on the terminal that shows it.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The windows of `snapshot` as a tree, one line per window, tab and pane.
fn tree(snapshot: &Snapshot) -> String {
    let mut text = String::new();
    for window in &snapshot.windows {
        line(
            &mut text,
            "",
            "window",
            window.id,
            &window.title,
            &window_marks(window),
        );
        for (index, tab) in window.tabs.iter().enumerate() {
            let last_tab = index + 1 == window.tabs.len();
            let marks: &[&str] = if tab.active { &["active"] } else { &[] };
            line(
                &mut text,
                branch(last_tab),
                "tab",
                tab.id,
                &tab.title,
                marks,
            );
            for (index, pane) in tab.panes.iter().enumerate() {
                let prefix = format!(
                    "{}{}",
                    if last_tab { "   " } else { "│  " },
                    branch(index + 1 == tab.panes.len())
                );
                let marks: &[&str] = if pane.active { &["active"] } else { &[] };
                line(
                    &mut text,
                    &prefix,
                    "pane",
                    pane.id,
                    &pane_details(pane),
                    marks,
                );
            }
        }
    }
    text
}

fn branch(last: bool) -> &'static str {
    if last { "└─ " } else { "├─ " }
}

/// Adds the line of one window, tab or pane to `text`.
fn line(text: &mut String, prefix: &str, what: &str, id: Uuid, title: &str, marks: &[&str]) {
    text.push_str(prefix);
    text.push_str(what);
    text.push(' ');
    text.push_str(&id.to_string());
    let title = printable(title);
    if !title.is_empty() {
        text.push_str("  ");
        text.push_str(&title);
    }
    if !marks.is_empty() {
        text.push_str(&format!("  [{}]", marks.join(", ")));
    }
    text.push('\n');
}

/// The title of a pane, then its directory and command as `--match` takes them.
fn pane_details(pane: &PaneInfo) -> String {
    let mut details = vec![pane.title.clone()];
    details.extend(pane.cwd.as_ref().map(|cwd| format!("cwd:{cwd}")));
    details.extend(
        pane.command
            .as_ref()
            .map(|command| format!("cmd:{command}")),
    );
    details.retain(|detail| !detail.is_empty());
    details.join("  ")
}

fn window_marks(window: &WindowInfo) -> Vec<&'static str> {
    [
        (window.kind == Kind::Quick, "quick terminal"),
        (window.focused, "focused"),
        (!window.attached, "detached"),
        (!window.controllable, "too old to be controlled"),
        (!window.responding, "not responding"),
    ]
    .into_iter()
    .filter_map(|(shown, mark)| shown.then_some(mark))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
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
        };
        parse(&args, &env)
    }

    fn list(target: Target, json: bool) -> Result<Invocation, String> {
        Ok(Invocation::Run {
            action: Action::List,
            target,
            json,
        })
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
            assert!(text.contains("--match"));
        }
        assert!(general.lines().all(|line| line.chars().count() <= 90));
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
        let silent = WindowInfo {
            id: Uuid::from_u128(10),
            attached: true,
            controllable: true,
            ..WindowInfo::default()
        };
        Snapshot {
            windows: vec![shown, kept, silent],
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
    }
}
