//! What a pane's shell is doing: its current directory (from `/proc` on Linux,
//! `proc_pidinfo` on macOS), the program in the foreground of its terminal (Linux
//! only), and the name of a process (`/proc` on Linux, `proc_name` on macOS).

#[cfg(target_os = "linux")]
use std::fs;
use std::path::PathBuf;

/// The terminal's foreground process group (`tpgid`) from the content of
/// `/proc/<pid>/stat`. Fields are counted after the last `)`, because the command name
/// before it may contain spaces and parentheses.
#[cfg(any(target_os = "linux", test))]
fn parse_tpgid(stat: &str) -> Option<i32> {
    let (_, rest) = stat.rsplit_once(')')?;
    // After `comm`: state, ppid, pgrp, session, tty_nr, tpgid.
    rest.split_whitespace().nth(5)?.parse().ok()
}

/// The foreground process group when it is not the shell itself: some program runs in
/// the shell's terminal.
#[cfg(any(target_os = "linux", test))]
fn foreground_group(shell_pid: u32, tpgid: i32) -> Option<u32> {
    let group = u32::try_from(tpgid).ok().filter(|&group| group > 0)?;
    (group != shell_pid).then_some(group)
}

/// The name of the program running in the foreground of the shell's terminal, `None`
/// when the shell itself is in the foreground or `/proc` cannot be read.
pub fn foreground_program(shell_pid: u32) -> Option<String> {
    program_name(foreground_pid(shell_pid)?)
}

