use std::path::PathBuf;

use graphene::{ControlLaunch, CtlInvocation, GridSize, Program, RestartOutcome, cli_output};

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let command = match command(&args) {
        Ok(command) => command,
        Err(error) => {
            cli_output::eprintln(format_args!("graphene: {error}"));
            std::process::exit(2);
        }
    };
    dispatch(command)
}

/// Runs `command`.
fn dispatch(command: Command) -> anyhow::Result<()> {
    match command {
        Command::Help => {
            cli_output::print(format_args!("{HELP}"));
            Ok(())
        }
        Command::Version => {
            cli_output::println(format_args!("graphene {}", graphene::VERSION));
            Ok(())
        }
        Command::Ctl(invocation) => match graphene::ctl(invocation) {
            Ok(text) => Ok(cli_output::write(&text)?),
            Err(failure) => {
                cli_output::eprintln(format_args!("graphene: {failure}"));
                std::process::exit(failure.exit_code())
            }
        },
        Command::PruneConfig { yes } => {
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .init();
            graphene::prune_config(yes)
        }
        Command::QuickToggle => client_result(graphene::quick_toggle()),
        Command::QuickQuit => client_result(graphene::quick_quit()),
        Command::Restart => match restart_next(graphene::restart()) {
            Ok(Some(next)) => dispatch(next),
            Ok(None) => Ok(()),
            Err(message) => client_result(Err(message)),
        },
        Command::Quick {
            hidden,
            show,
            restore_session,
            attach,
        } => {
            graphene::start_perf_clock();
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .init();
            match graphene::run_quick(hidden, show, restore_session, attach)? {
                0 => Ok(()),
                code => {
                    if let Some(message) = graphene::quick_exit_message(code) {
                        cli_output::eprintln(format_args!("graphene: {message}"));
                    }
                    std::process::exit(code)
                }
            }
        }
        Command::Mux { resume } => {
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .init();
            graphene::run_mux(resume)
        }
        Command::Run {
            program,
            grid,
            no_restore,
            restore_session,
            attach,
            layout,
            control,
        } => {
            graphene::start_perf_clock();
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .init();
            graphene::run(
                program,
                grid,
                no_restore,
                restore_session,
                attach,
                layout,
                control,
            )
        }
    }
}

/// What follows `--restart` once the server answered: nothing when it handed over (the
/// windows follow it by themselves), an ordinary launch when no server runs, or the
/// error to print.
fn restart_next(result: Result<RestartOutcome, String>) -> Result<Option<Command>, String> {
    match result? {
        RestartOutcome::Done => Ok(None),
        RestartOutcome::NoServer => Ok(Some(Command::Run {
            program: None,
            grid: GridSize::default(),
            no_restore: false,
            restore_session: None,
            attach: None,
            layout: None,
            control: None,
        })),
    }
}

