//! Removal of one unknown key, from any file whose unknown keys are reported.

use std::fs;
use std::io;
use std::ops::Range;
use std::path::Path;

use toml_edit::{Item, Key, Table, TableLike};

use super::prune::{full_line_range, inline_entry_range};
use super::{read_error, write_error};
use crate::config::profiles::{self, PROFILES_DIR};
use crate::config::{
    Config, ConfigError, ConfigErrorKind, KEYBINDINGS_FILE, TRIGGERS_FILE, triggers,
};
use crate::platform::atomic_file::write_atomic;
use crate::theme::{self, THEMES_DIR};

/// One step of a key path: a key, with the index of the entry when it holds an array.
#[derive(Debug, PartialEq, Eq)]
struct Step {
    name: String,
    index: Option<usize>,
}

/// Removes the unknown key `key` (the [`ConfigError::key`] of its report) from `file`,
/// keeping the comments and the formatting of the rest. The file is read again: when
/// the key is no longer reported as unknown, nothing is written and `false` is returned.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "called by the settings window, not wired yet")
)]
pub fn remove_unknown_key(file: &Path, key: &str) -> Result<bool, ConfigError> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(read_error(file, &error)),
    };
    if !is_unknown(file, &text, key) {
        return Ok(false);
    }
    let failed = |reason: String| write_error(file, &io::Error::other(reason));
    let updated = without_key(&text, key).map_err(|error| failed(error.to_string()))?;
    toml_edit::Document::parse(updated.as_str()).map_err(|error| failed(error.to_string()))?;
    if is_unknown(file, &updated, key) {
        return Err(failed(format!("cannot remove the key `{key}`")));
    }
    write_atomic(file, updated).map_err(|error| write_error(file, &error))?;
    Ok(true)
}

/// Whether the reader of `file` reports `key` of `text` as unknown.
fn is_unknown(file: &Path, text: &str, key: &str) -> bool {
    errors(file, text)
        .iter()
        .any(|error| error.kind == ConfigErrorKind::UnknownKey && error.key.as_deref() == Some(key))
}

/// The errors of `text`, read as the kind of file `file` is: its folder, then its name.
fn errors(file: &Path, text: &str) -> Vec<ConfigError> {
    let folder = file.parent().and_then(Path::file_name);
    if folder.is_some_and(|folder| folder == THEMES_DIR) {
        return theme::parse(text, theme::default_palette(), file).1;
    }
    if folder.is_some_and(|folder| folder == PROFILES_DIR) {
        return profiles::parse(text, file, None).1;
    }
    match file.file_name().and_then(|name| name.to_str()) {
        Some(KEYBINDINGS_FILE) => Config::parse_keybindings(text, &Config::default(), file).1,
        Some(TRIGGERS_FILE) => triggers::parse(text, &[], file).1,
        _ => Config::parse(text, &Config::default(), file).1,
    }
}

/// `text` without the source of the key at `path`.
fn without_key(text: &str, path: &str) -> anyhow::Result<String> {
    let steps = steps(path).ok_or_else(|| anyhow::anyhow!("invalid key path `{path}`"))?;
    let missing = || anyhow::anyhow!("cannot locate the key `{path}`");
    let document = toml_edit::Document::parse(text)?;
    let (last, parents) = steps.split_last().ok_or_else(missing)?;
    let mut table: &dyn TableLike = document.as_table();
    let mut inline = false;
    for step in parents {
        let item = table.get(&step.name).ok_or_else(missing)?;
        (table, inline) = match (step.index, item) {
            (None, Item::Table(table)) => (table as &dyn TableLike, false),
            (None, item) => (item.as_inline_table().ok_or_else(missing)? as _, true),
            (Some(index), Item::ArrayOfTables(array)) => {
                (array.get(index).ok_or_else(missing)? as _, false)
            }
            (Some(index), item) => {
                let entry = item.as_array().and_then(|array| array.get(index));
                let entry = entry.and_then(toml_edit::Value::as_inline_table);
                (entry.ok_or_else(missing)? as _, true)
            }
        };
    }
    let (key, item) = table.get_key_value(&last.name).ok_or_else(missing)?;

    let mut ranges = Vec::new();
    if inline {
        let start = key.span().ok_or_else(missing)?.start;
        let end = item.span().ok_or_else(missing)?.end;
        ranges.push(inline_entry_range(text, start..end)?);
    } else {
        item_ranges(text, key, item, &mut ranges)?;
    }
    let mut updated = text.to_owned();
    for range in merged(text, ranges).into_iter().rev() {
        updated.replace_range(range, "");
    }
    Ok(updated)
}

/// The lines of an entry of a standard table. A section can be written in several
/// places: each of its headers and keys has its own range.
fn item_ranges(
    text: &str,
    key: &Key,
    item: &Item,
    ranges: &mut Vec<Range<usize>>,
) -> anyhow::Result<()> {
    match item {
        Item::Table(table) => table_ranges(text, table, ranges)?,
        Item::ArrayOfTables(array) => {
            for table in array {
                table_ranges(text, table, ranges)?;
            }
        }
        _ => {
            let (Some(key), Some(value)) = (key.span(), item.span()) else {
                anyhow::bail!("cannot locate the source of the key `{key}`");
            };
            ranges.push(full_line_range(text, key.start..value.end)?);
        }
    }
    Ok(())
}

fn table_ranges(text: &str, table: &Table, ranges: &mut Vec<Range<usize>>) -> anyhow::Result<()> {
    // An implicit or dotted table has no header of its own.
    if !table.is_implicit()
        && !table.is_dotted()
        && let Some(span) = table.span()
    {
        ranges.push(full_line_range(text, span.start..span.start)?);
    }
    for (name, item) in table.iter() {
        if let Some(key) = table.key(name) {
            item_ranges(text, key, item, ranges)?;
        }
    }
    Ok(())
}

/// Sorts `ranges` and joins those that only blank lines and comments separate: the
/// comments inside a removed section go with it.
fn merged(text: &str, mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        if let Some(previous) = merged.last_mut()
            && (range.start <= previous.end
                || text[previous.end..range.start].lines().all(|line| {
                    let line = line.trim_start();
                    line.is_empty() || line.starts_with('#')
                }))
        {
            previous.end = previous.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}

/// Splits a path written by [`crate::config::key_path`], with array indexes:
/// `trigger[6]."a.b"`.
fn steps(path: &str) -> Option<Vec<Step>> {
    let mut steps = Vec::new();
    let mut chars = path.chars().peekable();
    loop {
        let mut name = String::new();
        if chars.next_if_eq(&'"').is_some() {
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => name.push(chars.next()?),
                    other => name.push(other),
                }
            }
        } else {
            while let Some(next) = chars.next_if(|&c| c != '.' && c != '[') {
                name.push(next);
            }
            if name.is_empty() {
                return None;
            }
        }
        let mut index = None;
        if chars.next_if_eq(&'[').is_some() {
            let mut digits = String::new();
            while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                digits.push(digit);
            }
            chars.next_if_eq(&']')?;
            index = Some(digits.parse().ok()?);
        }
        steps.push(Step { name, index });
        match chars.next() {
            None => return Some(steps),
            Some('.') => {}
            Some(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests;
