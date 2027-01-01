//! Text-preserving edits of `config.toml`: completion of missing options, cleanup of
//! unknown keys, and single-key writes from the settings window ([`ConfigEdit`]).

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use crate::config::{ConfigError, ConfigErrorKind, DEFAULT_CONFIG, KEYBINDINGS_FILE, key_path};
use crate::i18n::ConfigMsg;
use crate::input::keybindings::{Launch, SWITCH_MODE_PREFIX};
use crate::input::platform::Platform;
use crate::platform::atomic_file::write_atomic;

pub mod ai;
mod completion;
pub mod layouts;
mod migration;
pub mod profiles;
mod prune;
pub mod triggers;
pub mod unknown;
use self::completion::OptionLine;
pub(crate) use self::completion::{
    complete_defaults, complete_keybindings_defaults, default_file_text, default_keybindings_text,
};
pub(crate) use self::migration::{migrate_keybindings, migrate_restore_session};
pub(crate) use self::prune::prune_config;

fn option_lines() -> Vec<OptionLine> {
    let mut options = Vec::new();
    let mut section = None;
    let mut documentation = Vec::new();
    for line in DEFAULT_CONFIG.lines() {
        let trimmed = line.trim_start();
        let Some(body) = comment_body(line) else {
            if trimmed.starts_with('#') || trimmed.is_empty() {
                documentation.clear();
            }
            continue;
        };
        if let Some(header) = table_header(body) {
            section = Some(header.to_owned());
            documentation.clear();
            continue;
        }
        if let Some(keys) = commented_keys(section.as_deref(), body) {
            for key in keys {
                options.push(OptionLine {
                    section: section.clone(),
                    key,
                    line: body.to_owned(),
                    documentation: std::mem::take(&mut documentation),
                });
            }
        } else if trimmed.starts_with("##") {
            documentation.push(body.to_owned());
        } else {
            documentation.clear();
        }
    }
    options
}

/// One commented line per default shortcut of `platform`, in the `[keybindings]` table.
fn keybinding_option_lines(platform: Platform) -> Vec<OptionLine> {
    crate::input::keybindings::defaults(platform)
        .map(|(key, action)| OptionLine {
            section: Some("keybindings".to_owned()),
            key: key.to_owned(),
            line: format!("{key:?} = {:?}", action.id()),
            documentation: Vec::new(),
        })
        .collect()
}

fn commented_options(text: &str) -> HashSet<(Option<String>, String)> {
    let mut options = HashSet::new();
    let mut section = None;
    for line in text.lines() {
        if let Some(body) = comment_body(line) {
            if let Some(header) = table_header(body) {
                section = Some(header.to_owned());
                continue;
            }
            if let Some(keys) = commented_keys(section.as_deref(), body) {
                options.extend(keys.into_iter().map(|key| (section.clone(), key)));
            }
        } else if let Some(header) = table_header(line.trim()) {
            section = Some(header.to_owned());
        }
    }
    options
}

fn commented_keys(section: Option<&str>, body: &str) -> Option<Vec<String>> {
    let source = match section {
        Some(section) => format!("[{section}]\n{body}\n"),
        None => format!("{body}\n"),
    };
    let value = toml::from_str::<toml::Value>(&source).ok()?;
    let table = section
        .into_iter()
        .flat_map(|section| section.split('.'))
        .try_fold(&value, |table, segment| table.get(segment))?
        .as_table()?;
    Some(table.keys().cloned().collect())
}

/// The item holding `section`, whose dots separate nested tables (`a.b`): a table, an
/// inline table, or any other value set in its place.
fn section_item<'a>(table: &'a toml_edit::Table, section: &str) -> Option<&'a toml_edit::Item> {
    let mut segments = section.split('.');
    let root = table.get(segments.next()?)?;
    segments.try_fold(root, |item, segment| item.as_table_like()?.get(segment))
}

/// Returns the body of a single- or multi-hash TOML comment.
fn comment_body(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let body = trimmed
        .strip_prefix('#')?
        .trim_start_matches('#')
        .trim_start();
    if body.is_empty() { None } else { Some(body) }
}

fn table_header(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.starts_with("[[") || !line.starts_with('[') {
        return None;
    }
    let end = line.find(']')?;
    let tail = line[end + 1..].trim();
    if !tail.is_empty() && !tail.starts_with('#') {
        return None;
    }
    let section = line[1..end].trim();
    if section.is_empty() {
        None
    } else {
        Some(section.trim_matches(['"', '\'']))
    }
}

/// A `config.toml` document edited key by key, keeping comments, whitespace and key
/// order: only the edited items change.
#[derive(Debug, Clone)]
pub(crate) struct ConfigEdit {
    document: DocumentMut,
    file: PathBuf,
}

