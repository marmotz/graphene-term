//! Reading of one snippet file (pure: the text comes in).
//!
//! A file holds one snippet, with its keys at the root, or several, as `[[snippets]]`
//! tables. The two forms cannot be mixed. In the root form the name is the one of the
//! file, unless `name` is given; in the `[[snippets]]` form `name` is required and a
//! snippet without one is ignored.

use std::fmt;

use toml::Table;
use toml::Value;
use toml::value::Datetime;

use super::{Origin, Param, Snippet, template};

/// A problem found in a file. Errors drop the snippet (or the whole file), warnings
/// leave it readable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The file is not valid TOML. Drops the file.
    Syntax(String),
    /// `command` at the root and `[[snippets]]` together. Drops the file.
    Mixed,
    /// `snippets` is not an array of tables. Drops the file.
    NotATableArray,
    /// A snippet of a `[[snippets]]` file has no usable `name`: it is ignored.
    MissingName { index: usize },
    /// The snippet has no `command` string: it is ignored.
    MissingCommand { snippet: String },
    /// A key of the wrong type, or an invalid parameter: ignored.
    InvalidValue {
        snippet: String,
        key: String,
        expected: &'static str,
    },
    /// A key that is not part of the format: ignored.
    UnknownKey { snippet: String, key: String },
}

impl Problem {
    /// Whether the problem drops a snippet or the file, instead of a single key.
    pub fn is_error(&self) -> bool {
        !matches!(self, Self::InvalidValue { .. } | Self::UnknownKey { .. })
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(message) => write!(f, "invalid TOML: {message}"),
            Self::Mixed => f.write_str("`command` at the root and `[[snippets]]` cannot be mixed"),
            Self::NotATableArray => f.write_str("`snippets` must be an array of tables"),
            Self::MissingName { index } => {
                write!(f, "snippet #{} has no `name`: ignored", index + 1)
            }
            Self::MissingCommand { snippet } => {
                write!(f, "snippet `{snippet}` has no `command`: ignored")
            }
            Self::InvalidValue {
                snippet,
                key,
                expected,
            } => write!(
                f,
                "snippet `{snippet}`: `{key}` must be {expected}: ignored"
            ),
            Self::UnknownKey { snippet, key } => {
                write!(f, "snippet `{snippet}`: unknown key `{key}`")
            }
        }
    }
}

/// What a file holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    pub snippets: Vec<Snippet>,
    pub problems: Vec<Problem>,
}

const SNIPPET_KEYS: [&str; 9] = [
    "name",
    "command",
    "description",
    "tags",
    "author",
    "url",
    "mail",
    "updated",
    "params",
];

/// Reads a snippet file. `stem` is the name of the file without its extension, the
/// default name of a root-form snippet.
pub fn parse(text: &str, stem: &str, origin: &Origin) -> Parsed {
    let root: Table = match text.parse() {
        Ok(root) => root,
        Err(error) => {
            return Parsed {
                snippets: Vec::new(),
                problems: vec![Problem::Syntax(error.message().trim_end().to_owned())],
            };
        }
    };
    let mut parsed = Parsed::default();
    match root.get("snippets") {
        None => read_snippet(&root, Some(stem), origin, 0, &mut parsed),
        Some(_) if root.contains_key("command") => parsed.problems.push(Problem::Mixed),
        Some(Value::Array(tables)) if tables.iter().all(Value::is_table) => {
            for (key, _) in root.iter().filter(|(key, _)| *key != "snippets") {
                parsed.problems.push(Problem::UnknownKey {
                    snippet: stem.to_owned(),
                    key: key.clone(),
                });
            }
            for (index, table) in tables.iter().filter_map(Value::as_table).enumerate() {
                read_snippet(table, None, origin, index, &mut parsed);
            }
        }
        Some(_) => parsed.problems.push(Problem::NotATableArray),
    }
    parsed
}

/// Reads one snippet table. `default_name` is the file name for the root form.
fn read_snippet(
    table: &Table,
    default_name: Option<&str>,
    origin: &Origin,
    index: usize,
    parsed: &mut Parsed,
) {
    let given_name = table
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty());
    let Some(name) = given_name.or(default_name) else {
        parsed.problems.push(Problem::MissingName { index });
        return;
    };
    let name = name.to_owned();
    let Some(command) = table.get("command").and_then(Value::as_str) else {
        parsed
            .problems
            .push(Problem::MissingCommand { snippet: name });
        return;
    };

    let mut problems = Vec::new();
    for key in table
        .keys()
        .filter(|key| !SNIPPET_KEYS.contains(&key.as_str()))
    {
        problems.push(Problem::UnknownKey {
            snippet: name.clone(),
            key: key.clone(),
        });
    }
    if given_name.is_none() && table.contains_key("name") {
        invalid(&mut problems, &name, "name", "a non-empty string");
    }
    let mut string = |key: &'static str| -> Option<String> {
        match table.get(key) {
            None => None,
            Some(Value::String(value)) => Some(value.clone()),
            Some(_) => {
                invalid(&mut problems, &name, key, "a string");
                None
            }
        }
    };
    let description = string("description").unwrap_or_default();
    let author = string("author");
    let url = string("url");
    let mail = string("mail");

    let tags = match table.get("tags") {
        None => Vec::new(),
        Some(Value::Array(items)) if items.iter().all(Value::is_str) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Some(_) => {
            invalid(&mut problems, &name, "tags", "an array of strings");
            Vec::new()
        }
    };
    let updated: Option<Datetime> = match table.get("updated") {
        None => None,
        Some(Value::Datetime(date)) => Some(*date),
        Some(_) => {
            invalid(&mut problems, &name, "updated", "a TOML date");
            None
        }
    };
    let params = read_params(table, &name, &mut problems);

    parsed.problems.extend(problems);
    parsed.snippets.push(Snippet {
        name,
        command: command.to_owned(),
        description,
        tags,
        author,
        url,
        mail,
        updated,
        params,
        origin: origin.clone(),
    });
}

fn invalid(problems: &mut Vec<Problem>, snippet: &str, key: &str, expected: &'static str) {
    problems.push(Problem::InvalidValue {
        snippet: snippet.to_owned(),
        key: key.to_owned(),
        expected,
    });
}

fn read_params(table: &Table, snippet: &str, problems: &mut Vec<Problem>) -> Vec<Param> {
    let Some(value) = table.get("params") else {
        return Vec::new();
    };
    let Some(params) = value.as_table() else {
        invalid(problems, snippet, "params", "a table");
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, value) in params {
        let key = format!("params.{name}");
        if !template::is_name(name) {
            invalid(
                problems,
                snippet,
                &key,
                "a name made of letters, digits, `_` and `-`",
            );
            continue;
        }
        let Some(param) = value.as_table() else {
            invalid(problems, snippet, &key, "a table");
            continue;
        };
        for unknown in param
            .keys()
            .filter(|k| !matches!(k.as_str(), "default" | "description"))
        {
            problems.push(Problem::UnknownKey {
                snippet: snippet.to_owned(),
                key: format!("{key}.{unknown}"),
            });
        }
        let mut text = |field: &'static str| match param.get(field) {
            None => String::new(),
            Some(Value::String(value)) => value.clone(),
            Some(_) => {
                invalid(problems, snippet, &format!("{key}.{field}"), "a string");
                String::new()
            }
        };
        out.push(Param {
            name: name.clone(),
            default: text("default"),
            description: text("description"),
        });
    }
    out
}

#[cfg(test)]
mod tests;
