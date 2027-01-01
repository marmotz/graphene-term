use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use super::*;
use crate::platform::keychain::KeychainError;
use crate::platform::keychain::fake::FakeKeychain;
use crate::state::history::Fingerprint;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "graphene-history-reader-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn history(&self) -> PathBuf {
        self.0.join("history")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn record(n: u8, command: &str) -> Record {
    Record {
        fingerprint: Fingerprint([n; 32]),
        date: UNIX_EPOCH + Duration::from_secs(u64::from(n)),
        duration: None,
        exit_code: Some(0),
        interrupted: false,
        command: command.to_owned(),
        directory: None,
        host: (n == 2).then(|| "me@box".to_owned()),
        header: format!("$ {command}"),
        output: "\x1b[31mred\x1b[0m\nsecond".to_owned(),
        text: "red\nsecond".to_owned(),
    }
}

/// A database with three blocks, its key in the keychain.
fn database(temp: &TempDir, keychain: &FakeKeychain) {
    let key = key::load_or_create(keychain, &temp.history()).unwrap();
    let store = Store::open(&temp.history(), &key).unwrap();
    for (n, command) in [(1, "first"), (2, "second"), (3, "third")] {
        assert!(store.insert(&record(n, command)).unwrap());
    }
}

fn ask(keychain: &FakeKeychain, dir: &Path, request: Request) -> Reply {
    answer(keychain, dir, &mut None, request)
}

fn list_request(limit: usize) -> Request {
    Request::List {
        seq: 7,
        filter: Filter::default(),
        limit,
    }
}

fn listing(reply: Reply) -> Result<Listing, Problem> {
    match reply {
        Reply::List { seq: 7, listing } => listing,
        other => panic!("not the listing: {other:?}"),
    }
}

#[test]
fn a_listing_gives_the_most_recent_blocks_and_tells_of_the_others() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    database(&temp, &keychain);

    let first = listing(ask(&keychain, &temp.history(), list_request(2))).unwrap();
    assert_eq!(
        first
            .rows
            .iter()
            .map(|row| row.command.as_str())
            .collect::<Vec<_>>(),
        ["third", "second"]
    );
    assert!(first.more);
    assert_eq!(first.hosts, ["me@box"]);
    assert!(
        !listing(ask(&keychain, &temp.history(), list_request(3)))
            .unwrap()
            .more
    );
}

#[test]
fn without_a_database_nothing_is_listed_and_nothing_is_created() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::failing(KeychainError::Unavailable);

    let empty = listing(ask(&keychain, &temp.history(), list_request(10))).unwrap();

    assert_eq!(empty, Listing::default());
    assert!(!temp.history().exists());
}

#[test]
fn a_keychain_which_gives_no_key_is_told() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    database(&temp, &keychain);

    for (error, problem) in [
        (KeychainError::Locked, Problem::Locked),
        (KeychainError::Unavailable, Problem::NoKeychain),
        (KeychainError::Missing, Problem::KeyMissing),
    ] {
        keychain.set_error(Some(error));
        let reply = ask(&keychain, &temp.history(), list_request(10));
        assert_eq!(listing(reply), Err(problem));
    }
}

#[test]
fn a_preview_replays_the_stored_text() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    database(&temp, &keychain);
    let rows = listing(ask(&keychain, &temp.history(), list_request(10)))
        .unwrap()
        .rows;

    let reply = ask(
        &keychain,
        &temp.history(),
        Request::Preview {
            seq: 1,
            id: rows[0].id,
        },
    );

    let Reply::Preview {
        seq: 1,
        preview: Ok(Some(preview)),
    } = reply
    else {
        panic!("no preview");
    };
    assert_eq!(preview.record.command, "third");
    assert_eq!(preview.header.len(), 1);
    assert_eq!(preview.output.len(), 2);
    assert_eq!(preview.output[0][0].text, "red");
}

#[test]
fn the_thread_answers_and_notifies_and_ends_with_its_requests() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    database(&temp, &keychain);
    let (woken, wakes) = mpsc::channel();

    let (requests, replies) = start(keychain, temp.history(), move || {
        let _ = woken.send(());
    })
    .unwrap();
    requests.send(list_request(10)).unwrap();

    wakes.recv_timeout(Duration::from_secs(30)).unwrap();
    assert_eq!(listing(replies.recv().unwrap()).unwrap().rows.len(), 3);
    drop(requests);
    assert!(replies.recv_timeout(Duration::from_secs(30)).is_err());
}

#[test]
fn a_database_deleted_by_another_window_is_opened_again() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    database(&temp, &keychain);
    let mut store = None;
    let dir = temp.history();
    let count = |store: &mut Option<Store>| {
        listing(answer(&keychain, &dir, store, list_request(10)))
            .unwrap()
            .rows
            .len()
    };
    assert_eq!(count(&mut store), 3);

    store::delete(&dir).unwrap();

    assert_eq!(count(&mut store), 0);
}

fn previous_request(command: &str) -> Request {
    Request::Previous {
        command: command.to_owned(),
        directory: None,
        host: None,
        before: UNIX_EPOCH + Duration::from_secs(50),
    }
}

#[test]
fn a_previous_run_is_answered_before_the_thread_ends() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    database(&temp, &keychain);
    let (requests, replies) = start(keychain, temp.history(), || {}).unwrap();

    requests.send(previous_request("third")).unwrap();
    drop(requests);

    match replies.recv().unwrap() {
        Reply::Previous(Ok(Some(preview))) => {
            assert_eq!(preview.record.command, "third");
            assert_eq!(preview.output.len(), 2);
        }
        other => panic!("not the previous run: {other:?}"),
    }
    assert!(replies.recv().is_err());
}

#[test]
fn an_unknown_command_or_a_missing_database_has_no_previous_run() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let nothing = |keychain: &FakeKeychain| {
        ask(keychain, &temp.history(), previous_request("unknown")) == Reply::Previous(Ok(None))
    };
    assert!(nothing(&keychain));

    database(&temp, &keychain);

    assert!(nothing(&keychain));
}
