//! Private block signals scanner: finds Graphene's own OSC sequences, and the screen
//! clears, in the PTY byte stream.
//!
//! The shell hooks tell Graphene when a command starts and ends with a private OSC
//! carrying the session token:
//!
//! ```text
//! ESC ] 6973 ; <token> ; start ; <command line, base64> ST
//! ESC ] 6973 ; <token> ; duration ; <milliseconds> ST
//! ESC ] 6973 ; <token> ; end ; <exit status> ST
//! ESC ] 6973 ; <token> ; prompt [; indented] [; run] [; restore] ST
//! ESC ] 6973 ; <token> ; stashed ST
//! ```
//!
//! `duration` comes just before `end`, when the shell can time its commands.
//! `prompt` is sent before each prompt: the shell's line editor is about to read a
//! command line, with Graphene's editor key bindings installed. `indented` says the
//! shell indents the next lines of a command by the width of the prompt (fish).
//! `run` says the script can put the typed line aside for a command Graphene runs
//! (see [`crate::timeline::run`]): it answers `stashed` once the line is empty.
//! `restore` asks Graphene to have the line put back (bash).
//!
//! The signals of the remote sessions (`ssh-mode`, `enter`, `leave`, `cwd`,
//! `unsupported`) are described in [`crate::timeline::ssh`].
//!
//! `vte` drops unknown OSC without calling any handler, so the signals are found here,
//! before the parser. The same goes for the desktop notifications programs send with
//! OSC 9 (`ESC ] 9 ; <text> ST`) and OSC 777 (`ESC ] 777 ; notify ; <title> ; <body>
//! ST`), reported as [`Chunk::Notify`], and for the progress of OSC 9;4
//! (`ESC ] 9 ; 4 ; <state> [; <value>] ST`), reported as [`Chunk::Progress`] whatever
//! the token, so a program run without shell integration is still seen. xterm's
//! modifyOtherKeys requests (`CSI > 4 ; <level> m`, `CSI ? 4 m`) are found here too:
//! `alacritty_terminal` does not implement them. The scanner is incremental (a
//! sequence split across reads is still found) and never consumes bytes: every byte, signals included, comes back as
//! [`Chunk::Bytes`] so the `vte` parser still sees the whole stream.

use std::time::Duration;

use crate::terminal::progress::{ProgressReport, parse_progress};
use crate::timeline::ssh;

/// The private OSC number used for block signals. Checked unused in xterm's ctlseqs,
/// kitty, iTerm2, WezTerm and foot.
pub const GRAPHENE_OSC: u32 = 6973;

/// Longest decoded command line carried by a `start` signal; longer ones are reported
/// empty.
pub const MAX_COMMAND_LEN: usize = 64 * 1024;

/// OSC payload length after which a sequence that is not a signal is abandoned.
const MAX_OSC_LEN: usize = 4096;

/// OSC payload length after which a signal stops being collected: the base64 of the
/// longest command line, plus room for the number, the token and the kind.
const MAX_SIGNAL_LEN: usize = MAX_COMMAND_LEN.div_ceil(3) * 4 + 256;

/// Longest title or body of a notification, in characters.
pub const MAX_NOTICE_LEN: usize = 256;

/// Parameter bytes kept for a CSI sequence; longer parameters are never a clear nor a
/// modifyOtherKeys request.
const MAX_CSI_PARAMS: usize = 16;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
/// CAN and SUB abort a control sequence.
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// A block signal sent by the shell hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// A command starts. `command` is empty when the hook could not send it (too long,
    /// not valid base64).
    Start { command: String },
    /// How long the command ran, as measured by the shell. Sent just before `end`.
    Duration { duration: Duration },
    /// The command ended, with its exit status when given.
    End { status: Option<i32> },
    /// The command line was abandoned (Ctrl+C) without running anything. Sent just
    /// before the `prompt` of the next command line.
    Cancel,
    /// The shell is about to draw its prompt and read a command line. `indented`: the
    /// lines after the first one of the command are indented by the width of the
    /// prompt, blanks the shell draws and the command does not hold.
    Prompt {
        indented: bool,
        /// The script puts the typed line aside on demand.
        run: bool,
        /// The script holds a typed line to put back.
        restore: bool,
    },
    /// The typed line is put aside: the command line is empty.
    Stashed,
    /// The `ssh` wrapper asks for the integration mode of `host` (`user@host`).
    SshMode { id: u64, host: String },
    /// The shell integration runs on `host`, whose home directory is `home`.
    Enter { id: u64, host: String, home: String },
    /// The connection `id` ended, with the exit status of `ssh` when given.
    Leave { id: u64, status: Option<i32> },
    /// The current directory of the shell, sent before each prompt and each command.
    Cwd { path: String },
    /// A variable of the shell, sent before each command; `value` is empty when the
    /// variable is unset.
    Env { name: EnvName, value: String },
    /// No command blocks on `host`, for `reason`.
    Unsupported { host: String, reason: String },
}

/// The variables the hooks report in `env` signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvName {
    Path,
    Visual,
    Editor,
}

/// A desktop notification requested by a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// OSC 9 or OSC 777 `notify`. `title` is `None` for OSC 9, or when OSC 777 gave
    /// an empty one.
    Program { title: Option<String>, body: String },
}

