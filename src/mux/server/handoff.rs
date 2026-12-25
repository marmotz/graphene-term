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
pub const FORMAT: u32 = 3;

/// The first bytes of a handed over state.
const MAGIC: [u8; 8] = *b"GRPHMUXH";

/// The header written and read by formats 1 to 3, with the descriptors as numbers valid in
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
        // UUID: their windows and panes get new ones.
        1..=3 => read_panes(input),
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
mod tests {
    use super::*;

    /// The state frozen in `tests/fixtures/handoff/format-1.bin`, which has no UUID: they
    /// are nil here.
    fn reference() -> State {
        State {
            header: Header {
                listener: 3,
                lock: 4,
                last_pane: 7,
                last_window: 2,
                windows: vec![
                    WindowState {
                        id: 1,
                        panes: vec![5, 7],
                        layout: "{\"version\":1}".into(),
                        detached_at_ms: 1_764_300_000_000,
                        uuid: Uuid::nil(),
                    },
                    WindowState {
                        id: 2,
                        panes: vec![6],
                        layout: String::new(),
                        detached_at_ms: 1_764_300_000_500,
                        uuid: Uuid::nil(),
                    },
                ],
                panes: vec![
                    PaneState {
                        id: 5,
                        master: 9,
                        pid: 4242,
                        journal_start: 0,
                        journal_len: 11,
                        truncated: false,
                        input_len: 3,
                        eof: false,
                        protected: Vec::new(),
                        kept: Vec::new(),
                        uuid: Uuid::nil(),
                    },
                    PaneState {
                        id: 6,
                        master: 10,
                        pid: 4243,
                        journal_start: 1024,
                        journal_len: 0,
                        truncated: true,
                        input_len: 0,
                        eof: true,
                        protected: Vec::new(),
                        kept: Vec::new(),
                        uuid: Uuid::nil(),
                    },
                    PaneState {
                        id: 7,
                        master: 11,
                        pid: 4244,
                        journal_start: 12,
                        journal_len: 6,
                        truncated: false,
                        input_len: 0,
                        eof: false,
                        protected: Vec::new(),
                        kept: Vec::new(),
                        uuid: Uuid::nil(),
                    },
                ],
            },
            panes: vec![
                PaneBytes {
                    journal: b"$ echo hi\r\n".to_vec(),
                    kept: Vec::new(),
                    input: b"ls\r".to_vec(),
                },
                PaneBytes::default(),
                PaneBytes {
                    journal: b"\x1b[1mok".to_vec(),
                    kept: Vec::new(),
                    input: Vec::new(),
                },
            ],
        }
    }

    /// The state frozen in `tests/fixtures/handoff/format-2.bin`: [`reference`] with
    /// protected ranges and segments, still without UUID.
    fn reference_2() -> State {
        let mut state = reference();
        state.header.panes[2].protected = vec![(0, 4), (6, 11), (12, 18)];
        state.header.panes[2].kept = vec![
            KeptState { start: 0, len: 4 },
            KeptState { start: 6, len: 5 },
        ];
        state.panes[2].kept = vec![b"one\n".to_vec(), b"three".to_vec()];
        state
    }

    /// The state frozen in `tests/fixtures/handoff/format-3.bin`: [`reference_2`] with
    /// the UUIDs of its windows and panes.
    fn reference_3() -> State {
        let mut state = reference_2();
        let uuid = |n: u128| Uuid::from_u128(0x019a_c9b3_1c00_7000_8000_0000_0000_0000 + n);
        for window in &mut state.header.windows {
            window.uuid = uuid(u128::from(window.id));
        }
        for pane in &mut state.header.panes {
            pane.uuid = uuid(0x100 + u128::from(pane.id));
        }
        state
    }

    /// `state`, read from a format without UUID, with those it was given set to nil like
    /// in the references, once checked: each is new.
    fn without_uuids(mut state: State) -> State {
        let windows = state.header.windows.iter_mut().map(|it| &mut it.uuid);
        let panes = state.header.panes.iter_mut().map(|it| &mut it.uuid);
        let mut seen = std::collections::BTreeSet::new();
        for uuid in windows.chain(panes) {
            assert_eq!(uuid.get_version_num(), 7);
            assert!(seen.insert(*uuid), "{uuid} given twice");
            *uuid = Uuid::nil();
        }
        state
    }

    fn encode(state: &State) -> Vec<u8> {
        let mut out = Vec::new();
        let bytes = state.panes.iter().flat_map(|pane| {
            std::iter::once(pane.journal.as_slice())
                .chain(pane.kept.iter().map(Vec::as_slice))
                .chain([pane.input.as_slice()])
        });
        write(&mut out, &state.header, bytes).unwrap();
        out
    }

    const FORMAT_1: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/handoff/format-1.bin"
    ));

    const FORMAT_2: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/handoff/format-2.bin"
    ));

    const FORMAT_3: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/handoff/format-3.bin"
    ));

    #[test]
    fn a_state_reads_back_as_written() {
        let state = reference_3();
        assert_eq!(read(&mut encode(&state).as_slice()).unwrap(), state);
    }

    #[test]
    fn the_frozen_state_of_format_1_is_still_read() {
        let state = read(&mut &FORMAT_1[..]).unwrap();
        assert_eq!(without_uuids(state), reference());
    }

    #[test]
    fn the_frozen_state_of_format_2_is_still_read() {
        let state = read(&mut &FORMAT_2[..]).unwrap();
        assert_eq!(without_uuids(state), reference_2());
    }

    #[test]
    fn the_frozen_state_of_format_3_is_still_read() {
        assert_eq!(read(&mut &FORMAT_3[..]).unwrap(), reference_3());
    }

    #[test]
    fn format_3_is_still_written_as_frozen() {
        // A change of what this format writes needs a new format, and a reader for the
        // states that older binaries write.
        assert_eq!(FORMAT, 3);
        assert_eq!(encode(&reference_3()), FORMAT_3);
    }

    #[test]
    fn a_state_cut_short_or_of_an_unknown_format_is_refused() {
        let bytes = encode(&reference());
        for len in [0, 4, MAGIC.len() + 4, bytes.len() - 1] {
            assert!(read(&mut &bytes[..len]).is_err(), "cut at {len}");
        }
        let mut unknown = bytes.clone();
        unknown[MAGIC.len()..MAGIC.len() + 4].copy_from_slice(&99u32.to_le_bytes());
        assert!(read(&mut unknown.as_slice()).is_err());
        let mut foreign = bytes;
        foreign[0] = b'X';
        assert!(read(&mut foreign.as_slice()).is_err());
    }
}
