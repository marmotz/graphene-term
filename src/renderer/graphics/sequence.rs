//! Incremental splitter of the image sequences in the PTY stream (pure).
//!
//! Cuts kitty graphics commands (`ESC _ G ... ESC \`) and sixel images (DCS with final
//! byte `q` and no intermediate, `ESC P <params> q ... ESC \`) out of the raw PTY bytes.
//! Every other byte, other APC and DCS strings included, is passed through untouched so
//! `vte` keeps its behaviour. A full reset (`ESC c`) in the passed bytes is flagged right
//! after them. The state survives across reads.

use std::borrow::Cow;

use log::warn;

/// Max payload bytes of one image sequence (the image store budget). A longer sequence
/// is dropped up to its terminator.
pub const PAYLOAD_LIMIT: usize = 256 << 20;

/// Max DCS parameter bytes before `q`; longer DCS strings are passed through.
const MAX_DCS_PARAMS: usize = 64;

const ESC: u8 = 0x1b;
/// `CAN` and `SUB` abort a control string.
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// A piece of the PTY stream, in stream order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chunk<'a> {
    /// Bytes for the VT parser. Borrowed from the read, or owned when they are the start
    /// of an escape sequence carried over from the previous read.
    Vt(Cow<'a, [u8]>),
    /// Payload of `ESC _ G ... ESC \`, without the leading `G`.
    Kitty(Vec<u8>),
    /// Body of `ESC P <params> q ... ESC \`: params, `q` and data.
    Sixel(Vec<u8>),
    /// The `Vt` chunk just before ends with a full reset (`ESC c`).
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Kitty,
    Sixel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Plain bytes.
    Ground,
    /// After `ESC`.
    Esc,
    /// After `ESC _`.
    Apc,
    /// After `ESC P` and parameter bytes.
    Dcs,
    /// Inside an image sequence; `esc` when the last byte was `ESC`.
    Payload { kind: Kind, esc: bool },
}

/// Splits the PTY stream into VT bytes and image sequences.
#[derive(Debug)]
pub struct Splitter {
    state: State,
    /// Bytes of the escape sequence being recognised (`Esc`, `Apc`, `Dcs` states).
    prefix: Vec<u8>,
    /// Payload of the image sequence being read.
    payload: Vec<u8>,
    /// The current payload went over `limit` and is being dropped.
    overflow: bool,
    limit: usize,
}

impl Default for Splitter {
    fn default() -> Self {
        Self::new()
    }
}

impl Splitter {
    pub fn new() -> Self {
        Self::with_limit(PAYLOAD_LIMIT)
    }

