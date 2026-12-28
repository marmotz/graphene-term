//! Runs `scripts/build-repos.sh` with a throwaway key and a real `gpg`. `gh` serves
//! releases from a folder; `apt-ftparchive` is stubbed, as it is not installed everywhere
//! the tests run, and run for real by one test where it is.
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

/// Each release is a folder of `$RELEASES`, listed newest first in `$RELEASES/list`.
/// Fails if the repository key reaches it.
const GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
[[ -z ${REPO_GPG_PRIVATE_KEY:-} ]] || { echo "gh sees the key" >&2; exit 1; }
printf '%s\n' "$*" >>"$RELEASES/calls"
case "$1 $2" in
  "release list") cat "$RELEASES/list" ;;
  "release view") ls "$RELEASES/$3" ;;
  "release download")
    tag=$3
    while [[ $1 != --dir ]]; do shift; done
    cp "$RELEASES/$tag"/*.deb "$RELEASES/$tag/SHA256SUMS" "$2"
    ;;
esac
"#;

/// `packages` writes one paragraph per .deb, `release` the options and the files of the
/// folder.
const APT_FTPARCHIVE: &str = r#"#!/usr/bin/env bash
set -euo pipefail
[[ -z ${REPO_GPG_PRIVATE_KEY:-} ]] || { echo "apt-ftparchive sees the key" >&2; exit 1; }
options=()
while [[ $1 == -o ]]; do options+=("$2"); shift 2; done
case $1 in
  packages)
    find "$2" -name '*.deb' | sort | while read -r file; do
      printf 'Package: graphene-term\nFilename: %s\n\n' "$file"
    done
    ;;
  release)
    printf '%s\n' "${options[@]}"
    ls "$2"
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
            "grepo-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["bin", "releases", "tmp"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        fs::write(dir.join("releases/list"), "").unwrap();
        let sandbox = Self { dir };
        sandbox.stub("gh", GH);
        sandbox
    }

    fn stub(&self, name: &str, script: &str) {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Adds a release, older than the previous ones, with these files and their
    /// SHA256SUMS.
    fn release(&self, tag: &str, files: &[&str]) -> PathBuf {
        let folder = self.dir.join("releases").join(tag);
        fs::create_dir(&folder).unwrap();
        for file in files {
            fs::write(folder.join(file), format!("{tag} {file}")).unwrap();
        }
        let sums = Command::new("sha256sum")
            .args(files)
            .current_dir(&folder)
            .output()
            .unwrap();
        fs::write(folder.join("SHA256SUMS"), sums.stdout).unwrap();
        let list = self.dir.join("releases/list");
        let tags = fs::read_to_string(&list).unwrap();
        fs::write(list, format!("{tags}{tag}\n")).unwrap();
        folder
    }

    /// Generates a key without passphrase and returns its armored private and public
    /// parts.
    fn key(&self) -> (String, PathBuf) {
        let home = self.dir.join("home");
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
        gpg(&["--quick-generate-key", "test", "ed25519", "sign", "never"]);
        let private = gpg(&["--armor", "--export-secret-keys"]);
        let public = self.dir.join("public.asc");
        fs::write(&public, gpg(&["--armor", "--export"])).unwrap();
        let _ = Command::new("gpgconf")
            .args(["--kill", "gpg-agent"])
            .env("GNUPGHOME", &home)
            .status();
        (private, public)
    }

    fn pages(&self) -> PathBuf {
        self.dir.join("pages")
    }

    fn build(&self, private: &str, public: &Path) -> Output {
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new("bash")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/scripts/build-repos.sh"
            ))
            .env("PATH", path)
            .env("TMPDIR", self.dir.join("tmp"))
            .env("RELEASES", self.dir.join("releases"))
            .env("REPO_GPG_PRIVATE_KEY", private)
            .env("GRAPHENE_REPO_PUBLIC_KEY", public)
            .env("GRAPHENE_PAGES_DIR", self.pages())
            .env_remove("GITHUB_REPOSITORY")
            .env_remove("GRAPHENE_SITE_URL")
            .output()
            .unwrap()
    }

    fn index(&self, name: &str) -> String {
        fs::read_to_string(self.pages().join("apt").join(name)).unwrap()
    }

    /// Verifies a signature of the repository with the published key only.
    fn verify(&self, files: &[&str]) {
        let home = self.dir.join("verify");
        let _ = fs::remove_dir_all(&home);
        fs::create_dir(&home).unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let gpg = |args: &[&str]| {
            Command::new("gpg")
                .args(["--batch", "--quiet", "--trust-model", "always"])
                .args(args)
                .current_dir(self.pages().join("apt"))
                .env("GNUPGHOME", &home)
                .output()
                .unwrap()
        };
        let published = self.pages().join("graphene-term.asc");
        assert!(
            gpg(&["--import", published.to_str().unwrap()])
                .status
                .success()
        );
        let mut args = vec!["--verify"];
        args.extend(files);
        let output = gpg(&args);
        let _ = Command::new("gpgconf")
            .args(["--kill", "gpg-agent"])
            .env("GNUPGHOME", &home)
            .status();
        assert!(output.status.success(), "{files:?}: {}", stderr(&output));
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
fn the_apt_repository_lists_the_packages_of_the_releases_and_is_signed() {
    let sandbox = Sandbox::new();
    sandbox.stub("apt-ftparchive", APT_FTPARCHIVE);
    let (private, public) = sandbox.key();
    sandbox.release("v1.1.0", &["a_1.1.0_amd64.deb", "a_1.1.0_arm64.deb"]);
    sandbox.release("v1.0.0", &["a_1.0.0_amd64.deb"]);

    let output = sandbox.build(&private, &public);

    assert!(output.status.success(), "{}", stderr(&output));
    let filenames: Vec<String> = sandbox
        .index("Packages")
        .lines()
        .filter_map(|line| line.strip_prefix("Filename: "))
        .map(str::to_string)
        .collect();
    assert_eq!(
        filenames,
        [
            "v1.0.0/a_1.0.0_amd64.deb",
            "v1.1.0/a_1.1.0_amd64.deb",
            "v1.1.0/a_1.1.0_arm64.deb",
        ]
    );
    assert_eq!(
        sandbox.index("mirrors.txt"),
        "https://graphene.marmotz.dev/apt/\ttype:index\n\
         https://github.com/marmotz/graphene-term/releases/download/\ttype:deb\n"
    );
    let release = sandbox.index("Release");
    assert!(release.contains("Architectures=amd64 arm64"), "{release}");
    assert!(release.contains("Packages"), "{release}");
    sandbox.verify(&["InRelease"]);
    sandbox.verify(&["Release.gpg", "Release"]);
    // Indexes only: the packages stay on the releases.
    let mut published: Vec<_> = fs::read_dir(sandbox.pages().join("apt"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    published.sort();
    assert_eq!(
        published,
        [
            "InRelease",
            "Packages",
            "Release",
            "Release.gpg",
            "mirrors.txt"
        ]
    );
    assert!(sandbox.is_clean());
}

#[test]
fn only_the_last_five_releases_are_asked_and_those_without_deb_are_left_out() {
    let sandbox = Sandbox::new();
    sandbox.stub("apt-ftparchive", APT_FTPARCHIVE);
    let (private, public) = sandbox.key();
    sandbox.release("v1.1.0", &["a.dmg"]);
    sandbox.release("v1.0.0", &["a_1.0.0_amd64.deb"]);

    let output = sandbox.build(&private, &public);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("v1.1.0 has no .deb or no SHA256SUMS: left out"));
    assert!(sandbox.index("Packages").contains("v1.0.0/"));
    let calls = fs::read_to_string(sandbox.dir.join("releases/calls")).unwrap();
    let list = calls
        .lines()
        .find(|line| line.starts_with("release list"))
        .unwrap();
    for option in ["--limit 5", "--exclude-drafts", "--exclude-pre-releases"] {
        assert!(list.contains(option), "{list}");
    }
}

#[test]
fn a_package_which_does_not_match_the_checksums_publishes_nothing() {
    let sandbox = Sandbox::new();
    sandbox.stub("apt-ftparchive", APT_FTPARCHIVE);
    let (private, public) = sandbox.key();
    let release = sandbox.release("v1.0.0", &["a_1.0.0_amd64.deb"]);
    fs::write(release.join("a_1.0.0_amd64.deb"), "altered").unwrap();

    let output = sandbox.build(&private, &public);

    assert!(!output.status.success());
    assert!(!sandbox.pages().exists());
    assert!(sandbox.is_clean());

    fs::write(release.join("b_1.0.0_amd64.deb"), "unlisted").unwrap();
    fs::write(release.join("SHA256SUMS"), "").unwrap();
    let output = sandbox.build(&private, &public);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("is not listed in the SHA256SUMS"));
    assert!(!sandbox.pages().exists());
}

#[test]
fn a_missing_key_or_no_package_publishes_nothing() {
    let sandbox = Sandbox::new();
    sandbox.stub("apt-ftparchive", APT_FTPARCHIVE);
    let (private, public) = sandbox.key();

    let output = sandbox.build("", &public);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("REPO_GPG_PRIVATE_KEY is empty"));

    let output = sandbox.build(&private, &public);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("no .deb in the last 5 releases"));
    assert!(!sandbox.pages().exists());
    assert!(sandbox.is_clean());
}

/// The real `apt-ftparchive`, where it is installed (the Ubuntu runners of the CI).
#[test]
fn the_real_apt_ftparchive_writes_relative_file_names_and_the_checksums() {
    let installed = ["apt-ftparchive", "dpkg-deb"].iter().all(|tool| {
        Command::new(tool)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    });
    if !installed {
        println!("apt-ftparchive or dpkg-deb is not installed: skipped");
        return;
    }
    let sandbox = Sandbox::new();
    let (private, public) = sandbox.key();
    let root = sandbox.dir.join("deb");
    fs::create_dir_all(root.join("DEBIAN")).unwrap();
    fs::write(
        root.join("DEBIAN/control"),
        "Package: graphene-term\nVersion: 1.0.0\nArchitecture: amd64\n\
         Maintainer: test <test@example.test>\nDescription: test\n",
    )
    .unwrap();
    let release = sandbox.release("v1.0.0", &["a_1.0.0_amd64.deb"]);
    let built = Command::new("dpkg-deb")
        .args(["--root-owner-group", "--build"])
        .arg(&root)
        .arg(release.join("a_1.0.0_amd64.deb"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", stderr(&built));
    let sums = Command::new("sha256sum")
        .arg("a_1.0.0_amd64.deb")
        .current_dir(&release)
        .output()
        .unwrap();
    fs::write(release.join("SHA256SUMS"), sums.stdout).unwrap();

    let output = sandbox.build(&private, &public);

    assert!(output.status.success(), "{}", stderr(&output));
    let packages = sandbox.index("Packages");
    assert!(
        packages.contains("\nFilename: v1.0.0/a_1.0.0_amd64.deb\n"),
        "{packages}"
    );
    let release = sandbox.index("Release");
    for expected in [
        "Origin: Graphene Term",
        "Architectures: amd64 arm64",
        "SHA256:",
        " Packages",
    ] {
        assert!(release.contains(expected), "{expected}: {release}");
    }
}
