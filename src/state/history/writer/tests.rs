use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::time::UNIX_EPOCH;

use super::*;
use crate::platform::keychain::KeychainError;
use crate::platform::keychain::fake::FakeKeychain;
use crate::state::history::store::Filter;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "graphene-history-writer-{}-{}",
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

fn on() -> HistoryConfig {
    HistoryConfig {
        enabled: true,
        ..HistoryConfig::default()
    }
}

fn block(command: &str) -> Finished {
    Finished {
        token: "token".to_owned(),
        replayed: false,
        shell_time: None,
        shell_duration: None,
        date: SystemTime::now(),
        duration: None,
        exit_code: Some(0),
        interrupted: false,
        command: command.to_owned(),
        directory: None,
        host: None,
        header: Vec::new(),
        output: Vec::new(),
    }
}

fn writer(keychain: &FakeKeychain, dir: &Path) -> Writer {
    Writer::new(Box::new(keychain.clone()), dir.to_owned())
}

fn configure(writer: &mut Writer, config: HistoryConfig) {
    writer.handle(Message::Configure(config));
}

fn record(writer: &mut Writer, command: &str) {
    writer.handle(Message::Record(Box::new(block(command))));
}

/// The commands of the database, the most recent first.
fn commands(writer: &Writer) -> Vec<String> {
    let store = writer.store.as_ref().unwrap();
    let summaries = store.list(&Filter::default(), 0, 1000).unwrap();
    summaries.into_iter().map(|block| block.command).collect()
}

#[test]
fn nothing_is_written_while_the_history_is_off() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let mut writer = writer(&keychain, &temp.history());

    configure(&mut writer, HistoryConfig::default());
    record(&mut writer, "ls");
    writer.handle(Message::Retry);
    writer.handle(Message::Erase(Erasure::All));

    assert_eq!(writer.status(), Status::default());
    assert!(!temp.history().exists());
    assert!(keychain.read("block-history").is_err());
}

#[test]
fn the_history_records_once_on() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());

    configure(&mut writer, on());
    record(&mut writer, "ls");

    assert_eq!(commands(&writer), ["ls"]);
    let status = writer.status();
    assert_eq!(status.state, State::Active);
    assert!(status.size > 0);
}

#[test]
fn activating_prepares_the_database_without_turning_the_history_on() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, HistoryConfig::default());

    let event = writer.handle(Message::Activate);

    assert_eq!(event, Some(Event::Activated));
    assert_eq!(writer.status().state, State::Off);
    configure(&mut writer, on());
    assert_eq!(writer.status().state, State::Active);
}

#[test]
fn a_refused_activation_keeps_its_reason() {
    for (error, problem) in [
        (KeychainError::Unavailable, Problem::NoKeychain),
        (KeychainError::Locked, Problem::Locked),
    ] {
        let temp = TempDir::new();
        let mut writer = writer(&FakeKeychain::failing(error), &temp.history());
        configure(&mut writer, HistoryConfig::default());

        assert_eq!(writer.handle(Message::Activate), None);
        // A reload which leaves the history off keeps the reason.
        configure(&mut writer, HistoryConfig::default());

        assert_eq!(writer.status().state, State::Unavailable(problem));
        assert!(!temp.history().join(store::FILE_NAME).exists());
    }
}

#[test]
fn excluded_commands_directories_and_unlisted_hosts_are_not_written() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    writer.home = Some(PathBuf::from("/home/me"));
    configure(
        &mut writer,
        HistoryConfig {
            hosts: vec!["me@box".to_owned()],
            exclude_commands: vec!["ssh *".to_owned(), "*hunter2*".to_owned()],
            exclude_directories: vec!["~/private".to_owned()],
            ..on()
        },
    );
    let blocks = [
        block("ssh other"),
        // The exclusions read the command before its secrets are masked.
        block("login --password=hunter2"),
        Finished {
            directory: Some(PathBuf::from("/home/me/private/keys")),
            ..block("ls keys")
        },
        Finished {
            host: Some("me@other".to_owned()),
            ..block("uptime")
        },
        Finished {
            host: Some("me@box".to_owned()),
            ..block("hostname")
        },
        block("ls"),
    ];

    for block in blocks {
        writer.handle(Message::Record(Box::new(block)));
    }

    let mut written = commands(&writer);
    written.sort();
    assert_eq!(written, ["hostname", "ls"]);
}

#[test]
fn blocks_waiting_for_the_keychain_follow_a_new_exclusion() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::failing(KeychainError::Locked);
    let mut writer = writer(&keychain, &temp.history());
    configure(&mut writer, on());
    record(&mut writer, "ssh box");
    record(&mut writer, "ls");

    configure(
        &mut writer,
        HistoryConfig {
            exclude_commands: vec!["ssh *".to_owned()],
            ..on()
        },
    );
    assert_eq!(writer.status().waiting, 1);
    keychain.set_error(None);
    writer.handle(Message::Retry);

    assert_eq!(commands(&writer), ["ls"]);
}

