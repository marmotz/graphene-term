//! Wake-ups of the server loop from outside its descriptors: `SIGCHLD` (a pane's
//! process ended), on Linux the end of the D-Bus session bus (the user's session is
//! over), a choice in the menu of the icon ([`super::tray`]), and the end of the replay of
//! a detached pane ([`super::replays`]). Each writes one byte to a pipe that the loop polls.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicI32, Ordering};

use super::pty::{set_cloexec, set_nonblocking};

/// Byte written when a child process changed state.
const CHILD: u8 = b'c';
/// Byte written when the session bus closed.
const SESSION_END: u8 = b's';
/// Byte written when the user chose an entry of the menu of the icon.
const TRAY: u8 = b't';
/// Byte written when the replay of a detached pane ended.
const REPLAY: u8 = b'r';

/// Write end of the pipe, for the signal handler. `-1` until [`Wake::install`].
static SIGNAL_FD: AtomicI32 = AtomicI32::new(-1);

/// What woke the loop up.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Events {
    /// Some child process changed state: reap them all with `waitpid`.
    pub child: bool,
    /// The user's session ended: stop everything.
    pub session_end: bool,
    /// The user chose an entry of the menu of the icon: take the actions of the tray.
    pub tray: bool,
}

/// The wake-up pipe of the server loop.
#[derive(Debug)]
pub struct Wake {
    read: OwnedFd,
    write: OwnedFd,
}

impl Wake {
    /// Creates the pipe and routes `SIGCHLD` to it. One server runs per process, so the
    /// handler is installed once.
    pub fn install() -> io::Result<Self> {
        let wake = Self::new()?;
        SIGNAL_FD.store(wake.write.as_raw_fd(), Ordering::SeqCst);
        // SAFETY: the handler only calls `write`, which is async-signal-safe, and keeps
        // `errno` as it found it.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_sigchld as extern "C" fn(libc::c_int) as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART | libc::SA_NOCLDSTOP;
            libc::sigemptyset(&mut action.sa_mask);
            if libc::sigaction(libc::SIGCHLD, &action, std::ptr::null_mut()) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(wake)
    }

    /// Creates the pipe alone, without the signal handler.
    pub(super) fn new() -> io::Result<Self> {
        let mut fds = [0 as RawFd; 2];
        // SAFETY: `fds` holds the two descriptors `pipe` writes.
        if unsafe { libc::pipe(fds.as_mut_ptr()) } < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `pipe` succeeded, so both descriptors are open and owned by nobody else.
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        for fd in [read.as_raw_fd(), write.as_raw_fd()] {
            set_cloexec(fd)?;
            set_nonblocking(fd)?;
        }
        Ok(Self { read, write })
    }

    /// The descriptor to poll for reading.
    pub fn fd(&self) -> RawFd {
        self.read.as_raw_fd()
    }

    /// A handle that other threads use to wake the loop up.
    pub fn notifier(&self) -> io::Result<Notifier> {
        Ok(Notifier(self.write.try_clone()?))
    }

    /// Empties the pipe and says what was written to it.
    pub fn drain(&self) -> Events {
        let mut events = Events::default();
        let mut buf = [0u8; 64];
        loop {
            // SAFETY: `buf` is writable for its length and the descriptor is open.
            let read = unsafe { libc::read(self.fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if read <= 0 {
                return events;
            }
            for byte in &buf[..read as usize] {
                match *byte {
                    CHILD => events.child = true,
                    SESSION_END => events.session_end = true,
                    TRAY => events.tray = true,
                    _ => {}
                }
            }
        }
    }
}

impl Drop for Wake {
    fn drop(&mut self) {
        // The handler must never write to a descriptor number reused after this one.
        #[expect(
            clippy::let_underscore_must_use,
            reason = "another `Wake` may have taken the place"
        )]
        let _ = SIGNAL_FD.compare_exchange(
            self.write.as_raw_fd(),
            -1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
    }
}

/// Wakes the server loop up from another thread.
#[derive(Debug)]
pub struct Notifier(OwnedFd);

impl Notifier {
    /// Tells the loop that the user's session ended.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn session_end(&self) {
        write_byte(self.0.as_raw_fd(), SESSION_END);
    }

    /// Tells the loop that the replay it waits for ended. It only has to wake up: it
    /// looks at the replays on every turn.
    pub fn replay(&self) {
        write_byte(self.0.as_raw_fd(), REPLAY);
    }

    /// Tells the loop that the icon queued an action.
    pub fn tray(&self) {
        write_byte(self.0.as_raw_fd(), TRAY);
    }
}

fn write_byte(fd: RawFd, byte: u8) {
    // SAFETY: one readable byte; a full pipe already holds a wake-up, so a failed write
    // loses nothing.
    unsafe {
        libc::write(fd, (&byte as *const u8).cast(), 1);
    }
}

extern "C" fn on_sigchld(_: libc::c_int) {
    let fd = SIGNAL_FD.load(Ordering::SeqCst);
    if fd >= 0 {
        let saved = io::Error::last_os_error().raw_os_error();
        write_byte(fd, CHILD);
        if let Some(errno) = saved {
            set_errno(errno);
        }
    }
}

#[cfg(target_os = "linux")]
fn set_errno(errno: libc::c_int) {
    // SAFETY: `__errno_location` returns the calling thread's `errno`.
    unsafe { *libc::__errno_location() = errno }
}

#[cfg(target_os = "macos")]
fn set_errno(errno: libc::c_int) {
    // SAFETY: `__error` returns the calling thread's `errno`.
    unsafe { *libc::__error() = errno }
}

/// Watches the D-Bus session bus in a thread of its own and tells the loop when the
/// connection closes, which happens when the user's session ends. Without a session
/// bus (none running, or not Linux), nothing is watched.
pub fn watch_session(notifier: Notifier) {
    #[cfg(target_os = "linux")]
    {
        let spawned = std::thread::Builder::new()
            .name("mux-session".into())
            .spawn(move || {
                use futures_util::StreamExt;
                let watched = zbus::block_on(async {
                    let connection = zbus::Connection::session().await?;
                    let mut messages = zbus::MessageStream::from(&connection);
                    // The stream ends once the connection is closed.
                    while messages.next().await.is_some() {}
                    zbus::Result::Ok(())
                });
                match watched {
                    Ok(()) => notifier.session_end(),
                    Err(error) => log::info!("no session bus to watch: {error}"),
                }
            });
        if let Err(error) = spawned {
            log::warn!("cannot watch the session bus: {error}");
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = notifier;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_bytes_come_out_as_events() {
        let wake = Wake::new().unwrap();
        assert_eq!(wake.drain(), Events::default());
        wake.notifier().unwrap().session_end();
        wake.notifier().unwrap().tray();
        wake.notifier().unwrap().replay();
        write_byte(wake.write.as_raw_fd(), CHILD);
        assert_eq!(
            wake.drain(),
            Events {
                child: true,
                session_end: true,
                tray: true,
            }
        );
        assert_eq!(wake.drain(), Events::default());
    }
}
