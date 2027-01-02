//! The thread which records the finished blocks, the only one of a window process to
//! call the keychain and the database. [`History`] drives it from the UI thread, the
//! timelines hand it their blocks through a [`Sink`].

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::config::HistoryConfig;
use crate::platform::keychain::Keychain;
use crate::state::history::key::{self, KeyError};
use crate::state::history::policy;
use crate::state::history::store::{self, Filter, Store, StoreError};
use crate::state::history::{Fingerprint, Finished, Record};

/// Most blocks kept in memory while the keychain is locked; the oldest go first.
const PENDING_MAX: usize = 100;
/// Insertions between two purges.
const PURGE_EVERY: u32 = 100;
const MIB: u64 = 1024 * 1024;
const DAY: u64 = 24 * 60 * 60;

/// Why nothing can be recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The system has no keychain, or it does not run.
    NoKeychain,
    /// The user did not unlock the keychain when turning the history on.
    Locked,
    /// The keychain holds no key which opens the database: only erasing helps.
    KeyMissing,
    /// Anything else, as told by what failed.
    Failed(String),
}

impl From<KeyError> for Problem {
    fn from(error: KeyError) -> Self {
        match error {
            KeyError::Unavailable => Self::NoKeychain,
            KeyError::Locked => Self::Locked,
            KeyError::Missing => Self::KeyMissing,
            error => Self::Failed(error.to_string()),
        }
    }
}

impl From<StoreError> for Problem {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::WrongKey => Self::KeyMissing,
            error => Self::Failed(error.to_string()),
        }
    }
}

/// Where the history stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    /// The key and the database are being opened.
    Starting,
    Active,
    /// The keychain is locked: the blocks wait in memory.
    Paused,
    /// Nothing is recorded. Also after a refused attempt to turn the history on.
    Unavailable(Problem),
}

/// What the settings show of the history.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    /// Bytes the database takes on disk.
    pub size: u64,
    /// Blocks waiting for the keychain to be unlocked.
    pub waiting: usize,
}

/// What the thread tells the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The [`Status`] changed.
    Changed,
    /// The history can be turned on: the key and the database are there.
    Activated,
    /// The [reader](crate::state::history::reader) of the history window answered.
    Read,
    /// Blocks were erased: what is listed is outdated.
    Erased,
    /// Blocks could not be erased.
    EraseFailed,
    /// The blocks a [`History::fetch`] asked for were sent.
    Restored,
    /// The [reader](crate::state::history::reader) searching a previous run answered.
    Found,
}

/// The blocks to erase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erasure {
    /// The block of this identifier.
    Block(i64),
    /// Those the filter keeps.
    Matching(Filter),
    /// Everything, fingerprints included.
    All,
}

/// What the thread is asked.
#[derive(Debug)]
enum Message {
    Configure(HistoryConfig),
    Record(Box<Finished>),
    Activate,
    Retry,
    Erase(Erasure),
    Refresh,
    /// Answered with the recorded blocks of these fingerprints, in their order.
    Fetch {
        fingerprints: Vec<Fingerprint>,
        reply: Sender<Vec<Record>>,
    },
    /// Answered once every message before it is handled.
    Flush(Sender<()>),
}

/// Where a timeline sends its finished blocks.
#[derive(Debug, Clone)]
pub struct Sink {
    sender: Sender<Message>,
    enabled: Arc<AtomicBool>,
}

impl Sink {
    /// Whether the history is on: nothing needs to be copied while it is off.
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn send(&self, block: Finished) {
        send(&self.sender, Message::Record(Box::new(block)));
    }
}

/// A sink whose blocks are read back by a test, with no thread.
#[cfg(test)]
pub struct Captured(Receiver<Message>);

#[cfg(test)]
impl Captured {
    pub fn sink(enabled: bool) -> (Sink, Captured) {
        let (sender, receiver) = mpsc::channel();
        let enabled = Arc::new(AtomicBool::new(enabled));
        (Sink { sender, enabled }, Captured(receiver))
    }

    /// The blocks sent since the last call.
    pub fn blocks(&self) -> Vec<Finished> {
        self.0
            .try_iter()
            .filter_map(|message| match message {
                Message::Record(block) => Some(*block),
                _ => None,
            })
            .collect()
    }
}

fn send(sender: &Sender<Message>, message: Message) {
    // No thread: the history is unavailable, and says so.
    if sender.send(message).is_err() {
        log::debug!("the history thread does not run");
    }
}

/// The history as the UI thread drives it: every call returns at once.
#[derive(Debug, Clone)]
pub struct History {
    sink: Sink,
    status: Arc<Mutex<Status>>,
}

