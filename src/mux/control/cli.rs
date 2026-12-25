//! The command line of `graphene ctl`: its arguments, its help and what it prints.
//! Pure, apart from the environment read by [`Env::current`].

use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::events::{Change, Event, EventKind};
use super::{
    Action, BlockStatus, BlockText, Created, Filter, Kind, PANE_ID_VAR, PaneInfo, PaneLaunch,
    Reply, Share, Snapshot, SplitSide, Target, TextRange, WindowInfo,
};
use crate::input::keybindings::Shortcut;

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
        /// The text of [`Action::SendText`] is read from the standard input.
        stdin: bool,
    },
}

/// What the arguments are read with.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// The home directory, for `~` in `--match cwd:`.
    pub home: Option<String>,
    /// [`PANE_ID_VAR`].
    pub pane: Option<String>,
    /// The current directory, which a relative `--cwd` starts from.
    pub cwd: Option<PathBuf>,
}

impl Env {
    pub fn current() -> Self {
        Self {
            home: std::env::var("HOME").ok(),
            pane: std::env::var(PANE_ID_VAR).ok(),
            // Without one, a relative `--cwd` is refused.
            cwd: std::env::current_dir().ok(),
        }
    }
}

/// An action of the command line.
struct ActionSpec {
    verb: Verb,
    name: &'static str,
    /// What follows the name in the usage line.
    usage: &'static str,
    /// One line for the help of `graphene ctl`.
    summary: &'static str,
    /// What follows the usage line in the help of the action.
    help: &'static str,
}

/// The actions of [`ACTIONS`], which tell the arguments they take in [`Extras::action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verb {
    List,
    NewWindow,
    NewTab,
    OpenLayout,
    Split,
    Close,
    Focus,
    SendText,
    SendKey,
    GetText,
    Show,
    Hide,
    Watch,
}

impl Verb {
    /// Whether it applies to something that exists.
    fn takes_target(self) -> bool {
        !matches!(self, Self::NewWindow | Self::Watch)
    }
}

