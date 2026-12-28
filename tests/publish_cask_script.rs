//! Runs `scripts/publish-cask.sh` against a local bare git repository standing in for the
//! Homebrew tap and a local directory standing in for the releases, and checks the cask it
//! publishes, or refuses to publish.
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

const CASK: &str = "Casks/graphene-term.rb";

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    /// A sandbox whose tap, a bare repository at `tap.git`, only holds a README.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-publish-cask-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sandbox = Self { dir };
        sandbox.git(&[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            "tap.git",
        ]);
        sandbox.git(&["clone", "--quiet", "tap.git", "seed"]);
        fs::write(sandbox.dir.join("seed/README.md"), "tap\n").unwrap();
        sandbox.git(&["-C", "seed", "add", "README.md"]);
        sandbox.git(&[
            "-C",
            "seed",
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@b.test",
            "commit",
            "--quiet",
            "-m",
            "Add README",
        ]);
        sandbox.git(&["-C", "seed", "push", "--quiet", "origin", "HEAD:main"]);
        sandbox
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

    /// Writes the SHA256SUMS of the release `tag`, listing the `.dmg` of `targets`, each
    /// with the sum made of its digit.
    fn release(&self, tag: &str, targets: &[(&str, char)]) {
        let dir = self.dir.join("releases").join(tag);
        fs::create_dir_all(&dir).unwrap();
        let sums: String = targets
            .iter()
            .map(|(target, digit)| {
                let sum = digit.to_string().repeat(64);
                format!("{sum}  graphene-{tag}-{target}.dmg\n")
            })
            .collect();
        fs::write(dir.join("SHA256SUMS"), sums).unwrap();
    }

    fn full_release(&self, tag: &str) {
        self.release(
            tag,
            &[("aarch64-apple-darwin", 'a'), ("x86_64-apple-darwin", 'b')],
        );
    }

    fn run(&self, tag: &str) -> Output {
        Command::new("bash")
            .arg(script())
            .arg(tag)
            .env("GRAPHENE_TAP_URL", self.dir.join("tap.git"))
            .env(
                "GRAPHENE_DOWNLOAD_URL",
                format!("file://{}", self.dir.join("releases").display()),
            )
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("run publish-cask.sh")
    }

    /// Publishes the complete release `tag` and checks it succeeded.
    fn publish(&self, tag: &str) {
        self.full_release(tag);
        assert_success(&self.run(tag));
    }

    /// The subjects of the commits of the tap, newest first.
    fn commits(&self) -> Vec<String> {
        let log = self.git(&["--git-dir", "tap.git", "log", "--format=%s", "main"]);
        log.lines().map(str::to_owned).collect()
    }

    fn published(&self, name: &str) -> String {
        self.git(&["--git-dir", "tap.git", "show", &format!("main:{name}")])
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/publish-cask.sh")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "publish-cask.sh failed:\n{}",
        stderr(output)
    );
}

fn assert_failure(output: &Output, message: &str) {
    assert!(
        !output.status.success(),
        "publish-cask.sh succeeded:\n{}",
        stderr(output)
    );
    assert!(
        stderr(output).contains(message),
        "expected {message:?} in:\n{}",
        stderr(output)
    );
}

#[test]
fn the_cask_installs_the_app_and_the_command_of_each_processor() {
    let sandbox = Sandbox::new();

    sandbox.publish("v0.10.0");

    let cask = sandbox.published(CASK);
    assert!(cask.contains("cask \"graphene-term\" do"), "{cask}");
    assert!(cask.contains("version \"0.10.0\""), "{cask}");
    for (block, digit, target) in [
        ("on_arm do", "a", "aarch64-apple-darwin"),
        ("on_intel do", "b", "x86_64-apple-darwin"),
    ] {
        let (_, after) = cask.split_once(block).expect(block);
        let (body, _) = after.split_once("\n  end\n").unwrap();
        assert!(body.contains(&digit.repeat(64)), "{body}");
        assert!(
            body.contains(&format!("graphene-v#{{version}}-{target}.dmg")),
            "{body}"
        );
    }
    for expected in [
        "app \"Graphene.app\"",
        "binary \"#{appdir}/Graphene.app/Contents/MacOS/graphene\"",
        "not notarized",
        "xattr -dr com.apple.quarantine \"#{appdir}/Graphene.app\"",
    ] {
        assert!(cask.contains(expected), "missing `{expected}`:\n{cask}");
    }
    assert!(!cask.contains('@'), "{cask}");
    assert_eq!(sandbox.published("README.md"), "tap\n");
    assert_eq!(
        sandbox.commits(),
        ["Update graphene-term to 0.10.0", "Add README"]
    );
}

