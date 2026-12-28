use super::*;
use crate::mux::control::events::{Change, EventKind};
use crate::mux::control::{
    BlockStatus, BlockText, Candidate, Created, CreatedTab, Filter, Focused, Kind, PaneInfo,
    PaneLaunch, Share, Snapshot, SplitSide, TabInfo, TextRange, WindowInfo,
};

#[expect(clippy::too_many_lines, reason = "list of every protocol message")]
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
        ClientMessage::MovePanes {
            panes: vec![pane, ServerPaneId(8)],
            layout: r#"{"version":1}"#.into(),
            to: None,
        },
        ClientMessage::MovePanes {
            panes: vec![pane],
            layout: String::new(),
            to: Some(WindowId(3)),
        },
        ClientMessage::Merge {
            window: WindowId(4),
        },
        ClientMessage::ListWindows,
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

#[expect(clippy::too_many_lines, reason = "list of every protocol message")]
fn server_messages() -> Vec<ServerMessage> {
    let pane = ServerPaneId(7);
    vec![
        ServerMessage::Moved {
            result: Ok(WindowId(4)),
        },
        ServerMessage::Moved {
            result: Err("not your panes".into()),
        },
        ServerMessage::Offered {
            window: DetachedWindow {
                id: WindowId(4),
                detached_at_ms: 12,
                layout: r#"{"version":1}"#.into(),
                panes: vec![pane],
            },
        },
        ServerMessage::Merged {
            window: WindowId(4),
            result: Ok(AttachedWindow {
                uuid: Uuid::from_u128(1),
                panes: vec![AttachedPane {
                    pane,
                    uuid: Uuid::from_u128(2),
                    size: PtySize::default(),
                }],
            }),
        },
        ServerMessage::Merged {
            window: WindowId(4),
            result: Err("no such window".into()),
        },
        ServerMessage::OtherWindows {
            windows: vec![OtherWindow {
                window: WindowId(2),
                title: "~/src".into(),
                tabs: 3,
            }],
        },
        ServerMessage::OtherWindows {
            windows: Vec::new(),
        },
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