const ACTIONS: [ActionSpec; 13] = [
    ActionSpec {
        verb: Verb::List,
        name: "list",
        usage: "[target] [options]",
        summary: "List the windows, tabs and panes with their ids",
        help: "\
Lists the windows, tabs and panes with their ids, titles, directories and running
commands. With a target, only what matches is listed.
",
    },
    ActionSpec {
        verb: Verb::NewWindow,
        name: "new-window",
        usage: "[options] [-- <program> [args...]]",
        summary: "Open a window, and print its ids",
        help: "\
Opens a window and prints the ids of the window, its tab and its pane, starting Graphene
if needed. The pane runs <program>, else the one of its profile or your shell. With
--layout, prints the ids of all the tabs and panes of the layout.

  --cwd <folder>       Start in <folder>
  --title <text>       Name the tab <text>
  --profile <name>     Use the profile <name>; --cwd and <program> win over its own
  --layout <name>      Open the tabs of the layout <name>; only --cwd goes with it, for
                       its panes without a folder
",
    },
    ActionSpec {
        verb: Verb::NewTab,
        name: "new-tab",
        usage: "[target] [options] [-- <program> [args...]]",
        summary: "Open a tab in a window, and print its ids",
        help: "\
Opens a tab in the target window and prints the ids of the window, the tab and its pane.
The pane runs <program>, else the one of its profile or your shell. When no window is
open and no target is given, opens a window.

  --cwd <folder>       Start in <folder>
  --title <text>       Name the tab <text>
  --profile <name>     Use the profile <name>; --cwd and <program> win over its own
",
    },
    ActionSpec {
        verb: Verb::OpenLayout,
        name: "open-layout",
        usage: "[target] [options] [--] <name>",
        summary: "Open the tabs of a layout in a window, and print their ids",
        help: "\
Opens the tabs of the layout <name> after those of the target window, and prints the ids
of the window and of all the tabs and panes opened. When no window is open and no target
is given, opens a window.
",
    },
    ActionSpec {
        verb: Verb::Split,
        name: "split",
        usage: "[target] [options] [-- <program> [args...]]",
        summary: "Split a pane in two, and print the ids of the new one",
        help: "\
Splits the target pane and prints the ids of the window, the tab and the new pane. The
new pane runs <program>, else the one of its profile or your shell.

  --direction <side>   Put the new pane on the right (right, the default) or below (down)
  --ratio <number>     Give the new pane this part of the split one, between 0 and 1
                       (0.5 by default)
  --cwd <folder>       Start in <folder>
  --profile <name>     Use the profile <name>; --cwd and <program> win over its own
",
    },
    ActionSpec {
        verb: Verb::Close,
        name: "close",
        usage: "[target] [options]",
        summary: "Close a pane, a tab or a window",
        help: "\
Closes the target without asking, even while a program runs in it: the window of
--window, the tab of --tab, else a pane. A window keeps its programs in the background
only when window.on_close is \"keep\"; what is closed in a detached window stops.
",
    },
    ActionSpec {
        verb: Verb::Focus,
        name: "focus",
        usage: "[target] [options]",
        summary: "Give the focus to a pane, a tab or a window",
        help: "\
Shows the target and gives it the focus: the window of --window, the tab of --tab, else a
pane. Under Wayland, the desktop may leave the window behind the others.
",
    },
    ActionSpec {
        verb: Verb::SendText,
        name: "send-text",
        usage: "[target] [options] [--] <text>",
        summary: "Type a text in a pane",
        help: "\
Types <text> in the target pane, as is. A line break presses Enter: without one, the shell
waits with the text at its prompt.

  --stdin              Type what the standard input holds instead of <text>
",
    },
    ActionSpec {
        verb: Verb::SendKey,
        name: "send-key",
        usage: "[target] [options] [--] <key>...",
        summary: "Press keys in a pane",
        help: "\
Presses each <key> in the target pane, in order. A key is written as in the keyboard
shortcuts of the configuration: enter, escape, up, f5, ctrl+c, alt+shift+x.
",
    },
    ActionSpec {
        verb: Verb::GetText,
        name: "get-text",
        usage: "[target] [options]",
        summary: "Print the text of a pane",
        help: "\
Prints the text of the target pane: its screen, or what one of these options asks for.

  --screen             The last lines, as many as the screen has (the default)
  --history            Everything the pane keeps, folded blocks included
  --block <number>     A finished command: its command line, its output and its exit code;
                       1 is the last one, 2 the one before
  --ansi               Keep the colors and the text attributes, as ANSI sequences
",
    },
    ActionSpec {
        verb: Verb::Show,
        name: "show",
        usage: "[target] [options]",
        summary: "Show the quick terminal, or open a detached window again",
        help: "\
Opens the target window again when it is detached, with its programs still running. Does
nothing to a window already open. With --match kind:quick, shows the quick terminal,
starting it if needed; one already shown stays so and takes the focus.
",
    },
    ActionSpec {
        verb: Verb::Hide,
        name: "hide",
        usage: "[target] [options]",
        summary: "Hide the quick terminal",
        help: "\
Hides the quick terminal, whose programs go on: --match kind:quick designates it. Does
nothing when it is already hidden. No other window can be hidden.
",
    },
    ActionSpec {
        verb: Verb::Watch,
        name: "watch",
        usage: "[options]",
        summary: "Print what happens in the windows, as it happens",
        help: "\
Prints a line for each event, until you stop it with Ctrl+C or Graphene stops. With
--json, each line is a JSON object.

  --event <type>       Only print the events of this type; repeat it for several:
                         window-opened, window-detached, window-closed
                         tab-opened, tab-closed
                         pane-opened, pane-closed
                         pane-exited       a program ended, with its exit code
                         command-finished  a command ended, with its exit code
                         focus-changed     another pane has the keyboard focus
",
    },
];

/// The options of the actions that take a target.
const TARGET: &str = "\
Target:
  --window <id>        The window <id>
  --tab <id>           The tab <id>
  --pane <id>          The pane <id>
  --match <filter>     What matches <filter>; with several, what matches them all:
                         title:<text>  in the title of the pane or its tab
                         cwd:<text>    in the directory of the pane (~ for home)
                         cmd:<text>    in the command running in the pane
                         kind:quick    the quick terminal (kind:normal: the others)

";

/// The options every action takes.
const OPTIONS: &str = "\
Options:
  --json               Print JSON, for scripts
  -h, --help           Print this help and exit
";

/// The end of the help of `graphene ctl`.
const EXIT_CODES: &str = "\
Exit codes:
  0  done
  1  refused: nothing matches, several targets match, the action cannot be done
  2  wrong arguments
  3  no Graphene server runs, or it ended while its events were watched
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
    text.push_str(TARGET);
    text.push_str(OPTIONS);
    text.push('\n');
    text.push_str(EXIT_CODES);
    text
}

