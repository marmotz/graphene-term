//! What the providers which run a command share: finding it, its version, the empty
//! directory it works in, its input and output, and its whole process group.
//!
//! The content only goes through the standard input: arguments are visible to every
//! process of the computer.

use std::ffi::OsStr;
use std::fs::{DirBuilder, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::ops::ControlFlow;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::assistant::Role;
use crate::assistant::provider::{Cancel, Failure, Request, detail};
use crate::platform::editor::is_executable;

/// Longest delay before a cancellation is seen.
const POLL: Duration = Duration::from_millis(50);
/// Longest wait for a command which closed its output to end.
const EXIT_GRACE: Duration = Duration::from_secs(1);
/// How much of the error output is kept.
const STDERR_LIMIT: u64 = 1 << 16;
/// Attempts to start a file that is being written, by an update of the command.
const BUSY_ATTEMPTS: u32 = 20;

/// A version of a command: major, minor, patch.
pub type Version = [u32; 3];

/// How a command ended.
#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// The reader of its output asked to stop.
    Stopped,
    Cancelled,
    /// It ended by itself.
    Exited {
        success: bool,
        stderr: String,
    },
}

/// The command `command` names, a path or a name, or else `program`. Names are looked
/// up in the absolute directories of `path`.
pub fn find(
    command: Option<&str>,
    program: &str,
    path: Option<&OsStr>,
) -> Result<PathBuf, Failure> {
    let name = command.unwrap_or(program);
    let found = if name.contains('/') {
        std::path::absolute(name)
            .ok()
            .filter(|file| is_executable(file))
    } else {
        path.and_then(|path| {
            std::env::split_paths(path)
                .filter(|directory| directory.is_absolute())
                .map(|directory| directory.join(name))
                .find(|file| is_executable(file))
        })
    };
    found.ok_or_else(|| Failure::NotFound(name.to_owned()))
}

/// The first `x.y.z` word of `output`.
fn version(output: &str) -> Option<Version> {
    output.split_whitespace().find_map(|word| {
        let mut parts = word.split('.').map(|part| part.parse().ok());
        let version = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(version)
    })
}

fn dotted([major, minor, patch]: Version) -> String {
    format!("{major}.{minor}.{patch}")
}

/// Refuses a command older than `minimum`, or which does not tell its version. `Ok` as
/// well once cancelled.
pub fn check_version(file: &Path, minimum: Version, cancel: &Cancel) -> Result<(), Failure> {
    let mut found = None;
    let end = run(file, &["--version"], "", cancel, &mut |line| {
        found = found.or_else(|| version(line));
        ControlFlow::Continue(())
    })?;
    match (end, found) {
        (End::Cancelled, _) => Ok(()),
        (_, Some(found)) if found >= minimum => Ok(()),
        (_, Some(found)) => Err(Failure::OldVersion {
            found: dotted(found),
            needed: dotted(minimum),
        }),
        (End::Exited { stderr, .. }, None) => Err(command_failure(&stderr)),
        (End::Stopped, None) => Err(command_failure("")),
    }
}

/// A failure of the command, with what it said.
pub fn command_failure(said: &str) -> Failure {
    Failure::Command(detail(said, &[]))
}

/// The whole conversation as one text: the commands keep nothing between two requests.
pub fn transcript(request: &Request) -> String {
    let mut images = 0;
    // The images follow the text, numbered in order.
    let messages: Vec<_> = request
        .sent()
        .map(|message| {
            let mut content = message.content.clone();
            if !message.images.is_empty() {
                let names: Vec<_> = message
                    .images
                    .iter()
                    .map(|_| {
                        images += 1;
                        format!("Image {images}")
                    })
                    .collect();
                content.push_str(&format!("\n[attached: {}]", names.join(", ")));
            }
            (message.role, content)
        })
        .collect();
    let Some(((_, last), history)) = messages.split_last() else {
        return String::new();
    };
    if history.is_empty() {
        return last.clone();
    }
    let mut text = String::from("Conversation so far:\n");
    for (role, content) in history {
        let author = match role {
            Role::User => "User",
            Role::Assistant => "Assistant",
        };
        text.push_str(&format!("\n{author}:\n{content}\n"));
    }
    text.push_str("\nAnswer this new message from the user:\n\n");
    text.push_str(last);
    text
}

/// An empty directory only the user can read, removed with its content when dropped.
struct WorkDir(PathBuf);

impl WorkDir {
    fn create() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::UNIX_EPOCH
            .elapsed()
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        let path = std::env::temp_dir().join(format!(
            "graphene-assistant-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        // Fails on an existing one, which may belong to someone else.
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            log::debug!("cannot remove the directory of the assistant: {error}");
        }
    }
}

