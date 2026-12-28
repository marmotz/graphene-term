use std::path::PathBuf;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-atomic-file-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn atomic_writer_replaces_the_file_contents() {
    let dir = temp_dir("replace");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    fs::write(&path, "old").unwrap();
    write_atomic(&path, "new\n").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn atomic_writer_creates_a_missing_file() {
    let dir = temp_dir("create");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    write_atomic(&path, "new\n").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn atomic_writer_writes_bytes_that_are_not_text() {
    let dir = temp_dir("bytes");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("picture.png");
    write_atomic(&path, vec![0x89, 0, 0xff]).unwrap();
    assert_eq!(fs::read(&path).unwrap(), [0x89, 0, 0xff]);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn atomic_writer_keeps_the_permissions_of_the_file() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("permissions");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    fs::write(&path, "old").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    write_atomic(&path, "new\n").unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn atomic_writer_writes_through_symbolic_links() {
    use std::os::unix::fs::symlink;

    let dir = temp_dir("symlink");
    fs::create_dir_all(dir.join("dotfiles")).unwrap();
    let target = dir.join("dotfiles/config.toml");
    fs::write(&target, "old").unwrap();
    // A chain of relative links.
    let middle = dir.join("middle.toml");
    symlink("dotfiles/config.toml", &middle).unwrap();
    let link = dir.join("config.toml");
    symlink("middle.toml", &link).unwrap();

    write_atomic(&link, "new\n").unwrap();

    assert_eq!(fs::read_to_string(&target).unwrap(), "new\n");
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(fs::symlink_metadata(&middle).unwrap().is_symlink());
    assert_eq!(fs::read_dir(dir.join("dotfiles")).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn atomic_writer_creates_the_missing_target_of_a_link() {
    let dir = temp_dir("dangling");
    fs::create_dir_all(&dir).unwrap();
    let link = dir.join("config.toml");
    std::os::unix::fs::symlink("real.toml", &link).unwrap();

    write_atomic(&link, "new\n").unwrap();

    assert_eq!(fs::read_to_string(dir.join("real.toml")).unwrap(), "new\n");
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn atomic_writer_refuses_a_loop_of_links() {
    let dir = temp_dir("loop");
    fs::create_dir_all(&dir).unwrap();
    let link = dir.join("config.toml");
    std::os::unix::fs::symlink("config.toml", &link).unwrap();

    assert!(write_atomic(&link, "new\n").is_err());
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failed_atomic_write_leaves_no_temporary_file() {
    let dir = temp_dir("failed");
    // A folder in place of the target refuses the rename.
    let path = dir.join("config.toml");
    fs::create_dir_all(path.join("nested")).unwrap();
    assert!(write_atomic(&path, "new\n").is_err());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_round_trips_through_a_new_folder() {
    let dir = temp_dir("json");
    let file = dir.join("nested").join("state.json");
    write_json(&file, &vec![1, 2, 3]).unwrap();
    assert_eq!(read_json::<Vec<u32>>(&file), Some(vec![1, 2, 3]));
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_or_corrupt_json_is_none() {
    let dir = temp_dir("corrupt");
    let file = dir.join("state.json");
    assert_eq!(read_json::<Vec<u32>>(&file), None);
    fs::create_dir_all(&dir).unwrap();
    fs::write(&file, "{not json").unwrap();
    assert_eq!(read_json::<Vec<u32>>(&file), None);
    fs::remove_dir_all(dir).unwrap();
}
