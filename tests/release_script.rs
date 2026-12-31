//! Checks `scripts/release.mjs` in a temporary git repository holding copies of it and of
//! `changeset.mjs`, with a fake `screenshots.mjs`: the checks, the order of the steps, the
//! version the capture is given, the images installed, and that a failure changes no
//! file. Nothing is run on this repository. Skipped when `node` is missing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const MANIFEST: &str = r#"[package]
name = "graphene"
version = "0.5.0"
repository = "https://github.com/marmotz/graphene-term"
"#;

const LOCKFILE: &str = r#"version = 4

[[package]]
name = "graphene"
version = "0.5.0"
"#;

const CHANGESET: &str = r#"type = "feature"

en = "New."
"#;

/// Stands for `scripts/screenshots.mjs`: records, outside of the repository, its
/// arguments, the version it was given and the one of `Cargo.toml`, writes an English and
/// a French image into `--out`, then fails when `FAIL_CAPTURE` is set.
const FAKE_SCREENSHOTS: &str = r#"import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const args = process.argv.slice(2);
const out = args[args.indexOf("--out") + 1];
const manifest = readFileSync("Cargo.toml", "utf8").match(/^version = "(.+)"$/m)[1];
const release = process.env.GRAPHENE_RELEASE_VERSION;
const rest = args.filter((arg) => arg !== "--out" && arg !== out);
appendFileSync(process.env.CAPTURE_LOG, `${release} ${manifest} ${rest.join(" ")}\n`);
appendFileSync(`${process.env.CAPTURE_LOG}.out`, `${out}\n`);
for (const language of ["en", "fr"]) {
  mkdirSync(join(out, language), { recursive: true });
  writeFileSync(join(out, language, "overview-dark.png"), "new");
}
writeFileSync(join(out, "themes.png"), "themes");
if (process.env.FAIL_CAPTURE) {
  console.error("screenshots: no display");
  process.exit(1);
}
"#;

const IMAGES: &str = "site/src/assets/screenshots";

/// The repository (`repository`) and what the fake capture records beside it.
struct Sandbox(PathBuf);

impl Sandbox {
    /// `None` when `node` is missing.
    fn new() -> Option<Self> {
        let found = Command::new("node")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success());
        if !found {
            eprintln!("skipping: node is not available");
            return None;
        }
        let dir = std::env::temp_dir().join(format!(
            "graphene-release-script-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("repository/scripts")).unwrap();
        let sandbox = Self(dir);
        for script in ["release.mjs", "changeset.mjs"] {
            let source = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("scripts")
                .join(script);
            fs::copy(source, sandbox.path("scripts").join(script)).unwrap();
        }
        sandbox.write("scripts/screenshots.mjs", FAKE_SCREENSHOTS);
        sandbox.write("Cargo.toml", MANIFEST);
        sandbox.write("Cargo.lock", LOCKFILE);
        sandbox.write(".changeset/new.toml", CHANGESET);
        for language in ["en", "de"] {
            sandbox.write(&format!("{IMAGES}/{language}/overview-dark.png"), "old");
        }
        sandbox.write(&format!("{IMAGES}/kept.txt"), "kept");
        sandbox.git(&["init", "-q"]);
        sandbox.git(&["config", "user.name", "Graphene Test"]);
        sandbox.git(&["config", "user.email", "graphene-test@example.invalid"]);
        sandbox.git(&["config", "commit.gpgsign", "false"]);
        sandbox.git(&["add", "-A"]);
        sandbox.git(&["commit", "-q", "-m", "chore: first commit"]);
        Some(sandbox)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join("repository").join(name)
    }

    fn write(&self, name: &str, content: &str) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.0.join("repository"))
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// The changes of the working tree.
    fn status(&self) -> String {
        self.git(&["status", "--porcelain", "--untracked-files=all"])
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("node");
        command
            .arg(self.path("scripts/release.mjs"))
            .args(args)
            // Outside of the repository: the script finds it from its own path.
            .current_dir(&self.0)
            .env("CAPTURE_LOG", self.0.join("captures"))
            .env_remove("FAIL_CAPTURE")
            .env_remove("GRAPHENE_RELEASE_VERSION")
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run release.mjs")
    }

    fn succeed(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        String::from_utf8(output.stdout).unwrap()
    }

