//! Checks `scripts/changeset.mjs` in a temporary git repository: the changesets it writes,
//! those it rejects, and when it requires one.
//! Skipped when `node` is missing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const MANIFEST: &str = "[package]\nname = \"graphene\"\nversion = \"0.5.0\"\n\n\
                        [dependencies]\nserde = { version = \"1.0\" }\n";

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