/// The process group in the foreground of the shell's terminal, `None` when it is the
/// shell itself or `/proc` cannot be read (Linux only).
pub fn foreground_pid(shell_pid: u32) -> Option<u32> {
    #[cfg(target_os = "linux")]
    {
        let stat = fs::read_to_string(format!("/proc/{shell_pid}/stat")).ok()?;
        foreground_group(shell_pid, parse_tpgid(&stat)?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = shell_pid;
        None
    }
}

/// The effective user id from the content of `/proc/<pid>/status`, whose `Uid` line
/// lists the real, effective, saved and filesystem ids.
#[cfg(any(target_os = "linux", test))]
fn parse_effective_uid(status: &str) -> Option<u32> {
    let ids = status.lines().find_map(|line| line.strip_prefix("Uid:"))?;
    ids.split_whitespace().nth(1)?.parse().ok()
}

/// Name of the user the process `pid` runs as (its effective one, so that `sudo` counts
/// as root), `None` when it cannot be read. Linux only: elsewhere, the user of this
/// process.
pub fn process_user(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        user_name(parse_effective_uid(&status)?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        current_user()
    }
}

/// Name of the user this process runs as.
pub fn current_user() -> Option<String> {
    // SAFETY: `geteuid` cannot fail and takes no pointer.
    user_name(unsafe { libc::geteuid() })
}

/// The name of `uid` in the password database.
fn user_name(uid: u32) -> Option<String> {
    let mut entry = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut buffer = vec![0 as libc::c_char; 1024];
    loop {
        let mut found = std::ptr::null_mut();
        // SAFETY: `entry` and `found` are writable, and `buffer` holds `buffer.len()`
        // bytes, the size passed to the call.
        let status = unsafe {
            libc::getpwuid_r(
                uid,
                entry.as_mut_ptr(),
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut found,
            )
        };
        if status == libc::ERANGE && buffer.len() < 1 << 20 {
            buffer.resize(buffer.len() * 2, 0);
            continue;
        }
        if status != 0 || found.is_null() {
            return None;
        }
        // SAFETY: the call succeeded, so `found` points to the filled `entry`, whose
        // name is a nul-terminated string in `buffer`, both still alive.
        let name = unsafe { std::ffi::CStr::from_ptr((*found).pw_name) };
        return Some(name.to_string_lossy().into_owned());
    }
}

/// The program name of the process `pid` (`/proc/<pid>/comm` on Linux, `proc_name` on
/// macOS), `None` when it cannot be read.
pub fn program_name(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        let name = comm.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }
    #[cfg(target_os = "macos")]
    {
        macos_program_name(pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pid;
        None
    }
}

/// The name of `pid` from `proc_name`, `None` when the call fails or the name is empty.
#[cfg(target_os = "macos")]
fn macos_program_name(pid: u32) -> Option<String> {
    let pid = libc::c_int::try_from(pid).ok()?;
    // `proc_name` writes at most `2 * MAXCOMLEN` bytes and a nul.
    let mut buf = [0u8; 2 * libc::MAXCOMLEN + 1];
    // SAFETY: `buf` is writable for `buf.len()` bytes, the size passed to the call.
    let written = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    let len = usize::try_from(written).ok().filter(|&len| len > 0)?;
    let name = String::from_utf8_lossy(&buf[..len.min(buf.len())]);
    let name = name.trim_end_matches('\0');
    (!name.is_empty()).then(|| name.to_owned())
}

/// The shell's current directory, `None` when it cannot be read.
pub fn current_dir(shell_pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        fs::read_link(format!("/proc/{shell_pid}/cwd")).ok()
    }
    #[cfg(target_os = "macos")]
    {
        macos_current_dir(shell_pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = shell_pid;
        None
    }
}

/// The current directory of `pid` from `proc_pidinfo(PROC_PIDVNODEPATHINFO)`, `None`
/// when the call fails or the path is empty.
#[cfg(target_os = "macos")]
fn macos_current_dir(pid: u32) -> Option<PathBuf> {
    use std::ffi::CStr;
    use std::mem::{MaybeUninit, size_of};
    use std::os::unix::ffi::OsStrExt;

    let pid = libc::c_int::try_from(pid).ok()?;
    let size = size_of::<libc::proc_vnodepathinfo>();
    let mut info = MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
    // SAFETY: `info` is a writable buffer of exactly `size` bytes, and the kernel writes
    // at most that many.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            info.as_mut_ptr().cast(),
            libc::c_int::try_from(size).ok()?,
        )
    };
    if usize::try_from(written).ok()? != size {
        return None;
    }
    // SAFETY: the buffer was zeroed and then filled by the kernel.
    let info = unsafe { info.assume_init() };
    // `vip_path` is a `[[c_char; 32]; 32]` standing for a `[c_char; MAXPATHLEN]`.
    let bytes: Vec<u8> = info
        .pvi_cdir
        .vip_path
        .iter()
        .flatten()
        .map(|&c| c as u8)
        .collect();
    let path = CStr::from_bytes_until_nul(&bytes).ok()?.to_bytes();
    (!path.is_empty()).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tpgid_is_the_sixth_field_after_comm() {
        let stat = "1234 (zsh) S 1000 1234 1234 34816 5678 4194304 0 0";
        assert_eq!(parse_tpgid(stat), Some(5678));
    }

    #[test]
    fn tpgid_survives_spaces_and_parentheses_in_comm() {
        let stat = "42 (my (odd) prog) R 1 42 42 34817 99 0 0";
        assert_eq!(parse_tpgid(stat), Some(99));
    }

    #[test]
    fn tpgid_without_a_terminal_is_minus_one() {
        assert_eq!(parse_tpgid("7 (daemon) S 1 7 7 0 -1 0"), Some(-1));
    }

    #[test]
    fn malformed_stat_has_no_tpgid() {
        assert_eq!(parse_tpgid(""), None);
        assert_eq!(parse_tpgid("1234 zsh S 1000 1234 1234 34816 5678"), None);
        assert_eq!(parse_tpgid("1234 (zsh) S 1000"), None);
        assert_eq!(parse_tpgid("1234 (zsh) S 1000 1234 1234 34816 abc"), None);
    }

    #[test]
    fn the_effective_uid_is_the_second_of_the_uid_line() {
        let status = "Name:\tsudo\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\n";
        assert_eq!(parse_effective_uid(status), Some(0));
        assert_eq!(parse_effective_uid("Name:\tsh\n"), None);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn own_process_has_a_user() {
        assert_eq!(process_user(std::process::id()), current_user());
        assert!(current_user().is_some());
    }

    #[test]
    fn shell_in_the_foreground_has_no_program() {
        assert_eq!(foreground_group(1234, 1234), None);
    }

    #[test]
    fn other_group_in_the_foreground_is_a_program() {
        assert_eq!(foreground_group(1234, 5678), Some(5678));
    }

    #[test]
    fn missing_terminal_group_is_no_program() {
        assert_eq!(foreground_group(1234, -1), None);
        assert_eq!(foreground_group(1234, 0), None);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn own_process_has_a_current_dir() {
        let pid = std::process::id();
        assert_eq!(current_dir(pid), std::env::current_dir().ok());
    }

    #[test]
    fn missing_process_has_nothing() {
        // Above the kernel's maximum pid (4194304), so never a live process.
        let pid = 4_194_305 + 1000;
        assert_eq!(current_dir(pid), None);
        assert_eq!(foreground_program(pid), None);
        assert_eq!(program_name(pid), None);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn own_process_has_a_program_name() {
        let name = program_name(std::process::id()).expect("own comm is readable");
        assert!(!name.is_empty());
        assert!(!name.ends_with('\n'));
    }
}
