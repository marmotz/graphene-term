//! Transmission media of the image data: direct, file, temporary file or shared memory.

use std::ffi::{CStr, CString};
use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Component, Path, PathBuf};

use base64::Engine as _;
use log::debug;

use super::command::{Command, Error};
use super::{BASE64, MAX_DATA};

/// Directories a file medium (`t=f`) may not read from.
pub(super) const FORBIDDEN_DIRS: [&str; 3] = ["/proc", "/sys", "/dev"];

/// Part a temporary file medium (`t=t`) must have in its path, as the protocol requires.
pub(super) const TEMP_MARKER: &str = "tty-graphics-protocol";

/// Largest base64 data of an image rewritten in line (see [`inline_payload`]): beyond,
/// the journal of the pane would lose too much of what comes before it.
pub(super) const MAX_INLINE: usize = 16 << 20;

/// `payload` sent in line: its control keys without the medium and the range read
/// (`t`, `S`, `O`), then `t=d` and the base64 data `encoded`.
pub(super) fn inline_payload(payload: &[u8], encoded: &[u8]) -> Vec<u8> {
    let control = payload
        .split(|&byte| byte == b';')
        .next()
        .unwrap_or_default();
    let mut inline = Vec::with_capacity(control.len() + encoded.len() + 4);
    for pair in control.split(|&byte| byte == b',') {
        if pair.is_empty() || matches!(pair, [b't' | b'S' | b'O', b'=', ..]) {
            continue;
        }
        inline.extend_from_slice(pair);
        inline.push(b',');
    }
    inline.extend_from_slice(b"t=d;");
    inline.extend_from_slice(encoded);
    inline
}

/// `bytes` in base64 for [`inline_payload`], `None` when over [`MAX_INLINE`].
pub(super) fn encode_inline(bytes: &[u8]) -> Option<Vec<u8>> {
    if base64::encoded_len(bytes.len(), true).is_none_or(|len| len > MAX_INLINE) {
        debug!(
            "image of {} bytes too large to keep for a replay",
            bytes.len()
        );
        return None;
    }
    Some(BASE64.encode(bytes).into_bytes())
}

/// The bytes of the image a command transmits: its base64 `data` decoded, or the file or
/// shared memory it names read. Why such a source cannot be read is logged, not returned.
pub fn load(command: &Command, data: &[u8]) -> Result<Vec<u8>, Error> {
    let decoded = BASE64
        .decode(data)
        .map_err(|err| Error::invalid(format!("bad base64 data: {err}")))?;
    if command.medium == b'd' {
        return Ok(decoded);
    }
    let name =
        String::from_utf8(decoded).map_err(|_| Error::invalid("the file name is not UTF-8"))?;
    let read = match command.medium {
        b'f' => read_file(Path::new(&name), command),
        b't' => read_temp_file(Path::new(&name), command),
        b's' => read_shared_memory(&name, command),
        other => {
            return Err(Error::invalid(format!(
                "unknown transmission medium: {}",
                other as char
            )));
        }
    };
    read.map_err(|err| hide_reason(&err))
}

/// Logs why the source of an image cannot be used, and gives the error to reply instead,
/// the same for every reason.
pub(super) fn hide_reason(err: &Error) -> Error {
    debug!("kitty graphics source refused: {err}");
    Error::unreadable()
}

/// Why `path` cannot be used, for the log only.
pub(super) fn bad_file(path: &Path, err: impl fmt::Display) -> Error {
    Error::new("EBADF", format!("{path:?}: {err}"))
}

/// Access asked for on the directories leading to a file: going through them, without
/// the right to list them.
#[cfg(target_os = "macos")]
const DIR_ACCESS: libc::c_int = libc::O_SEARCH;
#[cfg(not(target_os = "macos"))]
const DIR_ACCESS: libc::c_int = libc::O_PATH;

/// A regular file opened by [`open_resolved`].
pub(super) struct Resolved {
    file: File,
    /// The directory holding the file, and its name there.
    parent: OwnedFd,
    name: CString,
}

