//! Checks the build profiles of `Cargo.toml`. What the release workflow adds for the
//! published binaries is checked in `release_workflow.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use toml::{Table, Value};

fn profile(name: &str) -> Table {
    let manifest = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let manifest: Table = toml::from_str(&manifest).unwrap();
    manifest["profile"][name].as_table().unwrap().clone()
}

#[test]
fn release_builds_are_quick_to_rebuild_and_keep_function_names() {
    let profile = profile("release");

    // Each of the first two makes every rebuild take minutes.
    assert_eq!(profile.get("lto"), None);
    assert_eq!(profile.get("codegen-units"), None);
    assert_eq!(profile.get("incremental"), Some(&Value::from(true)));

    // "symbols" (or `true`) would leave backtraces and crash reports without names.
    assert_eq!(profile.get("strip"), Some(&Value::from("debuginfo")));
}

#[test]
fn benchmarks_measure_the_published_optimizations() {
    let profile = profile("bench");

    assert_eq!(profile.get("lto"), Some(&Value::from("fat")));
    assert_eq!(profile.get("codegen-units"), Some(&Value::from(1)));
    assert_eq!(profile.get("incremental"), Some(&Value::from(false)));
}