#[test]
fn a_locked_keychain_keeps_the_last_hundred_blocks_until_it_is_unlocked() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    // The key and the database exist from an earlier session.
    let mut earlier = writer(&keychain, &temp.history());
    configure(&mut earlier, on());
    drop(earlier);
    keychain.set_error(Some(KeychainError::Locked));
    let mut writer = writer(&keychain, &temp.history());

    configure(&mut writer, on());
    for index in 0..PENDING_MAX + 5 {
        record(&mut writer, &format!("command {index}"));
    }

    let status = writer.status();
    assert_eq!(status.state, State::Paused);
    assert_eq!(status.waiting, PENDING_MAX);

    keychain.set_error(None);
    record(&mut writer, "last");

    assert_eq!(writer.status().state, State::Active);
    assert_eq!(writer.status().waiting, 0);
    let commands = commands(&writer);
    assert_eq!(commands.len(), PENDING_MAX + 1);
    assert_eq!(commands.first().map(String::as_str), Some("last"));
    assert_eq!(commands.last().map(String::as_str), Some("command 5"));
}

#[test]
fn retrying_after_an_unlock_writes_what_was_waiting() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::failing(KeychainError::Locked);
    let mut writer = writer(&keychain, &temp.history());
    configure(&mut writer, on());
    record(&mut writer, "waiting");

    keychain.set_error(None);
    writer.handle(Message::Retry);

    assert_eq!(commands(&writer), ["waiting"]);
}

#[test]
fn turning_the_history_off_keeps_the_database_and_stops_recording() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    record(&mut writer, "kept");

    configure(&mut writer, HistoryConfig::default());
    record(&mut writer, "dropped");
    assert_eq!(writer.status().state, State::Off);
    assert!(writer.status().size > 0);

    configure(&mut writer, on());
    assert_eq!(commands(&writer), ["kept"]);
}

#[test]
fn turning_the_history_on_again_dates_its_activation() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    let store = writer.store.as_ref().unwrap();
    store.set_activated_at(UNIX_EPOCH).unwrap();

    // A change of the limits does not.
    configure(
        &mut writer,
        HistoryConfig {
            max_age_days: 30,
            ..on()
        },
    );
    let store = writer.store.as_ref().unwrap();
    assert_eq!(store.activated_at().unwrap(), Some(UNIX_EPOCH));

    configure(&mut writer, HistoryConfig::default());
    configure(&mut writer, on());
    let store = writer.store.as_ref().unwrap();
    assert!(store.activated_at().unwrap() > Some(UNIX_EPOCH));
}

/// A block read again from the journal of a pane, started `after` seconds from now.
fn replayed(command: &str, after: i64) -> Finished {
    let now = SystemTime::now();
    let offset = Duration::from_secs(after.unsigned_abs());
    let started = if after < 0 {
        now - offset
    } else {
        now + offset
    };
    Finished {
        replayed: true,
        shell_time: Some(started),
        date: started,
        ..block(command)
    }
}

fn hand(writer: &mut Writer, block: Finished) {
    writer.handle(Message::Record(Box::new(block)));
}

#[test]
fn a_replayed_block_is_written_only_when_new_since_the_activation_and_erasure() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    let store = writer.store.as_ref().unwrap();
    let activated = SystemTime::now() - Duration::from_secs(1000);
    store.set_activated_at(activated).unwrap();

    hand(&mut writer, replayed("before", -2000));
    hand(&mut writer, replayed("after", -100));
    hand(
        &mut writer,
        Finished {
            shell_time: None,
            ..replayed("without time", -100)
        },
    );
    assert_eq!(commands(&writer), ["after"]);

    writer.handle(Message::Erase(Erasure::All));
    hand(&mut writer, replayed("after", -100));
    assert!(commands(&writer).is_empty());
    hand(&mut writer, replayed("later", 10));
    assert_eq!(commands(&writer), ["later"]);
}

#[test]
fn a_replayed_block_is_written_once_and_an_erased_one_stays_erased() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    let block = replayed("ls", 10);
    // Recorded live, then read twice from the journal.
    hand(
        &mut writer,
        Finished {
            replayed: false,
            ..block.clone()
        },
    );
    hand(&mut writer, block.clone());
    hand(&mut writer, block.clone());
    assert_eq!(commands(&writer), ["ls"]);

    let store = writer.store.as_ref().unwrap();
    let id = store.list(&Filter::default(), 0, 1).unwrap()[0].id;
    store.erase(id).unwrap();
    hand(&mut writer, block);
    assert!(commands(&writer).is_empty());
}

