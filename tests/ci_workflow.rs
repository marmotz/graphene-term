//! Checks invariants of `.github/workflows/ci.yml` that keep CI fast and are easy to regress.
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
        "/.github/workflows/ci.yml"
    ))
    .unwrap()
}

/// Returns the lines of the given top-level job, header excluded.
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
        .collect()
}

/// Returns the lines of the step named `name` inside the given job lines.
fn step_lines<'a>(job: &[&'a str], name: &str) -> Vec<&'a str> {
    let header = format!("- name: {name}");
    job.iter()
        .skip_while(|line| line.trim() != header)
        .enumerate()
        .take_while(|(index, line)| *index == 0 || !line.trim_start().starts_with("- "))
        .map(|(_, line)| *line)
        .collect()
}

const JOBS: [&str; 2] = ["check-linux", "check-macos"];

#[test]
fn ci_runs_on_develop_pushes_so_caches_are_shared_across_pull_requests() {
    let workflow = workflow();
    let push = workflow
        .lines()
        .skip_while(|line| *line != "  push:")
        .nth(1)
        .expect("ci.yml must be triggered on push");
    assert_eq!(push.trim(), "branches: [develop]");
}

#[test]
fn caches_are_only_saved_from_develop() {
    let workflow = workflow();
    for job in JOBS {
        let lines = job_lines(&workflow, job);
        assert!(
            lines
                .iter()
                .any(|line| line.trim().starts_with("- uses: Swatinem/rust-cache@")),
            "{job} must use Swatinem/rust-cache"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.trim() == "save-if: ${{ github.ref == 'refs/heads/develop' }}"),
            "{job} must only save its cache from develop: pull request caches are never shared"
        );
    }
}

#[test]
fn release_builds_are_skipped_in_pull_requests() {
    let workflow = workflow();
    for job in JOBS {
        let lines = job_lines(&workflow, job);
        let step = step_lines(&lines, "Release build");
        assert!(!step.is_empty(), "{job} must keep a release build step");
        assert!(
            step.iter()
                .any(|line| line.trim() == "if: github.event_name == 'push'"),
            "{job} must only run the release build on develop pushes"
        );
    }
}

#[test]
fn pull_requests_require_a_changeset_except_those_of_dependabot() {
    let workflow = workflow();
    let lines = job_lines(&workflow, "changeset");
    let condition: Vec<&str> = lines
        .iter()
        .skip_while(|line| line.trim() != "if: >-")
        .skip(1)
        .take(2)
        .map(|line| line.trim())
        .collect();
    assert_eq!(
        condition,
        [
            "github.event_name == 'pull_request' &&",
            "github.event.pull_request.user.login != 'dependabot[bot]'"
        ]
    );
    assert!(
        lines.iter().any(|line| line.trim() == "fetch-depth: 2"),
        "the first parent of the merge commit must be fetched"
    );
    let step = step_lines(&lines, "Require a changeset");
    assert!(
        step.iter()
            .any(|line| line.trim() == "run: node scripts/changeset.mjs check --base HEAD^1"),
        "the changesets must be compared with the base of the pull request"
    );
}

#[test]
fn the_site_is_tested_then_built_from_its_lock_file() {
    let workflow = workflow();
    let lines = job_lines(&workflow, "site");
    assert!(
        lines
            .iter()
            .any(|line| line.trim() == "working-directory: site")
    );
    let position = |name: &str| {
        let header = format!("- name: {name}");
        lines.iter().position(|line| line.trim() == header)
    };
    let (install, test, build) = (position("Install"), position("Test"), position("Build"));
    assert!(install.is_some() && install < test && test < build);
    for (name, command) in [
        ("Install", "run: npm ci"),
        ("Test", "run: npm test"),
        ("Build", "run: npm run build"),
    ] {
        assert!(
            step_lines(&lines, name)
                .iter()
                .any(|line| line.trim() == command),
            "the step {name} must run `{command}`"
        );
    }
}

/// The build of the site is what checks its links.
#[test]
fn the_build_of_the_site_checks_its_links() {
    let package = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/site/package.json"))
        .expect("site/package.json");
    let build = package
        .lines()
        .find(|line| line.trim().starts_with("\"build\":"))
        .expect("a build script");
    assert!(build.contains("npm run sync && astro build && npm run check-links"));
}

/// The test on a real tmux passes without running when tmux is not there.
#[test]
fn tmux_is_installed_before_the_tests() {
    let workflow = workflow();
    for job in JOBS {
        let lines = job_lines(&workflow, job);
        let step = |name: &str| {
            let header = format!("- name: {name}");
            lines.iter().position(|line| line.trim() == header)
        };
        let (install, test) = (step("Install tmux"), step("Test"));
        assert!(install.is_some() && install < test, "{job}");
        let install = step_lines(&lines, "Install tmux");
        assert!(
            install
                .iter()
                .any(|line| line.contains("install") && line.trim().ends_with("tmux")),
            "{job}"
        );
    }
}

#[test]
fn each_job_runs_only_for_the_areas_it_tests() {
    let workflow = workflow();
    for (job, output) in [
        ("site", "site"),
        ("check-linux", "linux"),
        ("check-macos", "macos"),
    ] {
        let lines = job_lines(&workflow, job);
        let condition = format!("if: needs.changes.outputs.{output} == 'true'");
        assert!(
            lines.iter().any(|line| line.trim() == "needs: changes"),
            "{job}"
        );
        assert!(lines.iter().any(|line| line.trim() == condition), "{job}");
    }
    let changes = job_lines(&workflow, "changes");
    assert!(changes.iter().any(|line| line.trim() == "fetch-depth: 2"));
    let step = step_lines(&changes, "Find the changed areas");
    for part in [
        "shell: bash",
        "diff --name-only --no-renames HEAD^1",
        "bash scripts/ci-scope.sh --all",
    ] {
        assert!(step.iter().any(|line| line.contains(part)), "{part}");
    }
}

/// The only required check: a job it does not need could fail without blocking.
#[test]
fn the_final_job_reports_every_tested_area() {
    let workflow = workflow();
    let lines = job_lines(&workflow, "ci-ok");
    for line in [
        "needs: [changes, site, check-linux, check-macos]",
        "if: always()",
        // Without always(), the step is skipped when a needed job failed.
        "if: always() && (contains(needs.*.result, 'failure') || contains(needs.*.result, 'cancelled'))",
        "run: exit 1",
    ] {
        assert!(lines.iter().any(|other| other.trim() == line), "{line}");
    }
}
