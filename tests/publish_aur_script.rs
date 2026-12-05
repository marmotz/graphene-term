//! Runs `scripts/publish-aur.sh` against a local bare git repository standing in for the
//! AUR, and checks what it publishes, or refuses to publish, in each case.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    /// A sandbox with an empty bare repository at `aur.git`.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-publish-aur-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sandbox = Self { dir };
        sandbox.git(&["init", "--quiet", "--bare", "aur.git"]);
        sandbox
    }

    fn aur(&self) -> PathBuf {
        self.dir.join("aur.git")
    }

    /// Runs git in the sandbox, without the user's or the system's configuration.
    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// Writes the files of `version` (`X.Y.Z-N`) in a new directory, `extra` appended to
    /// the PKGBUILD, and returns that directory.
    fn files(&self, version: &str, extra: &str) -> PathBuf {
        let (pkgver, pkgrel) = version.rsplit_once('-').unwrap();
        let dir = self
            .dir
            .join(format!("files-{}", COUNTER.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("PKGBUILD"),
            format!("pkgname=graphene-term-bin\npkgver={pkgver}\npkgrel={pkgrel}\n{extra}"),
        )
        .unwrap();
        fs::write(
            dir.join(".SRCINFO"),
            format!(
                "pkgbase = graphene-term-bin\n\tpkgver = {pkgver}\n\tpkgrel = {pkgrel}\n\n\
                 pkgname = graphene-term-bin\n"
            ),
        )
        .unwrap();
        fs::write(dir.join("LICENSE"), "0BSD\n").unwrap();
        dir
    }

    fn run(&self, files: &Path) -> Output {
        Command::new("bash")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/publish-aur.sh"))
            .arg(files)
            .env("GRAPHENE_AUR_URL", self.aur())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("run publish-aur.sh")
    }

    /// Publishes `version` and checks it succeeded.
    fn publish(&self, version: &str) {
        let files = self.files(version, "");
        assert_success(&self.run(&files));
    }

    /// The subjects of the commits on the AUR's `master`, newest first.
    fn commits(&self) -> Vec<String> {
        let aur = self.aur();
        let log = self.git(&[
            "--git-dir",
            aur.to_str().unwrap(),
            "log",
            "--format=%s",
            "master",
        ]);
        log.lines().map(str::to_owned).collect()
    }

    /// The content of `name` on the AUR's `master`.
    fn published(&self, name: &str) -> String {
        let aur = self.aur();
        self.git(&[
            "--git-dir",
            aur.to_str().unwrap(),
            "show",
            &format!("master:{name}"),
        ])
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "publish-aur.sh failed:\n{}",
        stderr(output)
    );
}

fn assert_failure(output: &Output, message: &str) {
    assert!(
        !output.status.success(),
        "publish-aur.sh succeeded:\n{}",
        stderr(output)
    );
    assert!(
        stderr(output).contains(message),
        "expected {message:?} in:\n{}",
        stderr(output)
    );
}

#[test]
fn empty_repository_is_created_on_master() {
    let sandbox = Sandbox::new();
    let files = sandbox.files("0.5.1-1", "");

    let output = sandbox.run(&files);

    assert_success(&output);
    assert_eq!(sandbox.commits(), ["Update to 0.5.1-1"]);
    let aur = sandbox.aur();
    let author = sandbox.git(&[
        "--git-dir",
        aur.to_str().unwrap(),
        "log",
        "-1",
        "--format=%an <%ae>|%cn <%ce>",
        "master",
    ]);
    assert_eq!(
        author.trim(),
        "Marmotz <contact@marmotz.dev>|Marmotz <contact@marmotz.dev>"
    );
    let tree = sandbox.git(&[
        "--git-dir",
        aur.to_str().unwrap(),
        "ls-tree",
        "--name-only",
        "master",
    ]);
    assert_eq!(
        tree.lines().collect::<Vec<_>>(),
        [".SRCINFO", "LICENSE", "PKGBUILD"]
    );
    assert_eq!(
        sandbox.published("PKGBUILD"),
        fs::read_to_string(files.join("PKGBUILD")).unwrap()
    );
}

