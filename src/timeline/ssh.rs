//! Remote sessions opened through `ssh`: the levels of the timeline, and the signals
//! that drive them.
//!
//! The `ssh` wrapper and the script it runs on the remote host send, with the session
//! token ([`crate::timeline::signals`]):
//!
//! ```text
//! ESC ] 6973 ; <token> ; ssh-mode ; <id> ; <user@host, base64> ST
//! ESC ] 6973 ; <token> ; enter ; <id> ; <user@host, base64> ; <home, base64> ST
//! ESC ] 6973 ; <token> ; leave ; <id> ; <ssh exit status> ST
//! ESC ] 6973 ; <token> ; cwd ; <directory, base64> ST
//! ESC ] 6973 ; <token> ; unsupported ; <user@host, base64> ; <reason, base64> ST
//! ```
//!
//! `id` is a number the wrapper draws for each connection: it pairs `enter` and
//! `leave`, so a connection that never opened a level cannot close the one below it.

use std::time::Instant;

use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;

use crate::timeline::signals::{Signal, decode_base64};
use crate::timeline::{Phase, Status, Timeline, detach};

/// Longest directory carried by a `cwd` signal, in bytes (`PATH_MAX` on Linux); a
/// longer one is ignored.
pub(super) const MAX_DIRECTORY_LEN: usize = 4096;

/// A remote shell the pane is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// The number of the connection, from its `enter` signal.
    pub id: u64,
    /// `user@host`.
    pub host: Arc<str>,
    /// The home directory on the host.
    pub home: String,
    /// The current directory on the host, from the last `cwd` signal; empty before it.
    pub cwd: String,
}

/// Something the UI thread has to act on, queued like
/// [`PaneNotice`](crate::timeline::PaneNotice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshEvent {
    /// The wrapper asks which integration mode applies to `host`, and waits for the
    /// answer on its terminal.
    ModeRequest { id: u64, host: String },
    /// No command blocks on `host`.
    Unsupported { host: String, reason: String },
}

/// Parses the signal `kind` with the fields `value`; `None` for an unknown kind or
/// invalid fields.
pub(super) fn parse(kind: &[u8], value: &[u8]) -> Option<Signal> {
    let mut fields = value.split(|&byte| byte == b';');
    // A missing field drops the signal, except the status of `leave`.
    let mut field = || fields.next();
    match kind {
        b"ssh-mode" => Some(Signal::SshMode {
            id: number(field()?)?,
            host: host(field()?)?,
        }),
        b"enter" => Some(Signal::Enter {
            id: number(field()?)?,
            host: host(field()?)?,
            home: text(field()?)?,
        }),
        b"leave" => Some(Signal::Leave {
            id: number(field()?)?,
            status: field().and_then(number),
        }),
        b"cwd" => Some(Signal::Cwd {
            path: text(field()?)
                .filter(|path| !path.is_empty() && path.len() <= MAX_DIRECTORY_LEN)?,
        }),
        b"unsupported" => Some(Signal::Unsupported {
            host: host(field()?)?,
            reason: text(field()?)?,
        }),
        _ => None,
    }
}

fn number<T: std::str::FromStr>(field: &[u8]) -> Option<T> {
    std::str::from_utf8(field).ok()?.parse().ok()
}

