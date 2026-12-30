use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[test]
fn a_second_lock_waits_for_the_first_one() {
    let dir = std::env::temp_dir().join(format!("graphene-file-lock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lock");
    let held = lock(&path).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    let (sender, receiver) = mpsc::channel();
    let other = path.clone();
    let waiter = thread::spawn(move || {
        let _held = lock(&other).unwrap();
        sender.send(()).unwrap();
    });
    assert!(receiver.recv_timeout(Duration::from_millis(100)).is_err());
    drop(held);
    receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    waiter.join().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
