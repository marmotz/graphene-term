//! Checks the release profile of `Cargo.toml`: what every package and download is built with.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use toml::{Table, Value};

fn release_profile() -> Table {
    let manifest = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let manifest: Table = toml::from_str(&manifest).unwrap();
    manifest["profile"]["release"].as_table().unwrap().clone()
}

#[test]
fn release_builds_optimize_the_whole_program() {
    let profile = release_profile();

    assert_eq!(profile.get("lto"), Some(&Value::from("fat")));
    assert_eq!(profile.get("codegen-units"), Some(&Value::from(1)));
}

#[test]
fn release_builds_keep_the_function_names_of_error_traces() {
    let profile = release_profile();

    // "symbols" (or `true`) would leave backtraces and crash reports without names.
    assert_eq!(profile.get("strip"), Some(&Value::from("debuginfo")));
}
