//! Snippets: commands saved in TOML files, with `{{name}}` parameters, found from the
//! current directory of a pane.
//!
//! - [`file`] reads one file, in its single-snippet or `[[snippets]]` form;
//! - [`template`] finds the parameters of a command and fills them;
//! - [`discovery`] lists the folders to load for a directory and resolves the names.

pub mod discovery;
pub mod file;
pub mod template;

use std::path::PathBuf;

use toml::value::Datetime;

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// A parameter declared in the `[params]` table of a snippet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    /// Value the form field starts with.
    pub default: String,
    pub description: String,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// Where a snippet comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The `snippets/` folder of the config directory.
    Global,
    /// The project folder, or the folder of snippets, of the level it was found at.
    Dir(PathBuf),
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the palette, the next task")
    )]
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
}
