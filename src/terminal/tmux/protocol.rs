//! Lines of the tmux control mode protocol (pure): notifications, and the replies to the
//! commands, written between `%begin` and `%end` or `%error`.

/// One message of tmux, in stream order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Notification(Notification),
    Reply(Reply),
}

/// Something that happened in tmux. The identifiers are those of tmux without their
/// prefix: `%1` for a pane, `@1` for a window, `$1` for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notification {
    Output {
        pane: u32,
        data: Vec<u8>,
    },
    /// Replaces [`Notification::Output`] once `pause-after` is set.
    ExtendedOutput {
        pane: u32,
        /// How long tmux kept the output before sending it, in milliseconds.
        age: u64,
        data: Vec<u8>,
    },
    LayoutChange {
        window: u32,
        /// Every pane of the window, read by [`super::layout::parse`].
        layout: String,
        /// What is shown: differs from `layout` when a pane is zoomed.
        visible: String,
        /// Flags of the window (`*`, `Z`...), possibly empty.
        flags: String,
    },
    WindowAdd(u32),
    WindowClose(u32),
    /// A window that is not in the attached session was closed.
    UnlinkedWindowClose(u32),
    WindowRenamed {
        window: u32,
        name: String,
    },
    WindowPaneChanged {
        window: u32,
        pane: u32,
    },
    SessionChanged {
        session: u32,
        name: String,
    },
    /// A session was renamed. Older versions do not tell which one.
    SessionRenamed,
    SubscriptionChanged {
        name: String,
        session: u32,
        /// `None` for a subscription on the session.
        window: Option<u32>,
        /// `None` for a subscription on the session or on a window.
        pane: Option<u32>,
        value: String,
    },
    /// tmux stopped sending the output of the pane, which was read too slowly.
    Pause(u32),
    /// The client leaves, with the reason if tmux gives one.
    Exit(Option<String>),
    /// Any other line, unchanged.
    Unknown(String),
}

/// Block written by tmux for one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Whether the command was sent by this client. tmux also writes a block for the
    /// command it was started with (`new-session`, `attach-session`).
    pub requested: bool,
    /// The lines written by the command, or its error.
    pub result: Result<Vec<Vec<u8>>, Vec<Vec<u8>>>,
}

/// The block being read.
#[derive(Debug)]
struct Block {
    /// Arguments of `%begin`, repeated by its `%end` or `%error`. They tell the end of the
    /// block from a line of the reply that looks like it.
    id: Vec<u8>,
    lines: Vec<Vec<u8>>,
}

/// Cuts the protocol into messages. The state survives across reads.
#[derive(Debug, Default)]
pub struct Parser {
    /// Line not finished at the end of the last read.
    partial: Vec<u8>,
    block: Option<Block>,
    /// Bytes read since the end of the last message.
    unfinished: usize,
}

impl Parser {
    /// Bytes at the end of those read that make no whole message yet: a line without its end,
    /// or a reply, from its `%begin`.
    pub fn unfinished(&self) -> usize {
        self.unfinished
    }

    /// Messages finished by `bytes`. An incomplete line is kept for the next call.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Message> {
        let mut out = Vec::new();
        for piece in bytes.split_inclusive(|&b| b == b'\n') {
            self.unfinished += piece.len();
            let Some(end) = piece.strip_suffix(b"\n") else {
                self.partial.extend_from_slice(piece);
                break;
            };
            if self.partial.is_empty() {
                out.extend(self.line(end));
            } else {
                let mut line = std::mem::take(&mut self.partial);
                line.extend_from_slice(end);
                out.extend(self.line(&line));
            }
            if self.block.is_none() {
                self.unfinished = 0;
            }
        }
        out
    }

    fn line(&mut self, line: &[u8]) -> Option<Message> {
        // The terminal of the tmux client turns `\n` into `\r\n`.
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let Some(block) = &mut self.block else {
            if let Some(id) = line.strip_prefix(b"%begin ") {
                self.block = Some(Block {
                    id: id.to_vec(),
                    lines: Vec::new(),
                });
                return None;
            }
            return Some(Message::Notification(notification(line)));
        };
        let ends = |guard: &[u8]| line.strip_prefix(guard) == Some(&block.id[..]);
        let failed = ends(b"%error ");
        if !failed && !ends(b"%end ") {
            block.lines.push(line.to_vec());
            return None;
        }
        let Block { id, lines } = self.block.take()?;
        Some(Message::Reply(Reply {
            requested: requested(&id),
            result: if failed { Err(lines) } else { Ok(lines) },
        }))
    }
}