impl History {
    /// Starts the thread, on the history of the folder `dir` with the keys of
    /// `keychain`, and calls `notify` from it.
    pub fn start<K: Keychain + 'static>(
        keychain: K,
        dir: PathBuf,
        config: &HistoryConfig,
        notify: impl Fn(Event) + Send + 'static,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let shared = status.clone();
        let writer = Writer::new(Box::new(keychain), dir);
        let spawned = thread::Builder::new()
            .name("history".to_owned())
            .spawn(move || run(writer, &receiver, &shared, &notify));
        if let Err(error) = spawned {
            return Self::unavailable(sender, &error);
        }
        let history = Self {
            sink: Sink {
                sender,
                enabled: Arc::default(),
            },
            status,
        };
        history.configure(config);
        history
    }

    /// The history of a process which has none: it records nothing.
    pub fn inactive() -> Self {
        let (sender, _) = mpsc::channel();
        Self {
            sink: Sink {
                sender,
                enabled: Arc::default(),
            },
            status: Arc::default(),
        }
    }

    fn unavailable(sender: Sender<Message>, error: &io::Error) -> Self {
        log::warn!("the history cannot start: {error}");
        let status = Status {
            state: State::Unavailable(Problem::Failed(error.to_string())),
            ..Status::default()
        };
        Self {
            sink: Sink {
                sender,
                enabled: Arc::default(),
            },
            status: Arc::new(Mutex::new(status)),
        }
    }

    pub fn sink(&self) -> Sink {
        self.sink.clone()
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Applies the `[history]` section of the configuration, at startup and on each
    /// reload.
    pub fn configure(&self, config: &HistoryConfig) {
        self.sink.enabled.store(config.enabled, Ordering::Relaxed);
        send(&self.sink.sender, Message::Configure(config.clone()));
    }

    /// Gets the key and the database ready, to turn the history on:
    /// [`Event::Activated`] tells that it can be.
    pub fn activate(&self) {
        self.set_starting();
        send(&self.sink.sender, Message::Activate);
    }

    /// Asks the keychain again, when paused or unavailable.
    pub fn retry(&self) {
        self.set_starting();
        send(&self.sink.sender, Message::Retry);
    }

    /// Erases blocks; [`Event::Erased`] or [`Event::EraseFailed`] tells how it went.
    pub fn erase(&self, erasure: Erasure) {
        send(&self.sink.sender, Message::Erase(erasure));
    }

    pub fn erase_all(&self) {
        self.erase(Erasure::All);
    }

    /// Reads the size of the database again.
    pub fn refresh(&self) {
        send(&self.sink.sender, Message::Refresh);
    }

    /// Asks for the blocks of `fingerprints` the database holds, after those already
    /// sent were written; [`Event::Restored`] tells that they came. Nothing comes back
    /// from a locked keychain: the user is not asked to unlock it.
    pub fn fetch(&self, fingerprints: Vec<Fingerprint>) -> Receiver<Vec<Record>> {
        let (reply, records) = mpsc::channel();
        send(
            &self.sink.sender,
            Message::Fetch {
                fingerprints,
                reply,
            },
        );
        records
    }

    /// Waits for the blocks already sent to be written, `timeout` at most: the keychain
    /// may be asking the user something.
    pub fn flush(&self, timeout: Duration) {
        let (done, flushed) = mpsc::channel();
        send(&self.sink.sender, Message::Flush(done));
        if flushed.recv_timeout(timeout).is_err() {
            log::debug!("the history was not flushed");
        }
    }

    fn set_starting(&self) {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        status.state = State::Starting;
    }
}

/// The loop of the thread.
fn run(
    mut writer: Writer,
    receiver: &Receiver<Message>,
    status: &Mutex<Status>,
    notify: &dyn Fn(Event),
) {
    while let Ok(message) = receiver.recv() {
        if let Message::Flush(done) = message {
            if done.send(()).is_err() {
                log::debug!("nothing waits for the history any more");
            }
            continue;
        }
        let event = writer.handle(message);
        let next = writer.status();
        let changed = {
            let mut shown = status.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = *shown != next;
            *shown = next;
            changed
        };
        if let Some(event) = event {
            notify(event);
        }
        if changed {
            notify(Event::Changed);
        }
    }
}

/// The state of the thread.
struct Writer {
    keychain: Box<dyn Keychain>,
    dir: PathBuf,
    config: HistoryConfig,
    /// Whether the configuration of the startup was applied.
    configured: bool,
    /// The history was turned on again: the database has to be told since when.
    reactivated: bool,
    store: Option<Store>,
    state: State,
    pending: VecDeque<Finished>,
    inserted: u32,
    /// What a leading `~` of an excluded directory stands for.
    home: Option<PathBuf>,
}

