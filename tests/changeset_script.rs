//! Checks `scripts/changeset.mjs` in a temporary git repository: the changesets it writes,
//! those it rejects, when it requires one, and the version and changelog it makes of them.
//! Skipped when `node` is missing.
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

[dependencies]
serde = { version = "1.0" }

[dependencies.other]
version = "0.5.0"
"#;

const LOCKFILE: &str = r#"version = 4

[[package]]
name = "other"
version = "0.5.0"

[[package]]
name = "graphene"
version = "0.5.0"
dependencies = [
 "other",
]
"#;

const CHANGELOG: &str = "# Changelog

Introduction.

## 0.5.0 - 2026-11-28

### Features

- Previous feature.
  ```markdown
## 0.4.9 in code
### Not a title
  ```

### Fixes

- Previous fix.

## 0.4.0 - 2026-11-26

### Fixes

- Older fix.

## 0.3.0 - 2026-11-22
";

/// A repository with one commit, tagged `base`.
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
            "graphene-changeset-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".changeset")).unwrap();
        let sandbox = Self(dir);
        sandbox.git(&["init", "-q"]);
        sandbox.git(&["config", "user.name", "Graphene Test"]);
        sandbox.git(&["config", "user.email", "graphene-test@example.invalid"]);
        sandbox.git(&["config", "commit.gpgsign", "false"]);
        sandbox.write("Cargo.toml", MANIFEST);
        sandbox.write("Cargo.lock", LOCKFILE);
        sandbox.write("CHANGELOG.md", CHANGELOG);
        sandbox.write(".changeset/README.md", "# Changesets\n");
        sandbox.write(".changeset/earlier.md", "---\ntype: fix\n---\n\nEarlier.\n");
        sandbox.commit("chore: first commit");
        sandbox.git(&["tag", "base"]);
        Some(sandbox)
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit(&self, subject: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
    }

    /// Replaces the changesets of the sandbox.
    fn set_changesets(&self, changesets: &[(&str, &str)]) {
        for name in self.changesets() {
            if name != "README.md" {
                fs::remove_file(self.0.join(".changeset").join(name)).unwrap();
            }
        }
        for (name, kind) in changesets {
            self.write(
                &format!(".changeset/{name}.md"),
                &format!("---\ntype: {kind}\n---\n\nText of {name}.\n"),
            );
        }
    }

    /// Commits one changeset at the given time, in seconds.
    fn commit_changeset(&self, name: &str, kind: &str, text: &str, subject: &str, time: u32) {
        self.write(
            &format!(".changeset/{name}.md"),
            &format!("---\ntype: {kind}\n---\n\n{text}\n"),
        );
        self.git(&["add", "-A"]);
        let status = Command::new("git")
            .args(["commit", "-q", "-m", subject])
            .env(
                "GIT_COMMITTER_DATE",
                format!("@{} +0000", 1_700_000_000 + time),
            )
            .current_dir(&self.0)
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// The files a release changes.
    fn release_files(&self) -> [String; 3] {
        ["Cargo.toml", "Cargo.lock", "CHANGELOG.md"].map(|path| self.read(path))
    }

    /// The hash of the last commit.
    fn head(&self) -> String {
        let output = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&self.0)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()[..40].to_string()
    }

    fn write(&self, path: &str, content: &str) {
        fs::write(self.0.join(path), content).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap()
    }

    fn changesets(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.0.join(".changeset"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new("node")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/changeset.mjs"))
            .args(args)
            .current_dir(&self.0)
            .stdin(Stdio::null())
            .output()
            .expect("run changeset.mjs")
    }

    /// Runs a command that must succeed and returns its output.
    fn succeed(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs a command that must fail and returns its error message.
    fn fail(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{args:?} must fail: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8(output.stderr).unwrap()
    }

    fn check(&self) -> String {
        self.succeed(&["check", "--base", "base"])
    }

    fn check_fails(&self) -> String {
        self.fail(&["check", "--base", "base"])
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn add_writes_a_changeset_named_after_its_message() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let message = "Été: search the history of a pane with `Ctrl+Shift+F`.";
    let output = sandbox.succeed(&["add", "--type", "feature", "--message", message]);
    let path = ".changeset/ete-search-the-history-of-a.md";
    assert_eq!(output.trim(), format!("Created {path}"));
    assert_eq!(
        sandbox.read(path),
        format!("---\ntype: feature\n---\n\n{message}\n")
    );
    sandbox.check();
}

#[test]
fn add_works_from_a_subdirectory_without_a_changeset_directory() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    fs::remove_dir_all(sandbox.0.join(".changeset")).unwrap();
    fs::create_dir(sandbox.0.join("src")).unwrap();
    let output = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/changeset.mjs"))
        .args(["add", "--type", "fix", "--message", "Fix it."])
        .current_dir(sandbox.0.join("src"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(sandbox.changesets(), ["fix-it.md"]);
}

#[test]
fn add_never_overwrites_a_file() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    for message in ["Earlier", "Earlier!", "README"] {
        sandbox.succeed(&["add", "--type", "fix", "--message", message]);
    }
    assert_eq!(
        sandbox.changesets(),
        [
            "README.md",
            "earlier-2.md",
            "earlier-3.md",
            "earlier.md",
            "readme-2.md"
        ]
    );
    assert_eq!(sandbox.read(".changeset/README.md"), "# Changesets\n");
}

#[test]
fn add_accepts_an_empty_changeset_only_for_none() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.succeed(&["add", "--type", "none"]);
    assert_eq!(sandbox.read(".changeset/none.md"), "---\ntype: none\n---\n");
    sandbox.check();

    let error = sandbox.fail(&["add", "--type", "fix", "--message", " "]);
    assert!(error.contains("description is empty"), "{error}");
}

#[test]
fn add_rejects_invalid_or_missing_arguments() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let before = sandbox.changesets();
    for (args, expected) in [
        (
            &["add", "--type", "major", "--message", "x"][..],
            "unknown type \"major\"",
        ),
        (&["add", "--type", "fix"], "missing --message"),
        (&["add", "--message", "x"], "missing --type"),
        (&["add"], "missing --type and --message"),
        (
            &["add", "--type", "fix", "--message", "# Title"],
            "headings are not allowed",
        ),
        (&["add", "--kind", "fix"], "--kind"),
        (&["publish"], "unknown command \"publish\""),
        (&[], "usage:"),
        (&["check"], "--base"),
        (&["check", "--base", "missing"], "git merge-base failed"),
    ] {
        let error = sandbox.fail(args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    assert_eq!(sandbox.changesets(), before);
}

#[test]
fn check_requires_a_changeset_added_since_the_base() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("code.rs", "");
    sandbox.commit("feat: no changeset");
    let error = sandbox.check_fails();
    assert!(error.contains("no changeset added since base"), "{error}");
    assert!(
        error.contains("changeset.mjs add --type none"),
        "the message must name the way out: {error}"
    );

    // Changing an existing changeset or the README describes nothing new.
    sandbox.write(
        ".changeset/earlier.md",
        "---\ntype: fix\n---\n\nReworded.\n",
    );
    sandbox.write(".changeset/README.md", "# Reworded\n");
    sandbox.write(".changeset/notes.txt", "Not a changeset.\n");
    sandbox.check_fails();

    let path = ".changeset/new.md";
    sandbox.write(path, "---\ntype: feature\n---\n\nNew.\n");
    assert!(sandbox.check().contains(path), "untracked");
    sandbox.git(&["add", "-A"]);
    assert!(sandbox.check().contains(path), "staged");
    sandbox.commit("docs: changeset");
    assert!(sandbox.check().contains(path), "committed");

    fs::remove_file(sandbox.0.join(path)).unwrap();
    sandbox.check_fails();
}

#[test]
fn check_ignores_the_changesets_added_to_the_base_meanwhile() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.git(&["checkout", "-q", "-b", "feature"]);
    sandbox.write("code.rs", "");
    sandbox.commit("feat: no changeset");
    sandbox.git(&["checkout", "-q", "-b", "develop", "base"]);
    sandbox.write(".changeset/other.md", "---\ntype: fix\n---\n\nOther.\n");
    sandbox.commit("fix: other");

    // On the branch, then on the merge commit CI checks out.
    sandbox.git(&["checkout", "-q", "feature"]);
    sandbox.fail(&["check", "--base", "develop"]);
    sandbox.git(&["checkout", "-q", "develop"]);
    sandbox.git(&["merge", "-q", "--no-ff", "--no-edit", "feature"]);
    sandbox.fail(&["check", "--base", "HEAD^1"]);
}

