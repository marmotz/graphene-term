//! Writes of the snippet editor of the settings window: folders, then the snippets
//! of a file. A file is edited in its text with `toml_edit`, so comments, whitespace and
//! the keys left alone are kept, and lands atomically, so the reader sees one change.
//!
//! The error of a refused operation (a name already taken, a snippet that is not there)
//! is a [`ConfigErrorKind::Write`] error carrying the text of the matching I/O error.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

use super::{Param, Snippet};
use crate::config::ConfigError;
use crate::config::edit::{ConfigEdit, write_error};
use crate::i18n::ConfigMsg;
use crate::platform::atomic_file::write_atomic;
use crate::platform::clock::{self, LocalDate};

/// The extension of a snippet file.
const EXTENSION: &str = "toml";

/// Whether `name` can name a folder or a file (without its extension): not empty, not
/// `.` nor `..`, and no path separator.
pub fn is_valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}

/// Creates the folder `name` in `parent` (and `parent` itself when it is missing).
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    let folder = parent.join(checked_name(parent, name)?);
    refuse_existing(&folder)?;
    fs::create_dir_all(&folder).map_err(|error| write_error(&folder, &error))?;
    Ok(folder)
}

/// Renames the folder `folder` to `name`, in the same parent.
pub fn rename_folder(folder: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    let target = sibling(folder, checked_name(folder, name)?);
    refuse_existing(&target)?;
    fs::rename(folder, &target).map_err(|error| write_error(folder, &error))?;
    Ok(target)
}

/// Deletes the folder `folder` with everything it holds.
pub fn delete_folder(folder: &Path) -> Result<(), ConfigError> {
    fs::remove_dir_all(folder).map_err(|error| write_error(folder, &error))
}

/// Replaces the fields of the snippet `name` of `file` with those of `snippet`. Only the
/// values that change are written, so the comments and the layout stay. `updated` is set
/// to the local date.
pub fn update_snippet(file: &Path, name: &str, snippet: &Snippet) -> Result<(), ConfigError> {
    save(file, Some(name), snippet, clock::local_date())
}

/// Deletes the snippet `name` from `file`. A file left without snippet is deleted too: a
/// file in the root form holds only one, and an empty `[[snippets]]` file is not valid.
pub fn delete_snippet(file: &Path, name: &str) -> Result<(), ConfigError> {
    let mut edit = load(file)?;
    let stem = stem(file);
    let document = edit.document_mut();
    let emptied = match form(document, file)? {
        Form::Root => {
            ensure_root_name(document, &stem, name, file)?;
            true
        }
        Form::Array => {
            let array = array_mut(document, file)?;
            let index = find(array, name, file)?;
            array.remove(index);
            array.is_empty()
        }
    };
    if emptied {
        fs::remove_file(file).map_err(|error| write_error(file, &error))
    } else {
        store(file, &edit)
    }
}

/// Creates a snippet in its own file in `folder` (created when missing), in the root form.
/// The file is named after the snippet (see [`snippet_file_stem`]); a taken name gets a
/// `-2`, `-3`... suffix, and the `name` key is written whenever the snippet name differs
/// from the file name. `updated` is set to the local date. Returns the new file.
pub fn create_snippet(folder: &Path, snippet: &Snippet) -> Result<PathBuf, ConfigError> {
    create_snippet_at(folder, snippet, clock::local_date())
}

fn create_snippet_at(
    folder: &Path,
    snippet: &Snippet,
    today: Option<LocalDate>,
) -> Result<PathBuf, ConfigError> {
    ensure_named(folder, snippet)?;
    let (file, stem) = free_file(folder, &snippet.name);
    let mut document = DocumentMut::new();
    apply(document.as_table_mut(), snippet, Some(&stem), today);
    write_new(&file, folder, &document.to_string())?;
    Ok(file)
}

