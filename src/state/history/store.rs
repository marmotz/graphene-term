//! The history database, `history.db`: SQLite encrypted by SQLCipher, written by every
//! window of the user (WAL and a busy timeout).
//!
//! A block the user erases leaves a row holding only its fingerprint, so that replaying
//! the output of its pane does not record it again.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params, params_from_iter};

use crate::config;
use crate::platform::file_lock::lock;
use crate::state::history::key::Key;
use crate::state::history::{Fingerprint, Record};

/// Name of the database in the folder of the history.
pub const FILE_NAME: &str = "history.db";
/// Files SQLite keeps next to it.
const WAL_NAME: &str = "history.db-wal";
const SHM_NAME: &str = "history.db-shm";
/// Lock held while the database is opened: two processes must not set it up together.
const LOCK_FILE: &str = "open.lock";
/// Version of the schema written.
const SCHEMA_VERSION: i64 = 1;
/// How long a write waits for the one of another window.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// Shortest text the trigram index finds; a shorter one is searched with `LIKE`.
const TRIGRAM: usize = 3;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (
    name TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS blocks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    fingerprint BLOB NOT NULL UNIQUE,
    deleted INTEGER NOT NULL DEFAULT 0,
    date INTEGER,
    duration INTEGER,
    exit_code INTEGER,
    interrupted INTEGER NOT NULL DEFAULT 0,
    command TEXT,
    directory BLOB,
    host TEXT,
    header TEXT,
    output TEXT,
    text TEXT
);
CREATE INDEX IF NOT EXISTS blocks_date ON blocks (date) WHERE deleted = 0;
CREATE VIRTUAL TABLE IF NOT EXISTS blocks_fts USING fts5 (
    command, text, content = 'blocks', content_rowid = 'id', tokenize = 'trigram'
);
CREATE TRIGGER IF NOT EXISTS blocks_inserted AFTER INSERT ON blocks BEGIN
    INSERT INTO blocks_fts (rowid, command, text) VALUES (new.id, new.command, new.text);
END;
CREATE TRIGGER IF NOT EXISTS blocks_deleted AFTER DELETE ON blocks BEGIN
    INSERT INTO blocks_fts (blocks_fts, rowid, command, text)
    VALUES ('delete', old.id, old.command, old.text);
END;
CREATE TRIGGER IF NOT EXISTS blocks_updated AFTER UPDATE ON blocks BEGIN
    INSERT INTO blocks_fts (blocks_fts, rowid, command, text)
    VALUES ('delete', old.id, old.command, old.text);
    INSERT INTO blocks_fts (rowid, command, text) VALUES (new.id, new.command, new.text);
END;
";

/// The columns [`record`] reads, those of [`summary`] first.
const SELECT_RECORD: &str = "SELECT id, date, duration, exit_code, command, directory, host, \
     interrupted, fingerprint, header, output, text FROM blocks";

/// What an erased block keeps: its fingerprint alone.
const ERASE: &str = "UPDATE blocks SET deleted = 1, date = NULL, duration = NULL, \
     exit_code = NULL, interrupted = 0, command = NULL, directory = NULL, host = NULL, header = NULL, \
     output = NULL, text = NULL";

/// Why the database did not answer.
#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    Sqlite(rusqlite::Error),
    /// The file is not a database this key opens.
    WrongKey,
    /// The SQLite in use does not encrypt: nothing is written.
    NotEncrypted,
    /// The database was written by a newer version, with this schema.
    NewerSchema(i64),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "the history file cannot be used: {error}"),
            Self::Sqlite(error) => write!(f, "the history database failed: {error}"),
            Self::WrongKey => f.write_str("the key does not open the history database"),
            Self::NotEncrypted => f.write_str("the history database cannot be encrypted"),
            Self::NewerSchema(version) => write!(
                f,
                "the history database was written by a newer version (schema {version})"
            ),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        if error.sqlite_error_code() == Some(ErrorCode::NotADatabase) {
            Self::WrongKey
        } else {
            Self::Sqlite(error)
        }
    }
}

