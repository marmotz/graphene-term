//! The PTYs of the server's panes, created with `openpty` rather than
//! `alacritty_terminal::tty`: the server owns the raw master descriptor, which a later
//! handover to a new binary can pass on through `execve`.

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::mux::protocol::{ForegroundProgram, PtySize, Spawn};

/// The PTY of one pane and the process started on it.
#[derive(Debug)]
pub struct PanePty {
    /// The master side, non-blocking and closed on `exec`.
    master: OwnedFd,
    /// The process started on the PTY: the leader of its session and of its process
    /// group.
    pid: libc::pid_t,
}

impl PanePty {
    /// Opens a PTY of `spawn.size` and starts `spawn.program` on it, in a session of its
    /// own whose controlling terminal is the PTY. The variables of `spawn.env` are set on
    /// top of the server's environment; a `cwd` that is not a folder is ignored.
    pub fn spawn(spawn: &Spawn) -> io::Result<Self> {
        let (master, slave) = open_pty(spawn.size)?;
        let mut command = Command::new(&spawn.program);
        command
            .args(&spawn.args)
            .envs(spawn.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        if let Some(cwd) = spawn.cwd.as_ref().filter(|cwd| cwd.is_dir()) {
            command.current_dir(cwd);
        }
        // SAFETY: the closure only makes async-signal-safe calls (`setsid`, `ioctl`), as
        // required between `fork` and `exec`.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    return Err(io::Error::last_os_error());
                }
                // The standard input is the slave by now: make it the controlling
                // terminal of the new session.
                #[allow(clippy::useless_conversion)]
                if libc::ioctl(0, libc::TIOCSCTTY.into(), 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        let pid = libc::pid_t::try_from(child.id())
            .map_err(|_| io::Error::other("process id out of range"))?;
        // The server reaps its children with `waitpid` itself: the handle is dropped
        // without waiting, which leaves the process running.
        drop(child);
        Ok(Self { master, pid })
    }

    /// The PTY of a pane whose master is `master` and whose process is `pid`, handed
    /// over by the server this one replaced: `master` is made non-blocking and closed on
    /// `exec` again.
    pub fn resume(master: OwnedFd, pid: libc::pid_t) -> io::Result<Self> {
        set_cloexec(master.as_raw_fd())?;
        set_nonblocking(master.as_raw_fd())?;
        Ok(Self { master, pid })
    }

    pub fn pid(&self) -> libc::pid_t {
        self.pid
    }

    pub fn fd(&self) -> RawFd {
        self.master.as_raw_fd()
    }

    /// Reads what the program wrote, `Ok(0)` at the end (`EIO` once every slave
    /// descriptor is closed, on Linux).
    pub fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        // SAFETY: `buf` is writable for `buf.len()` bytes and the descriptor is open.
        let read = unsafe { libc::read(self.fd(), buf.as_mut_ptr().cast(), buf.len()) };
        if read >= 0 {
            return Ok(read as usize);
        }
        let error = io::Error::last_os_error();
        match error.raw_os_error() {
            Some(libc::EIO) => Ok(0),
            _ => Err(error),
        }
    }

