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
mod tests;