/// A piece of the byte stream returned by [`Scanner::split`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chunk<'a> {
    /// Bytes to hand to the parser, in order.
    Bytes(&'a [u8]),
    /// A signal whose sequence ends with the previous `Bytes` chunk.
    Signal(Signal),
    /// `CSI 2 J` or `CSI 3 J`, ending with the previous `Bytes` chunk.
    Clear,
    /// A notification whose sequence ends with the previous `Bytes` chunk.
    Notify(Notice),
    /// An OSC 9;4 progress whose sequence ends with the previous `Bytes` chunk.
    Progress(ProgressReport),
    /// `CSI > 4 ; <level> m`: the program sets the modifyOtherKeys level (0, 1 or 2;
    /// 0 when the level is left out), ending with the previous `Bytes` chunk.
    ModifyOtherKeys(u8),
    /// `CSI ? 4 m`: the program asks for the modifyOtherKeys level, ending with the
    /// previous `Bytes` chunk.
    ModifyOtherKeysQuery,
}

/// What a finished sequence reports.
enum Event {
    Signal(Signal),
    Clear,
    Notify(Notice),
    Progress(ProgressReport),
    ModifyOtherKeys(u8),
    ModifyOtherKeysQuery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Ground,
    /// `ESC` seen outside an OSC.
    Escape,
    /// Inside `ESC [`, collecting the parameters.
    Csi,
    /// Inside `ESC ]`, collecting the payload.
    Osc,
    /// `ESC` seen inside an OSC: `\` ends it.
    OscEscape,
    /// Overlong OSC: skipped up to its terminator.
    Abandoned,
    /// `ESC` seen inside an abandoned OSC.
    AbandonedEscape,
}

/// Incremental finder of the block signals and screen clears. Keeps its state between
/// reads.
#[derive(Debug)]
pub struct Scanner {
    /// `6973;<token>;`: the prefix of every signal of this session.
    prefix: Vec<u8>,
    state: State,
    payload: Vec<u8>,
    /// The signal payload went over [`MAX_SIGNAL_LEN`]: the rest was dropped.
    overflowed: bool,
    /// CSI parameters, or `None` once they can no longer form a sequence of interest.
    csi: Option<Vec<u8>>,
}

impl Scanner {
    /// A scanner reporting only the signals carrying `token`. An empty token matches
    /// no signal. Notifications and progress carry no token and are always reported.
    pub fn new(token: &str) -> Self {
        let prefix = if token.is_empty() {
            Vec::new()
        } else {
            format!("{GRAPHENE_OSC};{token};").into_bytes()
        };
        Self {
            prefix,
            state: State::Ground,
            payload: Vec::new(),
            overflowed: false,
            csi: None,
        }
    }

    /// Splits `bytes` into byte chunks and the signals or clears found at their end.
    /// Concatenating the `Bytes` chunks gives back `bytes` unchanged.
    pub fn split<'s, 'a>(&'s mut self, bytes: &'a [u8]) -> Split<'s, 'a> {
        Split {
            scanner: self,
            bytes,
            pos: 0,
            pending: None,
        }
    }

    /// Advances the state machine by one byte; returns an event when a sequence ends.
    fn step(&mut self, byte: u8) -> Option<Event> {
        match self.state {
            State::Ground => {
                if byte == ESC {
                    self.state = State::Escape;
                }
                None
            }
            State::Escape => {
                self.escape(byte);
                None
            }
            State::Csi => self.csi(byte),
            State::Osc => {
                match byte {
                    BEL => return self.finish(),
                    ESC => self.state = State::OscEscape,
                    CAN | SUB => self.reset(),
                    _ => self.push(byte),
                }
                None
            }
            State::OscEscape => {
                if byte == b'\\' {
                    return self.finish();
                }
                // Any other byte aborts the OSC and starts a new escape sequence.
                self.payload.clear();
                self.overflowed = false;
                self.escape(byte);
                None
            }
            State::Abandoned => {
                match byte {
                    BEL | CAN | SUB => self.state = State::Ground,
                    ESC => self.state = State::AbandonedEscape,
                    _ => {}
                }
                None
            }
            State::AbandonedEscape => {
                if byte == b'\\' {
                    self.state = State::Ground;
                } else {
                    self.escape(byte);
                }
                None
            }
        }
    }

    /// Handles the byte following an `ESC`.
    fn escape(&mut self, byte: u8) {
        self.state = match byte {
            b']' => {
                self.payload.clear();
                self.overflowed = false;
                State::Osc
            }
            b'[' => {
                self.csi = Some(Vec::new());
                State::Csi
            }
            ESC => State::Escape,
            _ => State::Ground,
        };
    }

    /// Handles a byte inside a CSI sequence.
    fn csi(&mut self, byte: u8) -> Option<Event> {
        match byte {
            ESC => {
                self.csi = None;
                self.state = State::Escape;
                None
            }
            CAN | SUB => {
                self.csi = None;
                self.state = State::Ground;
                None
            }
            // Parameter bytes.
            0x30..=0x3f => {
                if let Some(params) = &mut self.csi {
                    if params.len() < MAX_CSI_PARAMS {
                        params.push(byte);
                    } else {
                        self.csi = None;
                    }
                }
                None
            }
            // Intermediate bytes: never part of a sequence of interest.
            0x20..=0x2f => {
                self.csi = None;
                None
            }
            // Final byte.
            0x40..=0x7e => {
                self.state = State::Ground;
                csi_event(&self.csi.take()?, byte)
            }
            // C0 controls are executed inside a CSI without ending it; other bytes
            // spoil the sequence.
            0x00..=0x1f => None,
            _ => {
                self.csi = None;
                None
            }
        }
    }