#[test]
fn check_accepts_a_release_preparation() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    fs::remove_file(sandbox.0.join(".changeset/earlier.md")).unwrap();
    let dependency = MANIFEST.replace("1.0", "1.1");
    sandbox.write("Cargo.toml", &dependency);
    sandbox.check_fails();

    sandbox.write("Cargo.toml", &MANIFEST.replace("0.5.0", "0.6.0"));
    assert!(sandbox.check().contains("0.6.0"));
}

#[test]
fn check_lists_every_invalid_changeset() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let invalid = [
        ("no-header", "Text.\n", "must start with a header"),
        ("no-type", "---\n---\n\nText.\n", "has no type"),
        (
            "bad-type",
            "---\ntype: major\n---\n\nText.\n",
            "unknown type \"major\"",
        ),
        (
            "other-key",
            "---\ntype: fix\nscope: ui\n---\n\nText.\n",
            "unexpected header line \"scope: ui\"",
        ),
        (
            "two-types",
            "---\ntype: fix\ntype: feature\n---\n\nText.\n",
            "unexpected header line \"type: feature\"",
        ),
        ("no-text", "---\ntype: fix\n---\n", "description is empty"),
        (
            "heading",
            "---\ntype: fix\n---\n\nText.\n\n## Title\n",
            "headings are not allowed",
        ),
        (
            "underlined",
            "---\ntype: fix\n---\n\nTitle\n-----\n",
            "headings are not allowed",
        ),
        (
            "open-fence",
            "---\ntype: fix\n---\n\n```\ncode\n",
            "is not closed",
        ),
    ];
    for (name, content, _) in invalid {
        sandbox.write(&format!(".changeset/{name}.md"), content);
    }
    let error = sandbox.check_fails();
    for (name, _, reason) in invalid {
        let prefix = format!(".changeset/{name}.md: ");
        let line = error.lines().find(|line| line.starts_with(&prefix));
        assert!(
            line.is_some_and(|line| line.contains(reason)),
            "{name}: {error}"
        );
    }
}

