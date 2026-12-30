#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::process::Command;

#[test]
fn version_flag_prints_build_version_and_exits() {
    let output = Command::new(env!("CARGO_BIN_EXE_graphene"))
        .arg("--version")
        .output()
        .expect("run graphene --version");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf-8 output");
    assert_eq!(stdout, format!("graphene {}\n", env!("GRAPHENE_VERSION")));

    // The crate version, followed by the date of a development build.
    let version = env!("GRAPHENE_VERSION");
    let pkg = env!("CARGO_PKG_VERSION");
    if version != pkg {
        let timestamp = version
            .strip_prefix(&format!("{pkg}-dev."))
            .expect("dev version format");
        assert_eq!(timestamp.len(), 14);
        assert!(timestamp.bytes().all(|b| b.is_ascii_digit()));
    }
}

#[test]
fn help_flag_prints_the_options_on_the_standard_output() {
    let output = Command::new(env!("CARGO_BIN_EXE_graphene"))
        .arg("--help")
        .output()
        .expect("run graphene --help");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(
        stdout.starts_with("Usage: graphene [options]"),
        "{stdout:?}"
    );
    assert!(stdout.ends_with("Example: `graphene -E ls -la`.\n"));
    assert!(output.stderr.is_empty());
}

#[test]
fn an_unknown_argument_is_reported_on_the_standard_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_graphene"))
        .arg("--unknown")
        .output()
        .expect("run graphene --unknown");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "graphene: unknown argument '--unknown'; run 'graphene --help' for the options\n"
    );
}