#[test]
fn a_replayed_block_past_the_age_limit_does_not_come_back() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    let store = writer.store.as_ref().unwrap();
    store.set_activated_at(UNIX_EPOCH).unwrap();

    let age = i64::from(on().max_age_days) * DAY as i64;
    hand(&mut writer, replayed("expired", -age - 60));

    assert!(commands(&writer).is_empty());
}

#[test]
fn old_blocks_are_purged_at_startup() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let mut first = writer(&keychain, &temp.history());
    configure(&mut first, on());
    let old = Finished {
        date: UNIX_EPOCH + Duration::from_secs(1),
        ..block("old")
    };
    // Written straight to the database: the writer only purges now and then.
    first.handle(Message::Record(Box::new(old)));
    assert_eq!(commands(&first), ["old"]);
    drop(first);

    let mut second = writer(&keychain, &temp.history());
    configure(&mut second, on());

    assert!(commands(&second).is_empty());
}

#[test]
fn old_blocks_are_purged_every_hundred_insertions() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    let old = Finished {
        date: UNIX_EPOCH + Duration::from_secs(1),
        ..block("old")
    };
    writer.handle(Message::Record(Box::new(old)));

    for index in 0..PURGE_EVERY - 2 {
        record(&mut writer, &format!("command {index}"));
    }
    assert!(commands(&writer).contains(&"old".to_owned()));
    record(&mut writer, "hundredth");

    assert!(!commands(&writer).contains(&"old".to_owned()));
}

#[test]
fn erasing_all_empties_the_database_even_while_off() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    record(&mut writer, "secret");
    configure(&mut writer, HistoryConfig::default());

    writer.handle(Message::Erase(Erasure::All));
    configure(&mut writer, on());

    assert!(commands(&writer).is_empty());
    let store = writer.store.as_ref().unwrap();
    assert!(store.erased_at().unwrap().is_some());
}

#[test]
fn erasing_all_starts_again_when_the_key_is_lost() {
    let temp = TempDir::new();
    let mut first = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut first, on());
    record(&mut first, "lost");
    drop(first);
    // Another keychain: no key, then a key which does not open the database.
    let empty = FakeKeychain::default();
    let other = FakeKeychain::default();
    let elsewhere = temp.0.join("elsewhere");
    let _ = key::load_or_create(&other, &elsewhere).unwrap();
    for keychain in [empty, other] {
        let mut writer = writer(&keychain, &temp.history());
        configure(&mut writer, on());
        assert_eq!(
            writer.status().state,
            State::Unavailable(Problem::KeyMissing)
        );
        record(&mut writer, "not written");

        writer.handle(Message::Erase(Erasure::All));

        assert_eq!(writer.status().state, State::Active);
        assert!(commands(&writer).is_empty());
        record(&mut writer, "new");
        assert_eq!(commands(&writer), ["new"]);
    }
}

#[test]
fn a_database_deleted_by_another_window_is_opened_again() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    record(&mut writer, "before");

    store::delete(&temp.history()).unwrap();
    record(&mut writer, "after");

    assert_eq!(commands(&writer), ["after"]);
}

#[test]
fn the_thread_records_what_its_sink_is_given() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let (events, received) = mpsc::channel();
    let history = History::start(keychain.clone(), temp.history(), &on(), move |event| {
        let _ = events.send(event);
    });
    let sink = history.sink();
    assert!(sink.enabled());

    sink.send(block("ls"));
    history.flush(Duration::from_secs(30));

    assert_eq!(history.status().state, State::Active);
    assert_eq!(received.try_recv(), Ok(Event::Changed));
    let mut reader = writer(&keychain, &temp.history());
    configure(&mut reader, on());
    assert_eq!(commands(&reader), ["ls"]);

    history.configure(&HistoryConfig::default());
    assert!(!sink.enabled());
}

#[test]
fn a_history_without_a_thread_records_nothing() {
    let history = History::inactive();

    history.configure(&on());
    history.flush(Duration::from_millis(1));

    assert_eq!(history.status(), Status::default());
}

#[test]
fn a_block_or_the_listed_ones_are_erased_even_while_off() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, on());
    for command in ["cargo build", "cargo test", "ls", "pwd"] {
        record(&mut writer, command);
    }
    let listed = writer.store.as_ref().unwrap();
    let id = listed.list(&Filter::default(), 0, 1).unwrap()[0].id;
    configure(&mut writer, HistoryConfig::default());

    let event = writer.handle(Message::Erase(Erasure::Block(id)));
    assert_eq!(event, Some(Event::Erased));
    assert!(writer.store.is_none());
    let filter = Filter {
        search: "cargo".to_owned(),
        ..Filter::default()
    };
    let event = writer.handle(Message::Erase(Erasure::Matching(filter)));

    assert_eq!(event, Some(Event::Erased));
    configure(&mut writer, on());
    assert_eq!(commands(&writer), ["ls"]);
}

