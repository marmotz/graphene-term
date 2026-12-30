#![allow(clippy::unwrap_used)]

use std::sync::mpsc;

use super::*;

/// A short folder of its own: the path of a socket is limited.
fn runtime_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gs-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn section(name: &str) -> OpenRequest {
    OpenRequest {
        section: Some(name.to_owned()),
        ..OpenRequest::default()
    }
}

#[test]
fn a_second_process_hands_its_request_to_the_first() {
    let dir = runtime_dir("second");
    let lock = claim(&dir, &section("font"), STARTUP_WAIT).unwrap();
    assert!(lock.is_some());
    let (sender, received) = mpsc::channel();
    serve(bind(&dir).unwrap(), move |request| {
        sender.send(request).is_ok()
    })
    .unwrap();

    let second = claim(&dir, &section("theme"), STARTUP_WAIT).unwrap();

    assert!(second.is_none());
    assert_eq!(
        received.recv_timeout(STARTUP_WAIT).unwrap(),
        section("theme")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_process_takes_over_from_one_which_ends() {
    let dir = runtime_dir("ends");
    let lock = claim(&dir, &OpenRequest::default(), STARTUP_WAIT).unwrap();
    drop(bind(&dir).unwrap());
    close(&dir);
    assert!(!socket_path(&dir).exists());
    let holder = std::thread::spawn(move || {
        std::thread::sleep(POLL_INTERVAL * 3);
        drop(lock);
    });

    let next = claim(&dir, &OpenRequest::default(), STARTUP_WAIT).unwrap();

    assert!(next.is_some());
    holder.join().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_holder_which_never_listens_is_an_error() {
    let dir = runtime_dir("mute");
    let lock = claim(&dir, &OpenRequest::default(), STARTUP_WAIT).unwrap();

    let second = claim(&dir, &OpenRequest::default(), POLL_INTERVAL);

    assert!(second.is_err());
    drop(lock);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_socket_left_by_a_dead_process_is_replaced() {
    let dir = runtime_dir("stale");
    drop(bind(&dir).unwrap());

    assert!(bind(&dir).is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}
