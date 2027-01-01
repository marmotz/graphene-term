//! Checks `scripts/translations.mjs` in a temporary git repository: the English sections and
//! messages it lists as changed, and when it finds their translations up to date.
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
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const LANGUAGES: [&str; 4] = ["fr", "es", "de", "it"];

/// The English page: a title and two sections, the first with a code block.
const PAGE: &str = "# Themes

Intro.

## Choose a theme

Pick one.

```toml
# not a heading
theme = \"dark\"
```

## Your own theme

Write a file.
";

const MESSAGES: &str = "## Status: reviewed

# Actions

copy = Copy
paste = Paste
# $tabs: how many tabs.
tabs = { $tabs ->
    [one] 1 tab
   *[other] { $tabs } tabs
}
";

const README: &str = "# Graphene\n\nAbout.\n\n## Features\n\nMany.\n";

/// A translation of a text: every line of prose marked with the language, the headings,
/// code and blank lines kept.
fn translated(language: &str, markdown: &str) -> String {
    let mut fenced = false;
    markdown
        .split('\n')
        .map(|line| {
            if line.starts_with("```") {
                fenced = !fenced;
                line.to_string()
            } else if fenced || line.is_empty() {
                line.to_string()
            } else {
                format!("{line} [{language}]")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn translated_messages(language: &str) -> String {
    format!("copy = {language} copy\npaste = {language} paste\ntabs = {language} tabs\n")
}

/// A repository with one commit, on the branch `develop`, every translation in place.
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
            "graphene-translations-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sandbox = Self(dir);
        sandbox.git(&["init", "-q"]);
        sandbox.git(&["symbolic-ref", "HEAD", "refs/heads/develop"]);
        sandbox.git(&["config", "user.name", "Graphene Test"]);
        sandbox.git(&["config", "user.email", "graphene-test@example.invalid"]);
        sandbox.git(&["config", "commit.gpgsign", "false"]);
        sandbox.write("docs/en/themes.md", PAGE);
        sandbox.write("README.md", README);
        sandbox.write("README.fr.md", &translated("fr", README));
        sandbox.write("i18n/en-US.ftl", MESSAGES);
        for language in LANGUAGES {
            sandbox.write(
                &format!("docs/{language}/themes.md"),
                &translated(language, PAGE),
            );
            sandbox.write(
                &format!("i18n/{language}.ftl"),
                &translated_messages(language),
            );
        }
        sandbox.write("i18n/en-GB.ftl", "paste = British paste\n");
        sandbox.write("i18n/fr-CA.ftl", "# Nothing differs.\n");
        sandbox.commit("chore: first commit");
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
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(self.0.join(parent)).unwrap();
        }
        fs::write(self.0.join(path), content).unwrap();
    }

    fn replace(&self, path: &str, from: &str, to: &str) {
        let content = fs::read_to_string(self.0.join(path)).unwrap();
        assert!(content.contains(from), "{path} has no {from:?}");
        self.write(path, &content.replacen(from, to, 1));
    }

    /// Replaces `from` in the page of the four translations.
    fn replace_in_pages(&self, from: &str, to: &str) {
        for language in LANGUAGES {
            self.replace(&format!("docs/{language}/themes.md"), from, to);
        }
    }

    /// Replaces `from` in the messages of the four languages, `{}` in both standing for
    /// the language.
    fn replace_in_messages(&self, from: &str, to: &str) {
        for language in LANGUAGES {
            self.replace(
                &format!("i18n/{language}.ftl"),
                &from.replace("{}", language),
                &to.replace("{}", language),
            );
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new("node")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translations.mjs"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run translations.mjs")
    }

    fn list(&self) -> String {
        let output = self.run(&["list"]);
        assert!(
            output.status.success(),
            "list failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// `check` must succeed.
    fn passes(&self, args: &[&str]) {
        let output = self.run(&[&["check"], args].concat());
        assert!(
            output.status.success(),
            "check {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// `check` must fail; returns what it names.
    fn fails(&self, args: &[&str]) -> String {
        let output = self.run(&[&["check"], args].concat());
        assert_eq!(
            output.status.code(),
            Some(1),
            "check {args:?} must fail: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8(output.stderr).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_untouched_branch_passes() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.passes(&[]);
    assert!(sandbox.list().contains("No English text changed"));
}

#[test]
fn a_changed_section_must_be_updated_in_every_language() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.git(&["checkout", "-q", "-b", "topic"]);
    sandbox.replace("docs/en/themes.md", "Pick one.", "Pick any.");
    sandbox.commit("docs: change a section");

    let list = sandbox.list();
    assert!(
        list.contains("## docs/en/themes.md#choose-a-theme (changed)"),
        "{list}"
    );
    assert!(list.contains("-Pick one.\n+Pick any."), "{list}");
    for language in LANGUAGES {
        assert!(
            list.contains(&format!("{language}: docs/{language}/themes.md:5")),
            "{list}"
        );
    }
    // A `#` line of a code block does not make a section of its own.
    assert_eq!(list.matches("## docs/").count(), 1, "{list}");

    // Not committed: the working tree is what is checked.
    sandbox.replace("docs/fr/themes.md", "Pick one.", "Choisissez.");
    let error = sandbox.fails(&[]);
    assert!(
        error.contains("docs/en/themes.md#choose-a-theme"),
        "{error}"
    );
    assert!(!error.contains("docs/fr/"), "{error}");
    assert!(error.contains("es (docs/es/themes.md:5)"), "{error}");

    sandbox.passes(&["--skip", "docs/en/themes.md#choose-a-theme"]);
    for language in ["es", "de", "it"] {
        sandbox.replace(&format!("docs/{language}/themes.md"), "Pick one.", "Other.");
    }
    sandbox.passes(&[]);
}

#[test]
fn an_added_section_must_exist_in_every_language() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.replace(
        "docs/en/themes.md",
        "## Your own theme",
        "## Import\n\nImport one.\n\n## Your own theme",
    );
    let error = sandbox.fails(&[]);
    assert!(
        error.contains("docs/en/themes.md#import (added)"),
        "{error}"
    );
    // The untouched sections around it are not asked for.
    assert!(!error.contains("your-own-theme"), "{error}");
    assert!(error.contains("1 unit(s)"), "{error}");

    sandbox.replace_in_pages(
        "## Your own theme",
        "## Import\n\nNew.\n\n## Your own theme",
    );
    sandbox.passes(&[]);
}

#[test]
fn a_removed_section_must_disappear_from_every_language() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.replace(
        "docs/en/themes.md",
        "## Your own theme\n\nWrite a file.\n",
        "",
    );
    let error = sandbox.fails(&[]);
    assert!(
        error.contains("docs/en/themes.md#your-own-theme (removed)"),
        "{error}"
    );
    assert!(error.contains("1 unit(s)"), "{error}");

    for language in LANGUAGES {
        sandbox.replace(
            &format!("docs/{language}/themes.md"),
            &format!("## Your own theme [{language}]\n\nWrite a file. [{language}]\n"),
            "",
        );
    }
    sandbox.passes(&[]);
}

#[test]
fn a_new_page_must_be_translated() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.write("docs/en/hints.md", "# Hints\n\nText.\n");
    let error = sandbox.fails(&[]);
    assert!(error.contains("docs/en/hints.md#hints (added)"), "{error}");
    assert!(error.contains("docs/it/hints.md (new file)"), "{error}");
    for language in LANGUAGES {
        sandbox.write(&format!("docs/{language}/hints.md"), "# Hints\n\nNew.\n");
    }
    sandbox.passes(&[]);
}

#[test]
fn a_readme_section_is_translated_in_french() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.replace("README.md", "Many.", "Lots.");
    let error = sandbox.fails(&[]);
    assert!(error.contains("README.md#features"), "{error}");
    sandbox.replace("README.fr.md", "Many.", "Beaucoup.");
    sandbox.passes(&[]);
}

#[test]
fn messages_changed_added_and_removed_must_follow() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.replace("i18n/en-US.ftl", "copy = Copy\n", "cut = Cut\n");
    sandbox.replace("i18n/en-US.ftl", "[one] 1 tab\n", "[one] One tab\n");
    let error = sandbox.fails(&[]);
    assert!(error.contains("en-US.ftl:cut (added)"), "{error}");
    assert!(error.contains("en-US.ftl:copy (removed)"), "{error}");
    assert!(error.contains("en-US.ftl:tabs (changed)"), "{error}");
    assert!(!error.contains("en-US.ftl:paste"), "{error}");
    assert!(!error.contains("en-GB"), "{error}");
    let list = sandbox.list();
    assert!(list.contains("+    [one] One tab"), "{list}");
    assert!(list.contains("fr: i18n/fr.ftl:3"), "{list}");

    sandbox.replace_in_messages("copy = {} copy\n", "cut = {} cut\n");
    sandbox.replace_in_messages("tabs = {} tabs", "tabs = {} new tabs");
    sandbox.passes(&[]);
}

#[test]
fn a_variant_is_only_checked_when_it_has_the_message() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.replace("i18n/en-US.ftl", "paste = Paste", "paste = Paste here");
    let error = sandbox.fails(&[]);
    assert!(error.contains("en-GB (i18n/en-GB.ftl:1)"), "{error}");
    assert!(!error.contains("fr-CA"), "{error}");

    sandbox.replace_in_messages("paste = {} paste", "paste = {} paste here");
    let error = sandbox.fails(&[]);
    assert!(error.contains("en-GB"), "{error}");
    sandbox.passes(&["--skip", "en-US.ftl:paste"]);
    sandbox.replace("i18n/en-GB.ftl", "British paste", "British paste here");
    sandbox.passes(&[]);
}