impl ConfigEdit {
    /// Parses `text`, the contents of `file`. Invalid TOML is a
    /// [`ConfigErrorKind::Syntax`] error.
    pub(crate) fn parse(text: &str, file: &Path) -> Result<Self, ConfigError> {
        match text.parse::<DocumentMut>() {
            Ok(document) => Ok(Self {
                document,
                file: file.to_path_buf(),
            }),
            Err(error) => Err(ConfigError {
                file: file.to_path_buf(),
                line: error.span().map(|span| line_of(text, span.start)),
                key: None,
                kind: ConfigErrorKind::Syntax,
                detail: Box::new(ConfigMsg::Syntax(error.message().trim_end().to_owned())),
            }),
        }
    }

    /// Sets the key at `path` (`["font", "size"]`, `["keybindings", "Ctrl+X"]`) to
    /// `value`. A missing section table is created at the end of the document, after the
    /// commented defaults; an existing key keeps its comments. A segment of `path` that
    /// holds a value instead of a table is an [`ConfigErrorKind::InvalidValue`] error.
    pub(crate) fn set(
        &mut self,
        path: &[&str],
        value: impl Into<toml_edit::Value>,
    ) -> Result<(), ConfigError> {
        #[expect(
            clippy::expect_used,
            reason = "the callers give the path of a key, never an empty one"
        )]
        let (key, parents) = path.split_last().expect("a key path is never empty");
        let table = self.table_at(parents)?;

        let mut value = value.into();
        if let Some(existing) = table.get_mut(key).and_then(toml_edit::Item::as_value_mut) {
            *value.decor_mut() = existing.decor().clone();
            *existing = value;
        } else {
            table.insert(key, toml_edit::Item::Value(value));
        }
        Ok(())
    }

    /// Creates the table at `path` (`["modes", "git"]`) when it is missing.
    pub(crate) fn add_table(&mut self, path: &[&str]) -> Result<(), ConfigError> {
        self.table_at(path).map(|_| ())
    }

    /// The table at `path`, created with its parents when missing.
    fn table_at(&mut self, path: &[&str]) -> Result<&mut dyn toml_edit::TableLike, ConfigError> {
        let file = self.file.clone();
        let not_a_table = |end: usize| {
            let name = key_path(&path[..end]);
            ConfigError {
                file: file.clone(),
                line: None,
                key: Some(name.clone()),
                kind: ConfigErrorKind::InvalidValue,
                detail: Box::new(ConfigMsg::MustBeTable(name.to_owned())),
            }
        };

        // A new section is appended after everything, so the trailing commented defaults
        // stay above: they become the comments of the first header it writes.
        let mut trailing = match path.first() {
            Some(section) if !self.document.contains_key(section) => {
                let trailing = self.document.trailing().as_str().unwrap_or_default();
                let trailing = trailing.to_owned();
                self.document.set_trailing("");
                trailing
            }
            _ => String::new(),
        };

        let mut table: &mut dyn toml_edit::TableLike = self.document.as_table_mut();
        for (index, segment) in path.iter().enumerate() {
            if !table.contains_key(segment) {
                let mut new = toml_edit::Table::new();
                if index + 1 < path.len() {
                    // `[modes.git]` alone, without an empty `[modes]`.
                    new.set_implicit(index > 0 || *segment == "modes");
                }
                if !new.is_implicit() && !trailing.is_empty() {
                    new.decor_mut().set_prefix(std::mem::take(&mut trailing));
                }
                table.insert(segment, toml_edit::Item::Table(new));
            }
            table = table
                .get_mut(segment)
                .and_then(toml_edit::Item::as_table_like_mut)
                .ok_or_else(|| not_a_table(index + 1))?;
        }
        Ok(table)
    }

    /// Renames the mode `from` to `to`, and points the `switch_mode:<from>` values of
    /// every entry to it.
    pub(crate) fn rename_mode(&mut self, from: &str, to: &str) {
        if let Some(modes) = self
            .document
            .get_mut("modes")
            .and_then(toml_edit::Item::as_table_like_mut)
            && let Some(table) = modes.remove(from)
        {
            modes.insert(to, table);
        }
        let old = format!("{SWITCH_MODE_PREFIX}{from}");
        let new = format!("{SWITCH_MODE_PREFIX}{to}");
        let retarget = |item: &mut toml_edit::Item| {
            let Some(value) = item.as_value_mut() else {
                return;
            };
            let Some(rest) = value.as_str().and_then(|text| text.strip_prefix(&old)) else {
                return;
            };
            // Not another mode whose name starts alike.
            if !(rest.is_empty() || rest.starts_with(',')) {
                return;
            }
            let decor = value.decor().clone();
            *value = format!("{new}{rest}").into();
            *value.decor_mut() = decor;
        };
        let retarget_table = |item: &mut toml_edit::Item| {
            if let Some(table) = item.as_table_like_mut() {
                for (_, item) in table.iter_mut() {
                    retarget(item);
                }
            }
        };
        if let Some(keybindings) = self.document.get_mut("keybindings") {
            retarget_table(keybindings);
        }
        if let Some(modes) = self
            .document
            .get_mut("modes")
            .and_then(toml_edit::Item::as_table_like_mut)
        {
            for (_, mode) in modes.iter_mut() {
                retarget_table(mode);
            }
        }
    }

    /// The document itself, for the edits that [`ConfigEdit::set`] cannot express (the
    /// snippet files, with their arrays of tables).
    pub(crate) fn document_mut(&mut self) -> &mut DocumentMut {
        &mut self.document
    }

    /// The value of the key at `path`, `None` when it is missing or holds a table.
    pub(crate) fn value(&self, path: &[&str]) -> Option<&toml_edit::Value> {
        let (key, parents) = path.split_last()?;
        let mut table: &dyn toml_edit::TableLike = self.document.as_table();
        for parent in parents {
            table = table.get(parent)?.as_table_like()?;
        }
        table.get(key)?.as_value()
    }

    /// The keys of the table at `path`, none when there is no such table.
    pub(crate) fn keys(&self, path: &[&str]) -> Vec<String> {
        let mut table: &dyn toml_edit::TableLike = self.document.as_table();
        for segment in path {
            match table.get(segment).and_then(toml_edit::Item::as_table_like) {
                Some(child) => table = child,
                None => return Vec::new(),
            }
        }
        table.iter().map(|(key, _)| key.to_owned()).collect()
    }

    /// Removes the key at `path`, if present, and keeps the comments above it. An emptied
    /// `[keybindings]` table that holds no comment is removed too.
    pub(crate) fn remove(&mut self, path: &[&str]) {
        #[expect(
            clippy::expect_used,
            reason = "the callers give the path of a key, never an empty one"
        )]
        let (key, parents) = path.split_last().expect("a key path is never empty");
        if let Some(document) = without_key_lines(&self.document.to_string(), parents, key) {
            self.document = document;
        }
        let mut table: &mut dyn toml_edit::TableLike = self.document.as_table_mut();
        for parent in parents {
            match table
                .get_mut(parent)
                .and_then(toml_edit::Item::as_table_like_mut)
            {
                Some(child) => table = child,
                None => return,
            }
        }
        let removed = table.remove(key);
        // The comments above a removed table (the commented defaults) are kept.
        if let Some(comments) = removed
            .as_ref()
            .and_then(toml_edit::Item::as_table)
            .filter(|table| has_comment(table.decor()))
            .and_then(|table| table.decor().prefix())
            .and_then(toml_edit::RawString::as_str)
        {
            let trailing = self.document.trailing().as_str().unwrap_or_default();
            let trailing = format!("{comments}{trailing}");
            self.document.set_trailing(trailing);
        }

        if parents == ["keybindings"]
            && let Some(keybindings) = self
                .document
                .get("keybindings")
                .and_then(toml_edit::Item::as_table)
            && keybindings.is_empty()
            && !has_comment(keybindings.decor())
        {
            self.document.remove("keybindings");
        }
    }
}