#[test]
fn check_accepts_windows_line_endings_and_hashes_in_code_blocks() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write(
        ".changeset/crlf.md",
        "---\r\ntype: fix\r\n---\r\n\r\nText.\r\n",
    );
    sandbox.write(
        ".changeset/code.md",
        "---\ntype: feature\n---\n\nText, #1 and a list:\n\n- item\n\n---\n\n\
         ````toml\n# comment\n```\n# still code\n````\n",
    );
    let output = sandbox.check();
    assert!(output.contains("crlf.md"), "{output}");
    assert!(output.contains("code.md"), "{output}");
}

#[test]
fn the_changesets_of_this_repository_are_valid() {
    if Sandbox::new().is_none() {
        return;
    }
    let output = Command::new("node")
        .args(["scripts/changeset.mjs", "check", "--base", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    // Without a new changeset the command still fails, but not because of an invalid one.
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() || error.starts_with("no changeset added"),
        "{error}"
    );
}

#[test]
fn release_computes_the_version_from_the_strongest_type() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    for (current, kinds, expected) in [
        ("0.5.2", &["fix"][..], "0.5.3"),
        ("0.5.2", &["change"], "0.5.3"),
        ("0.5.2", &["feature"], "0.6.0"),
        ("0.5.2", &["breaking"], "0.6.0"),
        ("0.5.2", &["fix", "none", "feature", "change"], "0.6.0"),
        ("1.5.2", &["fix"], "1.5.3"),
        ("1.5.2", &["change"], "1.5.3"),
        ("1.5.2", &["fix", "feature"], "1.6.0"),
        ("1.5.2", &["feature", "breaking", "fix"], "2.0.0"),
    ] {
        let replace = |text: &str| {
            text.replace(
                "name = \"graphene\"\nversion = \"0.5.0\"",
                &format!("name = \"graphene\"\nversion = \"{current}\""),
            )
        };
        sandbox.write("Cargo.toml", &replace(MANIFEST));
        sandbox.write("Cargo.lock", &replace(LOCKFILE));
        sandbox.write("CHANGELOG.md", CHANGELOG);
        let names: Vec<String> = (0..kinds.len()).map(|index| format!("c{index}")).collect();
        let changesets: Vec<(&str, &str)> = names
            .iter()
            .map(String::as_str)
            .zip(kinds.iter().copied())
            .collect();
        sandbox.set_changesets(&changesets);

        let output = sandbox.succeed(&["release"]);
        assert!(
            output.starts_with(&format!("{current} -> {expected}")),
            "{kinds:?}: {output}"
        );
        let version = format!("name = \"graphene\"\nversion = \"{expected}\"");
        assert!(sandbox.read("Cargo.toml").contains(&version), "{kinds:?}");
        assert!(sandbox.read("Cargo.lock").contains(&version), "{kinds:?}");
        assert!(
            sandbox
                .read("CHANGELOG.md")
                .contains(&format!("\n## {expected} - 2")),
            "{kinds:?}"
        );
    }
}

