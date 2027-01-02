use super::*;
use crate::terminal::progress::ProgressState;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// What a read gave, bytes left out.
#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Signal(Signal),
    Remote(String, Signal),
    Clear,
    Notify(Notice),
    Progress(ProgressReport),
    ModifyOtherKeys(u8),
    ModifyOtherKeysQuery,
    VersionQuery,
    Mark(Mark),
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
                Chunk::Signal(Origin::Local, s) => seen.push(Seen::Signal(s)),
                Chunk::Signal(Origin::Connection(token), s) => seen.push(Seen::Remote(token, s)),
                Chunk::Clear => seen.push(Seen::Clear),
                Chunk::Notify(n) => seen.push(Seen::Notify(n)),
                Chunk::Progress(p) => seen.push(Seen::Progress(p)),
                Chunk::ModifyOtherKeys(level) => seen.push(Seen::ModifyOtherKeys(level)),
                Chunk::ModifyOtherKeysQuery => seen.push(Seen::ModifyOtherKeysQuery),
                Chunk::VersionQuery => seen.push(Seen::VersionQuery),
                Chunk::Mark(mark) => seen.push(Seen::Mark(mark)),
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
            Chunk::Signal(Origin::Local, Signal::End { status: Some(0) }),
            Chunk::Bytes(b"cd"),
        ]
    );
}

#[test]
fn a_connection_token_is_reported_as_the_origin() {
    let other = "ffffffffffffffffffffffffffffffff";
    let stream = format!("\x1b]6973;{other};end;0\x07\x1b]6973;{TOKEN};end;1\x07");
    assert_eq!(
        events(&[stream.as_bytes()]),
        [
            Seen::Remote(other.to_owned(), Signal::End { status: Some(0) }),
            ended(Some(1)),
        ]
    );
}

#[test]
fn a_long_signal_of_a_connection_is_collected() {
    let other = "ffffffffffffffffffffffffffffffff";
    let command = "x".repeat(MAX_COMMAND_LEN);
    let stream = format!(
        "\x1b]6973;{other};start;{}\x07",
        encode_base64(command.as_bytes())
    );
    assert_eq!(
        events(&[stream.as_bytes()]),
        [Seen::Remote(other.to_owned(), Signal::Start { command })]
    );
}

#[test]
fn an_announce_of_the_session_token_is_dropped() {
    let other = "ffffffffffffffffffffffffffffffff";
    let host = encode_base64(b"me@prod");
    let stream = format!(
        "\x1b]6973;{TOKEN};ssh-mode;7;{host};{TOKEN}\x07\
             \x1b]6973;{other};ssh-mode;7;{host};{TOKEN}\x07"
    );
    assert!(events(&[stream.as_bytes()]).is_empty());
}