/// The help of the action `spec`.
fn action_help(spec: &ActionSpec) -> String {
    let target = if spec.verb.takes_target() { TARGET } else { "" };
    format!(
        "Usage: graphene ctl {} {}\n\n{}\n{target}{OPTIONS}",
        spec.name, spec.usage, spec.help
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
    // What follows `--` is a program or a text, whatever it looks like.
    let (options, words) = match options.iter().position(|option| option == "--") {
        Some(end) => (&options[..end], Some(&options[end + 1..])),
        None => (options, None),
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
    let mut extras = Extras::default();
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
            _ if extras.read(spec.verb, option, value, env)? => {}
            _ => return Err(unknown_argument(option, name)),
        }
    }
    if !spec.verb.takes_target() && target.is_explicit() {
        return Err(format!("{name} takes no target"));
    }
    if let Some(words) = words {
        if !matches!(
            spec.verb,
            Verb::NewWindow
                | Verb::NewTab
                | Verb::OpenLayout
                | Verb::Split
                | Verb::SendText
                | Verb::SendKey
        ) {
            return Err(unknown_argument("--", name));
        }
        extras.words.extend_from_slice(words);
        if extras.words.is_empty() {
            return Err(format!("nothing follows '--' in {name}"));
        }
    }
    let stdin = extras.stdin;
    Ok(Invocation::Run {
        action: extras.action(spec.verb)?,
        target,
        json,
        stdin,
    })
}

fn unknown_argument(argument: &str, action: &str) -> String {
    format!("unknown argument '{argument}'; run 'graphene ctl {action} --help' for the options")
}

/// The arguments that only some actions take.
#[derive(Debug, Default)]
struct Extras {
    cwd: Option<String>,
    title: Option<String>,
    profile: Option<String>,
    layout: Option<String>,
    side: SplitSide,
    share: Share,
    stdin: bool,
    range: Option<TextRange>,
    ansi: bool,
    events: Vec<EventKind>,
    /// The program, the text, the keys or the name of the layout.
    words: Vec<String>,
}

