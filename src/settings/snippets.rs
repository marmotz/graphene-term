//! The model of the snippets section: the roots of the tree the editor shows, the
//! folders added to `snippets.folders`, the checks of a typed name, the operations the
//! editor asks for and the draft of the snippet form.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use toml::value::Datetime;

use super::model::{Change, Value};
use crate::config::ConfigError;
use crate::snippets::discovery::{PROJECT_DIR, expand_home};
use crate::snippets::tree::{self, Tree};
use crate::snippets::{Origin, Param, Snippet, edit, template};

/// What a root of the tree is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootKind {
    /// The `snippets/` folder of the config directory.
    Global,
    /// The `.graphene/snippets/` folder of a project.
    Project,
    /// A folder of snippets added by the user.
    Folder,
}

/// A root of the tree: a folder of snippet files.
#[derive(Debug, Clone, PartialEq)]
pub struct Root {
    pub kind: RootKind,
    /// The project or the folder the root belongs to; the root itself for the global one.
    pub base: PathBuf,
    /// The folder holding the snippet files: `base` or its `.graphene/snippets/`.
    pub dir: PathBuf,
    /// The entry of `snippets.folders` the root comes from, as written; it can be removed.
    pub configured: Option<PathBuf>,
    /// Whether it is the location of the current directory of the active pane.
    pub current: bool,
    pub tree: Tree,
}

/// Where the roots come from besides the configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    /// The global folder of snippets.
    pub global: Option<PathBuf>,
    /// Expands a leading `~` of `snippets.folders`.
    pub home: Option<PathBuf>,
    /// The current directory of each pane of the window.
    pub pane_dirs: Vec<PathBuf>,
    /// The current directory of the active pane.
    pub active_dir: Option<PathBuf>,
}

/// The roots of the tree: the global folder, the projects found from the panes of the
/// window, then the folders of `folders`, each root only once. The location of the current
/// directory of the active pane comes right after the global one, even before its
/// `.graphene/snippets/` exists.
pub fn roots(env: &Env, folders: &[PathBuf]) -> Vec<Root> {
    let mut roots: Vec<Root> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut add = |kind, base: PathBuf, dir: PathBuf, configured: Option<PathBuf>| {
        if seen.insert(real_path(&dir)) {
            let tree = tree::scan(&dir, &Origin::Dir(base.clone()));
            roots.push(Root {
                kind,
                base,
                dir,
                configured,
                current: false,
                tree,
            });
        }
    };
    if let Some(global) = &env.global {
        add(RootKind::Global, global.clone(), global.clone(), None);
    }
    for pane in &env.pane_dirs {
        if let Some(project) = pane
            .ancestors()
            .find(|ancestor| ancestor.join(PROJECT_DIR).is_dir())
        {
            add(
                RootKind::Project,
                project.to_path_buf(),
                project.join(PROJECT_DIR),
                None,
            );
        }
    }
    for folder in folders {
        let base = expand_home(folder, env.home.as_deref());
        if base.join(PROJECT_DIR).is_dir() {
            let dir = base.join(PROJECT_DIR);
            add(RootKind::Project, base, dir, Some(folder.clone()));
        } else {
            add(RootKind::Folder, base.clone(), base, Some(folder.clone()));
        }
    }
    if let Some(active) = env.active_dir.as_deref().filter(|dir| dir.is_dir()) {
        place_current(&mut roots, active);
    }
    roots
}

/// Puts the location of `active` right after the global one: the root already there, or
/// a new one. Nothing is added when `active` is itself the folder of a root.
fn place_current(roots: &mut Vec<Root>, active: &Path) {
    let dir = active.join(PROJECT_DIR);
    let real = real_path(&dir);
    let root = match roots.iter().position(|root| real_path(&root.dir) == real) {
        Some(found) if roots[found].kind == RootKind::Global => return,
        Some(found) => roots.remove(found),
        None => {
            let real = real_path(active);
            if roots.iter().any(|root| real_path(&root.dir) == real) {
                return;
            }
            Root {
                kind: RootKind::Project,
                base: active.to_path_buf(),
                tree: tree::scan(&dir, &Origin::Dir(active.to_path_buf())),
                dir,
                configured: None,
                current: false,
            }
        }
    };
    let global = roots
        .first()
        .is_some_and(|root| root.kind == RootKind::Global);
    roots.insert(
        usize::from(global),
        Root {
            current: true,
            ..root
        },
    );
}

/// `path` with its links resolved, as is when it does not exist.
fn real_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Why a typed folder is not added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderError {
    /// Nothing was typed.
    Empty,
    /// The folder does not exist.
    Missing,
}

