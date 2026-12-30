use super::*;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

#[test]
fn the_history_has_its_own_folder_of_the_state_directory() {
    let expected = config::state_dir().map(|dir| dir.join("history"));

    assert_eq!(history_dir(), expected);
}

fn finished() -> Finished {
    Finished {
        token: "token".to_owned(),
        replayed: false,
        shell_time: Some(UNIX_EPOCH + Duration::from_secs(100)),
        shell_duration: Some(Duration::from_millis(20)),
        date: UNIX_EPOCH + Duration::from_secs(100),
        duration: Some(Duration::from_millis(20)),
        exit_code: Some(0),
        interrupted: false,
        command: "ls".to_owned(),
        directory: None,
        host: None,
        header: Vec::new(),
        output: Vec::new(),
    }
}

fn span(text: &str, fg: NamedColor) -> Span {
    Span {
        text: text.to_owned(),
        fg: Color::Named(fg),
        bg: Color::Named(NamedColor::Background),
        flags: Flags::empty(),
    }
}

#[test]
fn a_fingerprint_only_depends_on_what_the_shell_said() {
    let live = finished();
    // Replayed: Graphene's clock and measure differ.
    let replayed = Finished {
        date: UNIX_EPOCH + Duration::from_secs(500),
        duration: None,
        directory: Some(PathBuf::from("/elsewhere")),
        output: vec![vec![span("wider", NamedColor::Foreground)]],
        ..finished()
    };

    assert_eq!(live.fingerprint(), replayed.fingerprint());
}

#[test]
fn a_fingerprint_tells_two_commands_apart() {
    let base = finished().fingerprint();
    let others = [
        Finished {
            token: "other".to_owned(),
            ..finished()
        },
        Finished {
            shell_time: Some(UNIX_EPOCH + Duration::from_secs(101)),
            ..finished()
        },
        Finished {
            command: "ls -a".to_owned(),
            ..finished()
        },
        Finished {
            exit_code: Some(1),
            interrupted: false,
            ..finished()
        },
        Finished {
            exit_code: None,
            interrupted: false,
            ..finished()
        },
        Finished {
            shell_duration: None,
            ..finished()
        },
    ];

    for other in others {
        assert_ne!(other.fingerprint(), base, "{other:?}");
    }
}

#[test]
fn without_a_shell_time_the_date_of_the_window_identifies_the_command() {
    let first = Finished {
        shell_time: None,
        ..finished()
    };
    let second = Finished {
        date: first.date + Duration::from_millis(1),
        ..first.clone()
    };

    assert_eq!(first.fingerprint(), first.clone().fingerprint());
    assert_ne!(first.fingerprint(), second.fingerprint());
}

#[test]
fn a_record_keeps_the_styled_and_the_plain_text() {
    let block = Finished {
        header: vec![vec![span("$ ls", NamedColor::Foreground)]],
        output: vec![
            vec![
                span("red", NamedColor::Red),
                span("  ", NamedColor::Foreground),
            ],
            Vec::new(),
            vec![span("end", NamedColor::Foreground)],
        ],
        ..finished()
    };
    let fingerprint = block.fingerprint();

    let record = block.into_record();

    assert_eq!(record.fingerprint, fingerprint);
    assert_eq!(record.header, "$ ls");
    assert_eq!(record.output, "\x1b[31mred\x1b[0m  \n\nend");
    assert_eq!(record.text, "red\n\nend");
}

#[test]
fn a_record_holds_no_secret_and_keeps_the_fingerprint_of_the_command() {
    let token = format!("ghp_{}", "a1B2".repeat(9));
    let command = format!("echo {token}");
    let block = Finished {
        command: command.clone(),
        header: vec![vec![span(&command, NamedColor::Foreground)]],
        output: vec![vec![span(&token, NamedColor::Red)]],
        ..finished()
    };
    let fingerprint = block.fingerprint();

    let record = block.into_record();

    assert_eq!(record.fingerprint, fingerprint);
    assert_eq!(record.command, "echo [secret 1]");
    assert_eq!(record.header, "echo [secret 1]");
    assert_eq!(record.output, "\x1b[31m[secret 1]\x1b[0m");
    assert_eq!(record.text, "[secret 1]");
}
