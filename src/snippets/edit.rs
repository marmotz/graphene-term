//! Writes of the snippet editor of the settings tab: folders and files, then the snippets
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

/// Creates the file `<name>.toml` in `folder`, holding one snippet with an empty command,
/// named like the file.
pub fn create_file(folder: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    let file = folder.join(file_name(folder, name)?);
    refuse_existing(&file)?;
    fs::create_dir_all(folder).map_err(|error| write_error(&file, &error))?;
    write_atomic(&file, "command = \"\"\n").map_err(|error| write_error(&file, &error))?;
    Ok(file)
}

/// Renames the file `file` to `<name>.toml`, in the same folder. The snippet of a file in
/// the root form is named like its file unless it has a `name`, so it follows the rename.
pub fn rename_file(file: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    let target = sibling(file, file_name(file, name)?);
    refuse_existing(&target)?;
    fs::rename(file, &target).map_err(|error| write_error(file, &error))?;
    Ok(target)
}

/// Deletes the file `file`.
pub fn delete_file(file: &Path) -> Result<(), ConfigError> {
    fs::remove_file(file).map_err(|error| write_error(file, &error))
}

/// Adds `snippet` to `file`. A file in the root form becomes a `[[snippets]]` file: its
/// snippet is the first one and gets `name` = the name of the file when it had none.
/// `updated` is set to the local date.
pub fn add_snippet(file: &Path, snippet: &Snippet) -> Result<(), ConfigError> {
    save(file, None, snippet, clock::local_date())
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
        delete_file(file)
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

/// The shared body of [`add_snippet`] and [`update_snippet`]: `current` is the name of the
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

fn file_name(near: &Path, name: &str) -> Result<String, ConfigError> {
    Ok(format!("{}.{EXTENSION}", checked_name(near, name)?))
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
    write_atomic(file, &edit.to_string()).map_err(|error| write_error(file, &error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snippets::{Origin, file};

    const TODAY: LocalDate = LocalDate {
        year: 2026,
        month: 12,
        day: 9,
    };

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "graphene-snippets-edit-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn write(&self, relative: &str, text: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn snippet(name: &str, command: &str) -> Snippet {
        Snippet {
            name: name.into(),
            command: command.into(),
            description: String::new(),
            tags: Vec::new(),
            author: None,
            url: None,
            mail: None,
            updated: None,
            params: Vec::new(),
            origin: Origin::Global,
        }
    }

    fn param(name: &str, default: &str, description: &str) -> Param {
        Param {
            name: name.into(),
            default: default.into(),
            description: description.into(),
        }
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn parsed(path: &Path) -> file::Parsed {
        let parsed = file::parse(&read(path), &stem(path), &Origin::Global);
        assert_eq!(parsed.problems, Vec::new(), "{}", read(path));
        parsed
    }

    fn save_at(file: &Path, current: Option<&str>, snippet: &Snippet) -> Result<(), ConfigError> {
        save(file, current, snippet, Some(TODAY))
    }

    fn message(result: Result<impl std::fmt::Debug, ConfigError>) -> String {
        format!("{:?}", result.unwrap_err().detail)
    }

    #[test]
    fn names_cannot_hold_a_path() {
        assert!(is_valid_name("docker"));
        assert!(is_valid_name("my snippets"));
        for bad in ["", "  ", ".", "..", "a/b", "a\\b", "a\0b"] {
            assert!(!is_valid_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn folders_are_created_renamed_and_deleted() {
        let temp = Temp::new("folders");
        let created = create_folder(&temp.0.join("snippets"), "docker").unwrap();
        assert!(created.is_dir());

        let renamed = rename_folder(&created, "containers").unwrap();
        assert!(!created.exists());
        assert_eq!(renamed, temp.0.join("snippets/containers"));
        temp.write("snippets/containers/up.toml", "command = \"up\"\n");

        delete_folder(&renamed).unwrap();
        assert!(!renamed.exists());
    }

    #[test]
    fn a_folder_is_not_created_or_renamed_over_another_nor_with_a_bad_name() {
        let temp = Temp::new("folder-refused");
        let a = create_folder(&temp.0, "a").unwrap();
        create_folder(&temp.0, "b").unwrap();

        assert!(message(create_folder(&temp.0, "a")).contains("already exists"));
        assert!(message(rename_folder(&a, "b")).contains("already exists"));
        assert!(message(create_folder(&temp.0, "x/y")).contains("not a valid name"));
        assert!(message(rename_folder(&a, "..")).contains("not a valid name"));
        assert!(a.is_dir());
    }

    #[test]
    fn a_file_is_created_renamed_and_deleted() {
        let temp = Temp::new("files");
        let created = create_file(&temp.0.join("snippets"), "up").unwrap();
        assert_eq!(created, temp.0.join("snippets/up.toml"));
        let first = parsed(&created);
        assert_eq!(first.snippets.len(), 1);
        assert_eq!(first.snippets[0].name, "up");
        assert_eq!(first.snippets[0].command, "");

        let renamed = rename_file(&created, "down").unwrap();
        assert!(!created.exists());
        assert_eq!(parsed(&renamed).snippets[0].name, "down");

        delete_file(&renamed).unwrap();
        assert!(!renamed.exists());
    }

    #[test]
    fn a_file_is_not_created_or_renamed_over_another() {
        let temp = Temp::new("file-refused");
        let a = create_file(&temp.0, "a").unwrap();
        create_file(&temp.0, "b").unwrap();
        assert!(message(create_file(&temp.0, "a")).contains("already exists"));
        assert!(message(rename_file(&a, "b")).contains("already exists"));
        assert!(message(create_file(&temp.0, "")).contains("not a valid name"));
    }

    #[test]
    fn a_snippet_is_created_in_its_own_file_named_after_it() {
        let temp = Temp::new("create-snippet");
        let folder = temp.0.join("docker");
        let file = create_snippet_at(&folder, &snippet("up", "docker up"), Some(TODAY)).unwrap();
        assert_eq!(file, folder.join("up.toml"));
        assert!(!read(&file).contains("name"), "{}", read(&file));
        let parsed = parsed(&file);
        assert_eq!(parsed.snippets[0].name, "up");
        assert_eq!(parsed.snippets[0].command, "docker up");
    }

    #[test]
    fn a_created_snippet_gets_a_free_file_name_and_keeps_its_name() {
        let temp = Temp::new("create-collision");
        let one = create_snippet_at(&temp.0, &snippet("a/b", "x"), Some(TODAY)).unwrap();
        assert_eq!(one, temp.0.join("a-b.toml"));
        assert_eq!(parsed(&one).snippets[0].name, "a/b");
        let two = create_snippet_at(&temp.0, &snippet("a/b", "y"), Some(TODAY)).unwrap();
        let three = create_snippet_at(&temp.0, &snippet("a/b", "z"), Some(TODAY)).unwrap();
        assert_eq!(two, temp.0.join("a-b-2.toml"));
        assert_eq!(three, temp.0.join("a-b-3.toml"));
        assert_eq!(parsed(&three).snippets[0].name, "a/b");
        let dots = create_snippet_at(&temp.0, &snippet("..", "x"), Some(TODAY)).unwrap();
        assert_eq!(dots, temp.0.join("snippet.toml"));
        assert_eq!(parsed(&dots).snippets[0].name, "..");
        assert!(message(create_snippet_at(&temp.0, &snippet("  ", "x"), None)).contains("name"));
    }

    #[test]
    fn a_root_snippet_moves_with_its_comments_and_unknown_keys() {
        let temp = Temp::new("move-root");
        let source = temp.write(
            "a/up.toml",
            "# my comment\ncommand = \"up\" # trailing\nextra = 1\n[params.x]\ndefault = \"1\"\n",
        );
        let target = temp.0.join("b");
        let mut moved = snippet("up", "up");
        moved.params = vec![param("x", "1", "")];
        let file = move_snippet_at(&source, "up", &target, &moved, Some(TODAY)).unwrap();
        assert_eq!(file, target.join("up.toml"));
        assert!(!source.exists());
        let text = read(&file);
        assert!(text.contains("# my comment"), "{text}");
        assert!(text.contains("# trailing"), "{text}");
        assert!(text.contains("extra = 1"), "{text}");
        assert!(text.contains("[params.x]"), "{text}");
        let kept = file::parse(&text, &stem(&file), &Origin::Global);
        assert_eq!(kept.snippets[0].name, "up");
        assert_eq!(kept.snippets[0].params.len(), 1);
    }

    #[test]
    fn a_snippet_moves_out_of_an_array_file_and_the_others_stay() {
        let temp = Temp::new("move-array");
        let source = temp.write(
            "a/many.toml",
            "[[snippets]]\nname = \"one\"\ncommand = \"1\"\n\n# second\n[[snippets]]\nname = \"two\"\ncommand = \"2\"\nextra = true\n",
        );
        let target = temp.0.join("b");
        let file =
            move_snippet_at(&source, "two", &target, &snippet("two", "2"), Some(TODAY)).unwrap();
        let text = read(&file);
        assert!(text.contains("extra = true"), "{text}");
        assert!(!text.contains("snippets"), "{text}");
        let moved = file::parse(&text, &stem(&file), &Origin::Global);
        assert_eq!(moved.snippets[0].name, "two");
        let rest = parsed(&source);
        assert_eq!(rest.snippets.len(), 1);
        assert_eq!(rest.snippets[0].name, "one");
    }

    #[test]
    fn a_single_snippet_array_file_moves_whole_and_a_taken_file_name_gets_a_suffix() {
        let temp = Temp::new("move-whole");
        let source = temp.write(
            "a/x.toml",
            "# top\n[[snippets]]\nname = \"up\"\ncommand = \"1\"\n",
        );
        temp.write("b/up.toml", "command = \"other\"\n");
        let file = move_snippet_at(
            &source,
            "up",
            &temp.0.join("b"),
            &snippet("up", "1"),
            Some(TODAY),
        )
        .unwrap();
        assert_eq!(file, temp.0.join("b/up-2.toml"));
        assert!(
            read(&file).starts_with("# top\n[[snippets]]"),
            "{}",
            read(&file)
        );
        assert_eq!(parsed(&file).snippets[0].name, "up");
        assert!(!source.exists());
        assert_eq!(read(&temp.0.join("b/up.toml")), "command = \"other\"\n");
    }

    #[test]
    fn moving_a_missing_snippet_changes_nothing() {
        let temp = Temp::new("move-missing");
        let source = temp.write("a/up.toml", "command = \"up\"\n");
        let target = temp.0.join("b");
        assert!(
            message(move_snippet_at(
                &source,
                "nope",
                &target,
                &snippet("nope", "x"),
                None
            ))
            .contains("no snippet")
        );
        assert!(source.exists());
        assert!(!target.exists());
    }

    #[test]
    fn a_folder_moves_into_another_but_not_over_one_nor_into_itself() {
        let temp = Temp::new("move-folder");
        let docker = temp.0.join("docker");
        temp.write("docker/compose/up.toml", "command = \"up\"\n");
        temp.write("vcs/docker/x.toml", "command = \"x\"\n");
        let vcs = temp.0.join("vcs");
        let ops = temp.0.join("ops");
        fs::create_dir_all(&ops).unwrap();

        assert!(message(move_folder(&docker, &vcs)).contains("already exists"));
        assert!(message(move_folder(&docker, &docker)).contains("itself"));
        assert!(message(move_folder(&docker, &docker.join("compose"))).contains("itself"));
        assert!(docker.is_dir());

        let moved = move_folder(&docker, &ops).unwrap();
        assert_eq!(moved, ops.join("docker"));
        assert!(!docker.exists());
        assert!(ops.join("docker/compose/up.toml").is_file());
    }

    #[test]
    fn updating_a_root_snippet_keeps_its_comments_and_stamps_the_date() {
        let temp = Temp::new("update-root");
        let file = temp.write(
            "up.toml",
            "# Start the stack.\ncommand = 'docker compose up'   # the command\ndescription = \"Up\"\n\n# tail comment\n",
        );
        let mut changed = snippet("up", "docker compose up -d");
        changed.description = "Up".into();
        save_at(&file, Some("up"), &changed).unwrap();

        let text = read(&file);
        assert!(text.starts_with("# Start the stack.\ncommand = \"docker compose up -d\""));
        assert!(text.contains("   # the command"));
        assert!(text.contains("description = \"Up\"\n"));
        assert!(text.contains("updated = 2026-12-09"));
        assert!(text.ends_with("# tail comment\n"));
        assert!(!text.contains("name ="));
        let snippets = parsed(&file).snippets;
        assert_eq!(snippets[0].name, "up");
        assert_eq!(snippets[0].command, "docker compose up -d");
        assert_eq!(snippets[0].updated.unwrap().to_string(), "2026-12-09");
    }

    #[test]
    fn a_value_that_does_not_change_keeps_its_quotes() {
        let temp = Temp::new("same-quotes");
        let file = temp.write("up.toml", "command = 'echo \"hi\"'\n");
        save_at(&file, Some("up"), &snippet("up", "echo \"hi\"")).unwrap();
        assert!(read(&file).starts_with("command = 'echo \"hi\"'\n"));
    }

    #[test]
    fn the_updated_date_is_replaced_at_every_save() {
        let temp = Temp::new("updated");
        let file = temp.write("up.toml", "command = \"up\"\nupdated = 2020-01-02  # old\n");
        save_at(&file, Some("up"), &snippet("up", "up")).unwrap();
        let text = read(&file);
        assert!(text.contains("updated = 2026-12-09  # old"), "{text}");
        assert!(!text.contains("2020"));
    }

    #[test]
    fn without_a_known_date_updated_is_left_alone() {
        let temp = Temp::new("no-date");
        let file = temp.write("up.toml", "command = \"up\"\nupdated = 2020-01-02\n");
        save(&file, Some("up"), &snippet("up", "up -d"), None).unwrap();
        assert!(read(&file).contains("updated = 2020-01-02"));
    }

    #[test]
    fn renaming_a_root_snippet_writes_its_name() {
        let temp = Temp::new("rename-root");
        let file = temp.write("up.toml", "command = \"up\"\n");
        save_at(&file, Some("up"), &snippet("start", "up")).unwrap();
        let snippets = parsed(&file).snippets;
        assert_eq!(snippets[0].name, "start");
        assert!(read(&file).contains("name = \"start\""));
    }

    #[test]
    fn a_multi_line_command_is_written_as_a_multi_line_string() {
        let temp = Temp::new("multiline");
        let file = temp.write("up.toml", "command = \"up\"\n");
        save_at(&file, Some("up"), &snippet("up", "cd app\nmake up\n")).unwrap();
        let text = read(&file);
        assert!(text.contains("\"\"\""), "{text}");
        assert_eq!(parsed(&file).snippets[0].command, "cd app\nmake up\n");
    }

    #[test]
    fn the_optional_keys_are_written_and_removed() {
        let temp = Temp::new("optional");
        let file = temp.write(
            "up.toml",
            "command = \"up\"\ndescription = \"old\"\ntags = [\"a\"]\nauthor = \"me\"\n",
        );
        let mut changed = snippet("up", "up");
        changed.tags = vec!["x".into(), "y".into()];
        changed.url = Some("https://example.org".into());
        changed.mail = Some("me@example.org".into());
        save_at(&file, Some("up"), &changed).unwrap();

        let text = read(&file);
        assert!(!text.contains("description"));
        assert!(!text.contains("author"));
        let saved = &parsed(&file).snippets[0];
        assert_eq!(saved.tags, ["x", "y"]);
        assert_eq!(saved.url.as_deref(), Some("https://example.org"));
        assert_eq!(saved.mail.as_deref(), Some("me@example.org"));
        assert_eq!(saved.author, None);
    }

    #[test]
    fn the_parameters_are_written_updated_and_removed() {
        let temp = Temp::new("params");
        let file = temp.write(
            "co.toml",
            "command = \"git checkout {{branch}} {{old}}\"\n\n# the branch\n[params.branch]\ndefault = \"main\"  # usual\ndescription = \"Branch\"\n\n[params.old]\ndefault = \"x\"\n",
        );
        let mut changed = snippet("co", "git checkout {{branch}} {{new}}");
        changed.params = vec![
            param("branch", "develop", "Branch"),
            param("new", "", "A new one"),
        ];
        save_at(&file, Some("co"), &changed).unwrap();

        let text = read(&file);
        assert!(text.contains("# the branch\n[params.branch]"), "{text}");
        assert!(text.contains("default = \"develop\"  # usual"), "{text}");
        assert!(!text.contains("old"), "{text}");
        let saved = &parsed(&file).snippets[0];
        assert_eq!(
            saved.params,
            [
                param("branch", "develop", "Branch"),
                param("new", "", "A new one")
            ]
        );

        changed.params.clear();
        save_at(&file, Some("co"), &changed).unwrap();
        assert!(!read(&file).contains("params"));
    }

    #[test]
    fn adding_to_a_root_file_turns_it_into_snippets_tables() {
        let temp = Temp::new("add-root");
        let file = temp.write(
            "docker.toml",
            "# Containers.\ncommand = \"docker ps\"  # list\ntags = [\"docker\"]\n\n[params.all]\ndefault = \"-a\"\n",
        );
        let mut second = snippet("images", "docker images");
        second.description = "Images".into();
        add_snippet_at(&file, &second);

        let text = read(&file);
        assert!(text.contains("# Containers.\n[[snippets]]"), "{text}");
        assert!(
            text.contains("name = \"docker\"\ncommand = \"docker ps\"  # list"),
            "{text}"
        );
        assert!(text.contains("[snippets.params.all]"), "{text}");
        assert!(text.contains("updated = 2026-12-09"));
        let snippets = parsed(&file).snippets;
        assert_eq!(
            snippets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["docker", "images"]
        );
        assert_eq!(snippets[0].tags, ["docker"]);
        assert_eq!(snippets[0].params, [param("all", "-a", "")]);
        assert_eq!(snippets[1].description, "Images");
    }

    fn add_snippet_at(file: &Path, snippet: &Snippet) {
        save_at(file, None, snippet).unwrap();
    }

    #[test]
    fn a_root_name_given_in_the_file_is_kept_when_adding() {
        let temp = Temp::new("add-named");
        let file = temp.write("f.toml", "name = \"first\"\ncommand = \"a\"\n");
        add_snippet_at(&file, &snippet("second", "b"));
        let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["first", "second"]);
        assert_eq!(read(&file).matches("name =").count(), 2);
    }

    #[test]
    fn adding_to_a_snippets_file_keeps_the_other_snippets_as_they_are() {
        let temp = Temp::new("add-array");
        let original = "# my snippets\n\n[[snippets]]\nname = 'a'   # first\ncommand = 'echo a'\n";
        let file = temp.write("f.toml", original);
        add_snippet_at(&file, &snippet("b", "echo b"));

        let text = read(&file);
        assert!(text.starts_with(original), "{text}");
        let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn updating_one_snippet_of_a_file_leaves_the_others_untouched() {
        let temp = Temp::new("update-array");
        let file = temp.write(
            "f.toml",
            "[[snippets]]\nname = \"a\"\ncommand = 'echo a'  # a\n\n[[snippets]]\nname = \"b\"\ncommand = \"echo b\"\n",
        );
        let mut changed = snippet("b", "echo bb");
        changed.tags = vec!["t".into()];
        save_at(&file, Some("b"), &changed).unwrap();

        let text = read(&file);
        assert!(text.contains("command = 'echo a'  # a"), "{text}");
        assert!(!text.contains("2026-12-09\n\n[[snippets]]"));
        let snippets = parsed(&file).snippets;
        assert_eq!(snippets[0].updated, None);
        assert_eq!(snippets[1].command, "echo bb");
        assert!(snippets[1].updated.is_some());
    }

    #[test]
    fn renaming_a_snippet_of_a_file_refuses_a_taken_name() {
        let temp = Temp::new("rename-array");
        let file = temp.write(
            "f.toml",
            "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n\n[[snippets]]\nname = \"b\"\ncommand = \"b\"\n",
        );
        assert!(message(save_at(&file, Some("b"), &snippet("a", "b"))).contains("already exists"));
        save_at(&file, Some("b"), &snippet("c", "b")).unwrap();
        let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["a", "c"]);
    }

    #[test]
    fn a_name_already_in_the_file_cannot_be_added() {
        let temp = Temp::new("add-taken");
        let root = temp.write("r.toml", "command = \"a\"\n");
        assert!(message(save_at(&root, None, &snippet("r", "b"))).contains("already exists"));
        assert_eq!(read(&root), "command = \"a\"\n");

        let array = temp.write("f.toml", "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n");
        assert!(message(save_at(&array, None, &snippet("a", "b"))).contains("already exists"));
    }

    #[test]
    fn a_missing_snippet_is_refused() {
        let temp = Temp::new("missing");
        let root = temp.write("r.toml", "command = \"a\"\n");
        let array = temp.write("f.toml", "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n");
        for file in [&root, &array] {
            assert!(
                message(save_at(file, Some("nope"), &snippet("x", "x"))).contains("no snippet")
            );
            assert!(message(delete_snippet(file, "nope")).contains("no snippet"));
            assert!(file.exists());
        }
    }

    #[test]
    fn a_snippet_without_a_name_is_refused() {
        let temp = Temp::new("no-name");
        let file = temp.write("r.toml", "command = \"a\"\n");
        assert!(message(save_at(&file, None, &snippet("  ", "x"))).contains("needs a name"));
    }

    #[test]
    fn deleting_a_snippet_keeps_the_others_and_their_comments() {
        let temp = Temp::new("delete-array");
        let file = temp.write(
            "f.toml",
            "[[snippets]]\nname = \"a\"\ncommand = \"a\"  # keep\n\n[[snippets]]\nname = \"b\"\ncommand = \"b\"\n",
        );
        delete_snippet(&file, "b").unwrap();
        let text = read(&file);
        assert!(text.contains("command = \"a\"  # keep"));
        assert!(!text.contains("\"b\""));
        assert_eq!(parsed(&file).snippets.len(), 1);
    }

    #[test]
    fn deleting_the_last_snippet_deletes_the_file() {
        let temp = Temp::new("delete-last");
        let array = temp.write("f.toml", "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n");
        delete_snippet(&array, "a").unwrap();
        assert!(!array.exists());

        let root = temp.write("r.toml", "command = \"a\"\n");
        delete_snippet(&root, "r").unwrap();
        assert!(!root.exists());
    }

    #[test]
    fn a_file_that_mixes_the_two_forms_is_refused_untouched() {
        let temp = Temp::new("mixed");
        let text = "command = \"a\"\n\n[[snippets]]\nname = \"b\"\ncommand = \"b\"\n";
        let file = temp.write("m.toml", text);
        assert!(message(save_at(&file, None, &snippet("c", "c"))).contains("cannot be mixed"));
        assert_eq!(read(&file), text);
    }

    #[test]
    fn an_invalid_file_is_refused_untouched() {
        let temp = Temp::new("invalid");
        let file = temp.write("bad.toml", "command = \n");
        let error = save_at(&file, None, &snippet("c", "c")).unwrap_err();
        assert_eq!(error.kind, crate::config::ConfigErrorKind::Syntax);
        assert_eq!(read(&file), "command = \n");
    }

    #[test]
    fn a_snippets_key_that_is_not_an_array_of_tables_is_refused() {
        let temp = Temp::new("not-array");
        let file = temp.write("n.toml", "snippets = \"a\"\n");
        assert!(message(save_at(&file, None, &snippet("c", "c"))).contains("array of tables"));
        assert_eq!(read(&file), "snippets = \"a\"\n");
    }

    #[test]
    fn an_inline_array_of_tables_is_edited_too() {
        let temp = Temp::new("inline");
        let file = temp.write("i.toml", "snippets = [{ name = \"a\", command = \"a\" }]\n");
        add_snippet_at(&file, &snippet("b", "b"));
        let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn a_missing_file_is_a_read_error() {
        let temp = Temp::new("no-file");
        let error = save_at(&temp.0.join("none.toml"), None, &snippet("a", "a")).unwrap_err();
        assert_eq!(error.kind, crate::config::ConfigErrorKind::Read);
    }

    #[test]
    fn the_public_operations_stamp_the_local_date() {
        let temp = Temp::new("public");
        let file = temp.write("f.toml", "command = \"a\"\n");
        add_snippet(&file, &snippet("b", "b")).unwrap();
        update_snippet(&file, "f", &snippet("f", "aa")).unwrap();
        let snippets = parsed(&file).snippets;
        assert!(snippets.iter().all(|s| s.updated.is_some()));
        delete_snippet(&file, "b").unwrap();
        assert_eq!(parsed(&file).snippets.len(), 1);
    }
}
