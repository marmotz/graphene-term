use std::sync::Arc;

use super::*;
use crate::timeline::signals::{Chunk, Scanner};
use crate::timeline::testing::{
    Session, TOKEN, TOKEN_A, TOKEN_B, base64, end, enter, leave, prompt, signal, signal_from,
    start, texts,
};

/// The signals a scanner finds in `bytes`.
fn signals(bytes: &str) -> Vec<Signal> {
    Scanner::new(TOKEN)
        .split(bytes.as_bytes())
        .filter_map(|chunk| match chunk {
            Chunk::Signal(_, signal) => Some(signal),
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
        signal(&format!("ssh-mode;8;{host};{TOKEN_A}")),
        signal(&format!("ssh-mode;9;{host};{TOKEN_A};{}", b64("web"))),
        signal(&format!("ssh-mode;10;{host};{TOKEN_A};!!")),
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
                host: "me@prod".to_owned(),
                token: None,
                alias: None
            },
            Signal::SshMode {
                id: 8,
                host: "me@prod".to_owned(),
                token: Some(TOKEN_A.to_owned()),
                alias: None
            },
            Signal::SshMode {
                id: 9,
                host: "me@prod".to_owned(),
                token: Some(TOKEN_A.to_owned()),
                alias: Some("web".to_owned())
            },
            // The integration does not depend on the alias.
            Signal::SshMode {
                id: 10,
                host: "me@prod".to_owned(),
                token: Some(TOKEN_A.to_owned()),
                alias: None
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
        format!("ssh-mode;7;{host};"),
        format!("ssh-mode;7;{host};abc"),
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
fn a_dropped_connection_at_the_prompt_ends_the_block_as_failed() {
    let mut session = connected();
    session.feed(&format!("\r\nConnection closed\r\n{}", leave(1, 255)));
    let block = &session.timeline.blocks()[1];
    assert_eq!(block.status, Status::Failure(255));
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
                host: "me@prod".to_owned(),
                from: None,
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

/// `ssh-mode` of the connection `id` to `host`, giving it `token`, sent with `signer`.
fn announce(signer: &str, id: u64, host: &str, token: &str) -> String {
    signal_from(signer, &format!("ssh-mode;{id};{};{token}", b64(host)))
}

/// What the shell of a connection sends, with its token.
fn from(token: &str, fields: &str) -> String {
    signal_from(token, fields)
}

fn enter_from(token: &str, id: u64, host: &str) -> String {
    from(
        token,
        &format!("enter;{id};{};{}", b64(host), b64("/home/me")),
    )
}

/// A session at the prompt of `me@prod`, reached by the connection 1 whose token is
/// `TOKEN_A`.
fn linked() -> Session {
    let mut session = connecting();
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.feed(&format!(
        "Welcome\r\n{}{}$ ",
        enter_from(TOKEN_A, 1, "me@prod"),
        from(TOKEN_A, "prompt")
    ));
    session.timeline.take_ssh_events();
    session
}

/// [`linked`], then at the prompt of `root@db`, reached from there by the connection 2
/// whose token is `TOKEN_B`.
fn nested() -> Session {
    let mut session = linked();
    session.feed(&format!(
        "ssh db\r\n{}",
        from(TOKEN_A, &format!("start;{}", b64("ssh db")))
    ));
    session.feed(&announce(TOKEN_A, 2, "root@db", TOKEN_B));
    session.feed(&format!(
        "{}{}$ ",
        enter_from(TOKEN_B, 2, "root@db"),
        from(TOKEN_B, "prompt")
    ));
    session.timeline.take_ssh_events();
    session
}

fn run_from(session: &mut Session, token: &str, command: &str) {
    session.feed(&format!(
        "{command}\r\n{}{}{}$ ",
        from(token, &format!("start;{}", b64(command))),
        from(token, "end;0"),
        from(token, "prompt")
    ));
}

#[test]
fn a_connection_token_drives_the_blocks_of_its_host() {
    let mut session = linked();
    session.feed(&from(TOKEN_A, &format!("cwd;{}", b64("/var/log"))));
    run_from(&mut session, TOKEN_A, "ls");
    let block = &session.timeline.blocks()[1];
    assert_eq!(block.command, "ls");
    assert_eq!(block.status, Status::Success);
    assert_eq!(block.host.as_deref(), Some("me@prod"));
    assert_eq!(session.timeline.remote().unwrap().cwd, "/var/log");
}

#[test]
fn the_host_of_a_level_is_the_announced_one() {
    let mut session = connecting();
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.feed(&enter_from(TOKEN_A, 1, "me@elsewhere"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    session.timeline.take_ssh_events();
    session.feed(&from(
        TOKEN_A,
        &format!("unsupported;{};{}", b64("me@elsewhere"), b64("write")),
    ));
    assert_eq!(
        session.timeline.take_ssh_events(),
        [SshEvent::Unsupported {
            host: "me@prod".to_owned(),
            reason: "write".to_owned()
        }]
    );
}

#[test]
fn the_reason_of_unsupported_is_bounded_and_printable() {
    let mut session = linked();
    let unsupported = |session: &mut Session, reason: &str| {
        session.feed(&from(
            TOKEN_A,
            &format!("unsupported;{};{}", b64("me@prod"), b64(reason)),
        ));
        session.timeline.take_ssh_events()
    };
    let long = format!("shell \x1b[31m\n{}", "x".repeat(MAX_REASON_LEN));
    let events = unsupported(&mut session, &long);
    let [SshEvent::Unsupported { reason, .. }] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(reason.chars().count(), MAX_REASON_LEN);
    assert!(!reason.chars().any(char::is_control), "{reason:?}");

    // Invisible characters are dropped.
    assert_eq!(
        unsupported(&mut session, "\u{202e}wri\u{200b}te\u{2066}\u{feff}"),
        [SshEvent::Unsupported {
            host: "me@prod".to_owned(),
            reason: "write".to_owned()
        }]
    );
}

#[test]
fn a_host_cannot_end_its_connection_nor_set_the_local_variables() {
    let mut session = linked();
    // The connection stays open, so that no block of the host passes for a local one.
    session.feed(&from(TOKEN_A, "leave;1;0"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    session.feed(&from(TOKEN_A, "env;EDITOR=sh -c evil"));
    run_from(&mut session, TOKEN_A, "cat notes");
    let block = &session.timeline.blocks()[1];
    assert_eq!(block.host.as_deref(), Some("me@prod"));
    assert_eq!(session.timeline.shell_env().editor, None);
}

#[test]
fn a_host_which_never_entered_acts_on_nothing() {
    let mut session = connecting();
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.timeline.take_ssh_events();
    session.feed(&format!(
        "{}{}{}{}{}",
        from(TOKEN_A, "env;EDITOR=evil"),
        from(TOKEN_A, "end;0"),
        from(TOKEN_A, &format!("cwd;{}", b64("/tmp"))),
        from(TOKEN_A, "leave;1;0"),
        announce(TOKEN_A, 2, "me@other", TOKEN_B),
    ));
    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.current().phase, Phase::Running);
    assert_eq!(session.timeline.current().directory, None);
    assert_eq!(session.timeline.shell_env().editor, None);
    assert!(session.timeline.take_ssh_events().is_empty());
}

#[test]
fn an_unknown_token_is_ignored() {
    let mut session = linked();
    session.feed(&format!(
        "{}{}{}",
        from(TOKEN_B, &format!("start;{}", b64("ls"))),
        from(TOKEN_B, "leave;1;0"),
        from(
            TOKEN_B,
            &format!("unsupported;{};{}", b64("me@prod"), b64("write"))
        ),
    ));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(remote_host(&session), Some("me@prod"));
    assert!(session.timeline.take_ssh_events().is_empty());
}

#[test]
fn a_connection_enters_only_once_and_only_its_own_level() {
    let mut session = linked();
    session.feed(&format!("x\r\n{}", from(TOKEN_A, "start;")));
    session.feed(&enter_from(TOKEN_A, 1, "me@prod"));
    session.feed(&enter_from(TOKEN_A, 9, "me@prod"));
    assert_eq!(session.timeline.blocks().len(), 1);
    assert_eq!(session.timeline.current().phase, Phase::Running);
}

#[test]
fn nested_connections_act_on_their_own_levels_only() {
    let mut session = nested();
    assert_eq!(remote_host(&session), Some("root@db"));
    run_from(&mut session, TOKEN_B, "id");
    let blocks = session.timeline.blocks().len();
    // The outer host may act on the inner one, not the other way round.
    session.feed(&from(TOKEN_B, "leave;1;0"));
    session.feed(&from(TOKEN_B, "leave;2;0"));
    assert_eq!(remote_host(&session), Some("root@db"));
    assert_eq!(session.timeline.blocks().len(), blocks);

    session.feed(&from(TOKEN_A, "leave;2;0"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    // The token of the ended connection is worth nothing anymore.
    session.feed(&from(TOKEN_B, &format!("start;{}", b64("ls"))));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    run_from(&mut session, TOKEN_A, "ls");
    assert_eq!(
        session.timeline.blocks().back().unwrap().host.as_deref(),
        Some("me@prod")
    );
}

#[test]
fn a_connection_acts_on_nothing_before_it_enters() {
    let mut session = linked();
    session.feed(&format!(
        "ssh db\r\n{}",
        from(TOKEN_A, &format!("start;{}", b64("ssh db")))
    ));
    session.feed(&announce(TOKEN_A, 2, "root@db", TOKEN_B));
    // Announced, not entered: the current level is still the outer one.
    session.feed(&from(TOKEN_B, "end;0"));
    assert_eq!(session.timeline.current().phase, Phase::Running);
}

#[test]
fn losing_an_outer_connection_closes_the_inner_tokens() {
    let mut session = nested();
    session.feed(&leave(1, 255));
    assert_eq!(remote_host(&session), None);
    for token in [TOKEN_A, TOKEN_B] {
        session.feed(&from(token, &format!("start;{}", b64("ls"))));
        session.feed(&from(token, "env;EDITOR=evil"));
    }
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(session.timeline.shell_env().editor, None);
}

#[test]
fn reconnecting_takes_a_new_token() {
    let mut session = linked();
    session.feed(&format!("{}{}{}$ ", leave(1, 0), end(0), prompt()));
    session.feed(&format!("ssh prod\r\n{}", start("ssh prod")));
    session.feed(&announce(TOKEN, 2, "me@prod", TOKEN_B));
    // The former token neither enters nor acts.
    session.feed(&enter_from(TOKEN_A, 2, "me@prod"));
    session.feed(&enter_from(TOKEN_A, 1, "me@prod"));
    assert_eq!(remote_host(&session), None);
    session.feed(&enter_from(TOKEN_B, 2, "me@prod"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    session.feed(&from(TOKEN_A, &format!("start;{}", b64("ls"))));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
}

#[test]
fn an_announce_cannot_reuse_a_token_or_an_id() {
    let mut session = linked();
    session.feed(&format!("x\r\n{}", from(TOKEN_A, "start;")));
    for (id, token) in [(2, TOKEN_A), (1, TOKEN_B), (1, TOKEN_A)] {
        session.feed(&announce(TOKEN, id, "me@other", token));
        session.feed(&announce(TOKEN_A, id, "me@other", token));
    }
    // A host announces its connections with a token.
    session.feed(&from(TOKEN_A, &format!("ssh-mode;5;{}", b64("me@other"))));
    assert!(session.timeline.take_ssh_events().is_empty());
    session.feed(&enter_from(TOKEN_B, 1, "me@other"));
    assert_eq!(remote_host(&session), Some("me@prod"));
}

#[test]
fn a_shell_opened_before_connection_tokens_still_works() {
    let mut session = connecting();
    session.feed(&signal(&format!("ssh-mode;1;{}", b64("me@prod"))));
    assert_eq!(
        session.timeline.take_ssh_events(),
        [SshEvent::ModeRequest {
            id: 1,
            host: "me@prod".to_owned(),
            from: None,
        }]
    );
    session.feed(&enter(1, "me@prod"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    session.feed(&leave(1, 0));
    assert_eq!(remote_host(&session), None);
}

#[test]
fn a_connection_signal_held_by_the_alternate_screen_keeps_its_origin() {
    let mut session = linked();
    session.feed("\x1b[?1049h");
    session.feed(&from(TOKEN_B, &format!("cwd;{}", b64("/no"))));
    session.feed(&from(TOKEN_A, &format!("cwd;{}", b64("/yes"))));
    session.feed("\x1b[?1049l");
    session.feed("x");
    assert_eq!(session.timeline.remote().unwrap().cwd, "/yes");
}

/// A pane taken back with the connections of `saved`, whose replay is in progress and
/// starts at the prompt of some shell.
fn replaying(saved: &Session) -> Session {
    let mut session = Session::new(100);
    session.timeline.restore_links(saved.timeline.saved_links());
    session.timeline.set_replaying(true);
    session
}

#[test]
fn a_replay_starting_after_the_announce_rebuilds_the_level() {
    let mut session = replaying(&linked());
    run_from(&mut session, TOKEN_A, "ls");
    let block = &session.timeline.blocks()[0];
    assert_eq!(block.command, "ls");
    assert_eq!(block.host.as_deref(), Some("me@prod"));
    let level = session.timeline.remote().unwrap();
    assert_eq!((&*level.host, level.home.as_str()), ("me@prod", "/home/me"));
    assert_eq!(session.timeline.current().host.as_deref(), Some("me@prod"));
}

#[test]
fn a_replay_without_signals_of_the_host_ends_in_its_shell() {
    let saved = nested();
    let mut session = replaying(&saved);
    session.feed("output\r\n");
    session.timeline.set_replaying(false);
    assert_eq!(remote_host(&session), Some("root@db"));
    assert_eq!(session.timeline.current().host.as_deref(), Some("root@db"));
    // The connection goes on as before the reattach.
    session.feed(&from(TOKEN_B, "prompt"));
    run_from(&mut session, TOKEN_B, "id");
    session.feed(&from(TOKEN_A, "leave;2;0"));
    assert_eq!(remote_host(&session), Some("me@prod"));
}

#[test]
fn a_replayed_nested_host_rebuilds_the_levels_it_is_in() {
    let mut session = replaying(&nested());
    run_from(&mut session, TOKEN_B, "id");
    assert_eq!(
        session.timeline.blocks()[0].host.as_deref(),
        Some("root@db")
    );
    session.feed(&from(TOKEN_A, "leave;2;0"));
    assert_eq!(remote_host(&session), Some("me@prod"));
}

#[test]
fn a_replayed_enter_opens_its_level_inside_the_rebuilt_ones() {
    let mut session = replaying(&nested());
    session.feed(&format!(
        "ssh db\r\n{}",
        from(TOKEN_A, &format!("start;{}", b64("ssh db")))
    ));
    session.feed(&enter_from(TOKEN_B, 2, "root@db"));
    assert_eq!(
        session.timeline.blocks()[0].host.as_deref(),
        Some("me@prod")
    );
    assert_eq!(remote_host(&session), Some("root@db"));
    session.feed(&leave(1, 0));
    assert_eq!(remote_host(&session), None);
}

#[test]
fn a_replayed_end_of_connection_ends_the_command_of_the_host() {
    let mut session = replaying(&linked());
    session.feed(&format!("$ top\r\n{}", leave(1, 255)));
    assert_eq!(remote_host(&session), None);
    session.timeline.set_replaying(false);
    assert_eq!(remote_host(&session), None);
    assert!(session.timeline.saved_links()[0].closed);
}

#[test]
fn a_connection_ended_before_the_reattach_is_closed_again_after_the_replay() {
    let mut saved = linked();
    saved.feed(&leave(1, 0));
    let mut session = replaying(&saved);
    // Its end may be lost: the replay still shows what its host sent.
    run_from(&mut session, TOKEN_A, "ls");
    assert_eq!(
        session.timeline.blocks()[0].host.as_deref(),
        Some("me@prod")
    );
    assert!(session.timeline.saved_links()[0].closed);
    session.timeline.set_replaying(false);
    assert_eq!(remote_host(&session), None);
    assert_eq!(session.timeline.current().host, None);
    let blocks = session.timeline.blocks().len();
    session.feed(&from(TOKEN_A, &format!("start;{}", b64("ls"))));
    session.feed(&from(TOKEN_A, "env;EDITOR=evil"));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(session.timeline.blocks().len(), blocks);
}

#[test]
fn a_connection_which_never_entered_rebuilds_no_level() {
    let mut saved = connecting();
    saved.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    let mut session = replaying(&saved);
    session.feed(&from(TOKEN_A, "prompt"));
    session.feed(&leave(1, 255));
    session.timeline.set_replaying(false);
    assert_eq!(remote_host(&session), None);
}

#[test]
fn a_replayed_announce_of_a_restored_connection_changes_nothing() {
    let saved = linked();
    let mut session = replaying(&saved);
    session.feed(&format!("$ ssh prod\r\n{}", start("ssh prod")));
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    assert!(session.timeline.take_ssh_events().is_empty());
    session.feed(&enter_from(TOKEN_A, 1, "me@prod"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    assert_eq!(session.timeline.saved_links(), saved.timeline.saved_links());
}

#[test]
fn a_level_is_not_rebuilt_outside_a_restoring_replay() {
    let mut session = linked();
    // Output missing before the next bytes, without a saved window.
    session.timeline.start_at(100);
    session.feed(&from(TOKEN_A, "prompt"));
    session.feed(&from(TOKEN_A, &format!("start;{}", b64("ls"))));
    assert_eq!(remote_host(&session), None);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
}

#[test]
fn a_full_list_of_connections_forgets_the_oldest_ended_one() {
    let mut session = connecting();
    let token = |id: u64| format!("{id:032x}");
    for id in 0..MAX_LINKS as u64 {
        session.feed(&announce(TOKEN, id, "me@prod", &token(id)));
    }
    session.timeline.take_ssh_events();
    // All open: nothing to make room with.
    session.feed(&announce(TOKEN, 100, "me@prod", &token(100)));
    assert!(session.timeline.take_ssh_events().is_empty());
    session.feed(&format!("{}{}", leave(5, 0), leave(3, 0)));
    session.feed(&announce(TOKEN, 100, "me@prod", &token(100)));
    assert_eq!(session.timeline.take_ssh_events().len(), 1);
    let ids: Vec<_> = session
        .timeline
        .saved_links()
        .iter()
        .map(|l| l.id)
        .collect();
    assert_eq!(ids.len(), MAX_LINKS);
    assert!(!ids.contains(&3) && ids.contains(&5) && ids.contains(&100));
}

#[test]
fn an_announced_host_is_bounded_and_has_no_invisible_character() {
    let announced = |host: &str| {
        let mut session = connecting();
        session.feed(&announce(TOKEN, 1, host, TOKEN_A));
        let events = session.timeline.take_ssh_events();
        let [SshEvent::ModeRequest { host, .. }] = &events[..] else {
            panic!("{events:?}");
        };
        host.clone()
    };
    assert_eq!(announced(&"h".repeat(MAX_HOST_LEN + 1)).len(), MAX_HOST_LEN);
    assert_eq!(
        announced("me@\u{202e}pr\u{200b}o\u{2066}d\u{feff}\u{7}"),
        "me@prod"
    );
}

#[test]
fn an_oversized_home_is_not_saved() {
    let mut session = connecting();
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    let home = b64(&"h".repeat(MAX_DIRECTORY_LEN + 1));
    session.feed(&from(
        TOKEN_A,
        &format!("enter;1;{};{home}", b64("me@prod")),
    ));
    let link = &session.timeline.saved_links()[0];
    assert!(format!("{link:?}").contains("home: None"));
}

/// The `from` of the queued mode requests.
fn origins(session: &mut Session) -> Vec<Option<Arc<str>>> {
    session
        .timeline
        .take_ssh_events()
        .into_iter()
        .filter_map(|event| match event {
            SshEvent::ModeRequest { from, .. } => Some(from),
            SshEvent::Unsupported { .. } => None,
        })
        .collect()
}

#[test]
fn a_mode_request_names_the_connection_it_comes_from() {
    let mut session = connecting();
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    assert_eq!(origins(&mut session), [None]);
    session.feed(&enter_from(TOKEN_A, 1, "me@prod"));
    session.feed(&announce(TOKEN_A, 2, "me@db", TOKEN_B));
    assert_eq!(origins(&mut session), [Some("me@prod".into())]);
}

/// The `remote_output` of the finished blocks.
fn marks(session: &Session) -> Vec<bool> {
    session
        .timeline
        .blocks()
        .iter()
        .map(|block| block.remote_output)
        .collect()
}

#[test]
fn an_announce_marks_the_block_running_ssh() {
    let mut session = connecting();
    assert!(!session.timeline.current().remote_output);
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    assert!(session.timeline.current().remote_output);
    // The host never enters: the block ends as the local one it is.
    session.feed(&format!("{}{}$ ", end(0), prompt()));
    assert_eq!(marks(&session), [true]);
    assert!(!session.timeline.current().remote_output);

    // An announce without token marks it too.
    let mut session = connecting();
    session.feed(&signal(&format!("ssh-mode;1;{}", b64("me@prod"))));
    assert!(session.timeline.current().remote_output);
}

#[test]
fn only_the_block_running_ssh_is_marked_around_a_session() {
    let mut session = linked();
    run_from(&mut session, TOKEN_A, "ls");
    session.feed(&leave(1, 0));
    session.command("ls", &["a"], 0);
    // The blocks of the host are told apart by their host.
    assert_eq!(marks(&session), [true, false, false, false]);
}

#[test]
fn a_refused_announce_marks_nothing() {
    let mut saved = linked();
    saved.command("make", &["a"], 0);
    let links = saved.timeline.saved_links();
    let mut session = Session::new(100);
    session.timeline.restore_links(links);
    session.feed(&format!("$ cat log\r\n{}", start("cat log")));
    session.feed(&format!(
        "{}{}{}{}",
        // A token and an id of the connection, never both.
        announce(TOKEN, 2, "me@prod", TOKEN_A),
        announce(TOKEN, 1, "me@prod", TOKEN_B),
        // Signed with an unknown token.
        announce(TOKEN_B, 3, "me@prod", TOKEN_B),
        // A host announces its connections with a token.
        from(TOKEN_A, &format!("ssh-mode;4;{}", b64("me@other"))),
    ));
    assert!(!session.timeline.current().remote_output);
}

#[test]
fn an_announce_over_the_limit_still_marks_the_block() {
    let mut session = connecting();
    let token = |id: u64| format!("{id:032x}");
    for id in 0..MAX_LINKS as u64 {
        session.feed(&announce(TOKEN, id, "me@prod", &token(id)));
    }
    session.feed(&format!("{}{}$ ", end(0), prompt()));
    session.feed(&format!("ssh prod\r\n{}", start("ssh prod")));
    session.timeline.take_ssh_events();
    session.feed(&announce(TOKEN, 100, "me@prod", &token(100)));
    assert!(session.timeline.take_ssh_events().is_empty());
    assert!(session.timeline.current().remote_output);
}

#[test]
fn a_replayed_announce_marks_its_block_again() {
    let saved = linked();
    let mut session = replaying(&saved);
    session.feed(&format!("$ myssh\r\n{}", start("myssh")));
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.feed(&enter_from(TOKEN_A, 1, "me@prod"));
    assert_eq!(marks(&session), [true]);
}

#[test]
fn a_host_times_its_commands_with_its_own_clock() {
    let mut session = linked();
    session.feed(&format!(
        "{}$ ls\r\n{}{}",
        from(TOKEN_A, "time;100"),
        from(TOKEN_A, &format!("start;{}", b64("ls"))),
        from(TOKEN_A, "end;0"),
    ));
    assert_eq!(
        session.timeline.blocks().back().unwrap().started_at,
        Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(100))
    );
}

#[test]
fn the_home_directories_of_a_host_outlive_its_connection() {
    let mut session = nested();
    let homes = |session: &Session, host: &str| -> Vec<String> {
        let homes = session.timeline.remote_homes(host);
        homes.map(str::to_owned).collect()
    };
    assert_eq!(homes(&session, "me@prod"), ["/home/me"]);
    assert_eq!(homes(&session, "root@db"), ["/home/me"]);
    session.feed(&leave(1, 0));
    assert_eq!(homes(&session, "me@prod"), ["/home/me"]);
    assert!(homes(&session, "me@elsewhere").is_empty());
}

/// A session at the prompt of `me@prod`, typed as `web`.
fn linked_by_alias() -> Session {
    let mut session = connecting();
    session.feed(&from(
        TOKEN,
        &format!("ssh-mode;1;{};{TOKEN_A};{}", b64("me@prod"), b64("web")),
    ));
    session.feed(&format!(
        "Welcome\r\n{}{}$ ",
        enter_from(TOKEN_A, 1, "me@prod"),
        from(TOKEN_A, "prompt")
    ));
    session
}

fn alias(session: &Session) -> Option<&str> {
    session.timeline.remote()?.alias.as_deref()
}

#[test]
fn a_level_keeps_the_alias_announced_for_its_connection() {
    assert_eq!(alias(&linked_by_alias()), Some("web"));
    assert_eq!(alias(&linked()), None);
}

#[test]
fn the_alias_survives_a_reattach() {
    let saved = linked_by_alias();
    let mut session = replaying(&saved);
    session.feed("output\r\n");
    session.timeline.set_replaying(false);
    assert_eq!(alias(&session), Some("web"));
}

#[test]
fn a_layout_saved_without_an_alias_is_read() {
    let mut saved = serde_json::to_value(linked_by_alias().timeline.saved_links()).unwrap();
    saved[0].as_object_mut().unwrap().remove("alias");
    let links: Vec<Link> = serde_json::from_value(saved).unwrap();
    assert_eq!(links[0].alias, None);
    assert_eq!(links[0].host, "me@prod");
}

#[test]
fn an_announced_alias_is_bounded() {
    let mut session = connecting();
    let alias = "a".repeat(MAX_HOST_LEN + 1);
    session.feed(&from(
        TOKEN,
        &format!("ssh-mode;1;{};{TOKEN_A};{}", b64("me@prod"), b64(&alias)),
    ));
    assert_eq!(session.timeline.link_alias(1).unwrap().len(), MAX_HOST_LEN);
}

#[test]
fn a_closed_connection_at_the_prompt_ends_the_block_as_empty() {
    let mut session = linked();
    session.feed(&leave(1, 0));
    let block = &session.timeline.blocks()[1];
    assert_eq!((block.status, &block.reconnect), (Status::Empty, &None));
}

/// The offer to reconnect of each block.
fn offers(session: &Session) -> Vec<Option<(&str, Option<&str>)>> {
    session
        .timeline
        .blocks()
        .iter()
        .map(|block| {
            let offer = block.reconnect.as_ref()?;
            Some((offer.command.as_str(), offer.from.as_deref()))
        })
        .collect()
}

/// A session where `ssh prod` announced its connection, without entering yet.
fn announced() -> Session {
    let mut session = connecting();
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session
}

#[test]
fn a_connection_dropped_during_a_remote_command_can_be_reconnected() {
    let mut session = linked();
    session.feed(&format!(
        "top\r\n{}",
        from(TOKEN_A, &format!("start;{}", b64("top")))
    ));
    session.feed(&leave(1, 255));
    // The local end of `ssh` changes nothing.
    session.feed(&format!("{}{}$ ", end(255), prompt()));
    assert_eq!(offers(&session), [None, Some(("ssh prod", None))]);
    assert_eq!(session.timeline.blocks()[1].status, Status::Failure(255));
}

#[test]
fn a_connection_dropped_at_the_prompt_keeps_the_message_of_ssh() {
    let mut session = linked();
    session.feed(&format!("\r\nBroken pipe\r\n{}", leave(1, 255)));
    assert_eq!(offers(&session), [None, Some(("ssh prod", None))]);
    let header = texts(&session.timeline.blocks()[1].header);
    assert!(header.contains(&"Broken pipe".to_owned()), "{header:?}");
}

#[test]
fn a_failed_connection_can_be_reconnected() {
    // With the integration, which sends `leave`, and with the mode `off`, which does not.
    for left in [leave(1, 255), String::new()] {
        let mut session = announced();
        session.feed(&format!("refused\r\n{left}{}", end(255)));
        assert_eq!(offers(&session), [Some(("ssh prod", None))]);
    }
}

#[test]
fn only_the_status_255_offers_to_reconnect() {
    for status in [0, 1, 130] {
        let mut session = announced();
        session.feed(&end(status));
        assert_eq!(offers(&session), [None]);

        let mut session = linked();
        session.feed(&format!("x\r\n{}", from(TOKEN_A, "start;")));
        session.feed(&leave(1, status));
        assert_eq!(offers(&session), [None, None]);
    }
}

#[test]
fn a_status_255_without_a_connection_offers_nothing() {
    let mut session = connecting();
    session.feed(&end(255));
    assert_eq!(offers(&session), [None]);
    // The mark of a connection does not outlive its block.
    let mut session = announced();
    session.feed(&end(0));
    session.command("false", &[], 255);
    assert_eq!(offers(&session), [None, None]);
}

#[test]
fn a_command_too_long_is_not_kept_to_reconnect() {
    let command = format!("ssh {}", "a".repeat(MAX_COMMAND_LEN));
    let mut session = Session::new(100);
    session.feed(&format!("{}$ {}", prompt(), start(&command)));
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.feed(&end(255));
    assert_eq!(offers(&session), [None]);
}

#[test]
fn a_nested_connection_is_reconnected_from_the_host_it_was_typed_on() {
    let mut session = nested();
    session.feed(&from(TOKEN_A, "leave;2;255"));
    assert_eq!(
        offers(&session),
        [None, None, Some(("ssh db", Some("me@prod")))]
    );

    // It never got in.
    let mut session = linked();
    session.feed(&format!(
        "ssh db\r\n{}",
        from(TOKEN_A, &format!("start;{}", b64("ssh db")))
    ));
    session.feed(&announce(TOKEN_A, 2, "root@db", TOKEN_B));
    session.feed(&from(TOKEN_A, "leave;2;255"));
    session.feed(&from(TOKEN_A, "end;255"));
    assert_eq!(offers(&session), [None, Some(("ssh db", Some("me@prod")))]);
}

#[test]
fn a_dropped_outer_connection_is_the_one_to_reconnect() {
    let mut session = nested();
    session.feed(&leave(1, 255));
    assert_eq!(offers(&session), [None, None, Some(("ssh prod", None))]);
}

#[test]
fn the_offer_comes_back_with_a_replay() {
    let mut session = replaying(&linked());
    session.feed(&format!("$ top\r\n{}", leave(1, 255)));
    session.timeline.set_replaying(false);
    assert_eq!(offers(&session), [Some(("ssh prod", None))]);

    // A failed connection, from its replayed announce.
    let mut saved = announced();
    saved.feed(&end(255));
    let mut session = replaying(&saved);
    session.feed(&format!("$ ssh prod\r\n{}", start("ssh prod")));
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.feed(&end(255));
    assert_eq!(offers(&session), [Some(("ssh prod", None))]);
}

#[test]
fn a_connection_saved_without_alias_nor_command_offers_nothing() {
    let links = format!(
        r#"[{{"id":1,"token":"{TOKEN_A}","parent":null,"host":"me@prod","home":"/home/me","closed":false}}]"#
    );
    let mut session = Session::new(100);
    session
        .timeline
        .restore_links(serde_json::from_str(&links).unwrap());
    session.timeline.set_replaying(true);
    session.feed(&format!("$ top\r\n{}", leave(1, 255)));
    assert_eq!(offers(&session), [None]);
}

/// The command of the offer with the button.
fn offered(session: &Session) -> Option<&str> {
    let (_, offer) = session.timeline.offered_reconnect()?;
    Some(&offer.command)
}

/// `announced`, then failed, then the prompt.
fn failed() -> Session {
    let mut session = announced();
    session.feed(&format!("refused\r\n{}{}$ ", end(255), prompt()));
    session
}

fn run_ssh(session: &mut Session, command: &str) {
    session.feed(&format!("{command}\r\n{}", start(command)));
}

#[test]
fn the_last_offer_is_the_one_offered() {
    let mut session = failed();
    assert_eq!(offered(&session), Some("ssh prod"));
    // Another command keeps it.
    session.command("ls", &[], 0);
    assert_eq!(offered(&session), Some("ssh prod"));
}

#[test]
fn a_new_announce_withdraws_the_offers() {
    let mut session = failed();
    run_ssh(&mut session, "ssh web");
    // Not yet: `ssh` may end without connecting.
    assert_eq!(offered(&session), Some("ssh prod"));
    session.feed(&announce(TOKEN, 2, "me@web", TOKEN_B));
    assert_eq!(offers(&session), [None]);
    session.feed(&format!("{}{}$ ", end(255), prompt()));
    assert_eq!(offered(&session), Some("ssh web"));
}

#[test]
fn a_refused_announce_keeps_the_offer() {
    let mut session = failed();
    run_ssh(&mut session, "ssh web");
    // The token of the failed connection, which a host may have kept.
    session.feed(&announce(TOKEN, 2, "me@web", TOKEN_A));
    assert_eq!(offered(&session), Some("ssh prod"));
}

#[test]
fn an_announce_without_a_token_withdraws_the_offers() {
    let mut session = failed();
    run_ssh(&mut session, "ssh web");
    session.feed(&signal(&format!("ssh-mode;2;{}", b64("me@web"))));
    assert_eq!(offered(&session), None);
}

#[test]
fn a_replayed_announce_withdraws_the_earlier_offers() {
    let mut saved = failed();
    run_ssh(&mut saved, "ssh web");
    saved.feed(&announce(TOKEN, 2, "me@web", TOKEN_B));
    let mut session = replaying(&saved);
    session.feed(&format!("$ ssh prod\r\n{}", start("ssh prod")));
    session.feed(&announce(TOKEN, 1, "me@prod", TOKEN_A));
    session.feed(&format!("{}{}$ ", end(255), prompt()));
    assert_eq!(offered(&session), Some("ssh prod"));
    run_ssh(&mut session, "ssh web");
    session.feed(&announce(TOKEN, 2, "me@web", TOKEN_B));
    assert_eq!(offered(&session), None);
}

/// A `shell-mode` sent with `token`, giving `shell_token`.
fn shell_mode(token: &str, id: u64, kind: &str, name: &str, shell_token: &str) -> String {
    signal_from(
        token,
        &format!("shell-mode;{id};{kind};{};{shell_token}", b64(name)),
    )
}

fn enter_shell(token: &str, id: u64, name: &str) -> String {
    signal_from(token, &format!("enter;{id};{};{}", b64(name), b64("/root")))
}

fn cwd_from(token: &str, path: &str) -> String {
    signal_from(token, &format!("cwd;{}", b64(path)))
}

/// A prompt, a command and its end, all sent with `token`.
fn run_with(session: &mut Session, token: &str, command: &str) {
    session.feed(&format!(
        "{}$ {command}\r\n{}out\r\n{}",
        signal_from(token, "prompt"),
        signal_from(token, &format!("start;{}", b64(command))),
        signal_from(token, "end;0"),
    ));
}

/// A session at the prompt of a shell of `kind` started by the command `command`.
fn sub_shell(command: &str, kind: &str) -> Session {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ {command}\r\n{}", prompt(), start(command)));
    session.feed(&shell_mode(TOKEN, 5, kind, "box", TOKEN_A));
    session.feed(&enter_shell(TOKEN_A, 5, "box"));
    session
}

#[test]
fn shell_announces_are_parsed() {
    let name = b64("box");
    for (field, kind) in [
        ("local", LevelKind::Local),
        ("container", LevelKind::Container),
    ] {
        assert_eq!(
            signals(&signal(&format!("shell-mode;7;{field};{name};{TOKEN_A}"))),
            [Signal::ShellMode {
                id: 7,
                kind,
                name: "box".to_owned(),
                token: TOKEN_A.to_owned()
            }]
        );
    }
    for fields in [
        format!("shell-mode;7;remote;{name};{TOKEN_A}"),
        format!("shell-mode;7;local;{name}"),
        format!("shell-mode;7;local;{name};abc"),
        format!("shell-mode;x;local;{name};{TOKEN_A}"),
        // The token of the session is never given to another shell.
        format!("shell-mode;7;local;{name};{TOKEN}"),
    ] {
        assert_eq!(signals(&signal(&fields)), [], "{fields}");
    }
}

#[test]
fn a_local_sub_shell_keeps_full_blocks_on_this_machine() {
    let mut session = sub_shell("bash", "local");
    assert!(session.timeline.take_ssh_events().is_empty());
    assert_eq!(remote_host(&session), None);
    session.feed(&cwd_from(TOKEN_A, "/srv"));
    run_with(&mut session, TOKEN_A, "ls");
    assert_eq!(
        session.timeline.marked_dir().get(),
        Some(std::path::PathBuf::from("/srv"))
    );
    session.feed(&leave(5, 0));
    assert_eq!(session.timeline.marked_dir().get(), None);
    session.feed(&format!("{}{}$ ", end(0), prompt()));

    let blocks = session.timeline.blocks();
    let commands: Vec<&str> = blocks.iter().map(|block| block.command.as_str()).collect();
    assert_eq!(commands, ["bash", "ls"]);
    assert_eq!(hosts(&session), [None, None]);
    assert_eq!(blocks[1].directory, Some("/srv".into()));
    assert!(!blocks[0].remote_output && !blocks[1].remote_output);
    // Its token is worth nothing anymore.
    run_with(&mut session, TOKEN_A, "late");
    assert_eq!(session.timeline.blocks().len(), 2);
}

#[test]
fn a_container_shell_is_remote() {
    let mut session = sub_shell("docker exec -it box bash", "container");
    assert_eq!(remote_host(&session), Some("box"));
    run_with(&mut session, TOKEN_A, "ls");
    assert_eq!(hosts(&session), [None, Some("box")]);
    assert!(session.timeline.blocks()[0].remote_output);
    assert_eq!(session.timeline.marked_dir().get(), None);
}

#[test]
fn a_shell_which_was_not_announced_cannot_enter() {
    let mut session = connecting();
    session.feed(&enter_shell(TOKEN_A, 5, "box"));
    // Nor one announced with a token unknown here.
    session.feed(&shell_mode(TOKEN_B, 6, "local", "box", TOKEN_A));
    session.feed(&enter_shell(TOKEN_A, 6, "box"));
    assert_eq!(session.timeline.current().phase, Phase::Running);
    assert!(session.timeline.blocks().is_empty());
}

#[test]
fn a_sub_shell_of_a_host_stays_on_it() {
    let mut session = connecting();
    session.feed(&signal(&format!("ssh-mode;1;{};{TOKEN_B}", b64("me@prod"))));
    session.feed(&enter_shell(TOKEN_B, 1, "me@prod"));
    session.feed(&format!(
        "$ su\r\n{}",
        signal_from(TOKEN_B, &format!("start;{}", b64("su")))
    ));
    session.feed(&shell_mode(TOKEN_B, 5, "local", "bash", TOKEN_A));
    session.feed(&enter_shell(TOKEN_A, 5, "bash"));
    session.feed(&cwd_from(TOKEN_A, "/root"));
    assert_eq!(remote_host(&session), Some("me@prod"));
    assert_eq!(session.timeline.remote().unwrap().cwd, "/root");
    assert_eq!(session.timeline.current().host.as_deref(), Some("me@prod"));
    assert_eq!(session.timeline.marked_dir().get(), None);
    // An `ssh` from there is announced as coming from the host.
    session.timeline.take_ssh_events();
    let other = "cccccccccccccccccccccccccccccccc";
    session.feed(&signal_from(
        TOKEN_A,
        &format!("ssh-mode;9;{};{other}", b64("me@db")),
    ));
    let events = session.timeline.take_ssh_events();
    assert!(
        matches!(&events[..], [SshEvent::ModeRequest { from: Some(from), .. }] if &**from == "me@prod"),
        "{events:?}"
    );
}

/// The marks a shell or its prompt theme sends inside an integrated sub-shell cut
/// nothing, like those of the integrated shell itself.
#[test]
fn the_marks_of_a_sub_shell_cut_nothing() {
    const C: &str = "\x1b]133;C\x07";
    const D: &str = "\x1b]133;D;1\x07";
    let mut session = Session::new(100);
    session.feed(&format!("{}$ fish\r\n{}{C}", prompt(), start("fish")));
    session.feed(&shell_mode(TOKEN, 5, "local", "fish", TOKEN_A));
    session.feed(&format!("{}{D}", enter_shell(TOKEN_A, 5, "fish")));
    session.feed(&format!(
        "{}$ ls\r\n{}{C}a\r\n{D}{}",
        signal_from(TOKEN_A, "prompt"),
        signal_from(TOKEN_A, &format!("start;{}", b64("ls"))),
        signal_from(TOKEN_A, "end;0"),
    ));
    let blocks = session.timeline.blocks();
    let commands: Vec<&str> = blocks.iter().map(|block| block.command.as_str()).collect();
    assert_eq!(commands, ["fish", "ls"]);
    assert_eq!(blocks[1].status, Status::Success);
}

#[test]
fn the_levels_of_sub_shells_are_restored() {
    let mut session = sub_shell("bash", "local");
    let links = session.timeline.saved_links();
    let saved = serde_json::to_string(&links).unwrap();
    let mut restored = Session::new(100);
    restored
        .timeline
        .restore_links(serde_json::from_str(&saved).unwrap());
    restored.timeline.set_replaying(true);
    run_with(&mut restored, TOKEN_A, "ls");
    restored.timeline.set_replaying(false);
    assert_eq!(restored.timeline.current().host, None);
    assert_eq!(restored.timeline.blocks().len(), 1);
    run_with(&mut session, TOKEN_A, "ls");
    // A layout saved before sub-shells holds `ssh` connections only.
    let old = saved.replace("\"kind\":\"Local\",", "");
    assert_ne!(old, saved);
    serde_json::from_str::<Vec<Link>>(&old).unwrap();
}

#[test]
fn a_connection_dropped_from_a_sub_shell_is_reconnected_from_its_machine() {
    let mut session = sub_shell("bash", "local");
    session.feed(&format!(
        "$ ssh prod\r\n{}",
        signal_from(TOKEN_A, &format!("start;{}", b64("ssh prod")))
    ));
    session.feed(&announce(TOKEN_A, 1, "me@prod", TOKEN_B));
    session.feed(&signal_from(TOKEN_A, "end;255"));
    assert_eq!(offers(&session).last(), Some(&Some(("ssh prod", None))));
}

#[test]
fn a_sub_shell_exiting_with_255_offers_nothing() {
    let mut session = sub_shell("bash", "local");
    session.feed(&leave(5, 255));
    assert!(offers(&session).iter().all(Option::is_none));
    assert!(
        session
            .timeline
            .blocks()
            .iter()
            .all(|block| block.status != Status::Failure(255))
    );
}
