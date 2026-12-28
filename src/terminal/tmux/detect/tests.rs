use super::*;

#[derive(Debug, PartialEq, Eq)]
enum Out {
    Terminal(Vec<u8>),
    Enter,
    Control(Vec<u8>),
    Exit,
}

/// Feeds `reads`, merging the consecutive pieces of the same destination.
fn split(reads: &[&[u8]]) -> Vec<Out> {
    let mut detector = Detector::default();
    let mut out: Vec<Out> = Vec::new();
    for read in reads {
        for chunk in detector.feed(read) {
            match (chunk, out.last_mut()) {
                (Chunk::Terminal(bytes), Some(Out::Terminal(last)))
                | (Chunk::Control(bytes), Some(Out::Control(last))) => {
                    last.extend_from_slice(&bytes);
                }
                (Chunk::Terminal(bytes), _) => out.push(Out::Terminal(bytes.into_owned())),
                (Chunk::Control(bytes), _) => out.push(Out::Control(bytes.into_owned())),
                (Chunk::Enter, _) => out.push(Out::Enter),
                (Chunk::Exit, _) => out.push(Out::Exit),
            }
        }
    }
    out
}

/// Asserts that every two-read split and the byte-by-byte split of `bytes` give
/// `expected`.
fn assert_every_split(bytes: &[u8], expected: &[Out]) {
    for at in 0..=bytes.len() {
        let (a, b) = bytes.split_at(at);
        assert_eq!(split(&[a, b]), expected, "split at {at}");
    }
    let single: Vec<&[u8]> = bytes.chunks(1).collect();
    assert_eq!(split(&single), expected, "byte by byte");
}

fn terminal(bytes: &[u8]) -> Out {
    Out::Terminal(bytes.to_vec())
}

fn control(bytes: &[u8]) -> Out {
    Out::Control(bytes.to_vec())
}

#[test]
fn plain_bytes_are_borrowed_in_one_chunk() {
    let bytes = b"hello\r\n\x1b[31mred\x1b]0;t\x07";
    let chunks = Detector::default().feed(bytes);
    assert!(matches!(&chunks[..], [Chunk::Terminal(Cow::Borrowed(b))] if b == bytes));
}

#[test]
fn splits_a_session_from_the_shell_around_it() {
    assert_every_split(
        b"$ tmux -CC\r\n\x1bP1000p%begin 1 2 0\r\n%end 1 2 0\r\n%exit\r\n\x1b\\$ ",
        &[
            terminal(b"$ tmux -CC\r\n"),
            Out::Enter,
            control(b"%begin 1 2 0\r\n%end 1 2 0\r\n%exit\r\n"),
            Out::Exit,
            terminal(b"$ "),
        ],
    );
}

#[test]
fn finds_two_sessions_in_a_row() {
    assert_every_split(
        b"\x1bP1000p%exit\r\n\x1b\\\x1bP1000p%exit detached\r\n\x1b\\",
        &[
            Out::Enter,
            control(b"%exit\r\n"),
            Out::Exit,
            Out::Enter,
            control(b"%exit detached\r\n"),
            Out::Exit,
        ],
    );
}

#[test]
fn passes_other_sequences_byte_for_byte() {
    let bytes = b"\x1b\x1bP100\x1bP1000q\x1bP1$r0m\x1b\\\x1b[1m";
    assert_every_split(bytes, &[terminal(bytes)]);
}

#[test]
fn an_escape_restarts_the_marker() {
    assert_every_split(
        b"\x1bP10\x1bP1000px",
        &[terminal(b"\x1bP10"), Out::Enter, control(b"x")],
    );
}

#[test]
fn a_terminator_inside_a_line_does_not_end_the_mode() {
    // Link of a captured line, and a line starting with another sequence.
    let lines = b"\x1b]8;;http://a\x1b\\a\x1b]8;;\x1b\\\r\n\x1b[1mb\r\n%exit";
    let mut bytes = ENTER.to_vec();
    bytes.extend_from_slice(lines);
    assert_every_split(&bytes, &[Out::Enter, control(lines)]);
}

#[test]
fn a_forced_exit_sends_the_rest_to_the_terminal() {
    let mut detector = Detector::default();
    detector.feed(b"\x1bP1000p%begin 1 1 0\r\n\x1b");
    assert!(detector.in_control());
    detector.leave();
    assert!(!detector.in_control());
    let rest = b"%exit\r\n\x1b\\$ ";
    assert_eq!(
        detector.feed(rest),
        [Chunk::Terminal(Cow::Borrowed(&rest[..]))]
    );
    assert_eq!(detector.feed(b"\x1bP1000p"), [Chunk::Enter]);
}

#[test]
fn leaving_outside_the_control_mode_changes_nothing() {
    let mut detector = Detector::default();
    detector.feed(b"\x1bP10");
    detector.leave();
    assert_eq!(detector.feed(b"00p"), [Chunk::Enter]);
}

#[test]
fn a_marker_at_the_end_of_a_read_is_held() {
    let mut detector = Detector::default();
    assert_eq!(
        detector.feed(b"ab\x1bP10"),
        [Chunk::Terminal(Cow::Borrowed(&b"ab"[..]))]
    );
    assert_eq!(detector.feed(b"00p"), [Chunk::Enter]);
}

#[test]
fn a_cut_output_starts_inside_the_protocol_when_a_line_of_tmux_comes_first() {
    for inside in [
        &b"%output %1 a\r\n"[..],
        b"captured\r\nlines\r\n%end 1 1 1\r\n",
        b"%exit\r\n\x1b\\$ ",
        b"\x1b\\$ ls\r\n",
        b"%begin 1 1 1\r\n%exit\r\n\x1b\\$ \x1bP1000p%exit\r\n",
    ] {
        assert!(starts_inside(inside), "{}", inside.escape_ascii());
    }
    for outside in [
        &b""[..],
        b"$ ls\r\na\r\n",
        b"% ls\r\n100%\r\n%done\r\n",
        b"\x1bP1000p%output %1 a\r\n",
        b"$ tmux -CC\r\n\x1bP1000p%begin 1 1 0\r\n",
    ] {
        assert!(!starts_inside(outside), "{}", outside.escape_ascii());
    }
}

#[test]
fn the_output_ends_inside_the_protocol_until_its_end() {
    let on = b"$ \x1bP1000p%output %1 a\r\n";
    let off = b"%exit\r\n\x1b\\$ ";
    assert!(ends_inside(false, [&on[..]]));
    assert!(!ends_inside(false, [&on[..], off]));
    assert!(!ends_inside(false, [&off[..]]));
    assert!(!ends_inside(true, [&off[..]]));
    assert!(ends_inside(true, [&b"%output %1 a\r\n"[..]]));
    // The marker may be in two parts.
    assert!(ends_inside(false, [&on[..5], &on[5..]]));
}