impl Extras {
    /// Reads `option` of the action `verb`, whose value comes from `value`. `false` when
    /// the action does not take it.
    fn read<'a>(
        &mut self,
        verb: Verb,
        option: &str,
        value: impl FnOnce() -> Result<&'a String, String>,
        env: &Env,
    ) -> Result<bool, String> {
        match (verb, option) {
            (Verb::NewWindow | Verb::NewTab | Verb::Split, "--cwd") => {
                self.cwd = Some(directory(value()?, env.cwd.as_deref())?);
            }
            (Verb::NewWindow | Verb::NewTab, "--title") => {
                self.title = Some(value()?.clone());
            }
            (Verb::NewWindow | Verb::NewTab | Verb::Split, "--profile") => {
                self.profile = Some(value()?.clone());
            }
            (Verb::NewWindow, "--layout") => self.layout = Some(value()?.clone()),
            (Verb::Split, "--direction") => {
                self.side = match value()?.as_str() {
                    "right" => SplitSide::Right,
                    "down" => SplitSide::Down,
                    other => {
                        return Err(format!("--direction requires right or down, not '{other}'"));
                    }
                }
            }
            (Verb::Split, "--ratio") => {
                let text = value()?;
                self.share = Share::parse(text).ok_or_else(|| {
                    format!("--ratio requires a number between 0 and 1, not '{text}'")
                })?;
            }
            (Verb::SendText, "--stdin") => self.stdin = true,
            (Verb::GetText, "--screen") => self.set_range(TextRange::Screen)?,
            (Verb::GetText, "--history") => self.set_range(TextRange::History)?,
            (Verb::GetText, "--block") => {
                let text = value()?;
                let number = text.parse().ok().filter(|number| *number > 0);
                let number = number.ok_or_else(|| {
                    format!("--block requires a number from 1, the last block, not '{text}'")
                })?;
                self.set_range(TextRange::Block { number })?;
            }
            (Verb::GetText, "--ansi") => self.ansi = true,
            (Verb::Watch, "--event") => {
                let name = value()?;
                self.events.push(EventKind::parse(name).ok_or_else(|| {
                    let names = EventKind::ALL.map(EventKind::name).join(", ");
                    format!("unknown event '{name}': expected one of {names}")
                })?);
            }
            (Verb::SendText | Verb::SendKey | Verb::OpenLayout, word)
                if !word.starts_with('-') || word == "-" =>
            {
                self.words.push(word.to_owned());
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn set_range(&mut self, range: TextRange) -> Result<(), String> {
        if self.range.is_some() {
            return Err("get-text takes one of --screen, --history and --block".to_owned());
        }
        self.range = Some(range);
        Ok(())
    }

    /// The action `verb` with these arguments.
    fn action(mut self, verb: Verb) -> Result<Action, String> {
        let command = (!self.words.is_empty()).then(|| self.words.clone());
        let launch = PaneLaunch {
            profile: self.profile,
            cwd: self.cwd,
            command,
        };
        Ok(match verb {
            Verb::List => Action::List,
            Verb::NewWindow => {
                // The layout says all this for each of its panes.
                let excluded = [
                    (self.title.is_some(), "--title"),
                    (launch.profile.is_some(), "--profile"),
                    (launch.command.is_some(), "a program"),
                ];
                if self.layout.is_some()
                    && let Some((_, what)) = excluded.iter().find(|(given, _)| *given)
                {
                    return Err(format!("--layout cannot be combined with {what}"));
                }
                Action::NewWindow {
                    title: self.title,
                    layout: self.layout,
                    launch,
                }
            }
            Verb::NewTab => Action::NewTab {
                title: self.title,
                launch,
            },
            Verb::OpenLayout => match self.words.len() {
                0 => return Err("open-layout requires the name of a layout".to_owned()),
                1 => Action::OpenLayout {
                    name: self.words.remove(0),
                },
                _ => {
                    return Err("open-layout takes a single name: put it between quotes".to_owned());
                }
            },
            Verb::Split => Action::Split {
                side: self.side,
                share: self.share,
                launch,
            },
            Verb::Close => Action::Close,
            Verb::Focus => Action::Focus,
            Verb::SendText => {
                let text = match (self.words.len(), self.stdin) {
                    (0, true) => String::new(),
                    (1, false) => self.words.remove(0),
                    (0, false) => return Err("send-text requires a text, or --stdin".to_owned()),
                    (_, true) => {
                        return Err("send-text takes a text or --stdin, not both".to_owned());
                    }
                    (_, false) => {
                        return Err(
                            "send-text takes a single text: put it between quotes".to_owned()
                        );
                    }
                };
                Action::SendText { text }
            }
            Verb::SendKey => {
                if self.words.is_empty() {
                    return Err("send-key requires a key, such as enter or ctrl+c".to_owned());
                }
                if let Some(key) = self.words.iter().find(|key| Shortcut::parse(key).is_err()) {
                    return Err(format!(
                        "unknown key '{key}': expected a key such as a, enter, f5 or ctrl+c"
                    ));
                }
                Action::SendKey { keys: self.words }
            }
            Verb::GetText => Action::GetText {
                range: self.range.unwrap_or_default(),
                ansi: self.ansi,
            },
            Verb::Show => Action::Show,
            Verb::Hide => Action::Hide,
            Verb::Watch => Action::Watch {
                events: self.events,
            },
        })
    }
}

/// The absolute path of the folder `path` given on the command line, from `base`.
fn directory(path: &str, base: Option<&Path>) -> Result<String, String> {
    if path.is_empty() {
        return Err("--cwd requires a folder".to_owned());
    }
    let path = Path::new(path);
    let absolute = match base {
        Some(base) => base.join(path),
        None if path.is_absolute() => path.to_owned(),
        None => return Err("--cwd requires an absolute folder here".to_owned()),
    };
    // Rebuilt from its components: without the `.` ones.
    absolute
        .components()
        .collect::<PathBuf>()
        .into_os_string()
        .into_string()
        .map_err(|path| format!("--cwd: {} is not valid UTF-8", path.display()))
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
    match reply {
        Reply::Windows(snapshot) if json => to_json(&snapshot),
        Reply::Windows(snapshot) => tree(&snapshot),
        Reply::Created(created) if json => to_json(&created),
        Reply::Created(created) => created_lines(&created),
        Reply::Focused(focused) if json => to_json(&focused),
        Reply::Focused(focused) if focused.raised => String::new(),
        Reply::Focused(_) => "the desktop may have left the window behind the others\n".to_owned(),
        Reply::Text { text } if json => to_json(&serde_json::json!({ "text": text })),
        Reply::Text { text } => lines(&text),
        Reply::Block(block) if json => to_json(&block),
        Reply::Block(block) => block_lines(&block),
        // The server asks the windows for the first one, and never forwards it; the
        // client answers the next three itself.
        Reply::Described(_)
        | Reply::Open { .. }
        | Reply::Attach { .. }
        | Reply::StartQuick
        | Reply::Done => if json { "{}\n" } else { "" }.to_owned(),
    }
}

/// The ids of what was created, one on each line: the panes after their tab.
fn created_lines(created: &Created) -> String {
    let mut text = format!("window {}\n", created.window);
    let mut add = |tab: Uuid, panes: &[Uuid]| {
        text.push_str(&format!("tab {tab}\n"));
        for pane in panes {
            text.push_str(&format!("pane {pane}\n"));
        }
    };
    if created.tabs.is_empty() {
        add(created.tab, &[created.pane]);
    }
    for tab in &created.tabs {
        add(tab.tab, &tab.panes);
    }
    text
}

/// The line to print for `event`, with its line break.
pub fn event_line(event: &Event, json: bool) -> String {
    let mut line = if json {
        #[expect(
            clippy::expect_used,
            reason = "the events only hold types that serialize to JSON"
        )]
        serde_json::to_string(event).expect("the event serializes")
    } else {
        readable_event(event)
    };
    line.push('\n');
    line
}

