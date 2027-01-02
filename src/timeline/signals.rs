//! Private block signals scanner: finds Graphene's own OSC sequences, and the screen
//! clears, in the PTY byte stream.
//!
//! The shell hooks tell Graphene when a command starts and ends with a private OSC
//! carrying the session token, or on a host reached by `ssh` the token of that
//! connection ([`Origin`]):
//!
//! ```text
//! ESC ] 6973 ; <token> ; time ; <Unix seconds> ST
//! ESC ] 6973 ; <token> ; start ; <command line, base64> ST
//! ESC ] 6973 ; <token> ; duration ; <milliseconds> ST
//! ESC ] 6973 ; <token> ; end ; <exit status> ST
//! ESC ] 6973 ; <token> ; prompt [; indented] [; run] [; restore] ST
//! ESC ] 6973 ; <token> ; stashed ST
//! ```
//!
//! `time` comes just before `start`, when the shell can read its clock.
//! `duration` comes just before `end`, when the shell can time its commands.
//! `prompt` is sent before each prompt: the shell's line editor is about to read a
//! command line, with Graphene's editor key bindings installed. `indented` says the
//! shell indents the next lines of a command by the width of the prompt (fish).
//! `run` says the script can put the typed line aside for a command Graphene runs
//! (see [`crate::timeline::run`]): it answers `stashed` once the line is empty.
//! `restore` asks Graphene to have the line put back (bash).
//!
//! The signals of the remote sessions (`ssh-mode`, `enter`, `leave`, `cwd`,
//! `unsupported`), and of the shells opened inside an integrated one (`shell-mode`), are
//! described in [`crate::timeline::ssh`].
//!
//! The standard marks of a command, `ESC ] 133 ; C [; ...] ST` (it starts) and
//! `ESC ] 133 ; D [; <status> [; ...]] ST` (it ends), are reported as [`Chunk::Mark`],
//! whatever the token: other shells send them (see [`crate::timeline::marks`]). The
//! prompt marks (`A`, `B`) are ignored. The directory of a shell, `ESC ] 7 ;
//! file://<host>/<percent-encoded path> ST`, is reported as a mark too.
//!
//! `vte` drops unknown OSC without calling any handler, so the signals are found here,
//! before the parser. The same goes for the desktop notifications programs send with
//! OSC 9 (`ESC ] 9 ; <text> ST`) and OSC 777 (`ESC ] 777 ; notify ; <title> ; <body>
//! ST`), reported as [`Chunk::Notify`], and for the progress of OSC 9;4
//! (`ESC ] 9 ; 4 ; <state> [; <value>] ST`), reported as [`Chunk::Progress`] whatever
//! the token, so a program run without shell integration is still seen. xterm's
//! modifyOtherKeys requests (`CSI > 4 ; <level> m`, `CSI ? 4 m`) are found here too:
//! `alacritty_terminal` does not implement them, nor the XTVERSION query (`CSI > q`,
//! `CSI > 0 q`), found here as well. The scanner is incremental (a sequence split across
//! reads is still found) and never consumes bytes: every byte, signals included, comes
//! back as [`Chunk::Bytes`] so the `vte` parser still sees the whole stream.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use percent_encoding::percent_decode;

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

/// Start of the payload of a standard mark.
const MARK_PREFIX: &[u8] = b"133;";

/// Start of the payload of a directory mark.
const DIRECTORY_PREFIX: &[u8] = b"7;";

/// Longest title or body of a notification, in characters.
pub const MAX_NOTICE_LEN: usize = 256;

/// Parameter bytes kept for a CSI sequence; longer parameters are never a sequence of
/// interest.
const MAX_CSI_PARAMS: usize = 16;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
/// CAN and SUB abort a control sequence.
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// Whose token a signal carries: what it may do depends on it
/// (see [`crate::timeline::ssh`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The session token, which never leaves this machine.
    Local,
    /// The token of an `ssh` connection, held by the host it reaches. Nothing says yet
    /// that such a connection exists.
    Connection(String),
}

/// A block signal sent by the shell hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// When the next command starts, by the clock of the shell. Sent just before
    /// `start`.
    Time { time: SystemTime },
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
        /// The script goes to another directory for one command (`rundir`).
        rundir: bool,
    },
    /// The answer to the request to go to a directory for one command: `ok` when the
    /// shell is there, its command line empty.
    Entered { ok: bool },
    /// The typed line is put aside: the command line is empty.
    Stashed,
    /// The `ssh` wrapper asks for the integration mode of `host` (`user@host`), and
    /// announces the token it gives the host. `token` is `None` from a wrapper which
    /// predates these tokens, `alias` (the name typed for the host) from one which
    /// predates it.
    SshMode {
        id: u64,
        host: String,
        token: Option<String>,
        alias: Option<String>,
    },
    /// A wrapper starts a shell inside the integrated one, named `name`, and announces
    /// the token it gives it.
    ShellMode {
        id: u64,
        kind: ssh::LevelKind,
        name: String,
        token: String,
    },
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

/// A standard mark about a command (OSC 133) or the directory of a shell (OSC 7). Not
/// a [`Signal`]: any program can send it, it carries no [`Origin`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// `133;C`: a command starts.
    CommandStart,
    /// `133;D`: the command ended, with its exit status when given.
    CommandEnd { status: Option<i32> },
    /// `7;file://<host>/<path>`: the directory of the shell on `host`, which may be
    /// empty. The path is decoded, absolute and holds no control character.
    Directory { host: String, path: PathBuf },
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
    Signal(Origin, Signal),
    /// A mark whose sequence ends with the previous `Bytes` chunk.
    Mark(Mark),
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
    /// `CSI > q` or `CSI > 0 q` (XTVERSION): the program asks for the name and version
    /// of the terminal, ending with the previous `Bytes` chunk.
    VersionQuery,
}

