use std::path::Path;

use super::{DropContext, DropRoute, insertion, route, shown_name};

#[test]
fn a_file_dropped_on_the_terminal_is_pasted() {
    assert_eq!(route(DropContext::default()), DropRoute::Paste);
}

#[test]
fn the_focused_assistant_takes_the_file() {
    let context = DropContext {
        assistant: true,
        ..DropContext::default()
    };
    assert_eq!(route(context), DropRoute::Attach);
    // A search bar left focused behind the assistant does not have the keyboard.
    let context = DropContext {
        pane_field: true,
        ..context
    };
    assert_eq!(route(context), DropRoute::Attach);
}

#[test]
fn an_overlay_the_settings_or_a_pane_field_ignore_the_file() {
    let blocked = [
        DropContext {
            overlay: true,
            ..DropContext::default()
        },
        DropContext {
            settings: true,
            ..DropContext::default()
        },
        DropContext {
            pane_field: true,
            ..DropContext::default()
        },
        DropContext {
            overlay: true,
            assistant: true,
            ..DropContext::default()
        },
        DropContext {
            settings: true,
            assistant: true,
            ..DropContext::default()
        },
    ];
    for context in blocked {
        assert_eq!(route(context), DropRoute::Ignore, "{context:?}");
    }
}

#[test]
fn a_plain_path_is_left_as_is_and_followed_by_a_space() {
    assert_eq!(
        insertion(Path::new("/home/me/notes.txt")).as_deref(),
        Some("/home/me/notes.txt ")
    );
}

#[test]
fn a_path_with_special_characters_is_read_back_by_the_shell_as_one_word() {
    for path in [
        "/tmp/my file.txt",
        "/tmp/it's here",
        "/tmp/$(reboot);`id` & *",
        "/tmp/a\\b!c^d",
        "/tmp/été.png",
    ] {
        let text = insertion(Path::new(path)).expect(path);
        assert!(text.ends_with(' '), "{text:?}");
        assert_ne!(text.trim_end(), path, "not quoted");
        assert_eq!(shlex::split(&text), Some(vec![path.to_owned()]), "{text:?}");
    }
}

#[test]
fn several_files_give_paths_separated_by_a_space() {
    let text: String = ["/tmp/a", "/tmp/b c"]
        .iter()
        .filter_map(|path| insertion(Path::new(path)))
        .collect();
    assert_eq!(text, "/tmp/a '/tmp/b c' ");
}

#[test]
fn a_path_with_a_control_character_is_not_inserted() {
    for path in [
        "/tmp/a\nrm -rf ~",
        "/tmp/a\rb",
        "/tmp/a\tb",
        "/tmp/\u{1b}[201~x",
        "/tmp/a\0b",
        "/tmp/a\u{7f}b",
        "/tmp/a\u{9b}b",
    ] {
        assert_eq!(insertion(Path::new(path)), None, "{path:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_not_inserted() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let path = Path::new(OsStr::from_bytes(b"/tmp/caf\xe9"));
    assert_eq!(insertion(path), None);
}

#[test]
fn a_refused_path_is_named_by_its_file_with_nothing_hidden() {
    assert_eq!(shown_name(Path::new("/tmp/a\nb")), "a b");
    assert_eq!(shown_name(Path::new("/tmp/a\u{202e}b")), "a<U+202E>b");
}
