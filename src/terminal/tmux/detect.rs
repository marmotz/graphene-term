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
mod tests;
