use super::*;
use crate::timeline::testing::{Session, end, start};

const READY: Prompt = Prompt {
    editing: true,
    bracketed: true,
    runnable: true,
};

/// One finished command, then a fresh prompt.
fn one_block() -> Session {
    let mut session = Session::sized(20, 10, 100);
    session.command("make test", &["ok"], 0);
    session.feed("$ ");
    session
}

#[test]
fn the_command_of_a_finished_block_runs_again_at_the_prompt() {
    let session = one_block();
    assert_eq!(
        command(&session.timeline, BlockId(0), READY),
        Ok("make test")
    );
}

#[test]
fn the_refusals_of_an_execution_apply() {
    let session = one_block();
    let refusal = |prompt| command(&session.timeline, BlockId(0), prompt);
    assert_eq!(
        refusal(Prompt {
            editing: false,
            ..READY
        }),
        Err(Unavailable::Refused(Refusal::NotAtPrompt))
    );
    assert_eq!(
        refusal(Prompt {
            runnable: false,
            ..READY
        }),
        Err(Unavailable::Refused(Refusal::CannotKeepLine))
    );
}

#[test]
fn a_block_without_a_command_cannot_run_again() {
    let mut session = one_block();
    // The current block has none yet, and a missing one neither.
    let current = session.timeline.current().id;
    for id in [current, BlockId(42)] {
        assert_eq!(
            command(&session.timeline, id, READY),
            Err(Unavailable::NoCommand)
        );
    }
    for status in [Status::Empty, Status::Cancelled] {
        session.timeline.blocks[0].status = status;
        assert_eq!(
            command(&session.timeline, BlockId(0), READY),
            Err(Unavailable::NoCommand)
        );
    }
    session.timeline.blocks[0].status = Status::Failure(2);
    session.timeline.blocks[0].command.clear();
    assert_eq!(
        command(&session.timeline, BlockId(0), READY),
        Err(Unavailable::NoCommand)
    );
}

#[test]
fn a_running_command_waits_for_the_prompt() {
    let mut session = Session::sized(20, 10, 100);
    session.feed(&format!("$ sleep\r\n{}", start("sleep")));
    let current = session.timeline.current().id;
    let busy = Prompt {
        editing: false,
        ..READY
    };
    assert_eq!(
        command(&session.timeline, current, busy),
        Err(Unavailable::Refused(Refusal::NotAtPrompt))
    );
    session.feed(&end(0));
}

#[test]
fn a_block_of_another_host_cannot_run_here() {
    let mut session = one_block();
    session.timeline.blocks[0].host = Some("me@server".into());
    assert_eq!(
        command(&session.timeline, BlockId(0), READY),
        Err(Unavailable::OtherHost)
    );
}

#[test]
fn every_reason_is_a_sentence() {
    for unavailable in [
        Unavailable::NoCommand,
        Unavailable::OtherHost,
        Unavailable::Refused(Refusal::NotAtPrompt),
    ] {
        let text = crate::i18n::text(crate::i18n::Lang::EnUs, &unavailable.reason());
        assert!(text.ends_with('.'), "{text}");
    }
}
