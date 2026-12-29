use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use super::*;

fn candidate(command: &str) -> Candidate<'_> {
    Candidate {
        status: Status::Success,
        command,
        replayed: false,
        timed: false,
        known_pane: false,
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
fn a_replayed_block_needs_its_shell_time_and_a_known_pane() {
    for (timed, known_pane, expected) in [
        (true, true, true),
        (false, true, false),
        (true, false, false),
        (false, false, false),
    ] {
        let replayed = Candidate {
            replayed: true,
            timed,
            known_pane,
            ..candidate("ls")
        };
        assert_eq!(recordable(&replayed), expected, "{timed} {known_pane}");
    }
}

#[test]
fn a_replayed_block_is_new_only_after_the_activation_the_erasure_and_the_age_limit() {
    let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
    let admitted = |started, activated: Option<u64>, erased: Option<u64>| {
        replay_admitted(at(started), activated.map(at), erased.map(at), at(10))
    };

    assert!(admitted(100, Some(50), None));
    assert!(admitted(100, Some(50), Some(99)));
    assert!(!admitted(50, Some(50), None));
    assert!(!admitted(40, Some(50), None));
    assert!(!admitted(100, Some(50), Some(100)));
    assert!(!admitted(100, Some(50), Some(200)));
    assert!(!admitted(100, None, None));
    // Old enough to have been purged.
    assert!(!admitted(10, Some(5), None));
}

fn rules(hosts: &[&str], commands: &[&str], directories: &[&str]) -> HistoryConfig {
    let owned = |list: &[&str]| list.iter().map(|&entry| entry.to_owned()).collect();
    HistoryConfig {
        hosts: owned(hosts),
        exclude_commands: owned(commands),
        exclude_directories: owned(directories),
        ..HistoryConfig::default()
    }
}

fn lets(rules: &HistoryConfig, command: &str, directory: Option<&str>, host: Option<&str>) -> bool {
    let home = Some(Path::new("/home/me"));
    admitted(rules, command, directory.map(Path::new), host, home)
}

#[test]
fn only_local_commands_are_admitted_by_default() {
    let rules = HistoryConfig::default();

    assert!(lets(&rules, "ssh me@box", Some("/tmp"), None));
    assert!(lets(&rules, "ls", None, None));
    assert!(!lets(&rules, "ls", None, Some("me@box")));
}

#[test]
fn a_listed_host_is_admitted_as_written() {
    let rules = rules(&["me@box"], &[], &[]);

    assert!(lets(&rules, "ls", None, Some("me@box")));
    for host in ["root@box", "me@box.example.org", "me@BOX", "box"] {
        assert!(!lets(&rules, "ls", None, Some(host)), "{host}");
    }
}

#[test]
fn a_star_stands_for_any_text_of_an_excluded_command() {
    let cases = [
        ("ssh *", "ssh me@box", false),
        ("ssh *", "  ssh box uptime ", false),
        ("ssh *", "ssh", true),
        ("ssh *", "sudo ssh box", true),
        ("ssh", "ssh", false),
        ("ssh", "ssh box", true),
        ("*", "anything", false),
        ("*--password*", "mysql --password=x db", false),
        ("*--password*", "mysql -p db", true),
        ("vault * secret/*", "vault kv get secret/api", false),
        ("vault * secret/*", "vault kv get public/api", true),
        ("a*a", "a", true),
        ("a*a", "aa", false),
        ("*ab*ab", "ab", true),
        ("*ab*ab", "abab", false),
        ("export *", "export A=1\nexport B=2", false),
        ("ls ?", "ls a", true),
    ];
    for (pattern, command, admitted) in cases {
        let rules = rules(&[], &[pattern], &[]);
        assert_eq!(
            lets(&rules, command, None, None),
            admitted,
            "{pattern:?} on {command:?}"
        );
    }
}

#[test]
fn an_excluded_directory_covers_its_subfolders() {
    let rules = rules(&["me@box"], &[], &["~/private", "/srv/secret/"]);

    for directory in [
        "/home/me/private",
        "/home/me/private/keys",
        "/srv/secret",
        "/srv/secret/a/b",
    ] {
        assert!(!lets(&rules, "ls", Some(directory), None), "{directory}");
        // A directory of a listed host too.
        assert!(!lets(&rules, "ls", Some(directory), Some("me@box")));
    }
    for directory in [
        "/home/me",
        "/home/me/private-not",
        "/srv",
        "/home/you/private",
    ] {
        assert!(lets(&rules, "ls", Some(directory), None), "{directory}");
    }
    assert!(lets(&rules, "ls", None, None));
}
