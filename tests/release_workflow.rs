//! Checks invariants of `.github/workflows/release.yml` that are easy to regress.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::fs;

fn workflow() -> String {
    fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/release.yml"
    ))
    .unwrap()
}

/// Returns the lines of the given top-level job, trimmed, header excluded.
fn job_lines<'a>(workflow: &'a str, job: &str) -> Vec<&'a str> {
    let header = format!("  {job}:");
    workflow
        .lines()
        .skip_while(|line| *line != header)
        .skip(1)
        // A new top-level job starts with exactly two spaces of indentation.
        .take_while(|line| {
            !(line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':'))
        })
        .map(str::trim)
        .collect()
}

/// Returns the `runs-on` value of the given top-level job.
fn job_runner(workflow: &str, job: &str) -> Option<String> {
    let header = format!("  {job}:");
    let mut in_job = false;
    for line in workflow.lines() {
        if line == header {
            in_job = true;
            continue;
        }
        if in_job {
            // A new top-level job starts with exactly two spaces of indentation.
            if line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':')
            {
                return None;
            }
            if let Some(value) = line.trim().strip_prefix("runs-on:") {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

#[test]
fn linux_release_is_built_on_a_pinned_ubuntu_with_an_old_enough_glibc() {
    let workflow = workflow();

    let runner = job_runner(&workflow, "linux").expect("linux job must declare runs-on");
    assert_eq!(
        runner, "ubuntu-24.04",
        "Linux release binaries must be built on ubuntu-24.04 (glibc 2.39) so they run on \
         Debian 13 and similar distributions; ubuntu-latest moved to glibc 2.43"
    );
}

#[test]
fn a_version_without_changelog_is_rejected_before_the_builds() {
    let workflow = workflow();
    let guard = job_lines(&workflow, "guard");
    let position = |expected: &str| guard.iter().position(|line| *line == expected);
    let notes = position("node scripts/changeset.mjs notes \"$version\" > /dev/null")
        .expect("guard must check that the changelog has the version");
    let output = position("echo \"tag=$GITHUB_REF_NAME\" >> \"$GITHUB_OUTPUT\"").unwrap();
    assert!(notes < output);
    for job in ["linux", "macos"] {
        assert!(job_lines(&workflow, job).contains(&"needs: guard"), "{job}");
    }
}

#[test]
fn release_notes_come_from_the_changelog() {
    let workflow = workflow();
    let publish = job_lines(&workflow, "publish");
    let position = |expected: &str| publish.iter().position(|line| *line == expected);
    let notes = position(
        "run: node scripts/changeset.mjs notes \"${TAG#v}\" > \"$RUNNER_TEMP/release-notes.md\"",
    )
    .expect("publish must extract the notes of the tag from the changelog");
    let create = position("--notes-file \"$RUNNER_TEMP/release-notes.md\"")
        .expect("publish must create the release with these notes");
    assert!(notes < create);
}