/// Reads the flags of a `%begin`, after its time and its number: 1 when the command comes
/// from the input of the client.
fn requested(id: &[u8]) -> bool {
    std::str::from_utf8(id)
        .ok()
        .and_then(|id| id.split(' ').nth(2)?.parse::<u32>().ok())
        .is_some_and(|flags| flags & 1 != 0)
}

fn notification(line: &[u8]) -> Notification {
    known(line).unwrap_or_else(|| Notification::Unknown(text(line)))
}

/// `None` when the notification is not one of those used here, or is malformed.
fn known(line: &[u8]) -> Option<Notification> {
    let (name, rest) = word(line);
    Some(match name {
        b"%output" => {
            let (pane, value) = word(rest);
            Notification::Output {
                pane: id(pane, '%')?,
                data: unescape(value),
            }
        }
        b"%extended-output" => {
            let (arguments, value) = cut_value(rest)?;
            let mut arguments = arguments.split(' ');
            Notification::ExtendedOutput {
                pane: id(arguments.next()?.as_bytes(), '%')?,
                age: arguments.next()?.parse().ok()?,
                data: unescape(value),
            }
        }
        b"%layout-change" => {
            let (window, rest) = word(rest);
            let (layout, rest) = word(rest);
            let (visible, flags) = word(rest);
            Notification::LayoutChange {
                window: id(window, '@')?,
                layout: text(layout),
                visible: text(visible),
                flags: text(flags),
            }
        }
        b"%window-add" => Notification::WindowAdd(id(rest, '@')?),
        b"%window-close" => Notification::WindowClose(id(rest, '@')?),
        b"%unlinked-window-close" => Notification::UnlinkedWindowClose(id(rest, '@')?),
        b"%window-renamed" => {
            let (window, name) = word(rest);
            Notification::WindowRenamed {
                window: id(window, '@')?,
                name: text(name),
            }
        }
        b"%window-pane-changed" => {
            let (window, pane) = word(rest);
            Notification::WindowPaneChanged {
                window: id(window, '@')?,
                pane: id(pane, '%')?,
            }
        }
        b"%session-changed" => {
            let (session, name) = word(rest);
            Notification::SessionChanged {
                session: id(session, '$')?,
                name: text(name),
            }
        }
        b"%session-renamed" => Notification::SessionRenamed,
        b"%subscription-changed" => {
            let (arguments, value) = cut_value(rest)?;
            // The names given to the subscriptions hold no space.
            let mut arguments = arguments.split(' ');
            let name = arguments.next()?.to_owned();
            let session = id(arguments.next()?.as_bytes(), '$')?;
            let window = optional_id(arguments.next()?, '@')?;
            let _index = arguments.next()?;
            let pane = optional_id(arguments.next()?, '%')?;
            Notification::SubscriptionChanged {
                name,
                session,
                window,
                pane,
                value: text(value),
            }
        }
        b"%pause" => Notification::Pause(id(rest, '%')?),
        b"%exit" => Notification::Exit((!rest.is_empty()).then(|| text(rest))),
        _ => return None,
    })
}

/// Cuts `bytes` at its first space.
fn word(bytes: &[u8]) -> (&[u8], &[u8]) {
    match bytes.iter().position(|&b| b == b' ') {
        Some(at) => (&bytes[..at], &bytes[at + 1..]),
        None => (bytes, &[]),
    }
}

/// Cuts `arguments : value`. tmux may add arguments before the colon.
fn cut_value(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let at = bytes.windows(3).position(|window| window == b" : ")?;
    let arguments = std::str::from_utf8(&bytes[..at]).ok()?;
    Some((arguments, &bytes[at + 3..]))
}

fn id(bytes: &[u8], prefix: char) -> Option<u32> {
    std::str::from_utf8(bytes)
        .ok()?
        .strip_prefix(prefix)?
        .parse()
        .ok()
}

/// An identifier, or `-` when it does not apply. `None` when it is neither.
fn optional_id(argument: &str, prefix: char) -> Option<Option<u32>> {
    if argument == "-" {
        Some(None)
    } else {
        id(argument.as_bytes(), prefix).map(Some)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Decodes `\ooo`. tmux writes the bytes under 32 and the backslash that way, and the
/// others raw. A backslash that starts no valid escape is kept.
fn unescape(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.iter().position(|&b| b == b'\\') {
        out.extend_from_slice(&rest[..at]);
        rest = &rest[at..];
        let (byte, used) = match rest {
            [_, a @ b'0'..=b'3', b @ b'0'..=b'7', c @ b'0'..=b'7', ..] => {
                (((a - b'0') << 6) | ((b - b'0') << 3) | (c - b'0'), 4)
            }
            _ => (b'\\', 1),
        };
        out.push(byte);
        rest = &rest[used..];
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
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
}