/// Prints the error of a command sent to the quick terminal, and exits with `1`.
fn client_result(result: Result<(), String>) -> anyhow::Result<()> {
    if let Err(message) = result {
        cli_output::eprintln(format_args!("graphene: {message}"));
        std::process::exit(1);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Command {
    /// Prints the command line help.
    Help,
    Version,
    /// Drives the running Graphene (`graphene ctl <action>`), without opening a window.
    Ctl(CtlInvocation),
    PruneConfig {
        yes: bool,
    },
    /// Restarts the multiplexing server on the installed binary (`--restart`), every
    /// window following it; an ordinary launch when no server runs.
    Restart,
    /// Shows or hides the quick terminal, starting it when it does not run.
    QuickToggle,
    /// Quits the quick terminal when it runs.
    QuickQuit,
    /// Runs the resident quick terminal process (internal, started by `QuickToggle`),
    /// its window hidden until a command shows it when `hidden`. With `show` (`--show`,
    /// internal, left out of the help), one that runs already is shown, not toggled.
    /// `restore_session` and `attach` are the window it reopens, as for `Run`.
    Quick {
        hidden: bool,
        show: bool,
        restore_session: Option<PathBuf>,
        attach: Option<u64>,
    },
    /// Runs the multiplexing server that keeps the panes of every window (internal,
    /// started by the windows, left out of the help). `resume` (`--resume <fd>`,
    /// internal) is the descriptor of the state handed over by the server this one
    /// replaces in the same process.
    Mux {
        resume: Option<i32>,
    },
    /// Opens the window; its first pane runs `program` instead of the shell when given
    /// (and stays open once it ends with `-E`), and the window is sized to `grid` when it sets a dimension. With `no_restore`
    /// (`--no-restore`), the window stays out of the saved session. `restore_session`
    /// (`--restore-session <file>`, internal) is a saved window handed over by the
    /// launch that restored the session, reopened by this one. `attach` (`--attach
    /// <window>`, internal, left out of the help) is a detached window of the
    /// multiplexing server handed over by the launch that took back the most recent one;
    /// nothing opens when it is gone or already taken back. `layout` (`--layout <name>`)
    /// is the layout the window opens, instead of what `window.startup` says. `control`
    /// (`--control-token <id>` and `--control-start <json>`, internal, left out of the
    /// help) is what the `graphene ctl` that started this window asked.
    Run {
        program: Option<Program>,
        grid: GridSize,
        no_restore: bool,
        restore_session: Option<PathBuf>,
        attach: Option<u64>,
        layout: Option<String>,
        control: Option<ControlLaunch>,
    },
}

/// Command line help, printed by `--help` and `-h`.
const HELP: &str = "\
Usage: graphene [options] [-e|-E <program> [args...]]
       graphene ctl <action> [target] [options]

Commands:
  ctl                       Drive the running Graphene: list, open, focus and close its
                            windows, tabs and panes, type in them, watch
                            what happens. See `graphene ctl --help`.

Options:
  --columns <n>             Size the window to <n> columns
  --lines <n>               Size the window to <n> lines
  --no-restore              Open a new window outside the saved session
  --layout <name>           Open the layout <name> (not with -e, -E, --quick nor
                            --restore-session)
  --restore-session <file>  Reopen the window saved in <file>
  --quick-toggle            Show or hide the quick terminal, starting it if needed
  --quick-quit              Quit the quick terminal if it runs
  --restart                 Restart the server on the installed version, keeping
                            programs and windows (cannot be combined with options)
  --quick                   Run the quick terminal
  --hidden                  With --quick, start with the window hidden
  --prune-config            Remove unknown settings from the configuration file
  --yes                     With --prune-config, apply without asking
  --version                 Print the version and exit
  -h, --help                Print this help and exit

Running a program:
  -e <program> [args...]    Run <program> in the first pane instead of the shell.
                            -e must come last: every argument after it, options
                            included, is passed to <program>, not to graphene.
                            Example: `graphene -e vim --help` runs `vim --help`.
  -E <program> [args...]    Like -e, but the window stays open once <program> ends,
                            showing its output until a key is pressed.
                            Example: `graphene -E ls -la`.
";

/// Options without a value.
const FLAGS: [&str; 9] = [
    "--version",
    "--prune-config",
    "--yes",
    "--quick-toggle",
    "--quick-quit",
    "--restart",
    "--quick",
    "--hidden",
    "--no-restore",
];

/// Internal options without a value, left out of the help.
const HIDDEN: [&str; 2] = ["--mux", "--show"];

/// Options followed by a value, checked by `count` and `value`.
const VALUED: [&str; 4] = ["--columns", "--lines", "--restore-session", "--layout"];

/// Internal options followed by a value, left out of the help.
const HIDDEN_VALUED: [&str; 4] = [
    "--attach",
    "--resume",
    ControlLaunch::TOKEN_OPTION,
    ControlLaunch::START_OPTION,
];

/// Parses the arguments. `-e` (or `-E`, which keeps the window open once the program
/// ends) takes every following argument as the program and its arguments, so options
/// after it belong to the program; the first of `-e` and `-E` wins. `--help` wins over every other
/// option, and any argument before `-e` that is not an option is an error. `ctl` as the
/// first argument is a command with arguments of its own.
fn command(args: &[String]) -> Result<Command, String> {
    if let Some((first, rest)) = args.split_first()
        && first == "ctl"
    {
        return graphene::parse_ctl(rest).map(Command::Ctl);
    }
    let (options, program) = match args.iter().position(|arg| arg == "-e" || arg == "-E") {
        Some(index) => {
            let option = &args[index];
            let program = &args[index + 1..];
            if program.is_empty() {
                return Err(format!("{option} requires a program to run"));
            }
            let program = Program {
                argv: program.to_vec(),
                hold: option == "-E",
            };
            (&args[..index], Some(program))
        }
        None => (args, None),
    };
    if options.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Command::Help);
    }
    let mut walk = options.iter();
    while let Some(arg) = walk.next() {
        if VALUED.contains(&arg.as_str()) || HIDDEN_VALUED.contains(&arg.as_str()) {
            walk.next();
        } else if !FLAGS.contains(&arg.as_str()) && !HIDDEN.contains(&arg.as_str()) {
            return Err(format!(
                "unknown argument '{arg}'; run 'graphene --help' for the options"
            ));
        }
    }
    if options.iter().any(|arg| arg == "--restart") {
        return if options.len() == 1 && program.is_none() {
            Ok(Command::Restart)
        } else {
            Err("--restart cannot be combined with other options".to_owned())
        };
    }
    let layout = layout(options)?;
    if layout.is_some()
        && (program.is_some()
            || options
                .iter()
                .any(|arg| arg == "--quick" || arg == "--restore-session"))
    {
        return Err("--layout cannot be combined with -e, -E, --quick or --restore-session".into());
    }
    Ok(if options.iter().any(|arg| arg == "--version") {
        Command::Version
    } else if options.iter().any(|arg| arg == "--mux") {
        Command::Mux {
            resume: handoff(options)?,
        }
    } else if options.iter().any(|arg| arg == "--prune-config") {
        Command::PruneConfig {
            yes: options.iter().any(|arg| arg == "--yes"),
        }
    } else if options.iter().any(|arg| arg == "--quick-toggle") {
        Command::QuickToggle
    } else if options.iter().any(|arg| arg == "--quick-quit") {
        Command::QuickQuit
    } else if options.iter().any(|arg| arg == "--quick") {
        Command::Quick {
            hidden: options.iter().any(|arg| arg == "--hidden"),
            show: options.iter().any(|arg| arg == "--show"),
            restore_session: session_file(options)?,
            attach: window(options)?,
        }
    } else {
        Command::Run {
            program,
            grid: GridSize {
                columns: count(options, "--columns").map_err(str::to_owned)?,
                lines: count(options, "--lines").map_err(str::to_owned)?,
            },
            no_restore: options.iter().any(|arg| arg == "--no-restore"),
            restore_session: session_file(options)?,
            attach: window(options)?,
            layout,
            control: control(options)?,
        }
    })
}

