use super::*;
use crate::timeline::export::testing::document;
use crate::timeline::testing::Session;

#[test]
fn colors_and_attributes_become_sgr_sequences() {
    let mut session = Session::sized(60, 5, 1000);
    session.command(
        "x",
        &["\x1b[1;31ma\x1b[0m \x1b[92;44mb\x1b[0m \x1b[38;5;200mc\x1b[0m \x1b[48;2;1;2;3md\x1b[0m"],
        0,
    );
    let mut document = document(&session);
    document.blocks[0].duration = None;
    assert_eq!(
        render(&document, Lang::EnUs),
        "$ x\n\x1b[1;31ma\x1b[0m \x1b[92;44mb\x1b[0m \x1b[38;5;200mc\x1b[0m \x1b[48;2;1;2;3md\x1b[0m\nSucceeded\n"
    );
}

#[test]
fn control_characters_of_a_command_are_dropped() {
    let mut session = Session::new(1000);
    session.command("echo \x1b[31m\ttwo", &[], 0);
    let ansi = render(&document(&session), Lang::EnUs);
    assert!(ansi.starts_with("$ echo [31m\ttwo\n"));
}