#[test]
fn identical_files_succeed_without_a_commit() {
    let sandbox = Sandbox::new();
    sandbox.publish("0.5.1-1");

    let output = sandbox.run(&sandbox.files("0.5.1-1", ""));

    assert_success(&output);
    assert!(
        stderr(&output).contains("nothing to push"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sandbox.commits(), ["Update to 0.5.1-1"]);
}

#[test]
fn older_version_on_the_aur_is_updated() {
    let sandbox = Sandbox::new();
    sandbox.publish("0.5.0-1");

    let output = sandbox.run(&sandbox.files("0.5.1-1", ""));

    assert_success(&output);
    assert_eq!(
        sandbox.commits(),
        ["Update to 0.5.1-1", "Update to 0.5.0-1"]
    );
    assert!(sandbox.published(".SRCINFO").contains("pkgver = 0.5.1"));
}

#[test]
fn raised_revision_is_published() {
    let sandbox = Sandbox::new();
    sandbox.publish("0.5.1-1");

    let output = sandbox.run(&sandbox.files("0.5.1-2", "# fixed\n"));

    assert_success(&output);
    assert_eq!(
        sandbox.commits(),
        ["Update to 0.5.1-2", "Update to 0.5.1-1"]
    );
}

#[test]
fn versions_are_compared_numerically() {
    let sandbox = Sandbox::new();
    sandbox.publish("0.9.0-9");

    assert_success(&sandbox.run(&sandbox.files("0.10.0-1", "")));
    assert_eq!(sandbox.commits()[0], "Update to 0.10.0-1");
}

#[test]
fn same_version_with_other_files_asks_for_a_new_revision() {
    let sandbox = Sandbox::new();
    sandbox.publish("0.5.1-1");

    let output = sandbox.run(&sandbox.files("0.5.1-1", "# changed\n"));

    assert_failure(&output, "raise the revision");
    assert_eq!(sandbox.commits(), ["Update to 0.5.1-1"]);
}

#[test]
fn newer_version_on_the_aur_is_kept() {
    let sandbox = Sandbox::new();
    sandbox.publish("0.6.0-1");

    let output = sandbox.run(&sandbox.files("0.5.1-1", ""));

    assert_failure(&output, "newer than 0.5.1-1");
    assert_eq!(sandbox.commits(), ["Update to 0.6.0-1"]);
}

#[test]
fn files_removed_from_the_package_leave_the_aur() {
    let sandbox = Sandbox::new();
    let old = sandbox.files("0.5.0-1", "");
    fs::write(old.join("graphene.install"), "post_install() { :; }\n").unwrap();
    assert_success(&sandbox.run(&old));

    assert_success(&sandbox.run(&sandbox.files("0.5.1-1", "")));

    let aur = sandbox.aur();
    let tree = sandbox.git(&[
        "--git-dir",
        aur.to_str().unwrap(),
        "ls-tree",
        "--name-only",
        "master",
    ]);
    assert!(!tree.contains("graphene.install"), "{tree}");
}

#[test]
fn development_versions_are_refused() {
    let sandbox = Sandbox::new();
    let files = sandbox.files("0.5.1.r20261113205256-1", "");

    let output = sandbox.run(&files);

    assert_failure(&output, "unexpected version");
    let aur = sandbox.aur();
    let branches = sandbox.git(&["--git-dir", aur.to_str().unwrap(), "branch"]);
    assert!(branches.is_empty(), "{branches}");
}

#[test]
fn missing_srcinfo_is_refused() {
    let sandbox = Sandbox::new();
    let files = sandbox.files("0.5.1-1", "");
    fs::remove_file(files.join(".SRCINFO")).unwrap();

    assert_failure(&sandbox.run(&files), ".SRCINFO is missing");
}

#[test]
fn unreachable_repository_fails() {
    let sandbox = Sandbox::new();
    let files = sandbox.files("0.5.1-1", "");

    let output = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/publish-aur.sh"))
        .arg(&files)
        .env("GRAPHENE_AUR_URL", sandbox.dir.join("missing.git"))
        .output()
        .expect("run publish-aur.sh");

    assert_failure(&output, "cannot clone");
}

#[test]
fn wrong_arguments_print_the_usage() {
    let output = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/publish-aur.sh"))
        .output()
        .expect("run publish-aur.sh");

    assert_failure(&output, "usage:");
}
