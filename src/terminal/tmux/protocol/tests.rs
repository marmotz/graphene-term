use super::*;

fn parse(bytes: &[u8]) -> Vec<Message> {
    Parser::default().feed(bytes)
}

/// The only notification of `line`.
fn one(line: &str) -> Notification {
    let mut messages = parse(format!("{line}\r\n").as_bytes());
    match (messages.pop(), messages.is_empty()) {
        (Some(Message::Notification(notification)), true) => notification,
        other => panic!("{line}: {other:?}"),
    }
}

fn lines(lines: &[&str]) -> Vec<Vec<u8>> {
    lines.iter().map(|line| line.as_bytes().to_vec()).collect()
}

#[test]
fn a_renamed_session_is_told_without_its_name() {
    assert_eq!(
        one("%session-renamed $1 new name"),
        Notification::SessionRenamed
    );
}

#[test]
fn reads_the_output_of_a_pane() {
    assert_eq!(
        one(r"%output %12 a b\033[1m\134\015\012é"),
        Notification::Output {
            pane: 12,
            data: "a b\x1b[1m\\\r\né".as_bytes().to_vec(),
        }
    );
    assert_eq!(
        one("%output %1  "),
        Notification::Output {
            pane: 1,
            data: b" ".to_vec(),
        }
    );
}

#[test]
fn reads_the_extended_output_with_future_arguments() {
    let expected = Notification::ExtendedOutput {
        pane: 3,
        age: 250,
        data: b"a : b\n".to_vec(),
    };
    assert_eq!(one(r"%extended-output %3 250 : a : b\012"), expected);
    assert_eq!(one(r"%extended-output %3 250 new x : a : b\012"), expected);
}

#[test]
fn reads_a_layout_change() {
    assert_eq!(
        one("%layout-change @1 b25d,80x24,0,0,0 b25d,80x24,0,0,0 *Z"),
        Notification::LayoutChange {
            window: 1,
            layout: "b25d,80x24,0,0,0".to_owned(),
            visible: "b25d,80x24,0,0,0".to_owned(),
            flags: "*Z".to_owned(),
        }
    );
    assert!(matches!(
        one("%layout-change @1 a b "),
        Notification::LayoutChange { flags, .. } if flags.is_empty()
    ));
}

#[test]
fn reads_the_window_and_session_notifications() {
    assert_eq!(one("%window-add @4"), Notification::WindowAdd(4));
    assert_eq!(one("%window-close @4"), Notification::WindowClose(4));
    assert_eq!(
        one("%unlinked-window-close @4"),
        Notification::UnlinkedWindowClose(4)
    );
    assert_eq!(
        one("%window-renamed @4 my shell"),
        Notification::WindowRenamed {
            window: 4,
            name: "my shell".to_owned(),
        }
    );
    assert_eq!(
        one("%window-pane-changed @4 %7"),
        Notification::WindowPaneChanged { window: 4, pane: 7 }
    );
    assert_eq!(
        one("%session-changed $2 my work"),
        Notification::SessionChanged {
            session: 2,
            name: "my work".to_owned(),
        }
    );
    assert_eq!(one("%pause %7"), Notification::Pause(7));
}

#[test]
fn reads_the_changes_of_a_subscription() {
    let change = |window, pane, value: &str| Notification::SubscriptionChanged {
        name: "path".to_owned(),
        session: 1,
        window,
        pane,
        value: value.to_owned(),
    };
    assert_eq!(
        one("%subscription-changed path $1 @2 0 %3 : /a : b"),
        change(Some(2), Some(3), "/a : b")
    );
    assert_eq!(
        one("%subscription-changed path $1 @2 0 - : x"),
        change(Some(2), None, "x")
    );
    assert_eq!(
        one("%subscription-changed path $1 - - - : "),
        change(None, None, "")
    );
}

#[test]
fn reads_the_exit_and_its_reason() {
    assert_eq!(one("%exit"), Notification::Exit(None));
    assert_eq!(
        one("%exit server exited"),
        Notification::Exit(Some("server exited".to_owned()))
    );
}

#[test]
fn keeps_the_other_lines_unchanged() {
    for line in [
        "%sessions-changed",
        "%message hello",
        "%window-add 4",
        "%output",
        "%extended-output %1 : x",
        "%window-pane-changed @1",
        "noise",
        "",
    ] {
        assert_eq!(one(line), Notification::Unknown(line.to_owned()));
    }
}

#[test]
fn reads_the_replies() {
    let messages = parse(
        b"%begin 1700 1 0\r\n%end 1700 1 0\r\n\
              %begin 1700 2 1\r\nfirst\r\n\r\n%end 1700 2 1\r\n\
              %begin 1701 3 1\r\nunknown command: x\r\n%error 1701 3 1\r\n",
    );
    let reply = |requested, result| Message::Reply(Reply { requested, result });
    assert_eq!(
        messages,
        [
            reply(false, Ok(vec![])),
            reply(true, Ok(lines(&["first", ""]))),
            reply(true, Err(lines(&["unknown command: x"]))),
        ]
    );
}

#[test]
fn a_reply_can_hold_lines_that_look_like_the_protocol() {
    let body = [
        "%end 1700 1 1",
        "%output %1 x",
        "%begin 1 1 1",
        r"\033",
        "%exit",
    ];
    let block = format!(
        "%begin 1700 2 1\r\n{}\r\n%end 1700 2 1\r\n",
        body.join("\r\n")
    );
    assert_eq!(
        parse(block.as_bytes()),
        [Message::Reply(Reply {
            requested: true,
            result: Ok(lines(&body)),
        })]
    );
}

#[test]
fn a_line_cut_between_two_reads_is_kept() {
    let bytes = b"%output %1 a\\033b\r\n%begin 1 2 1\r\nx\r\n%end 1 2 1\r\n%window-add @3\n";
    let expected = parse(bytes);
    assert_eq!(expected.len(), 3);
    for at in 0..=bytes.len() {
        let mut parser = Parser::default();
        let mut messages = parser.feed(&bytes[..at]);
        messages.extend(parser.feed(&bytes[at..]));
        assert_eq!(messages, expected, "split at {at}");
    }
    let mut parser = Parser::default();
    let messages: Vec<Message> = bytes.chunks(1).flat_map(|b| parser.feed(b)).collect();
    assert_eq!(messages, expected);
}

#[test]
fn unescapes_only_the_octal_escapes() {
    assert_eq!(unescape(br"\000\177\377"), [0, 0x7f, 0xff]);
    assert_eq!(unescape(br"\400\08\1\"), br"\400\08\1\");
    assert_eq!(unescape(br"\134033"), br"\033");
}

#[test]
fn the_message_in_progress_is_counted_wherever_a_read_stops() {
    let lines: [&[u8]; 3] = [
        b"%window-add @1\r\n",
        b"%begin 1 1 1\r\na\r\n\r\n%end 1 1 1\r\n",
        b"%output %1 x\r\n",
    ];
    let stream = lines.concat();
    for at in 0..=stream.len() {
        let mut parser = Parser::default();
        parser.feed(&stream[..at]);
        let mut start = 0;
        for line in lines {
            if start + line.len() > at {
                break;
            }
            start += line.len();
        }
        assert_eq!(parser.unfinished(), at - start, "cut at {at}");
    }
}