impl Resolved {
    /// Deletes the file from the directory it was opened in, wherever its path leads now.
    fn remove(&self) -> io::Result<()> {
        // SAFETY: the descriptor is open and `name` is a valid NUL-terminated string.
        match unsafe { libc::unlinkat(self.parent.as_raw_fd(), self.name.as_ptr(), 0) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// Opens the regular file at `real`, an absolute path without symbolic links. None is
/// followed on the way: a path changed since it was resolved and checked is refused,
/// never led elsewhere.
pub(super) fn open_resolved(real: &Path) -> io::Result<Resolved> {
    let mut names = Vec::new();
    for component in real.components() {
        match component {
            Component::RootDir => (),
            Component::Normal(name) => names.push(CString::new(name.as_bytes())?),
            _ => return Err(io::Error::other("not a resolved path")),
        }
    }
    let name = names.pop().ok_or_else(not_regular)?;
    let mut parent: OwnedFd = File::options()
        .read(true)
        .custom_flags(DIR_ACCESS | libc::O_DIRECTORY)
        .open("/")?
        .into();
    for dir in &names {
        parent = open_at(&parent, dir, DIR_ACCESS | libc::O_DIRECTORY)?;
    }

    // Checked before opening it, which can have side effects on a special file.
    // SAFETY: `stat` is a plain C struct and `fstatat` initializes it on success.
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: the descriptor is open, `name` is NUL-terminated and `stat` is writable.
    let result = unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            name.as_ptr(),
            &mut stat,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    if stat.st_mode & libc::S_IFMT != libc::S_IFREG {
        return Err(not_regular());
    }
    // Non-blocking and checked again: the name may lead to a FIFO by now.
    let file = File::from(open_at(&parent, &name, libc::O_RDONLY | libc::O_NONBLOCK)?);
    if !file.metadata()?.is_file() {
        return Err(not_regular());
    }
    Ok(Resolved { file, parent, name })
}

fn not_regular() -> io::Error {
    io::Error::other("not a regular file")
}

/// Opens `name` in the directory `dir`, refusing a symbolic link.
fn open_at(dir: &OwnedFd, name: &CStr, flags: libc::c_int) -> io::Result<OwnedFd> {
    // SAFETY: the descriptor is open and `name` is a valid NUL-terminated string.
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` was just opened and is owned by nothing else.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub(super) fn read_file(path: &Path, command: &Command) -> Result<Vec<u8>, Error> {
    let real = path.canonicalize().map_err(|err| bad_file(path, err))?;
    if FORBIDDEN_DIRS.iter().any(|dir| real.starts_with(dir)) {
        return Err(bad_file(path, "reading from this directory is not allowed"));
    }
    let resolved = open_resolved(&real).map_err(|err| bad_file(path, err))?;
    read_from(resolved.file, command)
}

/// Reads a temporary file and deletes it, as the protocol requires. Only files under a
/// temporary directory, with [`TEMP_MARKER`] in their path, are read or deleted.
pub(super) fn read_temp_file(path: &Path, command: &Command) -> Result<Vec<u8>, Error> {
    let real = path.canonicalize().map_err(|err| bad_file(path, err))?;
    let in_temp = temp_dirs().iter().any(|dir| real.starts_with(dir));
    if !in_temp || !real.to_string_lossy().contains(TEMP_MARKER) {
        return Err(bad_file(
            path,
            "not a temporary file of the graphics protocol",
        ));
    }
    let resolved = open_resolved(&real).map_err(|err| bad_file(path, err))?;
    if let Err(err) = resolved.remove() {
        debug!("cannot delete {real:?}: {err}");
    }
    read_from(resolved.file, command)
}

pub(super) fn temp_dirs() -> Vec<PathBuf> {
    [
        std::env::temp_dir(),
        PathBuf::from("/tmp"),
        PathBuf::from("/dev/shm"),
    ]
    .into_iter()
    // A missing folder holds no file: nothing to allow there.
    .filter_map(|dir| dir.canonicalize().ok())
    .collect()
}

/// Reads a POSIX shared memory object and unlinks it, as the protocol requires.
pub(super) fn read_shared_memory(name: &str, command: &Command) -> Result<Vec<u8>, Error> {
    let bad = |err: &dyn fmt::Display| Error::new("EBADF", format!("{name:?}: {err}"));
    let c_name = CString::new(name).map_err(|err| bad(&err))?;
    // SAFETY: `c_name` is a valid NUL-terminated string.
    let fd = unsafe { libc::shm_open(c_name.as_ptr(), libc::O_RDONLY, 0) };
    if fd < 0 {
        return Err(bad(&std::io::Error::last_os_error()));
    }
    #[cfg(target_os = "macos")]
    let bytes = read_shared_memory_mapping(fd, command);
    #[cfg(not(target_os = "macos"))]
    let bytes = {
        // SAFETY: `fd` was just opened and is owned by nothing else.
        let file = unsafe { File::from_raw_fd(fd) };
        read_from(file, command)
    };
    #[cfg(target_os = "macos")]
    // SAFETY: the mapping helper borrows `fd` and releases its mapping before returning.
    unsafe {
        libc::close(fd);
    }
    // SAFETY: `c_name` is a valid NUL-terminated string.
    unsafe { libc::shm_unlink(c_name.as_ptr()) };
    bytes
}

/// macOS shared-memory descriptors support mapping but not ordinary `read` calls.
#[cfg(target_os = "macos")]
pub(super) fn read_shared_memory_mapping(
    fd: libc::c_int,
    command: &Command,
) -> Result<Vec<u8>, Error> {
    let bad = |err: &dyn fmt::Display| Error::new("EBADF", format!("shared memory: {err}"));
    // SAFETY: `stat` is a plain C struct and `fstat` initializes it on success.
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: the descriptor is open and `stat` is writable.
    if unsafe { libc::fstat(fd, &mut stat) } != 0 {
        return Err(bad(&std::io::Error::last_os_error()));
    }
    let length = usize::try_from(stat.st_size).map_err(|err| bad(&err))?;
    let offset = usize::try_from(command.offset).map_err(|err| bad(&err))?;
    if offset >= length {
        return Ok(Vec::new());
    }
    let limit = match command.size {
        0 => MAX_DATA + 1,
        size => usize::try_from(size).map_err(|err| bad(&err))?,
    };
    let count = (length - offset).min(limit);
    if count > MAX_DATA {
        return Err(Error::too_big());
    }
    if count == 0 {
        return Ok(Vec::new());
    }

    // mmap requires a page-aligned offset; only map the requested range and its prefix.
    // SAFETY: `sysconf` has no memory preconditions.
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page_size <= 0 {
        return Err(bad(&std::io::Error::last_os_error()));
    }
    let page_size = page_size as usize;
    let map_offset = offset / page_size * page_size;
    let prefix = offset - map_offset;
    let map_length = prefix.checked_add(count).ok_or_else(Error::too_big)?;
    // SAFETY: the descriptor is open, the offset is page-aligned, and `map_length`
    // stays within the shared-memory object as checked above.
    let mapping = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            map_length,
            libc::PROT_READ,
            libc::MAP_SHARED,
            fd,
            map_offset as libc::off_t,
        )
    };
    if mapping == libc::MAP_FAILED {
        return Err(bad(&std::io::Error::last_os_error()));
    }
    // SAFETY: the mapping covers `prefix + count` readable bytes.
    let bytes =
        unsafe { std::slice::from_raw_parts(mapping.cast::<u8>().add(prefix), count) }.to_vec();
    // SAFETY: `mapping` was returned by mmap with this exact length.
    unsafe {
        libc::munmap(mapping, map_length);
    }
    Ok(bytes)
}

/// Reads `command.size` bytes (all when 0) from `command.offset` on.
pub(super) fn read_from(mut file: File, command: &Command) -> Result<Vec<u8>, Error> {
    let fail = |err: std::io::Error| Error::new("EBADF", err.to_string());
    if command.offset > 0 {
        file.seek(SeekFrom::Start(u64::from(command.offset)))
            .map_err(fail)?;
    }
    let limit = match command.size {
        0 => MAX_DATA as u64 + 1,
        size => u64::from(size),
    };
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes).map_err(fail)?;
    if bytes.len() > MAX_DATA {
        return Err(Error::too_big());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
