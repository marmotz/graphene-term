use super::*;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::theme::tab_color::NamedTabColor;
use crate::workspace::groups::TabGroup;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("graphene-session-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn snapshot() -> WindowSnapshot {
    WindowSnapshot {
        version: SESSION_VERSION,
        kind: WindowKind::Normal,
        window: WindowState {
            width: 1000,
            height: 700,
            maximized: false,
        },
        placement: Some(Placement {
            x: 20,
            y: -5,
            monitor: Some("HDMI-1".to_owned()),
        }),
        tabs: vec![
            TabSnapshot {
                id: Uuid::from_u128(1),
                title: Some("build".to_owned()),
                color: None,
                icon: None,
                group: None,
                tree: NodeSnapshot::Split {
                    axis: Axis::Vertical,
                    ratio: 0.25,
                    first: Box::new(NodeSnapshot::Pane {
                        cwd: Some(PathBuf::from("/tmp")),
                        font_offset: 3.0,
                        profile: None,
                        private: false,
                    }),
                    second: Box::new(NodeSnapshot::Pane {
                        cwd: None,
                        font_offset: 0.0,
                        profile: None,
                        private: false,
                    }),
                },
                active: 1,
                zoomed: true,
            },
            TabSnapshot {
                id: Uuid::from_u128(2),
                title: None,
                color: None,
                icon: None,
                group: None,
                tree: NodeSnapshot::Pane {
                    cwd: Some(PathBuf::from("/")),
                    font_offset: -2.0,
                    profile: None,
                    private: false,
                },
                active: 0,
                zoomed: false,
            },
        ],
        groups: Vec::new(),
        active_tab: 1,
        closed_at: Some(1_700_000_000),
    }
}

#[test]
fn a_window_handed_over_is_reopened_once_by_the_process_given_its_file() {
    let dir = TempDir::new("hand-over");
    let first = hand_over(&dir.0, &snapshot()).unwrap();
    let second = hand_over(&dir.0, &snapshot()).unwrap();
    assert_ne!(first, second);
    // No other launch reopens it.
    let (_instance, restored) = start(&dir.0, WindowKind::Normal, |_| Ok(())).unwrap();
    assert_eq!(restored, None);
    // With the session saved, then without.
    let (_adopted, restored) = adopt(&dir.0, &first).unwrap();
    assert_eq!(restored, Some(snapshot()));
    assert_eq!(take(&dir.0, &second), Some(snapshot()));
    assert!(!first.exists() && !second.exists());
    assert_eq!(take(&dir.0, &second), None);
}

#[test]
fn only_a_file_handed_over_is_taken() {
    let dir = TempDir::new("take-other");
    fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join("1-2.json");
    fs::write(&file, "{}").unwrap();
    assert_eq!(take(&dir.0, &file), None);
    assert!(file.exists());
}

#[test]
fn a_window_no_process_could_reopen_is_restored_by_the_next_launch() {
    let dir = TempDir::new("give-back");
    let file = hand_over(&dir.0, &snapshot()).unwrap();
    let kept = give_back(&file).unwrap();
    assert!(!file.exists() && kept.exists());
    let (_instance, restored) = start(&dir.0, WindowKind::Normal, |_| Ok(())).unwrap();
    assert_eq!(restored, Some(snapshot()));
}

#[test]
fn a_discarded_session_is_not_restored() {
    let dir = TempDir::new("discard");
    let mut saver = SessionSaver::new(Instance::claim(&dir.0).unwrap(), Instant::now());
    saver.save(&snapshot());
    assert!(saver.file().exists());
    saver.discard();
    let (_instance, restored) = start(&dir.0, WindowKind::Normal, |_| Ok(())).unwrap();
    assert_eq!(restored, None);
}

#[test]
fn loading_reads_the_snapshot_back_and_leaves_the_file() {
    let dir = TempDir::new("round-trip");
    let file = dir.0.join("1-2.json");
    assert_eq!(WindowSnapshot::load(&file), None, "missing file");
    atomic_file::write_json(&file, &snapshot()).unwrap();
    assert_eq!(WindowSnapshot::load(&file), Some(snapshot()));
    assert!(file.exists());
}

