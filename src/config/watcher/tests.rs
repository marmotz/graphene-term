use notify::event::{AccessKind, AccessMode, CreateKind, ModifyKind, RemoveKind, RenameMode};

use super::*;

const DIR: &str = "/home/user/.config/graphene";

/// Debounce of the watchers started by the tests. macOS polls every 100 ms: keep the
/// real one there.
const TEST_DEBOUNCE: Duration = if cfg!(target_os = "macos") {
    DEBOUNCE
} else {
    Duration::from_millis(50)
};
/// Time without a report after which no other one is expected.
const QUIET: Duration = TEST_DEBOUNCE.saturating_mul(3);

/// Starts a watcher on `dir` and waits until it reports a change, so that it has set
/// its watches.
fn start_watcher(dir: &Path) -> mpsc::Receiver<()> {
    let (sender, receiver) = mpsc::channel();
    spawn_debounced(dir.to_path_buf(), TEST_DEBOUNCE, move || {
        sender.send(()).unwrap();
    });
    let probe = dir.join(KEYBINDINGS_FILE);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        std::fs::write(&probe, "").unwrap();
        if receiver.recv_timeout(TEST_DEBOUNCE * 2).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "the watcher does not start");
    }
    while receiver.recv_timeout(QUIET).is_ok() {}
    receiver
}

fn event(kind: EventKind, path: &str) -> Event {
    Event::new(kind).add_path(PathBuf::from(path))
}

#[test]
fn config_keybindings_and_theme_files_are_watched() {
    let dir = Path::new(DIR);
    assert!(watched_file(&dir.join("config.toml"), dir));
    assert!(watched_file(&dir.join("keybindings.toml"), dir));
    assert!(watched_file(&dir.join("triggers.toml"), dir));
    assert!(watched_file(&dir.join("themes/mine.toml"), dir));
    assert!(watched_file(&dir.join("shaders/glow.wgsl"), dir));
    assert!(watched_file(&dir.join("profiles/prod.toml"), dir));
    assert!(watched_file(&dir.join("layouts/dev.toml"), dir));
}

#[test]
fn other_files_are_not_watched() {
    let dir = Path::new(DIR);
    for path in [
        "config.toml~",
        "keybindings.toml~",
        ".keybindings.toml.4242.0.tmp",
        ".config.toml.swp",
        "config.toml.tmp",
        ".config.toml.4242.0.tmp",
        "4913",
        "themes",
        "themes/notes.txt",
        "themes/old/mine.toml",
        "shaders/notes.txt",
        "glow.wgsl",
        "other.toml",
    ] {
        assert!(!watched_file(&dir.join(path), dir), "{path}");
    }
    assert!(!watched_file(Path::new("/tmp/config.toml"), dir));
}

#[test]
fn writes_renames_and_removals_are_relevant() {
    let dir = Path::new(DIR);
    let config = format!("{DIR}/config.toml");
    for kind in [
        EventKind::Create(CreateKind::File),
        EventKind::Modify(ModifyKind::Any),
        EventKind::Modify(ModifyKind::Name(RenameMode::To)),
        EventKind::Remove(RemoveKind::File),
    ] {
        assert!(
            is_relevant(&event(kind, &config), dir, &HashSet::new()),
            "{kind:?}"
        );
    }
}

#[test]
fn a_rename_onto_the_config_file_is_relevant() {
    // `sed -i` and vim write a temporary file, then rename it over `config.toml`.
    let dir = Path::new(DIR);
    let rename = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
        .add_path(PathBuf::from(format!("{DIR}/sedAb12Cd")))
        .add_path(PathBuf::from(format!("{DIR}/config.toml")));
    assert!(is_relevant(&rename, dir, &HashSet::new()));
}

#[test]
fn reads_are_not_relevant() {
    let dir = Path::new(DIR);
    let config = format!("{DIR}/config.toml");
    for kind in [
        EventKind::Access(AccessKind::Open(AccessMode::Any)),
        EventKind::Access(AccessKind::Close(AccessMode::Read)),
    ] {
        assert!(
            !is_relevant(&event(kind, &config), dir, &HashSet::new()),
            "{kind:?}"
        );
    }
}

