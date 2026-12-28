//! Runs `scripts/send-fuzz-report.sh` with a stand-in for curl, which records its
//! arguments: no mail is sent.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const TRACE: &str = "PRIVATE-TRACE";
const PASSWORD: &str = "PRIVATE-PASSWORD";

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    /// A log, one failing input, and a `curl` that answers with `status` after printing
    /// what a server could quote.
    fn new(status: u8) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-fuzz-report-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("artifacts")).unwrap();
        fs::write(dir.join("fuzz.log"), format!("{TRACE}\n")).unwrap();
        fs::write(dir.join("artifacts/crash-0123"), b"input").unwrap();
        let curl = dir.join("bin/curl");
        fs::write(
            &curl,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\necho {TRACE}\necho {TRACE} >&2\n\
                 exit {status}\n",
                dir.join("curl-arguments").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
        Self { dir }
    }

    /// Runs the script with the four secrets, then `overrides` applied to them.
    fn run(&self, overrides: &[(&str, &str)]) -> Output {
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/scripts/send-fuzz-report.sh"
        ))
        .arg("sixel")
        .arg(self.dir.join("fuzz.log"))
        .arg(self.dir.join("artifacts"))
        .env("PATH", path)
        .env("FUZZ_SMTP_URL", "smtp://mail.invalid:587")
        .env("FUZZ_SMTP_USER", "sender@example.test")
        .env("FUZZ_SMTP_PASSWORD", PASSWORD)
        .env("FUZZ_REPORT_TO", "maintainer@example.test")
        .envs(overrides.iter().copied())
        .output()
        .unwrap()
    }

    /// The arguments curl was given, if it ran.
    fn curl_arguments(&self) -> Option<String> {
        fs::read_to_string(self.dir.join("curl-arguments")).ok()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn the_report_is_sent_over_tls_with_the_failing_input() {
    let sandbox = Sandbox::new(0);

    let output = sandbox.run(&[]);

    let printed = printed(&output);
    assert!(output.status.success(), "{printed}");
    assert!(!printed.contains(TRACE), "{printed}");
    let arguments = sandbox.curl_arguments().unwrap();
    for expected in [
        "--proto\n=smtp,smtps\n",
        "--ssl-reqd\n",
        "--mail-from\nsender@example.test\n",
        "--mail-rcpt\nmaintainer@example.test\n",
        "Subject: Graphene fuzzing: sixel failed\n",
        "output.log;type=text/plain;encoder=quoted-printable\n",
        "artifacts/crash-0123\";type=application/octet-stream;encoder=base64\n",
    ] {
        assert!(arguments.contains(expected), "{expected}:\n{arguments}");
    }
    // curl reads the password from the environment.
    assert!(!arguments.contains(PASSWORD), "{arguments}");
    assert!(!arguments.contains("--insecure"), "{arguments}");
}

#[test]
fn a_user_name_that_is_not_an_address_is_not_the_sender() {
    let sandbox = Sandbox::new(0);

    let output = sandbox.run(&[("FUZZ_SMTP_USER", "apikey")]);

    assert!(output.status.success());
    let arguments = sandbox.curl_arguments().unwrap();
    assert!(arguments.contains("--mail-from\nmaintainer@example.test\n"));
}

#[test]
fn a_missing_secret_fails_by_its_name_without_sending() {
    for secret in [
        "FUZZ_SMTP_URL",
        "FUZZ_SMTP_USER",
        "FUZZ_SMTP_PASSWORD",
        "FUZZ_REPORT_TO",
    ] {
        let sandbox = Sandbox::new(0);

        // The workflow gives an empty value for a secret that does not exist.
        let output = sandbox.run(&[(secret, "")]);

        let printed = printed(&output);
        assert!(!output.status.success(), "{secret}");
        assert!(
            printed.contains(&format!("the secret {secret} is not set")),
            "{printed}"
        );
        assert!(!printed.contains(TRACE), "{printed}");
        assert!(sandbox.curl_arguments().is_none(), "{secret}");
    }
}

#[test]
fn an_address_that_is_not_smtp_is_refused() {
    let sandbox = Sandbox::new(0);

    let output = sandbox.run(&[("FUZZ_SMTP_URL", "http://mail.invalid")]);

    assert!(!output.status.success());
    assert!(sandbox.curl_arguments().is_none());
}

#[test]
fn a_failed_delivery_fails_without_printing_the_report() {
    let sandbox = Sandbox::new(67);

    let output = sandbox.run(&[]);

    let printed = printed(&output);
    assert!(!output.status.success());
    assert!(
        printed.contains("curl failed with exit status 67"),
        "{printed}"
    );
    assert!(!printed.contains(TRACE), "{printed}");
    assert!(!printed.contains(PASSWORD), "{printed}");
}