#[test]
fn font_offset_is_left_out_of_the_file_at_zero() {
    let pane = |font_offset| {
        serde_json::to_value(NodeSnapshot::Pane {
            cwd: None,
            font_offset,
            profile: None,
            private: false,
        })
        .unwrap()
    };
    assert_eq!(pane(0.0), serde_json::json!({ "Pane": { "cwd": null } }));
    assert_eq!(
        pane(1.5),
        serde_json::json!({ "Pane": { "cwd": null, "font_offset": 1.5 } })
    );
}

#[test]
fn groups_are_read_back_and_absent_from_older_files() {
    let mut saved = snapshot();
    saved.groups = vec![TabGroup {
        id: Uuid::from_u128(7),
        name: "api".to_owned(),
        color: TabColor::Named(NamedTabColor::Green),
        collapsed: true,
    }];
    saved.tabs[0].group = Some(Uuid::from_u128(7));
    let mut json = serde_json::to_value(&saved).unwrap();
    assert_eq!(json["groups"][0]["color"], "green");
    assert_eq!(
        serde_json::from_value::<WindowSnapshot>(json.clone()).unwrap(),
        saved
    );
    let object = json.as_object_mut().unwrap();
    object.remove("groups");
    object["tabs"][0].as_object_mut().unwrap().remove("group");
    let old: WindowSnapshot = serde_json::from_value(json).unwrap();
    assert_eq!(old, snapshot());
}

#[test]
fn a_tab_saved_without_id_gets_a_new_one() {
    let text = r#"{"title":null,"tree":{"Pane":{"cwd":null}},"active":0,"zoomed":false}"#;
    let first: TabSnapshot = serde_json::from_str(text).unwrap();
    let second: TabSnapshot = serde_json::from_str(text).unwrap();
    assert_eq!(first.id.get_version_num(), 7);
    assert_ne!(first.id, second.id);
    // Once saved, it is kept.
    let saved = serde_json::to_string(&first).unwrap();
    assert_eq!(serde_json::from_str::<TabSnapshot>(&saved).unwrap(), first);
}

#[test]
fn corrupt_file_or_unknown_version_is_ignored_and_removed() {
    let dir = TempDir::new("corrupt");
    fs::create_dir_all(&dir.0).unwrap();
    let mut newer = serde_json::to_value(snapshot()).unwrap();
    newer["version"] = 2.into();
    newer["tabs"] = "a format to come".into();
    let newer = newer.to_string();
    for text in [
        "{ \"version\": ",
        "{ \"version\": 1, \"tabs\": 3 }",
        "[]",
        &newer,
    ] {
        let file = dir.0.join("1-2.json");
        fs::write(&file, text).unwrap();
        assert_eq!(WindowSnapshot::load(&file), None, "{text}");
        assert!(!file.exists(), "{text}");
    }
}

#[test]
fn only_windows_launched_plainly_take_part() {
    // Ordinary windows and the quick terminal alike.
    assert!(participates(false, false, false));
    // `-e`, `--columns`/`--lines`, `--no-restore`.
    assert!(!participates(true, false, false));
    assert!(!participates(false, true, false));
    assert!(!participates(false, false, true));
}

#[test]
fn an_instance_is_alive_while_it_holds_its_lock() {
    let dir = TempDir::new("alive");
    let instance = Instance::claim(&dir.0).unwrap();
    let lock = instance.file().with_extension("lock");
    assert!(lock.exists());
    assert!(!instance.file().exists());
    assert!(is_alive(&lock));
    // Checking does not take the lock away from the instance.
    assert!(is_alive(&lock));
    drop(instance);
    assert!(!is_alive(&lock));
    assert!(!is_alive(&dir.0.join("never.lock")));
}

#[test]
fn two_instances_get_distinct_files() {
    let dir = TempDir::new("distinct");
    let first = Instance::claim(&dir.0).unwrap();
    let second = Instance::claim(&dir.0).unwrap();
    assert_ne!(first.file(), second.file());
    let name = first.file().file_stem().unwrap().to_string_lossy();
    let (pid, _) = name.split_once('-').unwrap();
    assert_eq!(pid, std::process::id().to_string());
}

