use super::*;
use crate::renderer::graphics::kitty::command::parse;

#[test]
fn direct_data_is_base64_with_or_without_padding() {
    assert_eq!(load(&command("t=d"), b"AQI=").unwrap(), [1, 2]);
    assert_eq!(load(&command("t=d"), b"AQI").unwrap(), [1, 2]);
    assert_eq!(load(&command("t=d"), b"*").unwrap_err().code, "EINVAL");
    assert_eq!(load(&command("t=x"), b"AQI=").unwrap_err().code, "EINVAL");
}

/// A unique path in the temporary directory, with the protocol marker.
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "graphene-{}-{TEMP_MARKER}-{name}",
        std::process::id()
    ))
}

fn encoded(path: &Path) -> Vec<u8> {
    BASE64
        .encode(path.to_str().unwrap().as_bytes())
        .into_bytes()
}

#[test]
fn file_medium_reads_a_range_and_keeps_the_file() {
    let path = temp_path("file");
    std::fs::write(&path, b"0123456789").unwrap();
    assert_eq!(
        load(&command("t=f"), &encoded(&path)).unwrap(),
        b"0123456789"
    );
    assert_eq!(
        load(&command("t=f,O=2,S=3"), &encoded(&path)).unwrap(),
        b"234"
    );
    assert!(path.exists());
    std::fs::remove_file(&path).unwrap();

    let err = load(&command("t=f"), &encoded(&path)).unwrap_err();
    assert_eq!(err.code, "EBADF");
    let err = load(&command("t=f"), &encoded(Path::new("/proc/self/status"))).unwrap_err();
    assert_eq!(err.code, "EBADF");
    let err = load(&command("t=f"), &encoded(&std::env::temp_dir())).unwrap_err();
    assert_eq!(err.code, "EBADF");
}

#[test]
fn file_medium_refuses_a_fifo_without_blocking() {
    let path = temp_path("fifo");
    let c_path = CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: valid NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
    let err = load(&command("t=f"), &encoded(&path)).unwrap_err();
    assert_eq!(err.code, "EBADF");
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn a_fifo_sent_as_a_temporary_file_is_refused_and_kept() {
    let path = temp_path("temp-fifo");
    let c_path = CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: valid NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
    let err = load(&command("t=t"), &encoded(&path)).unwrap_err();
    assert_eq!(err, Error::unreadable());
    assert!(path.exists());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn a_symbolic_link_is_followed_to_a_file_but_not_to_a_forbidden_directory() {
    let dir = temp_path("links");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("file"), b"data").unwrap();
    std::os::unix::fs::symlink(dir.join("file"), dir.join("link")).unwrap();
    std::os::unix::fs::symlink("/dev/null", dir.join("device")).unwrap();
    let link = load(&command("t=f"), &encoded(&dir.join("link")));
    let device = load(&command("t=f"), &encoded(&dir.join("device")));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(link.unwrap(), b"data");
    assert_eq!(device.unwrap_err(), Error::unreadable());
}

/// What a path changed after it was checked leads to.
#[test]
fn opening_a_resolved_path_follows_no_symbolic_link() {
    let dir = temp_path("swap");
    std::fs::create_dir_all(dir.join("real")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("real/file"), b"data").unwrap();
    std::os::unix::fs::symlink(dir.join("real"), dir.join("parent")).unwrap();
    std::os::unix::fs::symlink(dir.join("real/file"), dir.join("last")).unwrap();
    let opened = open_resolved(&dir.join("real/file")).is_ok();
    let parent = open_resolved(&dir.join("parent/file")).is_ok();
    let last = open_resolved(&dir.join("last")).is_ok();
    let directory = open_resolved(&dir).is_ok();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(opened);
    assert!(!parent);
    assert!(!last);
    assert!(!directory);
    assert!(open_resolved(Path::new("/")).is_err());
}

#[test]
fn the_file_deleted_is_the_one_opened_when_its_directory_is_replaced() {
    let dir = temp_path("replaced");
    std::fs::create_dir_all(dir.join("opened")).unwrap();
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("opened/file"), b"data").unwrap();
    std::fs::write(dir.join("other/file"), b"keep").unwrap();
    let resolved = open_resolved(&dir.join("opened/file")).unwrap();
    std::fs::rename(dir.join("opened"), dir.join("moved")).unwrap();
    std::os::unix::fs::symlink(dir.join("other"), dir.join("opened")).unwrap();
    resolved.remove().unwrap();
    let (moved, other) = (
        dir.join("moved/file").exists(),
        dir.join("other/file").exists(),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!moved);
    assert!(other);
}

#[test]
fn a_file_is_read_through_a_directory_that_cannot_be_listed() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = temp_path("unlisted");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("file"), b"data").unwrap();
    let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode));
    mode(0o311).unwrap();
    let read = load(&command("t=f"), &encoded(&dir.join("file")));
    mode(0o755).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(read.unwrap(), b"data");
}

#[test]
fn temporary_file_medium_deletes_the_file_after_reading() {
    let path = temp_path("temp");
    std::fs::write(&path, b"data").unwrap();
    assert_eq!(load(&command("t=t"), &encoded(&path)).unwrap(), b"data");
    assert!(!path.exists());

    // Without the protocol marker, the file is neither read nor deleted.
    let plain = std::env::temp_dir().join(format!("graphene-{}-plain", std::process::id()));
    std::fs::write(&plain, b"data").unwrap();
    let err = load(&command("t=t"), &encoded(&plain)).unwrap_err();
    assert_eq!(err.code, "EBADF");
    assert!(plain.exists());
    std::fs::remove_file(&plain).unwrap();
}

#[test]
fn shared_memory_medium_reads_and_unlinks_the_object() {
    let name = format!("/graphene-test-{}", std::process::id());
    let c_name = CString::new(name.clone()).unwrap();
    // SAFETY: valid NUL-terminated shared-memory name.
    let fd = unsafe {
        libc::shm_open(
            c_name.as_ptr(),
            libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
            0o600,
        )
    };
    assert!(fd >= 0, "{}", std::io::Error::last_os_error());
    let bytes = b"shared";
    // POSIX shared memory is created with length zero on macOS; size it before writing.
    // SAFETY: `fd` is a live shared-memory descriptor and the requested size is small.
    let result = unsafe { libc::ftruncate(fd, bytes.len() as libc::off_t) };
    assert_eq!(result, 0, "{}", std::io::Error::last_os_error());
    // SAFETY: `fd` was just opened and the requested range has been allocated.
    let mapping = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            bytes.len(),
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    assert_ne!(
        mapping,
        libc::MAP_FAILED,
        "{}",
        std::io::Error::last_os_error()
    );
    // SAFETY: the mapping is writable for `bytes.len()` bytes and the source is valid.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapping.cast(), bytes.len());
        libc::munmap(mapping, bytes.len());
        libc::close(fd);
    }

    let data = BASE64.encode(name.as_bytes());
    assert_eq!(
        load(&command("t=s,O=1,S=3"), data.as_bytes()).unwrap(),
        b"har"
    );
    // Unlinked: a second read fails.
    let err = load(&command("t=s"), data.as_bytes()).unwrap_err();
    assert_eq!(err.code, "EBADF");
}

fn command(control: &str) -> Command {
    parse(control.as_bytes()).unwrap().0
}
