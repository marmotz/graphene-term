use std::io::Write;

use super::*;

fn parse(list: &str) -> Vec<PathBuf> {
    parse_uri_list(list.as_bytes(), Some("box"))
}

#[test]
fn file_uris_give_their_decoded_paths_in_order() {
    let list = "file:///tmp/a%20b.txt\r\nfile:///home/me/%C3%A9t%C3%A9/\r\n";
    assert_eq!(
        parse(list),
        [
            PathBuf::from("/tmp/a b.txt"),
            PathBuf::from("/home/me/été/")
        ]
    );
}

#[test]
fn lines_without_a_carriage_return_are_read_too() {
    assert_eq!(
        parse("file:///a\nfile:///b"),
        [PathBuf::from("/a"), PathBuf::from("/b")]
    );
}

#[test]
fn comments_blank_lines_and_other_schemes_are_ignored() {
    let list = "# a comment\r\n\r\nhttps://example.com/a\r\nfile:/short\r\nfile://nopath\r\n";
    assert_eq!(parse(list), Vec::<PathBuf>::new());
}

#[test]
fn only_local_hosts_are_kept() {
    let list = "file://localhost/a\r\nfile://BOX/b\r\nfile://elsewhere/c\r\n";
    assert_eq!(parse(list), [PathBuf::from("/a"), PathBuf::from("/b")]);
    assert_eq!(parse_uri_list(b"file://box/b", None), Vec::<PathBuf>::new());
}

#[test]
fn a_name_which_is_not_utf8_keeps_its_bytes() {
    let paths = parse("file:///tmp/%FF");
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].as_os_str().as_encoded_bytes(), b"/tmp/\xff");
}

#[test]
fn a_control_character_is_decoded_for_the_drop_to_refuse_it() {
    assert_eq!(parse("file:///tmp/a%0Ab"), [PathBuf::from("/tmp/a\nb")]);
}

#[test]
fn a_list_is_read_to_its_end() {
    let (reader, mut writer) = io::pipe().unwrap();
    writer.write_all(b"file:///a\r\n").unwrap();
    drop(writer);
    let list = read_list(reader, LIST_TIMEOUT).unwrap();
    assert_eq!(list, b"file:///a\r\n");
}

#[test]
fn a_source_which_never_ends_its_list_times_out() {
    let (reader, mut writer) = io::pipe().unwrap();
    writer.write_all(b"file:///a").unwrap();
    let error = read_list(reader, Duration::from_millis(50)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn a_list_over_the_limit_is_refused() {
    let (reader, mut writer) = io::pipe().unwrap();
    let source = std::thread::spawn(move || {
        // Fails once the reader gives up.
        writer.write_all(&vec![b'a'; LIST_LIMIT + 1]).is_ok()
    });
    let error = read_list(reader, LIST_TIMEOUT).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Other);
    source.join().unwrap();
}
