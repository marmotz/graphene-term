//! Checks invariants of the dependency audit: what `deny.toml` blocks and only reports,
//! that every exception is justified, and how `dependency-audit.yml` runs it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::fs;

use toml::{Table, Value};

fn deny_config() -> Table {
    fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/deny.toml"))
        .unwrap()
        .parse()
        .unwrap()
}

/// Returns the string at `section.key`, or an empty one when it is missing: the defaults of
/// cargo-deny are looser than the policy, so every level must be written.
fn level<'a>(config: &'a Table, section: &str, key: &str) -> &'a str {
    config
        .get(section)
        .and_then(|section| section.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn strings<'a>(config: &'a Table, section: &str, key: &str) -> Vec<&'a str> {
    config[section][key]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect()
}

/// Returns the entries of `advisories.ignore` without a written justification.
fn unjustified_exceptions(config: &Table) -> Vec<String> {
    config
        .get("advisories")
        .and_then(|advisories| advisories.get("ignore"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| {
            entry
                .get("reason")
                .and_then(Value::as_str)
                .is_none_or(|reason| reason.trim().is_empty())
        })
        .map(Value::to_string)
        .collect()
}

fn unjustified_count(config: &str) -> usize {
    unjustified_exceptions(&config.parse().unwrap()).len()
}

#[test]
fn an_exception_with_a_reason_is_justified() {
    assert_eq!(
        unjustified_count(
            r#"
            [advisories]
            ignore = [
                { id = "RUSTSEC-2026-0001", reason = "Not reachable, waiting for 1.2." },
                { crate = "name@1.0.0", reason = "Yanked by mistake." },
            ]
            "#
        ),
        0
    );
    assert_eq!(unjustified_count("[advisories]\nignore = []"), 0);
}

#[test]
fn a_bare_advisory_id_is_not_justified() {
    assert_eq!(
        unjustified_count("[advisories]\nignore = [\"RUSTSEC-2026-0001\"]"),
        1
    );
}

#[test]
fn an_exception_with_a_missing_or_empty_reason_is_not_justified() {
    assert_eq!(
        unjustified_count(
            r#"
            [advisories]
            ignore = [
                { id = "RUSTSEC-2026-0001" },
                { id = "RUSTSEC-2026-0002", reason = "" },
                { id = "RUSTSEC-2026-0003", reason = "  " },
            ]
            "#
        ),
        3
    );
}

#[test]
fn every_exception_of_the_audit_is_justified() {
    let unjustified = unjustified_exceptions(&deny_config());
    assert!(
        unjustified.is_empty(),
        "add a `reason` to these entries of deny.toml: {unjustified:?}"
    );
}

#[test]
fn advisories_and_unknown_sources_block_but_duplicates_only_warn() {
    let config = deny_config();
    for (section, key, expected) in [
        ("advisories", "yanked", "deny"),
        ("advisories", "unmaintained", "all"),
        ("advisories", "unsound", "all"),
        ("bans", "multiple-versions", "warn"),
        ("sources", "unknown-registry", "deny"),
        ("sources", "unknown-git", "deny"),
    ] {
        assert_eq!(level(&config, section, key), expected, "{section}.{key}");
    }
}

#[test]
fn no_gpl_family_license_is_allowed() {
    let config = deny_config();
    let allowed = strings(&config, "licenses", "allow");
    assert!(!allowed.is_empty());
    for license in allowed {
        // Also matches LGPL and AGPL.
        assert!(!license.contains("GPL"), "{license} must not be allowed");
    }
}

#[test]
fn the_audit_covers_exactly_the_released_platforms() {
    let config = deny_config();
    let mut targets = strings(&config, "graph", "targets");
    targets.sort_unstable();
    assert_eq!(
        targets,
        [
            "aarch64-apple-darwin",
            "x86_64-apple-darwin",
            "x86_64-unknown-linux-gnu",
        ]
    );
}

fn workflow() -> String {
    fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/dependency-audit.yml"
    ))
    .unwrap()
}

/// Blank and comment lines carry no setting.
fn is_code(line: &str) -> bool {
    !line.is_empty() && !line.starts_with('#')
}