    /// Adds a byte to the OSC payload, within the caps.
    fn push(&mut self, byte: u8) {
        if self.overflowed {
            return;
        }
        if self.payload.len() < MAX_OSC_LEN {
            self.payload.push(byte);
        } else if self.is_signal() {
            if self.payload.len() < MAX_SIGNAL_LEN {
                self.payload.push(byte);
            } else {
                self.overflowed = true;
            }
        } else {
            self.payload.clear();
            self.state = State::Abandoned;
        }
    }

    /// Whether the payload collected so far is a signal of this session.
    fn is_signal(&self) -> bool {
        !self.prefix.is_empty() && self.payload.starts_with(&self.prefix)
    }

    fn reset(&mut self) {
        self.payload.clear();
        self.overflowed = false;
        self.state = State::Ground;
    }

    /// Ends the current OSC and parses its payload.
    fn finish(&mut self) -> Option<Event> {
        let event = if self.is_signal() {
            parse(&self.payload[self.prefix.len()..], self.overflowed).map(Event::Signal)
        } else if let Some(report) = parse_progress(&self.payload) {
            Some(Event::Progress(report))
        } else {
            parse_notice(&self.payload).map(Event::Notify)
        };
        self.reset();
        event
    }
}

/// What a finished CSI sequence with these parameters and final byte reports.
fn csi_event(params: &[u8], final_byte: u8) -> Option<Event> {
    match (final_byte, params) {
        (b'J', b"2" | b"3") => Some(Event::Clear),
        (b'm', b"?4") => Some(Event::ModifyOtherKeysQuery),
        (b'm', [b'>', b'4', rest @ ..]) => {
            let level = match rest {
                [] | [b';'] => 0,
                [b';', digit @ b'0'..=b'2'] => digit - b'0',
                _ => return None,
            };
            Some(Event::ModifyOtherKeys(level))
        }
        _ => None,
    }
}

/// Iterator returned by [`Scanner::split`].
pub struct Split<'s, 'a> {
    scanner: &'s mut Scanner,
    bytes: &'a [u8],
    pos: usize,
    pending: Option<Event>,
}

impl<'a> Iterator for Split<'_, 'a> {
    type Item = Chunk<'a>;

    fn next(&mut self) -> Option<Chunk<'a>> {
        if let Some(event) = self.pending.take() {
            return Some(match event {
                Event::Signal(signal) => Chunk::Signal(signal),
                Event::Clear => Chunk::Clear,
                Event::Notify(notice) => Chunk::Notify(notice),
                Event::Progress(report) => Chunk::Progress(report),
                Event::ModifyOtherKeys(level) => Chunk::ModifyOtherKeys(level),
                Event::ModifyOtherKeysQuery => Chunk::ModifyOtherKeysQuery,
            });
        }
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        for (offset, &byte) in self.bytes[start..].iter().enumerate() {
            if let Some(event) = self.scanner.step(byte) {
                let end = start + offset + 1;
                self.pos = end;
                self.pending = Some(event);
                return Some(Chunk::Bytes(&self.bytes[start..end]));
            }
        }
        self.pos = self.bytes.len();
        Some(Chunk::Bytes(&self.bytes[start..]))
    }
}

/// Parses what follows `6973;<token>;`. `overflowed` means the payload was cut.
fn parse(rest: &[u8], overflowed: bool) -> Option<Signal> {
    let mut parts = rest.splitn(2, |&b| b == b';');
    let kind = parts.next()?;
    let value = parts.next().unwrap_or_default();
    match kind {
        b"start" => {
            let command = if overflowed {
                String::new()
            } else {
                decode_base64(value)
                    .filter(|bytes| bytes.len() <= MAX_COMMAND_LEN)
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                    .unwrap_or_default()
            };
            Some(Signal::Start { command })
        }
        b"duration" if !overflowed => {
            let millis = std::str::from_utf8(value).ok()?.parse().ok()?;
            Some(Signal::Duration {
                duration: Duration::from_millis(millis),
            })
        }
        b"end" if !overflowed => {
            let status = std::str::from_utf8(value)
                .ok()
                .and_then(|value| value.parse().ok());
            Some(Signal::End { status })
        }
        b"cancel" if !overflowed => Some(Signal::Cancel),
        b"prompt" if !overflowed => {
            let has = |flag: &[u8]| value.split(|&b| b == b';').any(|field| field == flag);
            Some(Signal::Prompt {
                indented: has(b"indented"),
                run: has(b"run"),
                restore: has(b"restore"),
            })
        }
        b"stashed" if !overflowed => Some(Signal::Stashed),
        b"env" if !overflowed => parse_env(value),
        kind if !overflowed => ssh::parse(kind, value),
        _ => None,
    }
}