/// The change adding the folder `typed` to `folders`, `None` when it is listed already.
/// The text is written as typed, so a leading `~` stays.
pub fn add_folder(
    folders: &[PathBuf],
    typed: &str,
    home: Option<&Path>,
) -> Result<Option<Change>, FolderError> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(FolderError::Empty);
    }
    let entry = PathBuf::from(typed);
    if !expand_home(&entry, home).is_dir() {
        return Err(FolderError::Missing);
    }
    if folders.contains(&entry) {
        return Ok(None);
    }
    let mut next = folders.to_vec();
    next.push(entry);
    Ok(Some(folders_change(&next)))
}

/// The change removing `entry` from `folders`.
pub fn remove_folder(folders: &[PathBuf], entry: &Path) -> Change {
    let next: Vec<PathBuf> = folders
        .iter()
        .filter(|folder| folder.as_path() != entry)
        .cloned()
        .collect();
    folders_change(&next)
}

fn folders_change(folders: &[PathBuf]) -> Change {
    Change::Set(
        vec!["snippets".to_owned(), "folders".to_owned()],
        Value::List(
            folders
                .iter()
                .map(|folder| folder.to_string_lossy().into_owned())
                .collect(),
        ),
    )
}

/// Why a typed name is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// Empty, `.`, `..` or with a path separator.
    Invalid,
    /// An entry of that name exists.
    Taken,
}

/// The name `typed`, trimmed, when `parent` can take a folder of that name. `keep` is the
/// folder being renamed, which may keep its own name.
pub fn check_name(parent: &Path, typed: &str, keep: Option<&Path>) -> Result<String, NameProblem> {
    let name = typed.trim();
    if !edit::is_valid_name(name) {
        return Err(NameProblem::Invalid);
    }
    let path = parent.join(name);
    if path.exists() && Some(path.as_path()) != keep {
        return Err(NameProblem::Taken);
    }
    Ok(name.to_owned())
}

/// What names a root in the selector; the text comes from the translations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootLabel {
    pub kind: RootKind,
    /// The name of the folder of the project or of the added folder; empty for the
    /// global root.
    pub name: String,
    /// Whether it is the location of the current directory, named by its path.
    pub current: bool,
    /// The full path, set for the current directory and when another root has the same
    /// label, to tell them apart.
    pub path: Option<PathBuf>,
}

/// The label of each root: its kind and the name of its folder.
pub fn root_labels(roots: &[Root]) -> Vec<RootLabel> {
    let mut labels: Vec<RootLabel> = roots
        .iter()
        .map(|root| RootLabel {
            kind: root.kind,
            name: match root.kind {
                RootKind::Global => String::new(),
                RootKind::Project | RootKind::Folder => root
                    .base
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| root.base.to_string_lossy().into_owned()),
            },
            current: root.current,
            path: root.current.then(|| root.base.clone()),
        })
        .collect();
    let same: Vec<bool> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            !label.current
                && labels.iter().enumerate().any(|(other, candidate)| {
                    other != index
                        && !candidate.current
                        && candidate.kind == label.kind
                        && candidate.name == label.name
                })
        })
        .collect();
    for ((label, root), same) in labels.iter_mut().zip(roots).zip(same) {
        if same {
            label.path = Some(root.base.clone());
        }
    }
    labels
}

/// A folder of a root a snippet can be put in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub path: PathBuf,
    /// The names of the folders from the root to this one; empty for the root, shown as
    /// "no category".
    pub names: Vec<String>,
}

impl Category {
    /// The path relative to the root, as `docker / compose`; empty for the root.
    pub fn label(&self) -> String {
        self.names.join(" / ")
    }
}

/// The folders of `tree` and the root itself, the root first, then in tree order.
pub fn categories(tree: &Tree) -> Vec<Category> {
    fn walk(tree: &Tree, names: &[String], out: &mut Vec<Category>) {
        out.push(Category {
            path: tree.path.clone(),
            names: names.to_vec(),
        });
        for folder in &tree.folders {
            let name = folder
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut next = names.to_vec();
            next.push(name);
            walk(folder, &next, out);
        }
    }
    let mut out = Vec::new();
    walk(tree, &[], &mut out);
    out
}

/// The folders `folder` can be moved into: those of the same root, without `folder`
/// itself and its descendants. The parent it is in already is kept out too.
pub fn destinations(tree: &Tree, folder: &Path) -> Vec<Category> {
    let parent = folder.parent();
    categories(tree)
        .into_iter()
        .filter(|category| {
            !category.path.starts_with(folder) && Some(category.path.as_path()) != parent
        })
        .collect()
}

