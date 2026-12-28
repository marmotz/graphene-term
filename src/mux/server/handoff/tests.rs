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

/// Format 4 writes what format 3 does: only its number differs.
const FORMAT_4: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/handoff/format-4.bin"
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
fn the_frozen_state_of_format_4_is_still_read() {
    assert_eq!(read(&mut &FORMAT_4[..]).unwrap(), reference_3());
}

#[test]
fn format_4_is_still_written_as_frozen() {
    // A change of what this format writes needs a new format, and a reader for the
    // states that older binaries write.
    assert_eq!(FORMAT, 4);
    assert_eq!(encode(&reference_3()), FORMAT_4);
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