/// Parses `<NAME>=<raw value>`; `None` for another name or a value holding a control
/// character.
fn parse_env(field: &[u8]) -> Option<Signal> {
    let mut parts = field.splitn(2, |&b| b == b'=');
    let name = match parts.next()? {
        b"PATH" => EnvName::Path,
        b"VISUAL" => EnvName::Visual,
        b"EDITOR" => EnvName::Editor,
        _ => return None,
    };
    let value = String::from_utf8_lossy(parts.next()?).into_owned();
    (!value.chars().any(char::is_control)).then_some(Signal::Env { name, value })
}

/// Parses an OSC payload as a notification: `9;<text>` or
/// `777;notify;<title>;<body>`. ConEmu's OSC 9 sub-commands (`9;1` to `9;12`, such as
/// `9;4` progress) and the other OSC 777 sub-commands are not notifications.
fn parse_notice(payload: &[u8]) -> Option<Notice> {
    if let Some(text) = payload.strip_prefix(b"9;") {
        let code_len = text.iter().take_while(|b| b.is_ascii_digit()).count();
        let is_conemu = matches!(text.get(code_len), None | Some(b';'))
            && std::str::from_utf8(&text[..code_len])
                .ok()
                .and_then(|code| code.parse::<u32>().ok())
                .is_some_and(|code| (1..=12).contains(&code));
        if is_conemu {
            return None;
        }
        let body = sanitize(text);
        return (!body.is_empty()).then_some(Notice::Program { title: None, body });
    }
    let rest = payload.strip_prefix(b"777;notify")?;
    let rest = match rest.split_first() {
        None => &[][..],
        Some((b';', rest)) => rest,
        Some(_) => return None,
    };
    let mut parts = rest.splitn(2, |&b| b == b';');
    let title = sanitize(parts.next().unwrap_or_default());
    let body = sanitize(parts.next().unwrap_or_default());
    if title.is_empty() && body.is_empty() {
        return None;
    }
    let title = (!title.is_empty()).then_some(title);
    Some(Notice::Program { title, body })
}

/// Decodes notification text: lossy UTF-8, control characters removed, cut at
/// [`MAX_NOTICE_LEN`] characters.
fn sanitize(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NOTICE_LEN)
        .collect()
}