#[test]
fn the_published_cask_is_valid_ruby() {
    if Command::new("ruby").arg("--version").output().is_err() {
        eprintln!("ruby is not installed: skipped");
        return;
    }
    let sandbox = Sandbox::new();
    sandbox.publish("v0.10.0");
    let file = sandbox.dir.join("graphene-term.rb");
    fs::write(&file, sandbox.published(CASK)).unwrap();

    let output = Command::new("ruby").arg("-c").arg(&file).output().unwrap();

    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn the_same_release_is_not_published_twice() {
    let sandbox = Sandbox::new();
    sandbox.publish("v0.10.0");

    let output = sandbox.run("v0.10.0");

    assert_success(&output);
    assert!(
        stderr(&output).contains("nothing to push"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sandbox.commits().len(), 2);
}

#[test]
fn a_corrected_cask_of_the_same_version_is_published() {
    let sandbox = Sandbox::new();
    sandbox.publish("v0.10.0");
    sandbox.release(
        "v0.10.0",
        &[("aarch64-apple-darwin", 'c'), ("x86_64-apple-darwin", 'b')],
    );

    assert_success(&sandbox.run("v0.10.0"));

    assert!(sandbox.published(CASK).contains(&"c".repeat(64)));
    assert_eq!(sandbox.commits().len(), 3);
}

#[test]
fn versions_are_compared_numerically() {
    let sandbox = Sandbox::new();
    sandbox.publish("v0.9.0");

    sandbox.publish("v0.10.0");

    assert!(sandbox.published(CASK).contains("version \"0.10.0\""));
}

#[test]
fn a_newer_cask_is_kept() {
    let sandbox = Sandbox::new();
    sandbox.publish("v0.10.0");
    sandbox.full_release("v0.9.0");

    let output = sandbox.run("v0.9.0");

    assert_failure(&output, "newer than 0.9.0");
    assert!(sandbox.published(CASK).contains("version \"0.10.0\""));
}

#[test]
fn a_release_without_both_disk_images_is_refused() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.10.0", &[("aarch64-apple-darwin", 'a')]);

    let output = sandbox.run("v0.10.0");

    assert_failure(&output, "graphene-v0.10.0-x86_64-apple-darwin.dmg");
    assert_eq!(sandbox.commits(), ["Add README"]);
}

#[test]
fn a_missing_release_is_refused() {
    let sandbox = Sandbox::new();

    assert_failure(&sandbox.run("v0.10.0"), "cannot download SHA256SUMS");
}

#[test]
fn a_development_tag_is_refused() {
    let sandbox = Sandbox::new();

    let output = sandbox.run("v0.10.0-dev.20261113205256");

    assert_failure(&output, "unexpected tag");
}

#[test]
fn an_unreachable_tap_fails() {
    let sandbox = Sandbox::new();
    sandbox.full_release("v0.10.0");
    fs::remove_dir_all(sandbox.dir.join("tap.git")).unwrap();

    assert_failure(&sandbox.run("v0.10.0"), "cannot clone");
}

#[test]
fn wrong_arguments_print_the_usage() {
    let output = Command::new("bash")
        .arg(script())
        .output()
        .expect("run publish-cask.sh");

    assert_failure(&output, "usage:");
}