/// Moves the snippet `name` of `file` into `folder` (created when missing) and saves the
/// fields of `snippet` on the way. The table of the snippet is taken from the source
/// document, so its comments, the keys unknown to the editor and its `[params]` are kept.
/// A file holding only this snippet moves whole, in its own form. The destination is
/// written first and the snippet is removed from the source after, so a failure leaves a
/// copy and never loses the snippet; no `rename` is used, as a folder can be a link to
/// another disk. Returns the file written.
pub fn move_snippet(
    file: &Path,
    name: &str,
    folder: &Path,
    snippet: &Snippet,
) -> Result<PathBuf, ConfigError> {
    move_snippet_at(file, name, folder, snippet, clock::local_date())
}

fn move_snippet_at(
    file: &Path,
    name: &str,
    folder: &Path,
    snippet: &Snippet,
    today: Option<LocalDate>,
) -> Result<PathBuf, ConfigError> {
    ensure_named(file, snippet)?;
    let mut source = load(file)?;
    let original = source.document_mut().clone();
    let (target, new_stem) = free_file(folder, &snippet.name);
    let document = match form(&original, file)? {
        Form::Root => {
            ensure_root_name(&original, &stem(file), name, file)?;
            let mut document = original;
            apply(document.as_table_mut(), snippet, Some(&new_stem), today);
            document
        }
        Form::Array => {
            let mut document = original;
            let array = array_mut(&mut document, file)?;
            let index = find(array, name, file)?;
            if array.len() == 1 {
                if let Some(table) = array.get_mut(index) {
                    apply(table, snippet, None, today);
                }
                document
            } else {
                let mut table = array.get(index).cloned().unwrap_or_default();
                apply(&mut table, snippet, None, today);
                let mut root = DocumentMut::new();
                if let Some(prefix) = table.decor().prefix().cloned() {
                    let keys: Vec<String> = table.iter().map(|(key, _)| key.to_owned()).collect();
                    for (position, key) in keys.iter().enumerate() {
                        if let Some((mut key, item)) = table.remove_entry(key) {
                            if position == 0 && key.leaf_decor().prefix().is_none() {
                                key.leaf_decor_mut().set_prefix(prefix.clone());
                            }
                            root.insert_formatted(&key, item);
                        }
                    }
                } else {
                    for (key, item) in table {
                        root.insert(&key, item);
                    }
                }
                apply(root.as_table_mut(), snippet, Some(&new_stem), None);
                root
            }
        }
    };
    write_new(&target, folder, &document.to_string())?;
    delete_snippet(file, name)?;
    Ok(target)
}

/// Moves the folder `folder` into `parent`, keeping its name. Refused when `parent` holds
/// a folder or a file of that name, and when `parent` is `folder` itself or inside it.
/// Between two disks `rename` fails and the error is returned: nothing is copied.
pub fn move_folder(folder: &Path, parent: &Path) -> Result<PathBuf, ConfigError> {
    if parent.starts_with(folder) {
        return Err(refused(
            folder,
            io::ErrorKind::InvalidInput,
            "a folder cannot be moved into itself or one of its folders",
        ));
    }
    let name = folder
        .file_name()
        .ok_or_else(|| refused(folder, io::ErrorKind::InvalidInput, "it has no name"))?;
    let target = parent.join(name);
    refuse_existing(&target)?;
    fs::rename(folder, &target).map_err(|error| write_error(folder, &error))?;
    Ok(target)
}

/// The file name (without extension) of a snippet named `name`: the name with the path
/// separators and `\0` replaced by `-`; `snippet` when nothing usable is left.
fn snippet_file_stem(name: &str) -> String {
    let stem: String = name
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | '\0') {
                '-'
            } else {
                c
            }
        })
        .collect();
    if stem.is_empty() || stem == "." || stem == ".." {
        "snippet".to_owned()
    } else {
        stem
    }
}

/// A free `<stem>.toml` in `folder` for a snippet named `name`, with its stem: `-2`, `-3`...
/// are tried when the file exists.
fn free_file(folder: &Path, name: &str) -> (PathBuf, String) {
    let base = snippet_file_stem(name);
    let mut stem = base.clone();
    let mut number = 1;
    while folder.join(format!("{stem}.{EXTENSION}")).exists() {
        number += 1;
        stem = format!("{base}-{number}");
    }
    (folder.join(format!("{stem}.{EXTENSION}")), stem)
}

