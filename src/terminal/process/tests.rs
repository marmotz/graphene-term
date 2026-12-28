use super::*;

#[test]
fn tpgid_is_the_sixth_field_after_comm() {
    let stat = "1234 (zsh) S 1000 1234 1234 34816 5678 4194304 0 0";
    assert_eq!(parse_tpgid(stat), Some(5678));
}

#[test]
fn tpgid_survives_spaces_and_parentheses_in_comm() {
    let stat = "42 (my (odd) prog) R 1 42 42 34817 99 0 0";
    assert_eq!(parse_tpgid(stat), Some(99));
}

#[test]
fn tpgid_without_a_terminal_is_minus_one() {
    assert_eq!(parse_tpgid("7 (daemon) S 1 7 7 0 -1 0"), Some(-1));
}

#[test]
fn malformed_stat_has_no_tpgid() {
    assert_eq!(parse_tpgid(""), None);
    assert_eq!(parse_tpgid("1234 zsh S 1000 1234 1234 34816 5678"), None);
    assert_eq!(parse_tpgid("1234 (zsh) S 1000"), None);
    assert_eq!(parse_tpgid("1234 (zsh) S 1000 1234 1234 34816 abc"), None);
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
fn shell_in_the_foreground_has_no_program() {
    assert_eq!(foreground_group(1234, 1234), None);
}

#[test]
fn other_group_in_the_foreground_is_a_program() {
    assert_eq!(foreground_group(1234, 5678), Some(5678));
}

#[test]
fn missing_terminal_group_is_no_program() {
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