#[test]
fn debounce_fires_once_after_the_last_event() {
    let start = Instant::now();
    let mut debounce = Debounce::new(DEBOUNCE);
    assert_eq!(debounce.wait(start), None);
    assert!(!debounce.fire(start));

    debounce.touch(start);
    debounce.touch(start + Duration::from_millis(60));
    assert_eq!(
        debounce.wait(start + Duration::from_millis(100)),
        Some(Duration::from_millis(60))
    );
    assert!(!debounce.fire(start + Duration::from_millis(150)));

    assert!(debounce.fire(start + Duration::from_millis(160)));
    assert!(!debounce.fire(start + Duration::from_millis(500)));
    assert_eq!(debounce.wait(start + Duration::from_millis(500)), None);
}

#[test]
fn past_deadline_waits_zero() {
    let start = Instant::now();
    let mut debounce = Debounce::new(DEBOUNCE);
    debounce.touch(start);
    assert_eq!(
        debounce.wait(start + Duration::from_secs(1)),
        Some(Duration::ZERO)
    );
}

#[test]
fn a_rename_over_the_config_file_is_reported_once_and_reads_are_not() {
    let dir = std::env::temp_dir().join(format!("graphene-watcher-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join(CONFIG_FILE);
    std::fs::write(&config, "").unwrap();

    let receiver = start_watcher(&dir);

    // What `sed -i` does: a temporary file renamed over the original.
    let temporary = dir.join("sedXyZ");
    std::fs::write(&temporary, "[font]\nsize = 12\n").unwrap();
    std::fs::rename(&temporary, &config).unwrap();
    receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        receiver.recv_timeout(QUIET).is_err(),
        "one burst, one change"
    );

    std::fs::read_to_string(&config).unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    assert!(
        receiver.recv_timeout(QUIET).is_err(),
        "reads and other files are ignored"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn changes_to_the_targets_of_links_are_reported() {
    use std::os::unix::fs::symlink;

    let base = std::env::temp_dir().join(format!(
        "graphene-watcher-links-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("graphene");
    let dotfiles = base.join("dotfiles");
    std::fs::create_dir_all(dir.join(THEMES_DIR)).unwrap();
    std::fs::create_dir_all(&dotfiles).unwrap();
    std::fs::write(dotfiles.join("config.toml"), "").unwrap();
    std::fs::write(dotfiles.join("mine.toml"), "").unwrap();
    symlink(dotfiles.join("config.toml"), dir.join(CONFIG_FILE)).unwrap();
    symlink(
        "../../dotfiles/mine.toml",
        dir.join(THEMES_DIR).join("mine.toml"),
    )
    .unwrap();

    let receiver = start_watcher(&dir);
    let expect_one_change = |what: &str| {
        receiver
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| panic!("{what} is not reported"));
        while receiver.recv_timeout(QUIET).is_ok() {}
    };

    std::fs::write(dotfiles.join("config.toml"), "[font]\nsize = 12\n").unwrap();
    expect_one_change("a write to the target of config.toml");
    std::fs::write(dotfiles.join("mine.toml"), "# x\n").unwrap();
    expect_one_change("a write to the target of a theme");

    std::fs::write(dotfiles.join("notes.txt"), "x").unwrap();
    assert!(
        receiver.recv_timeout(QUIET).is_err(),
        "other files next to a target are ignored"
    );

    // A link pointed elsewhere after startup.
    let other = base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("config.toml"), "").unwrap();
    std::fs::remove_file(dir.join(CONFIG_FILE)).unwrap();
    symlink(other.join("config.toml"), dir.join(CONFIG_FILE)).unwrap();
    expect_one_change("a link pointed elsewhere");
    std::fs::write(other.join("config.toml"), "[font]\nsize = 13\n").unwrap();
    expect_one_change("a write to the new target");

    std::fs::remove_dir_all(&base).unwrap();
}