/// Decodes standard base64, padded or not, ignoring ASCII whitespace. `None` when a
/// byte is outside the alphabet or the length is impossible.
pub(super) fn decode_base64(input: &[u8]) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        Some(match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }

    let digits: Vec<u8> = input
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    let padding = digits.iter().rev().take_while(|&&b| b == b'=').count();
    if padding > 2 || (padding > 0 && !digits.len().is_multiple_of(4)) {
        return None;
    }
    let digits = &digits[..digits.len() - padding];
    if digits.len() % 4 == 1 {
        return None;
    }

    let mut out = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    for group in digits.chunks(4) {
        let mut acc = 0u32;
        for &byte in group {
            acc = (acc << 6) | value(byte)?;
        }
        acc <<= 6 * (4 - group.len() as u32);
        let bytes = acc.to_be_bytes();
        out.extend_from_slice(&bytes[1..group.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::progress::ProgressState;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    /// What a read gave, bytes left out.
    #[derive(Debug, PartialEq, Eq)]
    enum Seen {
        Signal(Signal),
        Clear,
        Notify(Notice),
        Progress(ProgressReport),
        ModifyOtherKeys(u8),
        ModifyOtherKeysQuery,
    }

    /// Feeds `reads` through one scanner; returns the concatenated bytes and the events.
    fn scan(reads: &[&[u8]]) -> (Vec<u8>, Vec<Seen>) {
        let mut scanner = Scanner::new(TOKEN);
        let mut bytes = Vec::new();
        let mut seen = Vec::new();
        for read in reads {
            for chunk in scanner.split(read) {
                match chunk {
                    Chunk::Bytes(b) => bytes.extend_from_slice(b),
                    Chunk::Signal(s) => seen.push(Seen::Signal(s)),
                    Chunk::Clear => seen.push(Seen::Clear),
                    Chunk::Notify(n) => seen.push(Seen::Notify(n)),
                    Chunk::Progress(p) => seen.push(Seen::Progress(p)),
                    Chunk::ModifyOtherKeys(level) => seen.push(Seen::ModifyOtherKeys(level)),
                    Chunk::ModifyOtherKeysQuery => seen.push(Seen::ModifyOtherKeysQuery),
                }
            }
        }
        (bytes, seen)
    }

    fn events(reads: &[&[u8]]) -> Vec<Seen> {
        let (bytes, seen) = scan(reads);
        assert_eq!(bytes, reads.concat(), "bytes must pass through unchanged");
        seen
    }

    fn encode_base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for group in bytes.chunks(3) {
            let mut acc = 0u32;
            for (i, &b) in group.iter().enumerate() {
                acc |= (b as u32) << (16 - 8 * i);
            }
            for i in 0..4 {
                if i <= group.len() {
                    out.push(ALPHABET[((acc >> (18 - 6 * i)) & 0x3f) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    fn start(command: &str) -> Vec<u8> {
        format!(
            "\x1b]6973;{TOKEN};start;{}\x1b\\",
            encode_base64(command.as_bytes())
        )
        .into_bytes()
    }

    fn started(command: &str) -> Seen {
        Seen::Signal(Signal::Start {
            command: command.to_owned(),
        })
    }

    fn ended(status: Option<i32>) -> Seen {
        Seen::Signal(Signal::End { status })
    }

    #[test]
    fn duration_is_read_in_milliseconds_and_an_invalid_one_ignored() {
        assert_eq!(
            parse(b"duration;1234", false),
            Some(Signal::Duration {
                duration: Duration::from_millis(1234)
            })
        );
        for invalid in [
            "duration",
            "duration;",
            "duration;-1",
            "duration;1.5",
            "duration;x",
        ] {
            assert_eq!(parse(invalid.as_bytes(), false), None, "{invalid}");
        }
        assert_eq!(parse(b"duration;1", true), None);
    }

    #[test]
    fn start_and_end() {
        let mut stream = b"$ ".to_vec();
        stream.extend(start("ls -l"));
        stream.extend_from_slice(b"out\n");
        stream.extend_from_slice(format!("\x1b]6973;{TOKEN};end;0\x1b\\").as_bytes());
        assert_eq!(events(&[&stream]), [started("ls -l"), ended(Some(0))]);
    }

    #[test]
    fn both_terminators() {
        let bel = format!("\x1b]6973;{TOKEN};end;1\x07");
        let st = format!("\x1b]6973;{TOKEN};end;2\x1b\\");
        assert_eq!(
            events(&[bel.as_bytes(), st.as_bytes()]),
            [ended(Some(1)), ended(Some(2))]
        );
    }

    #[test]
    fn end_status_forms() {
        let end = |value: &str| format!("\x1b]6973;{TOKEN};end{value}\x07");
        assert_eq!(events(&[end(";-1").as_bytes()]), [ended(Some(-1))]);
        assert_eq!(events(&[end(";127").as_bytes()]), [ended(Some(127))]);
        assert_eq!(events(&[end("").as_bytes()]), [ended(None)]);
        assert_eq!(events(&[end(";").as_bytes()]), [ended(None)]);
        assert_eq!(events(&[end(";oops").as_bytes()]), [ended(None)]);
    }

    #[test]
    fn signal_follows_the_bytes_of_its_sequence() {
        let mut scanner = Scanner::new(TOKEN);
        let end = format!("ab\x1b]6973;{TOKEN};end;0\x07cd");
        let chunks: Vec<_> = scanner.split(end.as_bytes()).collect();
        assert_eq!(
            chunks,
            [
                Chunk::Bytes(&end.as_bytes()[..end.len() - 2]),
                Chunk::Signal(Signal::End { status: Some(0) }),
                Chunk::Bytes(b"cd"),
            ]
        );
    }

    #[test]
    fn wrong_or_missing_token_is_passed_through() {
        let other = "ffffffffffffffffffffffffffffffff";
        let stream = format!(
            "\x1b]6973;{other};end;0\x07\x1b]6973;;end;0\x07\x1b]6973;end;0\x07\
             \x1b]6973;{TOKEN}x;end;0\x07"
        );
        assert!(events(&[stream.as_bytes()]).is_empty());
    }

    #[test]
    fn empty_token_matches_nothing() {
        let mut scanner = Scanner::new("");
        assert!(
            scanner
                .split(b"\x1b]6973;;end;0\x07")
                .all(|chunk| matches!(chunk, Chunk::Bytes(_)))
        );
    }

    #[test]
    fn prompt_signal() {
        let stream = format!("\x1b]6973;{TOKEN};prompt\x1b\\$ \x1b]6973;{TOKEN};prompt;x\x07");
        assert_eq!(
            events(&[stream.as_bytes()]),
            [
                Seen::Signal(Signal::Prompt {
                    indented: false,
                    run: false,
                    restore: false,
                }),
                Seen::Signal(Signal::Prompt {
                    indented: false,
                    run: false,
                    restore: false,
                })
            ]
        );
    }

    #[test]
    fn prompt_signal_tells_the_continuation_indent() {
        let stream = format!("\x1b]6973;{TOKEN};prompt;indented\x1b\\");
        assert_eq!(
            events(&[stream.as_bytes()]),
            [Seen::Signal(Signal::Prompt {
                indented: true,
                run: false,
                restore: false,
            })]
        );
    }

    #[test]
    fn cancel_signal() {
        let stream = format!("\x1b]6973;{TOKEN};cancel\x1b\\\x1b]6973;{TOKEN};prompt\x07");
        assert_eq!(
            events(&[stream.as_bytes()]),
            [
                Seen::Signal(Signal::Cancel),
                Seen::Signal(Signal::Prompt {
                    indented: false,
                    run: false,
                    restore: false,
                })
            ]
        );
    }

    #[test]
    fn unknown_kind_is_ignored() {
        let stream = format!("\x1b]6973;{TOKEN};input;x\x07\x1b]6973;{TOKEN}\x07");
        assert!(events(&[stream.as_bytes()]).is_empty());
    }

    #[test]
    fn command_may_hold_control_characters() {
        let command = "printf 'a;b\x07c\x1b'";
        assert_eq!(events(&[&start(command)]), [started(command)]);
    }

    #[test]
    fn invalid_base64_gives_an_empty_command() {
        let stream = format!(
            "\x1b]6973;{TOKEN};start;not base64!\x07\x1b]6973;{TOKEN};start;QQ=\x07\
             \x1b]6973;{TOKEN};start\x07"
        );
        assert_eq!(
            events(&[stream.as_bytes()]),
            [started(""), started(""), started("")]
        );
    }

    #[test]
    fn unpadded_base64_is_accepted() {
        let stream = format!("\x1b]6973;{TOKEN};start;bHM\x07");
        assert_eq!(events(&[stream.as_bytes()]), [started("ls")]);
    }

    #[test]
    fn command_at_the_cap_is_kept() {
        let command = "x".repeat(MAX_COMMAND_LEN);
        assert_eq!(events(&[&start(&command)]), [started(&command)]);
    }

    #[test]
    fn command_over_the_cap_is_empty() {
        let command = "x".repeat(MAX_COMMAND_LEN + 1);
        assert_eq!(events(&[&start(&command)]), [started("")]);
        // Far over the cap: the payload is cut but the signal still comes through.
        let command = "x".repeat(MAX_COMMAND_LEN * 3);
        let mut stream = start(&command);
        stream.extend(start("next"));
        assert_eq!(events(&[&stream]), [started(""), started("next")]);
    }

    #[test]
    fn overlong_unrelated_osc_is_abandoned() {
        let mut long = b"\x1b]0;".to_vec();
        long.extend(std::iter::repeat_n(b'x', MAX_OSC_LEN + 10));
        long.extend_from_slice(b"\x1b\\");
        long.extend_from_slice(format!("\x1b]6973;{TOKEN};end;3\x07").as_bytes());
        assert_eq!(events(&[&long]), [ended(Some(3))]);
    }

    #[test]
    fn sequence_split_across_reads() {
        let stream = start("make test");
        for cut in 0..=stream.len() {
            assert_eq!(
                events(&[&stream[..cut], &stream[cut..]]),
                [started("make test")],
                "cut at {cut}"
            );
        }
        let end = format!("\x1b]6973;{TOKEN};end;42\x1b\\");
        let end = end.as_bytes();
        assert_eq!(
            events(&[
                &end[..1],
                &end[1..10],
                &end[10..end.len() - 1],
                &end[end.len() - 1..]
            ]),
            [ended(Some(42))]
        );
    }

    #[test]
    fn cancelled_signal_is_dropped() {
        let stream = format!("\x1b]6973;{TOKEN};end;0\x18\x07");
        assert!(events(&[stream.as_bytes()]).is_empty());
    }

    #[test]
    fn osc_133_and_8_are_no_longer_reported() {
        let stream = b"\x1b]133;A\x07$ \x1b]133;B\x07ls\n\x1b]133;C\x07out\n\
            \x1b]133;D;0\x07\x1b]8;;http://x\x07link\x1b]8;;\x07";
        assert!(events(&[stream]).is_empty());
    }

    #[test]
    fn clear_screen_and_scrollback() {
        assert_eq!(events(&[b"\x1b[H\x1b[2J"]), [Seen::Clear]);
        assert_eq!(events(&[b"\x1b[3J"]), [Seen::Clear]);
        assert_eq!(
            events(&[b"\x1b[H\x1b[2J\x1b[3J"]),
            [Seen::Clear, Seen::Clear]
        );
    }

    #[test]
    fn clear_split_across_reads() {
        assert_eq!(events(&[b"\x1b", b"[", b"2", b"J"]), [Seen::Clear]);
    }

    #[test]
    fn other_csi_are_ignored() {
        let stream = b"\x1b[J\x1b[0J\x1b[1J\x1b[22J\x1b[?2J\x1b[2;3J\x1b[2 J\x1b[2K\
            \x1b[31m\x1b[2H";
        assert!(events(&[stream]).is_empty());
    }

    #[test]
    fn interrupted_csi_is_not_a_clear() {
        assert!(events(&[b"\x1b[2\x18J\x1b[2\x1b[31m"]).is_empty());
        // ESC inside a CSI starts a new sequence, which can be a clear.
        assert_eq!(events(&[b"\x1b[2\x1b[3J"]), [Seen::Clear]);
    }

    #[test]
    fn control_inside_csi_keeps_the_sequence() {
        assert_eq!(events(&[b"\x1b[2\nJ"]), [Seen::Clear]);
    }

    #[test]
    fn modify_other_keys_levels() {
        assert_eq!(
            events(&[b"\x1b[>4;1m\x1b[>4;2m\x1b[>4;0m"]),
            [
                Seen::ModifyOtherKeys(1),
                Seen::ModifyOtherKeys(2),
                Seen::ModifyOtherKeys(0)
            ]
        );
        // A left-out level resets it, as in xterm.
        assert_eq!(
            events(&[b"\x1b[>4m\x1b[>4;m"]),
            [Seen::ModifyOtherKeys(0), Seen::ModifyOtherKeys(0)]
        );
    }

    #[test]
    fn fish_4_prompt_signal_after_modify_other_keys() {
        // What fish 4.9 writes before each prompt: modifyOtherKeys 1 on, then the
        // prompt signal of the Graphene integration.
        let prompt =
            format!("\x1b[?2004h\x1b[?2031h\x1b[>4;1m\x1b=\x1b]6973;{TOKEN};prompt\x1b\\> ");
        assert_eq!(
            events(&[prompt.as_bytes()]),
            [
                Seen::ModifyOtherKeys(1),
                Seen::Signal(Signal::Prompt {
                    indented: false,
                    run: false,
                    restore: false,
                })
            ]
        );
    }

    #[test]
    fn vim_9_modify_other_keys_start_and_exit() {
        // What Vim 9.2 writes at start and exit with TERM=xterm-256color, mixed with its
        // other private modes: level 2 on, then reset with a left-out level.
        let start = b"\x1b[?1006;1000h\x1b[?1049h\x1b[22;0;0t\x1b[>4;2m\x1b[?1h\x1b=\x1b[?2004h";
        let exit = b"\x1b[?2004l\x1b[>4;m\x1b[23;2t\x1b[?1l\x1b>\x1b[?1049l\x1b[23;0;0t\x1b[>4;m";
        assert_eq!(
            events(&[start, exit]),
            [
                Seen::ModifyOtherKeys(2),
                Seen::ModifyOtherKeys(0),
                Seen::ModifyOtherKeys(0)
            ]
        );
    }

    #[test]
    fn modify_other_keys_query() {
        assert_eq!(events(&[b"\x1b[?4m"]), [Seen::ModifyOtherKeysQuery]);
    }

    #[test]
    fn modify_other_keys_follows_the_bytes_of_its_sequence() {
        let mut scanner = Scanner::new(TOKEN);
        let chunks: Vec<_> = scanner.split(b"a\x1b[>4;2mb\x1b[?4mc").collect();
        assert_eq!(
            chunks,
            [
                Chunk::Bytes(b"a\x1b[>4;2m"),
                Chunk::ModifyOtherKeys(2),
                Chunk::Bytes(b"b\x1b[?4m"),
                Chunk::ModifyOtherKeysQuery,
                Chunk::Bytes(b"c"),
            ]
        );
    }

    #[test]
    fn modify_other_keys_split_across_reads() {
        let stream = b"\x1b[>4;2m\x1b[?4m";
        for cut in 1..stream.len() {
            assert_eq!(
                events(&[&stream[..cut], &stream[cut..]]),
                [Seen::ModifyOtherKeys(2), Seen::ModifyOtherKeysQuery],
                "cut at {cut}"
            );
        }
        let bytes: Vec<&[u8]> = stream.chunks(1).collect();
        assert_eq!(
            events(&bytes),
            [Seen::ModifyOtherKeys(2), Seen::ModifyOtherKeysQuery]
        );
    }

    #[test]
    fn other_modify_other_keys_sequences_are_ignored() {
        // Unknown level, extra parameter, another resource, no `>`, SGR, an
        // intermediate byte, another final byte, another query, an aborted sequence.
        let stream = b"\x1b[>4;3m\x1b[>4;1;2m\x1b[>4;12m\x1b[>5;1m\x1b[4;1m\x1b[4m\
            \x1b[>4;1 m\x1b[>4;1n\x1b[?4n\x1b[?4;1m\x1b[?14m\x1b[>4;1\x18m";
        assert!(events(&[stream]).is_empty());
    }

    #[test]
    fn esc_bracket_inside_osc_aborts_it() {
        let stream = b"\x1b]0;\x1b[2J\x07";
        // The ESC aborts the OSC and starts the CSI, as vte does.
        assert_eq!(events(&[stream]), [Seen::Clear]);
    }

    #[test]
    fn empty_input_gives_no_chunk() {
        let mut scanner = Scanner::new(TOKEN);
        assert_eq!(scanner.split(b"").count(), 0);
    }

    #[test]
    fn decode_base64_rejects_bad_lengths() {
        assert_eq!(decode_base64(b"").as_deref(), Some(&b""[..]));
        assert_eq!(decode_base64(b"QUJD").as_deref(), Some(&b"ABC"[..]));
        assert_eq!(decode_base64(b"QUI=").as_deref(), Some(&b"AB"[..]));
        assert_eq!(decode_base64(b"QQ==").as_deref(), Some(&b"A"[..]));
        assert_eq!(decode_base64(b"QUJ\nD").as_deref(), Some(&b"ABC"[..]));
        assert!(decode_base64(b"Q").is_none());
        assert!(decode_base64(b"QQ===").is_none());
        assert!(decode_base64(b"Q=Q=").is_none());
    }

    fn notified(title: Option<&str>, body: &str) -> Seen {
        Seen::Notify(Notice::Program {
            title: title.map(str::to_owned),
            body: body.to_owned(),
        })
    }

    #[test]
    fn osc_9_with_both_terminators() {
        assert_eq!(
            events(&[b"\x1b]9;build done\x07", b"\x1b]9;tests done\x1b\\"]),
            [notified(None, "build done"), notified(None, "tests done")]
        );
    }

    #[test]
    fn osc_777_notify() {
        assert_eq!(
            events(&[b"\x1b]777;notify;Claude;needs input; now\x1b\\"]),
            [notified(Some("Claude"), "needs input; now")]
        );
        assert_eq!(
            events(&[b"\x1b]777;notify;;body\x07\x1b]777;notify;Title\x07"]),
            [notified(None, "body"), notified(Some("Title"), "")]
        );
    }

    #[test]
    fn notification_follows_the_bytes_of_its_sequence() {
        let mut scanner = Scanner::new(TOKEN);
        let stream = b"a\x1b]9;hi\x07b";
        let chunks: Vec<_> = scanner.split(stream).collect();
        assert_eq!(
            chunks,
            [
                Chunk::Bytes(&stream[..stream.len() - 1]),
                Chunk::Notify(Notice::Program {
                    title: None,
                    body: "hi".to_owned()
                }),
                Chunk::Bytes(b"b"),
            ]
        );
    }

    #[test]
    fn notification_split_across_reads() {
        let stream = b"\x1b]777;notify;T;B\x1b\\";
        for cut in 0..=stream.len() {
            assert_eq!(
                events(&[&stream[..cut], &stream[cut..]]),
                [notified(Some("T"), "B")],
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn conemu_sub_commands_are_not_notifications() {
        let stream = b"\x1b]9;4;9;50\x07\x1b]9;4\x07\x1b]9;9;/home\x07\x1b]9;1\x07\x1b]9;12;x\x07\
            \x1b]9;1;\x07";
        assert!(events(&[stream]).is_empty());
        // Numbers outside 1 to 12, or followed by text, are plain notifications.
        assert_eq!(
            events(&[b"\x1b]9;13\x07\x1b]9;0;x\x07\x1b]9;4 done\x07"]),
            [
                notified(None, "13"),
                notified(None, "0;x"),
                notified(None, "4 done")
            ]
        );
    }

    #[test]
    fn other_osc_777_and_empty_notifications_are_ignored() {
        let stream = b"\x1b]777;preexec;x\x07\x1b]777;notifyx;a;b\x07\x1b]777;notify\x07\
            \x1b]777;notify;;\x07\x1b]9;\x07\x1b]9\x07\x1b]99;x\x07";
        assert!(events(&[stream]).is_empty());
    }

    #[test]
    fn notification_text_is_sanitized() {
        let long = "é".repeat(MAX_NOTICE_LEN + 10);
        let mut stream = format!("\x1b]777;notify;{long};a\tb\x7fc\x1b\\").into_bytes();
        stream.extend_from_slice(b"\x1b]9;bad \xff utf8\x07");
        assert_eq!(
            events(&[&stream]),
            [
                notified(Some(&"é".repeat(MAX_NOTICE_LEN)), "abc"),
                notified(None, "bad \u{fffd} utf8")
            ]
        );
    }

    #[test]
    fn signals_still_win_over_notifications() {
        let stream = format!("\x1b]9;x\x07\x1b]6973;{TOKEN};end;0\x07");
        assert_eq!(
            events(&[stream.as_bytes()]),
            [notified(None, "x"), ended(Some(0))]
        );
    }

    fn progress(state: ProgressState, value: Option<u8>) -> Seen {
        Seen::Progress(ProgressReport::Set { state, value })
    }

    #[test]
    fn progress_with_both_terminators() {
        assert_eq!(
            events(&[b"\x1b]9;4;1;40\x07", b"\x1b]9;4;3\x1b\\", b"\x1b]9;4;0\x07"]),
            [
                progress(ProgressState::Normal, Some(40)),
                progress(ProgressState::Indeterminate, None),
                Seen::Progress(ProgressReport::Clear),
            ]
        );
    }

    #[test]
    fn progress_split_across_reads() {
        let stream = b"\x1b]9;4;2;75\x1b\\";
        for cut in 0..=stream.len() {
            assert_eq!(
                events(&[&stream[..cut], &stream[cut..]]),
                [progress(ProgressState::Error, Some(75))],
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn progress_follows_the_bytes_of_its_sequence() {
        let mut scanner = Scanner::new(TOKEN);
        let stream = b"a\x1b]9;4;4;5\x07b";
        let chunks: Vec<_> = scanner.split(stream).collect();
        assert_eq!(
            chunks,
            [
                Chunk::Bytes(&stream[..stream.len() - 1]),
                Chunk::Progress(ProgressReport::Set {
                    state: ProgressState::Paused,
                    value: Some(5)
                }),
                Chunk::Bytes(b"b"),
            ]
        );
    }

    #[test]
    fn progress_needs_no_token() {
        let mut scanner = Scanner::new("");
        let stream = b"x\x1b]9;4;1;10\x07y";
        let mut bytes = Vec::new();
        let mut reports = Vec::new();
        for chunk in scanner.split(stream) {
            match chunk {
                Chunk::Bytes(b) => bytes.extend_from_slice(b),
                Chunk::Progress(report) => reports.push(report),
                other => panic!("unexpected {other:?}"),
            }
        }
        assert_eq!(bytes, stream);
        assert_eq!(
            reports,
            [ProgressReport::Set {
                state: ProgressState::Normal,
                value: Some(10)
            }]
        );
    }

    #[test]
    fn plain_osc_9_is_not_progress() {
        assert_eq!(
            events(&[b"\x1b]9;4 done\x07\x1b]9;40%\x07"]),
            [notified(None, "4 done"), notified(None, "40%")]
        );
    }
}