fn spawn(command: &mut Command) -> io::Result<Child> {
    let mut attempts = 0;
    loop {
        match command.spawn() {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy
                    && attempts < BUSY_ATTEMPTS =>
            {
                attempts += 1;
                thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

/// Kills `child` and everything it started. It must not have been waited for, unless
/// some of its group still runs.
fn kill_group(child: &Child) {
    let Ok(group) = libc::pid_t::try_from(child.id()) else {
        return;
    };
    // SAFETY: `killpg` only takes numbers. The group is the one the child was started
    // in, whose number is not given again while the child is not waited for.
    if unsafe { libc::killpg(group, libc::SIGKILL) } != 0 {
        log::debug!(
            "cannot stop the assistant command: {}",
            io::Error::last_os_error()
        );
    }
}

fn read_lines(output: impl Read + Send + 'static) -> io::Result<Receiver<String>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("assistant-stdout".to_owned())
        .spawn(move || {
            let mut reader = BufReader::new(output);
            let mut line = Vec::new();
            loop {
                line.clear();
                match reader.read_until(b'\n', &mut line) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(error) => {
                        log::debug!("cannot read the assistant command: {error}");
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&line).trim_end().to_owned();
                if sender.send(text).is_err() {
                    break;
                }
            }
        })?;
    Ok(receiver)
}

/// The start of the error output, once it is closed. The rest is read and dropped, so
/// that the command never waits for it to be read.
fn read_errors(mut output: impl Read + Send + 'static) -> io::Result<Receiver<String>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("assistant-stderr".to_owned())
        .spawn(move || {
            let mut bytes = Vec::new();
            let read = (&mut output)
                .take(STDERR_LIMIT)
                .read_to_end(&mut bytes)
                .and_then(|_| io::copy(&mut output, &mut io::sink()));
            if let Err(error) = read {
                log::debug!("cannot read the errors of the assistant command: {error}");
            }
            #[expect(
                clippy::let_underscore_must_use,
                reason = "nobody listens once the request is over"
            )]
            let _ = sender.send(String::from_utf8_lossy(&bytes).into_owned());
        })?;
    Ok(receiver)
}

/// [`run_with`] without any file.
pub fn run(
    file: &Path,
    args: &[&str],
    input: &str,
    cancel: &Cancel,
    on_line: &mut dyn FnMut(&str) -> ControlFlow<()>,
) -> Result<End, Failure> {
    run_with(file, args, &[], input, cancel, on_line)
}

/// Writes `files`, by name and content, in a directory only the user can read.
fn write_files(directory: &Path, files: &[(String, &[u8])]) -> io::Result<()> {
    for (name, content) in files {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(directory.join(name))?
            .write_all(content)?;
    }
    Ok(())
}

/// Runs `file` in an empty directory, which only holds `files`, writes `input` to it and gives each line of its
/// output to `on_line`. Nothing of its process group is left running on return, and the
/// directory is removed.
pub fn run_with(
    file: &Path,
    args: &[&str],
    files: &[(String, &[u8])],
    input: &str,
    cancel: &Cancel,
    on_line: &mut dyn FnMut(&str) -> ControlFlow<()>,
) -> Result<End, Failure> {
    let failed = |error: io::Error| command_failure(&error.to_string());
    if cancel.is_cancelled() {
        return Ok(End::Cancelled);
    }
    let directory = WorkDir::create().map_err(failed)?;
    write_files(&directory.0, files).map_err(failed)?;
    let mut command = Command::new(file);
    command
        .args(args)
        .current_dir(&directory.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = spawn(&mut command).map_err(failed)?;
    let end = follow(&mut child, input, cancel, on_line);
    if end.is_err() {
        kill_group(&child);
    }
    if let Err(error) = child.wait() {
        log::debug!("cannot wait for the assistant command: {error}");
    }
    end.map_err(failed)
}

fn follow(
    child: &mut Child,
    input: &str,
    cancel: &Cancel,
    on_line: &mut dyn FnMut(&str) -> ControlFlow<()>,
) -> io::Result<End> {
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(io::Error::other("a stream of the command is missing"));
    };
    let lines = read_lines(stdout)?;
    let errors = read_errors(stderr)?;
    let input = input.to_owned();
    // On a thread of its own: the command may write before it has read everything.
    thread::Builder::new()
        .name("assistant-stdin".to_owned())
        .spawn(move || {
            if let Err(error) = stdin.write_all(input.as_bytes()) {
                log::debug!("cannot write to the assistant command: {error}");
            }
        })?;
    loop {
        if cancel.is_cancelled() {
            kill_group(child);
            return Ok(End::Cancelled);
        }
        match lines.recv_timeout(POLL) {
            Ok(line) => {
                if on_line(&line).is_break() {
                    kill_group(child);
                    return Ok(End::Stopped);
                }
            }
            // Something it started may keep its output open after its end.
            Err(RecvTimeoutError::Timeout) => {
                if child.try_wait()?.is_some() {
                    break;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let deadline = Instant::now() + EXIT_GRACE;
    while child.try_wait()?.is_none() && Instant::now() < deadline && !cancel.is_cancelled() {
        thread::sleep(Duration::from_millis(5));
    }
    kill_group_quietly(child);
    let success = child.wait()?.success();
    let stderr = errors.recv_timeout(EXIT_GRACE).unwrap_or_default();
    Ok(End::Exited { success, stderr })
}

/// Stops what an ended command left behind: usually nothing.
fn kill_group_quietly(child: &Child) {
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // SAFETY: as in `kill_group`; an empty group only makes the call fail.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
}

#[cfg(test)]
pub mod tests;
