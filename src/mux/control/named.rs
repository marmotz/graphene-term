//! The profiles and layouts an action names, read before anything opens: one that is
//! missing is refused, where the window would open something else.

use std::path::Path;

use super::ControlError;
use crate::config::layouts::{self, LayoutFile};
use crate::config::{ConfigError, profiles};
use crate::i18n::Lang;

/// Refuses a `profile` that has no file in `config_dir`. The mistakes of its file do not
/// matter: its other keys apply, as in the window.
pub fn check_profile(
    config_dir: Option<&Path>,
    profile: Option<&str>,
    home: Option<&Path>,
) -> Result<(), ControlError> {
    match profile {
        Some(name)
            if config_dir
                .and_then(|dir| profiles::load(dir, name, home))
                .is_none() =>
        {
            Err(ControlError::UnknownProfile { name: name.into() })
        }
        _ => Ok(()),
    }
}

/// The layout `name` of `config_dir` and the mistakes of its file, refused when it gives
/// no tab to open.
pub fn load_layout(
    config_dir: Option<&Path>,
    name: &str,
    home: Option<&Path>,
) -> Result<(LayoutFile, Vec<ConfigError>), ControlError> {
    let (layout, errors) = config_dir
        .and_then(|dir| layouts::load(dir, name, home))
        .ok_or_else(|| ControlError::UnknownLayout { name: name.into() })?;
    if layout.tabs.is_empty() {
        return Err(ControlError::InvalidLayout {
            name: name.into(),
            reason: errors.first().map_or_else(
                || "it has no tab".to_owned(),
                |error| error.text(Lang::EnUs).to_string(),
            ),
        });
    }
    Ok((layout, errors))
}

#[cfg(test)]
mod tests {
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
}
