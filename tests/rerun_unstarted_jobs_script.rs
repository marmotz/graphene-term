//! Runs `scripts/rerun-unstarted-jobs.sh` with a stand-in for gh, which answers from
//! files and records the reruns, and checks the workflow that calls it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const NOT_ACQUIRED: &str =
    "The job was not acquired by Runner of type hosted even after multiple attempts";

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    /// A run whose failed jobs carry the given annotations.
    fn new(annotations: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-rerun-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(dir.join("bin")).unwrap();
        let mut jobs = String::new();
        for (job, annotation) in annotations.iter().enumerate() {
            jobs.push_str(&format!("{job}\n"));
            fs::write(dir.join(format!("annotation-{job}")), annotation).unwrap();
        }
        fs::write(dir.join("jobs"), jobs).unwrap();
        let gh = dir.join("bin/gh");
        fs::write(
            &gh,
            r#"#!/bin/sh
dir=$(dirname "$0")/..
case "$*" in
    *"--method POST"*) echo "$*" >> "$dir/reruns" ;;
    */annotations*) job=${2#*check-runs/}; cat "$dir/annotation-${job%/annotations}" ;;
    */jobs*) echo "$*" > "$dir/listing"; cat "$dir/jobs" ;;
    *) exit 1 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        Self { dir }
    }

    fn run(&self, attempt: u32) -> Output {
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let output = Command::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/scripts/rerun-unstarted-jobs.sh"
        ))
        .env("PATH", path)
        .env("GH_REPO", "owner/name")
        .env("RUN_ID", "42")
        .env("RUN_ATTEMPT", attempt.to_string())
        .output()
        .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn reruns(&self) -> String {
        fs::read_to_string(self.dir.join("reruns")).unwrap_or_default()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn jobs_that_never_got_a_runner_are_rerun_up_to_the_third_time() {
    for attempt in [1, 3] {
        let sandbox = Sandbox::new(&[NOT_ACQUIRED, NOT_ACQUIRED]);

        sandbox.run(attempt);

        assert_eq!(
            sandbox.reruns(),
            "api --method POST repos/owner/name/actions/runs/42/rerun-failed-jobs\n"
        );
        // The job which only reports the others is ignored: it fails with any job it
        // needs, so counted, it would forbid every rerun.
        let listing = fs::read_to_string(sandbox.dir.join("listing")).unwrap();
        assert!(listing.contains(r#"select(.name != "ci-ok")"#), "{listing}");
    }
}

#[test]
fn a_run_that_should_not_be_rerun_is_left_as_it_is() {
    for (annotations, attempt) in [
        // The fourth attempt is the last.
        (&[NOT_ACQUIRED][..], 4),
        // Another failure or a cancellation.
        (&[NOT_ACQUIRED, "Process completed with exit code 101."], 1),
        (&[NOT_ACQUIRED, "The run was canceled by @someone."], 1),
        (&[NOT_ACQUIRED, ""], 1),
        // No failed job.
        (&[], 1),
    ] {
        let sandbox = Sandbox::new(annotations);

        sandbox.run(attempt);

        assert_eq!(sandbox.reruns(), "", "{annotations:?}, attempt {attempt}");
    }
}

#[test]
fn the_workflow_watches_ci_without_running_its_code() {
    let workflow = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/rerun-unstarted-jobs.yml"
    ))
    .unwrap();

    assert!(workflow.contains("    workflows: [CI]\n    types: [completed]\n"));
    assert!(workflow.contains("      actions: write\n      checks: read\n"));
    assert!(workflow.contains("run: scripts/rerun-unstarted-jobs.sh"));
    // Checking out the head of the run would give its code the write token.
    assert!(!workflow.contains("ref:"));
}
