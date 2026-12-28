//! The state a server hands over to the binary that replaces it in the same process
//! (`Upgrade`): its panes, with their master descriptors, process ids, journals and
//! pending input, its windows, and the descriptors of the socket and of the lock.
//!
//! The state is written to a descriptor kept open across `execve`, read back by the new
//! binary from `graphene --mux --resume <fd>`. It starts with [`MAGIC`] and the format
//! number, then the length of a JSON header, the header, and the bytes of each pane
//! (journal, kept segments, then pending input) in the order of the header.
//!
//! A binary reads every format written by an older one: each gives the current
//! [`State`], and a frozen example of each format
//! (`tests/fixtures/handoff/`) is read back by the tests.

use std::io::{self, Read, Write};
use std::os::fd::RawFd;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Newest format this binary writes; it reads every format from 1 to this one.
pub const FORMAT: u32 = 4;

/// The first bytes of a handed over state.
const MAGIC: [u8; 8] = *b"GRPHMUXH";

/// The header written and read by formats 1 to 4, with the descriptors as numbers valid in
/// the process across `execve`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// The listening socket, kept open so that no window finds it closed.
    pub listener: RawFd,
    /// The lock file, kept open so that the lock is never released.
    pub lock: RawFd,
    /// The id of the last pane started.
    pub last_pane: u64,
    /// The id of the last window created.
    pub last_window: u64,
    pub windows: Vec<WindowState>,
    pub panes: Vec<PaneState>,
}

/// A server window. Every window is detached by the handover: the connections of the
/// windows close with `execve`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub id: u64,
    pub panes: Vec<u64>,
    pub layout: String,
    pub detached_at_ms: u64,
    /// The id shown to the user. Since format 3: a new one is drawn for a window of an
    /// older format.
    #[serde(default = "Uuid::now_v7")]
    pub uuid: Uuid,
}

/// A pane, its bytes stored after the header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneState {
    pub id: u64,
    /// The PTY master.
    pub master: RawFd,
    /// The process started on the PTY, a child of the server still.
    pub pid: i32,
    /// Absolute offset of the first byte of the journal.
    pub journal_start: u64,
    pub journal_len: u64,
    pub truncated: bool,
    /// Bytes typed in the pane that the PTY had not taken yet.
    pub input_len: u64,
    /// The PTY had reported its end.
    pub eof: bool,
    /// The ranges of the journal to hold on to. Since format 2.
    #[serde(default)]
    pub protected: Vec<(u64, u64)>,
    /// The segments kept apart from the journal, oldest first. Since format 2.
    #[serde(default)]
    pub kept: Vec<KeptState>,
    /// The id shown to the user. Since format 3: a new one is drawn for a pane of an
    /// older format.
    #[serde(default = "Uuid::now_v7")]
    pub uuid: Uuid,
}

/// A segment of a journal, its bytes stored after those of the journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptState {
    pub start: u64,
    pub len: u64,
}

/// A state read back: the header and the bytes of each pane, in the order of
/// `header.panes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub header: Header,
    pub panes: Vec<PaneBytes>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaneBytes {
    pub journal: Vec<u8>,
    /// The bytes of each segment of [`PaneState::kept`].
    pub kept: Vec<Vec<u8>>,
    pub input: Vec<u8>,
}

/// Writes the state of `header` in the current [`FORMAT`]. `bytes` gives, for each pane
/// of `header.panes` in order, the parts of its journal, then of its segments, then of
/// its pending input: their lengths add up to `journal_len`, the `len` of each of
/// `kept` and `input_len`.
pub fn write<'a>(
    out: &mut impl Write,
    header: &Header,
    bytes: impl IntoIterator<Item = &'a [u8]>,
) -> io::Result<()> {
    let json = serde_json::to_vec(header).map_err(io::Error::other)?;
    out.write_all(&MAGIC)?;
    out.write_all(&FORMAT.to_le_bytes())?;
    out.write_all(&(json.len() as u64).to_le_bytes())?;
    out.write_all(&json)?;
    for part in bytes {
        out.write_all(part)?;
    }
    out.flush()
}

/// Reads a state written by this binary or an older one.
pub fn read(input: &mut impl Read) -> io::Result<State> {
    let mut magic = [0u8; MAGIC.len()];
    input.read_exact(&mut magic)?;
    if magic != MAGIC {
        return Err(invalid("not a handed over state"));
    }
    let mut format = [0u8; 4];
    input.read_exact(&mut format)?;
    match u32::from_le_bytes(format) {
        // Format 1 has no segment: its panes read with none. Formats 1 and 2 have no
        // UUID: their windows and panes get new ones. Format 4 writes what format 3
        // does: it tells that both sides know how to move panes between windows.
        1..=4 => read_panes(input),
        format => Err(invalid(&format!("unknown handover format {format}"))),
    }
}

/// Reads the rest of a state, after its format number.
fn read_panes(input: &mut impl Read) -> io::Result<State> {
    let mut len = [0u8; 8];
    input.read_exact(&mut len)?;
    let len = usize::try_from(u64::from_le_bytes(len)).map_err(|_| invalid("header too long"))?;
    let mut json = Vec::new();
    input.take(len as u64).read_to_end(&mut json)?;
    if json.len() != len {
        return Err(invalid("header cut short"));
    }
    let header: Header = serde_json::from_slice(&json).map_err(io::Error::other)?;
    let mut panes = Vec::with_capacity(header.panes.len());
    for pane in &header.panes {
        panes.push(PaneBytes {
            journal: read_exactly(input, pane.journal_len)?,
            kept: pane
                .kept
                .iter()
                .map(|segment| read_exactly(input, segment.len))
                .collect::<io::Result<_>>()?,
            input: read_exactly(input, pane.input_len)?,
        });
    }
    Ok(State { header, panes })
}

fn read_exactly(input: &mut impl Read, len: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(len).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(invalid("pane bytes cut short"));
    }
    Ok(bytes)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

#[cfg(test)]
mod tests;
