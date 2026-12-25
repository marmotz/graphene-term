//! Wire protocol between a window and the `graphene --mux` server.
//!
//! Every message is one frame: `[u32 length][u8 type][payload]`, the length being the
//! number of payload bytes, in little-endian order. The type byte says which message
//! the payload holds; the client and the server each have their own set of types.
//!
//! - Control messages carry JSON. Unknown fields are ignored and missing ones take
//!   their default, so a window and a server of close versions still understand each
//!   other.
//! - The pane streams ([`ClientMessage::Input`], [`ServerMessage::Output`],
//!   [`ServerMessage::Replay`]) and [`ClientMessage::Patch`] carry raw bytes after a
//!   small fixed header of little-endian integers, so the stream is never encoded.
//!
//! [`ClientMessage::Hello`], [`ServerMessage::Hello`] and [`ClientMessage::Upgrade`]
//! are frozen for life: their type byte and their JSON never change, so that any window
//! can tell any server to hand over to a newer binary. Everything else may change
//! between versions, since the window upgrades an older server before using it.
//!
//! [`FrameDecoder`] cuts frames out of a byte stream read in arbitrary pieces.

use std::fmt;
use std::io::{self, Read, Write};
use std::iter::repeat;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::control::events::Event;
use super::control::{Action, ControlError, Reply, Request, Target};

/// Size of the frame header: the `u32` length and the `u8` type.
pub const HEADER_LEN: usize = 5;
/// Largest payload accepted. It leaves room for the replay of a full 64 MiB pane
/// journal and its header.
pub const MAX_PAYLOAD_LEN: usize = 80 * 1024 * 1024;

/// Capacity the buffer of a [`FrameDecoder`] keeps between two batches of frames. The
/// reads are of 64 KiB and the frames of a pane's output hardly larger, so only a rare
/// big frame goes past it.
const RETAINED_CAPACITY: usize = 256 * 1024;

/// Handover format from which both sides know [`ClientMessage::Keep`] and
/// [`ServerMessage::ReplayKept`].
pub const KEEP_HANDOFF_FORMAT: u32 = 2;

/// Handover format from which both sides know the remote control:
/// [`ClientMessage::Control`], [`ServerMessage::Command`] and their answers.
pub const CONTROL_HANDOFF_FORMAT: u32 = 3;

/// A pane of the server, unique for the life of the server (handovers included).
/// Windows keep their own `PaneId` and map it to this one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ServerPaneId(pub u64);

/// A server window: the panes of one window and its layout blob.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct WindowId(pub u64);

/// Version exchange, the first message of each side. Frozen for life.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Hello {
    /// Version of the binary (`graphene::VERSION`).
    pub version: String,
    /// Newest handover state format the binary can write and read.
    pub handoff_format: u32,
}

/// Size of a pane's PTY.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PtySize {
    pub cols: u16,
    pub rows: u16,
    /// Cell size in pixels, reported to programs that ask for the window size.
    pub cell_width: u16,
    pub cell_height: u16,
}

/// A program to start in a new pane. The window computes it, shell integration and
/// session token included.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spawn {
    /// Number echoed back in [`ServerMessage::Spawned`].
    pub request: u64,
    pub window: WindowId,
    pub program: String,
    pub args: Vec<String>,
    /// Variables set on top of the server's environment.
    pub env: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
    pub size: PtySize,
}

/// A server window that no client is attached to.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DetachedWindow {
    pub id: WindowId,
    /// When the window was detached, in milliseconds since the Unix epoch: the most
    /// recent one is reattached by the launching window.
    pub detached_at_ms: u64,
    /// The opaque layout blob last written by [`ClientMessage::SetLayout`].
    pub layout: String,
    pub panes: Vec<ServerPaneId>,
}

/// A pane just started: its id in the protocol, and the one shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnedPane {
    pub pane: ServerPaneId,
    /// Kept as long as the pane lives, handovers included. Nil from a server too old to
    /// tell.
    pub uuid: Uuid,
}

/// A window just attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedWindow {
    /// The id shown to the user. Nil from a server too old to tell.
    pub uuid: Uuid,
    pub panes: Vec<AttachedPane>,
}

/// A pane of a window just attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachedPane {
    pub pane: ServerPaneId,
    /// The id shown to the user. Nil from a server too old to tell.
    pub uuid: Uuid,
    /// The size its output was recorded at, [`PtySize::default`] when the server does
    /// not know it.
    pub size: PtySize,
}

/// The program in the foreground of a pane.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ForegroundProgram {
    pub pid: i32,
    pub name: String,
    /// Name of the user the program runs as; `None` from a server too old to tell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
}

/// Message from a window to the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientMessage {
    /// Frozen for life.
    Hello(Hello),
    /// Asks for [`ServerMessage::Windows`].
    ListDetached,
    /// Creates an empty server window, answered by [`ServerMessage::WindowCreated`].
    CreateWindow {
        /// Given to the window by the `graphene ctl` that started it.
        token: Option<Uuid>,
    },
    /// Attaches this client to a detached window: the server answers with
    /// [`ServerMessage::Attached`], then sends a [`ServerMessage::Replay`] for each
    /// pane, then its [`ServerMessage::Output`].
    Attach {
        window: WindowId,
    },
    Spawn(Spawn),
    /// Bytes typed in a pane (raw).
    Input {
        pane: ServerPaneId,
        bytes: Vec<u8>,
    },
    Resize {
        pane: ServerPaneId,
        size: PtySize,
    },
    /// Drops the journal of `pane` before the absolute offset `offset`.
    Trim {
        pane: ServerPaneId,
        offset: u64,
    },
    /// Replaces the bytes `start..end` (absolute offsets) of the journal of `pane` with
    /// `bytes` (raw).
    Patch {
        pane: ServerPaneId,
        start: u64,
        end: u64,
        bytes: Vec<u8>,
    },
    /// Replaces the ranges of the journal of `pane` to hold on to when it is trimmed or
    /// cut by its cap: absolute offsets, end excluded. Only understood by a server whose
    /// `handoff_format` is at least [`KEEP_HANDOFF_FORMAT`].
    Keep {
        pane: ServerPaneId,
        ranges: Vec<(u64, u64)>,
    },
    /// Stores the opaque layout blob of the attached window.
    SetLayout {
        layout: String,
    },
    /// Detaches the window and keeps its programs running.
    Detach,
    /// Stops every program of the attached window and forgets it.
    CloseWindow,
    /// Stops the program of one pane.
    ClosePane {
        pane: ServerPaneId,
    },
    /// Asks for [`ServerMessage::Foreground`].
    QueryForeground {
        request: u64,
        pane: ServerPaneId,
    },
    /// Asks for [`ServerMessage::Cwd`].
    QueryCwd {
        request: u64,
        pane: ServerPaneId,
    },
    /// Asks for an action of the remote control, answered by
    /// [`ServerMessage::ControlReply`]. The first one makes the connection the one of
    /// `graphene ctl`, which never has a window. Only understood by a server whose
    /// `handoff_format` is at least [`CONTROL_HANDOFF_FORMAT`].
    Control(Request),
    /// The answer to the [`ServerMessage::Command`] numbered `request`.
    CommandDone {
        request: u64,
        result: Result<Reply, ControlError>,
    },
    /// Something that happened in the window. Only sent between a
    /// [`ServerMessage::Watching`] that is `on` and the next one.
    Event(Event),
    /// Tells the server to hand over to the binary `exe`. Frozen for life.
    Upgrade {
        exe: PathBuf,
    },
}