/// `text` without the lines of the key `key` of the table at `parents`, when comments are
/// above it: dropping the key from the document would lose them, as they belong to it.
/// Left in place, they end up above the next key, or at the end of the table. `None` when
/// there is no such comment or the key does not have its lines to itself (inline table).
fn without_key_lines(text: &str, parents: &[&str], key: &str) -> Option<DocumentMut> {
    // `None` leaves the removal to the caller, which reports nothing either.
    let document = toml_edit::Document::parse(text).ok()?;
    let mut table: &dyn toml_edit::TableLike = document.as_table();
    for parent in parents {
        table = table.get(parent)?.as_table_like()?;
    }
    let (key, item) = table.get_key_value(key)?;
    let above = key.leaf_decor().prefix()?.span()?;
    if !item.is_value() || !text.get(above)?.contains('#') {
        return None;
    }
    let (start, end) = (key.span()?.start, item.span()?.end);
    let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let line_end = text[end..]
        .find('\n')
        .map_or(text.len(), |index| end + index + 1);
    // Only indentation or the first segments of a dotted key before, only a comment after.
    let before = text[line_start..start].trim();
    let after = text[end..line_end].trim();
    if !(before.is_empty() || before.ends_with('.'))
        || !(after.is_empty() || after.starts_with('#'))
    {
        return None;
    }
    [&text[..line_start], &text[line_end..]]
        .concat()
        .parse()
        .ok()
}

