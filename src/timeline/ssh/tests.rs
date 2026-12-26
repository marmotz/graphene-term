use super::*;
use crate::timeline::signals::{Chunk, Scanner};
use crate::timeline::testing::{Session, TOKEN, base64, end, enter, leave, prompt, signal, start};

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
