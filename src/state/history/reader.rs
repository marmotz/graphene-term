//! The thread which reads the history, so that neither the keychain nor the database is
//! called on the UI thread: one per open history window, and one per search of a previous
//! run. It ends with the channel of its requests, once they are answered.

use std::iter;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::SystemTime;

use crate::platform::keychain::Keychain;
use crate::state::history::Record;
use crate::state::history::key;
use crate::state::history::replay;
use crate::state::history::store::{self, Filter, Store, Summary};
use crate::state::history::writer::Problem;
use crate::timeline::export::Span;

/// What the window asks. `seq` comes back with the reply, so that the answer to an
/// outdated question is told apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// The `limit` most recent blocks matching `filter`.
    List {
        seq: u64,
        filter: Filter,
        limit: usize,
    },
    /// The whole block `id`, its stored text replayed.
    Preview { seq: u64, id: i64 },
    /// The previous run of a command, see [`Store::previous`].
    Previous {
        command: String,
        directory: Option<PathBuf>,
        host: Option<String>,
        before: SystemTime,
    },
}

/// The blocks of a listing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub rows: Vec<Summary>,
    /// Older blocks match too.
    pub more: bool,
    /// The remote hosts which have blocks, whatever the filter.
    pub hosts: Vec<String>,
}

/// A block as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub record: Record,
    /// Prompt and typed command.
    pub header: Vec<Vec<Span>>,
    pub output: Vec<Vec<Span>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    List {
        seq: u64,
        listing: Result<Listing, Problem>,
    },
    /// `None` when the block is gone.
    Preview {
        seq: u64,
        preview: Result<Option<Box<Preview>>, Problem>,
    },
    /// `None` when the history has no earlier run.
    Previous(Result<Option<Box<Preview>>, Problem>),
}

/// Starts a thread reading the history of the folder `dir` with the keys of `keychain`.
/// It calls `notify` after each reply. The database is never created.
pub fn start<K: Keychain + 'static>(
    keychain: K,
    dir: PathBuf,
    notify: impl Fn() + Send + 'static,
) -> std::io::Result<(Sender<Request>, Receiver<Reply>)> {
    let (requests, received) = mpsc::channel();
    let (replies, answered) = mpsc::channel();
    thread::Builder::new()
        .name("history-reader".to_owned())
        .spawn(move || run(&keychain, &dir, &received, &replies, &notify))?;
    Ok((requests, answered))
}

fn run(
    keychain: &dyn Keychain,
    dir: &Path,
    requests: &Receiver<Request>,
    replies: &Sender<Reply>,
    notify: &dyn Fn(),
) {
    let mut store = None;
    while let Ok(first) = requests.recv() {
        // Only the last question of each kind matters: typing does not queue searches.
        let (mut list, mut preview, mut previous) = (None, None, None);
        for request in iter::once(first).chain(requests.try_iter()) {
            match request {
                Request::List { .. } => list = Some(request),
                Request::Preview { .. } => preview = Some(request),
                Request::Previous { .. } => previous = Some(request),
            }
        }
        for request in list.into_iter().chain(preview).chain(previous) {
            let reply = answer(keychain, dir, &mut store, request);
            if replies.send(reply).is_err() {
                return;
            }
            notify();
        }
    }
}

fn answer(
    keychain: &dyn Keychain,
    dir: &Path,
    store: &mut Option<Store>,
    request: Request,
) -> Reply {
    let opened = open(keychain, dir, store);
    match request {
        Request::List { seq, filter, limit } => Reply::List {
            seq,
            listing: opened.and_then(|store| match store {
                Some(store) => list(store, &filter, limit),
                None => Ok(Listing::default()),
            }),
        },
        Request::Preview { seq, id } => Reply::Preview {
            seq,
            preview: opened.and_then(|store| match store {
                Some(store) => preview(store, id),
                None => Ok(None),
            }),
        },
        Request::Previous {
            command,
            directory,
            host,
            before,
        } => Reply::Previous(opened.and_then(|store| match store {
            Some(store) => {
                let record =
                    store.previous(&command, directory.as_deref(), host.as_deref(), before)?;
                Ok(record.map(replayed))
            }
            None => Ok(None),
        })),
    }
}

/// The open database, `None` when there is none.
fn open<'store>(
    keychain: &dyn Keychain,
    dir: &Path,
    store: &'store mut Option<Store>,
) -> Result<Option<&'store Store>, Problem> {
    if store.as_ref().is_some_and(Store::replaced) {
        *store = None;
    }
    let exists = dir
        .join(store::FILE_NAME)
        .try_exists()
        .map_err(|error| Problem::Failed(error.to_string()))?;
    if !exists {
        *store = None;
    } else if store.is_none() {
        let key = key::load_or_create(keychain, dir)?;
        *store = Some(Store::open(dir, &key)?);
    }
    Ok(store.as_ref())
}

fn list(store: &Store, filter: &Filter, limit: usize) -> Result<Listing, Problem> {
    // One more tells whether there are others.
    let mut rows = store.list(filter, 0, limit.saturating_add(1))?;
    let more = rows.len() > limit;
    rows.truncate(limit);
    Ok(Listing {
        rows,
        more,
        hosts: store.hosts()?,
    })
}

fn preview(store: &Store, id: i64) -> Result<Option<Box<Preview>>, Problem> {
    Ok(store.get(id)?.map(replayed))
}

fn replayed(record: Record) -> Box<Preview> {
    Box::new(Preview {
        header: replay::lines(&record.header),
        output: replay::lines(&record.output),
        record,
    })
}

#[cfg(test)]
mod tests;
