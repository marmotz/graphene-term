use super::*;

#[test]
fn tpgid_is_the_sixth_field_after_comm() {
    for (stat, tpgid) in [
        (
            "1234 (zsh) S 1000 1234 1234 34816 5678 4194304 0 0",
            Some(5678),
        ),
        // Spaces and parentheses in comm.
        ("42 (my (odd) prog) R 1 42 42 34817 99 0 0", Some(99)),
        // Without a terminal.
        ("7 (daemon) S 1 7 7 0 -1 0", Some(-1)),
        // Malformed.
        ("", None),
        ("1234 zsh S 1000 1234 1234 34816 5678", None),
        ("1234 (zsh) S 1000", None),
        ("1234 (zsh) S 1000 1234 1234 34816 abc", None),
    ] {
        assert_eq!(parse_tpgid(stat), tpgid, "{stat:?}");
    }
}

#[test]
fn the_effective_uid_is_the_second_of_the_uid_line() {
    let status = "Name:\tsudo\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\n";
    assert_eq!(parse_effective_uid(status), Some(0));
    assert_eq!(parse_effective_uid("Name:\tsh\n"), None);
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn own_process_has_a_user() {
    assert_eq!(process_user(std::process::id()), current_user());
    assert!(current_user().is_some());
}

#[test]
fn only_another_group_in_the_foreground_is_a_program() {
    assert_eq!(foreground_group(1234, 1234), None);
    assert_eq!(foreground_group(1234, 5678), Some(5678));
    // Without a terminal group.
    assert_eq!(foreground_group(1234, -1), None);
    assert_eq!(foreground_group(1234, 0), None);
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn own_process_has_a_current_dir() {
    let pid = std::process::id();
    assert_eq!(current_dir(pid), std::env::current_dir().ok());
}

#[test]
fn missing_process_has_nothing() {
    // Above the kernel's maximum pid (4194304), so never a live process.
    let pid = 4_194_305 + 1000;
    assert_eq!(current_dir(pid), None);
    assert_eq!(foreground_program(pid), None);
    assert_eq!(program_name(pid), None);
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn own_process_has_a_program_name() {
    let name = program_name(std::process::id()).expect("own comm is readable");
    assert!(!name.is_empty());
    assert!(!name.ends_with('\n'));
}
