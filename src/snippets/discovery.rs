//! Finding the snippets that apply to a directory.
//!
//! For the current directory `cwd` of a pane, the levels to load are, deepest first:
//!
//! 1. the `.graphene/snippets/` folder of `cwd` and of each of its ancestors, up to `/`
//!    (when `snippets.project` is on);
//! 2. each folder of `snippets.folders` that is a folder of snippets (it has no
//!    `.graphene/snippets/`: a project folder adds nothing, step 1 already finds it) and
//!    that contains `cwd`, as a level of its own depth;
//! 3. the global `<config_dir>/snippets/`.
//!
//! A deeper level wins by name. At one level, two snippets of the same name: the first
//! file in the order of the sorted paths wins. Symbolic links are followed, a folder
//! already seen (by its canonical path) is not entered again, and an unreadable folder or
//! file is skipped.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use super::file::{self, Problem};
use super::{Origin, Snippet, compare_names};
use crate::config::SnippetsConfig;

/// Folder of a project holding its snippets, relative to the project.
pub const PROJECT_DIR: &str = ".graphene/snippets";
/// Folder of the global snippets, relative to the config directory.
pub const GLOBAL_DIR: &str = "snippets";

/// A problem of a file, with the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProblem {
    pub file: PathBuf,
    pub problem: Problem,
}

/// The snippets found in one folder tree.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Level {
    pub snippets: Vec<Snippet>,
    pub problems: Vec<FileProblem>,
    /// Names of the snippets dropped because an earlier file of the level has them.
    pub duplicates: Vec<String>,
}

/// What [`discover`] found, one snippet per name, sorted by name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Discovery {
    pub snippets: Vec<Snippet>,
    pub problems: Vec<FileProblem>,
}

/// The global folder of snippets, when a config directory can be resolved.
pub fn global_dir() -> Option<PathBuf> {
    crate::config::config_dir().map(|dir| dir.join(GLOBAL_DIR))
}

/// Resolves the snippets for `cwd`. Without a directory, only the global level is loaded.
/// `home` expands a leading `~` of `config.folders`.
pub fn discover(
    cwd: Option<&Path>,
    config: &SnippetsConfig,
    global: Option<&Path>,
    home: Option<&Path>,
) -> Discovery {
    let mut levels: Vec<(Origin, PathBuf)> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut add = |origin: Origin, dir: PathBuf, levels: &mut Vec<(Origin, PathBuf)>| {
        let key = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        if seen.insert(key) {
            levels.push((origin, dir));
        }
    };

    if let Some(cwd) = cwd {
        let mut candidates: Vec<(usize, Origin, PathBuf)> = Vec::new();
        if config.project {
            for ancestor in cwd.ancestors() {
                let dir = ancestor.join(PROJECT_DIR);
                if dir.is_dir() {
                    candidates.push((depth(ancestor), Origin::Dir(ancestor.to_path_buf()), dir));
                }
            }
        }
        let real_cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
        for folder in &config.folders {
            let folder = expand_home(folder, home);
            if !folder.is_dir() || folder.join(PROJECT_DIR).is_dir() {
                continue;
            }
            let real = folder.canonicalize().unwrap_or_else(|_| folder.clone());
            if real_cwd.starts_with(&real) {
                candidates.push((depth(&real), Origin::Dir(folder.clone()), folder));
            }
        }
        // Deepest first; the sort is stable, so a project comes before a folder of the
        // same depth.
        candidates.sort_by_key(|(depth, ..)| std::cmp::Reverse(*depth));
        for (_, origin, dir) in candidates {
            add(origin, dir, &mut levels);
        }
    }
    if let Some(global) = global {
        add(Origin::Global, global.to_path_buf(), &mut levels);
    }

    let mut discovery = Discovery::default();
    let mut names: HashSet<String> = HashSet::new();
    for (origin, dir) in levels {
        let level = load_dir(&dir, &origin);
        discovery.problems.extend(level.problems);
        for snippet in level.snippets {
            if names.insert(snippet.name.clone()) {
                discovery.snippets.push(snippet);
            }
        }
    }
    // Sorted last: the levels decide which snippet of a name wins.
    discovery
        .snippets
        .sort_by(|a, b| compare_names(&a.name, &b.name));
    discovery
}

/// Loads every `*.toml` file under `dir`, subfolders included, in the order of the
/// sorted paths. A file that cannot be read or parsed is skipped and logged.
pub fn load_dir(dir: &Path, origin: &Origin) -> Level {
    let mut files = Vec::new();
    collect(dir, &mut HashSet::new(), &mut files);
    files.sort();

    let mut level = Level::default();
    let mut names: HashSet<String> = HashSet::new();
    for path in files {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                log::debug!("snippets: cannot read {}: {error}", path.display());
                continue;
            }
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let parsed = file::parse(&text, stem, origin);
        for problem in parsed.problems {
            log::warn!("snippets: {}: {problem}", path.display());
            level.problems.push(FileProblem {
                file: path.clone(),
                problem,
            });
        }
        for snippet in parsed.snippets {
            if names.insert(snippet.name.clone()) {
                level.snippets.push(snippet);
            } else {
                level.duplicates.push(snippet.name);
            }
        }
    }
    level
}

/// Lists the `*.toml` files under `dir`, following symbolic links once per real folder.
fn collect(dir: &Path, visited: &mut HashSet<PathBuf>, files: &mut Vec<PathBuf>) {
    let Ok(real) = dir.canonicalize() else {
        log::debug!("snippets: cannot read {}", dir.display());
        return;
    };
    if !visited.insert(real) {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            log::debug!("snippets: cannot list {}: {error}", dir.display());
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // `metadata` follows symbolic links.
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            collect(&path, visited, files);
        } else if metadata.is_file() && path.extension().is_some_and(|ext| ext == "toml") {
            files.push(path);
        }
    }
}

fn depth(path: &Path) -> usize {
    path.components()
        .filter(|component| matches!(component, Component::Normal(_)))
        .count()
}

/// `path` with a leading `~` replaced by `home`, when there is one.
pub fn expand_home(path: &Path, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests;
