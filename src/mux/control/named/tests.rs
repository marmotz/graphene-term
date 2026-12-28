use super::*;

#[test]
fn only_a_profile_or_a_layout_that_opens_something_is_taken() {
    let dir = std::env::temp_dir().join(format!("gctl-named-{}", std::process::id()));
    for folder in ["profiles", "layouts"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).unwrap();
    write("profiles/my work.toml", "cwd = 3\n");
    write("layouts/dev.toml", "[[tab]]\ntitle = 3\n");
    write("layouts/broken.toml", "[[tab\n");
    write("layouts/empty.toml", "");

    let profile = |name| check_profile(Some(&dir), name, None);
    assert_eq!(profile(None), Ok(()));
    assert_eq!(profile(Some("my work")), Ok(()));
    for name in ["prod", "", "../profiles/my work"] {
        let error = ControlError::UnknownProfile { name: name.into() };
        assert_eq!(profile(Some(name)), Err(error));
    }
    assert!(check_profile(None, Some("my work"), None).is_err());

    let layout = |name| load_layout(Some(&dir), name, None);
    let (dev, errors) = layout("dev").unwrap();
    assert_eq!((dev.tabs.len(), errors.len()), (1, 1));
    assert_eq!(
        layout("ops").unwrap_err(),
        ControlError::UnknownLayout { name: "ops".into() }
    );
    let broken = layout("broken").unwrap_err().to_string();
    assert!(broken.contains("'broken'"), "{broken}");
    assert!(broken.contains("broken.toml"), "{broken}");
    let empty = layout("empty").unwrap_err().to_string();
    assert!(empty.contains("it has no tab"), "{empty}");
    std::fs::remove_dir_all(&dir).unwrap();
}
