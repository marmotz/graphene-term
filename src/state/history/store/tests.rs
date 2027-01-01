use super::*;
use crate::platform::keychain::Secret;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "graphene-history-store-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn history(&self) -> PathBuf {
        self.0.join("history")
    }

    fn open(&self) -> Store {
        Store::open(&self.history(), &key("1f")).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn key(byte: &str) -> Key {
    Key::from_hex(Secret::new(byte.repeat(32))).unwrap()
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

/// A block of `command`, started `seconds` after the epoch, printing `text`.
fn record(seconds: u64, command: &str, text: &str) -> Record {
    let mut fingerprint = [0; 32];
    fingerprint[..8].copy_from_slice(&seconds.to_le_bytes());
    Record {
        fingerprint: Fingerprint(fingerprint),
        date: at(seconds),
        duration: Some(Duration::from_millis(1500)),
        exit_code: Some(0),
        interrupted: false,
        command: command.to_owned(),
        directory: Some(PathBuf::from("/home/user/project")),
        host: None,
        header: format!("\x1b[32m$\x1b[0m {command}\n"),
        output: format!("\x1b[1m{text}\x1b[0m\n"),
        text: format!("{text}\n"),
    }
}

fn commands(store: &Store, filter: &Filter) -> Vec<String> {
    store
        .list(filter, 0, 100)
        .unwrap()
        .into_iter()
        .map(|block| block.command)
        .collect()
}

fn search(store: &Store, text: &str) -> Vec<String> {
    commands(
        store,
        &Filter {
            search: text.to_owned(),
            ..Filter::default()
        },
    )
}

/// Whether the bytes of `needle` are in a file of the history.
fn on_disk(dir: &Path, needle: &str) -> bool {
    fs::read_dir(dir).unwrap().any(|entry| {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        bytes
            .windows(needle.len())
            .any(|window| window == needle.as_bytes())
    })
}

/// Bytes `store` takes on disk.
fn size(store: &Store) -> Result<u64, StoreError> {
    size_on_disk(store.path.parent().unwrap())
}

#[test]
fn a_block_is_read_back_whole() {
    let temp = TempDir::new();
    let store = temp.open();
    let mut remote = record(10, "ls", "file");
    remote.host = Some("user@example".to_owned());
    remote.directory = Some(PathBuf::from(std::ffi::OsString::from_vec(vec![
        b'/', 0xff,
    ])));
    let mut unknown = record(20, "true", "");
    unknown.exit_code = None;
    unknown.duration = None;
    unknown.directory = None;

    assert!(store.insert(&remote).unwrap());
    assert!(store.insert(&unknown).unwrap());

    let listed = store.list(&Filter::default(), 0, 10).unwrap();
    assert_eq!(listed[0].command, "true");
    assert_eq!(store.get(listed[0].id).unwrap().unwrap(), unknown);
    assert_eq!(store.get(listed[1].id).unwrap().unwrap(), remote);
    assert_eq!(store.get(999).unwrap(), None);
}

#[test]
fn the_database_is_private_and_encrypted() {
    let temp = TempDir::new();
    let store = temp.open();
    store
        .insert(&record(1, "echo marker-command", "marker-output"))
        .unwrap();
    let dir = temp.history();

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700);
    for file in ["history.db", "history.db-wal"] {
        assert_eq!(mode(&dir.join(file)), 0o600, "{file}");
    }
    assert!(!on_disk(&dir, "marker"));
    drop(store);
    assert!(!on_disk(&dir, "marker"));
    assert!(!on_disk(&dir, "SQLite format"));
}

#[test]
fn the_database_is_in_wal_mode_with_incremental_vacuum() {
    let temp = TempDir::new();
    let store = temp.open();
    let pragma = |name: &str| -> Value {
        store
            .connection
            .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .unwrap()
    };

    assert_eq!(pragma("journal_mode"), Value::Text("wal".to_owned()));
    assert_eq!(pragma("auto_vacuum"), Value::Integer(2));
    assert_eq!(pragma("busy_timeout"), Value::Integer(5000));
}

#[test]
fn another_key_does_not_open_the_database() {
    let temp = TempDir::new();
    drop(temp.open());

    let error = Store::open(&temp.history(), &key("2e")).unwrap_err();

    assert!(matches!(error, StoreError::WrongKey), "{error}");
}

#[test]
fn a_database_of_a_newer_version_is_refused() {
    let temp = TempDir::new();
    temp.open().set_meta("schema", 2).unwrap();

    let error = Store::open(&temp.history(), &key("1f")).unwrap_err();

    assert!(matches!(error, StoreError::NewerSchema(2)), "{error}");
}

#[test]
fn the_activation_date_is_the_creation_one_until_set() {
    let temp = TempDir::new();
    let before = SystemTime::now() - Duration::from_secs(1);
    let store = temp.open();
    let created = store.activated_at().unwrap().unwrap();
    assert!(created > before);
    assert_eq!(temp.open().activated_at().unwrap(), Some(created));

    store.set_activated_at(at(42)).unwrap();

    assert_eq!(temp.open().activated_at().unwrap(), Some(at(42)));
}

#[test]
fn a_known_fingerprint_is_ignored() {
    let temp = TempDir::new();
    let store = temp.open();
    assert!(store.insert(&record(1, "first", "")).unwrap());

    assert!(!store.insert(&record(1, "second", "")).unwrap());

    assert_eq!(commands(&store, &Filter::default()), ["first"]);
}

#[test]
fn windows_write_the_same_database_together() {
    let temp = TempDir::new();
    let windows: Vec<_> = (0..4_u64)
        .map(|window| {
            let dir = temp.history();
            thread::spawn(move || {
                let store = Store::open(&dir, &key("1f")).unwrap();
                for index in 0..20 {
                    let block = record(window * 100 + index, "cmd", "");
                    assert!(store.insert(&block).unwrap());
                }
            })
        })
        .collect();
    for window in windows {
        window.join().unwrap();
    }

    assert_eq!(commands(&temp.open(), &Filter::default()).len(), 80);
}

#[test]
fn a_listing_is_paged_with_the_most_recent_first() {
    let temp = TempDir::new();
    let store = temp.open();
    for (seconds, command) in [(2, "two"), (1, "one"), (3, "three")] {
        store.insert(&record(seconds, command, "")).unwrap();
    }

    let page = |offset| -> Vec<String> {
        store
            .list(&Filter::default(), offset, 2)
            .unwrap()
            .into_iter()
            .map(|block| block.command)
            .collect()
    };

    assert_eq!(page(0), ["three", "two"]);
    assert_eq!(page(2), ["one"]);
}

#[test]
fn a_search_reads_the_command_and_the_output_whatever_the_case() {
    let temp = TempDir::new();
    let store = temp.open();
    store.insert(&record(1, "cargo test", "3 passed")).unwrap();
    store
        .insert(&record(2, "git log", "Fix the \"CARGO\" build"))
        .unwrap();

    assert_eq!(search(&store, "cargo"), ["git log", "cargo test"]);
    assert_eq!(search(&store, "PASSED"), ["cargo test"]);
    // The inside of a word, and characters of the search syntax.
    assert_eq!(search(&store, "asse"), ["cargo test"]);
    assert_eq!(search(&store, "\"CARGO\" "), ["git log"]);
    assert!(search(&store, "cargo AND git").is_empty());
}

#[test]
fn a_search_shorter_than_a_trigram_takes_every_character_literally() {
    let temp = TempDir::new();
    let store = temp.open();
    store.insert(&record(1, "ls", "a_b 100%")).unwrap();
    store.insert(&record(2, "df", "axb 100 \\")).unwrap();

    assert_eq!(search(&store, "LS"), ["ls"]);
    assert_eq!(search(&store, "_b"), ["ls"]);
    assert_eq!(search(&store, "%"), ["ls"]);
    assert_eq!(search(&store, "\\"), ["df"]);
}

#[test]
fn filters_combine() {
    let temp = TempDir::new();
    let store = temp.open();
    let mut failed = record(1, "false", "");
    failed.exit_code = Some(1);
    let mut unknown = record(2, "unknown", "");
    unknown.exit_code = None;
    let mut remote = record(3, "remote", "");
    remote.host = Some("user@example".to_owned());
    remote.directory = Some(PathBuf::from("/srv"));
    for block in [&failed, &unknown, &remote] {
        store.insert(block).unwrap();
    }
    let listed = |filter: Filter| commands(&store, &filter);

    assert_eq!(
        listed(Filter {
            failed: true,
            ..Filter::default()
        }),
        ["false"]
    );
    assert_eq!(
        listed(Filter {
            directory: Some(PathBuf::from("/srv")),
            ..Filter::default()
        }),
        ["remote"]
    );
    assert_eq!(
        listed(Filter {
            host: Some(HostFilter::Local),
            ..Filter::default()
        }),
        ["unknown", "false"]
    );
    assert_eq!(
        listed(Filter {
            host: Some(HostFilter::Remote("user@example".to_owned())),
            ..Filter::default()
        }),
        ["remote"]
    );
    assert_eq!(
        listed(Filter {
            since: Some(at(2)),
            until: Some(at(3)),
            ..Filter::default()
        }),
        ["unknown"]
    );
    assert!(
        listed(Filter {
            search: "false".to_owned(),
            host: Some(HostFilter::Remote("user@example".to_owned())),
            ..Filter::default()
        })
        .is_empty()
    );
    assert_eq!(store.hosts().unwrap(), ["user@example"]);
}

#[test]
fn an_erased_block_is_gone_and_is_not_recorded_again() {
    let temp = TempDir::new();
    let store = temp.open();
    let block = record(1, "secret-command", "secret-output");
    store.insert(&block).unwrap();
    let id = store.list(&Filter::default(), 0, 1).unwrap()[0].id;

    store.erase(id).unwrap();

    assert_eq!(store.get(id).unwrap(), None);
    assert!(commands(&store, &Filter::default()).is_empty());
    assert!(search(&store, "secret").is_empty());
    assert!(!store.insert(&block).unwrap());
    let kept: i64 = store
        .connection
        .query_row(
            "SELECT count(*) FROM blocks WHERE deleted = 1 AND command IS NULL
             AND output IS NULL AND text IS NULL AND header IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
}

#[test]
fn erasing_a_period_keeps_the_other_blocks() {
    let temp = TempDir::new();
    let store = temp.open();
    for seconds in 1..=4 {
        store
            .insert(&record(seconds, &format!("cmd{seconds}"), ""))
            .unwrap();
    }
    let period = Filter {
        since: Some(at(2)),
        until: Some(at(4)),
        ..Filter::default()
    };

    assert_eq!(store.erase_matching(&period).unwrap(), 2);

    assert_eq!(commands(&store, &Filter::default()), ["cmd4", "cmd1"]);
    assert!(!store.insert(&record(2, "cmd2", "")).unwrap());
}

#[test]
fn erasing_everything_dates_the_erasure() {
    let temp = TempDir::new();
    let store = temp.open();
    store.insert(&record(1, "one", "")).unwrap();
    assert_eq!(store.erased_at().unwrap(), None);
    let before = SystemTime::now() - Duration::from_secs(1);

    store.erase_all().unwrap();

    assert!(commands(&store, &Filter::default()).is_empty());
    assert!(store.erased_at().unwrap().unwrap() > before);
    assert!(size(&store).unwrap() < 100_000);
    // No fingerprint is left: the date of the erasure filters the replays.
    assert!(store.insert(&record(1, "one", "")).unwrap());
}

#[test]
fn a_purge_removes_the_blocks_older_than_the_limit() {
    let temp = TempDir::new();
    let store = temp.open();
    for (seconds, command) in [(10, "old"), (60, "limit"), (90, "new")] {
        store.insert(&record(seconds, command, "")).unwrap();
    }

    let removed = store
        .purge(Duration::from_secs(40), u64::MAX, at(100))
        .unwrap();

    assert_eq!(removed, 1);
    assert_eq!(commands(&store, &Filter::default()), ["new", "limit"]);
}

#[test]
fn a_purge_removes_the_oldest_blocks_until_the_database_fits() {
    const LIMIT: u64 = 512 * 1024;
    let temp = TempDir::new();
    let store = temp.open();
    for seconds in 1..=100_u64 {
        // Words that differ, as an output does, so that the index is not trivial.
        let text: String = (0..1000)
            .map(|word| format!("w{} ", seconds * 7919 + word * 31))
            .collect();
        store
            .insert(&record(seconds, &format!("cmd{seconds}"), &text))
            .unwrap();
    }
    let full = size(&store).unwrap();
    assert!(full > 2 * LIMIT, "{full}");

    let removed = store.purge(Duration::MAX, LIMIT, at(1000)).unwrap();

    assert!(size(&store).unwrap() <= LIMIT, "{}", size(&store).unwrap());
    let left = commands(&store, &Filter::default());
    assert_eq!(left.len() + removed, 100);
    assert_eq!(left[0], "cmd100");
    assert_eq!(left[left.len() - 1], format!("cmd{}", removed + 1));
    // Not much more than needed.
    let size = size(&store).unwrap();
    assert!(size > LIMIT / 2, "{} blocks left, {size} bytes", left.len());
    // Nothing more to remove.
    assert_eq!(store.purge(Duration::MAX, LIMIT, at(1000)).unwrap(), 0);
}

#[test]
fn a_limit_smaller_than_an_empty_database_removes_every_block_and_stops() {
    let temp = TempDir::new();
    let store = temp.open();
    store.insert(&record(1, "one", "")).unwrap();

    assert_eq!(store.purge(Duration::MAX, 0, at(2)).unwrap(), 1);
}

#[test]
fn an_interrupted_block_says_so_until_it_is_erased() {
    let temp = TempDir::new();
    let store = temp.open();
    let mut interrupted = record(1, "make", "working");
    interrupted.exit_code = None;
    interrupted.interrupted = true;
    store.insert(&interrupted).unwrap();
    store.insert(&record(2, "ls", "file")).unwrap();

    let listed = store.list(&Filter::default(), 0, 10).unwrap();

    let flags: Vec<bool> = listed.iter().map(|block| block.interrupted).collect();
    assert_eq!(flags, [false, true]);
    let id = listed[1].id;
    assert_eq!(store.get(id).unwrap(), Some(interrupted));
    store.erase(id).unwrap();
    assert_eq!(store.get(id).unwrap(), None);
}

#[test]
fn fetching_follows_the_fingerprints_and_leaves_out_the_missing_ones() {
    let temp = TempDir::new();
    let store = temp.open();
    let first = record(1, "make", "built");
    let erased = record(2, "cat secret", "gone");
    let last = record(3, "ls", "file");
    for block in [&last, &erased, &first] {
        store.insert(block).unwrap();
    }
    let listed = store.list(&Filter::default(), 0, 10).unwrap();
    store.erase(listed[1].id).unwrap();
    let never = record(4, "excluded", "");

    let fetched = store
        .fetch(&[
            first.fingerprint,
            erased.fingerprint,
            never.fingerprint,
            last.fingerprint,
        ])
        .unwrap();

    assert_eq!(fetched, [first, last]);
}

#[test]
fn the_previous_run_is_the_latest_one_of_the_command_folder_and_host() {
    let temp = TempDir::new();
    let store = temp.open();
    let run = |seconds, change: fn(&mut Record)| {
        let mut run = record(seconds, "make", &format!("run {seconds}"));
        change(&mut run);
        assert!(store.insert(&run).unwrap());
    };
    run(10, |_| {});
    run(20, |_| {});
    run(30, |run| run.command = "make test".to_owned());
    run(31, |run| run.directory = None);
    run(32, |run| run.host = Some("me@box".to_owned()));
    run(33, |run| run.interrupted = true);
    run(40, |_| {});
    let previous = |directory: Option<&str>, host, before| {
        store
            .previous("make", directory.map(Path::new), host, at(before))
            .unwrap()
            .map(|record| record.date)
    };
    let here = Some("/home/user/project");

    // Not the run started at that very time: it is the block searched for.
    assert_eq!(previous(here, None, 40), Some(at(20)));
    assert_eq!(previous(here, None, 50), Some(at(40)));
    assert_eq!(previous(None, None, 50), Some(at(31)));
    assert_eq!(previous(here, Some("me@box"), 50), Some(at(32)));
    assert_eq!(previous(here, None, 10), None);
    assert_eq!(previous(Some("/srv"), None, 50), None);

    let listed = store.list(&Filter::default(), 0, 1).unwrap();
    store.erase(listed[0].id).unwrap();
    assert_eq!(previous(here, None, 50), Some(at(20)));
}
