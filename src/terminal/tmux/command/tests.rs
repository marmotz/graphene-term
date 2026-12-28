use super::*;

#[test]
fn reads_the_versions() {
    let version = |major, minor| Some(Version { major, minor });
    assert_eq!(Version::parse("3.2"), version(3, 2));
    assert_eq!(Version::parse("3.2a\n"), version(3, 2));
    assert_eq!(Version::parse("3.10-rc3"), version(3, 10));
    assert_eq!(Version::parse("next-3.4"), version(3, 4));
    for unreadable in ["", "3", "3.", "master", "openbsd-7.5", ".2"] {
        assert_eq!(Version::parse(unreadable), None, "{unreadable}");
    }
}

#[test]
fn compares_with_the_oldest_supported_version() {
    let supported = |v| Version::parse(v).is_some_and(|v| v >= MIN_VERSION);
    assert!(supported("3.2") && supported("3.10") && supported("4.0"));
    assert!(!supported("3.1c") && !supported("2.9a"));
}

#[test]
fn quotes_an_argument() {
    assert_eq!(quote(""), "''");
    assert_eq!(quote(r#"~ $HOME; #{x} \ "é""#), r#"'~ $HOME; #{x} \ "é"'"#);
    assert_eq!(quote("it's"), r"'it'\''s'");
    assert_eq!(quote("a\r\nb\x1b"), "'a  b '");
}

#[test]
fn sends_keys_in_hexadecimal() {
    assert_eq!(
        send_keys(3, b"\x1b[A\xff"),
        ["send-keys -t %3 -H 1b 5b 41 ff"]
    );
    assert!(send_keys(3, b"").is_empty());
}

#[test]
fn cuts_long_keys_in_several_commands() {
    let bytes: Vec<u8> = (0..=255).cycle().take(1000).collect();
    for pane in [0, u32::MAX] {
        let commands = send_keys(pane, &bytes);
        let start = format!("send-keys -t %{pane} -H ");
        assert!(commands.len() > 1);
        assert!(commands.iter().all(|command| command.len() < MAX_SEND_KEYS));
        let sent: Vec<u8> = commands
            .iter()
            .flat_map(|command| command.strip_prefix(&start).unwrap().split(' '))
            .map(|byte| u8::from_str_radix(byte, 16).unwrap())
            .collect();
        assert_eq!(sent, bytes);
    }
}

#[test]
fn builds_the_client_commands() {
    assert_eq!(client_size(80, 24), "refresh-client -C 80x24");
    assert_eq!(client_size(0, 20_000), "refresh-client -C 1x10000");
    assert_eq!(pause_after(10), "refresh-client -f pause-after=10");
    assert_eq!(select_pane(4), "select-pane -t %4");
    assert_eq!(continue_pane(4), "refresh-client -A '%4:continue'");
    assert_eq!(version("m"), "display-message -p 'm #{version}'");
    assert_eq!(
        subscribe_panes("path", "#{pane_current_path}"),
        "refresh-client -B 'path:%*:#{pane_current_path}'"
    );
}

#[test]
fn builds_the_commands_that_change_the_windows() {
    let print = "-P -F '#{window_id}'";
    assert_eq!(new_window(None), format!("new-window {print}"));
    assert_eq!(
        new_window(Some("/srv/my app")),
        format!("new-window {print} -c '/srv/my app'")
    );
    assert_eq!(
        split_window(3, Axis::Horizontal, None),
        "split-window -h -t %3"
    );
    assert_eq!(
        split_window(3, Axis::Vertical, Some("/tmp")),
        "split-window -v -t %3 -c '/tmp'"
    );
    assert_eq!(kill_pane(3), "kill-pane -t %3");
    assert_eq!(kill_window(2), "kill-window -t @2");
    assert_eq!(
        resize_pane(3, Axis::Horizontal, 40),
        "resize-pane -x 40 -t %3"
    );
    assert_eq!(resize_pane(3, Axis::Vertical, 9), "resize-pane -y 9 -t %3");
    assert_eq!(zoom_pane(3), "resize-pane -Z -t %3");
    assert_eq!(spread_panes(3), "select-layout -E -t %3");
    assert_eq!(swap_panes(3, 4), "swap-pane -d -s %3 -t %4");
    assert_eq!(break_pane(3), format!("break-pane {print} -s %3"));
    for (side, options) in [
        (Direction::Left, "-h -b"),
        (Direction::Right, "-h"),
        (Direction::Up, "-v -b"),
        (Direction::Down, "-v"),
    ] {
        assert_eq!(
            join_pane(3, 4, side),
            format!("join-pane {options} -s %3 -t %4")
        );
    }
    assert_eq!(window_id("@12\n"), Some(12));
    assert_eq!((window_id("12"), window_id("")), (None, None));
}

#[test]
fn a_name_is_never_read_as_a_format_an_option_or_a_command() {
    let name = |name| rename_window(1, name);
    assert_eq!(name(" my work "), "rename-window -t @1 -- 'my work'");
    assert_eq!(
        name("#(touch /tmp/x) #{host} #H ##(id)"),
        "rename-window -t @1 -- '##(touch /tmp/x) ##{host} ##H ####(id)'"
    );
    assert_eq!(
        name("a'; kill-server; 'b"),
        r"rename-window -t @1 -- 'a'\''; kill-server; '\''b'"
    );
    assert_eq!(
        name("a\nkill-server\r\x1b\u{85}b"),
        "rename-window -t @1 -- 'a kill-server   b'"
    );
    assert_eq!(name("-t @2"), "rename-window -t @1 -- '-t @2'");
    assert_eq!(
        name("$HOME \\ \"~"),
        "rename-window -t @1 -- '$HOME \\ \"~'"
    );
    // Back to the automatic name.
    for empty in ["", "  ", "\n"] {
        assert_eq!(name(empty), "set-option -w -u -t @1 automatic-rename");
    }
}

#[test]
fn a_directory_is_never_read_as_a_format_or_a_command() {
    let split = |dir| split_window(1, Axis::Vertical, Some(dir));
    assert_eq!(
        split("/a#(id)/it's"),
        r"split-window -v -t %1 -c '/a##(id)/it'\''s'"
    );
    // tmux could not be told these ones exactly.
    for dir in ["", "relative", "/a\nb", "/a#[b"] {
        assert_eq!(split(dir), "split-window -v -t %1", "{dir:?}");
    }
}

#[test]
fn a_capture_ends_with_the_screen() {
    let commands = capture(4, 10_000);
    assert_eq!(
        commands.iter().map(|(_, part)| *part).collect::<Vec<_>>(),
        [
            CapturePart::State,
            CapturePart::History,
            CapturePart::Saved,
            CapturePart::Screen,
        ]
    );
    assert!(
        commands[0]
            .0
            .starts_with("display-message -p -t %4 '#{pane_width} ")
    );
    assert!(!commands[0].0.contains("  "));
    assert_eq!(commands[1].0, "capture-pane -p -e -J -S -10000 -E -1 -t %4");
    assert_eq!(commands[2].0, "capture-pane -p -e -J -a -q -t %4");
    assert_eq!(commands[3].0, "capture-pane -p -e -J -t %4");
    // `-S -0` would be the first line of the screen.
    assert!(
        capture(4, 0)
            .iter()
            .all(|(_, part)| *part != CapturePart::History)
    );
}

#[test]
fn reads_the_state_of_a_pane() {
    let state = PaneState::parse("80 24 120 3 5 0   0 23 1 0 1 0 0 1 0 0 1 1 0 ").unwrap();
    assert_eq!(
        state,
        PaneState {
            columns: 80,
            lines: 24,
            history: 120,
            cursor: (3, 5),
            region: (0, 23),
            cursor_shown: true,
            cursor_keys: true,
            wrap: true,
            mouse_motion: true,
            mouse_sgr: true,
            ..PaneState::default()
        }
    );
    assert_eq!(PaneState::parse("80 24"), None);
    assert_eq!(PaneState::parse(""), None);
    let fields = PANE_STATE.split(' ').count();
    assert_eq!(fields, 22, "one word per field");
    assert!(PaneState::parse(&vec!["1"; fields].join(" ")).is_some());
    assert!(PaneState::parse(&vec!["1"; fields - 1].join(" ")).is_none());
}

#[test]
fn reads_a_listed_window() {
    assert_eq!(
        Window::parse("@3 %7 1 b25f,80x24,0,0,2 b25f,80x24,0,0,2 my own window"),
        Some(Window {
            id: 3,
            pane: 7,
            active: true,
            layout: "b25f,80x24,0,0,2".into(),
            visible: "b25f,80x24,0,0,2".into(),
            name: "my own window".into(),
        })
    );
    assert_eq!(Window::parse("3 %7 1 a b c"), None);
    assert_eq!(Window::parse("@3 %7 1 a b"), None);
    assert!(!LIST_WINDOWS.contains("  "));
}

#[test]
fn a_paused_pane_goes_on_before_it_is_captured() {
    let commands = resume_requests(4, 100);
    assert_eq!(
        commands[0],
        ("refresh-client -A '%4:continue'".to_owned(), Request::Done)
    );
    let parts: Vec<_> = commands[1..].iter().map(|(_, request)| *request).collect();
    let part = |part| Request::Capture { pane: 4, part };
    assert_eq!(
        parts,
        [
            part(CapturePart::State),
            part(CapturePart::History),
            part(CapturePart::Saved),
            part(CapturePart::Screen),
        ]
    );
}