    /// The captures made: the version given, the one of `Cargo.toml`, the other options.
    fn captures(&self) -> Vec<String> {
        fs::read_to_string(self.0.join("captures"))
            .unwrap_or_default()
            .lines()
            .map(|line| line.trim_end().to_owned())
            .collect()
    }

    fn assert_temporary_folder_removed(&self) {
        let out = fs::read_to_string(self.0.join("captures.out")).unwrap();
        for folder in out.lines() {
            assert!(!Path::new(folder).exists(), "{folder} is left");
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prepares_the_version_the_changelog_and_the_images_without_committing() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let head = sandbox.git(&["rev-parse", "HEAD"]);
    let output = sandbox.succeed(&[]);
    // Captured before the bump, with the version to come.
    assert_eq!(sandbox.captures(), ["0.6.0 0.5.0"]);
    assert!(sandbox.read("Cargo.toml").contains("version = \"0.6.0\""));
    assert!(sandbox.read("Cargo.lock").contains("version = \"0.6.0\""));
    assert!(sandbox.read("changelog.toml").contains("0.6.0"));
    assert!(sandbox.read("CHANGELOG.md").contains("- New."));
    assert!(!sandbox.path(".changeset/new.toml").exists());
    for language in ["en", "fr"] {
        let image = format!("{IMAGES}/{language}/overview-dark.png");
        assert_eq!(sandbox.read(&image), "new", "{image}");
    }
    // Not captured: the site shows the English image instead.
    assert!(!sandbox.path(IMAGES).join("de").exists());
    assert_eq!(sandbox.read(&format!("{IMAGES}/themes.png")), "themes");
    assert_eq!(sandbox.read(&format!("{IMAGES}/kept.txt")), "kept");
    assert_eq!(sandbox.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(sandbox.git(&["tag"]), "");
    // The summary comes before the commit.
    let summary = output
        .find("/release-notes 0.6.0")
        .expect("no summary step");
    assert!(summary < output.find("git commit").unwrap(), "{output}");
    for command in [
        "git commit -m \"Bump to v0.6.0\"",
        "git tag v0.6.0",
        "git push && git push --tags",
        "release.yml",
    ] {
        assert!(output.contains(command), "{command}: {output}");
    }
    sandbox.assert_temporary_folder_removed();
}

#[test]
fn passes_the_version_and_the_languages() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.succeed(&["--as", "1.0.0", "--languages", "en,fr"]);
    assert_eq!(sandbox.captures(), ["1.0.0 0.5.0 --languages en,fr"]);
    assert!(sandbox.read("Cargo.toml").contains("version = \"1.0.0\""));
}

#[test]
fn keeps_the_images_without_screenshots() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let output = sandbox.succeed(&["--no-screenshots"]);
    assert!(sandbox.captures().is_empty());
    assert!(sandbox.read("Cargo.toml").contains("version = \"0.6.0\""));
    assert_eq!(
        sandbox.read(&format!("{IMAGES}/de/overview-dark.png")),
        "old"
    );
    assert!(!output.contains("images of"), "{output}");
}

#[test]
fn a_dry_run_writes_and_captures_nothing() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    // Also allowed while the changes are not committed.
    sandbox.write("notes.txt", "draft");
    let status = sandbox.status();
    let output = sandbox.succeed(&["--dry-run", "--as", "2.0.0"]);
    assert!(output.starts_with("0.5.0 -> 2.0.0"), "{output}");
    assert!(sandbox.captures().is_empty());
    assert_eq!(sandbox.status(), status);
}

#[test]
fn refuses_a_dirty_working_tree() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("notes.txt", "draft");
    let output = sandbox.run(&[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("not clean"), "{}", stderr(&output));
    assert!(stderr(&output).contains("notes.txt"), "{}", stderr(&output));
    assert!(sandbox.captures().is_empty());
    assert_eq!(sandbox.status(), "?? notes.txt\n");
}

#[test]
fn a_failed_capture_changes_no_file() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let output = sandbox
        .command(&[])
        .env("FAIL_CAPTURE", "1")
        .output()
        .expect("run release.mjs");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("screenshots: no display"),
        "{}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("--no-screenshots"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sandbox.status(), "");
    sandbox.assert_temporary_folder_removed();
}

#[test]
fn stops_before_the_capture_when_the_release_is_impossible() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    for args in [["--as", "0.4.0"], ["--as", "next"]] {
        let output = sandbox.run(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(sandbox.captures().is_empty(), "{args:?}");
        assert_eq!(sandbox.status(), "", "{args:?}");
    }
}