fn ensure_named(near: &Path, snippet: &Snippet) -> Result<(), ConfigError> {
    if snippet.name.trim().is_empty() {
        Err(refused(
            near,
            io::ErrorKind::InvalidInput,
            "a snippet needs a name",
        ))
    } else {
        Ok(())
    }
}

/// Writes the new file `file` in `folder`, which is created when missing.
fn write_new(file: &Path, folder: &Path, text: &str) -> Result<(), ConfigError> {
    fs::create_dir_all(folder).map_err(|error| write_error(file, &error))?;
    write_atomic(file, text).map_err(|error| write_error(file, &error))
}

/// The shared body of the writes of a snippet into a file: `current` is the name of the
/// snippet to replace, `None` to add one.
fn save(
    file: &Path,
    current: Option<&str>,
    snippet: &Snippet,
    today: Option<LocalDate>,
) -> Result<(), ConfigError> {
    if snippet.name.trim().is_empty() {
        return Err(refused(
            file,
            io::ErrorKind::InvalidInput,
            "a snippet needs a name",
        ));
    }
    let mut edit = load(file)?;
    let stem = stem(file);
    let document = edit.document_mut();
    let form = form(document, file)?;

    match (current, form) {
        (Some(current), Form::Root) => {
            ensure_root_name(document, &stem, current, file)?;
            apply(document.as_table_mut(), snippet, Some(&stem), today);
        }
        (Some(current), Form::Array) => {
            let array = array_mut(document, file)?;
            let index = find(array, current, file)?;
            if snippet.name != current {
                refuse_taken(array, &snippet.name, file)?;
            }
            if let Some(table) = array.get_mut(index) {
                apply(table, snippet, None, today);
            }
        }
        (None, Form::Root) => {
            let first = effective_root_name(document, &stem);
            if first == snippet.name {
                return Err(taken(file, &snippet.name));
            }
            into_array_form(document, &stem);
            push(document, snippet, today, file)?;
        }
        (None, Form::Array) => {
            refuse_taken(array_mut(document, file)?, &snippet.name, file)?;
            push(document, snippet, today, file)?;
        }
    }
    store(file, &edit)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// One snippet, its keys at the root of the file.
    Root,
    /// `[[snippets]]` tables.
    Array,
}

/// The form of the file. A file that mixes the two is refused, as the reader does.
fn form(document: &DocumentMut, file: &Path) -> Result<Form, ConfigError> {
    match (
        document.contains_key("snippets"),
        document.contains_key("command"),
    ) {
        (true, true) => Err(refused(
            file,
            io::ErrorKind::InvalidData,
            "`command` at the root and `[[snippets]]` cannot be mixed",
        )),
        (true, false) => Ok(Form::Array),
        (false, _) => Ok(Form::Root),
    }
}

/// The `[[snippets]]` array, turning an inline array of tables into one. Anything else
/// under `snippets` is refused, as the reader does.
fn array_mut<'a>(
    document: &'a mut DocumentMut,
    file: &Path,
) -> Result<&'a mut ArrayOfTables, ConfigError> {
    let not_an_array = || {
        refused(
            file,
            io::ErrorKind::InvalidData,
            "`snippets` must be an array of tables",
        )
    };
    let item = document.get_mut("snippets").ok_or_else(not_an_array)?;
    if !item.is_array_of_tables() {
        match std::mem::take(item).into_array_of_tables() {
            Ok(array) => *item = Item::ArrayOfTables(array),
            Err(original) => {
                *item = original;
                return Err(not_an_array());
            }
        }
    }
    item.as_array_of_tables_mut().ok_or_else(not_an_array)
}

fn push(
    document: &mut DocumentMut,
    snippet: &Snippet,
    today: Option<LocalDate>,
    file: &Path,
) -> Result<(), ConfigError> {
    let mut table = Table::new();
    apply(&mut table, snippet, None, today);
    array_mut(document, file)?.push(table);
    Ok(())
}