    /// A splitter dropping payloads longer than `limit` bytes.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            state: State::Ground,
            prefix: Vec::new(),
            payload: Vec::new(),
            overflow: false,
            limit,
        }
    }

    /// Splits one read. Bytes of a sequence not finished at the end of `bytes` are kept
    /// for the next call.
    #[expect(
        clippy::too_many_lines,
        reason = "state machine over the bytes of a sequence"
    )]
    pub fn feed<'a>(&mut self, bytes: &'a [u8]) -> Vec<Chunk<'a>> {
        let mut out = Vec::new();
        // The escape sequence being recognised started in an earlier read: its bytes in
        // `prefix` were not emitted yet.
        let mut carried = matches!(self.state, State::Esc | State::Apc | State::Dcs);
        // Length of `prefix` coming from earlier reads.
        let mut carried_len = self.prefix.len();
        // Index in `bytes` of the `ESC` being recognised, when not carried.
        let mut prefix_start = 0;
        // Start of the VT bytes not emitted yet; `None` inside a payload.
        let mut run = match self.state {
            State::Payload { .. } => None,
            _ => Some(0),
        };

        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            match self.state {
                State::Ground => {
                    if b == ESC {
                        self.prefix.clear();
                        self.prefix.push(ESC);
                        self.state = State::Esc;
                        prefix_start = i;
                        carried = false;
                    } else {
                        i = next(bytes, i, |b| b == ESC);
                        continue;
                    }
                }
                State::Esc => match b {
                    b'_' => {
                        self.prefix.push(b);
                        self.state = State::Apc;
                    }
                    b'P' => {
                        self.prefix.push(b);
                        self.state = State::Dcs;
                    }
                    b'c' => {
                        self.pass(&mut out, &mut carried, carried_len);
                        let start = run.unwrap_or(i);
                        out.push(Chunk::Vt(Cow::Borrowed(&bytes[start..=i])));
                        out.push(Chunk::Reset);
                        run = Some(i + 1);
                    }
                    _ => {
                        // Handle `b` again in ground.
                        self.pass(&mut out, &mut carried, carried_len);
                        continue;
                    }
                },
                State::Apc => {
                    if b == b'G' {
                        self.start(
                            Kind::Kitty,
                            &mut out,
                            bytes,
                            &mut run,
                            carried,
                            prefix_start,
                        );
                    } else {
                        self.pass(&mut out, &mut carried, carried_len);
                        continue;
                    }
                }
                State::Dcs => {
                    if b == b'q' {
                        self.start(
                            Kind::Sixel,
                            &mut out,
                            bytes,
                            &mut run,
                            carried,
                            prefix_start,
                        );
                    } else if (0x30..=0x3f).contains(&b) && self.prefix.len() < 2 + MAX_DCS_PARAMS {
                        self.prefix.push(b);
                    } else {
                        self.pass(&mut out, &mut carried, carried_len);
                        continue;
                    }
                }
                State::Payload { kind, esc: true } => {
                    if b == b'\\' {
                        self.finish(kind, &mut out);
                        run = Some(i + 1);
                    } else {
                        // The `ESC` starts a new escape sequence: the payload is dropped,
                        // as `vte` would do.
                        self.abort();
                        self.prefix.clear();
                        self.prefix.push(ESC);
                        self.state = State::Esc;
                        if i == 0 {
                            carried = true;
                            carried_len = 1;
                            run = Some(0);
                        } else {
                            carried = false;
                            prefix_start = i - 1;
                            run = Some(i - 1);
                        }
                        continue;
                    }
                }
                State::Payload { kind, esc: false } => {
                    if b == ESC {
                        self.state = State::Payload { kind, esc: true };
                    } else if b == CAN || b == SUB {
                        // The string is cancelled; the byte itself goes to the parser.
                        self.abort();
                        self.state = State::Ground;
                        run = Some(i);
                    } else {
                        let end = next(bytes, i, |b| b == ESC || b == CAN || b == SUB);
                        self.push_payload(&bytes[i..end]);
                        i = end;
                        continue;
                    }
                }
            }
            i += 1;
        }

        let end = match self.state {
            State::Ground => Some(bytes.len()),
            State::Esc | State::Apc | State::Dcs if !carried => Some(prefix_start),
            _ => None,
        };
        if let (Some(start), Some(end)) = (run, end)
            && start < end
        {
            out.push(Chunk::Vt(Cow::Borrowed(&bytes[start..end])));
        }
        out
    }

    /// The escape sequence being recognised is not an image: back to ground, emitting
    /// its bytes carried from an earlier read.
    fn pass<'a>(&mut self, out: &mut Vec<Chunk<'a>>, carried: &mut bool, carried_len: usize) {
        if *carried {
            out.push(Chunk::Vt(Cow::Owned(self.prefix[..carried_len].to_vec())));
            *carried = false;
        }
        self.prefix.clear();
        self.state = State::Ground;
    }

    /// An image sequence starts: emits the VT bytes before its `ESC`.
    fn start<'a>(
        &mut self,
        kind: Kind,
        out: &mut Vec<Chunk<'a>>,
        bytes: &'a [u8],
        run: &mut Option<usize>,
        carried: bool,
        prefix_start: usize,
    ) {
        if let Some(start) = *run
            && !carried
            && start < prefix_start
        {
            out.push(Chunk::Vt(Cow::Borrowed(&bytes[start..prefix_start])));
        }
        *run = None;
        self.payload.clear();
        self.overflow = false;
        if kind == Kind::Sixel {
            let params = self.prefix[2..].to_vec();
            self.push_payload(&params);
            self.push_payload(b"q");
        }
        self.prefix.clear();
        self.state = State::Payload { kind, esc: false };
    }

    fn push_payload(&mut self, bytes: &[u8]) {
        if self.overflow {
            return;
        }
        if self.payload.len() + bytes.len() > self.limit {
            warn!("image sequence over {} bytes dropped", self.limit);
            self.overflow = true;
            self.payload = Vec::new();
            return;
        }
        self.payload.extend_from_slice(bytes);
    }

    /// The image sequence ends with `ESC \`.
    fn finish<'a>(&mut self, kind: Kind, out: &mut Vec<Chunk<'a>>) {
        let payload = std::mem::take(&mut self.payload);
        if !self.overflow {
            out.push(match kind {
                Kind::Kitty => Chunk::Kitty(payload),
                Kind::Sixel => Chunk::Sixel(payload),
            });
        }
        self.overflow = false;
        self.state = State::Ground;
    }

    /// The image sequence is cut short: drops its payload.
    fn abort(&mut self) {
        self.payload = Vec::new();
        self.overflow = false;
    }
}

/// Index of the first byte from `from` matching `stop`, or `bytes.len()`.
fn next(bytes: &[u8], from: usize, stop: impl Fn(u8) -> bool) -> usize {
    bytes[from..]
        .iter()
        .position(|&b| stop(b))
        .map_or(bytes.len(), |p| from + p)
}

#[cfg(test)]
mod tests;
