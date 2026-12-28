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

/// Handover format from which both sides know how to move panes between server windows:
/// [`ClientMessage::MovePanes`], [`ClientMessage::Merge`], [`ClientMessage::ListWindows`]
/// and their answers.
pub const MOVE_HANDOFF_FORMAT: u32 = 4;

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

/// Another attached window, that panes can be moved to.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OtherWindow {
    pub window: WindowId,
    /// Title of its active tab, else the folder of the active pane of that tab. Empty
    /// when the layout tells neither.
    pub title: String,
    /// How many tabs its layout holds.
    pub tabs: usize,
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
    /// Takes `panes` out of the window of the client into a new detached window of
    /// layout `layout`, offered to the attached window `to` when there is one. Answered
    /// by [`ServerMessage::Moved`]. Only understood by a server whose `handoff_format`
    /// is at least [`MOVE_HANDOFF_FORMAT`].
    MovePanes {
        panes: Vec<ServerPaneId>,
        layout: String,
        to: Option<WindowId>,
    },
    /// Adds the panes of the detached `window` to the window of the client, which stays
    /// attached: answered by [`ServerMessage::Merged`], then their
    /// [`ServerMessage::Replay`]. Same requirement as [`ClientMessage::MovePanes`].
    Merge {
        window: WindowId,
    },
    /// Asks for [`ServerMessage::OtherWindows`]. Same requirement as
    /// [`ClientMessage::MovePanes`].
    ListWindows,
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
    /// The answer to [`ClientMessage::MovePanes`]: the detached window that now holds
    /// the panes, or why none of them moved.
    Moved {
        result: Result<WindowId, String>,
    },
    /// A window moved its panes into the detached `window` for this one, which takes
    /// them with [`ClientMessage::Merge`]. Only sent to a window whose `handoff_format`
    /// is at least [`MOVE_HANDOFF_FORMAT`].
    Offered {
        window: DetachedWindow,
    },
    /// The answer to [`ClientMessage::Merge`]: the panes taken from the detached
    /// `window`, which is gone, whose [`ServerMessage::Replay`] follow, or why they
    /// cannot be taken.
    Merged {
        window: WindowId,
        result: Result<AttachedWindow, String>,
    },
    /// The answer to [`ClientMessage::ListWindows`].
    OtherWindows {
        windows: Vec<OtherWindow>,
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
    pub const MOVE_PANES: u8 = 0x14;
    pub const MERGE: u8 = 0x15;
    pub const LIST_WINDOWS: u8 = 0x16;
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
    pub const MOVED: u8 = 0x10;
    pub const OFFERED: u8 = 0x11;
    pub const MERGED: u8 = 0x12;
    pub const OTHER_WINDOWS: u8 = 0x13;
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
    use std::iter::repeat;
    use std::path::PathBuf;

    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    use super::{
        AttachedPane, AttachedWindow, ControlError, DetachedWindow, ForegroundProgram, OtherWindow,
        PtySize, Reply, ServerPaneId, WindowId,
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
    pub struct MovePanes {
        pub panes: Vec<ServerPaneId>,
        pub layout: String,
        pub to: Option<WindowId>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Moved {
        pub window: Option<WindowId>,
        pub error: Option<String>,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Offered {
        pub window: DetachedWindow,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct OtherWindows {
        pub windows: Vec<OtherWindow>,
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

    impl Attached {
        /// The answer about `window`: its panes, or why it was refused.
        pub fn new(window: WindowId, result: &Result<AttachedWindow, String>) -> Self {
            match result {
                Ok(attached) => Self {
                    window,
                    panes: attached.panes.iter().map(|pane| pane.pane).collect(),
                    sizes: attached.panes.iter().map(|pane| pane.size).collect(),
                    uuid: attached.uuid,
                    pane_uuids: attached.panes.iter().map(|pane| pane.uuid).collect(),
                    error: None,
                },
                Err(error) => Self {
                    window,
                    error: Some(error.clone()),
                    ..Self::default()
                },
            }
        }

        /// The panes, or why the window was refused. A server older than `sizes` or
        /// `pane_uuids` sends none: the missing ones read as the default, taken as
        /// unknown.
        pub fn result(self) -> Result<AttachedWindow, String> {
            if let Some(error) = self.error {
                return Err(error);
            }
            Ok(AttachedWindow {
                uuid: self.uuid,
                panes: self
                    .panes
                    .into_iter()
                    .zip(self.sizes.into_iter().chain(repeat(PtySize::default())))
                    .zip(self.pane_uuids.into_iter().chain(repeat(Uuid::nil())))
                    .map(|((pane, size), uuid)| AttachedPane { pane, uuid, size })
                    .collect(),
            })
        }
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
            Self::MovePanes { panes, layout, to } => json_frame(
                t::MOVE_PANES,
                &json::MovePanes {
                    panes: panes.clone(),
                    layout: layout.clone(),
                    to: *to,
                },
            ),
            Self::Merge { window } => json_frame(t::MERGE, &json::Window { window: *window }),
            Self::ListWindows => json_frame(t::LIST_WINDOWS, &json::Empty {}),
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
            t::MOVE_PANES => {
                let moving: json::MovePanes = from_json(payload)?;
                Self::MovePanes {
                    panes: moving.panes,
                    layout: moving.layout,
                    to: moving.to,
                }
            }
            t::MERGE => Self::Merge {
                window: from_json::<json::Window>(payload)?.window,
            },
            t::LIST_WINDOWS => Self::ListWindows,
            t::UPGRADE => Self::Upgrade {
                exe: from_json::<json::Upgrade>(payload)?.exe,
            },
            kind => return Err(ProtocolError::UnknownType(kind)),
        })
    }
}

impl ServerMessage {
    #[expect(clippy::too_many_lines, reason = "one arm per protocol message")]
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
                json_frame(t::ATTACHED, &json::Attached::new(*window, result))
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
            Self::Moved { result } => json_frame(
                t::MOVED,
                &json::Moved {
                    window: result.as_ref().ok().copied(),
                    error: result.as_ref().err().cloned(),
                },
            ),
            Self::Offered { window } => json_frame(
                t::OFFERED,
                &json::Offered {
                    window: window.clone(),
                },
            ),
            Self::Merged { window, result } => {
                json_frame(t::MERGED, &json::Attached::new(*window, result))
            }
            Self::OtherWindows { windows } => json_frame(
                t::OTHER_WINDOWS,
                &json::OtherWindows {
                    windows: windows.clone(),
                },
            ),
        }
    }

    #[expect(clippy::too_many_lines, reason = "one arm per protocol message")]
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
                Self::Attached {
                    window: attached.window,
                    result: attached.result(),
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
            t::MOVED => {
                let moved: json::Moved = from_json(payload)?;
                Self::Moved {
                    result: moved.window.ok_or_else(|| moved.error.unwrap_or_default()),
                }
            }
            t::OFFERED => Self::Offered {
                window: from_json::<json::Offered>(payload)?.window,
            },
            t::MERGED => {
                let merged: json::Attached = from_json(payload)?;
                Self::Merged {
                    window: merged.window,
                    result: merged.result(),
                }
            }
            t::OTHER_WINDOWS => Self::OtherWindows {
                windows: from_json::<json::OtherWindows>(payload)?.windows,
            },
            kind => return Err(ProtocolError::UnknownType(kind)),
        })
    }
}

#[cfg(test)]
mod tests;