/// The name of the snippet of a root-form file: its `name`, else the name of the file.
fn effective_root_name(document: &DocumentMut, stem: &str) -> String {
    document
        .get("name")
        .and_then(Item::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(stem)
        .to_owned()
}

fn ensure_root_name(
    document: &DocumentMut,
    stem: &str,
    name: &str,
    file: &Path,
) -> Result<(), ConfigError> {
    if effective_root_name(document, stem) == name {
        Ok(())
    } else {
        Err(missing(file, name))
    }
}

fn find(array: &ArrayOfTables, name: &str, file: &Path) -> Result<usize, ConfigError> {
    array
        .iter()
        .position(|table| table.get("name").and_then(Item::as_str) == Some(name))
        .ok_or_else(|| missing(file, name))
}

fn refuse_taken(array: &ArrayOfTables, name: &str, file: &Path) -> Result<(), ConfigError> {
    if find(array, name, file).is_ok() {
        Err(taken(file, name))
    } else {
        Ok(())
    }
}

/// Moves the keys of a root-form file into a first `[[snippets]]` table, with its `name`
/// first. The comment above the first key goes above the table.
fn into_array_form(document: &mut DocumentMut, stem: &str) {
    let named = document
        .get("name")
        .and_then(Item::as_str)
        .is_some_and(|name| !name.trim().is_empty());
    if !named {
        document.remove("name");
    }
    let root = document.as_table_mut();
    let keys: Vec<String> = root.iter().map(|(key, _)| key.to_owned()).collect();

    let mut table = Table::new();
    if !named {
        table.insert("name", toml_edit::value(stem));
    }
    let mut comment = None;
    for key in keys {
        if let Some((mut key, item)) = root.remove_entry(&key) {
            if comment.is_none() {
                comment = key.leaf_decor().prefix().cloned();
                key.leaf_decor_mut().set_prefix("");
            }
            table.insert_formatted(&key, item);
        }
    }
    if let Some(prefix) = comment {
        table.decor_mut().set_prefix(prefix);
    }
    let mut array = ArrayOfTables::new();
    array.push(table);
    root.insert("snippets", Item::ArrayOfTables(array));
}

/// Writes the fields of `snippet` into `table`. `stem` is given for a root-form file,
/// whose `name` can stay out when it is the name of the file.
fn apply(table: &mut Table, snippet: &Snippet, stem: Option<&str>, today: Option<LocalDate>) {
    let implicit = stem == Some(snippet.name.as_str()) && !table.contains_key("name");
    if !implicit {
        set_string(table, "name", &snippet.name, true);
    }
    set_string(table, "command", &snippet.command, true);
    set_string(table, "description", &snippet.description, false);
    set_tags(table, &snippet.tags);
    for (key, value) in [
        ("author", &snippet.author),
        ("url", &snippet.url),
        ("mail", &snippet.mail),
    ] {
        set_string(table, key, value.as_deref().unwrap_or_default(), false);
    }
    if let Some(date) = today {
        set_updated(table, date);
    }
    set_params(table, &snippet.params);
}

/// Sets the string `key`. An empty value removes it unless `keep_empty`. A value that
/// does not change is left as it is, in whatever quotes it was written.
fn set_string(table: &mut Table, key: &str, value: &str, keep_empty: bool) {
    if value.is_empty() && !keep_empty {
        table.remove(key);
    } else if table.get(key).and_then(Item::as_str) != Some(value) {
        set_value(table, key, Value::from(value));
    }
}

fn set_tags(table: &mut Table, tags: &[String]) {
    if tags.is_empty() {
        table.remove("tags");
        return;
    }
    let same = table
        .get("tags")
        .and_then(Item::as_array)
        .is_some_and(|array| {
            array.len() == tags.len()
                && array
                    .iter()
                    .zip(tags)
                    .all(|(value, tag)| value.as_str() == Some(tag))
        });
    if !same {
        set_value(
            table,
            "tags",
            Value::Array(tags.iter().map(String::as_str).collect::<Array>()),
        );
    }
}

fn set_updated(table: &mut Table, date: LocalDate) {
    let Ok(datetime) = date.iso().parse::<toml_edit::Datetime>() else {
        log::debug!("snippets: the local date {} is not a TOML date", date.iso());
        return;
    };
    let same = table
        .get("updated")
        .and_then(Item::as_datetime)
        .is_some_and(|current| current.to_string() == datetime.to_string());
    if !same {
        set_value(table, "updated", Value::from(datetime));
    }
}

/// Writes the `[params.<name>]` tables: the ones that are gone are removed, the others
/// get their `default` and `description`.
fn set_params(table: &mut Table, params: &[Param]) {
    if params.is_empty() {
        table.remove("params");
        return;
    }
    let item = table.entry("params").or_insert(Item::None);
    if as_table(item).is_none() {
        let mut fresh = Table::new();
        fresh.set_implicit(true);
        *item = Item::Table(fresh);
    }
    let Some(group) = item.as_table_mut() else {
        return;
    };
    group.retain(|name, _| params.iter().any(|param| param.name == name));
    for param in params {
        let entry = group.entry(&param.name).or_insert(Item::None);
        if as_table(entry).is_none() {
            *entry = Item::Table(Table::new());
        }
        if let Some(fields) = entry.as_table_mut() {
            set_string(fields, "default", &param.default, false);
            set_string(fields, "description", &param.description, false);
        }
    }
}

/// The item as a real table, an inline table being turned into one.
fn as_table(item: &mut Item) -> Option<&mut Table> {
    if item.is_inline_table() {
        *item = Item::Table(std::mem::take(item).into_table().unwrap_or_default());
    }
    item.as_table_mut()
}

/// Sets `key` to `value`, keeping the comments around an existing key and its value.
fn set_value(table: &mut Table, key: &str, mut value: Value) {
    if let Some(existing) = table.get_mut(key) {
        if let Some(old) = existing.as_value() {
            *value.decor_mut() = old.decor().clone();
        }
        *existing = Item::Value(value);
    } else {
        table.insert(key, Item::Value(value));
    }
}

// Helpers shared by the operations.

fn checked_name<'a>(near: &Path, name: &'a str) -> Result<&'a str, ConfigError> {
    if is_valid_name(name) {
        Ok(name)
    } else {
        Err(refused(
            near,
            io::ErrorKind::InvalidInput,
            &format!("`{name}` is not a valid name"),
        ))
    }
}

