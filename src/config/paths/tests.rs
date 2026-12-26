use super::*;

#[test]
fn runtime_dir_prefers_xdg_runtime_dir_on_linux() {
    let dir = runtime_dir_from(
        Some("/run/user/1000".into()),
        Some("/tmp".into()),
        1000,
        Channel::Stable,
    );
    #[cfg(target_os = "macos")]
    assert_eq!(dir, PathBuf::from("/tmp/graphene-1000"));
    #[cfg(not(target_os = "macos"))]
    assert_eq!(dir, PathBuf::from("/run/user/1000/graphene"));
}

#[test]
fn runtime_dir_falls_back_to_the_temporary_directory() {
    assert_eq!(
        runtime_dir_from(None, Some("/var/folders/x".into()), 501, Channel::Stable),
        PathBuf::from("/var/folders/x/graphene-501")
    );
    assert_eq!(
        runtime_dir_from(Some("relative".into()), None, 501, Channel::Stable),
        PathBuf::from("/tmp/graphene-501")
    );
    assert_eq!(
        runtime_dir_from(Some("".into()), Some("".into()), 7, Channel::Stable),
        PathBuf::from("/tmp/graphene-7")
    );
}

#[test]
fn a_dev_build_has_its_own_runtime_dir() {
    let dir = runtime_dir_from(Some("/run/user/1000".into()), None, 1000, Channel::Dev);
    #[cfg(target_os = "macos")]
    assert_eq!(dir, PathBuf::from("/tmp/graphene-dev-1000"));
    #[cfg(not(target_os = "macos"))]
    assert_eq!(dir, PathBuf::from("/run/user/1000/graphene-dev"));
    assert_eq!(
        runtime_dir_from(None, None, 501, Channel::Dev),
        PathBuf::from("/tmp/graphene-dev-501")
    );
}

/// Fresh folder under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("graphene-private-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Reason of the refusal of `dir`, which the error must name.
fn refusal(dir: &Path) -> NotPrivateReason {
    let error = create_private_dir(dir).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    let refused = NotPrivateDir::of(&error).expect("a refused folder");
    assert_eq!(refused.dir, dir);
    refused.reason
}

#[test]
fn private_dir_is_created_with_mode_0700() {
    let base = TempDir::new("created");
    let dir = base.0.join("parent/nested");
    create_private_dir(&dir).unwrap();
    assert_eq!(mode(&dir), 0o700);
    create_private_dir(&dir).unwrap();
    assert_eq!(mode(&dir), 0o700);
}

#[test]
fn private_dir_closes_an_open_folder_of_the_user() {
    let base = TempDir::new("open");
    for open in [0o755, 0o777] {
        set_mode(&base.0, open);
        create_private_dir(&base.0).unwrap();
        assert_eq!(mode(&base.0), 0o700);
    }
}

#[test]
fn private_dir_refuses_a_symlink() {
    let base = TempDir::new("symlink");
    let target = base.0.join("target");
    std::fs::create_dir(&target).unwrap();
    let link = base.0.join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    for target_mode in [0o700, 0o755] {
        set_mode(&target, target_mode);
        assert_eq!(refusal(&link), NotPrivateReason::Symlink);
        assert_eq!(mode(&target), target_mode);
    }
    std::fs::remove_dir(&target).unwrap();
    assert_eq!(refusal(&link), NotPrivateReason::Symlink);
    assert!(!target.exists());
}

#[test]
fn private_dir_refuses_a_file() {
    let base = TempDir::new("file");
    let file = base.0.join("file");
    std::fs::write(&file, "").unwrap();
    set_mode(&file, 0o644);
    assert_eq!(refusal(&file), NotPrivateReason::NotADirectory);
    assert_eq!(mode(&file), 0o644);
}

/// `/root` cannot even be opened, like the folder another user would close.
#[cfg(target_os = "linux")]
#[test]
fn private_dir_refuses_a_folder_of_another_user() {
    if current_uid() == 0 {
        return;
    }
    for dir in ["/usr", "/root"].map(Path::new) {
        if dir.exists() {
            assert_eq!(refusal(dir), NotPrivateReason::OtherOwner);
        }
    }
}

#[test]
fn only_a_folder_of_the_user_is_private() {
    let base = TempDir::new("owner");
    let kind = std::fs::symlink_metadata(&base.0).unwrap().file_type();
    assert_eq!(not_private(kind, 1000, 1000), None);
    assert_eq!(
        not_private(kind, 1001, 1000),
        Some(NotPrivateReason::OtherOwner)
    );
    assert_eq!(
        not_private(kind, 0, 1000),
        Some(NotPrivateReason::OtherOwner)
    );
}

#[test]
fn refusal_is_told_apart_from_other_errors() {
    let refused = NotPrivateDir {
        dir: "/run/user/1000/graphene".into(),
        reason: NotPrivateReason::Symlink,
    };
    let error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, refused.clone());
    assert_eq!(NotPrivateDir::of(&error), Some(&refused));
    assert_eq!(
        error.to_string(),
        "/run/user/1000/graphene is a symbolic link"
    );
    assert_eq!(
        NotPrivateDir::of(&std::io::ErrorKind::PermissionDenied.into()),
        None
    );
    assert_eq!(NotPrivateDir::of(&std::io::Error::other("other")), None);
}

#[test]
fn config_dir_prefers_xdg_config_home() {
    assert_eq!(
        config_dir_from(Some("/xdg".into()), Some("/home/u".into())),
        Some(PathBuf::from("/xdg/graphene"))
    );
}

#[test]
fn config_dir_falls_back_to_home() {
    #[cfg(target_os = "macos")]
    let expected = Some(PathBuf::from(
        "/home/u/Library/Application Support/graphene",
    ));
    #[cfg(not(target_os = "macos"))]
    let expected = Some(PathBuf::from("/home/u/.config/graphene"));
    assert_eq!(config_dir_from(None, Some("/home/u".into())), expected);
    assert_eq!(
        config_dir_from(Some("".into()), Some("/home/u".into())),
        expected
    );
    assert_eq!(
        config_dir_from(Some("relative".into()), Some("/home/u".into())),
        expected
    );
    assert_eq!(config_dir_from(None, None), None);
    assert_eq!(config_dir_from(None, Some("".into())), None);
}

#[test]
fn state_dir_prefers_xdg_state_home() {
    assert_eq!(
        state_dir_from(Some("/xdg".into()), Some("/home/u".into())),
        Some(PathBuf::from("/xdg/graphene"))
    );
}

#[test]
fn state_dir_falls_back_to_home() {
    #[cfg(target_os = "macos")]
    let expected = Some(PathBuf::from(
        "/home/u/Library/Application Support/graphene",
    ));
    #[cfg(not(target_os = "macos"))]
    let expected = Some(PathBuf::from("/home/u/.local/state/graphene"));
    assert_eq!(state_dir_from(None, Some("/home/u".into())), expected);
    assert_eq!(
        state_dir_from(Some("".into()), Some("/home/u".into())),
        expected
    );
    assert_eq!(
        state_dir_from(Some("relative".into()), Some("/home/u".into())),
        expected
    );
    assert_eq!(state_dir_from(None, None), None);
    assert_eq!(state_dir_from(None, Some("".into())), None);
}
