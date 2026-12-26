use super::*;
use std::fs;
use std::sync::mpsc::{self, Receiver};

/// A fresh folder for one test.
fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("graphene-installed-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

#[test]
fn executable_is_the_appimage_it_is_mounted_from() {
    let dir = temp_dir("appimage");
    let appimage = dir.join("Graphene.AppImage");
    fs::write(&appimage, "").unwrap();
    let mount = dir.join("mount");
    let current = mount.join("usr/bin/graphene");
    let found = |appimage: &Path, appdir: Option<&Path>| {
        executable_from(
            Some(appimage.into()),
            appdir.map(Into::into),
            Ok(current.clone()),
        )
        .unwrap()
    };
    assert_eq!(found(&appimage, Some(&mount)), appimage);
    assert_eq!(found(&dir.join("missing"), Some(&mount)), current);
    // Variables inherited from the AppImage of another program.
    assert_eq!(found(&appimage, Some(&dir.join("other"))), current);
    assert_eq!(found(&appimage, Some(Path::new(""))), current);
    assert_eq!(found(&appimage, None), current);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn executable_falls_back_to_the_current_exe() {
    let current = PathBuf::from("/usr/bin/graphene");
    assert_eq!(
        executable_from(None, None, Ok(current.clone())).unwrap(),
        current
    );
    assert!(executable_from(None, None, Err(io::ErrorKind::NotFound.into())).is_err());
}

#[test]
fn the_executable_is_remembered() {
    let path = executable().unwrap();
    assert_eq!(path, std::env::current_exe().unwrap());
    assert!(std::ptr::eq(path, executable().unwrap()));
}

const WAIT: Duration = Duration::from_secs(10);

/// A monitor of `path` in a process of version 0.5.1, with the versions it notifies.
/// The thread reads the version written in the file, then sends on the last channel
/// that it did.
fn monitor(path: &Path, now: Instant) -> (Monitor, Receiver<Option<Version>>, Receiver<bool>) {
    let (notified, notices) = mpsc::channel();
    let (read, reads) = mpsc::channel();
    let monitor = Monitor::watching(
        path.to_owned(),
        Some(Identity::of(path).unwrap()),
        Version::new(0, 5, 1),
        now,
        Arc::new(move |path| {
            let version = parse_version(&fs::read(path)?)
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData));
            read.send(version.is_ok()).unwrap();
            version
        }),
        Arc::new(move |version| notified.send(version).unwrap()),
    );
    (monitor, notices, reads)
}

/// Replaces `path` by a new file, as a package manager does.
fn install(path: &Path, output: &str) {
    let new = path.with_extension("new");
    fs::write(&new, output).unwrap();
    fs::rename(new, path).unwrap();
}