/// Which shell ran a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostFilter {
    Local,
    /// The `user@host` of a remote shell.
    Remote(String),
}

/// The blocks a listing or an erasure takes: those matching every field set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Found anywhere in the command or the output, whatever the case.
    pub search: String,
    /// Only the commands that exited with a non-zero code.
    pub failed: bool,
    pub directory: Option<PathBuf>,
    pub host: Option<HostFilter>,
    /// Started at this date or later.
    pub since: Option<SystemTime>,
    /// Started before this date.
    pub until: Option<SystemTime>,
}

impl Filter {
    /// The `WHERE` clause of the filter, and the values it binds.
    fn clause(&self) -> (String, Vec<Value>) {
        let mut conditions = vec!["deleted = 0"];
        let mut values = Vec::new();
        if self.search.chars().count() >= TRIGRAM {
            conditions.push("id IN (SELECT rowid FROM blocks_fts WHERE blocks_fts MATCH ?)");
            // A quoted string is searched as it is, whatever it holds.
            values.push(Value::Text(format!(
                "\"{}\"",
                self.search.replace('"', "\"\"")
            )));
        } else if !self.search.is_empty() {
            conditions.push("(command LIKE ? ESCAPE '\\' OR text LIKE ? ESCAPE '\\')");
            let escaped = self
                .search
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let pattern = Value::Text(format!("%{escaped}%"));
            values.extend([pattern.clone(), pattern]);
        }
        if self.failed {
            conditions.push("exit_code <> 0");
        }
        if let Some(directory) = &self.directory {
            conditions.push("directory = ?");
            values.push(Value::Blob(directory.as_os_str().as_bytes().to_vec()));
        }
        match &self.host {
            Some(HostFilter::Local) => conditions.push("host IS NULL"),
            Some(HostFilter::Remote(host)) => {
                conditions.push("host = ?");
                values.push(Value::Text(host.clone()));
            }
            None => {}
        }
        if let Some(since) = self.since {
            conditions.push("date >= ?");
            values.push(Value::Integer(millis(since)));
        }
        if let Some(until) = self.until {
            conditions.push("date < ?");
            values.push(Value::Integer(millis(until)));
        }
        (format!("WHERE {}", conditions.join(" AND ")), values)
    }
}

/// A block of a listing, without its output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: i64,
    pub date: SystemTime,
    pub duration: Option<Duration>,
    pub exit_code: Option<i32>,
    /// See [`Record::interrupted`].
    pub interrupted: bool,
    pub command: String,
    pub directory: Option<PathBuf>,
    pub host: Option<String>,
}

/// The open database.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
    path: PathBuf,
    /// Device and inode of the file opened.
    file: (u64, u64),
}

impl Store {
    /// Opens the database of the folder `dir` with `key`, creating it when it does not
    /// exist. The folder and the file are private to the user.
    pub fn open(dir: &Path, key: &Key) -> Result<Self, StoreError> {
        config::create_private_dir(dir)?;
        let _opening = lock(&dir.join(LOCK_FILE))?;
        let path = dir.join(FILE_NAME);
        // Created here so that SQLite gives its mode to the WAL files.
        OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

        let connection = Connection::open(&path)?;
        // A raw key: the 32 bytes themselves, with no key derivation.
        connection.pragma_update(None, "key", format!("x'{}'", key.hex()))?;
        // A SQLite without SQLCipher ignores the key and would write in clear.
        connection
            .query_row("PRAGMA cipher_version", [], |row| row.get::<_, String>(0))
            .optional()?
            .ok_or(StoreError::NotEncrypted)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        // Set before the first table; the database keeps it.
        connection.pragma_update(None, "auto_vacuum", "incremental")?;
        connection.pragma_update(None, "secure_delete", true)?;
        connection.query_row("PRAGMA journal_mode = wal", [], |_| Ok(()))?;

        let metadata = fs::metadata(&path)?;
        let file = (metadata.dev(), metadata.ino());
        let store = Self {
            connection,
            path,
            file,
        };
        store.create_schema()?;
        Ok(store)
    }

