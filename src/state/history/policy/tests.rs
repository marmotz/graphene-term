use super::*;

fn candidate(command: &str) -> Candidate<'_> {
    Candidate {
        status: Status::Success,
        command,
        host: None,
        replayed: false,
    }
}

#[test]
fn a_finished_local_command_is_recorded() {
    for status in [Status::Success, Status::Failure(1), Status::Unknown] {
        let candidate = Candidate {
            status,
            ..candidate("ls")
        };
        assert!(recordable(&candidate), "{status:?}");
    }
}

#[test]
fn a_line_which_did_not_run_is_not_recorded() {
    for status in [Status::Empty, Status::Cancelled, Status::Running] {
        let candidate = Candidate {
            status,
            ..candidate("ls")
        };
        assert!(!recordable(&candidate), "{status:?}");
    }
}

#[test]
fn a_block_without_a_command_line_is_not_recorded() {
    assert!(!recordable(&candidate("")));
    assert!(!recordable(&candidate("  \n")));
}

#[test]
fn remote_and_replayed_blocks_are_not_recorded() {
    let remote = Candidate {
        host: Some("me@box"),
        ..candidate("ls")
    };
    assert!(!recordable(&remote));
    let replayed = Candidate {
        replayed: true,
        ..candidate("ls")
    };
    assert!(!recordable(&replayed));
}