/// The type of `event`, the ids it is about, then its details.
fn readable_event(event: &Event) -> String {
    let (tab, pane) = match event.change {
        Change::TabOpened { tab } | Change::TabClosed { tab } => (Some(tab), None),
        Change::PaneOpened { tab, pane }
        | Change::PaneClosed { tab, pane }
        | Change::CommandFinished { tab, pane, .. }
        | Change::FocusChanged { tab, pane } => (Some(tab), Some(pane)),
        Change::PaneExited { pane, .. } => (None, Some(pane)),
        Change::WindowOpened | Change::WindowDetached | Change::WindowClosed | Change::Unknown => {
            (None, None)
        }
    };
    let mut parts = vec![
        event
            .change
            .kind()
            .map_or("unknown", EventKind::name)
            .to_owned(),
        format!("window {}", event.window),
    ];
    parts.extend(tab.map(|tab| format!("tab {tab}")));
    parts.extend(pane.map(|pane| format!("pane {pane}")));
    match &event.change {
        Change::PaneExited { exit_code, .. } => parts.push(match exit_code {
            Some(code) => format!("[exit code {code}]"),
            None => "[ended by a signal]".to_owned(),
        }),
        Change::CommandFinished {
            command,
            exit_code,
            duration_ms,
            ..
        } => {
            parts.push(match exit_code {
                Some(code) => format!("[exit code {code}]"),
                None => "[unknown exit code]".to_owned(),
            });
            parts.push(format!("{:.1}s", *duration_ms as f64 / 1000.0));
            if !command.is_empty() {
                parts.push(printable(command));
            }
        }
        _ => {}
    }
    parts.join("  ")
}

/// `text` with its last line break, nothing for an empty one.
fn lines(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{text}\n")
    }
}

/// The command of `block`, its output, then how it ended.
fn block_lines(block: &BlockText) -> String {
    let status = match (block.status, block.exit_code) {
        (_, Some(code)) => format!("exit code {code}"),
        (BlockStatus::Cancelled, None) => "cancelled".to_owned(),
        (BlockStatus::Empty, None) => "no command".to_owned(),
        (_, None) => "unknown exit code".to_owned(),
    };
    let command = block.command.as_deref().unwrap_or_default();
    format!("{}{}[{status}]\n", lines(command), lines(&block.output))
}

#[expect(
    clippy::expect_used,
    reason = "the answers only hold types that serialize to JSON"
)]
fn to_json(answer: &impl serde::Serialize) -> String {
    let mut text = serde_json::to_string_pretty(answer).expect("the answer serializes");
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
        (window.hidden, "hidden"),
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
            text.starts_with(
                "command-finished  window 1  tab 2  pane 3  [exit code 2]  1.2s  echo a"
            ),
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
        let json =
            |reply| -> serde_json::Value { serde_json::from_str(&output(reply, true)).unwrap() };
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
}