    fn create_schema(&self) -> Result<(), StoreError> {
        // A new database has no table yet.
        let created: bool = self.connection.query_row(
            "SELECT count(*) > 0 FROM sqlite_schema WHERE name = 'meta'",
            [],
            |row| row.get(0),
        )?;
        if created {
            return match self.meta("schema")? {
                Some(version) if version > SCHEMA_VERSION => Err(StoreError::NewerSchema(version)),
                _ => Ok(()),
            };
        }
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute_batch(SCHEMA)?;
        transaction.execute(
            "INSERT OR IGNORE INTO meta (name, value) VALUES ('schema', ?1), ('activated', ?2)",
            params![SCHEMA_VERSION, millis(SystemTime::now())],
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn meta(&self, name: &str) -> Result<Option<i64>, StoreError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM meta WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .optional()?)
    }

    fn set_meta(&self, name: &str, value: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO meta (name, value) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            params![name, value],
        )?;
        Ok(())
    }

    /// When the history was last turned on: at first, when the database was created.
    pub fn activated_at(&self) -> Result<Option<SystemTime>, StoreError> {
        Ok(self.meta("activated")?.map(time))
    }

    pub fn set_activated_at(&self, date: SystemTime) -> Result<(), StoreError> {
        self.set_meta("activated", millis(date))
    }

    /// When everything was last erased, `None` if it never was.
    pub fn erased_at(&self) -> Result<Option<SystemTime>, StoreError> {
        Ok(self.meta("erased")?.map(time))
    }

    /// Adds `record`. `false` when its fingerprint is already known, erased or not: the
    /// database is left as it was.
    pub fn insert(&self, record: &Record) -> Result<bool, StoreError> {
        let added = self.connection.execute(
            "INSERT INTO blocks (fingerprint, date, duration, exit_code, command, directory,
                                 host, header, output, text, interrupted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (fingerprint) DO NOTHING",
            params![
                record.fingerprint.0,
                millis(record.date),
                record.duration.map(duration_millis),
                record.exit_code,
                record.command,
                record
                    .directory
                    .as_ref()
                    .map(|directory| directory.as_os_str().as_bytes()),
                record.host,
                record.header,
                record.output,
                record.text,
                record.interrupted,
            ],
        )?;
        Ok(added > 0)
    }

    /// At most `limit` blocks matching `filter`, the most recent first, after skipping
    /// `offset` of them.
    pub fn list(
        &self,
        filter: &Filter,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Summary>, StoreError> {
        let (clause, mut values) = filter.clause();
        values.push(Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
        values.push(Value::Integer(i64::try_from(offset).unwrap_or(i64::MAX)));
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, date, duration, exit_code, command, directory, host, interrupted
             FROM blocks
             {clause} ORDER BY date DESC, id DESC LIMIT ? OFFSET ?"
        ))?;
        let rows = statement.query_map(params_from_iter(values), summary)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The whole block `id`, `None` when it does not exist or was erased.
    pub fn get(&self, id: i64) -> Result<Option<Record>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!("{SELECT_RECORD} WHERE id = ?1 AND deleted = 0"),
                [id],
                record,
            )
            .optional()?)
    }

    /// The most recent block of `command`, run in `directory` on `host` (`None` for a
    /// local shell) and started before `before`. One interrupted never finished, so it
    /// is not a previous run.
    pub fn previous(
        &self,
        command: &str,
        directory: Option<&Path>,
        host: Option<&str>,
        before: SystemTime,
    ) -> Result<Option<Record>, StoreError> {
        Ok(self
            .connection
            .query_row(
                // `IS` also matches an unknown directory and a local host, both NULL.
                &format!(
                    "{SELECT_RECORD} WHERE deleted = 0 AND interrupted = 0 AND command = ?1
                     AND directory IS ?2 AND host IS ?3 AND date < ?4
                     ORDER BY date DESC, id DESC LIMIT 1"
                ),
                params![
                    command,
                    directory.map(|directory| directory.as_os_str().as_bytes()),
                    host,
                    millis(before),
                ],
                record,
            )
            .optional()?)
    }

    /// The blocks of `fingerprints`, in their order, those never recorded or erased left
    /// out.
    pub fn fetch(&self, fingerprints: &[Fingerprint]) -> Result<Vec<Record>, StoreError> {
        let mut statement = self.connection.prepare(&format!(
            "{SELECT_RECORD} WHERE fingerprint = ?1 AND deleted = 0"
        ))?;
        let mut records = Vec::new();
        for fingerprint in fingerprints {
            records.extend(statement.query_row([fingerprint.0], record).optional()?);
        }
        Ok(records)
    }

    /// The remote hosts that have blocks, sorted.
    pub fn hosts(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT DISTINCT host FROM blocks
             WHERE deleted = 0 AND host IS NOT NULL ORDER BY host",
        )?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Erases the block `id`, keeping its fingerprint.
    pub fn erase(&self, id: i64) -> Result<(), StoreError> {
        self.connection
            .execute(&format!("{ERASE} WHERE id = ?1 AND deleted = 0"), [id])?;
        self.compact_index()?;
        self.reclaim()
    }

    /// Erases the blocks matching `filter`, keeping their fingerprints, and returns how
    /// many they were.
    pub fn erase_matching(&self, filter: &Filter) -> Result<usize, StoreError> {
        let (clause, values) = filter.clause();
        let erased = self
            .connection
            .execute(&format!("{ERASE} {clause}"), params_from_iter(values))?;
        self.compact_index()?;
        self.reclaim()?;
        Ok(erased)
    }

    /// Erases everything, fingerprints included: [`Self::erased_at`] tells what a
    /// replay must not record again.
    pub fn erase_all(&self) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute("DELETE FROM blocks", [])?;
        self.set_meta("erased", millis(SystemTime::now()))?;
        transaction.commit()?;
        self.compact_index()?;
        self.reclaim()
    }

    /// Removes the blocks started more than `max_age` before `now`, then, when the
    /// database holds more than `max_size` bytes, the oldest ones until it is a tenth
    /// below, so that the next insertions do not purge again. Returns how many were
    /// removed.
    pub fn purge(
        &self,
        max_age: Duration,
        max_size: u64,
        now: SystemTime,
    ) -> Result<usize, StoreError> {
        let oldest_kept = millis(now.checked_sub(max_age).unwrap_or(UNIX_EPOCH));
        let mut removed = self.connection.execute(
            "DELETE FROM blocks WHERE deleted = 0 AND date < ?1",
            [oldest_kept],
        )?;
        if removed > 0 {
            self.compact_index()?;
        }
        self.reclaim()?;
        if self.used_bytes()? <= max_size {
            return Ok(removed);
        }
        let target = max_size - max_size / 10;
        loop {
            let excess = self.used_bytes()?.saturating_sub(target);
            if excess == 0 {
                break;
            }
            // The index and the pages make a block take more than its texts: aim below
            // the excess and measure again, rather than remove too much at once.
            let batch = self.remove_oldest(excess / 4)?;
            if batch == 0 {
                break;
            }
            removed += batch;
            self.compact_index()?;
            self.reclaim()?;
        }
        Ok(removed)
    }

    /// Removes the oldest blocks, one at least, until their texts make `bytes`.
    fn remove_oldest(&self, bytes: u64) -> Result<usize, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, octet_length(command) + octet_length(header)
                        + octet_length(output) + octet_length(text)
             FROM blocks WHERE deleted = 0 ORDER BY date, id",
        )?;
        let mut rows = statement.query([])?;
        let mut ids = Vec::new();
        let mut found = 0;
        while ids.is_empty() || found < bytes {
            let Some(row) = rows.next()? else {
                break;
            };
            ids.push(row.get::<_, i64>(0)?);
            found += u64::try_from(row.get::<_, i64>(1)?).unwrap_or_default();
        }
        drop(rows);
        let transaction = self.connection.unchecked_transaction()?;
        for id in &ids {
            transaction.execute("DELETE FROM blocks WHERE id = ?1", [id])?;
        }
        transaction.commit()?;
        Ok(ids.len())
    }

    /// Rewrites the search index in one piece: what was removed stays in its pages
    /// otherwise.
    fn compact_index(&self) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO blocks_fts (blocks_fts) VALUES ('optimize')",
            [],
        )?;
        Ok(())
    }

    /// Bytes of the pages holding data.
    fn used_bytes(&self) -> Result<u64, StoreError> {
        let bytes: i64 = self.connection.query_row(
            "SELECT (page_count - freelist_count) * page_size
             FROM pragma_page_count, pragma_freelist_count, pragma_page_size",
            [],
            |row| row.get(0),
        )?;
        Ok(u64::try_from(bytes).unwrap_or_default())
    }

    /// Gives the freed pages back to the file system and empties the WAL, where the
    /// removed blocks would otherwise stay.
    fn reclaim(&self) -> Result<(), StoreError> {
        let mut vacuum = self.connection.prepare("PRAGMA incremental_vacuum")?;
        // Each step frees one page.
        let mut pages = vacuum.query([])?;
        while pages.next()?.is_some() {}
        drop(pages);
        // Answers "busy" instead of failing while another window reads: the next
        // checkpoint does it.
        self.connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Whether the file opened is no longer the database of its folder: another window
    /// deleted it, and what is written now would be lost.
    pub fn replaced(&self) -> bool {
        match fs::metadata(&self.path) {
            Ok(metadata) => (metadata.dev(), metadata.ino()) != self.file,
            Err(error) => {
                log::debug!("cannot read the history database: {error}");
                error.kind() == io::ErrorKind::NotFound
            }
        }
    }
}