/// Message from the server to a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerMessage {
    /// Frozen for life.
    Hello(Hello),
    /// The detached windows, most recent first.
    Windows {
        windows: Vec<DetachedWindow>,
    },
    /// The window created by [`ClientMessage::CreateWindow`], now attached.
    WindowCreated {
        window: WindowId,
        /// The id shown to the user, kept as long as the window lives, handovers
        /// included. Nil from a server too old to tell.
        uuid: Uuid,
    },
    /// The answer to [`ClientMessage::Attach`]: the panes of `window`, whose
    /// [`ServerMessage::Replay`] follow, or why the window cannot be attached.
    Attached {
        window: WindowId,
        result: Result<AttachedWindow, String>,
    },
    /// The pane started by the [`Spawn`] numbered `request`, or why it failed.
    Spawned {
        request: u64,
        result: Result<SpawnedPane, String>,
    },
    /// The journal of `pane` from the absolute offset `from_offset` (raw). `truncated`
    /// says that bytes were dropped by the size cap, not by [`ClientMessage::Trim`].
    Replay {
        pane: ServerPaneId,
        from_offset: u64,
        truncated: bool,
        bytes: Vec<u8>,
    },
    /// A range of the journal of `pane` kept apart from it ([`ClientMessage::Keep`]),
    /// from the absolute offset `start` (raw). They come oldest first, before the
    /// [`ServerMessage::Replay`] of the pane, and only to a window whose
    /// `handoff_format` is at least [`KEEP_HANDOFF_FORMAT`].
    ReplayKept {
        pane: ServerPaneId,
        start: u64,
        bytes: Vec<u8>,
    },
    /// New output of `pane` (raw), following the last replayed or sent byte.
    Output {
        pane: ServerPaneId,
        bytes: Vec<u8>,
    },
    /// The program of `pane` ended; the pane is gone.
    PaneExited {
        pane: ServerPaneId,
        status: Option<i32>,
    },
    Foreground {
        request: u64,
        program: Option<ForegroundProgram>,
    },
    Cwd {
        request: u64,
        path: Option<PathBuf>,
    },
    /// The answer to the [`ClientMessage::Control`] numbered `request`.
    ControlReply {
        request: u64,
        result: Result<Reply, ControlError>,
    },
    /// Asks the window for an action of the remote control, answered by
    /// [`ClientMessage::CommandDone`]. Only sent to a window whose `handoff_format` is
    /// at least [`CONTROL_HANDOFF_FORMAT`].
    Command {
        request: u64,
        action: Action,
        target: Target,
    },
    /// An event told to a `graphene ctl watch` ([`Action::Watch`]).
    ControlEvent(Event),
    /// Whether the window is to tell what happens in it. Only sent to a window whose
    /// `handoff_format` is at least [`CONTROL_HANDOFF_FORMAT`].
    Watching {
        on: bool,
        /// The window just opened or was just attached: the focus it has is news too.
        opened: bool,
    },
}

/// Type bytes of the client messages. `HELLO` and `UPGRADE` are frozen for life.
mod client_type {
    pub const HELLO: u8 = 0x01;
    pub const LIST_DETACHED: u8 = 0x02;
    pub const CREATE_WINDOW: u8 = 0x03;
    pub const ATTACH: u8 = 0x04;
    pub const SPAWN: u8 = 0x05;
    pub const INPUT: u8 = 0x06;
    pub const RESIZE: u8 = 0x07;
    pub const TRIM: u8 = 0x08;
    pub const PATCH: u8 = 0x09;
    pub const SET_LAYOUT: u8 = 0x0A;
    pub const DETACH: u8 = 0x0B;
    pub const CLOSE_WINDOW: u8 = 0x0C;
    pub const CLOSE_PANE: u8 = 0x0D;
    pub const QUERY_FOREGROUND: u8 = 0x0E;
    pub const QUERY_CWD: u8 = 0x0F;
    pub const KEEP: u8 = 0x10;
    pub const CONTROL: u8 = 0x11;
    pub const COMMAND_DONE: u8 = 0x12;
    pub const EVENT: u8 = 0x13;
    pub const UPGRADE: u8 = 0xFF;
}

/// Type bytes of the server messages. `HELLO` is frozen for life.
mod server_type {
    pub const HELLO: u8 = 0x01;
    pub const WINDOWS: u8 = 0x02;
    pub const WINDOW_CREATED: u8 = 0x03;
    pub const SPAWNED: u8 = 0x04;
    pub const REPLAY: u8 = 0x05;
    pub const OUTPUT: u8 = 0x06;
    pub const PANE_EXITED: u8 = 0x07;
    pub const FOREGROUND: u8 = 0x08;
    pub const CWD: u8 = 0x09;
    pub const ATTACHED: u8 = 0x0A;
    pub const REPLAY_KEPT: u8 = 0x0B;
    pub const CONTROL_REPLY: u8 = 0x0C;
    pub const COMMAND: u8 = 0x0D;
    pub const CONTROL_EVENT: u8 = 0x0E;
    pub const WATCHING: u8 = 0x0F;
}

/// Why a frame could not be read or understood.
#[derive(Debug)]
pub enum ProtocolError {
    Io(io::Error),
    /// The payload length exceeds [`MAX_PAYLOAD_LEN`].
    TooLong(usize),
    /// The type byte names no message of this direction.
    UnknownType(u8),
    /// The JSON of a control message is invalid.
    Json(serde_json::Error),
    /// A raw message is shorter than its header.
    Truncated(u8),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::TooLong(len) => write!(f, "frame of {len} bytes exceeds the limit"),
            Self::UnknownType(kind) => write!(f, "unknown message type {kind:#04x}"),
            Self::Json(error) => write!(f, "invalid message: {error}"),
            Self::Truncated(kind) => write!(f, "message of type {kind:#04x} is truncated"),
        }
    }
}

impl std::error::Error for ProtocolError {}

impl From<io::Error> for ProtocolError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for ProtocolError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// One undecoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub payload: Vec<u8>,
}

impl Frame {
    /// The frame on the wire: header then payload.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER_LEN + self.payload.len());
        #[expect(
            clippy::expect_used,
            reason = "payloads are far below 4 GiB, the peer refuses them above `MAX_PAYLOAD_LEN`"
        )]
        let len = u32::try_from(self.payload.len()).expect("payload length fits in u32");
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.push(self.kind);
        bytes.extend_from_slice(&self.payload);
        bytes
    }
}

/// Cuts frames out of a byte stream that arrives in pieces of any size. Decoding until
/// `None` before pushing more keeps the cost linear and the buffer small: the bytes
/// already returned are only forgotten then.
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
    /// Start of the bytes of `buf` not yet returned in a frame.
    start: usize,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends bytes read from the stream.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// The next complete frame, `None` until enough bytes have been pushed. An error
    /// leaves the stream unusable: the connection should be closed.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, ProtocolError> {
        let pending = &self.buf[self.start..];
        let Some(&header) = pending.first_chunk::<HEADER_LEN>() else {
            self.compact();
            return Ok(None);
        };
        let (len, kind) = parse_header(header);
        if len > MAX_PAYLOAD_LEN {
            return Err(ProtocolError::TooLong(len));
        }
        if pending.len() < HEADER_LEN + len {
            self.compact();
            return Ok(None);
        }
        let payload = pending[HEADER_LEN..HEADER_LEN + len].to_vec();
        self.start += HEADER_LEN + len;
        Ok(Some(Frame { kind, payload }))
    }

    /// Bytes pushed and not yet returned in a frame.
    #[cfg(test)]
    pub fn pending(&self) -> usize {
        self.buf.len() - self.start
    }

    /// Forgets the bytes already returned, and the memory a big frame took.
    fn compact(&mut self) {
        if self.start > 0 {
            self.buf.drain(..self.start);
            self.start = 0;
        }
        if self.buf.capacity() > RETAINED_CAPACITY && self.buf.len() <= RETAINED_CAPACITY {
            self.buf.shrink_to(RETAINED_CAPACITY);
        }
    }
}