/// The layout given to `--layout`.
fn layout(options: &[String]) -> Result<Option<String>, String> {
    let Some(index) = options.iter().position(|arg| arg == "--layout") else {
        return Ok(None);
    };
    match options.get(index + 1) {
        Some(name) if !name.starts_with('-') => Ok(Some(name.clone())),
        _ => Err("--layout requires the name of a layout".to_owned()),
    }
}

/// Value of the option `name`, given as the next argument.
fn value<'a>(options: &'a [String], name: &str) -> Result<Option<&'a str>, &'static str> {
    let Some(index) = options.iter().position(|arg| arg == name) else {
        return Ok(None);
    };
    match options.get(index + 1) {
        Some(value) if !value.starts_with('-') => Ok(Some(value)),
        _ => Err("--restore-session requires a file"),
    }
}

/// The saved window given to `--restore-session`.
fn session_file(options: &[String]) -> Result<Option<PathBuf>, String> {
    let file = value(options, "--restore-session")?;
    Ok(file.map(PathBuf::from))
}

/// The detached window given to `--attach`, its id as the next argument.
fn window(options: &[String]) -> Result<Option<u64>, String> {
    let Some(index) = options.iter().position(|arg| arg == "--attach") else {
        return Ok(None);
    };
    match options.get(index + 1).map(|value| value.parse::<u64>()) {
        Some(Ok(window)) => Ok(Some(window)),
        _ => Err("--attach requires a window number".to_owned()),
    }
}

/// What the `graphene ctl` that started this window asked, given to `--control-token` and
/// `--control-start`.
fn control(options: &[String]) -> Result<Option<ControlLaunch>, String> {
    let value = |name: &str| {
        let index = options.iter().position(|arg| arg == name)?;
        Some(options.get(index + 1).map_or("", String::as_str))
    };
    value(ControlLaunch::TOKEN_OPTION)
        .map(|token| ControlLaunch::parse(token, value(ControlLaunch::START_OPTION)))
        .transpose()
}