fn modified(file: &Path) -> SystemTime {
    fs::metadata(file).unwrap().modified().unwrap()
}

#[test]
fn saver_writes_changes_at_most_every_interval() {
    let dir = TempDir::new("saver");
    let now = Instant::now();
    let mut saver = SessionSaver::new(Instance::claim(&dir.0).unwrap(), now);
    let mut current = snapshot();
    current.closed_at = None;

    assert_eq!(
        saver.tick(now, || current.clone()),
        now + SESSION_SAVE_INTERVAL
    );
    assert_eq!(WindowSnapshot::load(saver.file()), Some(current.clone()));

    // Not due yet: the window is not even looked at.
    current.active_tab = 0;
    let soon = now + SESSION_SAVE_INTERVAL / 2;
    let deadline = saver.tick(soon, || panic!("checked before the interval"));
    assert_eq!(deadline, now + SESSION_SAVE_INTERVAL);

    let later = now + SESSION_SAVE_INTERVAL;
    saver.tick(later, || current.clone());
    assert_eq!(WindowSnapshot::load(saver.file()).unwrap().active_tab, 0);
}

#[test]
fn saver_touches_an_unchanged_file_after_the_heartbeat() {
    let dir = TempDir::new("heartbeat");
    let now = Instant::now();
    let mut saver = SessionSaver::new(Instance::claim(&dir.0).unwrap(), now);
    saver.tick(now, snapshot);
    let old = SystemTime::now() - Duration::from_secs(3600);
    File::options()
        .write(true)
        .open(saver.file())
        .unwrap()
        .set_modified(old)
        .unwrap();

    // Unchanged, before the heartbeat: left alone.
    saver.tick(now + SESSION_SAVE_INTERVAL, snapshot);
    assert_eq!(modified(saver.file()), old);

    saver.tick(now + HEARTBEAT, snapshot);
    assert!(modified(saver.file()) > old);
    assert_eq!(WindowSnapshot::load(saver.file()), Some(snapshot()));
}

#[test]
fn finish_writes_the_final_snapshot() {
    let dir = TempDir::new("finish");
    let now = Instant::now();
    let mut saver = SessionSaver::new(Instance::claim(&dir.0).unwrap(), now);
    let mut running = snapshot();
    running.closed_at = None;
    saver.tick(now, || running.clone());
    saver.finish(&snapshot());
    assert_eq!(
        WindowSnapshot::load(saver.file()).unwrap().closed_at,
        Some(1_700_000_000)
    );
}

