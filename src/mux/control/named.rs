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
mod tests;