impl std::fmt::Display for ConfigEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.document.fmt(f)
    }
}

/// Applies `change` to `file`: the file is read again first so hand edits made meanwhile
/// are kept (a missing file starts from `default_text`: [`default_file_text`] for
/// `config.toml`, [`default_keybindings_text`] for `keybindings.toml`), then written next
/// to it and renamed over it, which the watcher sees as one change.
pub(crate) fn write(
    file: &Path,
    default_text: fn() -> String,
    change: impl FnOnce(&mut ConfigEdit) -> Result<(), ConfigError>,
) -> Result<(), ConfigError> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => default_text(),
        Err(error) => return Err(read_error(file, &error)),
    };
    write_text(file, &text, change)
}

/// Like [`write`], for a file that must already exist (a theme file): a missing file is a
/// [`ConfigErrorKind::Read`] error instead of a new file.
pub(crate) fn write_existing(
    file: &Path,
    change: impl FnOnce(&mut ConfigEdit) -> Result<(), ConfigError>,
) -> Result<(), ConfigError> {
    let text = fs::read_to_string(file).map_err(|error| read_error(file, &error))?;
    write_text(file, &text, change)
}

fn write_text(
    file: &Path,
    text: &str,
    change: impl FnOnce(&mut ConfigEdit) -> Result<(), ConfigError>,
) -> Result<(), ConfigError> {
    let mut edit = ConfigEdit::parse(text, file)?;
    change(&mut edit)?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|error| write_error(file, &error))?;
    }
    write_atomic(file, edit.to_string()).map_err(|error| write_error(file, &error))
}

/// Writes `text` to the new file `file`; an existing file is never overwritten.
fn create(file: &Path, text: &str) -> Result<(), ConfigError> {
    let result = (|| {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::File::create_new(file)?.write_all(text.as_bytes())
    })();
    result.map_err(|error| write_error(file, &error))
}

/// Renames the file `source` to `target`; an existing `target` is never overwritten.
fn rename_file(source: &Path, target: &Path) -> Result<(), ConfigError> {
    if target.exists() {
        return Err(write_error(
            target,
            &io::Error::from(io::ErrorKind::AlreadyExists),
        ));
    }
    fs::rename(source, target).map_err(|error| write_error(source, &error))
}

/// Points the entries of `keybindings.toml` running one of the `from` launches to the
/// matching `to` one.
pub(crate) fn rename_shortcuts(
    dir: &Path,
    renames: &[(Launch, Launch)],
) -> Result<(), ConfigError> {
    let file = dir.join(KEYBINDINGS_FILE);
    // A missing or faulty file has no shortcut; its errors are reported by the load.
    let Some(mut edit) = fs::read_to_string(&file)
        .ok()
        .and_then(|text| ConfigEdit::parse(&text, &file).ok())
    else {
        return Ok(());
    };
    let renames: Vec<(String, String)> = renames
        .iter()
        .map(|(from, to)| (from.id(), to.id()))
        .collect();
    let changes: Vec<(String, String)> = edit
        .document_mut()
        .get("keybindings")
        .and_then(toml_edit::Item::as_table_like)
        .map(|table| {
            table
                .iter()
                .filter_map(|(key, item)| {
                    let (_, new) = renames.iter().find(|(old, _)| item.as_str() == Some(old))?;
                    Some((key.to_owned(), new.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
    if changes.is_empty() {
        return Ok(());
    }
    write(&file, default_keybindings_text, |edit| {
        for (key, new) in &changes {
            edit.set(&["keybindings", key], new.as_str())?;
        }
        Ok(())
    })
}

fn read_error(file: &Path, error: &io::Error) -> ConfigError {
    ConfigError::read(file.to_path_buf(), ConfigMsg::CannotRead(error.to_string()))
}

pub(crate) fn write_error(file: &Path, error: &io::Error) -> ConfigError {
    ConfigError {
        file: file.to_path_buf(),
        line: None,
        key: None,
        kind: ConfigErrorKind::Write,
        detail: Box::new(ConfigMsg::CannotWrite(error.to_string())),
    }
}

fn has_comment(decor: &toml_edit::Decor) -> bool {
    [decor.prefix(), decor.suffix()]
        .into_iter()
        .flatten()
        .any(|raw| raw.as_str().is_some_and(|text| text.contains('#')))
}

/// 1-based line of the byte `offset` in `text`.
fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()[..offset.min(text.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

#[cfg(test)]
mod tests;