/// What a finished sequence reports.
enum Event {
    Signal(Origin, Signal),
    Mark(Mark),
    Clear,
    Notify(Notice),
    Progress(ProgressReport),
    ModifyOtherKeys(u8),
    ModifyOtherKeysQuery,
    VersionQuery,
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
    /// `6973;`: the prefix of every signal; empty without a session token.
    prefix: Vec<u8>,
    /// The session token.
    token: String,
    state: State,
    payload: Vec<u8>,
    /// The signal payload went over [`MAX_SIGNAL_LEN`]: the rest was dropped.
    overflowed: bool,
    /// CSI parameters, or `None` once they can no longer form a sequence of interest.
    csi: Option<Vec<u8>>,
}

impl Scanner {
    /// A scanner reporting the signals of the session of `token`, and those carrying
    /// the token of a connection. An empty token matches no signal. Notifications and progress carry no token and are always reported.
    pub fn new(token: &str) -> Self {
        let prefix = if token.is_empty() {
            Vec::new()
        } else {
            format!("{GRAPHENE_OSC};").into_bytes()
        };
        Self {
            prefix,
            token: token.to_owned(),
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
        } else if self.payload.starts_with(MARK_PREFIX) {
            // What follows the kind of a mark, such as the command line some shells
            // add, is not read.
            self.overflowed = true;
        } else {
            self.payload.clear();
            self.state = State::Abandoned;
        }
    }

    /// Whether the payload collected so far is a block signal.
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
            self.signal()
        } else if let Some(mark) = parse_mark(&self.payload) {
            Some(Event::Mark(mark))
        } else if let Some(mark) = parse_directory(&self.payload) {
            Some(Event::Mark(mark))
        } else if let Some(report) = parse_progress(&self.payload) {
            Some(Event::Progress(report))
        } else {
            parse_notice(&self.payload).map(Event::Notify)
        };
        self.reset();
        event
    }

    /// The signal of the collected payload, `6973;<token>;...`, with its origin.
    fn signal(&self) -> Option<Event> {
        let rest = &self.payload[self.prefix.len()..];
        let end = rest.iter().position(|&byte| byte == b';')?;
        let (token, rest) = (&rest[..end], &rest[end + 1..]);
        let origin = if token == self.token.as_bytes() {
            Origin::Local
        } else {
            Origin::Connection(ssh::connection_token(token)?)
        };
        let signal = parse(rest, self.overflowed)?;
        // A host must never get the session token.
        if let Signal::SshMode {
            token: Some(announced),
            ..
        }
        | Signal::ShellMode {
            token: announced, ..
        } = &signal
            && *announced == self.token
        {
            return None;
        }
        Some(Event::Signal(origin, signal))
    }
}

/// What a finished CSI sequence with these parameters and final byte reports.
fn csi_event(params: &[u8], final_byte: u8) -> Option<Event> {
    match (final_byte, params) {
        (b'J', b"2" | b"3") => Some(Event::Clear),
        (b'm', b"?4") => Some(Event::ModifyOtherKeysQuery),
        (b'q', b">" | b">0") => Some(Event::VersionQuery),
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
                Event::Signal(origin, signal) => Chunk::Signal(origin, signal),
                Event::Mark(mark) => Chunk::Mark(mark),
                Event::Clear => Chunk::Clear,
                Event::Notify(notice) => Chunk::Notify(notice),
                Event::Progress(report) => Chunk::Progress(report),
                Event::ModifyOtherKeys(level) => Chunk::ModifyOtherKeys(level),
                Event::ModifyOtherKeysQuery => Chunk::ModifyOtherKeysQuery,
                Event::VersionQuery => Chunk::VersionQuery,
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
        b"time" if !overflowed => {
            let seconds = std::str::from_utf8(value).ok()?.parse().ok()?;
            Some(Signal::Time {
                time: UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?,
            })
        }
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
                rundir: has(b"rundir"),
            })
        }
        b"stashed" if !overflowed => Some(Signal::Stashed),
        b"entered" if !overflowed => match value {
            b"ok" => Some(Signal::Entered { ok: true }),
            b"fail" => Some(Signal::Entered { ok: false }),
            _ => None,
        },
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

/// Parses an OSC payload as a mark: `133;C[;...]` or `133;D[;<status>[;...]]`.
fn parse_mark(payload: &[u8]) -> Option<Mark> {
    let mut fields = payload.strip_prefix(MARK_PREFIX)?.split(|&b| b == b';');
    match fields.next()? {
        b"C" => Some(Mark::CommandStart),
        b"D" => {
            let status = fields
                .next()
                .and_then(|value| std::str::from_utf8(value).ok()?.parse().ok());
            Some(Mark::CommandEnd { status })
        }
        _ => None,
    }
}

/// Parses an OSC payload as a directory: `7;file://<host>/<path>`.
fn parse_directory(payload: &[u8]) -> Option<Mark> {
    let uri = payload.strip_prefix(DIRECTORY_PREFIX)?;
    let (scheme, rest) = uri.split_at_checked(b"file://".len())?;
    if !scheme.eq_ignore_ascii_case(b"file://") {
        return None;
    }
    let slash = rest.iter().position(|&b| b == b'/')?;
    let (host, path) = rest.split_at(slash);
    let host = std::str::from_utf8(host).ok()?.to_owned();
    let path: Vec<u8> = percent_decode(path).collect();
    if String::from_utf8_lossy(&path).chars().any(char::is_control) {
        return None;
    }
    let path = PathBuf::from(OsString::from_vec(path));
    path.is_absolute().then_some(Mark::Directory { host, path })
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
mod tests;