#[test]
fn release_writes_the_changelog_and_removes_the_changesets() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.set_changesets(&[]);
    sandbox.commit_changeset("b", "fix", "Second fix.", "fix: second (#12)", 20);
    sandbox.commit_changeset("z", "fix", "First fix.", "fix: first (#11)", 10);
    sandbox.commit_changeset(
        "long",
        "feature",
        "A feature over\ntwo lines:\n- one `$&`\n\nMore.\n\n```toml\n# code\n\nkey = 1\n```",
        "feat: long (#13)",
        30,
    );
    sandbox.commit_changeset(
        "direct",
        "breaking",
        "Pushed directly.",
        "feat!: direct",
        40,
    );
    let direct = sandbox.head();
    sandbox.commit_changeset("list", "change", "- only\n- a list", "perf: list (#14)", 50);
    sandbox.commit_changeset("internal", "none", "Hidden.", "ci: internal (#15)", 60);
    // Rewording a changeset keeps the link to the pull request that added it.
    sandbox.write(
        ".changeset/b.md",
        "---\ntype: fix\n---\n\nSecond fix, reworded.\n",
    );
    sandbox.commit("docs: reword (#16)");
    sandbox.write(".changeset/a.md", "---\ntype: fix\n---\n\nNot committed.\n");

    sandbox.succeed(&["release"]);

    let changelog = sandbox.read("CHANGELOG.md");
    let title = changelog
        .lines()
        .find(|line| line.starts_with("## "))
        .unwrap()
        .to_string();
    let date = title.strip_prefix("## 0.6.0 - ").expect(&title);
    assert!(
        date.len() == 10 && date.split('-').all(|part| part.parse::<u32>().is_ok()),
        "{title}"
    );
    let url = "https://github.com/marmotz/graphene-term";
    let short = &direct[..7];
    let expected = format!(
        "# Changelog

Introduction.

{title}

### Breaking changes

- Pushed directly. ([{short}]({url}/commit/{direct}))

### Features

- A feature over
  two lines: ([#13]({url}/pull/13))
  - one `$&`

  More.

  ```toml
  # code

  key = 1
  ```

### Changes

- - only
  - a list

  ([#14]({url}/pull/14))

### Fixes

- First fix. ([#11]({url}/pull/11))
- Second fix, reworded. ([#12]({url}/pull/12))
- Not committed.

"
    );
    let previous = &CHANGELOG[CHANGELOG.find("## 0.5.0").unwrap()..];
    assert_eq!(changelog, expected + previous);

    // Only the version of the package changes, not the one of the dependencies.
    let bump = |text: &str| {
        text.replace(
            "name = \"graphene\"\nversion = \"0.5.0\"",
            "name = \"graphene\"\nversion = \"0.6.0\"",
        )
    };
    assert_eq!(sandbox.read("Cargo.toml"), bump(MANIFEST));
    assert_eq!(sandbox.read("Cargo.lock"), bump(LOCKFILE));
    assert_eq!(sandbox.changesets(), ["README.md"]);

    let notes = sandbox.succeed(&["notes", "0.6.0"]);
    assert!(
        notes.starts_with("## Breaking changes\n\n- Pushed"),
        "{notes}"
    );
    assert!(notes.ends_with("- Not committed.\n"), "{notes}");
    sandbox.check();
}

#[test]
fn release_does_not_link_a_new_file_to_an_older_one_of_the_same_name() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.set_changesets(&[]);
    sandbox.commit("chore: release");
    sandbox.set_changesets(&[("earlier", "fix")]);
    let output = sandbox.succeed(&["release", "--dry-run"]);
    assert!(output.contains("\n- Text of earlier.\n"), "{output}");

    sandbox.commit("fix: again (#20)");
    let output = sandbox.succeed(&["release", "--dry-run"]);
    assert!(output.contains("- Text of earlier. ([#20]("), "{output}");
}

#[test]
fn release_creates_a_missing_changelog() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    fs::remove_file(sandbox.0.join("CHANGELOG.md")).unwrap();
    sandbox.succeed(&["release"]);
    let changelog = sandbox.read("CHANGELOG.md");
    assert!(
        changelog.starts_with("# Changelog\n\n## 0.5.1 - "),
        "{changelog}"
    );
    assert!(
        changelog.contains("\n\n### Fixes\n\n- Earlier. ("),
        "{changelog}"
    );
}

#[test]
fn release_takes_an_explicit_greater_version() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let before = sandbox.release_files();
    for version in ["0.5.0", "0.4.9", "0.5", "v1.0.0", "1.0.0-rc.1", "01.0.0"] {
        let error = sandbox.fail(&["release", "--as", version]);
        assert!(error.contains(version), "{version}: {error}");
    }
    assert_eq!(sandbox.release_files(), before);

    sandbox.succeed(&["release", "--as", "1.0.0"]);
    assert!(sandbox.read("Cargo.toml").contains("version = \"1.0.0\""));
}

#[test]
fn release_dry_run_writes_nothing() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let before = (sandbox.release_files(), sandbox.changesets());
    let output = sandbox.succeed(&["release", "--dry-run"]);
    assert!(output.starts_with("0.5.0 -> 0.5.1"), "{output}");
    assert!(output.contains("### Fixes\n\n- Earlier."), "{output}");
    assert_eq!((sandbox.release_files(), sandbox.changesets()), before);
}

#[test]
fn release_changes_no_file_on_error() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let cases: [(&str, String, &str); 6] = [
        (
            "Cargo.lock",
            LOCKFILE.replace("\"graphene\"", "\"renamed\""),
            "Cargo.lock: expected the version 0.5.0",
        ),
        (
            "Cargo.lock",
            LOCKFILE.replace(
                "name = \"graphene\"\nversion = \"0.5.0\"",
                "name = \"graphene\"\nversion = \"0.4.0\"",
            ),
            "Cargo.lock: expected the version 0.5.0",
        ),
        (
            "Cargo.toml",
            MANIFEST.replace("repository", "homepage"),
            "Cargo.toml: no repository",
        ),
        (
            "CHANGELOG.md",
            format!("{CHANGELOG}\n## 0.5.1 - 2026-11-30\n"),
            "CHANGELOG.md: the version 0.5.1 already exists",
        ),
        (
            ".changeset/earlier.md",
            "---\ntype: major\n---\n\nText.\n".to_string(),
            ".changeset/earlier.md: unknown type",
        ),
        (
            ".changeset/earlier.md",
            "---\ntype: none\n---\n".to_string(),
            "nothing to release",
        ),
    ];
    for (path, content, expected) in cases {
        let original = sandbox.read(path);
        sandbox.write(path, &content);
        let before = (sandbox.release_files(), sandbox.changesets());
        let error = sandbox.fail(&["release"]);
        assert!(error.contains(expected), "{path}: {error}");
        assert_eq!((sandbox.release_files(), sandbox.changesets()), before);
        sandbox.write(path, &original);
    }

    sandbox.set_changesets(&[]);
    let error = sandbox.fail(&["release"]);
    assert!(error.contains("nothing to release"), "{error}");
}

#[test]
fn notes_prints_one_version_with_its_titles_moved_up() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    assert_eq!(
        sandbox.succeed(&["notes", "0.5.0"]),
        "## Features

- Previous feature.
  ```markdown
## 0.4.9 in code
### Not a title
  ```

## Fixes

- Previous fix.
"
    );
    assert_eq!(
        sandbox.succeed(&["notes", "0.4.0"]),
        "## Fixes\n\n- Older fix.\n"
    );
    for (args, expected) in [
        (&["notes", "0.4.9"][..], "no version 0.4.9"),
        (&["notes", "0.3.0"], "0.3.0 is empty"),
        (&["notes", "0.5"], "invalid version \"0.5\""),
        (&["notes"], "notes needs one version"),
        (&["notes", "0.5.0", "0.4.0"], "notes needs one version"),
    ] {
        let error = sandbox.fail(args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    fs::remove_file(sandbox.0.join("CHANGELOG.md")).unwrap();
    assert!(sandbox.fail(&["notes", "0.5.0"]).contains("no version"));
}

#[test]
fn the_changelog_of_this_repository_has_the_current_version() {
    if Sandbox::new().is_none() {
        return;
    }
    let output = Command::new("node")
        .args(["scripts/changeset.mjs", "notes", env!("CARGO_PKG_VERSION")])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let notes = String::from_utf8(output.stdout).unwrap();
    assert!(notes.starts_with("## "), "{notes}");
}
