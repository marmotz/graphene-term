//! Loading and reloading of  and : creation, completion and migration of the files.

use std::path::Path;

use super::error::{ConfigError, ConfigErrorKind, key_path};
use super::paths::config_dir;
use super::{
    CONFIG_FILE, Config, KEYBINDINGS_FILE, KeyTables, TRIGGERS_FILE, TriggerConfig, triggers,
};
use crate::i18n::ConfigMsg;

/// Loads `config.toml` and `keybindings.toml` from the config directory. A missing file
/// is created from its default (a write failure is only logged) and yields the default.
pub fn load() -> (Config, Vec<ConfigError>) {
    match config_dir() {
        Some(dir) => load_from(&dir),
        None => {
            log::warn!("neither XDG_CONFIG_HOME nor HOME is set: using the default configuration");
            (Config::default(), Vec::new())
        }
    }
}

/// Reads the files again after one changed on disk: an invalid value keeps the one of
/// `previous`, a syntax error keeps the previous contents of that file. A missing file
/// yields its default and is not written back (an editor may be replacing it).
pub fn reload(previous: &Config) -> (Config, Vec<ConfigError>) {
    match config_dir() {
        Some(dir) => reload_from(&dir, previous),
        None => (previous.clone(), Vec::new()),
    }
}

pub(crate) fn reload_from(dir: &Path, previous: &Config) -> (Config, Vec<ConfigError>) {
    let (mut config, mut errors) = reload_config_file(dir, previous);
    let (tables, keybinding_errors) = reload_keybindings_file(dir, previous);
    config.keybindings = tables.keybindings;
    config.modes = tables.modes;
    errors.extend(keybinding_errors);
    let (triggers, trigger_errors) = read_triggers_file(dir, &previous.triggers);
    config.triggers = triggers;
    errors.extend(trigger_errors);
    crate::timeline::secrets::set_rules(&config.secrets.rules);
    (config, errors)
}

pub(super) fn reload_config_file(dir: &Path, previous: &Config) -> (Config, Vec<ConfigError>) {
    let file = dir.join(CONFIG_FILE);
    match std::fs::read_to_string(&file) {
        Ok(text) => Config::parse(&text, previous, &file),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (Config::default(), Vec::new())
        }
        Err(error) => (
            previous.clone(),
            vec![ConfigError::read(
                file,
                ConfigMsg::CannotRead(error.to_string()),
            )],
        ),
    }
}

pub(super) fn reload_keybindings_file(
    dir: &Path,
    previous: &Config,
) -> (KeyTables, Vec<ConfigError>) {
    let file = dir.join(KEYBINDINGS_FILE);
    match std::fs::read_to_string(&file) {
        Ok(text) => {
            let (keybindings, errors, _) = Config::parse_keybindings(&text, previous, &file);
            (keybindings, errors)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (KeyTables::default(), Vec::new())
        }
        Err(error) => (
            KeyTables {
                keybindings: previous.keybindings.clone(),
                modes: previous.modes.clone(),
            },
            vec![ConfigError::read(
                file,
                ConfigMsg::CannotRead(error.to_string()),
            )],
        ),
    }
}

pub(super) fn load_from(dir: &Path) -> (Config, Vec<ConfigError>) {
    let (merged_keybindings, mut errors) = migrate_keybindings_section(dir);
    errors.extend(migrate_window_startup(dir));
    let (mut config, config_errors) = load_config_file(dir);
    errors.extend(config_errors);
    let (tables, keybinding_errors) = load_keybindings_file(dir, merged_keybindings);
    config.keybindings = tables.keybindings;
    config.modes = tables.modes;
    errors.extend(keybinding_errors);
    let (triggers, trigger_errors) = read_triggers_file(dir, &[]);
    config.triggers = triggers;
    errors.extend(trigger_errors);
    crate::timeline::secrets::set_rules(&config.secrets.rules);
    (config, errors)
}

/// `triggers.toml` is never created here: a missing file means no trigger.
fn read_triggers_file(
    dir: &Path,
    previous: &[TriggerConfig],
) -> (Vec<TriggerConfig>, Vec<ConfigError>) {
    let file = dir.join(TRIGGERS_FILE);
    match std::fs::read_to_string(&file) {
        Ok(text) => triggers::parse(&text, previous, &file),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Vec::new(), Vec::new()),
        Err(error) => (
            previous.to_vec(),
            vec![ConfigError::read(
                file,
                ConfigMsg::CannotRead(error.to_string()),
            )],
        ),
    }
}

