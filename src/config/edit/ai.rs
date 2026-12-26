//! The changes the settings make to the `[ai.providers.<name>]` tables of `config.toml`,
//! keeping its comments.

use std::collections::BTreeMap;
use std::path::Path;

use toml_edit::Item;

use super::{ConfigEdit, default_file_text, write};
use crate::config::ai::is_provider_name;
use crate::config::error::{ConfigErrorKind, key_path};
use crate::config::{AiModel, AiPreview, AiProvider, CONFIG_FILE, ConfigError};
use crate::i18n::{ConfigMsg, ValueError};

/// One change to the providers of the assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiOp {
    /// Adds the provider `name`, or writes its keys over its table.
    Set {
        name: String,
        provider: Box<AiProvider>,
    },
    /// Removes the provider of this name, and `ai.provider` when it names it.
    Remove(String),
}

impl AiOp {
    /// Writes the change to the `config.toml` of `dir`, creating it when missing.
    pub fn write(&self, dir: &Path) -> Result<(), ConfigError> {
        write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
            self.apply(edit)
        })
    }

    fn apply(&self, edit: &mut ConfigEdit) -> Result<(), ConfigError> {
        match self {
            Self::Set { name, provider } => set(edit, name, provider),
            Self::Remove(name) => {
                edit.remove(&["ai", "providers", name]);
                let default = edit.value(&["ai", "provider"]);
                if default.and_then(toml_edit::Value::as_str) == Some(name) {
                    edit.remove(&["ai", "provider"]);
                }
                Ok(())
            }
        }
    }
}

fn set(edit: &mut ConfigEdit, name: &str, provider: &AiProvider) -> Result<(), ConfigError> {
    if !is_provider_name(name) {
        let path = key_path(&["ai", "providers", name]);
        return Err(ConfigError {
            file: edit.file.clone(),
            line: None,
            key: Some(path.clone()),
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::InvalidValue {
                path,
                reason: ValueError::ProviderName,
            }),
        });
    }
    let AiProvider {
        kind,
        model,
        base_url,
        api_key_env,
        command,
        auth,
        headers,
        secret_headers,
        preview,
        models,
    } = provider;
    // `auto` is the default: it is not written.
    let preview = (*preview != AiPreview::default()).then(|| preview.name());
    let keys = [
        ("type", Some(kind.name())),
        ("model", model.as_deref()),
        ("base_url", base_url.as_deref()),
        ("api_key_env", api_key_env.as_deref()),
        ("command", command.as_deref()),
        ("auth", auth.map(|auth| auth.name())),
        ("preview", preview),
    ];
    for (key, value) in keys {
        let path = ["ai", "providers", name, key];
        match value {
            Some(value) => edit.set(&path, value)?,
            None => edit.remove(&path),
        }
    }
    let path = ["ai", "providers", name, "secret_headers"];
    if secret_headers.is_empty() {
        edit.remove(&path);
    } else {
        let names: toml_edit::Array = secret_headers.iter().map(String::as_str).collect();
        edit.set(&path, names)?;
    }
    set_headers(edit, name, headers)?;
    set_models(edit, name, models);
    Ok(())
}

/// Writes the `[[ai.providers.<name>.models]]` tables. The one of a model kept stays as
/// written, with its comments.
fn set_models(edit: &mut ConfigEdit, name: &str, models: &[AiModel]) {
    let Some(provider) = ["ai", "providers", name]
        .iter()
        .try_fold(edit.document_mut().as_item_mut(), |item, key| {
            item.get_mut(key)
        })
    else {
        return;
    };
    let inline = provider.is_inline_table();
    let Some(provider) = provider.as_table_like_mut() else {
        return;
    };
    let written: Vec<toml_edit::Table> = match provider.get("models") {
        Some(Item::ArrayOfTables(tables)) => tables.iter().cloned().collect(),
        Some(Item::Value(toml_edit::Value::Array(array))) => array
            .iter()
            .filter_map(toml_edit::Value::as_inline_table)
            .map(|table| table.clone().into_table())
            .collect(),
        _ => Vec::new(),
    };
    let read = |table: &toml_edit::Table| AiModel {
        name: table
            .get("name")
            .and_then(Item::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned(),
        images: table.get("images").and_then(Item::as_bool) == Some(true),
    };
    if written.iter().map(read).eq(models.iter().cloned()) {
        return;
    }
    if models.is_empty() {
        provider.remove("models");
        return;
    }
    let tables = models.iter().map(|model| {
        let mut table = written
            .iter()
            .find(|table| read(table).name == model.name)
            .cloned()
            .unwrap_or_else(|| {
                let mut table = toml_edit::Table::new();
                table.insert("name", toml_edit::value(model.name.as_str()));
                table
            });
        if model.images {
            table.insert("images", toml_edit::value(true));
        } else {
            table.remove("images");
        }
        table
    });
    let item = if inline {
        let array: toml_edit::Array = tables.map(toml_edit::Table::into_inline_table).collect();
        toml_edit::value(array)
    } else {
        Item::ArrayOfTables(tables.collect())
    };
    provider.insert("models", item);
}

/// Writes the `headers` table key by key, so that its comments stay.
fn set_headers(
    edit: &mut ConfigEdit,
    name: &str,
    headers: &BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    let table = ["ai", "providers", name, "headers"];
    if headers.is_empty() {
        edit.remove(&table);
        return Ok(());
    }
    let written: Vec<String> = edit
        .keys(&table)
        .into_iter()
        .filter(|key| !headers.contains_key(key))
        .collect();
    for key in written {
        edit.remove(&["ai", "providers", name, "headers", &key]);
    }
    for (key, value) in headers {
        let path = ["ai", "providers", name, "headers", key];
        edit.set(&path, value.as_str())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