/// Returns the trimmed lines of the top-level block `key` (e.g. `on`, `jobs`), header
/// excluded.
fn block_lines<'a>(workflow: &'a str, key: &str) -> Vec<&'a str> {
    let header = format!("{key}:");
    workflow
        .lines()
        .skip_while(|line| line.trim_end() != header)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' ') || line.starts_with('#'))
        .map(str::trim)
        .filter(|line| is_code(line))
        .collect()
}

/// Returns the trimmed lines of the given job, header excluded.
fn job_lines<'a>(workflow: &'a str, job: &str) -> Vec<&'a str> {
    let header = format!("  {job}:");
    workflow
        .lines()
        .skip_while(|line| *line != header)
        .skip(1)
        // A new job starts with exactly two spaces of indentation.
        .take_while(|line| !(line.starts_with("  ") && !line.starts_with("   ")))
        .map(str::trim)
        .filter(|line| is_code(line))
        .collect()
}

/// Returns the trimmed lines of the step named `name` inside the given job lines.
fn step_lines<'a>(job: &[&'a str], name: &str) -> Vec<&'a str> {
    let header = format!("- name: {name}");
    job.iter()
        .skip_while(|line| **line != header)
        .enumerate()
        .take_while(|(index, line)| *index == 0 || !line.starts_with("- "))
        .map(|(_, line)| *line)
        .collect()
}

#[test]
fn the_audit_runs_on_pull_requests_develop_and_every_week() {
    let workflow = workflow();
    let on = block_lines(&workflow, "on");
    for event in ["pull_request:", "push:"] {
        let branches = on.iter().skip_while(|line| **line != event).nth(1);
        assert_eq!(branches, Some(&"branches: [develop]"), "{event}");
    }
    let cron = on.iter().skip_while(|line| **line != "schedule:").nth(1);
    assert!(
        cron.is_some_and(|line| line.starts_with("- cron: ")),
        "the audit must be scheduled"
    );
}

#[test]
fn a_develop_push_does_not_cancel_a_pending_weekly_run() {
    let workflow = workflow();
    let group = block_lines(&workflow, "concurrency")
        .into_iter()
        .find(|line| line.starts_with("group: "))
        .expect("the workflow must set a concurrency group");
    assert!(group.contains("github.event_name"), "{group}");
}

#[test]
fn only_the_issue_job_can_write() {
    let workflow = workflow();
    assert_eq!(block_lines(&workflow, "permissions"), ["contents: read"]);
    assert!(!job_lines(&workflow, "audit").contains(&"permissions:"));
    let open_issue = job_lines(&workflow, "open-issue");
    let permissions: Vec<&str> = open_issue
        .iter()
        .skip_while(|line| **line != "permissions:")
        .skip(1)
        .take_while(|line| !line.ends_with(':'))
        .copied()
        .collect();
    assert_eq!(permissions, ["issues: write"]);
    let writes = workflow
        .lines()
        .filter(|line| line.contains(": write"))
        .count();
    assert_eq!(writes, 1, "only open-issue may have a write permission");
}

#[test]
fn an_issue_is_only_opened_when_the_weekly_audit_fails() {
    let workflow = workflow();
    const CONDITION: &str = "if: failure() && github.event_name == 'schedule'";
    let open_issue = job_lines(&workflow, "open-issue");
    assert!(open_issue.contains(&"needs: audit"));
    assert!(open_issue.contains(&CONDITION));
    let audit = job_lines(&workflow, "audit");
    let upload = audit
        .iter()
        .skip_while(|line| !line.starts_with("- uses: actions/upload-artifact@"))
        .nth(1);
    assert_eq!(
        upload,
        Some(&CONDITION),
        "the report is only kept for the issue"
    );
}

#[test]
fn cargo_deny_is_verified_and_its_failure_is_not_hidden_by_tee() {
    let workflow = workflow();
    let audit = job_lines(&workflow, "audit");
    let install = step_lines(&audit, "Install cargo-deny");
    assert!(
        install
            .iter()
            .any(|line| line.contains("| sha256sum --check --strict")),
        "the downloaded archive must be checked against its SHA256"
    );
    let run = step_lines(&audit, "Audit dependencies");
    assert_eq!(
        &run[2..],
        [
            "set -o pipefail",
            "cargo deny --color never --locked check 2>&1 | tee \"$RUNNER_TEMP/deny-report.txt\"",
        ]
    );
    let report = step_lines(&audit, "Report");
    assert!(
        report.contains(&"if: always()"),
        "the warnings must reach the job summary"
    );
}
