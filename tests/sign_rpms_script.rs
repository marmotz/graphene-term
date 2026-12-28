//! Runs `scripts/sign-rpms.sh` with a throwaway key and a real `gpg`. `rpmsign` and
//! `rpmkeys` are stubbed with `gpg` detached signatures, as they are not installed
//! everywhere the tests run.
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
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Signs `<package>` into `<package>.sig` with the key named by `_gpg_name`.
const RPMSIGN: &str = r#"#!/usr/bin/env bash
set -euo pipefail
[[ $1 == --define && $2 == "_gpg_name "* && $3 == --addsign ]]
key=${2#_gpg_name }
shift 3
for package in "$@"; do
  gpg --batch --yes --local-user "$key" --output "$package.sig" --detach-sign "$package"
done
"#;

/// Verifies `<package>.sig` against the keys imported in `--dbpath`, and reports like
/// `rpmkeys`: an unsigned package passes without the word "signatures".
const RPMKEYS: &str = r#"#!/usr/bin/env bash
set -euo pipefail
[[ $1 == --dbpath ]]
export GNUPGHOME=$2
mkdir -p -m 700 "$GNUPGHOME"
trap 'gpgconf --kill gpg-agent >/dev/null 2>&1 || true' EXIT
case $3 in
  --import) gpg --batch --quiet --import "$4" ;;
  --checksig)
    if [[ ! -f $4.sig ]]; then
      echo "$4: digests OK"
    elif gpg --batch --quiet --verify "$4.sig" "$4" 2>/dev/null; then
      echo "$4: digests signatures OK"
    else
      echo "$4: digests SIGNATURES NOT OK"
      exit 1
    fi
    ;;
esac
"#;

struct Sandbox {
    dir: PathBuf,
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "gsign-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["bin", "dist", "tmp"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let sandbox = Self { dir };
        sandbox.stub("rpmsign", RPMSIGN);
        sandbox.stub("rpmkeys", RPMKEYS);
        sandbox
    }

    fn stub(&self, name: &str, script: &str) {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn package(&self, name: &str) -> PathBuf {
        let path = self.dir.join("dist").join(name);
        fs::write(&path, name).unwrap();
        path
    }

    /// Generates a key without passphrase and returns its armored private and public
    /// parts.
    fn key(&self, name: &str) -> (String, PathBuf) {
        let home = self.dir.join(format!("home-{name}"));
        fs::create_dir(&home).unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let gpg = |args: &[&str]| {
            let output = Command::new("gpg")
                .args(["--batch", "--quiet", "--passphrase", ""])
                .args(args)
                .env("GNUPGHOME", &home)
                .output()
                .expect("gpg is required");
            assert!(output.status.success(), "{}", stderr(&output));
            String::from_utf8(output.stdout).unwrap()
        };
        gpg(&["--quick-generate-key", name, "ed25519", "sign", "never"]);
        let private = gpg(&["--armor", "--export-secret-keys"]);
        let public = self.dir.join(format!("{name}.asc"));
        fs::write(&public, gpg(&["--armor", "--export"])).unwrap();
        let _ = Command::new("gpgconf")
            .args(["--kill", "gpg-agent"])
            .env("GNUPGHOME", &home)
            .status();
        (private, public)
    }

    fn sign(&self, private: &str, public: &Path) -> Output {
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new("bash")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/sign-rpms.sh"))
            .arg(self.dir.join("dist"))
            .env("PATH", path)
            .env("TMPDIR", self.dir.join("tmp"))
            .env("REPO_GPG_PRIVATE_KEY", private)
            .env("GRAPHENE_REPO_PUBLIC_KEY", public)
            .output()
            .unwrap()
    }

    /// Whether the script left nothing in its temporary folder, private key included.
    fn is_clean(&self) -> bool {
        fs::read_dir(self.dir.join("tmp")).unwrap().next().is_none()
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn every_package_is_signed_and_checked_and_the_key_is_removed() {
    let sandbox = Sandbox::new();
    let (private, public) = sandbox.key("repository");
    let first = sandbox.package("a.x86_64.rpm");
    let second = sandbox.package("a.aarch64.rpm");
    let other = sandbox.package("a_amd64.deb");

    let output = sandbox.sign(&private, &public);

    assert!(output.status.success(), "{}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.matches("digests signatures OK").count(), 2);
    for package in [first, second] {
        assert!(package.with_extension("rpm.sig").exists());
    }
    assert!(!other.with_extension("deb.sig").exists());
    assert!(sandbox.is_clean());
}

#[test]
fn a_private_key_that_does_not_match_the_public_key_signs_nothing() {
    let sandbox = Sandbox::new();
    let (_, public) = sandbox.key("repository");
    let (other, _) = sandbox.key("other");
    let package = sandbox.package("a.x86_64.rpm");

    let output = sandbox.sign(&other, &public);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("is not the private key of"));
    assert!(!package.with_extension("rpm.sig").exists());
    assert!(sandbox.is_clean());
}

#[test]
fn a_package_left_unsigned_fails() {
    let sandbox = Sandbox::new();
    let (private, public) = sandbox.key("repository");
    sandbox.package("a.x86_64.rpm");
    sandbox.stub("rpmsign", "#!/bin/sh\nexit 0\n");

    let output = sandbox.sign(&private, &public);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("is not signed"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_missing_secret_or_package_fails() {
    let sandbox = Sandbox::new();
    let (private, public) = sandbox.key("repository");

    let output = sandbox.sign(&private, &public);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("no .rpm in"));

    sandbox.package("a.x86_64.rpm");
    let output = sandbox.sign("", &public);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("REPO_GPG_PRIVATE_KEY is empty"));
}

#[test]
fn the_published_key_file_holds_a_public_key_only() {
    let key = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/packaging/repo/graphene-term.asc"
    ))
    .unwrap();
    assert!(key.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----"));
    assert!(!key.contains("PRIVATE"));
}
