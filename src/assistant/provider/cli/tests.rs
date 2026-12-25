use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

use super::*;
use crate::assistant::Message;

/// A directory of fake commands, removed with them.
pub struct Fakes(pub PathBuf);

impl Fakes {
    pub fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("graphene-fake-cli-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("directory");
        Self(path)
    }

    /// An executable shell script `name`.
    pub fn script(&self, name: &str, body: &str) -> PathBuf {
        let file = self.0.join(name);
        std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).expect("script");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("mode");
        file
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).expect("file")
    }
}

impl Drop for Fakes {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn lines(file: &Path, input: &str) -> (End, Vec<String>) {
    let mut seen = Vec::new();
    let end = run(file, &[], input, &Cancel::default(), &mut |line| {
        seen.push(line.to_owned());
        ControlFlow::Continue(())
    })
    .expect("run");
    (end, seen)
}

#[test]
fn a_name_is_looked_up_in_the_path_and_a_path_is_taken_as_is() {
    let fakes = Fakes::new("find");
    let file = fakes.script("tool", "");
    let path = fakes.0.as_os_str();
    assert_eq!(find(None, "tool", Some(path)), Ok(file.clone()));
    assert_eq!(find(Some("tool"), "other", Some(path)), Ok(file.clone()));
    let written = file.to_str().expect("utf-8");
    assert_eq!(find(Some(written), "other", None), Ok(file));
    assert_eq!(
        find(None, "absent", Some(path)),
        Err(Failure::NotFound("absent".to_owned()))
    );
    assert_eq!(
        find(Some("/no/tool"), "tool", Some(path)),
        Err(Failure::NotFound("/no/tool".to_owned()))
    );
}

#[test]
fn an_old_or_silent_command_is_refused() {
    let fakes = Fakes::new("version");
    let check = |body: &str, name: &str| {
        check_version(&fakes.script(name, body), [2, 1, 3], &Cancel::default())
    };
    assert_eq!(check("echo '2.1.3 (Claude Code)'", "same"), Ok(()));
    assert_eq!(check("echo 'codex-cli 3.0.0'", "newer"), Ok(()));
    assert_eq!(
        check("echo 2.1.2", "older"),
        Err(Failure::OldVersion {
            found: "2.1.2".to_owned(),
            needed: "2.1.3".to_owned()
        })
    );
    assert_eq!(
        check("echo broken >&2; exit 1", "broken"),
        Err(Failure::Command("broken".to_owned()))
    );
}

#[test]
fn the_input_goes_through_stdin_in_an_empty_directory_removed_after() {
    let fakes = Fakes::new("input");
    let file = fakes.script("tool", "pwd; ls -A | wc -l; cat; echo; touch left");
    let (end, seen) = lines(&file, "hello");
    assert!(matches!(end, End::Exited { success: true, .. }), "{end:?}");
    assert_eq!(seen[1].trim(), "0");
    assert_eq!(seen[2], "hello");
    assert!(!Path::new(&seen[0]).exists(), "{}", seen[0]);
}

#[test]
fn a_failing_command_tells_its_errors() {
    let fakes = Fakes::new("failing");
    let file = fakes.script("tool", "echo not logged in >&2; exit 2");
    let (end, seen) = lines(&file, "");
    assert!(seen.is_empty());
    assert_eq!(
        end,
        End::Exited {
            success: false,
            stderr: "not logged in\n".to_owned()
        }
    );
}

/// Whether the process `id` is gone, or only waits to be collected.
fn is_stopped(id: &str) -> bool {
    std::fs::read_to_string(format!("/proc/{}/stat", id.trim()))
        .map_or(true, |stat| stat.contains(") Z "))
}

#[test]
fn a_cancellation_stops_the_whole_group() {
    let fakes = Fakes::new("cancel");
    let file = fakes.script("tool", "sleep 30 & echo $!; wait");
    let cancel = Cancel::default();
    let started = Instant::now();
    let mut child = String::new();
    let end = run(&file, &[], "", &cancel, &mut |line| {
        child = line.to_owned();
        cancel.cancel();
        ControlFlow::Continue(())
    })
    .expect("run");
    assert_eq!(end, End::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(10));
    if cfg!(target_os = "linux") {
        while !is_stopped(&child) {
            assert!(started.elapsed() < Duration::from_secs(10), "still running");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn an_output_left_open_does_not_hold_the_request() {
    let fakes = Fakes::new("held");
    let file = fakes.script("tool", "sleep 30 & echo answer");
    let started = Instant::now();
    let (_, seen) = lines(&file, "");
    assert_eq!(seen, ["answer"]);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_history_is_one_text_ending_with_the_question() {
    let message = |role, content: &str| Message {
        role,
        content: content.to_owned(),
        images: Vec::new(),
    };
    let mut request = Request {
        session: uuid::Uuid::nil(),
        system: "system".to_owned(),
        messages: vec![message(Role::User, "first")],
    };
    assert_eq!(transcript(&request), "first");
    request.messages.push(message(Role::Assistant, "answer"));
    request.messages.push(message(Role::User, "second"));
    let text = transcript(&request);
    assert!(text.contains("User:\nfirst\n"), "{text}");
    assert!(text.contains("Assistant:\nanswer\n"), "{text}");
    assert!(text.ends_with("second"), "{text}");
    assert!(!text.contains("system"), "{text}");
}
