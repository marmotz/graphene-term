//! Runs `scripts/ci-scope.sh`, which tells the jobs of CI that a change needs.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::io::Write;
use std::process::{Command, Stdio};

/// The jobs asked for the changed `paths`, as `[linux, macos, site]`.
fn scope(args: &[&str], paths: &[&str]) -> [bool; 3] {
    let mut child = Command::new("bash")
        .arg("scripts/ci-scope.sh")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for path in paths {
        writeln!(stdin, "{path}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    ["linux", "macos", "site"].map(|name| {
        if lines.contains(&format!("{name}=true").as_str()) {
            true
        } else {
            assert!(lines.contains(&format!("{name}=false").as_str()), "{text}");
            false
        }
    })
}

const NONE: [bool; 3] = [false, false, false];
const ALL: [bool; 3] = [true, true, true];
const APP: [bool; 3] = [true, true, false];
const SITE: [bool; 3] = [false, false, true];
const LINUX_AND_SITE: [bool; 3] = [true, false, true];

#[test]
fn each_path_asks_for_the_jobs_that_test_it() {
    for (path, expected) in [
        ("backlog/todo.md", NONE),
        (".changeset/fix-it.toml", NONE),
        ("site/src/content/landing/en.yaml", SITE),
        ("site/package.json", LINUX_AND_SITE),
        ("docs/fr/themes.md", LINUX_AND_SITE),
        ("docs/dev/development.md", LINUX_AND_SITE),
        ("src/main.rs", APP),
        ("README.md", APP),
        ("changelog.toml", APP),
        ("Cargo.toml", ALL),
        ("packaging/graphene.svg", ALL),
        (".github/workflows/ci.yml", ALL),
    ] {
        assert_eq!(scope(&[], &[path]), expected, "{path}");
    }
}

#[test]
fn the_areas_of_a_change_add_up() {
    assert_eq!(scope(&[], &["site/a.mjs", "src/main.rs"]), ALL);
    assert_eq!(scope(&[], &["backlog/todo.md", "site/a.mjs"]), SITE);
}

#[test]
fn everything_runs_on_demand_or_without_any_path() {
    assert_eq!(scope(&["--all"], &[]), ALL);
    assert_eq!(scope(&[], &[]), ALL);
}