#[test]
fn wrong_or_missing_token_is_passed_through() {
    let short = "f".repeat(31);
    let upper = "F".repeat(32);
    let stream = format!(
        "\x1b]6973;{short};end;0\x07\x1b]6973;{upper};end;0\x07\x1b]6973;;end;0\x07\
             \x1b]6973;end;0\x07\x1b]6973;{TOKEN}x;end;0\x07"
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
    let other = format!("\x1b]6973;{TOKEN};end;0\x07");
    assert!(
        scanner
            .split(other.as_bytes())
            .all(|chunk| matches!(chunk, Chunk::Bytes(_)))
    );
}

#[test]
fn prompt_signal_tells_the_continuation_indent() {
    // An unknown field is ignored.
    let stream = format!(
        "\x1b]6973;{TOKEN};prompt\x1b\\$ \x1b]6973;{TOKEN};prompt;x\x07\
             \x1b]6973;{TOKEN};prompt;indented\x1b\\"
    );
    let prompt = |indented| {
        Seen::Signal(Signal::Prompt {
            indented,
            run: false,
            restore: false,
            rundir: false,
        })
    };
    assert_eq!(
        events(&[stream.as_bytes()]),
        [prompt(false), prompt(false), prompt(true)]
    );
}

#[test]
fn prompt_signal_offers_to_change_directory() {
    let stream = format!("\x1b]6973;{TOKEN};prompt;run;rundir\x07");
    assert_eq!(
        events(&[stream.as_bytes()]),
        [Seen::Signal(Signal::Prompt {
            indented: false,
            run: true,
            restore: false,
            rundir: true,
        })]
    );
}

#[test]
fn entered_signal() {
    let stream = format!(
        "\x1b]6973;{TOKEN};entered;ok\x07\x1b]6973;{TOKEN};entered;fail\x07\
             \x1b]6973;{TOKEN};entered\x07\x1b]6973;{TOKEN};entered;x\x07"
    );
    assert_eq!(
        events(&[stream.as_bytes()]),
        [
            Seen::Signal(Signal::Entered { ok: true }),
            Seen::Signal(Signal::Entered { ok: false }),
        ]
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
                rundir: false,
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
fn unpadded_base64_is_accepted_and_invalid_gives_an_empty_command() {
    let stream = format!(
        "\x1b]6973;{TOKEN};start;not base64!\x07\x1b]6973;{TOKEN};start;QQ=\x07\
             \x1b]6973;{TOKEN};start\x07\x1b]6973;{TOKEN};start;bHM\x07"
    );
    assert_eq!(
        events(&[stream.as_bytes()]),
        [started(""), started(""), started(""), started("ls")]
    );
}

#[test]
fn a_command_is_kept_up_to_the_cap_and_empty_over_it() {
    let command = "x".repeat(MAX_COMMAND_LEN);
    assert_eq!(events(&[&start(&command)]), [started(&command)]);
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
fn osc_8_is_not_reported() {
    assert!(events(&[b"\x1b]8;;http://x\x07link\x1b]8;;\x07"]).is_empty());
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
    // A control inside a CSI keeps the sequence.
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
    let prompt = format!("\x1b[?2004h\x1b[?2031h\x1b[>4;1m\x1b=\x1b]6973;{TOKEN};prompt\x1b\\> ");
    assert_eq!(
        events(&[prompt.as_bytes()]),
        [
            Seen::ModifyOtherKeys(1),
            Seen::Signal(Signal::Prompt {
                indented: false,
                run: false,
                restore: false,
                rundir: false,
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
fn version_query() {
    for query in [&b"\x1b[>q"[..], b"\x1b[>0q"] {
        assert_eq!(events(&[query]), [Seen::VersionQuery], "{query:?}");
        for cut in 1..query.len() {
            assert_eq!(
                events(&[&query[..cut], &query[cut..]]),
                [Seen::VersionQuery],
                "{query:?} cut at {cut}"
            );
        }
    }
}

#[test]
fn version_query_follows_the_bytes_of_its_sequence() {
    let mut scanner = Scanner::new(TOKEN);
    let chunks: Vec<_> = scanner.split(b"a\x1b[>qb").collect();
    assert_eq!(
        chunks,
        [
            Chunk::Bytes(b"a\x1b[>q"),
            Chunk::VersionQuery,
            Chunk::Bytes(b"b"),
        ]
    );
}

#[test]
fn other_q_sequences_are_not_a_version_query() {
    // Cursor shape (`CSI SP q`), another parameter, DECLL, another private marker,
    // an aborted query.
    let stream = b"\x1b[ q\x1b[2 q\x1b[> q\x1b[>1q\x1b[>0;0q\x1b[q\x1b[0q\x1b[?q\x1b[>\x18q";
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
        events(&[b"\x1b]9;13\x07\x1b]9;0;x\x07\x1b]9;4 done\x07\x1b]9;40%\x07"]),
        [
            notified(None, "13"),
            notified(None, "0;x"),
            notified(None, "4 done"),
            notified(None, "40%")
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
fn time_is_read_in_unix_seconds_and_an_invalid_one_ignored() {
    assert_eq!(
        parse(b"time;1700000000", false),
        Some(Signal::Time {
            time: UNIX_EPOCH + Duration::from_secs(1_700_000_000)
        })
    );
    for invalid in [
        "time",
        "time;",
        "time;-1",
        "time;1.5",
        "time;x",
        // Past what a clock holds.
        "time;18446744073709551615",
    ] {
        assert_eq!(parse(invalid.as_bytes(), false), None, "{invalid}");
    }
    assert_eq!(parse(b"time;1", true), None);
}

#[test]
fn finds_the_standard_marks_with_either_terminator() {
    assert_eq!(
        events(&[b"\x1b]133;C\x07a\x1b]133;D;2\x1b\\b\x1b]133;D\x07"]),
        [
            Seen::Mark(Mark::CommandStart),
            Seen::Mark(Mark::CommandEnd { status: Some(2) }),
            Seen::Mark(Mark::CommandEnd { status: None }),
        ]
    );
}

#[test]
fn reads_a_mark_with_extra_fields_split_across_reads() {
    assert_eq!(
        events(&[
            b"\x1b]133;C;cmdline_url=l",
            b"s\x07\x1b]13",
            b"3;D;0;aid=7\x07"
        ]),
        [
            Seen::Mark(Mark::CommandStart),
            Seen::Mark(Mark::CommandEnd { status: Some(0) }),
        ]
    );
    assert_eq!(
        events(&[b"\x1b]133;D;aid=7\x07"]),
        [Seen::Mark(Mark::CommandEnd { status: None })]
    );
}

#[test]
fn a_mark_longer_than_an_ordinary_sequence_is_still_found() {
    let long = format!("\x1b]133;C;{}\x07", "x".repeat(3 * MAX_OSC_LEN));
    assert_eq!(events(&[long.as_bytes()]), [Seen::Mark(Mark::CommandStart)]);
}

#[test]
fn ignores_the_prompt_marks_and_other_sequences() {
    assert_eq!(
        events(&[b"\x1b]133;A\x07\x1b]133;B\x07\x1b]633;C\x07\x1b]1337;C\x07\x1b]133;CD\x07"]),
        []
    );
}

#[test]
fn a_scanner_without_token_finds_the_marks() {
    let mut scanner = Scanner::new("");
    assert!(
        scanner
            .split(b"\x1b]133;C\x07")
            .any(|chunk| chunk == Chunk::Mark(Mark::CommandStart))
    );
}

#[test]
fn a_directory_mark_gives_its_host_and_decoded_path() {
    assert_eq!(
        events(&[b"\x1b]7;file://box/a%20b/%C3%A9\x07\x1b]7;FILE:///tmp\x1b\\"]),
        [
            Seen::Mark(Mark::Directory {
                host: "box".into(),
                path: "/a b/\u{e9}".into(),
            }),
            Seen::Mark(Mark::Directory {
                host: String::new(),
                path: "/tmp".into(),
            }),
        ]
    );
}

#[test]
fn other_directory_sequences_are_ignored() {
    assert_eq!(
        events(&[
            b"\x1b]7;\x07\x1b]7;/tmp\x07\x1b]7;file://box\x07\x1b]7;http://box/tmp\x07",
            b"\x1b]7;file://box/a%00b\x07\x1b]7;file://box/a%1Bb\x07\x1b]7;file://box/a%0Ab\x07",
        ]),
        []
    );
}
