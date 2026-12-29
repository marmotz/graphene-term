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

const LANGUAGES: [&str; 5] = ["en", "fr", "es", "de", "it"];
const URL: &str = "https://github.com/marmotz/graphene-term";
const NOTICE: &str = "_This file is generated from `changelog.toml`: do not edit it by hand._";

/// The Markdown changelog of the journal of the sandbox, without its header.
const PREVIOUS: &str = "## 0.5.0 - 2026-11-28

### Features

- Previous feature. ([#1](https://github.com/marmotz/graphene-term/pull/1))
  ```markdown
  ## 0.4.9 in code
  ### Not a title
  ```

### Fixes

- Previous fix. ([#2](https://github.com/marmotz/graphene-term/pull/2))

## 0.4.0 - 2026-11-26

### Fixes

- Older fix. ([0123456](https://github.com/marmotz/graphene-term/commit/0123456789abcdef0123456789abcdef01234567))

## 0.3.0 - 2026-11-22
";

/// A string as `changelog.toml` writes it: on one line, or as a block over several.
fn toml_string(text: &str) -> String {
    if text.contains('\n') {
        format!("\"\"\"\n{text}\n\"\"\"")
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// The text of a language: English as given, the others prefixed by their code.
fn localized(language: &str, text: &str) -> String {
    if language == "en" {
        text.to_string()
    } else {
        format!("{language}: {text}")
    }
}

/// A changeset, in English.
fn changeset_text(kind: &str, text: &str) -> String {
    format!("type = \"{kind}\"\n\nen = \"\"\"\n{text}\n\"\"\"\n")
}

/// A table of `changelog.toml` with its texts in the given languages, as the script writes
/// it.
fn table_toml(list: &str, kind: &str, link: &str, text: &str, languages: &[&str]) -> String {
    let mut table = format!("[[versions.{list}]]\ntype = \"{kind}\"\n");
    if !link.is_empty() {
        table.push_str(&format!("{link}\n"));
    }
    for language in languages {
        let text = toml_string(&localized(language, text));
        table.push_str(&format!("{language} = {text}\n"));
    }
    table
}

/// An entry of `changelog.toml`, in English.
fn entry_toml(kind: &str, link: &str, text: &str) -> String {
    table_toml("entries", kind, link, text, &["en"])
}

/// A summary point of `changelog.toml`, in the five languages.
fn summary_toml(kind: &str, text: &str) -> String {
    table_toml("summary", kind, "", text, &LANGUAGES)
}

/// A journal of one version, 0.6.0, made of the given summary points and entries.
fn summarized_journal(tables: &[String]) -> String {
    let mut journal = "[[versions]]\nversion = \"0.6.0\"\ndate = \"2026-12-01\"\n".to_string();
    for table in tables {
        journal.push('\n');
        journal.push_str(table);
    }
    journal
}

/// The journal of the sandbox: three versions, the last one without entries.
fn journal() -> String {
    [
        "[[versions]]\nversion = \"0.5.0\"\ndate = \"2026-11-28\"\n".to_string(),
        entry_toml(
            "feature",
            "pr = 1",
            "Previous feature.\n```markdown\n## 0.4.9 in code\n### Not a title\n```",
        ),
        entry_toml("fix", "pr = 2", "Previous fix."),
        "[[versions]]\nversion = \"0.4.0\"\ndate = \"2026-11-26\"\n".to_string(),
        entry_toml(
            "fix",
            "commit = \"0123456789abcdef0123456789abcdef01234567\"",
            "Older fix.",
        ),
        "[[versions]]\nversion = \"0.3.0\"\ndate = \"2026-11-22\"\n".to_string(),
    ]
    .join("\n")
}

/// The header of the Markdown changelog.
fn header() -> String {
    format!("# Changelog\n\n{NOTICE}\n\n")
}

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
        sandbox.write("changelog.toml", &journal());
        sandbox.write(".changeset/README.md", "# Changesets\n");
        sandbox.write(
            ".changeset/earlier.toml",
            &changeset_text("fix", "Earlier."),
        );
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
                &format!(".changeset/{name}.toml"),
                &changeset_text(kind, &format!("Text of {name}.")),
            );
        }
    }

    /// Commits one changeset at the given time, in seconds.
    fn commit_changeset(&self, name: &str, kind: &str, text: &str, subject: &str, time: u32) {
        self.write(
            &format!(".changeset/{name}.toml"),
            &changeset_text(kind, text),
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

    /// The files a release changes (an absent file reads as empty).
    fn release_files(&self) -> Vec<String> {
        ["Cargo.toml", "Cargo.lock", "changelog.toml", "CHANGELOG.md"]
            .into_iter()
            .map(|path| fs::read_to_string(self.0.join(path)).unwrap_or_default())
            .collect()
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
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(self.0.join(parent)).unwrap();
        }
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

/// `add` with a type and a message.
fn add_args<'a>(kind: &'a str, message: &'a str) -> Vec<&'a str> {
    vec!["add", "--type", kind, "--message", message]
}

#[test]
fn add_writes_a_changeset_named_after_its_message() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let message = "Été: search the history of a pane with `Ctrl+Shift+F`.";
    let output = sandbox.succeed(&add_args("feature", message));
    let path = ".changeset/ete-search-the-history-of-a.toml";
    assert_eq!(output.trim(), format!("Created {path}"));
    assert_eq!(sandbox.read(path), changeset_text("feature", message));
    sandbox.check();
}

#[test]
fn add_keeps_the_guide_and_checks_it() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write(
        "docs/en/page.md",
        "# Page\n\n## The `Real` title\n\n```\n# Not a title\n```\n\n## Twice\n\n## Twice\n",
    );
    for guide in ["page.md", "page.md#the-real-title", "page.md#twice-1"] {
        let mut args = add_args("fix", "Fix.");
        args.extend(["--guide", guide]);
        let output = sandbox.succeed(&args);
        let path = output.trim().strip_prefix("Created ").unwrap();
        assert!(
            sandbox
                .read(path)
                .starts_with(&format!("type = \"fix\"\nguide = \"{guide}\"\n\nen = ")),
            "{guide}"
        );
        fs::remove_file(sandbox.0.join(path)).unwrap();
    }
    for (guide, expected) in [
        ("missing.md", "does not exist"),
        ("page.md#not-a-title", "no heading with that anchor"),
        ("page.md#twice-2", "no heading with that anchor"),
        ("../README.md", "must be a page like"),
        ("page", "must be a page like"),
    ] {
        let mut args = add_args("fix", "Fix.");
        args.extend(["--guide", guide]);
        let error = sandbox.fail(&args);
        assert!(error.contains(expected), "{guide}: {error}");
    }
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
        .args(add_args("fix", "Fix it."))
        .current_dir(sandbox.0.join("src"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(sandbox.changesets(), ["fix-it.toml"]);
}

#[test]
fn add_never_overwrites_a_file() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    for message in ["Earlier", "Earlier!", "README"] {
        sandbox.succeed(&add_args("fix", message));
    }
    assert_eq!(
        sandbox.changesets(),
        [
            "README.md",
            "earlier-2.toml",
            "earlier-3.toml",
            "earlier.toml",
            "readme.toml"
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
    assert_eq!(sandbox.read(".changeset/none.toml"), "type = \"none\"\n");
    sandbox.check();

    // The reason is optional.
    sandbox.succeed(&["add", "--type", "none", "--message", "Internal."]);
    assert_eq!(
        sandbox.read(".changeset/internal.toml"),
        "type = \"none\"\n\nen = \"\"\"\nInternal.\n\"\"\"\n"
    );
    sandbox.check();

    let error = sandbox.fail(&add_args("fix", " "));
    assert!(error.contains("en: the description is empty"), "{error}");
}

#[test]
fn add_rejects_invalid_or_missing_arguments() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let before = sandbox.changesets();
    for (args, expected) in [
        (add_args("major", "x"), "unknown type \"major\""),
        (vec!["add", "--type", "fix"], "missing --message"),
        (vec!["add", "--message", "x"], "missing --type"),
        (vec!["add"], "missing --type, --message"),
        (add_args("fix", "# Title"), "en: headings are not allowed"),
        (vec!["add", "--kind", "fix"], "--kind"),
        (vec!["publish"], "unknown command \"publish\""),
        (vec![], "usage:"),
        (vec!["check"], "--base"),
        (vec!["check", "--base", "missing"], "git merge-base failed"),
    ] {
        let error = sandbox.fail(&args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    // The changesets are in English only.
    for option in ["--fr", "--es", "--de", "--it"] {
        let mut args = add_args("fix", "x");
        args.extend([option, "x"]);
        let error = sandbox.fail(&args);
        assert!(error.contains(option), "{option}: {error}");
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
        ".changeset/earlier.toml",
        &changeset_text("fix", "Reworded."),
    );
    sandbox.write(".changeset/README.md", "# Reworded\n");
    sandbox.write(".changeset/notes.txt", "Not a changeset.\n");
    sandbox.check_fails();

    let path = ".changeset/new.toml";
    sandbox.write(path, &changeset_text("feature", "New."));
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
    sandbox.write(".changeset/other.toml", &changeset_text("fix", "Other."));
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
    fs::remove_file(sandbox.0.join(".changeset/earlier.toml")).unwrap();
    let dependency = MANIFEST.replace("1.0", "1.1");
    sandbox.write("Cargo.toml", &dependency);
    sandbox.check_fails();

    sandbox.write("Cargo.toml", &MANIFEST.replace("0.5.0", "0.6.0"));
    assert!(sandbox.check().contains("0.6.0"));
}

#[test]
#[expect(clippy::too_many_lines, reason = "one scenario with many cases")]
fn check_lists_every_invalid_changeset() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("docs/en/page.md", "# Page\n\n## Real title\n");
    let valid = "en = \"Text.\"\n";
    let with_en = |text: &str| format!("type = \"fix\"\nen = {text}\n");
    let invalid: Vec<(&str, String, &str)> = vec![
        ("no-type", valid.to_string(), "the file has no type"),
        (
            "bad-type",
            format!("type = \"major\"\n{valid}"),
            "unknown type \"major\"",
        ),
        (
            "type-number",
            format!("type = 3\n{valid}"),
            "type must be a string",
        ),
        (
            "other-key",
            format!("type = \"fix\"\nen_ = \"x\"\n{valid}"),
            "unknown key \"en_\"",
        ),
        (
            "translation",
            format!("type = \"fix\"\nfr = \"Texte.\"\n{valid}"),
            "unknown key \"fr\"",
        ),
        (
            "two-types",
            format!("type = \"fix\"\ntype = \"feature\"\n{valid}"),
            "line 2: duplicate key \"type\"",
        ),
        (
            "missing-text",
            "type = \"fix\"\n".to_string(),
            "en: the description is empty",
        ),
        (
            "number-text",
            "type = \"fix\"\nen = 3\n".to_string(),
            "en: the description must be a string",
        ),
        (
            "no-text",
            "type = \"fix\"\nen = \"\"\n".to_string(),
            "en: the description is empty",
        ),
        (
            "heading",
            with_en("\"Text.\\n\\n## Title\""),
            "en: headings are not allowed",
        ),
        (
            "underlined",
            with_en("\"Title\\n-----\""),
            "en: headings are not allowed",
        ),
        (
            "code",
            with_en("\"Text.\\n\\n```\\ncode\\n```\""),
            "en: code blocks are not allowed",
        ),
        (
            "open-fence",
            with_en("\"```\\ncode\""),
            "en: code blocks are not allowed",
        ),
        (
            "quote",
            with_en("\"> quoted\""),
            "en: quotes are not allowed",
        ),
        (
            "image",
            with_en("\"![alt](https://x.y/z.png)\""),
            "en: images are not allowed",
        ),
        (
            "html",
            with_en("\"A <b>bold</b> text\""),
            "en: HTML is not allowed",
        ),
        (
            "comment",
            with_en("\"A <!-- hidden --> text\""),
            "en: HTML is not allowed",
        ),
        (
            "control",
            with_en("\"A \\u0007 text\""),
            "en: control characters",
        ),
        (
            "bad-value",
            format!("type = fix\n{valid}"),
            "line 1: unsupported value",
        ),
        (
            "table",
            format!("type = \"fix\"\n[section]\n{valid}"),
            "line 2: unsupported table [section]",
        ),
        (
            "versions-table",
            format!("type = \"fix\"\n[[versions]]\n{valid}"),
            "unknown key \"versions\"",
        ),
        (
            "open-string",
            "type = \"fix\"\nen = \"\"\"\nText.\n".to_string(),
            "line 2: the string is not closed",
        ),
        (
            "after-value",
            "type = \"fix\" nope\n".to_string(),
            "line 1: unexpected text after the value",
        ),
        (
            "escape",
            with_en("\"Bad \\q escape\""),
            "line 2: unsupported escape",
        ),
        (
            "guide-missing",
            format!("type = \"fix\"\nguide = \"missing.md\"\n{valid}"),
            "docs/en/missing.md does not exist",
        ),
        (
            "guide-anchor",
            format!("type = \"fix\"\nguide = \"page.md#nope\"\n{valid}"),
            "has no heading with that anchor",
        ),
        (
            "guide-number",
            format!("type = \"fix\"\nguide = 3\n{valid}"),
            "guide must be a string",
        ),
    ];
    for (name, content, _) in &invalid {
        sandbox.write(&format!(".changeset/{name}.toml"), content);
    }
    sandbox.write(
        ".changeset/old.md",
        "---\ntype: fix\n---\n\nThe previous format.\n",
    );
    let error = sandbox.check_fails();
    for (name, _, reason) in invalid {
        let prefix = format!(".changeset/{name}.toml: ");
        let line = error.lines().find(|line| line.starts_with(&prefix));
        assert!(
            line.is_some_and(|line| line.contains(reason)),
            "{name}: {error}"
        );
    }
    let old = error
        .lines()
        .find(|line| line.starts_with(".changeset/old.md: "));
    assert!(
        old.is_some_and(|line| line.contains("changesets are TOML files now")
            && line.contains("changeset.mjs add")),
        "{error}"
    );
}

#[test]
fn check_reads_the_toml_subset_and_the_inline_markdown() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("docs/en/page.md", "## Real title\n");
    sandbox.write(
        ".changeset/crlf.toml",
        &changeset_text("fix", "Text.").replace('\n', "\r\n"),
    );
    let text = "Start of the text, #1, **bold**, `# not a heading`, a [link](https://example.com) \
                and <https://example.com>.\n\n- item\n- item";
    sandbox.write(
        ".changeset/inline.toml",
        &format!(
            "guide = \"page.md#real-title\"\n{}",
            changeset_text("feature", text)
        ),
    );
    let output = sandbox.check();
    assert!(output.contains("crlf.toml"), "{output}");
    assert!(output.contains("inline.toml"), "{output}");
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
        ("0.5.2", &["deprecated"], "0.5.3"),
        ("0.5.2", &["performance"], "0.5.3"),
        ("0.5.2", &["security"], "0.5.3"),
        ("0.5.2", &["feature"], "0.6.0"),
        ("0.5.2", &["breaking"], "0.6.0"),
        ("0.5.2", &["removed"], "0.6.0"),
        ("0.5.2", &["fix", "none", "feature", "change"], "0.6.0"),
        ("1.5.2", &["fix"], "1.5.3"),
        ("1.5.2", &["change"], "1.5.3"),
        ("1.5.2", &["security", "performance", "deprecated"], "1.5.3"),
        ("1.5.2", &["fix", "feature"], "1.6.0"),
        ("1.5.2", &["feature", "breaking", "fix"], "2.0.0"),
        ("1.5.2", &["removed", "fix"], "2.0.0"),
    ] {
        let replace = |text: &str| {
            text.replace(
                "name = \"graphene\"\nversion = \"0.5.0\"",
                &format!("name = \"graphene\"\nversion = \"{current}\""),
            )
        };
        sandbox.write("Cargo.toml", &replace(MANIFEST));
        sandbox.write("Cargo.lock", &replace(LOCKFILE));
        sandbox.write("changelog.toml", &journal());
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
            sandbox.read("changelog.toml").starts_with(&format!(
                "[[versions]]\nversion = \"{expected}\"\ndate = \"2"
            )),
            "{kinds:?}"
        );
        assert!(
            sandbox
                .read("CHANGELOG.md")
                .contains(&format!("\n## {expected} - 2")),
            "{kinds:?}"
        );
    }
}

#[test]
fn release_writes_the_journal_the_markdown_files_and_removes_the_changesets() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.set_changesets(&[]);
    sandbox.commit_changeset("b", "fix", "Second fix.", "fix: second (#12)", 20);
    sandbox.commit_changeset("z", "fix", "First fix.", "fix: first (#11)", 10);
    let long = "A feature over\ntwo lines:\n- one `$&`\n\nMore.";
    sandbox.commit_changeset("long", "feature", long, "feat: long (#13)", 30);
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
        ".changeset/b.toml",
        &changeset_text("fix", "Second fix, reworded."),
    );
    sandbox.commit("docs: reword (#16)");
    sandbox.write(
        ".changeset/a.toml",
        &changeset_text("fix", "Not committed."),
    );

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

    // The journal: the new version first, its entries in the order they were added.
    let commit = format!("commit = \"{direct}\"");
    let expected = [
        format!("[[versions]]\nversion = \"0.6.0\"\ndate = \"{date}\"\n"),
        entry_toml("fix", "pr = 11", "First fix."),
        entry_toml("fix", "pr = 12", "Second fix, reworded."),
        entry_toml("feature", "pr = 13", long),
        entry_toml("breaking", &commit, "Pushed directly."),
        entry_toml("change", "pr = 14", "- only\n- a list"),
        entry_toml("fix", "", "Not committed."),
        journal(),
    ]
    .join("\n");
    assert_eq!(sandbox.read("changelog.toml"), expected);

    let short = &direct[..7];
    let section = format!(
        "{title}

### Breaking changes

- Pushed directly. ([{short}]({URL}/commit/{direct}))

### Features

- A feature over
  two lines: ([#13]({URL}/pull/13))
  - one `$&`

  More.

### Changes

- - only
  - a list

  ([#14]({URL}/pull/14))

### Fixes

- First fix. ([#11]({URL}/pull/11))
- Second fix, reworded. ([#12]({URL}/pull/12))
- Not committed.

"
    );
    assert_eq!(changelog, format!("{}{section}{PREVIOUS}", header()));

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

    // The release leaves the summary to be written.
    let error = sandbox.fail(&["notes", "0.6.0"]);
    assert!(
        error.contains("the version 0.6.0 has no summary"),
        "{error}"
    );
    sandbox.check();
}

#[test]
fn release_writes_the_removed_deprecated_performance_and_security_sections() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let kinds = [
        ("a", "removed"),
        ("b", "deprecated"),
        ("c", "performance"),
        ("d", "security"),
        ("e", "feature"),
        ("f", "fix"),
    ];
    sandbox.set_changesets(&kinds);
    sandbox.succeed(&["release"]);
    let english = sandbox.read("CHANGELOG.md");
    let positions: Vec<usize> = [
        "### Removed",
        "### Features",
        "### Deprecated",
        "### Performance",
        "### Security",
        "### Fixes",
    ]
    .iter()
    .map(|title| english.find(title).expect(title))
    .collect();
    assert!(positions.is_sorted(), "{english}");
    assert!(
        english.contains("### Removed\n\n- Text of a.\n\n### Features\n"),
        "{english}"
    );
}

#[test]
fn release_keeps_the_guide_of_an_entry_in_the_journal_only() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("docs/en/page.md", "## Real title\n");
    sandbox.set_changesets(&[]);
    sandbox.write(
        ".changeset/guided.toml",
        &format!(
            "guide = \"page.md#real-title\"\n{}",
            changeset_text("feature", "Guided.")
        ),
    );
    sandbox.succeed(&["release"]);
    let entry = "[[versions.entries]]\ntype = \"feature\"\nguide = \"page.md#real-title\"\nen = \"Guided.\"\n";
    assert!(sandbox.read("changelog.toml").contains(entry));
    assert!(!sandbox.read("CHANGELOG.md").contains("page.md"));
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
fn release_creates_a_missing_journal() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    fs::remove_file(sandbox.0.join("changelog.toml")).unwrap();
    sandbox.succeed(&["release"]);
    let journal = sandbox.read("changelog.toml");
    assert!(
        journal.starts_with("[[versions]]\nversion = \"0.5.1\"\ndate = \"2"),
        "{journal}"
    );
    let changelog = sandbox.read("CHANGELOG.md");
    assert!(
        changelog.starts_with("# Changelog\n\n_") && changelog.contains("\n\n## 0.5.1 - "),
        "{changelog}"
    );
    assert!(changelog.contains("\n\n### Fixes\n\n- Earlier. (["));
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
fn release_leaves_the_screenshots_to_the_release_script() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    // A script that would fail the release if it were run.
    sandbox.write("scripts/screenshots.mjs", "process.exit(1);\n");
    let before = (sandbox.release_files(), sandbox.changesets());
    let output = sandbox.run(&["release", "--no-screenshots"]);
    assert!(!output.status.success(), "the option is gone");
    assert_eq!((sandbox.release_files(), sandbox.changesets()), before);
    sandbox.succeed(&["release"]);
    assert!(sandbox.read("Cargo.toml").contains("version = \"0.5.1\""));
}

#[test]
fn release_changes_no_file_on_error() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let translated = journal().replacen(
        "en = \"Previous fix.\"\n",
        "en = \"Previous fix.\"\nfr = \"Correctif.\"\n",
        1,
    );
    let cases: [(&str, String, &str); 10] = [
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
            "changelog.toml",
            format!(
                "{}\n[[versions]]\nversion = \"0.5.1\"\ndate = \"2026-11-30\"\n",
                journal()
            ),
            "changelog.toml: the version 0.5.1 already exists",
        ),
        (
            "changelog.toml",
            translated,
            "changelog.toml: version 0.5.0: entry 2: unknown key \"fr\"",
        ),
        (
            "changelog.toml",
            journal().replace("type = \"fix\"", "type = \"none\""),
            "changelog.toml: version 0.5.0: entry 2: type must be one of",
        ),
        (
            "changelog.toml",
            "[[versions]]\nversion = \"1\"\ndate = \"2026-11-30\"\n".to_string(),
            "changelog.toml: invalid version \"1\"",
        ),
        (
            "changelog.toml",
            "[[versions.entries]]\n".to_string(),
            "changelog.toml: line 1: [[versions.entries]] comes before any [[versions]]",
        ),
        (
            ".changeset/earlier.toml",
            "type = \"major\"\n".to_string(),
            ".changeset/earlier.toml: unknown type",
        ),
        (
            ".changeset/earlier.toml",
            "type = \"none\"\n".to_string(),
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
fn render_regenerates_the_markdown_changelog_from_the_journal() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let output = sandbox.succeed(&["render"]);
    assert_eq!(output.trim(), "Wrote CHANGELOG.md");
    assert_eq!(
        sandbox.read("CHANGELOG.md"),
        format!("{}{PREVIOUS}", header())
    );

    // A missing text stops the command before any write.
    fs::remove_file(sandbox.0.join("CHANGELOG.md")).unwrap();
    sandbox.write(
        "changelog.toml",
        &journal().replacen("en = \"Previous fix.\"\n", "", 1),
    );
    let error = sandbox.fail(&["render"]);
    assert!(error.contains("the English text is missing"), "{error}");
    assert!(!sandbox.0.join("CHANGELOG.md").exists());
}

#[test]
fn notes_prints_the_summary_then_the_folded_detail() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write(
        "changelog.toml",
        &summarized_journal(&[
            summary_toml("feature", "Short feature."),
            summary_toml("fix", "Short fix."),
            entry_toml(
                "feature",
                "pr = 1",
                "Previous feature.\n```markdown\n## 0.4.9 in code\n### Not a title\n```",
            ),
            entry_toml("fix", "pr = 2", "Previous fix."),
            entry_toml(
                "fix",
                "commit = \"0123456789abcdef0123456789abcdef01234567\"",
                "Older fix.",
            ),
        ]),
    );
    assert_eq!(
        sandbox.succeed(&["notes", "0.6.0"]),
        format!(
            "## Features

- Short feature.

## Fixes

- Short fix.

<details>
<summary>All changes</summary>

## Features

- Previous feature. ([#1]({URL}/pull/1))
  ```markdown
  ## 0.4.9 in code
  ### Not a title
  ```

## Fixes

- Previous fix. ([#2]({URL}/pull/2))
- Older fix. ([0123456]({URL}/commit/0123456789abcdef0123456789abcdef01234567))

</details>
"
        )
    );
}

#[test]
fn notes_needs_an_existing_version_with_a_summary() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    for (args, expected) in [
        (&["notes", "0.5.0"][..], "the version 0.5.0 has no summary"),
        (&["notes", "0.4.9"], "no version 0.4.9"),
        (&["notes", "0.3.0"], "0.3.0 is empty"),
        (&["notes", "0.5"], "invalid version \"0.5\""),
        (&["notes"], "notes needs one version"),
        (&["notes", "0.5.0", "0.4.0"], "notes needs one version"),
    ] {
        let error = sandbox.fail(args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    fs::remove_file(sandbox.0.join("changelog.toml")).unwrap();
    assert!(sandbox.fail(&["notes", "0.5.0"]).contains("no version"));
}

#[test]
fn render_writes_the_summary_of_a_version_before_its_folded_detail() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write(
        "changelog.toml",
        &summarized_journal(&[
            summary_toml("feature", "Short."),
            entry_toml("feature", "pr = 1", "Long."),
        ]),
    );
    sandbox.succeed(&["render"]);
    assert_eq!(
        sandbox.read("CHANGELOG.md"),
        format!(
            "{}## 0.6.0 - 2026-12-01

### Features

- Short.

<details>
<summary>All changes</summary>

### Features

- Long. ([#1]({URL}/pull/1))

</details>
",
            header()
        )
    );
}

#[test]
fn release_reads_back_the_summaries_and_keeps_them() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let previous = summarized_journal(&[
        summary_toml("feature", "Short\nover two lines.").replace(
            "type = \"feature\"\n",
            "type = \"feature\"\nguide = \"gone.md\"\n",
        ),
        entry_toml("feature", "pr = 1", "Long."),
    ]);
    sandbox.write("changelog.toml", &previous);
    sandbox.write("Cargo.toml", &MANIFEST.replace("0.5.0", "0.6.0"));
    sandbox.write(
        "Cargo.lock",
        &LOCKFILE.replace(
            "name = \"graphene\"\nversion = \"0.5.0\"",
            "name = \"graphene\"\nversion = \"0.6.0\"",
        ),
    );
    // The guide of an older summary that no longer exists does not stop the release.
    sandbox.succeed(&["release"]);

    let journal = sandbox.read("changelog.toml");
    assert!(journal.ends_with(&previous), "{journal}");
    let table: toml::Table = toml::from_str(&journal).unwrap();
    let versions = table["versions"].as_array().unwrap();
    assert!(versions[0].get("summary").is_none(), "{journal}");
    assert_eq!(versions[1]["summary"].as_array().unwrap().len(), 1);
}

#[test]
fn notes_checks_the_guides_of_the_summary() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("docs/en/page.md", "## Real title\n");
    let guided = |guide: &str| {
        summarized_journal(&[summary_toml("fix", "Short.").replace(
            "type = \"fix\"\n",
            &format!("type = \"fix\"\nguide = {guide}\n"),
        )])
    };
    sandbox.write("changelog.toml", &guided("\"page.md#real-title\""));
    assert!(sandbox.succeed(&["notes", "0.6.0"]).contains("- Short."));
    for (guide, expected) in [
        ("\"gone.md\"", "docs/en/gone.md does not exist"),
        ("\"page.md#nope\"", "no heading with that anchor"),
        ("3", "guide must be a string"),
    ] {
        sandbox.write("changelog.toml", &guided(guide));
        let error = sandbox.fail(&["notes", "0.6.0"]);
        assert!(error.contains(expected), "{guide}: {error}");
    }
}

#[test]
fn the_journal_is_refused_with_an_invalid_summary() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let point = summary_toml("fix", "Short.");
    let with_entry =
        |kind: &str| summarized_journal(&[point.clone(), entry_toml(kind, "pr = 1", "Long.")]);
    let mut cases = vec![
        (
            summarized_journal(&[point.replace("de = \"de: Short.\"\n", "")]),
            "version 0.6.0: summary 1: de: the description is empty",
        ),
        (
            summarized_journal(&[point.replace("\"es: Short.\"", "\"> quoted\"")]),
            "summary 1: es: quotes are not allowed",
        ),
        (
            summarized_journal(&[point.replace("\"it: Short.\"", "3")]),
            "summary 1: it must be a string",
        ),
        (
            summarized_journal(&[point.replace("\"fix\"", "\"none\"")]),
            "summary 1: type must be one of",
        ),
        (
            summarized_journal(&[format!("{point}pr = 1\n")]),
            "summary 1: unknown key \"pr\"",
        ),
        (
            "[[versions.summary]]\n".to_string(),
            "line 1: [[versions.summary]] comes before any [[versions]]",
        ),
    ];
    let missing: Vec<(String, String)> = ["breaking", "removed", "security"]
        .into_iter()
        .map(|kind| {
            (
                with_entry(kind),
                format!("version 0.6.0: the summary has no \"{kind}\" point"),
            )
        })
        .collect();
    cases.extend(
        missing
            .iter()
            .map(|(journal, expected)| (journal.clone(), expected.as_str())),
    );
    for (journal, expected) in cases {
        sandbox.write("changelog.toml", &journal);
        for args in [&["render"][..], &["notes", "0.6.0"], &["release"]] {
            let error = sandbox.fail(args);
            assert!(error.contains(expected), "{args:?}: {error}");
        }
    }
    // The other types may be left out of a summary.
    sandbox.write("changelog.toml", &with_entry("feature"));
    sandbox.succeed(&["notes", "0.6.0"]);
}

#[test]
fn the_journal_is_read_by_the_toml_crate_like_by_the_script() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    // Every kind of string the reader of the script accepts.
    let strings = [
        r#""One line with a \"quote\", a tab\t, an escape \u00e9 and a backslash \\.""#,
        r"'Literal \ with backslash'",
        "\"\"\"\nContinued \\\n   line, and \"\" two quotes and \\\"\"\" three.\n\"\"\"",
        "\'\'\'\nLiteral block with 'quotes'\n\'\'\'",
        "\"\"\"\n\nStarts with a blank line\n\"\"\"",
    ];
    let changesets: Vec<String> = strings
        .iter()
        .map(|string| format!("# A comment\ntype = \"feature\"   # and another\n\nen = {string}\n"))
        .collect();
    sandbox.set_changesets(&[]);
    for (index, changeset) in changesets.iter().enumerate() {
        sandbox.write(&format!(".changeset/syntax-{index}.toml"), changeset);
    }
    sandbox.check();
    sandbox.succeed(&["release"]);

    let written: toml::Table = toml::from_str(&sandbox.read("changelog.toml")).unwrap();
    let versions = written["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 4);
    let entries = versions[0]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), changesets.len());
    for (entry, changeset) in entries.iter().zip(&changesets) {
        // The script trims the texts, which `toml` keeps as written.
        let source: toml::Table = toml::from_str(changeset).unwrap();
        assert_eq!(
            entry["en"].as_str().unwrap(),
            source["en"].as_str().unwrap().trim()
        );
        assert_eq!(entry["type"].as_str(), Some("feature"));
    }
    let changelog = sandbox.read("CHANGELOG.md");
    assert!(changelog.contains("- Continued line, and \"\" two quotes and \"\"\" three."));
    assert!(changelog.contains("- Literal \\ with backslash"));

    // The previous versions are read back as they were written.
    let previous: toml::Table = toml::from_str(&journal()).unwrap();
    assert_eq!(versions[1..], previous["versions"].as_array().unwrap()[..]);
}

#[test]
fn the_journal_of_this_repository_has_the_current_version() {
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

#[test]
fn every_version_of_the_journal_of_this_repository_has_a_valid_summary() {
    if Sandbox::new().is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = fs::read_to_string(root.join("changelog.toml")).unwrap();
    let table: toml::Table = toml::from_str(&source).unwrap();
    for version in table["versions"].as_array().unwrap() {
        let version = version["version"].as_str().unwrap();
        // `notes` checks the five texts, the required types and the guides.
        let output = Command::new("node")
            .args(["scripts/changeset.mjs", "notes", version])
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "version {version}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn the_markdown_changelog_of_this_repository_is_generated_from_the_journal() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // The sandbox renders the journal of the repository with its own manifest, which
    // names the same repository: the file must come out as it is committed.
    sandbox.write(
        "changelog.toml",
        &fs::read_to_string(root.join("changelog.toml")).unwrap(),
    );
    sandbox.succeed(&["render"]);
    assert_eq!(
        sandbox.read("CHANGELOG.md"),
        fs::read_to_string(root.join("CHANGELOG.md")).unwrap(),
        "CHANGELOG.md is not generated from changelog.toml: run `node scripts/changeset.mjs render`"
    );
}

#[test]
fn the_journal_of_this_repository_has_an_english_text_for_every_entry() {
    let source =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("changelog.toml")).unwrap();
    let table: toml::Table = toml::from_str(&source).unwrap();
    let mut entries = 0;
    for version in table["versions"].as_array().unwrap() {
        for entry in version["entries"].as_array().into_iter().flatten() {
            entries += 1;
            let text = entry["en"].as_str().unwrap_or_default();
            assert!(
                !text.trim().is_empty(),
                "version {}: empty text in {entry}",
                version["version"]
            );
            for language in &LANGUAGES[1..] {
                assert!(
                    entry.get(*language).is_none(),
                    "version {}: {language} text in {entry}",
                    version["version"]
                );
            }
        }
    }
    assert!(entries > 0);
}