/// Bytes the database of the folder `dir` takes on disk, its WAL included: 0 when there
/// is none. Needs no key.
pub fn size_on_disk(dir: &Path) -> Result<u64, StoreError> {
    let mut size = 0;
    for name in [FILE_NAME, WAL_NAME] {
        match fs::metadata(dir.join(name)) {
            Ok(metadata) => size += metadata.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(size)
}

/// Deletes the database of the folder `dir`, whether it can be opened or not.
pub fn delete(dir: &Path) -> Result<(), StoreError> {
    let _opening = lock(&dir.join(LOCK_FILE))?;
    for name in [FILE_NAME, WAL_NAME, SHM_NAME] {
        match fs::remove_file(dir.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Reads a row of [`SELECT_RECORD`].
fn record(row: &Row<'_>) -> rusqlite::Result<Record> {
    let block = summary(row)?;
    Ok(Record {
        fingerprint: Fingerprint(row.get(8)?),
        date: block.date,
        duration: block.duration,
        exit_code: block.exit_code,
        interrupted: block.interrupted,
        command: block.command,
        directory: block.directory,
        host: block.host,
        header: row.get(9)?,
        output: row.get(10)?,
        text: row.get(11)?,
    })
}

/// Reads the first columns of a row of `blocks`.
fn summary(row: &Row<'_>) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: row.get(0)?,
        date: time(row.get(1)?),
        duration: row
            .get::<_, Option<i64>>(2)?
            .map(|millis| Duration::from_millis(u64::try_from(millis).unwrap_or_default())),
        exit_code: row.get(3)?,
        command: row.get(4)?,
        directory: row
            .get::<_, Option<Vec<u8>>>(5)?
            .map(|bytes| PathBuf::from(std::ffi::OsString::from_vec(bytes))),
        host: row.get(6)?,
        interrupted: row.get(7)?,
    })
}

/// Milliseconds since the Unix epoch, 0 before it.
fn millis(date: SystemTime) -> i64 {
    date.duration_since(UNIX_EPOCH).map_or(0, duration_millis)
}

fn duration_millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

fn time(millis: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(u64::try_from(millis).unwrap_or_default())
}

#[cfg(test)]
mod tests;