/// Payload length and kind of a frame, from its header.
fn parse_header([a, b, c, d, kind]: [u8; HEADER_LEN]) -> (usize, u8) {
    (u32::from_le_bytes([a, b, c, d]) as usize, kind)
}

/// Reads one frame from a blocking stream. `Ok(None)` when the stream ends cleanly
/// between two frames.
pub fn read_frame(reader: &mut impl Read) -> Result<Option<Frame>, ProtocolError> {
    let mut header = [0u8; HEADER_LEN];
    let mut filled = 0;
    while filled < HEADER_LEN {
        match reader.read(&mut header[filled..]) {
            Ok(0) if filled == 0 => return Ok(None),
            Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into()),
            Ok(n) => filled += n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
    let (len, kind) = parse_header(header);
    if len > MAX_PAYLOAD_LEN {
        return Err(ProtocolError::TooLong(len));
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    Ok(Some(Frame { kind, payload }))
}

/// Writes one frame to `writer` in a single call.
pub fn write_frame(writer: &mut impl Write, frame: &Frame) -> io::Result<()> {
    writer.write_all(&frame.to_bytes())
}

/// Payloads of the JSON control messages, one struct per message so that each keeps
/// `#[serde(default)]` on its fields.
mod json {
    use std::path::PathBuf;

    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    use super::{
        ControlError, DetachedWindow, ForegroundProgram, PtySize, Reply, ServerPaneId, WindowId,
    };

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Empty {}

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Window {
        pub window: WindowId,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Resize {
        pub pane: ServerPaneId,
        pub size: PtySize,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Trim {
        pub pane: ServerPaneId,
        pub offset: u64,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Keep {
        pub pane: ServerPaneId,
        pub ranges: Vec<(u64, u64)>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Layout {
        pub layout: String,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Pane {
        pub pane: ServerPaneId,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Query {
        pub request: u64,
        pub pane: ServerPaneId,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Upgrade {
        pub exe: PathBuf,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Windows {
        pub windows: Vec<DetachedWindow>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Watching {
        pub on: bool,
        pub opened: bool,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct CreateWindow {
        #[serde(skip_serializing_if = "Option::is_none")]
        pub token: Option<Uuid>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct WindowCreated {
        pub window: WindowId,
        pub uuid: Uuid,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Spawned {
        pub request: u64,
        pub pane: Option<ServerPaneId>,
        pub uuid: Uuid,
        pub error: Option<String>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Attached {
        pub window: WindowId,
        pub panes: Vec<ServerPaneId>,
        /// Size each pane's output was recorded at, aligned with `panes`. A server
        /// older than the field sends none, and the missing sizes read as unknown.
        pub sizes: Vec<PtySize>,
        pub uuid: Uuid,
        /// Id shown to the user of each pane, aligned with `panes`. A server older than
        /// the field sends none, and the missing ids read as nil.
        pub pane_uuids: Vec<Uuid>,
        pub error: Option<String>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct PaneExited {
        pub pane: ServerPaneId,
        pub status: Option<i32>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Foreground {
        pub request: u64,
        pub program: Option<ForegroundProgram>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Cwd {
        pub request: u64,
        pub path: Option<PathBuf>,
    }

    /// The answer to an action of the remote control: `reply`, else `error`.
    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Outcome {
        pub request: u64,
        pub reply: Option<Reply>,
        pub error: Option<ControlError>,
    }

    impl Outcome {
        pub fn new(request: u64, result: &Result<Reply, ControlError>) -> Self {
            Self {
                request,
                reply: result.as_ref().ok().cloned(),
                error: result.as_ref().err().cloned(),
            }
        }

        /// The result, refused as not supported when it holds neither.
        pub fn result(self) -> Result<Reply, ControlError> {
            self.reply
                .ok_or_else(|| self.error.unwrap_or(ControlError::Unsupported))
        }
    }
}

fn json_frame(kind: u8, value: &impl Serialize) -> Frame {
    #[expect(
        clippy::expect_used,
        reason = "the messages only hold types that serialize to JSON"
    )]
    let payload = serde_json::to_vec(value).expect("protocol messages serialize");
    Frame { kind, payload }
}

fn from_json<T: DeserializeOwned>(payload: &[u8]) -> Result<T, ProtocolError> {
    Ok(serde_json::from_slice(payload)?)
}

/// Little-endian `u64` fields at the start of a raw payload, then the remaining bytes.
fn raw_frame(kind: u8, fields: &[u64], tail: &[u8]) -> Frame {
    let mut payload = Vec::with_capacity(fields.len() * 8 + tail.len());
    for field in fields {
        payload.extend_from_slice(&field.to_le_bytes());
    }
    payload.extend_from_slice(tail);
    Frame { kind, payload }
}

/// Splits a raw payload into its `N` leading `u64` fields and the remaining bytes.
fn split_raw<const N: usize>(kind: u8, payload: &[u8]) -> Result<([u64; N], &[u8]), ProtocolError> {
    if payload.len() < N * 8 {
        return Err(ProtocolError::Truncated(kind));
    }
    let (head, tail) = payload.split_at(N * 8);
    let mut fields = [0u64; N];
    for (field, bytes) in fields.iter_mut().zip(head.as_chunks::<8>().0) {
        *field = u64::from_le_bytes(*bytes);
    }
    Ok((fields, tail))
}

impl ClientMessage {
    pub fn to_frame(&self) -> Frame {
        use client_type as t;
        match self {
            Self::Hello(hello) => json_frame(t::HELLO, hello),
            Self::ListDetached => json_frame(t::LIST_DETACHED, &json::Empty {}),
            Self::CreateWindow { token } => {
                json_frame(t::CREATE_WINDOW, &json::CreateWindow { token: *token })
            }
            Self::Attach { window } => json_frame(t::ATTACH, &json::Window { window: *window }),
            Self::Spawn(spawn) => json_frame(t::SPAWN, spawn),
            Self::Input { pane, bytes } => raw_frame(t::INPUT, &[pane.0], bytes),
            Self::Resize { pane, size } => json_frame(
                t::RESIZE,
                &json::Resize {
                    pane: *pane,
                    size: *size,
                },
            ),
            Self::Trim { pane, offset } => json_frame(
                t::TRIM,
                &json::Trim {
                    pane: *pane,
                    offset: *offset,
                },
            ),
            Self::Patch {
                pane,
                start,
                end,
                bytes,
            } => raw_frame(t::PATCH, &[pane.0, *start, *end], bytes),
            Self::Keep { pane, ranges } => json_frame(
                t::KEEP,
                &json::Keep {
                    pane: *pane,
                    ranges: ranges.clone(),
                },
            ),
            Self::SetLayout { layout } => json_frame(
                t::SET_LAYOUT,
                &json::Layout {
                    layout: layout.clone(),
                },
            ),
            Self::Detach => json_frame(t::DETACH, &json::Empty {}),
            Self::CloseWindow => json_frame(t::CLOSE_WINDOW, &json::Empty {}),
            Self::ClosePane { pane } => json_frame(t::CLOSE_PANE, &json::Pane { pane: *pane }),
            Self::QueryForeground { request, pane } => json_frame(
                t::QUERY_FOREGROUND,
                &json::Query {
                    request: *request,
                    pane: *pane,
                },
            ),
            Self::QueryCwd { request, pane } => json_frame(
                t::QUERY_CWD,
                &json::Query {
                    request: *request,
                    pane: *pane,
                },
            ),
            Self::Control(request) => json_frame(t::CONTROL, request),
            Self::CommandDone { request, result } => {
                json_frame(t::COMMAND_DONE, &json::Outcome::new(*request, result))
            }
            Self::Event(event) => json_frame(t::EVENT, event),
            Self::Upgrade { exe } => json_frame(t::UPGRADE, &json::Upgrade { exe: exe.clone() }),
        }
    }

    pub fn from_frame(frame: &Frame) -> Result<Self, ProtocolError> {
        use client_type as t;
        let payload = frame.payload.as_slice();
        Ok(match frame.kind {
            t::HELLO => Self::Hello(from_json(payload)?),
            t::LIST_DETACHED => Self::ListDetached,
            t::CREATE_WINDOW => Self::CreateWindow {
                token: from_json::<json::CreateWindow>(payload)?.token,
            },
            t::ATTACH => Self::Attach {
                window: from_json::<json::Window>(payload)?.window,
            },
            t::SPAWN => Self::Spawn(from_json(payload)?),
            t::INPUT => {
                let ([pane], bytes) = split_raw::<1>(frame.kind, payload)?;
                Self::Input {
                    pane: ServerPaneId(pane),
                    bytes: bytes.to_vec(),
                }
            }
            t::RESIZE => {
                let resize: json::Resize = from_json(payload)?;
                Self::Resize {
                    pane: resize.pane,
                    size: resize.size,
                }
            }
            t::TRIM => {
                let trim: json::Trim = from_json(payload)?;
                Self::Trim {
                    pane: trim.pane,
                    offset: trim.offset,
                }
            }
            t::PATCH => {
                let ([pane, start, end], bytes) = split_raw::<3>(frame.kind, payload)?;
                Self::Patch {
                    pane: ServerPaneId(pane),
                    start,
                    end,
                    bytes: bytes.to_vec(),
                }
            }
            t::KEEP => {
                let keep: json::Keep = from_json(payload)?;
                Self::Keep {
                    pane: keep.pane,
                    ranges: keep.ranges,
                }
            }
            t::SET_LAYOUT => Self::SetLayout {
                layout: from_json::<json::Layout>(payload)?.layout,
            },
            t::DETACH => Self::Detach,
            t::CLOSE_WINDOW => Self::CloseWindow,
            t::CLOSE_PANE => Self::ClosePane {
                pane: from_json::<json::Pane>(payload)?.pane,
            },
            t::QUERY_FOREGROUND => {
                let query: json::Query = from_json(payload)?;
                Self::QueryForeground {
                    request: query.request,
                    pane: query.pane,
                }
            }
            t::QUERY_CWD => {
                let query: json::Query = from_json(payload)?;
                Self::QueryCwd {
                    request: query.request,
                    pane: query.pane,
                }
            }
            t::CONTROL => Self::Control(from_json(payload)?),
            t::COMMAND_DONE => {
                let outcome: json::Outcome = from_json(payload)?;
                Self::CommandDone {
                    request: outcome.request,
                    result: outcome.result(),
                }
            }
            t::EVENT => Self::Event(from_json(payload)?),
            t::UPGRADE => Self::Upgrade {
                exe: from_json::<json::Upgrade>(payload)?.exe,
            },
            kind => return Err(ProtocolError::UnknownType(kind)),
        })
    }
}

impl ServerMessage {
    pub fn to_frame(&self) -> Frame {
        use server_type as t;
        match self {
            Self::Hello(hello) => json_frame(t::HELLO, hello),
            Self::Windows { windows } => json_frame(
                t::WINDOWS,
                &json::Windows {
                    windows: windows.clone(),
                },
            ),
            Self::WindowCreated { window, uuid } => json_frame(
                t::WINDOW_CREATED,
                &json::WindowCreated {
                    window: *window,
                    uuid: *uuid,
                },
            ),
            Self::Attached { window, result } => {
                let attached = match result {
                    Ok(attached) => json::Attached {
                        window: *window,
                        panes: attached.panes.iter().map(|pane| pane.pane).collect(),
                        sizes: attached.panes.iter().map(|pane| pane.size).collect(),
                        uuid: attached.uuid,
                        pane_uuids: attached.panes.iter().map(|pane| pane.uuid).collect(),
                        error: None,
                    },
                    Err(error) => json::Attached {
                        window: *window,
                        error: Some(error.clone()),
                        ..json::Attached::default()
                    },
                };
                json_frame(t::ATTACHED, &attached)
            }
            Self::Spawned { request, result } => {
                let (pane, uuid, error) = match result {
                    Ok(spawned) => (Some(spawned.pane), spawned.uuid, None),
                    Err(error) => (None, Uuid::nil(), Some(error.clone())),
                };
                json_frame(
                    t::SPAWNED,
                    &json::Spawned {
                        request: *request,
                        pane,
                        uuid,
                        error,
                    },
                )
            }
            Self::Replay {
                pane,
                from_offset,
                truncated,
                bytes,
            } => raw_frame(
                t::REPLAY,
                &[pane.0, *from_offset, u64::from(*truncated)],
                bytes,
            ),
            Self::ReplayKept { pane, start, bytes } => {
                raw_frame(t::REPLAY_KEPT, &[pane.0, *start], bytes)
            }
            Self::Output { pane, bytes } => raw_frame(t::OUTPUT, &[pane.0], bytes),
            Self::PaneExited { pane, status } => json_frame(
                t::PANE_EXITED,
                &json::PaneExited {
                    pane: *pane,
                    status: *status,
                },
            ),
            Self::Foreground { request, program } => json_frame(
                t::FOREGROUND,
                &json::Foreground {
                    request: *request,
                    program: program.clone(),
                },
            ),
            Self::Cwd { request, path } => json_frame(
                t::CWD,
                &json::Cwd {
                    request: *request,
                    path: path.clone(),
                },
            ),
            Self::ControlReply { request, result } => {
                json_frame(t::CONTROL_REPLY, &json::Outcome::new(*request, result))
            }
            Self::Command {
                request,
                action,
                target,
            } => json_frame(
                t::COMMAND,
                &Request {
                    request: *request,
                    action: action.clone(),
                    target: target.clone(),
                },
            ),
            Self::ControlEvent(event) => json_frame(t::CONTROL_EVENT, event),
            Self::Watching { on, opened } => json_frame(
                t::WATCHING,
                &json::Watching {
                    on: *on,
                    opened: *opened,
                },
            ),
        }
    }

    pub fn from_frame(frame: &Frame) -> Result<Self, ProtocolError> {
        use server_type as t;
        let payload = frame.payload.as_slice();
        Ok(match frame.kind {
            t::HELLO => Self::Hello(from_json(payload)?),
            t::WINDOWS => Self::Windows {
                windows: from_json::<json::Windows>(payload)?.windows,
            },
            t::WINDOW_CREATED => {
                let created: json::WindowCreated = from_json(payload)?;
                Self::WindowCreated {
                    window: created.window,
                    uuid: created.uuid,
                }
            }
            t::ATTACHED => {
                let attached: json::Attached = from_json(payload)?;
                let result = match attached.error {
                    Some(error) => Err(error),
                    // A server older than `sizes` or `pane_uuids` sends none: the
                    // missing ones read as the default, taken as unknown.
                    None => Ok(AttachedWindow {
                        uuid: attached.uuid,
                        panes: attached
                            .panes
                            .into_iter()
                            .zip(attached.sizes.into_iter().chain(repeat(PtySize::default())))
                            .zip(attached.pane_uuids.into_iter().chain(repeat(Uuid::nil())))
                            .map(|((pane, size), uuid)| AttachedPane { pane, uuid, size })
                            .collect(),
                    }),
                };
                Self::Attached {
                    window: attached.window,
                    result,
                }
            }
            t::SPAWNED => {
                let spawned: json::Spawned = from_json(payload)?;
                let result = match spawned.pane {
                    Some(pane) => Ok(SpawnedPane {
                        pane,
                        uuid: spawned.uuid,
                    }),
                    None => Err(spawned.error.unwrap_or_default()),
                };
                Self::Spawned {
                    request: spawned.request,
                    result,
                }
            }
            t::REPLAY => {
                let ([pane, from_offset, truncated], bytes) = split_raw::<3>(frame.kind, payload)?;
                Self::Replay {
                    pane: ServerPaneId(pane),
                    from_offset,
                    truncated: truncated != 0,
                    bytes: bytes.to_vec(),
                }
            }
            t::REPLAY_KEPT => {
                let ([pane, start], bytes) = split_raw::<2>(frame.kind, payload)?;
                Self::ReplayKept {
                    pane: ServerPaneId(pane),
                    start,
                    bytes: bytes.to_vec(),
                }
            }
            t::OUTPUT => {
                let ([pane], bytes) = split_raw::<1>(frame.kind, payload)?;
                Self::Output {
                    pane: ServerPaneId(pane),
                    bytes: bytes.to_vec(),
                }
            }
            t::PANE_EXITED => {
                let exited: json::PaneExited = from_json(payload)?;
                Self::PaneExited {
                    pane: exited.pane,
                    status: exited.status,
                }
            }
            t::FOREGROUND => {
                let foreground: json::Foreground = from_json(payload)?;
                Self::Foreground {
                    request: foreground.request,
                    program: foreground.program,
                }
            }
            t::CONTROL_REPLY => {
                let outcome: json::Outcome = from_json(payload)?;
                Self::ControlReply {
                    request: outcome.request,
                    result: outcome.result(),
                }
            }
            t::COMMAND => {
                let command: Request = from_json(payload)?;
                Self::Command {
                    request: command.request,
                    action: command.action,
                    target: command.target,
                }
            }
            t::CONTROL_EVENT => Self::ControlEvent(from_json(payload)?),
            t::WATCHING => {
                let watching: json::Watching = from_json(payload)?;
                Self::Watching {
                    on: watching.on,
                    opened: watching.opened,
                }
            }
            t::CWD => {
                let cwd: json::Cwd = from_json(payload)?;
                Self::Cwd {
                    request: cwd.request,
                    path: cwd.path,
                }
            }
            kind => return Err(ProtocolError::UnknownType(kind)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mux::control::events::{Change, EventKind};
    use crate::mux::control::{
        BlockStatus, BlockText, Candidate, Created, CreatedTab, Filter, Focused, Kind, PaneInfo,
        PaneLaunch, Share, Snapshot, SplitSide, TabInfo, TextRange, WindowInfo,
    };

    fn client_messages() -> Vec<ClientMessage> {
        let pane = ServerPaneId(7);
        vec![
            ClientMessage::Hello(Hello {
                version: "1.2.3".into(),
                handoff_format: 2,
            }),
            ClientMessage::ListDetached,
            ClientMessage::CreateWindow { token: None },
            ClientMessage::CreateWindow {
                token: Some(Uuid::from_u128(5)),
            },
            ClientMessage::Attach {
                window: WindowId(3),
            },
            ClientMessage::Spawn(Spawn {
                request: 9,
                window: WindowId(3),
                program: "/bin/zsh".into(),
                args: vec!["-l".into()],
                env: vec![("TERM".into(), "xterm-256color".into())],
                cwd: Some(PathBuf::from("/home/user")),
                size: PtySize {
                    cols: 80,
                    rows: 24,
                    cell_width: 9,
                    cell_height: 18,
                },
            }),
            ClientMessage::Input {
                pane,
                bytes: b"ls\r\x1b[A\0\xff".to_vec(),
            },
            ClientMessage::Resize {
                pane,
                size: PtySize {
                    cols: 120,
                    rows: 40,
                    cell_width: 8,
                    cell_height: 16,
                },
            },
            ClientMessage::Trim {
                pane,
                offset: 1 << 40,
            },
            ClientMessage::Keep {
                pane,
                ranges: vec![(0, 12), (40, 1 << 40)],
            },
            ClientMessage::Keep {
                pane,
                ranges: Vec::new(),
            },
            ClientMessage::Patch {
                pane,
                start: 10,
                end: 42,
                bytes: b"\x1b_Ga=T,t=d;AAAA\x1b\\".to_vec(),
            },
            ClientMessage::SetLayout {
                layout: r#"{"tabs":[]}"#.into(),
            },
            ClientMessage::Detach,
            ClientMessage::CloseWindow,
            ClientMessage::ClosePane { pane },
            ClientMessage::QueryForeground { request: 1, pane },
            ClientMessage::QueryCwd { request: 2, pane },
            ClientMessage::Control(Request {
                request: 3,
                action: Action::List,
                target: every_condition(),
            }),
            ClientMessage::Control(Request {
                request: 4,
                action: Action::NewTab {
                    title: Some("logs".into()),
                    launch: PaneLaunch {
                        profile: Some("work".into()),
                        cwd: Some("/tmp".into()),
                        command: Some(vec!["top".into()]),
                    },
                },
                target: Target::default(),
            }),
            ClientMessage::Control(Request {
                request: 10,
                action: Action::NewWindow {
                    title: None,
                    layout: Some("dev".into()),
                    launch: PaneLaunch::default(),
                },
                target: Target::default(),
            }),
            ClientMessage::Control(Request {
                request: 11,
                action: Action::OpenLayout {
                    name: "my dev".into(),
                },
                target: Target::default(),
            }),
            ClientMessage::CommandDone {
                request: 11,
                result: Err(ControlError::InvalidLayout {
                    name: "my dev".into(),
                    reason: "it has no tab".into(),
                }),
            },
            ClientMessage::CommandDone {
                request: 6,
                result: Ok(Reply::Created(Created {
                    window: Uuid::from_u128(1),
                    tab: Uuid::from_u128(2),
                    pane: Uuid::from_u128(3),
                    tabs: vec![CreatedTab {
                        tab: Uuid::from_u128(2),
                        panes: vec![Uuid::from_u128(3)],
                    }],
                })),
            },
            ClientMessage::CommandDone {
                request: 7,
                result: Ok(Reply::Focused(Focused { raised: true })),
            },
            ClientMessage::CommandDone {
                request: 8,
                result: Ok(Reply::Done),
            },
            ClientMessage::CommandDone {
                request: 4,
                result: Ok(Reply::Described(WindowInfo {
                    title: "build".into(),
                    tabs: vec![TabInfo {
                        id: Uuid::from_u128(1),
                        panes: vec![PaneInfo {
                            cwd: Some("/tmp".into()),
                            command: Some("make".into()),
                            ..PaneInfo::default()
                        }],
                        ..TabInfo::default()
                    }],
                    ..WindowInfo::default()
                })),
            },
            ClientMessage::CommandDone {
                request: 5,
                result: Err(ControlError::Unsupported),
            },
            ClientMessage::Control(Request {
                request: 9,
                action: Action::Watch {
                    events: vec![EventKind::TabOpened, EventKind::CommandFinished],
                },
                target: Target::default(),
            }),
            ClientMessage::Event(finished()),
            ClientMessage::Upgrade {
                exe: PathBuf::from("/usr/bin/graphene"),
            },
        ]
    }

    fn finished() -> Event {
        Event {
            change: Change::CommandFinished {
                tab: Uuid::from_u128(1),
                pane: Uuid::from_u128(2),
                command: "make".into(),
                exit_code: Some(2),
                duration_ms: 1500,
            },
            window: Uuid::from_u128(3),
        }
    }

    fn server_messages() -> Vec<ServerMessage> {
        let pane = ServerPaneId(7);
        vec![
            ServerMessage::ControlEvent(finished()),
            ServerMessage::Watching {
                on: true,
                opened: true,
            },
            ServerMessage::Watching {
                on: false,
                opened: false,
            },
            ServerMessage::Hello(Hello {
                version: "1.2.3".into(),
                handoff_format: 2,
            }),
            ServerMessage::Windows {
                windows: vec![DetachedWindow {
                    id: WindowId(4),
                    detached_at_ms: 1_700_000_000_000,
                    layout: "{}".into(),
                    panes: vec![pane, ServerPaneId(8)],
                }],
            },
            ServerMessage::WindowCreated {
                window: WindowId(5),
                uuid: Uuid::from_u128(5),
            },
            ServerMessage::Attached {
                window: WindowId(4),
                result: Ok(AttachedWindow {
                    uuid: Uuid::from_u128(4),
                    panes: vec![
                        AttachedPane {
                            pane,
                            uuid: Uuid::from_u128(7),
                            size: PtySize {
                                cols: 80,
                                rows: 24,
                                cell_width: 9,
                                cell_height: 18,
                            },
                        },
                        // A pane whose size the server does not know.
                        AttachedPane {
                            pane: ServerPaneId(8),
                            uuid: Uuid::from_u128(8),
                            size: PtySize::default(),
                        },
                    ],
                }),
            },
            ServerMessage::Attached {
                window: WindowId(4),
                result: Err("taken".into()),
            },
            ServerMessage::Spawned {
                request: 9,
                result: Ok(SpawnedPane {
                    pane,
                    uuid: Uuid::from_u128(7),
                }),
            },
            ServerMessage::Spawned {
                request: 10,
                result: Err("no such file".into()),
            },
            ServerMessage::Replay {
                pane,
                from_offset: 512,
                truncated: true,
                bytes: b"\x1b]133;A\x07$ ".to_vec(),
            },
            ServerMessage::Replay {
                pane,
                from_offset: 0,
                truncated: false,
                bytes: Vec::new(),
            },
            ServerMessage::Output {
                pane,
                bytes: vec![0, 1, 2, 255],
            },
            ServerMessage::ReplayKept {
                pane,
                start: 1 << 40,
                bytes: b"\x1b]133;A\x07$ ".to_vec(),
            },
            ServerMessage::PaneExited {
                pane,
                status: Some(1),
            },
            ServerMessage::PaneExited { pane, status: None },
            ServerMessage::Foreground {
                request: 1,
                program: Some(ForegroundProgram {
                    pid: 42,
                    name: "vim".into(),
                    user: Some("root".into()),
                }),
            },
            ServerMessage::Foreground {
                request: 2,
                program: None,
            },
            ServerMessage::Cwd {
                request: 3,
                path: Some(PathBuf::from("/tmp")),
            },
            ServerMessage::ControlReply {
                request: 4,
                result: Ok(Reply::Windows(Snapshot {
                    windows: vec![WindowInfo::default()],
                })),
            },
            ServerMessage::ControlReply {
                request: 5,
                result: Err(ControlError::Ambiguous {
                    candidates: vec![Candidate {
                        id: Uuid::from_u128(1),
                        title: "vim".into(),
                    }],
                }),
            },
            ServerMessage::ControlReply {
                request: 6,
                result: Err(ControlError::NoDirectory { path: "/a".into() }),
            },
            ServerMessage::Command {
                request: 6,
                action: Action::Describe,
                target: every_condition(),
            },
            ServerMessage::Command {
                request: 7,
                action: Action::Split {
                    side: SplitSide::Down,
                    share: Share::parse("0.3").unwrap(),
                    launch: PaneLaunch::default(),
                },
                target: every_condition(),
            },
            ServerMessage::Command {
                request: 8,
                action: Action::Close,
                target: Target::default(),
            },
            ServerMessage::Command {
                request: 9,
                action: Action::Focus,
                target: Target::default(),
            },
            ServerMessage::Command {
                request: 10,
                action: Action::SendText {
                    text: "é\r\n".into(),
                },
                target: Target::default(),
            },
            ServerMessage::Command {
                request: 11,
                action: Action::SendKey {
                    keys: vec!["ctrl+c".into()],
                },
                target: Target::default(),
            },
            ServerMessage::Command {
                request: 12,
                action: Action::GetText {
                    range: TextRange::Block { number: 2 },
                    ansi: true,
                },
                target: Target::default(),
            },
            ServerMessage::ControlReply {
                request: 13,
                result: Ok(Reply::Text {
                    text: "\x1b[1mé\n".into(),
                }),
            },
            ServerMessage::ControlReply {
                request: 14,
                result: Ok(Reply::Block(BlockText {
                    command: Some("make".into()),
                    output: "a".into(),
                    status: BlockStatus::Failure,
                    exit_code: Some(2),
                })),
            },
            ServerMessage::ControlReply {
                request: 15,
                result: Err(ControlError::NoBlock { count: 3 }),
            },
            ServerMessage::ControlReply {
                request: 16,
                result: Ok(Reply::Attach {
                    window: 4,
                    kind: Kind::Quick,
                }),
            },
            ServerMessage::ControlReply {
                request: 17,
                result: Err(ControlError::ReplayTimeout),
            },
        ]
    }

    /// A target with every kind of condition.
    fn every_condition() -> Target {
        Target {
            window: Some(Uuid::from_u128(1)),
            tab: Some(Uuid::from_u128(2)),
            pane: Some(Uuid::from_u128(3)),
            filters: vec![
                Filter::Title("a".into()),
                Filter::Cwd("/b".into()),
                Filter::Cmd("c".into()),
                Filter::Kind(Kind::Quick),
            ],
            current: Some(Uuid::from_u128(4)),
        }
    }

    #[test]
    fn an_empty_outcome_is_refused_as_not_supported() {
        let frame = Frame {
            kind: server_type::CONTROL_REPLY,
            payload: br#"{"request":2,"new":true}"#.to_vec(),
        };
        assert_eq!(
            ServerMessage::from_frame(&frame).unwrap(),
            ServerMessage::ControlReply {
                request: 2,
                result: Err(ControlError::Unsupported),
            }
        );
    }

    /// Encodes `frame`, feeds the bytes through a decoder in one go and decodes it.
    fn through_decoder(frame: &Frame) -> Frame {
        let mut decoder = FrameDecoder::new();
        decoder.push(&frame.to_bytes());
        let decoded = decoder.next_frame().unwrap().unwrap();
        assert_eq!(decoder.pending(), 0);
        decoded
    }

    #[test]
    fn the_foreground_of_an_older_server_has_no_user() {
        let program: ForegroundProgram = serde_json::from_str(r#"{"pid":1,"name":"vim"}"#).unwrap();
        assert_eq!(program.user, None);
        assert_eq!(program.name, "vim");
    }

    #[test]
    fn every_client_message_round_trips() {
        for message in client_messages() {
            let frame = through_decoder(&message.to_frame());
            assert_eq!(ClientMessage::from_frame(&frame).unwrap(), message);
        }
    }

    #[test]
    fn every_server_message_round_trips() {
        for message in server_messages() {
            let frame = through_decoder(&message.to_frame());
            assert_eq!(ServerMessage::from_frame(&frame).unwrap(), message);
        }
    }

    #[test]
    fn frames_split_across_reads_are_reassembled() {
        let messages = client_messages();
        let stream: Vec<u8> = messages
            .iter()
            .flat_map(|message| message.to_frame().to_bytes())
            .collect();
        let mut decoder = FrameDecoder::new();
        let mut decoded = Vec::new();
        // One byte at a time: every header and payload is cut.
        for byte in &stream {
            decoder.push(std::slice::from_ref(byte));
            while let Some(frame) = decoder.next_frame().unwrap() {
                decoded.push(ClientMessage::from_frame(&frame).unwrap());
            }
        }
        assert_eq!(decoded, messages);
        assert_eq!(decoder.pending(), 0);
    }

    #[test]
    fn several_frames_in_one_read_are_all_returned() {
        let messages = server_messages();
        let stream: Vec<u8> = messages
            .iter()
            .flat_map(|message| message.to_frame().to_bytes())
            .collect();
        let mut decoder = FrameDecoder::new();
        decoder.push(&stream);
        let mut decoded = Vec::new();
        while let Some(frame) = decoder.next_frame().unwrap() {
            decoded.push(ServerMessage::from_frame(&frame).unwrap());
        }
        assert_eq!(decoded, messages);
    }

    #[test]
    fn partial_header_and_payload_wait_for_more_bytes() {
        let bytes = ClientMessage::Input {
            pane: ServerPaneId(1),
            bytes: b"abc".to_vec(),
        }
        .to_frame()
        .to_bytes();
        let mut decoder = FrameDecoder::new();
        decoder.push(&bytes[..3]);
        assert!(decoder.next_frame().unwrap().is_none());
        decoder.push(&bytes[3..bytes.len() - 1]);
        assert!(decoder.next_frame().unwrap().is_none());
        decoder.push(&bytes[bytes.len() - 1..]);
        assert!(decoder.next_frame().unwrap().is_some());
    }

    /// A frame whose payload is `len` bytes that depend on their position.
    fn patterned_frame(len: usize) -> Frame {
        Frame {
            kind: server_type::OUTPUT,
            payload: (0..len).map(|index| (index % 251) as u8).collect(),
        }
    }

    #[test]
    fn returning_a_frame_does_not_move_the_rest_of_the_batch() {
        let frames: Vec<Frame> = (0..50).map(patterned_frame).collect();
        let mut decoder = FrameDecoder::new();
        for frame in &frames {
            decoder.push(&frame.to_bytes());
        }
        let pushed = decoder.buf.len();
        let mut start = 0;
        for frame in &frames {
            assert_eq!(decoder.next_frame().unwrap().as_ref(), Some(frame));
            start += HEADER_LEN + frame.payload.len();
            assert_eq!(decoder.buf.len(), pushed);
            assert_eq!(decoder.start, start);
            assert_eq!(decoder.pending(), pushed - start);
        }
        assert!(decoder.next_frame().unwrap().is_none());
        assert!(decoder.buf.is_empty());
        assert_eq!(decoder.start, 0);
    }

    #[test]
    fn a_frame_cut_at_the_end_of_a_batch_is_kept_whole() {
        let first = patterned_frame(100);
        let cut = patterned_frame(300);
        let bytes = cut.to_bytes();
        // Within the header, then within the payload.
        for split in [3, 50] {
            let mut decoder = FrameDecoder::new();
            decoder.push(&first.to_bytes());
            decoder.push(&bytes[..split]);
            assert_eq!(decoder.next_frame().unwrap().as_ref(), Some(&first));
            assert!(decoder.next_frame().unwrap().is_none());
            assert_eq!(decoder.pending(), split);
            assert_eq!(decoder.start, 0);
            decoder.push(&bytes[split..]);
            assert_eq!(decoder.next_frame().unwrap().as_ref(), Some(&cut));
        }
    }

    #[test]
    fn the_memory_of_a_big_frame_is_released() {
        const BIG: usize = 1024 * 1024;
        let big = patterned_frame(BIG);
        let next = patterned_frame(300);
        let bytes = next.to_bytes();
        let mut decoder = FrameDecoder::new();
        decoder.push(&big.to_bytes());
        decoder.push(&bytes[..50]);
        assert!(decoder.buf.capacity() > BIG);
        assert_eq!(decoder.next_frame().unwrap().as_ref(), Some(&big));
        assert!(decoder.next_frame().unwrap().is_none());
        assert!(decoder.buf.capacity() < BIG);
        assert_eq!(decoder.pending(), 50);
        decoder.push(&bytes[50..]);
        assert_eq!(decoder.next_frame().unwrap().as_ref(), Some(&next));
    }

    #[test]
    fn ordinary_batches_do_not_reallocate_the_buffer() {
        const READ: usize = 64 * 1024;
        let batch = patterned_frame(READ - HEADER_LEN).to_bytes();
        let mut decoder = FrameDecoder::new();
        let mut capacity = None;
        for _ in 0..5 {
            decoder.push(&batch);
            while decoder.next_frame().unwrap().is_some() {}
            assert_eq!(
                *capacity.get_or_insert(decoder.buf.capacity()),
                decoder.buf.capacity()
            );
        }
        assert!(capacity.unwrap() >= READ);
    }

    #[test]
    fn read_frame_reads_a_blocking_stream() {
        let messages = server_messages();
        let stream: Vec<u8> = messages
            .iter()
            .flat_map(|message| message.to_frame().to_bytes())
            .collect();
        let mut reader = io::Cursor::new(stream);
        let mut decoded = Vec::new();
        while let Some(frame) = read_frame(&mut reader).unwrap() {
            decoded.push(ServerMessage::from_frame(&frame).unwrap());
        }
        assert_eq!(decoded, messages);
    }

    #[test]
    fn read_frame_fails_on_a_stream_cut_inside_a_frame() {
        let bytes = ServerMessage::Output {
            pane: ServerPaneId(1),
            bytes: b"abc".to_vec(),
        }
        .to_frame()
        .to_bytes();
        let mut reader = io::Cursor::new(bytes[..bytes.len() - 1].to_vec());
        assert!(matches!(read_frame(&mut reader), Err(ProtocolError::Io(_))));
        let mut reader = io::Cursor::new(bytes[..2].to_vec());
        assert!(matches!(read_frame(&mut reader), Err(ProtocolError::Io(_))));
    }

    #[test]
    fn write_frame_writes_header_and_payload() {
        let frame = ClientMessage::Detach.to_frame();
        let mut out = Vec::new();
        write_frame(&mut out, &frame).unwrap();
        assert_eq!(out, frame.to_bytes());
    }

    #[test]
    fn answers_without_uuids_decode_nil_ones() {
        // A server older than the fields answers without them.
        let decode = |kind, payload: &[u8]| {
            ServerMessage::from_frame(&Frame {
                kind,
                payload: payload.to_vec(),
            })
            .unwrap()
        };
        assert_eq!(
            decode(server_type::WINDOW_CREATED, br#"{"window":5}"#),
            ServerMessage::WindowCreated {
                window: WindowId(5),
                uuid: Uuid::nil(),
            }
        );
        assert_eq!(
            decode(server_type::SPAWNED, br#"{"request":9,"pane":7}"#),
            ServerMessage::Spawned {
                request: 9,
                result: Ok(SpawnedPane {
                    pane: ServerPaneId(7),
                    uuid: Uuid::nil(),
                }),
            }
        );
    }

    #[test]
    fn unknown_fields_are_ignored_and_missing_ones_default() {
        let frame = Frame {
            kind: client_type::SPAWN,
            payload: br#"{"program":"sh","future_field":[1,2],"size":{"cols":80,"extra":true}}"#
                .to_vec(),
        };
        let ClientMessage::Spawn(spawn) = ClientMessage::from_frame(&frame).unwrap() else {
            panic!("not a spawn");
        };
        assert_eq!(spawn.program, "sh");
        assert_eq!(
            spawn.size,
            PtySize {
                cols: 80,
                ..PtySize::default()
            }
        );
        assert!(spawn.args.is_empty());
        assert_eq!(spawn.cwd, None);

        let frame = Frame {
            kind: server_type::HELLO,
            payload: br#"{"version":"9.0.0","new":{}}"#.to_vec(),
        };
        assert_eq!(
            ServerMessage::from_frame(&frame).unwrap(),
            ServerMessage::Hello(Hello {
                version: "9.0.0".into(),
                handoff_format: 0
            })
        );
    }

    #[test]
    fn an_attached_answer_without_sizes_or_uuids_decodes_the_default_ones_per_pane() {
        // A server older than the fields answers without them.
        let frame = Frame {
            kind: server_type::ATTACHED,
            payload: br#"{"window":4,"panes":[7,8]}"#.to_vec(),
        };
        assert_eq!(
            ServerMessage::from_frame(&frame).unwrap(),
            ServerMessage::Attached {
                window: WindowId(4),
                result: Ok(AttachedWindow {
                    uuid: Uuid::nil(),
                    panes: [7, 8]
                        .map(|pane| AttachedPane {
                            pane: ServerPaneId(pane),
                            uuid: Uuid::nil(),
                            size: PtySize::default(),
                        })
                        .to_vec(),
                }),
            }
        );
    }

    #[test]
    fn an_attached_answer_with_an_unknown_field_is_still_decoded() {
        // A window older than `sizes` ignores the field as any other unknown one.
        let frame = Frame {
            kind: server_type::ATTACHED,
            payload: br#"{"window":4,"panes":[7],"sizes":[{"cols":80,"rows":24,"cell_width":9,"cell_height":18}],"answer_format":2}"#
                .to_vec(),
        };
        assert_eq!(
            ServerMessage::from_frame(&frame).unwrap(),
            ServerMessage::Attached {
                window: WindowId(4),
                result: Ok(AttachedWindow {
                    uuid: Uuid::nil(),
                    panes: vec![AttachedPane {
                        pane: ServerPaneId(7),
                        uuid: Uuid::nil(),
                        size: PtySize {
                            cols: 80,
                            rows: 24,
                            cell_width: 9,
                            cell_height: 18,
                        },
                    }],
                }),
            }
        );
    }

    #[test]
    fn unknown_type_is_an_error() {
        let frame = Frame {
            kind: 0x7E,
            payload: b"{}".to_vec(),
        };
        assert!(matches!(
            ClientMessage::from_frame(&frame),
            Err(ProtocolError::UnknownType(0x7E))
        ));
        assert!(matches!(
            ServerMessage::from_frame(&frame),
            Err(ProtocolError::UnknownType(0x7E))
        ));
    }

    #[test]
    fn raw_message_shorter_than_its_header_is_an_error() {
        let frame = Frame {
            kind: server_type::REPLAY,
            payload: vec![0; 20],
        };
        assert!(matches!(
            ServerMessage::from_frame(&frame),
            Err(ProtocolError::Truncated(_))
        ));
    }

    #[test]
    fn oversized_frame_is_rejected() {
        let mut decoder = FrameDecoder::new();
        let len = u32::try_from(MAX_PAYLOAD_LEN + 1).unwrap();
        decoder.push(&len.to_le_bytes());
        decoder.push(&[client_type::INPUT]);
        assert!(matches!(
            decoder.next_frame(),
            Err(ProtocolError::TooLong(_))
        ));
    }

    // `Hello` and `Upgrade` are frozen for life: these bytes must never change, or an
    // older server could no longer be told to hand over to a newer binary.

    #[test]
    fn client_hello_bytes_are_frozen() {
        let hello = ClientMessage::Hello(Hello {
            version: "0.5.0".into(),
            handoff_format: 1,
        });
        let expected = b"\x26\x00\x00\x00\x01{\"version\":\"0.5.0\",\"handoff_format\":1}";
        assert_eq!(hello.to_frame().to_bytes(), expected);
        let frame = through_decoder(&Frame {
            kind: expected[4],
            payload: expected[5..].to_vec(),
        });
        assert_eq!(ClientMessage::from_frame(&frame).unwrap(), hello);
    }

    #[test]
    fn server_hello_bytes_are_frozen() {
        let hello = ServerMessage::Hello(Hello {
            version: "0.5.0".into(),
            handoff_format: 1,
        });
        let expected = b"\x26\x00\x00\x00\x01{\"version\":\"0.5.0\",\"handoff_format\":1}";
        assert_eq!(hello.to_frame().to_bytes(), expected);
        let frame = through_decoder(&Frame {
            kind: expected[4],
            payload: expected[5..].to_vec(),
        });
        assert_eq!(ServerMessage::from_frame(&frame).unwrap(), hello);
    }

    #[test]
    fn upgrade_bytes_are_frozen() {
        let upgrade = ClientMessage::Upgrade {
            exe: PathBuf::from("/usr/bin/graphene"),
        };
        let expected = b"\x1b\x00\x00\x00\xff{\"exe\":\"/usr/bin/graphene\"}";
        assert_eq!(upgrade.to_frame().to_bytes(), expected);
        let frame = through_decoder(&Frame {
            kind: expected[4],
            payload: expected[5..].to_vec(),
        });
        assert_eq!(ClientMessage::from_frame(&frame).unwrap(), upgrade);
    }
}
