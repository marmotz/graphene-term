//! Checks invariants of `.github/workflows/fuzz.yml`. The repository is public: nothing
//! about a failure may show in the logs, the artifacts or the caches.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::fs;

fn repository_file(path: &str) -> String {
    fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The workflow without its comment lines.
fn workflow() -> String {
    repository_file(".github/workflows/fuzz.yml")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// The steps of the only job, each with all its lines.
fn steps(workflow: &str) -> Vec<String> {
    let (_, steps) = workflow.split_once("    steps:\n").unwrap();
    steps
        .split("\n      - ")
        .map(|step| step.trim().to_string())
        .collect()
}

fn step_containing(steps: &[String], text: &str) -> (usize, String) {
    let index = steps
        .iter()
        .position(|step| step.contains(text))
        .unwrap_or_else(|| panic!("no step with `{text}`"));
    (index, steps[index].clone())
}

#[test]
fn every_fuzz_target_runs_weekly_and_on_demand() {
    let workflow = workflow();
    let manifest = repository_file("fuzz/Cargo.toml");
    let targets: Vec<&str> = manifest
        .split("[[bin]]")
        .skip(1)
        .filter_map(|bin| bin.split('"').nth(1))
        .collect();

    assert!(workflow.contains(&format!("target: [{}]\n", targets.join(", "))));
    assert!(workflow.contains("fail-fast: false"));
    assert!(workflow.contains("  schedule:\n    - cron:"));
    assert!(workflow.contains("  workflow_dispatch:"));
    assert!(workflow.contains("permissions:\n  contents: read\n"));
}

#[test]
fn the_tools_are_pinned() {
    let workflow = workflow();

    assert!(workflow.contains("CARGO_FUZZ_VERSION: 0.13.2\n"));
    assert!(workflow.contains("--version \"$CARGO_FUZZ_VERSION\" --locked"));
    let nightly = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("NIGHTLY: nightly-"))
        .expect("the nightly toolchain must be a dated one");
    assert_eq!(nightly.len(), "YYYY-MM-DD".len(), "{nightly}");
}

#[test]
fn the_output_of_the_fuzzer_only_goes_to_a_file() {
    let workflow = workflow();
    let steps = steps(&workflow);
    let (build, _) = step_containing(&steps, "fuzz build");
    let (run, fuzz) = step_containing(&steps, "fuzz run \"$TARGET\"");

    assert!(build < run, "a build error must show, in a step of its own");
    assert!(fuzz.contains("> \"$RUNNER_TEMP/fuzz.log\" 2>&1; then"));
    assert!(fuzz.contains("-max_total_time=600 -max_len=65536"));
    for line in fuzz.lines() {
        let line = line.trim();
        assert!(
            !["cat ", "tail ", "head ", "tee "]
                .iter()
                .any(|command| line.starts_with(command) || line.contains(&format!("| {command}"))),
            "{line}"
        );
    }
}

#[test]
fn nothing_is_uploaded_and_the_corpus_is_only_saved_on_success() {
    let workflow = workflow();
    let steps = steps(&workflow);

    assert!(!workflow.contains("upload-artifact"));
    assert!(!workflow.contains("GITHUB_STEP_SUMMARY"));
    assert!(!workflow.contains("continue-on-error"));
    // `actions/cache` itself would save on its own: only its two halves are used.
    assert!(!workflow.contains("uses: actions/cache@"));
    let (_, save) = step_containing(&steps, "uses: actions/cache/save@");
    assert!(save.contains("\n        if: success()\n"), "{save}");
    for line in workflow.lines() {
        let line = line.trim();
        if line.starts_with("path:") {
            assert_eq!(line, "path: fuzz/corpus/${{ matrix.target }}");
        }
    }
}

#[test]
fn only_the_report_step_sees_the_secrets() {
    let workflow = workflow();
    let steps = steps(&workflow);
    let (_, report) = step_containing(&steps, "scripts/send-fuzz-report.sh");

    for secret in [
        "FUZZ_SMTP_URL",
        "FUZZ_SMTP_USER",
        "FUZZ_SMTP_PASSWORD",
        "FUZZ_REPORT_TO",
    ] {
        assert!(report.contains(&format!("{secret}: ${{{{ secrets.{secret} }}}}")));
    }
    assert_eq!(report.matches("secrets.").count(), 4);
    assert_eq!(workflow.matches("secrets.").count(), 4);
    assert!(report.contains("if: failure() && steps.fuzz.outcome == 'failure'"));
}