#[test]
fn erasing_without_a_database_creates_none() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(&mut writer, HistoryConfig::default());

    let event = writer.handle(Message::Erase(Erasure::Block(1)));

    assert_eq!(event, Some(Event::Erased));
    assert!(!temp.history().exists());
}

#[test]
fn erasing_a_period_takes_the_blocks_waiting_for_the_keychain_too() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let mut earlier = writer(&keychain, &temp.history());
    configure(&mut earlier, on());
    drop(earlier);
    keychain.set_error(Some(KeychainError::Locked));
    let mut writer = writer(&keychain, &temp.history());
    configure(&mut writer, on());
    record(&mut writer, "waiting");

    let matching = || Message::Erase(Erasure::Matching(Filter::default()));
    assert_eq!(writer.handle(matching()), Some(Event::EraseFailed));
    assert_eq!(writer.status().waiting, 1);

    keychain.set_error(None);
    assert_eq!(writer.handle(matching()), Some(Event::Erased));

    assert_eq!(writer.status().state, State::Active);
    assert!(commands(&writer).is_empty());
}

fn fetch(writer: &mut Writer, commands: &[&str]) -> Vec<String> {
    let fingerprints = commands
        .iter()
        .map(|command| fingerprint_of(command))
        .collect();
    let (reply, records) = mpsc::channel();
    let event = writer.handle(Message::Fetch {
        fingerprints,
        reply,
    });
    assert_eq!(event, Some(Event::Restored));
    let records = records.try_recv().unwrap();
    records.into_iter().map(|record| record.command).collect()
}

/// The fingerprint of [`block`], the same at any date.
fn fingerprint_of(command: &str) -> Fingerprint {
    Finished {
        date: UNIX_EPOCH,
        ..timed(command)
    }
    .fingerprint()
}

fn timed(command: &str) -> Finished {
    Finished {
        shell_time: Some(UNIX_EPOCH + Duration::from_secs(1)),
        ..block(command)
    }
}

#[test]
fn a_fetch_reads_what_was_sent_before_it_without_excluded_or_erased_blocks() {
    let temp = TempDir::new();
    let mut writer = writer(&FakeKeychain::default(), &temp.history());
    configure(
        &mut writer,
        HistoryConfig {
            exclude_commands: vec!["ssh *".to_owned()],
            ..on()
        },
    );
    for command in ["make", "ssh box", "pwd", "ls"] {
        writer.handle(Message::Record(Box::new(timed(command))));
    }
    let store = writer.store.as_ref().unwrap();
    let listed = store.list(&Filter::default(), 0, 10).unwrap();
    let pwd = listed.iter().find(|block| block.command == "pwd").unwrap();
    writer.handle(Message::Erase(Erasure::Block(pwd.id)));

    let fetched = fetch(&mut writer, &["make", "ssh box", "pwd", "ls"]);

    assert_eq!(fetched, ["make", "ls"]);
}

#[test]
fn a_fetch_from_a_locked_keychain_or_a_history_off_gives_nothing() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let mut earlier = writer(&keychain, &temp.history());
    configure(&mut earlier, on());
    earlier.handle(Message::Record(Box::new(timed("ls"))));
    drop(earlier);
    keychain.set_error(Some(KeychainError::Locked));
    let mut writer = writer(&keychain, &temp.history());
    configure(&mut writer, on());

    assert!(fetch(&mut writer, &["ls"]).is_empty());
    assert_eq!(writer.status().state, State::Paused);

    keychain.set_error(None);
    assert_eq!(fetch(&mut writer, &["ls"]), ["ls"]);

    configure(&mut writer, HistoryConfig::default());
    assert!(fetch(&mut writer, &["ls"]).is_empty());
}

/// The settings process erases while the terminals keep the database open.
#[test]
fn an_erase_by_another_process_is_seen_by_the_writers_still_open() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let mut terminal = writer(&keychain, &temp.history());
    configure(&mut terminal, on());
    record(&mut terminal, "before");
    let mut settings = writer(&keychain, &temp.history());
    configure(&mut settings, on());

    let event = settings.handle(Message::Erase(Erasure::All));

    assert_eq!(event, Some(Event::Erased));
    assert_eq!(commands(&terminal), Vec::<String>::new());
    record(&mut terminal, "after");
    assert_eq!(commands(&terminal), ["after"]);
    assert_eq!(commands(&settings), ["after"]);
}
