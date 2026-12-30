use std::path::Path;

use super::{DropContext, DropRoute, insertion, route, shown_name};

#[test]
fn a_dropped_file_goes_where_the_keyboard_is() {
    let default = DropContext::default();
    let assistant = DropContext {
        assistant: true,
        ..default
    };
    let pane_field = DropContext {
        pane_field: true,
        ..default
    };
    let overlay = DropContext {
        overlay: true,
        ..default
    };
    for (context, expected) in [
        (default, DropRoute::Paste),
        (assistant, DropRoute::Attach),
        // A search bar left focused behind the assistant does not have the keyboard.
        (
            DropContext {
                pane_field: true,
                ..assistant
            },
            DropRoute::Attach,
        ),
        (overlay, DropRoute::Ignore),
        (pane_field, DropRoute::Ignore),
        (
            DropContext {
                assistant: true,
                ..overlay
            },
            DropRoute::Ignore,
        ),
    ] {
        assert_eq!(route(context), expected, "{context:?}");
    }
}

#[test]
fn each_path_is_followed_by_a_space_so_that_several_stay_apart() {
    // A plain path is left as is.
    assert_eq!(
        insertion(Path::new("/home/me/notes.txt")).as_deref(),
        Some("/home/me/notes.txt ")
    );
    let text: String = ["/tmp/a", "/tmp/b c"]
        .iter()
        .filter_map(|path| insertion(Path::new(path)))
        .collect();
    assert_eq!(text, "/tmp/a '/tmp/b c' ");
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
