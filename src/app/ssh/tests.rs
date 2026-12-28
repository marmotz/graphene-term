use std::collections::BTreeMap;

use super::*;

fn request(pane: u64, id: u64, host: &str) -> SshModeRequest {
    SshModeRequest {
        pane: PaneId(pane),
        id,
        host: host.to_owned(),
        from: None,
    }
}

fn asking() -> SshConfig {
    SshConfig {
        integration: SshMode::Ask,
        hosts: BTreeMap::new(),
    }
}

fn next(requests: &mut ModeRequests, ssh: &SshConfig) -> Option<SshModeRequest> {
    let mut settled = Vec::new();
    let next = requests.next(ssh, |_| true, &mut settled);
    assert!(settled.is_empty(), "{settled:?}");
    next
}

#[test]
fn the_answer_follows_the_configuration() {
    let ssh = SshConfig {
        integration: SshMode::Cache,
        hosts: BTreeMap::from([
            ("deploy@prod".to_owned(), SshMode::Ephemeral),
            ("backup".to_owned(), SshMode::Off),
        ]),
    };
    let mut requests = ModeRequests::default();
    let mut answer = |host| requests.receive(&ssh, request(0, 42, host));
    assert_eq!(answer("a@b"), "\x1b]6973;42;cache\x1b\\");
    assert_eq!(answer("deploy@prod"), "\x1b]6973;42;ephemeral\x1b\\");
    assert_eq!(answer("root@backup"), "\x1b]6973;42;off\x1b\\");
    assert_eq!(next(&mut requests, &ssh), None);
}

#[test]
fn ask_answers_ask_then_the_choice_which_is_remembered() {
    let mut ssh = asking();
    let mut requests = ModeRequests::default();
    let text = requests.receive(&ssh, request(0, 1, "a@b"));
    assert_eq!(text, "\x1b]6973;1;ask\x1b\\");
    let shown = next(&mut requests, &ssh).unwrap();
    // Unanswered, it is asked again: another overlay may replace the dialog.
    assert_eq!(next(&mut requests, &ssh).as_ref(), Some(&shown));
    requests.answered(&shown);
    let (text, remembered) = settle(&mut ssh, &shown, Answer::Ssh(SshMode::Ephemeral));
    assert_eq!(text, "\x1b]6973;1;ephemeral\x1b\\");
    assert_eq!(remembered, Some(SshMode::Ephemeral));
    assert_eq!(ssh.mode_for("a@b"), SshMode::Ephemeral);
}

#[test]
fn escape_answers_off_and_remembers_nothing() {
    let mut ssh = asking();
    let (text, remembered) = settle(&mut ssh, &request(0, 3, "a@b"), Answer::Cancel);
    assert_eq!(text, "\x1b]6973;3;off\x1b\\");
    assert_eq!(remembered, None);
    assert_eq!(ssh, asking());
}

#[test]
fn requests_wait_their_turn_and_a_choice_settles_the_same_host() {
    let mut ssh = asking();
    let mut requests = ModeRequests::default();
    requests.receive(&ssh, request(0, 1, "a@b"));
    requests.receive(&ssh, request(1, 2, "a@b"));
    requests.receive(&ssh, request(2, 3, "c@d"));
    requests.receive(&ssh, request(3, 4, "e@f"));
    let first = next(&mut requests, &ssh).unwrap();
    assert_eq!(first.id, 1);
    requests.answered(&first);
    settle(&mut ssh, &first, Answer::Ssh(SshMode::Cache));
    let mut settled = Vec::new();
    // The pane of the third one is closed meanwhile.
    let shown = requests.next(&ssh, |pane| pane != PaneId(2), &mut settled);
    let shown = shown.unwrap();
    assert_eq!(shown.id, 4);
    requests.answered(&shown);
    assert_eq!(settled, [(PaneId(1), "\x1b]6973;2;cache\x1b\\".to_owned())]);
    assert_eq!(next(&mut requests, &ssh), None);
}
