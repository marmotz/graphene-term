use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;

use super::*;

/// A directory of its own, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "graphene-watch-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("temporary directory");
        let dir = Self(dir.canonicalize().expect("canonical directory"));
        for (path, content) in files {
            dir.write(path, content);
        }
        dir
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        let parent = path.parent().expect("parent directory");
        std::fs::create_dir_all(parent).expect("directories");
        std::fs::write(path, content).expect("file");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            log::debug!("{}: {error}", self.0.display());
        }
    }
}

fn patterns(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

fn ignored(dir: &TempDir, root: &str, extra: &str, path: &str) -> bool {
    let root = if root.is_empty() {
        dir.0.clone()
    } else {
        dir.0.join(root)
    };
    let full = root.join(path);
    Ignores::new(&root, &patterns(extra)).ignored(&full, path.ends_with('/'))
}

#[test]
fn the_gitignore_files_apply_down_the_tree() {
    let dir = TempDir::new(&[
        (".gitignore", "target/\n*.log\n"),
        ("src/.gitignore", "!keep.log\ngenerated.rs\n"),
    ]);
    for path in [
        "target/",
        "target/debug/app",
        "a.log",
        "src/a.log",
        "src/generated.rs",
    ] {
        assert!(ignored(&dir, "", "", path), "{path}");
    }
    for path in ["src/main.rs", "src/keep.log", "generated.rs", ".env"] {
        assert!(!ignored(&dir, "", "", path), "{path}");
    }
}

#[test]
fn the_git_directory_is_always_ignored() {
    let dir = TempDir::new(&[]);
    assert!(ignored(&dir, "", "!.git", ".git/index"));
    assert!(ignored(&dir, "", "", "sub/.git/HEAD"));
}

#[test]
fn the_rules_above_the_watched_directory_apply_within_a_repository() {
    let dir = TempDir::new(&[
        (".git/HEAD", "ref"),
        (".gitignore", "*.tmp\nweb/\n"),
        ("web/src/a", ""),
    ]);
    assert!(ignored(&dir, "web/src", "", "x.tmp"));
    // The watched directory itself is watched even when a rule above names it.
    assert!(!ignored(&dir, "web", "", "src/main.ts"));
    let outside = TempDir::new(&[(".gitignore", "*.tmp\n"), ("sub/a", "")]);
    assert!(!ignored(&outside, "sub", "", "x.tmp"), "no repository");
}

#[test]
fn the_patterns_of_the_user_come_on_top() {
    let dir = TempDir::new(&[(".gitignore", "*.log\n")]);
    assert!(ignored(&dir, "", "*.md docs/", "README.md"));
    assert!(ignored(&dir, "", "*.md docs/", "docs/guide.txt"));
    assert!(!ignored(&dir, "", "!app.log", "app.log"));
}

#[test]
fn only_the_directories_not_ignored_are_watched() {
    let dir = TempDir::new(&[
        (".gitignore", "target/\n"),
        ("target/debug/app", ""),
        (".git/objects/a", ""),
        ("src/app/main.rs", ""),
        ("docs/a.md", ""),
    ]);
    let mut found = Ignores::new(&dir.0, &patterns("docs/")).directories(&dir.0);
    found.sort();
    assert_eq!(
        found,
        [dir.0.clone(), dir.0.join("src"), dir.0.join("src/app")]
    );
}

#[test]
fn a_changed_gitignore_is_read_again() {
    let dir = TempDir::new(&[(".gitignore", "*.log\n")]);
    let mut ignores = Ignores::new(&dir.0, &[]);
    let log = dir.0.join("a.log");
    assert!(ignores.ignored(&log, false));
    dir.write(".gitignore", "");
    ignores.reload();
    assert!(!ignores.ignored(&log, false));
}

#[test]
fn reading_a_file_is_not_a_change() {
    for kind in [
        EventKind::Access(AccessKind::Open(AccessMode::Any)),
        EventKind::Access(AccessKind::Close(AccessMode::Read)),
        EventKind::Other,
    ] {
        assert!(!changes(kind), "{kind:?}");
    }
    assert!(changes(EventKind::Access(AccessKind::Close(
        AccessMode::Write
    ))));
    assert!(changes(EventKind::Create(CreateKind::File)));
}

#[test]
fn an_invalid_pattern_is_named() {
    assert_eq!(check_patterns(&patterns("*.log build/")), Ok(()));
    assert_eq!(check_patterns(&patterns("ok a{b")), Err("a{b".to_owned()));
}

/// A watch of `dir`, ready to report changes.
fn watching(dir: &TempDir) -> (FileWatcher, Receiver<Signal>) {
    let (sender, receiver) = mpsc::channel();
    let watcher = spawn(dir.0.clone(), Vec::new(), move |signal| {
        // The test stopped listening.
        if sender.send(signal).is_err() {
            log::debug!("signal after the end of the test");
        }
    })
    .expect("watch thread");
    assert_eq!(next(&receiver), Signal::Ready);
    (watcher, receiver)
}

/// The next signal, waited for long enough for a loaded machine.
fn next(receiver: &Receiver<Signal>) -> Signal {
    receiver
        .recv_timeout(Duration::from_secs(20))
        .expect("a signal of the watch")
}

#[test]
fn a_written_file_is_reported() {
    let dir = TempDir::new(&[("src/main.rs", "")]);
    let (_watcher, signals) = watching(&dir);
    dir.write("src/main.rs", "fn main() {}");
    assert_eq!(next(&signals), Signal::Changed);
}

#[test]
fn a_file_of_a_new_directory_is_reported() {
    let dir = TempDir::new(&[]);
    let (_watcher, signals) = watching(&dir);
    std::fs::create_dir(dir.0.join("new")).expect("directory");
    assert_eq!(next(&signals), Signal::Changed);
    dir.write("new/file", "content");
    assert_eq!(next(&signals), Signal::Changed);
}

#[test]
fn a_removed_directory_ends_the_watch() {
    let dir = TempDir::new(&[("sub/a", "")]);
    let (_watcher, signals) = watching(&dir);
    std::fs::remove_dir_all(&dir.0).expect("removed");
    // The removal of the files may be reported first.
    let end = loop {
        match next(&signals) {
            Signal::Changed => {}
            other => break other,
        }
    };
    assert_eq!(end, Signal::Failed(End::DirectoryGone));
}

#[test]
fn a_missing_directory_cannot_be_watched() {
    let (sender, receiver) = mpsc::channel();
    let _watcher = spawn("/nonexistent-graphene".into(), Vec::new(), move |signal| {
        sender.send(signal).expect("listening");
    })
    .expect("watch thread");
    assert_eq!(next(&receiver), Signal::Failed(End::DirectoryGone));
}