impl Writer {
    fn new(keychain: Box<dyn Keychain>, dir: PathBuf) -> Self {
        Self {
            keychain,
            dir,
            config: HistoryConfig::default(),
            configured: false,
            reactivated: false,
            store: None,
            state: State::Off,
            pending: VecDeque::new(),
            inserted: 0,
            home: std::env::var_os("HOME").map(PathBuf::from),
        }
    }

    fn status(&self) -> Status {
        let size = store::size_on_disk(&self.dir).unwrap_or_else(|error| {
            log::debug!("cannot read the size of the history: {error}");
            0
        });
        Status {
            state: self.state.clone(),
            size,
            waiting: self.pending.len(),
        }
    }

    fn handle(&mut self, message: Message) -> Option<Event> {
        match message {
            Message::Configure(config) => self.configure(config),
            Message::Record(block) => self.record(*block),
            Message::Activate => return self.activate(),
            Message::Retry => {
                if self.config.enabled {
                    self.start();
                } else {
                    self.state = State::Off;
                }
            }
            Message::Erase(erasure) => return Some(self.erase(&erasure)),
            Message::Fetch {
                fingerprints,
                reply,
            } => {
                if reply.send(self.fetch(&fingerprints)).is_err() {
                    log::debug!("nothing waits for the blocks of a reopened pane");
                }
                return Some(Event::Restored);
            }
            Message::Refresh | Message::Flush(_) => {}
        }
        None
    }

    fn configure(&mut self, config: HistoryConfig) {
        let previous = std::mem::replace(&mut self.config, config);
        let first = !std::mem::replace(&mut self.configured, true);
        // Blocks waiting for the keychain follow the new exclusions too.
        let (rules, home) = (&self.config, self.home.as_deref());
        self.pending.retain(|block| admitted(rules, block, home));
        if self.config.enabled {
            if first || !previous.enabled {
                // At startup, the history was not turned on: it already was.
                self.reactivated = !first;
                self.start();
            } else if previous != self.config {
                self.purge();
            }
        } else if previous.enabled {
            self.store = None;
            self.pending.clear();
            self.state = State::Off;
        }
    }

    /// Opens the database, getting its key first, unless it is open.
    fn open(&mut self) -> Result<(), Problem> {
        if self.store.as_ref().is_some_and(Store::replaced) {
            self.store = None;
        }
        if self.store.is_none() {
            let key = key::load_or_create(self.keychain.as_ref(), &self.dir)?;
            self.store = Some(Store::open(&self.dir, &key)?);
        }
        Ok(())
    }

    /// Starts recording: opens the database, purges it and writes what was waiting.
    fn start(&mut self) {
        if let Err(problem) = self.open() {
            log::warn!("the history cannot record: {problem:?}");
            self.state = if problem == Problem::Locked {
                State::Paused
            } else {
                self.pending.clear();
                State::Unavailable(problem)
            };
            return;
        }
        self.state = State::Active;
        if std::mem::take(&mut self.reactivated) {
            self.set_activated();
        }
        self.purge();
        for block in std::mem::take(&mut self.pending) {
            self.insert(block);
        }
    }

    fn set_activated(&self) {
        if let Some(store) = &self.store
            && let Err(error) = store.set_activated_at(SystemTime::now())
        {
            log::warn!("cannot date the history: {error}");
        }
    }

    fn activate(&mut self) -> Option<Event> {
        match self.open() {
            Ok(()) => {
                self.set_activated();
                self.state = if self.config.enabled {
                    State::Active
                } else {
                    State::Off
                };
                Some(Event::Activated)
            }
            Err(problem) => {
                log::warn!("the history cannot be turned on: {problem:?}");
                self.state = State::Unavailable(problem);
                None
            }
        }
    }

    fn record(&mut self, block: Finished) {
        // On the block as the shell said it, before its secrets are masked.
        if !self.config.enabled || !admitted(&self.config, &block, self.home.as_deref()) {
            return;
        }
        let replaced = self.store.as_ref().is_some_and(Store::replaced);
        let unlocked =
            self.state == State::Paused && key::readable_without_prompt(self.keychain.as_ref());
        if replaced || unlocked {
            self.start();
        }
        if self.store.is_some() {
            self.insert(block);
        } else if self.state == State::Paused {
            if self.pending.len() == PENDING_MAX {
                self.pending.pop_front();
            }
            self.pending.push_back(block);
        }
    }

    fn fetch(&mut self, fingerprints: &[Fingerprint]) -> Vec<Record> {
        if !self.config.enabled {
            return Vec::new();
        }
        let replaced = self.store.as_ref().is_some_and(Store::replaced);
        if (replaced || self.store.is_none())
            && key::readable_without_prompt(self.keychain.as_ref())
        {
            self.start();
        }
        // A database another process replaced is not read: its blocks were erased.
        let Some(store) = self.store.as_ref().filter(|store| !store.replaced()) else {
            return Vec::new();
        };
        store.fetch(fingerprints).unwrap_or_else(|error| {
            log::warn!("cannot read the blocks of a reopened pane: {error}");
            Vec::new()
        })
    }

