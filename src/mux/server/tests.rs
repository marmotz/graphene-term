use super::*;

#[test]
fn exit_codes_come_from_normal_exits_only() {
    // `waitpid` statuses: exit code in the second byte, signal in the low bits.
    assert_eq!(exit_code(3 << 8), Some(3));
    assert_eq!(exit_code(0), Some(0));
    assert_eq!(exit_code(libc::SIGHUP), None);
}

#[test]
fn the_socket_and_the_lock_live_in_the_runtime_folder() {
    let dir = Path::new("/run/user/1000/graphene");
    assert_eq!(socket_path(dir), dir.join("mux.sock"));
    assert_eq!(lock_path(dir), dir.join("mux.lock"));
}

/// A client and the window at the other end of its socket.
fn client_and_window() -> (Client, UnixStream) {
    let (stream, window) = UnixStream::pair().unwrap();
    stream.set_nonblocking(true).unwrap();
    (Client::new(stream), window)
}

/// An input message whose frame takes about 1 KiB.
fn input(byte: u8) -> ClientMessage {
    ClientMessage::Input {
        pane: ServerPaneId(1),
        bytes: vec![byte; 1024],
    }
}

fn output() -> ServerMessage {
    ServerMessage::Output {
        pane: ServerPaneId(1),
        bytes: b"output".to_vec(),
    }
}

/// Checks that `client`, whose window left after it sent `sent`, gives up on its
/// output but still reads every message before it closes.
fn assert_reads_all_then_closes(mut client: Client, sent: &[ClientMessage]) {
    // The write may be accepted for a while: macOS refuses it only once the socket is
    // closed, not shut down, and a process that another test starts holds a copy of
    // the socket until its `exec`.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !client.output_closed && !client.closed {
        assert!(Instant::now() < deadline, "the output is still accepted");
        client.send(&output());
        client.flush();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!client.closed, "closed before the last messages were read");
    assert!(client.out.is_empty());

    client.send(&output());
    assert!(
        client.out.is_empty(),
        "output queued for a window that left"
    );

    let mut received = Vec::new();
    let mut buf = [0u8; 512];
    while !client.closed {
        let pending = client.decoder.pending();
        client.read(&mut buf);
        assert!(
            client.closed || client.decoder.pending() > pending,
            "nothing read, and the client is still open"
        );
        while let Some(frame) = client.decoder.next_frame().unwrap() {
            received.push(ClientMessage::from_frame(&frame).unwrap());
        }
    }
    assert_eq!(received, sent);
}

/// Flushes `client` while its window reads, until nothing is queued.
fn drain(client: &mut Client, window: &mut UnixStream) {
    window.set_nonblocking(true).unwrap();
    let mut buf = vec![0u8; 64 * 1024];
    let deadline = Instant::now() + Duration::from_secs(10);
    while !client.out.is_empty() {
        assert!(Instant::now() < deadline, "the queue is not drained");
        client.flush();
        while window.read(&mut buf).is_ok_and(|read| read > 0) {}
    }
}

fn large_output() -> ServerMessage {
    ServerMessage::Output {
        pane: ServerPaneId(1),
        bytes: vec![b'x'; 4 * CLIENT_QUEUE_KEPT],
    }
}

#[test]
fn a_large_queue_is_released_once_drained() {
    let (mut client, mut window) = client_and_window();
    client.send(&large_output());
    client.flush();
    assert!(!client.out.is_empty(), "the socket took it all at once");
    assert!(
        client.out.capacity() > CLIENT_QUEUE_KEPT,
        "released too early"
    );

    drain(&mut client, &mut window);
    assert_eq!(client.out.capacity(), 0);
}

#[test]
fn a_small_queue_is_kept_once_drained() {
    let (mut client, mut window) = client_and_window();
    client.send(&output());
    let capacity = client.out.capacity();

    drain(&mut client, &mut window);
    assert!(capacity > 0);
    assert_eq!(client.out.capacity(), capacity);
}

#[test]
fn a_turn_reads_no_more_than_its_buffer_from_a_window() {
    let (mut client, mut window) = client_and_window();
    window.write_all(&[0; 4096]).unwrap();

    let mut buf = [0u8; 1024];
    client.read(&mut buf);
    assert_eq!(client.decoder.pending(), 1024);
    client.read(&mut buf);
    assert_eq!(client.decoder.pending(), 2048);
    assert!(!client.closed);
}

#[test]
fn a_window_with_nothing_to_read_stays_open() {
    let (mut client, _window) = client_and_window();
    client.read(&mut [0u8; 1024]);
    assert_eq!(client.decoder.pending(), 0);
    assert!(!client.closed);
}

#[test]
fn the_last_messages_of_a_window_that_left_are_read() {
    let (client, mut window) = client_and_window();
    let sent = [input(b'a'), input(b'b'), ClientMessage::CloseWindow];
    for message in &sent {
        window.write_all(&message.to_frame().to_bytes()).unwrap();
    }
    // As `Connection` does.
    window.shutdown(std::net::Shutdown::Both).unwrap();
    drop(window);
    assert_reads_all_then_closes(client, &sent);
}

/// Linux reports a reset, not a broken pipe, when the window left output unread.
#[cfg(target_os = "linux")]
#[test]
fn the_last_messages_of_a_window_that_left_output_unread_are_read() {
    let (mut client, mut window) = client_and_window();
    client.send(&output());
    client.flush();
    let sent = [input(b'a'), input(b'b'), ClientMessage::CloseWindow];
    for message in &sent {
        window.write_all(&message.to_frame().to_bytes()).unwrap();
    }
    drop(window);
    // A process that another test starts holds a copy of the socket until its `exec`.
    let mut hang_up = libc::pollfd {
        fd: client.stream.as_raw_fd(),
        events: 0,
        revents: 0,
    };
    // SAFETY: `hang_up` is one valid entry.
    assert_eq!(unsafe { libc::poll(&mut hang_up, 1, 10_000) }, 1);
    assert_reads_all_then_closes(client, &sent);
}