/// The descriptor given to `--resume`, as the next argument.
fn handoff(options: &[String]) -> Result<Option<i32>, String> {
    let Some(index) = options.iter().position(|arg| arg == "--resume") else {
        return Ok(None);
    };
    match options.get(index + 1).map(|value| value.parse::<i32>()) {
        Some(Ok(fd)) if fd >= 0 => Ok(Some(fd)),
        _ => Err("--resume requires a file descriptor".to_owned()),
    }
}

/// Value of the option `name`, a count of cells given as the next argument.
fn count(options: &[String], name: &str) -> Result<Option<u16>, &'static str> {
    let Some(index) = options.iter().position(|arg| arg == name) else {
        return Ok(None);
    };
    match options.get(index + 1).map(|value| value.parse::<u16>()) {
        Some(Ok(value)) if value > 0 => Ok(Some(value)),
        _ => Err("--columns and --lines require a number of cells from 1 to 65535"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    /// The program of `-e`: the window closes with it.
    fn execute(list: &[&str]) -> Program {
        Program {
            argv: args(list),
            hold: false,
        }
    }

    /// The program of `-E`: the window stays open once it ends.
    fn execute_hold(list: &[&str]) -> Program {
        Program {
            argv: args(list),
            hold: true,
        }
    }

    fn run(program: Program) -> Command {
        Command::Run {
            program: Some(program),
            grid: GridSize::default(),
            no_restore: false,
            restore_session: None,
            attach: None,
            layout: None,
            control: None,
        }
    }

    #[test]
    fn help_wins_over_every_other_option() {
        for list in [
            &["--help"][..],
            &["-h"],
            &["--version", "--help"],
            &["--foo", "-h"],
            &["--help", "-e", "vim"],
        ] {
            assert_eq!(command(&args(list)), Ok(Command::Help), "{list:?}");
        }
    }

    #[test]
    fn ctl_has_arguments_of_its_own_and_shows_in_the_help() {
        assert!(matches!(
            command(&args(&["ctl", "list", "--json"])),
            Ok(Command::Ctl(CtlInvocation::Run { json: true, .. }))
        ));
        assert!(matches!(
            command(&args(&["ctl", "--help"])),
            Ok(Command::Ctl(CtlInvocation::Help(_)))
        ));
        assert!(command(&args(&["ctl"])).is_err());
        assert!(HELP.contains("graphene ctl <action>"));
        // Only as the first argument.
        assert_eq!(
            command(&args(&["--no-restore", "ctl", "list"])),
            Err("unknown argument 'ctl'; run 'graphene --help' for the options".to_owned())
        );
        assert_eq!(command(&args(&["-e", "ctl"])), Ok(run(execute(&["ctl"]))));
    }

    #[test]
    fn a_window_started_by_ctl_reads_what_it_asked() {
        let token = "00000000-0000-0000-0000-000000000007";
        let start = r#"{"title":"-e","launch":{"command":["vim","--help"]}}"#;
        let list = ["--control-token", token, "--control-start", start];
        let Ok(Command::Run {
            program: None,
            control: Some(control),
            ..
        }) = command(&args(&list))
        else {
            panic!("not a window started by ctl");
        };
        assert_eq!(control, ControlLaunch::parse(token, Some(start)).unwrap());
        assert_eq!(
            control.args(),
            ControlLaunch::parse(token, Some(start)).unwrap().args()
        );
        for list in [
            &["--control-token"][..],
            &["--control-token", "7"],
            &["--control-token", token, "--control-start"],
        ] {
            assert!(command(&args(list)).is_err(), "{list:?}");
        }
    }

    #[test]
    fn help_after_execute_belongs_to_the_program() {
        assert_eq!(
            command(&args(&["-e", "vim", "--help"])),
            Ok(Command::Run {
                program: Some(execute(&["vim", "--help"])),
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn unknown_arguments_are_errors_naming_them() {
        for unknown in ["--foo", "--no-restor", "-x", "htop"] {
            assert_eq!(
                command(&args(&[unknown])),
                Err(format!(
                    "unknown argument '{unknown}'; run 'graphene --help' for the options"
                ))
            );
        }
        assert!(command(&args(&["--version", "--foo"])).is_err());
        assert!(command(&args(&["htop", "-e", "true"])).is_err());
    }

    #[test]
    fn option_values_are_not_unknown_arguments() {
        assert!(command(&args(&["--columns", "120"])).is_ok());
        assert!(command(&args(&["--restore-session", "/state/pending-0.json"])).is_ok());
    }

    #[test]
    fn help_lists_every_option() {
        for option in FLAGS
            .iter()
            .chain(&VALUED)
            .chain(&["-e", "-E", "--help", "-h"])
        {
            assert!(HELP.contains(option), "{option} missing from the help");
        }
    }

    #[test]
    fn help_shows_that_options_after_execute_go_to_the_program() {
        // The example in the help matches `help_after_execute_belongs_to_the_program`.
        assert!(HELP.contains("`graphene -e vim --help` runs `vim --help`"));
        assert!(HELP.contains("-e must come last"));
    }

    #[test]
    fn prune_command_dispatches_before_the_gui_with_optional_yes() {
        assert_eq!(
            command(&args(&["--prune-config"])),
            Ok(Command::PruneConfig { yes: false })
        );
        assert_eq!(
            command(&args(&["--prune-config", "--yes"])),
            Ok(Command::PruneConfig { yes: true })
        );
    }

    #[test]
    fn mux_runs_the_server_and_stays_out_of_the_help() {
        assert_eq!(
            command(&args(&["--mux"])),
            Ok(Command::Mux { resume: None })
        );
        assert_eq!(command(&args(&["--mux", "--help"])), Ok(Command::Help));
        for option in HIDDEN {
            assert!(!HELP.contains(option), "{option} is internal");
        }
    }

    #[test]
    fn resume_hands_the_state_of_the_previous_server_over() {
        assert_eq!(
            command(&args(&["--mux", "--resume", "5"])),
            Ok(Command::Mux { resume: Some(5) })
        );
        assert!(command(&args(&["--mux", "--resume"])).is_err());
        assert!(command(&args(&["--mux", "--resume", "-1"])).is_err());
        assert!(command(&args(&["--mux", "--resume", "state"])).is_err());
    }

    #[test]
    fn attach_takes_back_a_detached_window_and_stays_out_of_the_help() {
        assert_eq!(
            command(&args(&["--attach", "12"])),
            Ok(Command::Run {
                program: None,
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: Some(12),
                layout: None,
                control: None,
            })
        );
        for option in HIDDEN_VALUED {
            assert!(!HELP.contains(option), "{option} is internal");
        }
        assert!(command(&args(&["--attach"])).is_err());
        assert!(command(&args(&["--attach", "window"])).is_err());
    }

    #[test]
    fn quick_toggle_dispatches_before_the_gui() {
        assert_eq!(
            command(&args(&["--quick-toggle"])),
            Ok(Command::QuickToggle)
        );
    }

    #[test]
    fn quick_quit_never_starts_the_quick_terminal() {
        assert_eq!(command(&args(&["--quick-quit"])), Ok(Command::QuickQuit));
        assert_eq!(
            command(&args(&["--quick", "--quick-quit"])),
            Ok(Command::QuickQuit)
        );
    }

    fn quick(hidden: bool, restore_session: Option<&str>, attach: Option<u64>) -> Command {
        Command::Quick {
            hidden,
            show: false,
            restore_session: restore_session.map(PathBuf::from),
            attach,
        }
    }

    #[test]
    fn quick_reopens_the_window_it_is_given() {
        assert_eq!(
            command(&args(&["--quick", "--attach", "12"])),
            Ok(quick(false, None, Some(12)))
        );
        assert_eq!(
            command(&args(&["--quick", "--hidden", "--attach", "12"])),
            Ok(quick(true, None, Some(12)))
        );
        let file = "/state/sessions/pending-0.json";
        assert_eq!(
            command(&args(&["--quick", "--hidden", "--restore-session", file])),
            Ok(quick(true, Some(file), None))
        );
        assert!(command(&args(&["--quick", "--attach"])).is_err());
        assert!(command(&args(&["--quick", "--restore-session"])).is_err());
    }

    #[test]
    fn quick_runs_the_quick_terminal_optionally_hidden() {
        assert_eq!(command(&args(&["--quick"])), Ok(quick(false, None, None)));
        assert_eq!(
            command(&args(&["--quick", "--hidden"])),
            Ok(quick(true, None, None))
        );
        let shown = command(&args(&["--quick", "--show"]));
        assert!(matches!(shown, Ok(Command::Quick { show: true, .. })));
        // `--hidden` alone is not an option of an ordinary window.
        assert_eq!(
            command(&args(&["--hidden"])),
            Ok(Command::Run {
                program: None,
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn no_argument_runs_the_shell() {
        assert_eq!(
            command(&[]),
            Ok(Command::Run {
                program: None,
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn execute_takes_the_program_and_its_arguments() {
        assert_eq!(
            command(&args(&["-e", "cat", "file.txt"])),
            Ok(Command::Run {
                program: Some(execute(&["cat", "file.txt"])),
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn execute_without_a_program_is_an_error() {
        assert_eq!(
            command(&args(&["-e"])),
            Err("-e requires a program to run".to_owned())
        );
    }

    #[test]
    fn execute_hold_takes_the_program_and_its_arguments() {
        assert_eq!(
            command(&args(&["-E", "ls", "-la"])),
            Ok(run(execute_hold(&["ls", "-la"])))
        );
    }

    #[test]
    fn execute_hold_without_a_program_is_an_error_naming_it() {
        assert_eq!(
            command(&args(&["-E"])),
            Err("-E requires a program to run".to_owned())
        );
        assert!(command(&args(&["--columns", "80", "-E"])).is_err());
    }

    #[test]
    fn options_after_execute_hold_belong_to_the_program() {
        assert_eq!(
            command(&args(&["-E", "vim", "--help", "--no-restore"])),
            Ok(run(execute_hold(&["vim", "--help", "--no-restore"])))
        );
        assert_eq!(
            command(&args(&["--columns", "100", "-E", "make"])),
            Ok(Command::Run {
                program: Some(execute_hold(&["make"])),
                grid: GridSize {
                    columns: Some(100),
                    lines: None
                },
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn the_first_of_execute_and_execute_hold_wins() {
        assert_eq!(
            command(&args(&["-e", "prog", "-E"])),
            Ok(run(execute(&["prog", "-E"])))
        );
        assert_eq!(
            command(&args(&["-E", "prog", "-e", "x"])),
            Ok(run(execute_hold(&["prog", "-e", "x"])))
        );
    }

    #[test]
    fn help_describes_execute_hold() {
        assert!(HELP.contains("-E <program> [args...]"));
        assert!(HELP.contains("the window stays open once <program> ends"));
        assert!(HELP.contains("`graphene -E ls -la`"));
    }

    #[test]
    fn options_after_execute_belong_to_the_program() {
        assert_eq!(
            command(&args(&["-e", "vim", "--version", "--prune-config"])),
            Ok(Command::Run {
                program: Some(execute(&["vim", "--version", "--prune-config"])),
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn options_before_execute_keep_priority() {
        assert_eq!(
            command(&args(&["--version", "-e", "true"])),
            Ok(Command::Version)
        );
        assert_eq!(
            command(&args(&["--prune-config", "-e", "true"])),
            Ok(Command::PruneConfig { yes: false })
        );
    }

    #[test]
    fn grid_options_set_the_window_size_in_cells() {
        assert_eq!(
            command(&args(&["--columns", "120", "--lines", "36", "-e", "top"])),
            Ok(Command::Run {
                program: Some(execute(&["top"])),
                grid: GridSize {
                    columns: Some(120),
                    lines: Some(36)
                },
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
        assert_eq!(
            command(&args(&["--lines", "40"])),
            Ok(Command::Run {
                program: None,
                grid: GridSize {
                    columns: None,
                    lines: Some(40)
                },
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn no_restore_keeps_the_window_out_of_the_session() {
        assert_eq!(
            command(&args(&["--no-restore"])),
            Ok(Command::Run {
                program: None,
                grid: GridSize::default(),
                no_restore: true,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
        // After `-e`, it belongs to the program.
        assert_eq!(
            command(&args(&["-e", "tool", "--no-restore"])),
            Ok(Command::Run {
                program: Some(execute(&["tool", "--no-restore"])),
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn layout_takes_the_name_of_a_layout() {
        let Ok(Command::Run { layout, .. }) = command(&args(&["--layout", "dev"])) else {
            panic!("--layout is a launch");
        };
        assert_eq!(layout.as_deref(), Some("dev"));
        assert!(command(&args(&["--layout"])).is_err());
        assert!(command(&args(&["--layout", "--no-restore"])).is_err());
    }

    #[test]
    fn layout_is_refused_with_what_opens_something_else() {
        for refused in [
            &["--layout", "dev", "-e", "vim"][..],
            &["--layout", "dev", "-E", "vim"],
            &["--layout", "dev", "--quick"],
            &["--layout", "dev", "--restore-session", "file"],
        ] {
            assert!(command(&args(refused)).is_err(), "{refused:?}");
        }
        // After `-e`, it belongs to the program.
        assert!(command(&args(&["-e", "vim", "--layout", "dev"])).is_ok());
    }

    #[test]
    fn restore_session_reopens_a_handed_over_window() {
        assert_eq!(
            command(&args(&[
                "--restore-session",
                "/state/sessions/pending-0.json"
            ])),
            Ok(Command::Run {
                program: None,
                grid: GridSize::default(),
                no_restore: false,
                restore_session: Some(PathBuf::from("/state/sessions/pending-0.json")),
                attach: None,
                layout: None,
                control: None,
            })
        );
        assert!(command(&args(&["--restore-session"])).is_err());
        assert!(command(&args(&["--restore-session", "--no-restore"])).is_err());
        // After `-e`, it belongs to the program.
        assert_eq!(
            command(&args(&["-e", "tool", "--restore-session", "x"])),
            Ok(Command::Run {
                program: Some(execute(&["tool", "--restore-session", "x"])),
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn grid_options_need_a_positive_count() {
        for invalid in [
            &["--columns"][..],
            &["--columns", "0"],
            &["--lines", "-3"],
            &["--lines", "many"],
            &["--columns", "70000"],
            &["--columns", "-e", "true"],
        ] {
            assert!(command(&args(invalid)).is_err(), "{invalid:?} accepted");
        }
    }

    #[test]
    fn grid_options_after_execute_belong_to_the_program() {
        assert_eq!(
            command(&args(&["-e", "less", "--lines", "5"])),
            Ok(Command::Run {
                program: Some(execute(&["less", "--lines", "5"])),
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            })
        );
    }

    #[test]
    fn restart_is_a_command_of_its_own_listed_in_the_help() {
        assert_eq!(command(&args(&["--restart"])), Ok(Command::Restart));
        assert!(FLAGS.contains(&"--restart"));
        assert_eq!(FLAGS.len(), 9);
        assert!(HELP.contains("--restart"));
    }

    #[test]
    fn help_wins_over_restart() {
        assert_eq!(command(&args(&["--restart", "--help"])), Ok(Command::Help));
        assert_eq!(command(&args(&["-h", "--restart"])), Ok(Command::Help));
    }

    #[test]
    fn restart_cannot_be_combined_with_other_options() {
        let error = Err("--restart cannot be combined with other options".to_owned());
        for list in [
            &["--restart", "--no-restore"][..],
            &["--no-restore", "--restart"],
            &["--restart", "--yes"],
            &["--restart", "--version"],
            &["--restart", "--prune-config"],
            &["--restart", "--quick-toggle"],
            &["--restart", "--quick"],
            &["--restart", "--restart"],
            &["--restart", "--columns", "80"],
            &["--restart", "--lines", "20"],
            &["--restart", "--restore-session", "file"],
            &["--restart", "--attach", "3"],
            &["--restart", "--mux"],
            &["--restart", "-e", "true"],
            &["--restart", "-E", "true"],
        ] {
            assert_eq!(command(&args(list)), error, "{list:?}");
        }
    }

    #[test]
    fn unknown_arguments_keep_their_message_with_restart() {
        assert_eq!(
            command(&args(&["--restart", "--foo"])),
            Err("unknown argument '--foo'; run 'graphene --help' for the options".to_owned())
        );
    }

    #[test]
    fn restart_after_execute_belongs_to_the_program() {
        assert_eq!(
            command(&args(&["-e", "tool", "--restart"])),
            Ok(run(execute(&["tool", "--restart"])))
        );
    }

    #[test]
    fn restart_launches_normally_when_no_server_runs() {
        assert_eq!(
            restart_next(Ok(RestartOutcome::NoServer)),
            Ok(Some(Command::Run {
                program: None,
                grid: GridSize::default(),
                no_restore: false,
                restore_session: None,
                attach: None,
                layout: None,
                control: None,
            }))
        );
    }

    #[test]
    fn restart_creates_no_window_when_the_server_handed_over() {
        assert_eq!(restart_next(Ok(RestartOutcome::Done)), Ok(None));
    }

    #[test]
    fn restart_failure_reports_its_message() {
        assert_eq!(
            restart_next(Err("the server did not hand over".to_owned())),
            Err("the server did not hand over".to_owned())
        );
    }
}