fn wait_until_read(monitor: &Monitor) {
    let start = Instant::now();
    while lock(&monitor.seen).reading {
        assert!(start.elapsed() < WAIT);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn an_unchanged_file_is_not_read() {
    let dir = temp_dir("unchanged");
    let path = dir.join("graphene");
    fs::write(&path, "graphene 0.6.0\n").unwrap();
    let now = Instant::now();
    let (mut monitor, _notices, reads) = monitor(&path, now);
    monitor.check(now);
    assert!(!lock(&monitor.seen).reading);
    assert!(reads.try_recv().is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_newer_file_is_notified_once() {
    let dir = temp_dir("newer");
    let path = dir.join("graphene");
    fs::write(&path, "graphene 0.5.1\n").unwrap();
    let now = Instant::now();
    let (mut monitor, notices, reads) = monitor(&path, now);
    install(&path, "graphene 0.6.0\n");
    monitor.check(now);
    assert_eq!(
        notices.recv_timeout(WAIT).unwrap(),
        Some(Version::new(0, 6, 0))
    );
    assert!(reads.recv_timeout(WAIT).unwrap());
    monitor.check(now);
    assert!(!lock(&monitor.seen).reading);
    assert!(reads.try_recv().is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_older_or_equal_file_is_not_newer() {
    let dir = temp_dir("older");
    let path = dir.join("graphene");
    fs::write(&path, "graphene 0.5.1\n").unwrap();
    let now = Instant::now();
    let (mut monitor, notices, _reads) = monitor(&path, now);
    for output in ["graphene 0.5.0\n", "graphene 0.5.1\n"] {
        install(&path, output);
        monitor.check(now);
        assert_eq!(notices.recv_timeout(WAIT).unwrap(), None);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_newer_version_is_known_at_once() {
    let dir = temp_dir("now");
    let path = dir.join("graphene");
    fs::write(&path, "graphene 0.5.1\n").unwrap();
    let now = Instant::now();
    let (mut monitor, _notices, _reads) = monitor(&path, now);
    assert!(!monitor.newer_within(now, WAIT));
    install(&path, "graphene 0.6.0\n");
    assert!(monitor.newer_within(now, WAIT));
    // Known already: there is nothing to wait for.
    assert!(monitor.newer_within(now, Duration::ZERO));
    // Put back to the version of the process.
    install(&path, "graphene 0.5.1\n");
    assert!(!monitor.newer_within(now, WAIT));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_version_slow_to_read_is_not_waited_for() {
    let dir = temp_dir("slow");
    let path = dir.join("graphene");
    fs::write(&path, "old").unwrap();
    let now = Instant::now();
    let (release, released) = mpsc::channel::<()>();
    let released = Mutex::new(released);
    let mut monitor = Monitor::watching(
        path.clone(),
        Some(Identity::of(&path).unwrap()),
        Version::new(0, 5, 1),
        now,
        Arc::new(move |_| {
            let _ = released.lock().unwrap().recv();
            Ok(Version::new(0, 6, 0))
        }),
        Arc::new(|_| {}),
    );
    install(&path, "new");
    assert!(!monitor.newer_within(now, Duration::from_millis(10)));
    release.send(()).unwrap();
    assert!(monitor.newer_within(now, WAIT));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_unreadable_version_is_read_again() {
    let dir = temp_dir("unreadable");
    let path = dir.join("graphene");
    fs::write(&path, "graphene 0.5.1\n").unwrap();
    let now = Instant::now();
    let (mut monitor, notices, reads) = monitor(&path, now);
    install(&path, "graph");
    for _ in 0..2 {
        monitor.check(now);
        assert!(!reads.recv_timeout(WAIT).unwrap());
        wait_until_read(&monitor);
    }
    assert!(notices.try_recv().is_err());
    fs::remove_file(&path).unwrap();
    monitor.check(now);
    assert!(!lock(&monitor.seen).reading);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_file_is_checked_at_each_interval() {
    let dir = temp_dir("interval");
    let path = dir.join("graphene");
    fs::write(&path, "graphene 0.5.1\n").unwrap();
    let now = Instant::now();
    let (mut monitor, notices, _reads) = monitor(&path, now);
    install(&path, "graphene 0.6.0\n");
    let due = now + CHECK_INTERVAL;
    assert_eq!(monitor.tick(due - Duration::from_millis(1)), due);
    assert!(!lock(&monitor.seen).reading);
    assert_eq!(monitor.tick(due), due + CHECK_INTERVAL);
    assert!(notices.recv_timeout(WAIT).unwrap().is_some());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn parse_version_reads_the_output_of_the_version_option() {
    let current = format!("graphene {}\n", crate::VERSION);
    assert_eq!(
        parse_version(current.as_bytes()),
        Some(crate::update::current_version())
    );
    for output in ["", "graphene", "graphene x\n", "other 1.0.0\n", "1.0.0\n"] {
        assert_eq!(parse_version(output.as_bytes()), None, "{output}");
    }
    assert_eq!(parse_version(b"graphene \xff"), None);
}

#[test]
fn read_version_fails_without_a_version() {
    for program in ["/nonexistent/graphene", "false", "true"] {
        assert!(read_version(Path::new(program)).is_err(), "{program}");
    }
}