/// The tree reduced to the snippets matching `query` (name, command, description or
/// tags, case ignored) and to the folders holding some, the path of each kept. A blank
/// query keeps everything. The notices of a kept file stay.
pub fn filter(tree: &Tree, query: &str) -> Tree {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return tree.clone();
    }
    let matches = |snippet: &Snippet| {
        let has = |text: &str| text.to_lowercase().contains(&query);
        has(&snippet.name)
            || has(&snippet.command)
            || has(&snippet.description)
            || snippet.tags.iter().any(|tag| has(tag))
    };
    fn walk(tree: &Tree, matches: &dyn Fn(&Snippet) -> bool) -> Tree {
        Tree {
            path: tree.path.clone(),
            folders: tree
                .folders
                .iter()
                .map(|folder| walk(folder, matches))
                .filter(|folder| !folder.is_empty())
                .collect(),
            files: tree
                .files
                .iter()
                .filter_map(|file| {
                    let snippets: Vec<Snippet> = file
                        .snippets
                        .iter()
                        .filter(|snippet| matches(snippet))
                        .cloned()
                        .collect();
                    (!snippets.is_empty()).then(|| tree::FileNode {
                        snippets,
                        ..file.clone()
                    })
                })
                .collect(),
        }
    }
    walk(tree, &matches)
}

/// The folders of `tree` to open to see the snippets whose name is `found`; the root
/// itself stands for the snippets in no category. Empty when none is found.
pub fn folders_holding(tree: &Tree, found: impl Fn(&str) -> bool) -> BTreeSet<PathBuf> {
    fn walk(tree: &Tree, found: &dyn Fn(&str) -> bool, out: &mut BTreeSet<PathBuf>) {
        let mut snippets = tree.files.iter().flat_map(|file| &file.snippets);
        if snippets.any(|snippet| found(&snippet.name)) {
            out.insert(tree.path.clone());
        }
        for folder in &tree.folders {
            let before = out.len();
            walk(folder, found, out);
            if out.len() > before {
                out.insert(folder.path.clone());
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(tree, &found, &mut out);
    out
}

/// The name of every snippet of the root, whatever its folder or file.
pub fn snippet_names(tree: &Tree) -> Vec<String> {
    let mut names: Vec<String> = tree
        .files
        .iter()
        .flat_map(|file| file.snippets.iter().map(|snippet| snippet.name.clone()))
        .collect();
    for folder in &tree.folders {
        names.extend(snippet_names(folder));
    }
    names
}

/// The name `typed`, trimmed, when no other snippet of the root has it. `keep` is the
/// current name of the snippet being edited, which may keep it.
pub fn check_snippet_name(
    tree: &Tree,
    typed: &str,
    keep: Option<&str>,
) -> Result<String, NameProblem> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(NameProblem::Invalid);
    }
    if keep != Some(name) && snippet_names(tree).iter().any(|taken| taken == name) {
        return Err(NameProblem::Taken);
    }
    Ok(name.to_owned())
}

/// A change to the folders and files of the snippets, or to the snippets of a file.
#[derive(Debug, Clone, PartialEq)]
pub enum SnippetOp {
    CreateFolder {
        parent: PathBuf,
        name: String,
    },
    RenameFolder {
        folder: PathBuf,
        name: String,
    },
    DeleteFolder(PathBuf),
    UpdateSnippet {
        file: PathBuf,
        name: String,
        snippet: Box<Snippet>,
    },
    DeleteSnippet {
        file: PathBuf,
        name: String,
    },
    /// A new snippet in its own file in `folder`.
    CreateSnippet {
        folder: PathBuf,
        snippet: Box<Snippet>,
    },
    /// Saves the snippet `name` of `file` and moves it into `folder`.
    MoveSnippet {
        file: PathBuf,
        name: String,
        folder: PathBuf,
        snippet: Box<Snippet>,
    },
    /// Moves the folder `folder` into `parent`.
    MoveFolder {
        folder: PathBuf,
        parent: PathBuf,
    },
}

impl SnippetOp {
    /// Writes the change.
    pub fn write(&self) -> Result<(), ConfigError> {
        match self {
            Self::CreateFolder { parent, name } => edit::create_folder(parent, name).map(drop),
            Self::RenameFolder { folder, name } => edit::rename_folder(folder, name).map(drop),
            Self::DeleteFolder(folder) => edit::delete_folder(folder),
            Self::UpdateSnippet {
                file,
                name,
                snippet,
            } => edit::update_snippet(file, name, snippet),
            Self::DeleteSnippet { file, name } => edit::delete_snippet(file, name),
            Self::CreateSnippet { folder, snippet } => {
                edit::create_snippet(folder, snippet).map(drop)
            }
            Self::MoveSnippet {
                file,
                name,
                folder,
                snippet,
            } => edit::move_snippet(file, name, folder, snippet).map(drop),
            Self::MoveFolder { folder, parent } => edit::move_folder(folder, parent).map(drop),
        }
    }
}

/// A parameter of the form, with what is typed for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParamDraft {
    pub name: String,
    pub default: String,
    pub help: String,
}

