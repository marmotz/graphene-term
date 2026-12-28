//! Checks that the workflows reference every action by commit SHA: a tag can be moved to
//! another commit, which would then run with the permissions of the workflow.
//! Also checks that Dependabot keeps these SHAs up to date.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::fs;

const SHA: &str = "3d3c42e5aac5ba805825da76410c181273ba90b1";

/// Returns the line number (from 1) and the content of each `uses:` that is not pinned.
fn unpinned_uses(workflow: &str) -> Vec<(usize, String)> {
    workflow
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let line = line.trim();
            let step = line.strip_prefix("- ").unwrap_or(line).trim_start();
            let reference = step.strip_prefix("uses:")?.trim();
            (!is_local(reference) && !is_pinned(reference)).then(|| (index + 1, line.to_string()))
        })
        .collect()
}

/// A local action is versioned with the repository.
fn is_local(reference: &str) -> bool {
    reference.starts_with("./")
}

/// Whether the reference reads `<owner>/<repo>[/<path>]@<40 hex> # v<X.Y.Z>`.
fn is_pinned(reference: &str) -> bool {
    let Some((action, version)) = reference.split_once(" # v") else {
        return false;
    };
    let Some((name, sha)) = action.trim_end().split_once('@') else {
        return false;
    };
    let name: Vec<&str> = name.split('/').collect();
    let version: Vec<&str> = version.split('.').collect();
    name.len() >= 2
        && name.iter().all(|part| !part.is_empty())
        && sha.len() == 40
        && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
        && version.len() == 3
        && version
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[test]
fn a_full_sha_with_its_version_is_accepted() {
    let workflow = format!(
        "steps:\n  - uses: actions/checkout@{SHA} # v7.0.1\n  - name: Cache\n    \
         uses: actions/cache/restore@{SHA} # v6.1.0\n"
    );
    assert_eq!(unpinned_uses(&workflow), []);
}

#[test]
fn a_local_action_is_accepted() {
    assert_eq!(unpinned_uses("- uses: ./.github/actions/setup\n"), []);
}

#[test]
fn a_tag_is_rejected_with_its_line() {
    let workflow = "steps:\n  - uses: actions/checkout@v7\n  - name: Cache\n    \
                    uses: actions/cache@v6 # v6.1.0\n";
    assert_eq!(
        unpinned_uses(workflow),
        [
            (2, "- uses: actions/checkout@v7".to_string()),
            (4, "uses: actions/cache@v6 # v6.1.0".to_string()),
        ]
    );
}

#[test]
fn a_short_sha_is_rejected() {
    let workflow = format!("- uses: actions/checkout@{} # v7.0.1\n", &SHA[..7]);
    assert_eq!(unpinned_uses(&workflow).len(), 1);
}

#[test]
fn a_sha_without_its_exact_version_is_rejected() {
    for comment in ["", " # v7", " # main"] {
        let workflow = format!("- uses: actions/checkout@{SHA}{comment}\n");
        assert_eq!(unpinned_uses(&workflow).len(), 1, "{workflow}");
    }
}

#[test]
fn every_workflow_pins_its_actions() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows");
    let mut checked = 0;
    let mut errors = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|extension| extension == "yml" || extension == "yaml")
        {
            continue;
        }
        checked += 1;
        let file = path.file_name().unwrap().to_string_lossy();
        for (line, content) in unpinned_uses(&fs::read_to_string(&path).unwrap()) {
            errors.push(format!(".github/workflows/{file}:{line}: {content}"));
        }
    }
    errors.sort();
    assert!(checked > 0, "no workflow found in {directory}");
    assert!(
        errors.is_empty(),
        "actions must be pinned as `<owner>/<repo>@<full commit SHA> # vX.Y.Z`:\n{}",
        errors.join("\n")
    );
}

#[test]
fn dependabot_updates_the_packages_of_the_site_weekly() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/dependabot.yml");
    let config = fs::read_to_string(path).unwrap();
    let entry: Vec<&str> = config
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "- package-ecosystem: npm")
        .skip(1)
        .take_while(|line| !line.starts_with("- package-ecosystem:"))
        .collect();
    for expected in ["directory: /site", "interval: weekly", "prefix: build"] {
        assert!(entry.contains(&expected), "missing `{expected}`:\n{config}");
    }
}

#[test]
fn dependabot_updates_each_action_weekly() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/dependabot.yml");
    let config = fs::read_to_string(path).unwrap();
    let lines: Vec<&str> = config.lines().map(str::trim).collect();
    for expected in [
        "version: 2",
        "- package-ecosystem: github-actions",
        "directory: /",
        "interval: weekly",
        "prefix: ci",
    ] {
        assert!(lines.contains(&expected), "missing `{expected}`:\n{config}");
    }
    // One pull request per action, on the default branch.
    for unexpected in ["groups:", "target-branch:"] {
        assert!(
            !lines.iter().any(|line| line.starts_with(unexpected)),
            "unexpected `{unexpected}`:\n{config}"
        );
    }
}