    fn insert(&mut self, block: Finished) {
        let Some(store) = &self.store else {
            return;
        };
        // Checked here, the pending blocks included: only the database knows since when.
        if block.replayed && !self.new_to(store, &block) {
            return;
        }
        match store.insert(&block.into_record()) {
            Ok(true) => {
                self.inserted += 1;
                if self.inserted.is_multiple_of(PURGE_EVERY) {
                    self.purge();
                }
            }
            Ok(false) => {}
            Err(error) => log::warn!("cannot record a block in the history: {error}"),
        }
    }

    /// Whether the replayed `block` is one `store` never had the chance to record. One
    /// it has, erased or not, is then ignored by its fingerprint.
    fn new_to(&self, store: &Store, block: &Finished) -> bool {
        let Some(started) = block.shell_time else {
            return false;
        };
        let marks = store
            .activated_at()
            .and_then(|activated| Ok((activated, store.erased_at()?)));
        match marks {
            Ok((activated, erased)) => {
                let now = SystemTime::now();
                let expired = now.checked_sub(self.max_age()).unwrap_or(UNIX_EPOCH);
                policy::replay_admitted(started, activated, erased, expired)
            }
            Err(error) => {
                log::warn!("cannot tell whether a replayed block is new: {error}");
                false
            }
        }
    }

    fn max_age(&self) -> Duration {
        Duration::from_secs(u64::from(self.config.max_age_days) * DAY)
    }

    fn purge(&self) {
        let Some(store) = &self.store else {
            return;
        };
        let max_size = u64::from(self.config.max_size_mb) * MIB;
        if let Err(error) = store.purge(self.max_age(), max_size, SystemTime::now()) {
            log::warn!("cannot purge the history: {error}");
        }
    }

    fn erase(&mut self, erasure: &Erasure) -> Event {
        let erased = match erasure {
            Erasure::Block(id) => self.erase_some(|store| store.erase(*id)),
            Erasure::Matching(filter) => {
                self.erase_some(|store| store.erase_matching(filter).map(drop))
            }
            Erasure::All => self.erase_all(),
        };
        if erased {
            Event::Erased
        } else {
            Event::EraseFailed
        }
    }

    /// Erases what `erase` takes from the database; `false` when it could not.
    fn erase_some(&mut self, erase: impl FnOnce(&Store) -> Result<(), StoreError>) -> bool {
        match self.dir.join(store::FILE_NAME).try_exists() {
            // Nothing is recorded, and no database is created to erase from it.
            Ok(false) => return true,
            Ok(true) => {}
            Err(error) => log::debug!("cannot look for the history database: {error}"),
        }
        // What waits for the keychain is written first, so that it is erased too.
        if self.config.enabled && self.state == State::Paused {
            self.start();
            if self.state != State::Active {
                return false;
            }
        }
        if let Err(problem) = self.open() {
            log::warn!("cannot erase from the history: {problem:?}");
            return false;
        }
        let erased = self.store.as_ref().map(erase);
        if !self.config.enabled {
            self.store = None;
        }
        match erased {
            Some(Ok(())) => true,
            Some(Err(error)) => {
                log::warn!("cannot erase from the history: {error}");
                false
            }
            None => false,
        }
    }

    /// Erases every block. A database which cannot be opened is deleted, with the key
    /// which does not open it, and recording starts again. `false` when it could not.
    fn erase_all(&mut self) -> bool {
        self.pending.clear();
        match self.dir.join(store::FILE_NAME).try_exists() {
            Ok(false) => return true,
            Ok(true) => {}
            Err(error) => log::debug!("cannot look for the history database: {error}"),
        }
        let problem = match self.open() {
            Ok(()) => {
                let mut erased = true;
                if let Some(store) = &self.store
                    && let Err(error) = store.erase_all()
                {
                    log::warn!("cannot erase the history: {error}");
                    erased = false;
                }
                if !self.config.enabled {
                    self.store = None;
                }
                return erased;
            }
            Err(problem) => problem,
        };
        if problem == Problem::KeyMissing
            && let Err(error) = key::forget(self.keychain.as_ref())
        {
            log::warn!("cannot forget the key of the history: {error}");
        }
        if let Err(error) = store::delete(&self.dir) {
            log::warn!("cannot erase the history: {error}");
            return false;
        }
        self.state = State::Off;
        if self.config.enabled {
            self.start();
        }
        true
    }
}

fn admitted(rules: &HistoryConfig, block: &Finished, home: Option<&Path>) -> bool {
    policy::admitted(
        rules,
        &block.command,
        block.directory.as_deref(),
        block.host.as_deref(),
        home,
    )
}

#[cfg(test)]
mod tests;