/// The snippet of the form, as typed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    /// The file the snippet is in; `None` for a new one.
    pub source: Option<PathBuf>,
    /// The folder the snippet is put in.
    pub category: PathBuf,
    /// The name the snippet has in the file; `None` for a new one.
    pub current: Option<String>,
    pub name: String,
    pub command: String,
    pub description: String,
    /// The tags, separated by commas.
    pub tags: String,
    pub author: String,
    pub url: String,
    pub mail: String,
    /// The parameters of the command, in order of first appearance.
    pub params: Vec<ParamDraft>,
    /// The `updated` date of the snippet, kept for display; the writer sets it.
    pub updated: Option<Datetime>,
}

impl Draft {
    /// An empty form for a new snippet of the folder `category`.
    pub fn new(category: PathBuf) -> Self {
        Self {
            category,
            ..Self::default()
        }
    }

    /// The form of the snippet `snippet` of `source`, in the folder `category`.
    pub fn of(source: PathBuf, category: PathBuf, snippet: &Snippet) -> Self {
        Self {
            source: Some(source),
            category,
            current: Some(snippet.name.clone()),
            name: snippet.name.clone(),
            command: snippet.command.clone(),
            description: snippet.description.clone(),
            tags: snippet.tags.join(", "),
            author: snippet.author.clone().unwrap_or_default(),
            url: snippet.url.clone().unwrap_or_default(),
            mail: snippet.mail.clone().unwrap_or_default(),
            params: snippet
                .fields()
                .into_iter()
                .map(|param| ParamDraft {
                    name: param.name,
                    default: param.default,
                    help: param.description,
                })
                .collect(),
            updated: snippet.updated,
        }
    }

    /// Lists the parameters of the command again, after it changed: a parameter still
    /// used keeps what was typed for it.
    pub fn sync_params(&mut self) {
        let names = template::names(&self.command);
        let mut previous = std::mem::take(&mut self.params);
        self.params = names
            .into_iter()
            .map(|name| {
                previous
                    .iter()
                    .position(|param| param.name == name)
                    .map(|index| previous.swap_remove(index))
                    .unwrap_or(ParamDraft {
                        name,
                        ..ParamDraft::default()
                    })
            })
            .collect();
    }

    /// The snippet to write. A parameter with neither default nor help is not written.
    pub fn snippet(&self) -> Snippet {
        let optional = |text: &str| {
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        };
        Snippet {
            name: self.name.trim().to_owned(),
            command: self.command.clone(),
            description: self.description.trim().to_owned(),
            tags: self
                .tags
                .split(',')
                .map(str::trim)
                .filter(|tag| !tag.is_empty())
                .map(str::to_owned)
                .collect(),
            author: optional(&self.author),
            url: optional(&self.url),
            mail: optional(&self.mail),
            updated: self.updated,
            params: self
                .params
                .iter()
                .filter(|param| !param.default.is_empty() || !param.help.trim().is_empty())
                .map(|param| Param {
                    name: param.name.clone(),
                    default: param.default.clone(),
                    description: param.help.trim().to_owned(),
                })
                .collect(),
            origin: Origin::Global,
        }
    }

    /// The operation saving the form: a new snippet gets its own file in its category;
    /// an existing one is replaced in its file, or moved when its category changed. A
    /// name another snippet of the root has is refused, `tree` being the root.
    pub fn op(&self, tree: &Tree) -> Result<SnippetOp, NameProblem> {
        check_snippet_name(tree, &self.name, self.current.as_deref())?;
        let snippet = Box::new(self.snippet());
        Ok(match (&self.source, &self.current) {
            (Some(file), Some(name)) if file.parent() == Some(self.category.as_path()) => {
                SnippetOp::UpdateSnippet {
                    file: file.clone(),
                    name: name.clone(),
                    snippet,
                }
            }
            (Some(file), Some(name)) => SnippetOp::MoveSnippet {
                file: file.clone(),
                name: name.clone(),
                folder: self.category.clone(),
                snippet,
            },
            _ => SnippetOp::CreateSnippet {
                folder: self.category.clone(),
                snippet,
            },
        })
    }
}

#[cfg(test)]
mod tests;