fn text(field: &[u8]) -> Option<String> {
    decode_base64(field).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// A `user@host` field: never empty, and drawn as it is, so without control characters.
fn host(field: &[u8]) -> Option<String> {
    let mut host = text(field)?;
    host.retain(|c| !c.is_control());
    (!host.is_empty()).then_some(host)
}

impl Timeline {
    /// The remote shell the pane is in, the innermost one of nested connections.
    pub fn remote(&self) -> Option<&Level> {
        self.levels.last()
    }

    /// Takes the events queued since the last call, oldest first.
    pub fn take_ssh_events(&mut self) -> Vec<SshEvent> {
        std::mem::take(&mut self.ssh_events)
    }

    /// The remote shell is ready: the running `ssh` command ends here, and the next
    /// blocks belong to the host. Ignored at the prompt.
    pub(super) fn enter<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        level: Level,
        offset: u64,
    ) {
        if self.current.phase != Phase::Running {
            return;
        }
        self.levels.push(level);
        self.progress = None;
        let output = detach(term, self.scrollback);
        self.finish(term, output, Status::Success, offset);
        self.evict();
    }

    /// The connection `id` ended with `status`: its level closes, with the levels
    /// opened inside it, whose own `leave` is lost when the outer connection drops.
    /// Ignored for a connection that opened no level.
    pub(super) fn leave<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        id: u64,
        status: Option<i32>,
        offset: u64,
        now: Instant,
    ) {
        let Some(depth) = self.levels.iter().rposition(|level| level.id == id) else {
            return;
        };
        self.levels.truncate(depth);
        self.progress = None;
        if self.current.phase == Phase::Running {
            // The remote shell exited without its `end`: only Graphene timed it.
            self.current.duration = self.current.duration.or_else(|| self.current.measured(now));
            let output = detach(term, self.scrollback);
            self.finish(term, output, Status::from_signal(status), offset);
            self.evict();
        } else {
            self.finish_prompt(term, Status::Empty, offset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::signals::{Chunk, Scanner};
    use crate::timeline::testing::{
        Session, TOKEN, base64, end, enter, leave, prompt, signal, start,
    };

    /// The signals a scanner finds in `bytes`.
    fn signals(bytes: &str) -> Vec<Signal> {
        Scanner::new(TOKEN)
            .split(bytes.as_bytes())
            .filter_map(|chunk| match chunk {
                Chunk::Signal(signal) => Some(signal),
                _ => None,
            })
            .collect()
    }

    fn b64(text: &str) -> String {
        base64(text.as_bytes())
    }

    /// A session where `ssh prod` runs.
    fn connecting() -> Session {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ ssh prod\r\n{}", prompt(), start("ssh prod")));
        session
    }

    /// A session at the prompt of `me@prod`, opened by the connection 1.
    fn connected() -> Session {
        let mut session = connecting();
        session.feed(&format!("Welcome\r\n{}{}$ ", enter(1, "me@prod"), prompt()));
        session
    }

    fn hosts(session: &Session) -> Vec<Option<&str>> {
        session
            .timeline
            .blocks()
            .iter()
            .map(|block| block.host.as_deref())
            .collect()
    }

    fn remote_host(session: &Session) -> Option<&str> {
        session.timeline.remote().map(|level| &*level.host)
    }

    #[test]
    fn remote_signals_are_parsed() {
        let host = b64("me@prod");
        let stream = [
            signal(&format!("ssh-mode;7;{host}")),
            signal(&format!("enter;7;{host};{}", b64("/home/me"))),
            signal("leave;7;255"),
            signal("leave;7"),
            signal(&format!("cwd;{}", b64("/var/log"))),
            signal(&format!("unsupported;{host};{}", b64("shell sh"))),
        ]
        .concat();
        assert_eq!(
            signals(&stream),
            [
                Signal::SshMode {
                    id: 7,
                    host: "me@prod".to_owned()
                },
                Signal::Enter {
                    id: 7,
                    host: "me@prod".to_owned(),
                    home: "/home/me".to_owned()
                },
                Signal::Leave {
                    id: 7,
                    status: Some(255)
                },
                Signal::Leave {
                    id: 7,
                    status: None
                },
                Signal::Cwd {
                    path: "/var/log".to_owned()
                },
                Signal::Unsupported {
                    host: "me@prod".to_owned(),
                    reason: "shell sh".to_owned()
                },
            ]
        );
    }

    #[test]
    fn invalid_remote_signals_are_dropped() {
        let host = b64("me@prod");
        for fields in [
            "ssh-mode;7;!!".to_owned(),
            "ssh-mode;7".to_owned(),
            format!("ssh-mode;x;{host}"),
            format!("enter;7;{host};!!"),
            format!("enter;7;{host}"),
            "leave;x;0".to_owned(),
            "cwd;".to_owned(),
            "cwd;!!".to_owned(),
            format!("unsupported;{host}"),
            format!("enter;7;{};{host}", b64("\x1b")),
        ] {
            assert_eq!(signals(&signal(&fields)), [], "{fields}");
        }
        let other = "f".repeat(32);
        let foreign = format!("\x1b]6973;{other};ssh-mode;7;{host}\x07");
        assert_eq!(signals(&foreign), []);
    }

    #[test]
    fn enter_ends_the_ssh_command_without_a_notice() {
        let session = connected();
        let block = &session.timeline.blocks()[0];
        assert_eq!(block.command, "ssh prod");
        assert_eq!(block.status, Status::Success);
        assert_eq!(block.host, None);
        assert_eq!(remote_host(&session), Some("me@prod"));
        assert_eq!(session.timeline.current().host.as_deref(), Some("me@prod"));
        assert!(session.timeline.current().editing);
        let mut session = session;
        assert!(session.timeline.take_notices().is_empty());
    }

    #[test]
    fn enter_at_the_prompt_is_ignored() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ {}", prompt(), enter(1, "me@prod")));
        assert_eq!(remote_host(&session), None);
        assert!(session.timeline.blocks().is_empty());
    }

    #[test]
    fn remote_blocks_carry_the_host_until_the_remote_exit() {
        let mut session = connected();
        session.command("ls", &["a"], 0);
        session.feed(&format!("{}$ exit\r\n{}", prompt(), start("exit")));
        session.feed(&format!("logout\r\n{}", leave(1, 3)));
        // The local end of `ssh`, then the local prompt.
        session.feed(&format!("{}{}$ ", end(3), prompt()));
        session.command("pwd", &[], 0);
        assert_eq!(
            hosts(&session),
            [None, Some("me@prod"), Some("me@prod"), None]
        );
        let exit = &session.timeline.blocks()[2];
        assert_eq!(exit.command, "exit");
        assert_eq!(exit.status, Status::Failure(3));
        assert_eq!(remote_host(&session), None);
    }

    #[test]
    fn only_a_command_ended_by_the_connection_is_timed() {
        let mut session = connected();
        // The `ssh` command goes on: not a duration to show.
        assert_eq!(session.timeline.blocks()[0].duration, None);
        session.feed(&format!("$ sleep\r\n{}", start("sleep")));
        session.now += std::time::Duration::from_secs(4);
        session.feed(&leave(1, 255));
        assert_eq!(
            session.timeline.blocks()[1].duration,
            Some(std::time::Duration::from_secs(4))
        );
    }

    #[test]
    fn leave_at_the_prompt_ends_the_block_as_empty() {
        let mut session = connected();
        session.feed(&format!("\r\nConnection closed\r\n{}", leave(1, 255)));
        let block = &session.timeline.blocks()[1];
        assert_eq!(block.status, Status::Empty);
        assert_eq!(block.host.as_deref(), Some("me@prod"));
        assert_eq!(remote_host(&session), None);
        assert_eq!(session.timeline.current().host, None);
        assert!(!session.timeline.current().editing);
    }

    #[test]
    fn leave_of_a_connection_without_a_level_is_ignored() {
        let mut session = connected();
        session.feed(&leave(2, 0));
        assert_eq!(session.timeline.blocks().len(), 1);
        assert_eq!(remote_host(&session), Some("me@prod"));
    }

    #[test]
    fn nested_levels_close_one_at_a_time() {
        let mut session = connected();
        session.feed(&format!("ssh db\r\n{}", start("ssh db")));
        session.feed(&format!("{}{}$ ", enter(2, "root@db"), prompt()));
        assert_eq!(remote_host(&session), Some("root@db"));
        session.feed(&leave(2, 0));
        assert_eq!(remote_host(&session), Some("me@prod"));
        session.feed(&leave(1, 0));
        assert_eq!(remote_host(&session), None);
        assert_eq!(
            hosts(&session),
            [None, Some("me@prod"), Some("root@db"), Some("me@prod")]
        );
    }

    #[test]
    fn leave_of_an_outer_connection_closes_the_levels_inside_it() {
        let mut session = connected();
        session.feed(&format!("ssh db\r\n{}", start("ssh db")));
        session.feed(&format!("{}{}$ ", enter(2, "root@db"), prompt()));
        session.feed(&leave(1, 255));
        assert_eq!(remote_host(&session), None);
        assert_eq!(session.timeline.current().host, None);
    }

    #[test]
    fn cwd_follows_the_innermost_level() {
        let mut session = Session::new(100);
        let cwd = |path: &str| signal(&format!("cwd;{}", b64(path)));
        session.feed(&cwd("/tmp"));
        assert!(session.timeline.remote().is_none());
        session.feed(&format!("$ ssh prod\r\n{}", start("ssh prod")));
        session.feed(&enter(1, "me@prod"));
        assert_eq!(session.timeline.remote().unwrap().cwd, "");
        assert_eq!(session.timeline.remote().unwrap().home, "/home/me");
        session.feed(&cwd("/var/log"));
        assert_eq!(session.timeline.remote().unwrap().cwd, "/var/log");
    }

    #[test]
    fn ssh_events_are_queued_until_taken() {
        let mut session = connecting();
        let host = b64("me@prod");
        session.feed(&signal(&format!("ssh-mode;7;{host}")));
        session.feed(&signal(&format!("unsupported;{host};{}", b64("shell sh"))));
        assert_eq!(
            session.timeline.take_ssh_events(),
            [
                SshEvent::ModeRequest {
                    id: 7,
                    host: "me@prod".to_owned()
                },
                SshEvent::Unsupported {
                    host: "me@prod".to_owned(),
                    reason: "shell sh".to_owned()
                },
            ]
        );
        assert!(session.timeline.take_ssh_events().is_empty());
        assert_eq!(session.timeline.current().phase, Phase::Running);
    }
}
