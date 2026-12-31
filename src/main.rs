use std::path::{Path, PathBuf};

use graphene::{
    ControlLaunch, CtlInvocation, GridSize, LaunchOptions, NewWindow, Program, RestartOutcome,
    cli_output,
};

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
        Command::ImportTheme {
            file,
            name,
            replace,
        } => import_theme_file(&file, name.as_deref(), replace),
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
        Command::Settings { request } => {
            graphene::start_perf_clock();
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .init();
            graphene::run_settings(request.as_deref())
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
            new_window,
            follow_pointer,
        } => {
            graphene::start_perf_clock();
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .init();
            graphene::run(LaunchOptions {
                program,
                grid,
                no_restore,
                restore_session,
                attach,
                layout,
                control,
                new_window,
                follow_pointer,
            })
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
            new_window: None,
            follow_pointer: None,
        })),
    }
}

/// `--import-theme`: prints the theme file written and what the source holds that was
/// left out, or exits with `1`.
fn import_theme_file(file: &Path, name: Option<&str>, replace: bool) -> anyhow::Result<()> {
    match graphene::import_theme(file, name, replace) {
        Ok(theme) => {
            for warning in theme.warnings {
                cli_output::eprintln(format_args!("graphene: warning: {warning}"));
            }
            cli_output::println(format_args!(
                "Theme `{}` saved to {}",
                theme.name,
                theme.file.display()
            ));
            Ok(())
        }
        Err(message) => client_result(Err(message)),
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
    /// Saves a theme file of another terminal as a user theme (`--import-theme <file>
    /// [--name <name>] [--replace]`), without opening a window.
    ImportTheme {
        file: PathBuf,
        name: Option<String>,
        replace: bool,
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
    /// Runs the settings process (internal, left out of the help): see
    /// [`graphene::run_settings`]. `request` is the JSON following `--settings`.
    Settings {
        request: Option<String>,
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
    /// help) is what the `graphene ctl` that started this window asked. `new_window`
    /// (`--new-window`, with `--cwd <folder>`, internal, left out of the help) is a
    /// window asked from another one. `follow_pointer` (`--follow-pointer <size>`,
    /// internal) sizes the window of a dragged tab, which the cursor takes.
    Run {
        program: Option<Program>,
        grid: GridSize,
        no_restore: bool,
        restore_session: Option<PathBuf>,
        attach: Option<u64>,
        layout: Option<String>,
        control: Option<ControlLaunch>,
        new_window: Option<NewWindow>,
        follow_pointer: Option<(u32, u32)>,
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
  --import-theme <file>     Save the colors of an iTerm2, Kitty, Alacritty or Ghostty
                            theme file as a theme of yours, without selecting it
  --name <name>             With --import-theme, name the theme <name> instead of the
                            file name
  --replace                 With --import-theme, overwrite your theme of this name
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
const FLAGS: [&str; 10] = [
    "--version",
    "--prune-config",
    "--yes",
    "--quick-toggle",
    "--quick-quit",
    "--restart",
    "--quick",
    "--hidden",
    "--no-restore",
    "--replace",
];

/// Internal options without a value, left out of the help.
const HIDDEN: [&str; 3] = ["--mux", "--show", "--new-window"];

/// Options followed by a value, checked by `count` and `value`.
const VALUED: [&str; 6] = [
    "--columns",
    "--lines",
    "--restore-session",
    "--layout",
    "--import-theme",
    "--name",
];

/// Internal options followed by a value, left out of the help.
const HIDDEN_VALUED: [&str; 6] = [
    "--attach",
    "--follow-pointer",
    "--cwd",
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
    // Alone, followed by what to show: the request is free text, not options.
    if let Some((first, rest)) = args.split_first()
        && first == "--settings"
    {
        return match rest {
            [] => Ok(Command::Settings { request: None }),
            [request] => Ok(Command::Settings {
                request: Some(request.clone()),
            }),
            _ => Err("--settings takes at most one request".to_owned()),
        };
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
    if let Some(command) = import_theme(options, program.is_some())? {
        return Ok(command);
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
            new_window: new_window(options)?,
            follow_pointer: follow_pointer(options)?,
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

/// `--import-theme` with its `--name` and `--replace`, which go with no other option
/// (`--version` aside, which wins as everywhere).
fn import_theme(options: &[String], program: bool) -> Result<Option<Command>, String> {
    let replace = options.iter().any(|arg| arg == "--replace");
    let name = value(options, "--name")?;
    let Some(file) = value(options, "--import-theme")? else {
        return if replace || name.is_some() {
            Err("--name and --replace require --import-theme".to_owned())
        } else {
            Ok(None)
        };
    };
    let mut walk = options.iter();
    while let Some(arg) = walk.next() {
        match arg.as_str() {
            "--import-theme" | "--name" => {
                walk.next();
            }
            "--replace" => {}
            "--version" => return Ok(Some(Command::Version)),
            _ => {
                return Err("--import-theme only goes with --name and --replace".to_owned());
            }
        }
    }
    if program {
        return Err("--import-theme only goes with --name and --replace".to_owned());
    }
    Ok(Some(Command::ImportTheme {
        file: PathBuf::from(file),
        name: name.map(str::to_owned),
        replace,
    }))
}

/// Value of the option `name`, given as the next argument.
fn value<'a>(options: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    let Some(index) = options.iter().position(|arg| arg == name) else {
        return Ok(None);
    };
    match options.get(index + 1) {
        Some(value) if !value.starts_with('-') => Ok(Some(value)),
        _ => Err(format!("{name} requires a value")),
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

/// The size given to `--follow-pointer`, as `<width>x<height>` pixels.
fn follow_pointer(options: &[String]) -> Result<Option<(u32, u32)>, String> {
    let Some(size) = value(options, "--follow-pointer")? else {
        return Ok(None);
    };
    size.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .map(Some)
        .ok_or_else(|| "--follow-pointer requires a size".to_owned())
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

/// `--new-window` and the folder given to it by `--cwd`.
fn new_window(options: &[String]) -> Result<Option<NewWindow>, String> {
    let asked = options.iter().any(|arg| arg == "--new-window");
    let cwd = match options.iter().position(|arg| arg == "--cwd") {
        None => None,
        Some(_) if !asked => return Err("--cwd requires --new-window".to_owned()),
        Some(index) => match options.get(index + 1) {
            Some(folder) if !folder.starts_with('-') => Some(PathBuf::from(folder)),
            _ => return Err("--cwd requires a folder".to_owned()),
        },
    };
    Ok(asked.then_some(NewWindow { cwd }))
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
#[path = "main_tests.rs"]
mod tests;
