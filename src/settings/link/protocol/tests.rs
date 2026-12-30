#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn colors_keep_the_whole_palette() {
    let mut palette = Palette::blank();
    palette.indexed[255].r = 7;
    palette.ui.hint_checked_background.b = 9;
    let message = ToTerminal::Colors {
        palette: Box::new(palette),
    };

    let sent = line(&message);

    assert!(sent.ends_with('\n') && sent.lines().count() == 1);
    assert_eq!(serde_json::from_str::<ToTerminal>(&sent).unwrap(), message);
}

#[test]
fn unknown_messages_and_fields_are_ignored() {
    let (mut sender, receiver) = UnixStream::pair().unwrap();
    sender
        .write_all(
            b"{\"type\":\"from_the_future\"}\nnot json\n\
              {\"type\":\"state\",\"visible\":true,\"tabs\":3}\n\
              {\"type\":\"state\"}\n",
        )
        .unwrap();
    drop(sender);
    let mut received = Vec::new();

    read(receiver, |message: ToSettings| {
        received.push(message);
        true
    })
    .unwrap();

    let visible = TerminalState {
        visible: true,
        focused_at: 0,
    };
    assert_eq!(
        received,
        [
            ToSettings::State(visible),
            ToSettings::State(TerminalState::default())
        ]
    );
}

#[test]
fn a_socket_name_gives_its_process() {
    let dir = windows_dir(Path::new("/run/graphene"));
    let socket = socket_path(&dir, 42);

    assert_eq!(socket, Path::new("/run/graphene/windows/term-42.sock"));
    assert_eq!(socket_pid("term-42.sock"), Some(42));
    assert_eq!(socket_pid("term-42.lock"), None);
    assert_eq!(socket_pid("settings.sock"), None);
}
