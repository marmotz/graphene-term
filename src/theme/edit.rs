//! Edits of the user theme files (`<config_dir>/themes/<name>.toml`) made by the theme
//! editor of the settings window. Every write goes through [`ConfigEdit`], so comments,
//! whitespace and the keys left alone are kept, and lands atomically, so the watcher sees
//! one change.
//!
//! These functions only touch theme files; the matching `config.toml` changes (a renamed
//! or deleted theme that was selected) are computed by the settings model.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use alacritty_terminal::vte::ansi::Rgb;

use crate::config::edit::ConfigEdit;
use crate::config::{self, ConfigError, ConfigErrorKind};
use crate::i18n::ConfigMsg;
use crate::platform::atomic_file;
use crate::theme::{self, ColorKey};

/// Sets `key` of the user theme `name` to `color` (`None` writes `""`, which only means
/// something for the selection foreground). Only that key changes; a missing theme file
/// (a built-in theme) is a [`ConfigErrorKind::Read`] error.
pub fn set_color(
    config_dir: &Path,
    name: &str,
    key: ColorKey,
    color: Option<Rgb>,
) -> Result<(), ConfigError> {
    let file = theme_file(config_dir, name)?;
    config::edit::write_existing(&file, |edit| edit.set(key.path(), color_value(color)))
}

/// Copies the theme `from` (user file, else built-in source) to a new user theme `to`.
/// The copy keeps the source text and its comments, except the description header of a
/// built-in theme ("Graphene night: the default dark theme."), which no longer describes
/// it; a licence header is kept. The copy also gets every
/// color key the source leaves out (or holds an invalid value for) set to its effective
/// value, so it is complete. An existing `to` file is never overwritten.
pub fn duplicate(config_dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let target = theme_file(config_dir, to)?;
    let (text, source) = source_text(config_dir, from)?;
    let (palette, _) = theme::load(from, Some(config_dir));

    let mut edit = ConfigEdit::parse(&text, &source)?;
    for key in ColorKey::ALL {
        if !holds_valid_color(&edit, key) {
            edit.set(key.path(), color_value(key.get(&palette)))?;
        }
    }

    if target.exists() {
        return Err(exists_error(&target, to));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| config::edit::write_error(&target, &error))?;
    }
    atomic_file::write_atomic(&target, edit.to_string())
        .map_err(|error| config::edit::write_error(&target, &error))
}

/// Renames the user theme `from` to `to`; refused when `to` already has a file.
pub fn rename(config_dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let source = theme_file(config_dir, from)?;
    let target = theme_file(config_dir, to)?;
    if target.exists() {
        return Err(exists_error(&target, to));
    }
    fs::rename(&source, &target).map_err(|error| config::edit::write_error(&source, &error))
}

/// Deletes the user theme file `name`.
pub fn delete(config_dir: &Path, name: &str) -> Result<(), ConfigError> {
    let file = theme_file(config_dir, name)?;
    fs::remove_file(&file).map_err(|error| config::edit::write_error(&file, &error))
}

fn theme_file(config_dir: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    theme::user_file(config_dir, name).ok_or_else(|| ConfigError {
        file: config_dir.join(theme::THEMES_DIR),
        line: None,
        key: None,
        kind: ConfigErrorKind::InvalidValue,
        detail: Box::new(ConfigMsg::InvalidThemeName(name.to_owned())),
    })
}

/// Text of the theme `name` and the file it is reported under: the user file when it
/// exists, else the built-in source.
fn source_text(config_dir: &Path, name: &str) -> Result<(String, PathBuf), ConfigError> {
    let file = theme_file(config_dir, name)?;
    match fs::read_to_string(&file) {
        Ok(text) => return Ok((text, file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(ConfigError::read(
                file,
                ConfigMsg::CannotReadTheme(error.to_string()),
            ));
        }
    }
    theme::built_in(name)
        .map(|text| {
            (
                without_description(text).to_owned(),
                PathBuf::from(format!("{name}.toml")),
            )
        })
        .ok_or_else(|| ConfigError::read(file, ConfigMsg::ThemeNotFound(name.to_owned())))
}

/// `text` without its leading comment block, unless that block holds a licence, which
/// must stay with the colors it covers.
fn without_description(text: &str) -> &str {
    let header_len: usize = text
        .split_inclusive('\n')
        .take_while(|line| {
            let line = line.trim();
            line.is_empty() || line.starts_with('#')
        })
        .map(str::len)
        .sum();
    let (header, rest) = text.split_at(header_len);
    if header.contains("Copyright") {
        text
    } else {
        rest
    }
}

/// Whether the document sets `key` to a value the theme parser accepts.
fn holds_valid_color(edit: &ConfigEdit, key: ColorKey) -> bool {
    edit.value(key.path())
        .and_then(toml_edit::Value::as_str)
        .is_some_and(|text| {
            theme::parse_color(text).is_some()
                || (key == ColorKey::SelectionForeground && text.is_empty())
        })
}

fn color_value(color: Option<Rgb>) -> String {
    color.map(theme::format_color).unwrap_or_default()
}

fn exists_error(file: &Path, name: &str) -> ConfigError {
    ConfigError {
        file: file.to_path_buf(),
        line: None,
        key: None,
        kind: ConfigErrorKind::Write,
        detail: Box::new(ConfigMsg::ThemeExists(name.to_owned())),
    }
}

#[cfg(test)]
mod tests;
