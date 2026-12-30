//! The folders, files and snippets of one root, as the editor of the settings window shows
//! them, with what is wrong near each file.
//!
//! Unlike [`discovery`](super::discovery), which resolves the snippets that apply to a
//! directory, the tree keeps the empty folders, the file of each snippet and the
//! problems of each file, and loads every snippet of a root whatever its name.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::file::{self, Problem};
use super::{Origin, Snippet, template};

/// What is wrong in a file, shown next to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A problem found when the file was read.
    Problem(Problem),
    /// A snippet of this name is defined by an earlier file of the root: this one is
    /// ignored.
    Duplicate(String),
    /// A parameter declared in `[params]` that the command does not use.
    UnusedParam { snippet: String, param: String },
}

impl Notice {
    /// Whether the notice drops a snippet or a file, instead of only warning.
    pub fn is_error(&self) -> bool {
        match self {
            Self::Problem(problem) => problem.is_error(),
            Self::Duplicate(_) => true,
            Self::UnusedParam { .. } => false,
        }
    }
}

/// A snippet file.
#[derive(Debug, Clone, PartialEq)]
pub struct FileNode {
    pub path: PathBuf,
    /// The name of the file without its extension.
    pub stem: String,
    pub snippets: Vec<Snippet>,
    pub notices: Vec<Notice>,
}

/// A folder, with its subfolders and its files, sorted by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub path: PathBuf,
    pub folders: Vec<Tree>,
    pub files: Vec<FileNode>,
}

impl Tree {
    /// Whether the folder holds nothing.
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.files.is_empty()
    }
}

/// Reads the tree under `dir`. A missing or unreadable folder gives an empty tree. A
/// symbolic link is followed, a real folder is entered once.
pub fn scan(dir: &Path, origin: &Origin) -> Tree {
    let mut tree = read_folder(dir, origin, &mut HashSet::new());
    mark_duplicates(&mut tree);
    tree
}

fn read_folder(dir: &Path, origin: &Origin, visited: &mut HashSet<PathBuf>) -> Tree {
    let mut tree = Tree {
        path: dir.to_path_buf(),
        folders: Vec::new(),
        files: Vec::new(),
    };
    let Ok(real) = dir.canonicalize() else {
        return tree;
    };
    if !visited.insert(real) {
        return tree;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return tree;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        // `metadata` follows symbolic links.
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            tree.folders.push(read_folder(&path, origin, visited));
        } else if metadata.is_file() && path.extension().is_some_and(|ext| ext == "toml") {
            tree.files.extend(read_file(&path, origin));
        }
    }
    tree
}

fn read_file(path: &Path, origin: &Origin) -> Option<FileNode> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| log::debug!("snippets: cannot read {}: {error}", path.display()))
        .ok()?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_owned();
    let parsed = file::parse(&text, &stem, origin);
    let mut notices: Vec<Notice> = parsed.problems.into_iter().map(Notice::Problem).collect();
    for snippet in &parsed.snippets {
        let used = template::names(&snippet.command);
        for param in &snippet.params {
            if !used.contains(&param.name) {
                notices.push(Notice::UnusedParam {
                    snippet: snippet.name.clone(),
                    param: param.name.clone(),
                });
            }
        }
    }
    Some(FileNode {
        path: path.to_path_buf(),
        stem,
        snippets: parsed.snippets,
        notices,
    })
}

/// Marks the snippets whose name an earlier file of the root defines, in the order the
/// discovery resolves them: the sorted paths.
fn mark_duplicates(tree: &mut Tree) {
    let mut files: Vec<&mut FileNode> = Vec::new();
    collect_files(tree, &mut files);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut names: HashSet<String> = HashSet::new();
    for file in files {
        let mut seen_here = Vec::new();
        for snippet in &file.snippets {
            if names.contains(&snippet.name) || seen_here.contains(&snippet.name) {
                file.notices.push(Notice::Duplicate(snippet.name.clone()));
            } else {
                seen_here.push(snippet.name.clone());
            }
        }
        names.extend(seen_here);
    }
}

fn collect_files<'a>(tree: &'a mut Tree, files: &mut Vec<&'a mut FileNode>) {
    files.extend(tree.files.iter_mut());
    for folder in &mut tree.folders {
        collect_files(folder, files);
    }
}

#[cfg(test)]
mod tests;
