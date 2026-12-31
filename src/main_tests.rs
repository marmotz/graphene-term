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
        new_window: None,
        follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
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
            new_window: None,
            follow_pointer: None,
        })
    );
}

#[test]
fn restart_is_a_command_of_its_own_listed_in_the_help() {
    assert_eq!(command(&args(&["--restart"])), Ok(Command::Restart));
    assert!(FLAGS.contains(&"--restart"));
    assert_eq!(FLAGS.len(), 10);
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
            new_window: None,
            follow_pointer: None,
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

#[test]
fn new_window_reads_its_folder() {
    let new_window = |list: &[&str]| match command(&args(list)) {
        Ok(Command::Run { new_window, .. }) => Ok(new_window),
        Ok(other) => panic!("{other:?}"),
        Err(error) => Err(error),
    };
    assert_eq!(new_window(&[]), Ok(None));
    assert_eq!(
        new_window(&["--new-window"]),
        Ok(Some(NewWindow { cwd: None }))
    );
    assert_eq!(
        new_window(&["--new-window", "--cwd", "/tmp/my folder"]),
        Ok(Some(NewWindow {
            cwd: Some("/tmp/my folder".into())
        }))
    );
    assert_eq!(
        new_window(&["--cwd", "/tmp"]),
        Err("--cwd requires --new-window".to_owned())
    );
    for list in [
        &["--new-window", "--cwd"][..],
        &["--new-window", "--cwd", "--no-restore"],
    ] {
        assert_eq!(
            new_window(list),
            Err("--cwd requires a folder".to_owned()),
            "{list:?}"
        );
    }
    // Internal options.
    assert!(!HELP.contains("--new-window"));
    assert!(!HELP.contains("--cwd"));
}

#[test]
fn follow_pointer_reads_the_size_of_the_dragged_window() {
    let options = |value: &str| vec!["--follow-pointer".to_owned(), value.to_owned()];
    assert_eq!(follow_pointer(&[]), Ok(None));
    assert_eq!(follow_pointer(&options("800x600")), Ok(Some((800, 600))));
    assert!(follow_pointer(&options("800")).is_err());
    assert!(follow_pointer(&options("x600")).is_err());
}

#[test]
fn settings_takes_an_optional_request() {
    assert_eq!(
        command(&args(&["--settings"])),
        Ok(Command::Settings { request: None })
    );
    let request = r#"{"section":"font"}"#;
    assert_eq!(
        command(&args(&["--settings", request])),
        Ok(Command::Settings {
            request: Some(request.to_owned())
        })
    );
    assert!(command(&args(&["--settings", "{}", "{}"])).is_err());
    assert!(command(&args(&["--quick", "--settings"])).is_err());
}

#[test]
fn import_theme_takes_a_file_a_name_and_a_replacement() {
    assert_eq!(
        command(&args(&["--import-theme", "dark.conf"])),
        Ok(Command::ImportTheme {
            file: PathBuf::from("dark.conf"),
            name: None,
            replace: false,
        })
    );
    assert_eq!(
        command(&args(&[
            "--replace",
            "--name",
            "My theme",
            "--import-theme",
            "dark.conf",
        ])),
        Ok(Command::ImportTheme {
            file: PathBuf::from("dark.conf"),
            name: Some("My theme".to_owned()),
            replace: true,
        })
    );
}

#[test]
fn import_theme_names_the_option_missing_its_value() {
    for list in [&["--import-theme"][..], &["--import-theme", "--replace"]] {
        assert_eq!(
            command(&args(list)),
            Err("--import-theme requires a value".to_owned()),
            "{list:?}"
        );
    }
    assert_eq!(
        command(&args(&["--import-theme", "dark.conf", "--name"])),
        Err("--name requires a value".to_owned())
    );
}

#[test]
fn import_theme_options_go_with_nothing_else() {
    for list in [
        &["--import-theme", "a.toml", "--no-restore"][..],
        &["--import-theme", "a.toml", "--columns", "80"],
        &["--import-theme", "a.toml", "-e", "true"],
        &["--import-theme", "a.toml", "--restart"],
        &["--name", "a"],
        &["--replace"],
    ] {
        assert!(command(&args(list)).is_err(), "{list:?}");
    }
    assert_eq!(
        command(&args(&["--import-theme", "a.toml", "--version"])),
        Ok(Command::Version)
    );
}
