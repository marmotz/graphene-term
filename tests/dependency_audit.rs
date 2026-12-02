//! Checks invariants of the dependency audit (`deny.toml`): what blocks, what is only
//! reported, and that every exception is justified.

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