/// Moves the `[keybindings]` section of `config.toml` into `keybindings.toml`:
/// `keybindings.toml` is written first, so a crash between the two writes leaves the
/// shortcuts in both files, never in neither. Returns the merged text of
/// `keybindings.toml` (kept even when a write fails) and the errors to report.
pub(super) fn migrate_keybindings_section(dir: &Path) -> (Option<String>, Vec<ConfigError>) {
    let config_file = dir.join(CONFIG_FILE);
    let keybindings_file = dir.join(KEYBINDINGS_FILE);
    let Ok(config_text) = std::fs::read_to_string(&config_file) else {
        return (None, Vec::new());
    };
    let keybindings_text = match std::fs::read_to_string(&keybindings_file) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return (None, Vec::new()),
    };
    let Some(migration) = crate::config::edit::migrate_keybindings(
        &config_text,
        keybindings_text.as_deref(),
        &keybindings_file,
    ) else {
        return (None, Vec::new());
    };

    if let Some(text) = &migration.keybindings
        && let Err(error) = crate::platform::atomic_file::write_atomic(&keybindings_file, text)
    {
        log::warn!("cannot write {}: {error}", keybindings_file.display());
        return (
            migration.keybindings,
            vec![crate::config::edit::write_error(&keybindings_file, &error)],
        );
    }
    if let Err(error) = crate::platform::atomic_file::write_atomic(&config_file, &migration.config)
    {
        log::warn!("cannot write {}: {error}", config_file.display());
        return (
            migration.keybindings,
            vec![crate::config::edit::write_error(&config_file, &error)],
        );
    }

    let errors = if migration.moved {
        vec![ConfigError {
            file: config_file,
            line: None,
            key: Some(key_path(&["keybindings"])),
            kind: ConfigErrorKind::Moved,
            detail: Box::new(ConfigMsg::KeybindingsMoved(KEYBINDINGS_FILE.to_owned())),
        }]
    } else {
        Vec::new()
    };
    (migration.keybindings, errors)
}

/// Rewrites the old `window.restore_session` of `config.toml` as `window.startup`.
fn migrate_window_startup(dir: &Path) -> Vec<ConfigError> {
    let file = dir.join(CONFIG_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        // Reading it again reports the error.
        return Vec::new();
    };
    let Some(text) = crate::config::edit::migrate_restore_session(&text) else {
        return Vec::new();
    };
    match crate::platform::atomic_file::write_atomic(&file, &text) {
        Ok(()) => Vec::new(),
        Err(error) => {
            log::warn!("cannot write {}: {error}", file.display());
            vec![crate::config::edit::write_error(&file, &error)]
        }
    }
}

pub(super) fn load_config_file(dir: &Path) -> (Config, Vec<ConfigError>) {
    let file = dir.join(CONFIG_FILE);
    match std::fs::read_to_string(&file) {
        Ok(text) => {
            let text = match crate::config::edit::complete_defaults(&text) {
                Ok(Some(updated)) => {
                    match crate::platform::atomic_file::write_atomic(&file, &updated) {
                        Ok(()) => updated,
                        Err(error) => {
                            log::warn!("cannot update {}: {error}", file.display());
                            text
                        }
                    }
                }
                Ok(None) | Err(_) => text,
            };
            Config::parse(&text, &Config::default(), &file)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if let Err(error) = std::fs::create_dir_all(dir) {
                log::warn!("cannot create {}: {error}", dir.display());
                return (Config::default(), Vec::new());
            }
            let defaults = crate::config::edit::default_file_text();
            if let Err(error) = crate::platform::atomic_file::write_atomic(&file, &defaults) {
                log::warn!("cannot write {}: {error}", file.display());
            }
            (Config::default(), Vec::new())
        }
        Err(error) => (
            Config::default(),
            vec![ConfigError::read(
                file,
                ConfigMsg::CannotRead(error.to_string()),
            )],
        ),
    }
}

/// `merged` is the text of the file after a migration, used instead of reading it.
pub(super) fn load_keybindings_file(
    dir: &Path,
    merged: Option<String>,
) -> (KeyTables, Vec<ConfigError>) {
    let file = dir.join(KEYBINDINGS_FILE);
    match merged.map_or_else(|| std::fs::read_to_string(&file), Ok) {
        Ok(text) => {
            let text = match crate::config::edit::complete_keybindings_defaults(&text) {
                Ok(Some(updated)) => {
                    match crate::platform::atomic_file::write_atomic(&file, &updated) {
                        Ok(()) => updated,
                        Err(error) => {
                            log::warn!("cannot update {}: {error}", file.display());
                            text
                        }
                    }
                }
                Ok(None) | Err(_) => text,
            };
            let (keybindings, errors, _) =
                Config::parse_keybindings(&text, &Config::default(), &file);
            (keybindings, errors)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if let Err(error) = std::fs::create_dir_all(dir) {
                log::warn!("cannot create {}: {error}", dir.display());
                return (KeyTables::default(), Vec::new());
            }
            let defaults = crate::config::edit::default_keybindings_text();
            if let Err(error) = crate::platform::atomic_file::write_atomic(&file, &defaults) {
                log::warn!("cannot write {}: {error}", file.display());
            }
            (KeyTables::default(), Vec::new())
        }
        Err(error) => (
            KeyTables::default(),
            vec![ConfigError::read(
                file,
                ConfigMsg::CannotRead(error.to_string()),
            )],
        ),
    }
}

#[cfg(test)]
mod tests;