    /// Writes bytes typed in the pane, returning how many the PTY took.
    pub fn write(&self, bytes: &[u8]) -> io::Result<usize> {
        // SAFETY: `bytes` is readable for `bytes.len()` bytes and the descriptor is open.
        let written = unsafe { libc::write(self.fd(), bytes.as_ptr().cast(), bytes.len()) };
        if written >= 0 {
            Ok(written as usize)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Sets the size of the PTY. Its foreground group gets `SIGWINCH` in any case: from
    /// the kernel when the size changes, from here otherwise, so that a window that
    /// takes the pane back after replaying it has the program draw its screen again.
    pub fn resize(&self, size: PtySize) -> io::Result<()> {
        let winsize = winsize(size);
        let unchanged = self
            .size()
            .is_ok_and(|current| same_size(&current, &winsize));
        // SAFETY: `winsize` is a valid `struct winsize` and the descriptor is open.
        #[allow(clippy::useless_conversion)]
        let result = unsafe { libc::ioctl(self.fd(), libc::TIOCSWINSZ.into(), &winsize) };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        if unchanged {
            self.signal_foreground(libc::SIGWINCH);
        }
        Ok(())
    }

    /// The current size of the PTY, as the kernel reports it (`TIOCGWINSZ`).
    pub(crate) fn size(&self) -> io::Result<libc::winsize> {
        // SAFETY: `winsize` is plain data, valid when zeroed.
        let mut winsize: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: `winsize` is a valid out pointer and the descriptor is open.
        #[allow(clippy::useless_conversion)]
        let result = unsafe { libc::ioctl(self.fd(), libc::TIOCGWINSZ.into(), &mut winsize) };
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(winsize)
        }
    }

    /// Sends `signal` to the foreground process group of the PTY.
    fn signal_foreground(&self, signal: libc::c_int) {
        // SAFETY: the descriptor is open; `tcgetpgrp` only reads it.
        let group = unsafe { libc::tcgetpgrp(self.fd()) };
        if group > 0 {
            // SAFETY: `kill` has no memory precondition.
            unsafe { libc::kill(-group, signal) };
        }
    }

    /// The program in the foreground of the PTY, `None` when it is the pane's own
    /// process (the shell waits for a command) or the group cannot be read.
    pub fn foreground(&self) -> Option<ForegroundProgram> {
        // SAFETY: the descriptor is open; `tcgetpgrp` only reads it.
        let group = unsafe { libc::tcgetpgrp(self.fd()) };
        let group = foreground_group(self.pid, group)?;
        let pid = u32::try_from(group).ok()?;
        let name = crate::terminal::process::program_name(pid)?;
        let user = crate::terminal::process::process_user(pid);
        Some(ForegroundProgram {
            pid: group,
            name,
            user,
        })
    }

    /// The current folder of the pane's process.
    pub fn current_dir(&self) -> Option<PathBuf> {
        crate::terminal::process::current_dir(u32::try_from(self.pid).ok()?)
    }

    /// Sends `SIGHUP` to the process group of the pane, as closing a terminal does.
    /// Dropping the `PanePty` afterwards closes the master, which hangs up the rest of
    /// the session.
    pub fn hang_up(&self) {
        // SAFETY: `kill` has no memory precondition. The group is the pane's own: its
        // process leads it since `setsid`.
        unsafe {
            libc::kill(-self.pid, libc::SIGHUP);
        }
    }
}

/// The foreground group `group` (from `tcgetpgrp`) when it is not the pane's own
/// process `pid`.
fn foreground_group(pid: libc::pid_t, group: libc::pid_t) -> Option<libc::pid_t> {
    (group > 0 && group != pid).then_some(group)
}

fn same_size(a: &libc::winsize, b: &libc::winsize) -> bool {
    (a.ws_row, a.ws_col, a.ws_xpixel, a.ws_ypixel) == (b.ws_row, b.ws_col, b.ws_xpixel, b.ws_ypixel)
}

fn winsize(size: PtySize) -> libc::winsize {
    libc::winsize {
        ws_row: size.rows,
        ws_col: size.cols,
        ws_xpixel: size.cols.saturating_mul(size.cell_width),
        ws_ypixel: size.rows.saturating_mul(size.cell_height),
    }
}

/// The inverse of [`winsize`]: its pixels carry the cell dimensions multiplied by
/// the number of cells, so the division recovers them. Without cells to divide by,
/// or without pixels, they are unknown and read as `0`: the window that takes the
/// pane back falls back on its own cell dimensions.
pub(crate) fn pty_size(winsize: libc::winsize) -> PtySize {
    PtySize {
        cols: winsize.ws_col,
        rows: winsize.ws_row,
        cell_width: winsize.ws_xpixel.checked_div(winsize.ws_col).unwrap_or(0),
        cell_height: winsize.ws_ypixel.checked_div(winsize.ws_row).unwrap_or(0),
    }
}

/// Opens a PTY of `size`: the master, non-blocking and closed on `exec`, and the slave.
fn open_pty(size: PtySize) -> io::Result<(OwnedFd, File)> {
    let mut master: RawFd = -1;
    let mut slave: RawFd = -1;
    let mut winsize = winsize(size);
    // SAFETY: the out pointers are valid; the name and the termios are left out.
    let result = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            // `*mut` for macOS, which declares it so; Linux takes a `*const`.
            &raw mut winsize,
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `openpty` succeeded, so both descriptors are open and owned by nobody else.
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), File::from_raw_fd(slave)) };
    set_cloexec(master.as_raw_fd())?;
    set_cloexec(slave.as_raw_fd())?;
    set_nonblocking(master.as_raw_fd())?;
    set_utf8(master.as_raw_fd());
    Ok((master, slave))
}

/// Marks the input of the PTY as UTF-8, as alacritty does for its PTYs: in canonical
/// mode, erasing a character then erases all of its bytes. A failure is ignored.
fn set_utf8(fd: RawFd) {
    // SAFETY: `termios` is plain data, valid when zeroed, and filled by `tcgetattr`.
    let mut termios: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: `termios` is writable and the descriptor is open.
    if unsafe { libc::tcgetattr(fd, &mut termios) } == 0 {
        termios.c_iflag |= libc::IUTF8;
        // SAFETY: `termios` was filled by `tcgetattr`.
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &termios) };
    }
}

/// Sets `FD_CLOEXEC` on `fd`, so that the programs of other panes never inherit it.
pub fn set_cloexec(fd: RawFd) -> io::Result<()> {
    // SAFETY: `fcntl` on an open descriptor has no memory precondition.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fcntl` on an open descriptor has no memory precondition.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Sets or clears `FD_CLOEXEC` on `fd`: a handover keeps the descriptors it passes on
/// open across `exec`.
pub fn set_inherited(fd: RawFd, inherited: bool) -> io::Result<()> {
    if !inherited {
        return set_cloexec(fd);
    }
    // SAFETY: `fcntl` on an open descriptor has no memory precondition.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fcntl` on an open descriptor has no memory precondition.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Sets `O_NONBLOCK` on `fd`.
pub fn set_nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: `fcntl` on an open descriptor has no memory precondition.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fcntl` on an open descriptor has no memory precondition.
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Why `program` could not start, for the error sent back to the window.
pub fn spawn_error(program: &str, error: &io::Error) -> String {
    format!("{program}: {error}")
}

#[cfg(test)]
mod tests;
