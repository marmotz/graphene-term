#![allow(clippy::unwrap_used)]

use super::*;
use crate::settings::link::GUIDE_SECTIONS;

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
        ..TerminalState::default()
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

#[test]
fn the_requests_to_a_terminal_come_back_as_sent() {
    let messages = [
        ToTerminal::PreviewTriggers {
            query: TriggerQuery {
                pattern: "err".to_owned(),
                regex: true,
                case_sensitive: false,
            },
        },
        ToTerminal::SaveLayout {
            name: "work".to_owned(),
        },
        ToTerminal::OpenHelp(HelpMessage {
            changelog: true,
            ..HelpMessage::default()
        }),
        ToTerminal::SettingsFocus { focused: true },
    ];

    for message in messages {
        let sent = line(&message);
        assert_eq!(serde_json::from_str::<ToTerminal>(&sent).unwrap(), message);
    }
}

#[test]
fn a_help_request_keeps_its_setting_and_section() {
    for field in SettingsField::ALL {
        let request = HelpRequest {
            setting: Some(field),
            ..HelpRequest::default()
        };
        assert_eq!(HelpMessage::from(&request).request(), request);
    }
    for section in GUIDE_SECTIONS {
        let request = HelpRequest {
            section: Some(section),
            changelog: true,
            ..HelpRequest::default()
        };
        assert_eq!(HelpMessage::from(&request).request(), request);
    }
}

#[test]
fn an_unknown_setting_or_section_is_left_out() {
    let message = HelpMessage {
        setting: Some("FromTheFuture".to_owned()),
        changelog: false,
        section: Some(("triggers.md".to_owned(), "nowhere".to_owned())),
    };

    assert_eq!(message.request(), HelpRequest::default());
}
