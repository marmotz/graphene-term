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
        Unavailable::NoDirectoryChange,
        Unavailable::Remote,
        Unavailable::NoThread,
    ] {
        let text = crate::i18n::text(crate::i18n::Lang::EnUs, &unavailable.reason());
        assert!(text.ends_with('.'), "{text}");
    }
}

/// [`one_block`] run in `/work`, the prompt now in `/home`, in a shell which can go
/// to another directory or not.
fn moved(rundir: bool) -> Session {
    let mut session = one_block();
    session.timeline.blocks[0].directory = Some("/work".into());
    session.timeline.current.directory = Some("/home".into());
    session.timeline.current.rundir = rundir;
    session
}

fn run_in(session: &Session, place: RunIn) -> Result<Run, Unavailable> {
    run(&session.timeline, BlockId(0), READY, place)
}

#[test]
fn the_directories_are_offered_when_they_differ() {
    let session = moved(true);
    assert_eq!(
        directories(&session.timeline, BlockId(0), READY),
        Some(Directories {
            original: "/work".into(),
            current: "/home".into(),
            enterable: true,
        })
    );
    let mut session = moved(true);
    session.timeline.current.directory = Some("/work".into());
    assert_eq!(directories(&session.timeline, BlockId(0), READY), None);
    // Unknown on either side.
    session.timeline.current.directory = None;
    assert_eq!(directories(&session.timeline, BlockId(0), READY), None);
    let mut session = moved(true);
    session.timeline.blocks[0].directory = None;
    assert_eq!(directories(&session.timeline, BlockId(0), READY), None);
}

#[test]
fn the_original_directory_needs_a_shell_able_to_go_there() {
    let enterable = |session: &Session, prompt| {
        directories(&session.timeline, BlockId(0), prompt).map(|d| d.enterable)
    };
    assert_eq!(enterable(&moved(false), READY), Some(false));
    let unbracketed = Prompt {
        bracketed: false,
        ..READY
    };
    assert_eq!(enterable(&moved(true), unbracketed), Some(false));
    // A path which pasting would change.
    for path in ["/a\nb", "/a\tb", "/a\u{202e}b"] {
        let mut session = moved(true);
        session.timeline.blocks[0].directory = Some(path.into());
        assert_eq!(enterable(&session, READY), Some(false), "{path:?}");
        assert_eq!(
            run_in(&session, RunIn::Original),
            Err(Unavailable::NoDirectoryChange)
        );
    }
    assert_eq!(
        run_in(&moved(false), RunIn::Original),
        Err(Unavailable::NoDirectoryChange)
    );
}

#[test]
fn only_the_original_directory_is_entered() {
    let session = moved(true);
    let planned = |directory: Option<&str>| {
        Ok(Run {
            command: "make test".to_owned(),
            directory: directory.map(str::to_owned),
        })
    };
    assert_eq!(run_in(&session, RunIn::Original), planned(Some("/work")));
    assert_eq!(run_in(&session, RunIn::Here), planned(None));
    // Already there: nothing to enter, whatever the shell can do.
    let mut session = moved(false);
    session.timeline.current.directory = Some("/work".into());
    assert_eq!(run_in(&session, RunIn::Original), planned(None));
}

#[test]
fn a_local_block_can_be_watched_at_any_time() {
    let mut session = one_block();
    let busy = Prompt {
        editing: false,
        ..READY
    };
    assert_eq!(
        watchable(&session.timeline, BlockId(0), READY),
        Ok("make test")
    );
    // The run itself waits for the prompt.
    assert_eq!(
        watchable(&session.timeline, BlockId(0), busy),
        Err(Unavailable::Refused(Refusal::NotAtPrompt))
    );
    session.timeline.blocks[0].host = Some("me@server".into());
    assert_eq!(
        watchable(&session.timeline, BlockId(0), READY),
        Err(Unavailable::Remote)
    );
    session.timeline.blocks[0].host = None;
    session.timeline.current.host = Some("me@server".into());
    assert_eq!(
        watchable(&session.timeline, BlockId(0), READY),
        Err(Unavailable::Remote)
    );
}

#[test]
fn watching_from_elsewhere_needs_a_shell_able_to_go_there() {
    assert_eq!(
        watchable(&moved(false).timeline, BlockId(0), READY),
        Err(Unavailable::NoDirectoryChange)
    );
    assert_eq!(
        watchable(&moved(true).timeline, BlockId(0), READY),
        Ok("make test")
    );
}

#[test]
fn a_watched_command_runs_in_the_directory_of_its_block() {
    let session = moved(true);
    let run = |directory: Option<&str>| {
        watched_run(
            &session.timeline,
            "make test",
            directory.map(Path::new),
            READY,
        )
        .map(|run| run.directory)
    };
    assert_eq!(run(Some("/work")), Ok(Some("/work".to_owned())));
    assert_eq!(run(Some("/home")), Ok(None));
    assert_eq!(run(None), Ok(None));
    assert_eq!(
        watched_run(
            &moved(false).timeline,
            "make test",
            Some(Path::new("/work")),
            READY
        ),
        Err(Unavailable::NoDirectoryChange)
    );
}
