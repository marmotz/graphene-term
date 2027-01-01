use std::time::{Duration, UNIX_EPOCH};

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;

fn span(text: &str, fg: NamedColor) -> Span {
    Span {
        text: text.to_owned(),
        fg: Color::Named(fg),
        bg: Color::Named(NamedColor::Background),
        flags: Flags::empty(),
    }
}

fn plain(text: &str) -> Span {
    span(text, NamedColor::Foreground)
}

fn block(command: &str, header: Vec<Vec<Span>>, output: Vec<Vec<Span>>) -> Finished {
    Finished {
        token: "token".to_owned(),
        replayed: false,
        shell_time: None,
        shell_duration: None,
        date: UNIX_EPOCH + Duration::from_secs(1),
        duration: None,
        exit_code: Some(0),
        interrupted: false,
        command: command.to_owned(),
        directory: None,
        host: None,
        header,
        output,
    }
}

fn github_token() -> String {
    format!("ghp_{}", "a1B2".repeat(9))
}

#[test]
fn a_block_without_secret_is_left_alone() {
    let original = block(
        "ls",
        vec![vec![plain("$ ls")]],
        vec![vec![span("src", NamedColor::Blue)], Vec::new()],
    );
    let mut masked = original.clone();

    mask(&mut masked);

    assert_eq!(masked, original);
}

#[test]
fn a_value_has_the_same_number_in_the_command_header_and_output() {
    let token = github_token();
    let command = format!("echo {token} password=hunter22");
    let mut masked = block(
        &command,
        vec![vec![plain(&format!("$ {command}"))]],
        vec![vec![plain("hunter22 then "), plain(&token)]],
    );

    mask(&mut masked);

    assert_eq!(masked.command, "echo [secret 1] password=[secret 2]");
    assert_eq!(
        masked.header,
        [vec![plain("$ echo [secret 1] password=[secret 2]")]]
    );
    assert_eq!(
        masked.output,
        [vec![plain("[secret 2] then "), plain("[secret 1]")]]
    );
}

#[test]
fn a_value_only_recognised_in_the_output_is_masked_in_the_command_too() {
    let mut masked = block(
        "grep hunter22 .env",
        Vec::new(),
        vec![vec![plain("password=hunter22")]],
    );

    mask(&mut masked);

    assert_eq!(masked.command, "grep [secret 1] .env");
    assert_eq!(masked.output, [vec![plain("password=[secret 1]")]]);
}

#[test]
fn a_secret_cut_by_colors_is_masked_in_the_style_of_its_start() {
    let token = github_token();
    let (start, rest) = token.split_at(6);
    let (middle, end) = rest.split_at(10);
    let mut masked = block(
        "ls",
        Vec::new(),
        vec![vec![
            plain("é key "),
            span(start, NamedColor::Red),
            span(middle, NamedColor::Green),
            span(&format!("{end} é"), NamedColor::Blue),
        ]],
    );

    mask(&mut masked);

    assert_eq!(
        masked.output,
        [vec![
            plain("é key "),
            span("[secret 1]", NamedColor::Red),
            span(" é", NamedColor::Blue),
        ]]
    );
}

#[test]
fn a_private_key_over_several_lines_becomes_one_placeholder() {
    let mut masked = block(
        "cat id",
        Vec::new(),
        vec![
            vec![plain("before")],
            vec![plain("> -----BEGIN OPENSSH PRIVATE KEY-----")],
            vec![plain("b3BlbnNz")],
            Vec::new(),
            vec![plain("-----END OPENSSH PRIVATE KEY----- after")],
            Vec::new(),
            vec![plain("end")],
        ],
    );

    mask(&mut masked);

    assert_eq!(
        masked.output,
        [
            vec![plain("before")],
            vec![plain("> [secret 1]"), plain(" after")],
            Vec::new(),
            vec![plain("end")],
        ]
    );
}

#[test]
fn a_truncated_private_key_is_masked_to_the_end() {
    let mut masked = block(
        "head -2 id",
        Vec::new(),
        vec![
            vec![plain("-----BEGIN PRIVATE KEY-----")],
            vec![plain("MIIE")],
        ],
    );

    mask(&mut masked);

    assert_eq!(masked.output, [vec![plain("[secret 1]")]]);
}

#[test]
fn each_block_numbers_its_secrets_from_one() {
    for value in ["first-value", "other-value"] {
        let mut masked = block(&format!("x password={value}"), Vec::new(), Vec::new());

        mask(&mut masked);

        assert_eq!(masked.command, "x password=[secret 1]");
        assert!(masked.header.is_empty() && masked.output.is_empty());
    }
}

#[test]
fn a_live_block_is_masked_as_the_same_block_recorded() {
    let token = github_token();
    let command = format!("grep hunter22 {token}");
    let lines = [format!("password=hunter22 {token}"), String::new()];
    let mut recorded = block(&command, Vec::new(), vec![vec![plain(&lines[0])]]);
    mask(&mut recorded);

    let (masked, output) = mask_text(&command, &lines);

    assert_eq!(masked, recorded.command);
    assert_eq!(output, [recorded.output[0][0].text.clone()]);
}

#[test]
fn a_live_block_without_output_has_none_once_masked() {
    assert_eq!(mask_text("true", &[]), ("true".to_owned(), Vec::new()));
}
