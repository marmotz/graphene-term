//! The connection of `graphene ctl` to the multiplexing server: one request, one
//! answer.

use std::fmt;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use super::{Action, ControlError, Reply, Request, Target};
use crate::mux::client::{ConnectError, Launcher, open_running, receive, send, unexpected};
use crate::mux::protocol::{CONTROL_HANDOFF_FORMAT, ClientMessage, ServerMessage};

/// How long the answer may take: longer than the server waits for the windows, first to
/// describe themselves, then to do the action.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

/// Why `graphene ctl` failed.
#[derive(Debug)]
pub enum Failure {
    /// No server runs, or none can be reached.
    NoServer(String),
    /// The server does not know the remote control, and cannot be updated in place.
    TooOld(String),
    /// The server is newer than this command, or did not answer as expected.
    Server(ConnectError),
    /// The server refused the action.
    Refused(ControlError),
    /// The text to send cannot be read from the standard input.
    Input(String),
}

impl Failure {
    /// The exit code of the command, documented in its help.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::NoServer(_) => 3,
            Self::Refused(ControlError::Disabled) => 4,
            Self::TooOld(_) | Self::Server(_) | Self::Refused(_) | Self::Input(_) => 1,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoServer(reason) | Self::Input(reason) => f.write_str(reason),
            Self::TooOld(version) => write!(
                f,
                "the running server ({version}) is too old for remote control; \
                 run 'graphene --restart' to update it"
            ),
            Self::Server(error) => write!(f, "{error}"),
            Self::Refused(error) => write!(f, "{error}"),
        }
    }
}

/// The longest text read from the standard input, in bytes.
const MAX_INPUT: u64 = 1024 * 1024;

/// The text `input` holds, for [`Action::SendText`].
pub fn read_text(input: impl Read) -> Result<String, Failure> {
    let mut text = String::new();
    input
        .take(MAX_INPUT + 1)
        .read_to_string(&mut text)
        .map_err(|error| Failure::Input(format!("cannot read the standard input: {error}")))?;
    if text.len() as u64 > MAX_INPUT {
        return Err(Failure::Input("the text to send exceeds 1 MiB".into()));
    }
    Ok(text)
}

