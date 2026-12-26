use super::*;

#[test]
fn command_passes_the_uri_as_one_argument() {
    let uri = "https://example.com/a b?c=1&d=$(rm -rf ~)";
    let command = command(uri);
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(target_os = "macos"))]
    let opener = "xdg-open";
    assert_eq!(command.get_program(), OsStr::new(opener));
    let args: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(args, vec![OsStr::new(uri)]);
}

#[test]
fn hostname_is_read_without_its_newline() {
    let name = hostname().expect("hostname");
    assert!(!name.is_empty());
    assert_eq!(name, name.trim());
}