#[test]
fn save_writes_at_once_between_two_checks() {
    let dir = TempDir::new("save");
    let now = Instant::now();
    let mut saver = SessionSaver::new(Instance::claim(&dir.0).unwrap(), now);
    saver.tick(now, snapshot);
    let mut reset = snapshot();
    reset.tabs.truncate(1);
    reset.active_tab = 0;
    saver.save(&reset);
    assert_eq!(WindowSnapshot::load(saver.file()), Some(reset.clone()));
    // The next check sees it written: nothing new to write.
    saver.tick(now + SESSION_SAVE_INTERVAL, || reset.clone());
    assert_eq!(WindowSnapshot::load(saver.file()), Some(reset));
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn select_keeps_the_ends_within_grace_of_the_last_latest_first() {
    let (kept, dropped) = select(vec![
        ("early", at(1_000)),
        ("last", at(2_000)),
        ("close", at(2_000 - 14)),
        ("edge", at(2_000 - 15)),
    ]);
    assert_eq!(kept, vec!["last", "close"]);
    assert_eq!(dropped, vec!["edge", "early"]);
    assert_eq!(select::<()>(Vec::new()), (Vec::new(), Vec::new()));
}

#[test]
fn a_window_ends_at_its_clean_exit_else_at_its_last_write() {
    let mut saved = snapshot();
    assert_eq!(ended_at(&saved, at(5)), at(1_700_000_000));
    saved.closed_at = None;
    assert_eq!(ended_at(&saved, at(5)), at(5));
}

/// Writes in `dir` the snapshot `name` of `kind`, closed at `closed_at` or, without
/// it, last modified at `modified`.
fn saved(
    dir: &Path,
    name: &str,
    kind: WindowKind,
    closed_at: Option<u64>,
    modified: SystemTime,
) -> PathBuf {
    let file = dir.join(format!("{name}.json"));
    let mut snapshot = snapshot();
    snapshot.kind = kind;
    snapshot.closed_at = closed_at;
    snapshot.active_tab = name.len();
    atomic_file::write_json(&file, &snapshot).unwrap();
    File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    file
}

fn now_seconds() -> u64 {
    unix_seconds(SystemTime::now())
}

/// `reopen` of a launch that has no other window to hand over.
fn no_reopen(file: &Path) -> io::Result<()> {
    panic!("no window to hand over, got {}", file.display())
}

#[test]
fn start_reopens_the_last_window_and_drops_the_ones_closed_long_before() {
    let dir = TempDir::new("start");
    fs::create_dir_all(&dir.0).unwrap();
    let now = now_seconds();
    let old = SystemTime::now() - Duration::from_secs(3600);
    let last = saved(&dir.0, "1-1", WindowKind::Normal, Some(now), old);
    let close = saved(&dir.0, "2-22", WindowKind::Normal, Some(now - 5), old);
    let early = saved(&dir.0, "3-333", WindowKind::Normal, Some(now - 60), old);
    fs::write(dir.0.join("4-4.json"), "{ corrupt").unwrap();
    // The lock of an instance that died.
    fs::write(dir.0.join("1-1.lock"), "").unwrap();

    let mut handed = Vec::new();
    let (instance, restored) = start(&dir.0, WindowKind::Normal, |file| {
        handed.push(file.to_path_buf());
        Ok(())
    })
    .unwrap();
    let restored = restored.expect("a window to reopen");
    assert_eq!(restored.active_tab, 3);
    // Adopted: the file now belongs to this instance.
    assert!(!last.exists());
    assert_eq!(WindowSnapshot::load(instance.file()), Some(restored));
    // Kept for another window, handed over under a pending name; the others removed.
    let pending = dir.0.join("pending-0.json");
    assert_eq!(handed, std::slice::from_ref(&pending));
    assert!(!close.exists());
    assert_eq!(WindowSnapshot::load(&pending).unwrap().active_tab, 4);
    assert!(!early.exists());
    assert!(!dir.0.join("4-4.json").exists());
    assert!(!dir.0.join("1-1.lock").exists());
    assert!(dir.0.join(RESTORE_LOCK).exists());
}

#[test]
fn kept_windows_go_to_free_pending_names_and_a_failed_hand_over_removes_them() {
    let dir = TempDir::new("park");
    fs::create_dir_all(&dir.0).unwrap();
    let now = now_seconds();
    let old = SystemTime::now() - Duration::from_secs(3600);
    saved(&dir.0, "1-1", WindowKind::Normal, Some(now), old);
    saved(&dir.0, "2-22", WindowKind::Normal, Some(now - 1), old);
    saved(&dir.0, "3-333", WindowKind::Normal, Some(now - 2), old);
    // Left by a launch whose window has not started yet: neither picked nor reused.
    fs::write(dir.0.join("pending-0.json"), "waiting").unwrap();

    let mut handed = Vec::new();
    let (_instance, restored) = start(&dir.0, WindowKind::Normal, |file| {
        handed.push(file.to_path_buf());
        if handed.len() == 2 {
            return Err(io::Error::other("cannot start"));
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(restored.unwrap().active_tab, 3);
    let first = dir.0.join("pending-1.json");
    let second = dir.0.join("pending-2.json");
    assert_eq!(handed, [first.clone(), second.clone()]);
    assert!(first.exists());
    assert!(!second.exists());
    assert_eq!(
        fs::read_to_string(dir.0.join("pending-0.json")).unwrap(),
        "waiting"
    );
}

#[test]
fn a_handed_over_window_is_adopted_without_any_selection() {
    let dir = TempDir::new("adopt");
    fs::create_dir_all(&dir.0).unwrap();
    // A live normal window and an old end would both stop `start`.
    let _live = Instance::claim(&dir.0).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3600);
    saved(&dir.0, "pending-3", WindowKind::Normal, Some(0), old);
    let pending = dir.0.join("pending-3.json");

    let (instance, restored) = adopt(&dir.0, &pending).unwrap();
    let restored = restored.expect("the window handed over");
    assert_eq!(restored.active_tab, "pending-3".len());
    assert!(!pending.exists());
    assert_eq!(WindowSnapshot::load(instance.file()), Some(restored));
}

#[test]
fn adopting_a_missing_or_foreign_file_opens_a_fresh_window() {
    let dir = TempDir::new("adopt-missing");
    fs::create_dir_all(&dir.0).unwrap();
    let (instance, restored) = adopt(&dir.0, &dir.0.join("pending-0.json")).unwrap();
    assert_eq!(restored, None);
    assert!(!instance.file().exists());

    fs::write(dir.0.join("pending-1.json"), "{ corrupt").unwrap();
    let (instance, restored) = adopt(&dir.0, &dir.0.join("pending-1.json")).unwrap();
    assert_eq!(restored, None);
    assert!(!instance.file().exists());

    // Only a pending file of the folder: never another file of the user.
    let foreign = saved(&dir.0, "1-1", WindowKind::Normal, None, SystemTime::now());
    let (_instance, restored) = adopt(&dir.0, &foreign).unwrap();
    assert_eq!(restored, None);
    assert!(foreign.exists());
}

#[test]
fn a_crashed_window_ends_at_its_last_write() {
    let dir = TempDir::new("crash");
    fs::create_dir_all(&dir.0).unwrap();
    let now = now_seconds();
    let closed = saved(
        &dir.0,
        "1-1",
        WindowKind::Normal,
        Some(now - 60),
        SystemTime::now(),
    );
    saved(&dir.0, "2-22", WindowKind::Normal, None, SystemTime::now());

    let (_instance, restored) = start(&dir.0, WindowKind::Normal, no_reopen).unwrap();
    assert_eq!(restored.unwrap().active_tab, 4);
    assert!(!closed.exists());
}

#[test]
fn a_launch_only_reopens_a_window_of_its_kind() {
    let dir = TempDir::new("kind");
    fs::create_dir_all(&dir.0).unwrap();
    let quick = saved(
        &dir.0,
        "1-1",
        WindowKind::Quick,
        Some(now_seconds()),
        SystemTime::now(),
    );
    saved(
        &dir.0,
        "2-22",
        WindowKind::Normal,
        Some(now_seconds() - 60),
        SystemTime::now(),
    );

    let (_instance, restored) = start(&dir.0, WindowKind::Normal, no_reopen).unwrap();
    // The quick terminal, closed later, neither wins nor drops the normal window.
    assert_eq!(restored.unwrap().active_tab, 4);
    assert!(quick.exists());

    let (_instance, restored) = start(&dir.0, WindowKind::Quick, no_reopen).unwrap();
    assert_eq!(restored.unwrap().kind, WindowKind::Quick);
}

#[test]
fn the_quick_terminal_never_takes_nor_starts_an_ordinary_window() {
    let dir = TempDir::new("quick-only");
    fs::create_dir_all(&dir.0).unwrap();
    let now = now_seconds();
    let normal = saved(
        &dir.0,
        "1-1",
        WindowKind::Normal,
        Some(now),
        SystemTime::now(),
    );
    let other = saved(
        &dir.0,
        "2-2",
        WindowKind::Normal,
        Some(now),
        SystemTime::now(),
    );

    let (instance, restored) = start(&dir.0, WindowKind::Quick, no_reopen).unwrap();
    assert_eq!(restored, None);
    assert!(normal.exists());
    assert!(other.exists());
    assert!(!instance.file().exists());
}

#[test]
fn the_quick_terminal_reopens_its_last_snapshot_and_drops_the_others() {
    let dir = TempDir::new("quick-last");
    fs::create_dir_all(&dir.0).unwrap();
    let now = now_seconds();
    let old = SystemTime::now() - Duration::from_secs(3600);
    let last = saved(&dir.0, "1-1", WindowKind::Quick, Some(now), old);
    let close = saved(&dir.0, "2-22", WindowKind::Quick, Some(now - 1), old);
    let normal = saved(&dir.0, "3-333", WindowKind::Normal, Some(now), old);

    let (instance, restored) = start(&dir.0, WindowKind::Quick, no_reopen).unwrap();
    let restored = restored.expect("the quick terminal to reopen");
    assert_eq!((restored.kind, restored.active_tab), (WindowKind::Quick, 3));
    assert_eq!(WindowSnapshot::load(instance.file()), Some(restored));
    assert!(!last.exists());
    // A single quick terminal: the other one is neither kept nor handed over.
    assert!(!close.exists());
    assert!(!dir.0.join("pending-0.json").exists());
    assert!(normal.exists());
}

#[test]
fn a_live_instance_of_the_same_kind_stops_the_restoration() {
    let dir = TempDir::new("live");
    fs::create_dir_all(&dir.0).unwrap();
    let file = saved(
        &dir.0,
        "1-1",
        WindowKind::Normal,
        Some(now_seconds()),
        SystemTime::now(),
    );

    // A live quick terminal does not stop it.
    let quick = Instance::claim(&dir.0).unwrap();
    let mut running = snapshot();
    running.kind = WindowKind::Quick;
    atomic_file::write_json(quick.file(), &running).unwrap();
    // Restored, then put back for the next launches.
    let (first, restored) = start(&dir.0, WindowKind::Normal, no_reopen).unwrap();
    assert!(restored.is_some());
    fs::rename(first.file(), &file).unwrap();

    // A live normal window does, and leaves the snapshot alone.
    let (second, restored) = start(&dir.0, WindowKind::Normal, no_reopen).unwrap();
    assert_eq!(restored, None);
    assert!(file.exists());
    assert!(!second.file().exists());

    // A live instance without a file yet counts as a normal window.
    drop((first, second));
    let _starting = Instance::claim(&dir.0).unwrap();
    let (_third, restored) = start(&dir.0, WindowKind::Normal, no_reopen).unwrap();
    assert_eq!(restored, None);
    assert!(file.exists());
    drop(quick);
}

#[test]
fn a_pane_without_profile_reads_and_writes_as_before() {
    let old: NodeSnapshot = serde_json::from_str(r#"{"Pane":{"cwd":"/a"}}"#).unwrap();
    assert_eq!(
        old,
        NodeSnapshot::Pane {
            cwd: Some(PathBuf::from("/a")),
            font_offset: 0.0,
            profile: None,
            private: false,
        }
    );
    assert_eq!(
        serde_json::to_string(&old).unwrap(),
        r#"{"Pane":{"cwd":"/a"}}"#
    );
}

#[test]
fn a_pane_keeps_its_profile_and_privacy_through_the_file() {
    for (profile, private) in [(Some("prod".to_owned()), false), (None, true)] {
        let pane = NodeSnapshot::Pane {
            cwd: None,
            font_offset: 0.0,
            profile,
            private,
        };
        let text = serde_json::to_string(&pane).unwrap();
        assert_eq!(serde_json::from_str::<NodeSnapshot>(&text).unwrap(), pane);
    }
}

#[test]
fn nearest_existing_dir_climbs_to_a_parent_still_there() {
    let dir = TempDir::new("nearest");
    let inner = dir.0.join("a");
    fs::create_dir_all(&inner).unwrap();
    let home = Some(PathBuf::from("/home/someone"));
    assert_eq!(
        nearest_existing_dir(&inner, home.clone()),
        Some(inner.clone())
    );
    assert_eq!(
        nearest_existing_dir(&inner.join("gone/deeper"), home.clone()),
        Some(inner)
    );
    assert_eq!(
        nearest_existing_dir(Path::new("gone/relative"), home.clone()),
        home
    );
}

#[test]
fn a_window_goes_back_to_its_place_only_on_a_screen_still_there() {
    let placement = Placement {
        x: 20,
        y: -5,
        monitor: Some("HDMI-1".to_owned()),
    };
    let screens = || ["eDP-1", "HDMI-1"].into_iter();
    assert_eq!(
        restored_position(Some(&placement), screens()),
        Some((20, -5))
    );
    assert_eq!(
        restored_position(Some(&placement), ["eDP-1"].into_iter()),
        None
    );
    assert_eq!(restored_position(None, screens()), None);
    let unnamed = Placement {
        monitor: None,
        ..placement
    };
    assert_eq!(restored_position(Some(&unnamed), screens()), None);
}

#[test]
fn unix_seconds_counts_from_the_epoch() {
    assert_eq!(unix_seconds(UNIX_EPOCH + Duration::from_secs(42)), 42);
    assert_eq!(unix_seconds(UNIX_EPOCH - Duration::from_secs(1)), 0);
}

#[test]
fn a_launch_that_restores_nothing_keeps_only_the_last_sessions() {
    let dir = TempDir::new("unrestored");
    let now = SystemTime::now();
    let old = saved(&dir.0, "old", WindowKind::Normal, None, now - GRACE * 3);
    let recent = now - Duration::from_secs(1);
    let last = saved(&dir.0, "last", WindowKind::Normal, None, recent);
    let instance = start_unrestored(&dir.0, WindowKind::Normal).unwrap();
    assert!(!old.exists() && last.exists());
    assert!(has_last(&dir.0, WindowKind::Normal, instance.file()));
}

#[test]
fn the_last_session_is_reopened_in_a_running_process() {
    let dir = TempDir::new("reopen-last");
    let now = SystemTime::now();
    let recent = |seconds| now - Duration::from_secs(seconds);
    let first = saved(&dir.0, "a", WindowKind::Normal, None, recent(1));
    let second = saved(&dir.0, "b", WindowKind::Normal, None, recent(2));
    let instance = Instance::claim(&dir.0).unwrap();
    let mut reopened = Vec::new();
    let restored = reopen_last(&dir.0, WindowKind::Normal, instance.file(), |file| {
        reopened.push(file.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert!(restored.is_some());
    assert_eq!(reopened.len(), 1);
    assert!(!first.exists() && !second.exists());
    assert!(!has_last(&dir.0, WindowKind::Normal, instance.file()));
}

#[test]
fn a_tab_color_is_saved_and_a_file_without_one_still_reads() {
    let mut saved = snapshot();
    saved.tabs[0].color = Some("#aa3355".parse().unwrap());
    let text = serde_json::to_string(&saved).unwrap();
    assert!(text.contains("\"color\":\"#aa3355\""), "{text}");
    assert_eq!(
        serde_json::from_str::<WindowSnapshot>(&text).unwrap(),
        saved
    );
    let old = serde_json::to_string(&snapshot())
        .unwrap()
        .replace("\"color\":null,", "");
    assert!(!old.contains("color"), "{old}");
    assert_eq!(
        serde_json::from_str::<WindowSnapshot>(&old).unwrap(),
        snapshot()
    );
}

#[test]
fn a_tab_icon_is_saved_and_a_file_without_one_still_reads() {
    let mut saved = snapshot();
    saved.tabs[0].icon = Some(TabIcon::Docker);
    let text = serde_json::to_string(&saved).unwrap();
    assert!(text.contains("\"icon\":\"docker\""), "{text}");
    assert_eq!(
        serde_json::from_str::<WindowSnapshot>(&text).unwrap(),
        saved
    );
    let old = serde_json::to_string(&snapshot())
        .unwrap()
        .replace("\"icon\":null,", "");
    assert!(!old.contains("icon"), "{old}");
    assert_eq!(
        serde_json::from_str::<WindowSnapshot>(&old).unwrap(),
        snapshot()
    );
}