/// `name` next to `path`.
fn sibling(path: &Path, name: impl AsRef<Path>) -> PathBuf {
    path.parent().unwrap_or_else(|| Path::new(".")).join(name)
}

fn stem(file: &Path) -> String {
    file.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_owned()
}

fn refuse_existing(path: &Path) -> Result<(), ConfigError> {
    if path.exists() {
        Err(refused(
            path,
            io::ErrorKind::AlreadyExists,
            "it already exists",
        ))
    } else {
        Ok(())
    }
}

fn refused(file: &Path, kind: io::ErrorKind, text: &str) -> ConfigError {
    write_error(file, &io::Error::new(kind, text))
}

fn taken(file: &Path, name: &str) -> ConfigError {
    refused(
        file,
        io::ErrorKind::AlreadyExists,
        &format!("a snippet named `{name}` already exists in this file"),
    )
}

fn missing(file: &Path, name: &str) -> ConfigError {
    refused(
        file,
        io::ErrorKind::NotFound,
        &format!("there is no snippet named `{name}` in this file"),
    )
}

/// Reads and parses `file`, which must exist: a hand edit made meanwhile is kept.
fn load(file: &Path) -> Result<ConfigEdit, ConfigError> {
    let text = fs::read_to_string(file).map_err(|error| {
        ConfigError::read(file.to_path_buf(), ConfigMsg::CannotRead(error.to_string()))
    })?;
    ConfigEdit::parse(&text, file)
}

fn store(file: &Path, edit: &ConfigEdit) -> Result<(), ConfigError> {
    write_atomic(file, edit.to_string()).map_err(|error| write_error(file, &error))
}

#[cfg(test)]
mod tests;
