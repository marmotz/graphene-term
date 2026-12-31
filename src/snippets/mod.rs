//! Snippets: commands saved in TOML files, with `{{name}}` parameters, found from the
//! current directory of a pane.
//!
//! - [`file`] reads one file, in its single-snippet or `[[snippets]]` form;
//! - [`template`] finds the parameters of a command and fills them;
//! - [`fill`] holds a snippet being filled in place: values, keys and the pieces to draw;
//! - [`edit`] writes the folders, the files and the snippets for the settings window;
//! - [`tree`] lists the folders, files and snippets of a root for the editor, with the
//!   problems of each file;
//! - [`discovery`] lists the folders to load for a directory and resolves the names.

pub mod discovery;
pub mod edit;
pub mod file;
pub mod fill;
pub mod template;
pub mod tree;

/// The order snippets are listed in: by name, ignoring case, a run of digits counting as
/// a number, so `2` comes before `10`.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    let (mut left, mut right) = (a, b);
    while let (Some(x), Some(y)) = (left.chars().next(), right.chars().next()) {
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            let (first, rest) = split_digits(left);
            let (second, other) = split_digits(right);
            (left, right) = (rest, other);
            let first = first.trim_start_matches('0');
            let second = second.trim_start_matches('0');
            first
                .len()
                .cmp(&second.len())
                .then_with(|| first.cmp(second))
        } else {
            left = &left[x.len_utf8()..];
            right = &right[y.len_utf8()..];
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    // What is left decides, then the case and the leading zeros, to stay stable.
    left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

/// The digits `text` starts with, and what follows them.
fn split_digits(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text.split_at(end)
}

use std::cmp::Ordering;
use std::path::PathBuf;

use toml::value::Datetime;

/// A parameter declared in the `[params]` table of a snippet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    /// Value the form field starts with.
    pub default: String,
    pub description: String,
}

/// Where a snippet comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The `snippets/` folder of the config directory.
    Global,
    /// The project folder, or the folder of snippets, of the level it was found at.
    Dir(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snippet {
    pub name: String,
    pub command: String,
    pub description: String,
    pub tags: Vec<String>,
    pub author: Option<String>,
    pub url: Option<String>,
    pub mail: Option<String>,
    /// Date of the last save by the editor.
    pub updated: Option<Datetime>,
    /// The parameters declared in the file, by name. A parameter used in the command and
    /// not declared has no entry here: see [`Snippet::fields`].
    pub params: Vec<Param>,
    pub origin: Origin,
}

impl Snippet {
    /// The parameters of the command, in order of first appearance, each with its
    /// declaration or, when it has none, an empty default and no help.
    pub fn fields(&self) -> Vec<Param> {
        template::names(&self.command)
            .into_iter()
            .map(|name| {
                self.params
                    .iter()
                    .find(|param| param.name == name)
                    .cloned()
                    .unwrap_or(Param {
                        name,
                        default: String::new(),
                        description: String::new(),
                    })
            })
            .collect()
    }

    /// The text to insert when the snippet is chosen, `None` while it has parameters to
    /// fill first.
    pub fn insertion(&self) -> Option<String> {
        self.fields()
            .is_empty()
            .then(|| template::fill(&self.command, &Default::default()))
    }
}

#[cfg(test)]
mod tests;