#[test]
fn comments_are_not_a_change() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.replace("i18n/en-US.ftl", "how many tabs", "the number of tabs");
    sandbox.replace("i18n/en-US.ftl", "# Actions", "# Terminal actions");
    sandbox.passes(&[]);
}

#[test]
fn the_base_is_the_common_commit_with_the_given_branch() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    sandbox.git(&["checkout", "-q", "-b", "topic"]);
    sandbox.replace("README.md", "Many.", "Lots.");
    sandbox.commit("docs: topic");
    sandbox.fails(&[]);
    sandbox.passes(&["--base", "topic"]);

    // What develop gained since the branch left it is not a change of the branch.
    sandbox.git(&["checkout", "-q", "develop"]);
    sandbox.replace("docs/en/themes.md", "Intro.", "Introduction.");
    sandbox.commit("docs: develop");
    sandbox.git(&["checkout", "-q", "topic"]);
    let error = sandbox.fails(&[]);
    assert!(!error.contains("themes.md"), "{error}");

    assert!(sandbox.fails(&["--base", "missing"]).contains("missing"));
}

#[test]
fn a_wrong_command_line_fails() {
    let Some(sandbox) = Sandbox::new() else {
        return;
    };
    for args in [
        &[][..],
        &["translate"],
        &["list", "--skip", "x"],
        &["list", "--x"],
    ] {
        let output = sandbox.run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("usage:"),
            "{args:?}"
        );
    }
}