/// Asks the server of the runtime folder `dir` for `action` on `target`. A server of an
/// older version is first handed over to the installed binary; none is ever started.
pub fn request(dir: &Path, action: Action, target: Target) -> Result<Reply, Failure> {
    let exe = || Launcher::current().map(|launcher| launcher.program);
    let opened = open_running(dir, exe).map_err(|error| match error {
        ConnectError::Unreachable(_) | ConnectError::NoRuntimeDir(_) => {
            Failure::NoServer(error.to_string())
        }
        error => Failure::Server(error),
    })?;
    let Some((mut stream, hello)) = opened else {
        return Err(Failure::NoServer("no Graphene server is running".into()));
    };
    if hello.handoff_format < CONTROL_HANDOFF_FORMAT {
        return Err(Failure::TooOld(hello.version));
    }
    stream
        .set_read_timeout(Some(ANSWER_TIMEOUT))
        .map_err(|error| Failure::Server(ConnectError::Unreachable(error)))?;
    let request = Request {
        request: 1,
        action,
        target,
    };
    send(&mut stream, &ClientMessage::Control(request)).map_err(Failure::Server)?;
    match receive(&mut stream).map_err(Failure::Server)? {
        ServerMessage::ControlReply { result, .. } => result.map_err(Failure::Refused),
        other => Err(Failure::Server(unexpected(&other))),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;

    use super::*;
    use crate::mux::protocol::{Hello, read_frame, write_frame};
    use crate::mux::server::socket_path;

    /// A runtime folder removed at the end of the test.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gctl-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Asks for the list to a server that greets as `version` with `handoff_format`,
    /// then answers the request with `result`.
    fn list_from(
        name: &str,
        version: &str,
        handoff_format: u32,
        result: Result<Reply, ControlError>,
    ) -> Result<Reply, Failure> {
        let dir = Dir::new(name);
        let listener = UnixListener::bind(socket_path(&dir.0)).unwrap();
        let hello = ServerMessage::Hello(Hello {
            version: version.to_owned(),
            handoff_format,
        });
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            write_frame(&mut stream, &hello.to_frame()).unwrap();
            while let Ok(Some(frame)) = read_frame(&mut stream) {
                if let Ok(ClientMessage::Control(Request { request, .. })) =
                    ClientMessage::from_frame(&frame)
                {
                    let result = result.clone();
                    let reply = ServerMessage::ControlReply { request, result };
                    write_frame(&mut stream, &reply.to_frame()).unwrap();
                }
            }
        });
        let answer = request(&dir.0, Action::List, Target::default());
        server.join().unwrap();
        answer
    }

    #[test]
    fn the_answer_of_the_server_is_returned() {
        let reply = Reply::Windows(Default::default());
        let answer = list_from(
            "ok",
            crate::VERSION,
            CONTROL_HANDOFF_FORMAT,
            Ok(reply.clone()),
        );
        assert_eq!(answer.unwrap(), reply);
    }

    #[test]
    fn the_text_to_send_is_utf8_of_a_bounded_length() {
        assert_eq!(read_text("é\n".as_bytes()).unwrap(), "é\n");
        let limit = "a".repeat(MAX_INPUT as usize);
        assert_eq!(read_text(limit.as_bytes()).unwrap(), limit);
        let long = read_text(format!("{limit}a").as_bytes()).unwrap_err();
        assert_eq!(long.exit_code(), 1);
        assert!(long.to_string().contains("1 MiB"));
        assert!(read_text(&b"\xff"[..]).is_err());
    }

    #[test]
    fn each_failure_has_its_exit_code() {
        let dir = Dir::new("none");
        let none = request(&dir.0, Action::List, Target::default()).unwrap_err();
        assert_eq!(none.exit_code(), 3, "{none}");
        // No server was started.
        assert!(!socket_path(&dir.0).exists());

        let refused = |name, error| {
            list_from(name, crate::VERSION, CONTROL_HANDOFF_FORMAT, Err(error))
                .unwrap_err()
                .exit_code()
        };
        assert_eq!(refused("disabled", ControlError::Disabled), 4);
        assert_eq!(refused("missing", ControlError::NotFound), 1);
    }

    #[test]
    fn a_server_that_cannot_be_controlled_is_told() {
        let old = list_from("old", crate::VERSION, 2, Err(ControlError::Disabled)).unwrap_err();
        assert!(matches!(old, Failure::TooOld(_)), "{old}");
        assert_eq!(old.exit_code(), 1);
        let newer = list_from("new", "999.0.0", 9, Err(ControlError::Disabled)).unwrap_err();
        assert!(
            matches!(newer, Failure::Server(ConnectError::Newer(_))),
            "{newer}"
        );
        assert_eq!(newer.exit_code(), 1);
    }

    #[test]
    fn an_older_server_is_handed_over_to_the_installed_binary_first() {
        let dir = Dir::new("upgrade");
        let listener = UnixListener::bind(socket_path(&dir.0)).unwrap();
        let hello = |version: &str, handoff_format| {
            ServerMessage::Hello(Hello {
                version: version.to_owned(),
                handoff_format,
            })
            .to_frame()
        };
        let reply = Reply::Windows(Default::default());
        let expected = reply.clone();
        let server = std::thread::spawn(move || {
            let (mut old, _) = listener.accept().unwrap();
            write_frame(&mut old, &hello("0.0.1", 1)).unwrap();
            let mut next = || {
                let frame = read_frame(&mut old).unwrap().unwrap();
                ClientMessage::from_frame(&frame).unwrap()
            };
            assert!(matches!(next(), ClientMessage::Hello(_)));
            let upgrade = next();
            drop(old);
            let (mut new, _) = listener.accept().unwrap();
            write_frame(&mut new, &hello(crate::VERSION, CONTROL_HANDOFF_FORMAT)).unwrap();
            for _ in 0..2 {
                read_frame(&mut new).unwrap().unwrap();
            }
            let reply = ServerMessage::ControlReply {
                request: 1,
                result: Ok(reply),
            };
            write_frame(&mut new, &reply.to_frame()).unwrap();
            upgrade
        });
        let answer = request(&dir.0, Action::List, Target::default());
        assert_eq!(answer.unwrap(), expected);
        assert!(matches!(
            server.join().unwrap(),
            ClientMessage::Upgrade { .. }
        ));
    }
}
