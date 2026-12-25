//! Incremental detector of the tmux control mode in the PTY stream (pure).
//!
//! `tmux -CC` writes `ESC P1000p`, then the lines of its protocol, then a `%exit` line
//! followed by `ESC \`. The state survives across reads.

use std::borrow::Cow;

/// Written by `tmux -CC` before its first line.
pub const ENTER: &[u8] = b"\x1bP1000p";
/// Written by `tmux -CC` after its `%exit` line.
pub const EXIT: &[u8] = b"\x1b\\";

const ESC: u8 = 0x1b;

/// A piece of the PTY stream, in stream order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chunk<'a> {
    /// Bytes for the terminal. Borrowed from the read, or owned when they are the start
    /// of a marker carried over from the previous read.
    Terminal(Cow<'a, [u8]>),
    /// Control mode starts.
    Enter,
    /// Bytes of the protocol, the `%exit` line included.
    Control(Cow<'a, [u8]>),
    /// Control mode is over.
    Exit,
}

/// Splits the PTY stream between the terminal and the tmux protocol.
#[derive(Debug, Default)]
pub struct Detector {
    control: bool,
    /// Bytes of the expected marker recognised so far. They are not emitted yet.
    matched: usize,
    /// In control mode, the next byte is the first of a line.
    line_start: bool,
}

impl Detector {
    /// A detector whose first byte is one of the protocol, at the start of a line.
    pub fn inside() -> Self {
        Self {
            control: true,
            matched: 0,
            line_start: true,
        }
    }

    /// Bytes read that may start a marker, and are in no [`Chunk`] yet.
    pub fn held(&self) -> usize {
        self.matched
    }

    /// Whether the bytes to come are read as the protocol.
    pub fn in_control(&self) -> bool {
        self.control
    }

    /// Leaves the control mode, if on, without waiting for its end: the bytes to come are
    /// for the terminal. The start of its end marker, if one was kept, is dropped.
    pub fn leave(&mut self) {
        if self.control {
            *self = Self::default();
        }
    }

    /// Splits one read. The start of a marker at the end of `bytes` is kept for the next
    /// call.
    pub fn feed<'a>(&mut self, bytes: &'a [u8]) -> Vec<Chunk<'a>> {
        let mut out = Vec::new();
        // Length of the recognised marker coming from earlier reads.
        let mut carried = self.matched;
        // Start of the bytes not emitted yet.
        let mut run = 0;
        let mut i = 0;
        while i < bytes.len() {
            let marker = if self.control { EXIT } else { ENTER };
            if self.matched > 0 {
                if bytes[i] != marker[self.matched] {
                    if carried > 0 {
                        out.push(self.chunk(Cow::Borrowed(&marker[..carried])));
                        carried = 0;
                    }
                    self.matched = 0;
                    self.line_start = false;
                    continue;
                }
                self.matched += 1;
                i += 1;
                if self.matched == marker.len() {
                    let start = i - (marker.len() - carried);
                    if start > run {
                        out.push(self.chunk(Cow::Borrowed(&bytes[run..start])));
                    }
                    out.push(if self.control {
                        Chunk::Exit
                    } else {
                        Chunk::Enter
                    });
                    self.control = !self.control;
                    self.matched = 0;
                    self.line_start = true;
                    carried = 0;
                    run = i;
                }
            } else if self.control && !(self.line_start && bytes[i] == ESC) {
                // tmux escapes the control characters of `%output`, but the reply of
                // `capture-pane -e` holds raw sequences, `ESC \` included: only the start
                // of a line can end the mode.
                i = after(bytes, i, b'\n');
                self.line_start = bytes[i - 1] == b'\n';
            } else if bytes[i] == ESC {
                self.matched = 1;
                i += 1;
            } else {
                i += bytes[i..]
                    .iter()
                    .position(|&b| b == ESC)
                    .unwrap_or(bytes.len() - i);
            }
        }
        let end = bytes.len() - (self.matched - carried);
        if end > run {
            out.push(self.chunk(Cow::Borrowed(&bytes[run..end])));
        }
        out
    }

    fn chunk<'a>(&self, bytes: Cow<'a, [u8]>) -> Chunk<'a> {
        if self.control {
            Chunk::Control(bytes)
        } else {
            Chunk::Terminal(bytes)
        }
    }
}

/// Whether `bytes`, the output of a pane without its beginning, starts inside the protocol:
/// a line of tmux comes before any start of the mode. To ask only for a pane known to have
/// been in the mode: a program may print such a line.
pub fn starts_inside(bytes: &[u8]) -> bool {
    const LINES: [&[u8]; 5] = [
        b"%output %",
        b"%extended-output %",
        b"%begin ",
        b"%end ",
        b"%exit",
    ];
    if bytes.starts_with(EXIT) {
        return true;
    }
    let enter = bytes
        .windows(ENTER.len())
        .position(|window| window == ENTER)
        .unwrap_or(bytes.len());
    bytes[..enter]
        .split(|&b| b == b'\n')
        .any(|line| LINES.iter().any(|start| line.starts_with(start)))
}

/// Whether the output `bytes`, in parts, ends inside the protocol; `inside` says whether it
/// starts there.
pub fn ends_inside<'a>(inside: bool, parts: impl IntoIterator<Item = &'a [u8]>) -> bool {
    let mut detector = if inside {
        Detector::inside()
    } else {
        Detector::default()
    };
    for part in parts {
        detector.feed(part);
    }
    detector.in_control()
}

/// Index after the first `byte` of `bytes[from..]`, or the end.
fn after(bytes: &[u8], from: usize, byte: u8) -> usize {
    bytes[from..]
        .iter()
        .position(|&b| b == byte)
        .map_or(bytes.len(), |at| from + at + 1)
}

#[cfg(test)]
mod tests {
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
}
