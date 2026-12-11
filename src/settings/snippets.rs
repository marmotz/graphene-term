//! The model of the snippets section: the roots of the tree the editor shows, the
//! folders added to `snippets.folders`, the checks of a typed name, the operations the
//! editor asks for and the draft of the snippet form.

use std::collections::HashSet;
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
/// window, then the folders of `folders`, each root only once.
pub fn roots(env: &Env, folders: &[PathBuf]) -> Vec<Root> {
    let mut roots: Vec<Root> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut add = |kind, base: PathBuf, dir: PathBuf, configured: Option<PathBuf>| {
        let key = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        if seen.insert(key) {
            let tree = tree::scan(&dir, &Origin::Dir(base.clone()));
            roots.push(Root {
                kind,
                base,
                dir,
                configured,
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
    roots
}

/// The folder where `.graphene/snippets/` can be created: the current directory of the
/// active pane, unless a root of the tree is there already.
pub fn creatable_project(env: &Env, roots: &[Root]) -> Option<PathBuf> {
    let dir = env.active_dir.as_ref()?;
    if !dir.is_dir() || dir.join(PROJECT_DIR).is_dir() {
        return None;
    }
    let real = dir.canonicalize().unwrap_or_else(|_| dir.clone());
    let covered = roots
        .iter()
        .any(|root| root.dir.canonicalize().is_ok_and(|dir| dir == real));
    (!covered).then(|| dir.clone())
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

/// The name `typed`, trimmed, when `parent` can take a folder (`extension` empty) or a
/// file (`extension` given, `.toml`) of that name. `keep` is the entry being renamed,
/// which may keep its own name.
pub fn check_name(
    parent: &Path,
    typed: &str,
    extension: Option<&str>,
    keep: Option<&Path>,
) -> Result<String, NameProblem> {
    let name = typed.trim();
    if !edit::is_valid_name(name) {
        return Err(NameProblem::Invalid);
    }
    let file_name = match extension {
        Some(extension) => format!("{name}.{extension}"),
        None => name.to_owned(),
    };
    let path = parent.join(file_name);
    if path.exists() && Some(path.as_path()) != keep {
        return Err(NameProblem::Taken);
    }
    Ok(name.to_owned())
}

/// What names a root in the selector; the text comes from the translations.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
pub struct RootLabel {
    pub kind: RootKind,
    /// The name of the folder of the project or of the added folder; empty for the
    /// global root.
    pub name: String,
    /// The full path, set when another root has the same label, to tell them apart.
    pub path: Option<PathBuf>,
}

/// The label of each root: its kind and the name of its folder.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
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
            path: None,
        })
        .collect();
    let same: Vec<bool> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            labels.iter().enumerate().any(|(other, candidate)| {
                other != index && candidate.kind == label.kind && candidate.name == label.name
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
pub struct Category {
    pub path: PathBuf,
    /// The names of the folders from the root to this one; empty for the root, shown as
    /// "no category".
    pub names: Vec<String>,
}

impl Category {
    /// The path relative to the root, as `docker / compose`; empty for the root.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the category view of the snippet editor")
    )]
    pub fn label(&self) -> String {
        self.names.join(" / ")
    }
}

/// The folders of `tree` and the root itself, the root first, then in tree order.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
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

/// The name of every snippet of the root, whatever its folder or file.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the category view of the snippet editor")
)]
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
    /// Creates `.graphene/snippets/` in this folder.
    CreateProjectDir(PathBuf),
    CreateFolder {
        parent: PathBuf,
        name: String,
    },
    RenameFolder {
        folder: PathBuf,
        name: String,
    },
    DeleteFolder(PathBuf),
    CreateFile {
        folder: PathBuf,
        name: String,
    },
    RenameFile {
        file: PathBuf,
        name: String,
    },
    DeleteFile(PathBuf),
    AddSnippet {
        file: PathBuf,
        snippet: Box<Snippet>,
    },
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the category view of the snippet editor")
    )]
    CreateSnippet {
        folder: PathBuf,
        snippet: Box<Snippet>,
    },
    /// Saves the snippet `name` of `file` and moves it into `folder`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the category view of the snippet editor")
    )]
    MoveSnippet {
        file: PathBuf,
        name: String,
        folder: PathBuf,
        snippet: Box<Snippet>,
    },
    /// Moves the folder `folder` into `parent`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the category view of the snippet editor")
    )]
    MoveFolder {
        folder: PathBuf,
        parent: PathBuf,
    },
}

impl SnippetOp {
    /// Writes the change.
    pub fn write(&self) -> Result<(), ConfigError> {
        match self {
            Self::CreateProjectDir(dir) => {
                let (parent, name) = PROJECT_DIR
                    .split_once('/')
                    .unwrap_or((".graphene", "snippets"));
                edit::create_folder(&dir.join(parent), name).map(drop)
            }
            Self::CreateFolder { parent, name } => edit::create_folder(parent, name).map(drop),
            Self::RenameFolder { folder, name } => edit::rename_folder(folder, name).map(drop),
            Self::DeleteFolder(folder) => edit::delete_folder(folder),
            Self::CreateFile { folder, name } => edit::create_file(folder, name).map(drop),
            Self::RenameFile { file, name } => edit::rename_file(file, name).map(drop),
            Self::DeleteFile(file) => edit::delete_file(file),
            Self::AddSnippet { file, snippet } => edit::add_snippet(file, snippet),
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
    /// The file the snippet is in.
    pub file: PathBuf,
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
    /// An empty form for a new snippet of `file`.
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            ..Self::default()
        }
    }

    /// The form of the snippet `snippet` of `file`.
    pub fn of(file: PathBuf, snippet: &Snippet) -> Self {
        Self {
            file,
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

    /// The operation saving the form: the snippet is added to its file when new,
    /// replaced otherwise. A name other snippets of the file have is refused.
    pub fn op(&self, taken: &[String]) -> Result<SnippetOp, NameProblem> {
        let snippet = self.snippet();
        if snippet.name.is_empty() {
            return Err(NameProblem::Invalid);
        }
        let renamed = self.current.as_deref() != Some(snippet.name.as_str());
        if renamed && taken.contains(&snippet.name) {
            return Err(NameProblem::Taken);
        }
        Ok(match &self.current {
            Some(name) => SnippetOp::UpdateSnippet {
                file: self.file.clone(),
                name: name.clone(),
                snippet: Box::new(snippet),
            },
            None => SnippetOp::AddSnippet {
                file: self.file.clone(),
                snippet: Box::new(snippet),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "graphene-settings-snippets-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir.canonicalize().unwrap())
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

    fn kinds(roots: &[Root]) -> Vec<RootKind> {
        roots.iter().map(|root| root.kind).collect()
    }

    #[test]
    fn the_roots_are_the_global_folder_the_projects_then_the_added_folders() {
        let temp = Temp::new("roots");
        let global = temp.0.join("config/snippets");
        temp.write("config/snippets/g.toml", "command = \"g\"\n");
        temp.write("work/app/.graphene/snippets/p.toml", "command = \"p\"\n");
        temp.write("shared/s.toml", "command = \"s\"\n");
        temp.write("proj/.graphene/snippets/q.toml", "command = \"q\"\n");
        let env = Env {
            global: Some(global.clone()),
            home: Some(temp.0.clone()),
            pane_dirs: vec![
                temp.0.join("work/app/src"),
                temp.0.join("work/app"),
                temp.0.join("elsewhere"),
            ],
            active_dir: None,
        };
        let folders = [PathBuf::from("~/shared"), PathBuf::from("~/proj")];

        let roots = roots(&env, &folders);
        assert_eq!(
            kinds(&roots),
            [
                RootKind::Global,
                RootKind::Project,
                RootKind::Folder,
                RootKind::Project
            ]
        );
        assert_eq!(roots[0].dir, global);
        // A project found from two panes is listed once, at its snippets folder.
        assert_eq!(roots[1].base, temp.0.join("work/app"));
        assert_eq!(roots[1].dir, temp.0.join("work/app/.graphene/snippets"));
        assert_eq!(roots[1].configured, None);
        // An added folder keeps its entry as written, and a project is told apart.
        assert_eq!(roots[2].configured, Some(PathBuf::from("~/shared")));
        assert_eq!(roots[2].dir, temp.0.join("shared"));
        assert_eq!(roots[3].dir, temp.0.join("proj/.graphene/snippets"));
        assert_eq!(roots[3].tree.files.len(), 1);
    }

    #[test]
    fn a_folder_added_twice_or_found_by_a_pane_is_listed_once() {
        let temp = Temp::new("dedupe");
        temp.write("app/.graphene/snippets/a.toml", "command = \"a\"\n");
        let env = Env {
            pane_dirs: vec![temp.0.join("app")],
            ..Env::default()
        };
        let app = temp.0.join("app").to_string_lossy().into_owned();
        let folders = [PathBuf::from(&app), PathBuf::from(&app)];
        assert_eq!(roots(&env, &folders).len(), 1);
    }

    #[test]
    fn the_project_folder_is_offered_where_the_active_pane_has_none() {
        let temp = Temp::new("creatable");
        temp.write("plain/x", "");
        temp.write("with/.graphene/snippets/a.toml", "command = \"a\"\n");
        let at = |dir: &str| Env {
            active_dir: Some(temp.0.join(dir)),
            ..Env::default()
        };
        assert_eq!(
            creatable_project(&at("plain"), &[]),
            Some(temp.0.join("plain"))
        );
        assert_eq!(creatable_project(&at("with"), &[]), None);
        assert_eq!(creatable_project(&at("missing"), &[]), None);
        assert_eq!(creatable_project(&Env::default(), &[]), None);
        // A folder of snippets added by the user is not offered another folder inside.
        let folder = roots(&Env::default(), &[temp.0.join("plain")]);
        assert_eq!(creatable_project(&at("plain"), &folder), None);
    }

    #[test]
    fn a_typed_folder_must_exist_and_is_written_as_typed() {
        let temp = Temp::new("add-folder");
        temp.write("snips/a.toml", "command = \"a\"\n");
        let home = Some(temp.0.as_path());
        assert_eq!(add_folder(&[], "  ", home), Err(FolderError::Empty));
        assert_eq!(add_folder(&[], "~/nope", home), Err(FolderError::Missing));

        let change = add_folder(&[PathBuf::from("/a")], " ~/snips ", home)
            .unwrap()
            .unwrap();
        assert_eq!(
            change,
            Change::Set(
                vec!["snippets".into(), "folders".into()],
                Value::List(vec!["/a".into(), "~/snips".into()])
            )
        );
        // Already listed: nothing to write.
        assert_eq!(
            add_folder(&[PathBuf::from("~/snips")], "~/snips", home),
            Ok(None)
        );
    }

    #[test]
    fn a_folder_is_removed_by_its_entry() {
        let folders = [PathBuf::from("~/a"), PathBuf::from("/b")];
        assert_eq!(
            remove_folder(&folders, Path::new("~/a")),
            Change::Set(
                vec!["snippets".into(), "folders".into()],
                Value::List(vec!["/b".into()])
            )
        );
    }

    #[test]
    fn a_name_is_checked_against_the_folder() {
        let temp = Temp::new("names");
        temp.write("taken.toml", "command = \"a\"\n");
        temp.write("dir/x", "");
        let check = |name: &str, ext: Option<&str>, keep: Option<&Path>| {
            check_name(&temp.0, name, ext, keep)
        };
        assert_eq!(check("  ", None, None), Err(NameProblem::Invalid));
        assert_eq!(check("a/b", None, None), Err(NameProblem::Invalid));
        assert_eq!(check("..", Some("toml"), None), Err(NameProblem::Invalid));
        assert_eq!(check("taken", Some("toml"), None), Err(NameProblem::Taken));
        assert_eq!(check("dir", None, None), Err(NameProblem::Taken));
        assert_eq!(check(" fresh ", Some("toml"), None), Ok("fresh".to_owned()));
        // The entry being renamed may keep its name.
        let own = temp.0.join("taken.toml");
        assert_eq!(
            check("taken", Some("toml"), Some(&own)),
            Ok("taken".to_owned())
        );
    }

    #[test]
    fn operations_write_the_folders_files_and_snippets() {
        let temp = Temp::new("ops");
        let root = temp.0.join("snips");
        let write = |op: SnippetOp| op.write().unwrap();

        write(SnippetOp::CreateFolder {
            parent: temp.0.clone(),
            name: "snips".into(),
        });
        write(SnippetOp::CreateFile {
            folder: root.clone(),
            name: "git".into(),
        });
        let file = root.join("git.toml");
        let draft = Draft {
            command: "git checkout {{branch}}".into(),
            params: vec![ParamDraft {
                name: "branch".into(),
                default: "main".into(),
                help: String::new(),
            }],
            ..Draft::of(file.clone(), &sample("git"))
        };
        write(draft.op(&[]).unwrap());
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("git checkout {{branch}}"), "{text}");
        assert!(text.contains("main"), "{text}");

        write(
            Draft {
                current: None,
                name: "status".into(),
                command: "git status".into(),
                ..Draft::new(file.clone())
            }
            .op(&[])
            .unwrap(),
        );
        write(SnippetOp::DeleteSnippet {
            file: file.clone(),
            name: "git".into(),
        });
        let tree = tree::scan(&root, &Origin::Global);
        let names: Vec<_> = tree.files[0]
            .snippets
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["status"]);

        write(SnippetOp::RenameFile {
            file: file.clone(),
            name: "vcs".into(),
        });
        write(SnippetOp::RenameFolder {
            folder: root.clone(),
            name: "renamed".into(),
        });
        assert!(temp.0.join("renamed/vcs.toml").is_file());
        write(SnippetOp::DeleteFile(temp.0.join("renamed/vcs.toml")));
        write(SnippetOp::DeleteFolder(temp.0.join("renamed")));
        assert!(!temp.0.join("renamed").exists());
    }

    #[test]
    fn operations_create_and_move_snippets_and_folders() {
        let temp = Temp::new("category-ops");
        let up = sample("up");
        SnippetOp::CreateSnippet {
            folder: temp.0.join("a"),
            snippet: Box::new(up.clone()),
        }
        .write()
        .unwrap();
        assert!(temp.0.join("a/up.toml").is_file());

        SnippetOp::MoveSnippet {
            file: temp.0.join("a/up.toml"),
            name: "up".into(),
            folder: temp.0.join("b"),
            snippet: Box::new(up),
        }
        .write()
        .unwrap();
        assert!(!temp.0.join("a/up.toml").exists());
        assert!(temp.0.join("b/up.toml").is_file());

        SnippetOp::MoveFolder {
            folder: temp.0.join("b"),
            parent: temp.0.join("a"),
        }
        .write()
        .unwrap();
        assert!(temp.0.join("a/b/up.toml").is_file());
    }

    fn model_tree(temp: &Temp) -> Tree {
        temp.write("top.toml", "command = \"ls\"\n");
        temp.write(
            "docker/compose/up.toml",
            "command = \"docker compose up\"\ndescription = \"Start the stack\"\ntags = [\"Containers\"]\n",
        );
        temp.write("docker/ps.toml", "command = \"docker ps\"\n");
        temp.write("git/log.toml", "command = \"git log\"\n");
        tree::scan(&temp.0, &Origin::Global)
    }

    #[test]
    fn the_categories_are_the_root_and_its_folders_with_their_relative_names() {
        let temp = Temp::new("categories");
        let tree = model_tree(&temp);
        let all = categories(&tree);
        let labels: Vec<String> = all.iter().map(Category::label).collect();
        assert_eq!(labels, ["", "docker", "docker / compose", "git"]);
        assert_eq!(all[0].path, temp.0);
    }

    #[test]
    fn a_folder_is_moved_only_into_folders_of_its_root_outside_itself() {
        let temp = Temp::new("destinations");
        let tree = model_tree(&temp);
        let labels = |folder: &str| -> Vec<String> {
            destinations(&tree, &temp.0.join(folder))
                .iter()
                .map(Category::label)
                .collect()
        };
        // Not itself, not its descendants, not the parent it is in already.
        assert_eq!(labels("docker"), ["git"]);
        assert_eq!(labels("docker/compose"), ["", "git"]);
        assert_eq!(labels("git"), ["docker", "docker / compose"]);
    }

    #[test]
    fn roots_are_labelled_by_kind_and_folder_name_and_told_apart_by_path() {
        let temp = Temp::new("labels");
        temp.write("a/work/x.toml", "command = \"x\"\n");
        temp.write("b/work/y.toml", "command = \"y\"\n");
        temp.write("global/g.toml", "command = \"g\"\n");
        let env = Env {
            global: Some(temp.0.join("global")),
            ..Env::default()
        };
        let folders = [temp.0.join("a/work"), temp.0.join("b/work")];
        let labels = root_labels(&roots(&env, &folders));
        assert_eq!(labels[0].kind, RootKind::Global);
        assert_eq!(labels[0].path, None);
        assert_eq!(labels[1].name, "work");
        assert_eq!(labels[1].path, Some(temp.0.join("a/work")));
        assert_eq!(labels[2].path, Some(temp.0.join("b/work")));
    }

    #[test]
    fn the_search_matches_name_command_description_and_tags_without_case() {
        let temp = Temp::new("filter");
        let tree = model_tree(&temp);
        let found = |query: &str| snippet_names(&filter(&tree, query));
        assert_eq!(found("UP"), ["up"]);
        assert_eq!(found("docker ps"), ["ps"]);
        assert_eq!(found("stack"), ["up"]);
        assert_eq!(found("containers"), ["up"]);
        assert_eq!(found("nothing here"), Vec::<String>::new());
        assert_eq!(snippet_names(&filter(&tree, "  ")).len(), 4);
    }

    #[test]
    fn the_search_drops_the_folders_without_a_result_and_keeps_the_others() {
        let temp = Temp::new("filter-folders");
        let tree = model_tree(&temp);
        let result = filter(&tree, "compose");
        assert_eq!(result.path, tree.path);
        assert!(result.files.is_empty());
        assert_eq!(result.folders.len(), 1);
        assert_eq!(result.folders[0].folders.len(), 1);
        assert!(result.folders[0].files.is_empty());
        assert!(filter(&tree, "zzz").is_empty());
    }

    #[test]
    fn a_snippet_name_is_unique_in_the_whole_root() {
        let temp = Temp::new("unique-name");
        temp.write("a/shared.toml", "command = \"echo\"\n");
        temp.write("b/two.toml", "command = \"two\"\n");
        let tree = tree::scan(&temp.0, &Origin::Global);
        assert_eq!(
            check_snippet_name(&tree, "  fresh ", None),
            Ok("fresh".to_owned())
        );
        // Another folder has it.
        assert_eq!(
            check_snippet_name(&tree, "two", None),
            Err(NameProblem::Taken)
        );
        // The snippet being edited keeps its own name.
        assert_eq!(
            check_snippet_name(&tree, "two", Some("two")),
            Ok("two".to_owned())
        );
        assert_eq!(
            check_snippet_name(&tree, "shared", Some("two")),
            Err(NameProblem::Taken)
        );
        assert_eq!(
            check_snippet_name(&tree, "   ", None),
            Err(NameProblem::Invalid)
        );
    }

    #[test]
    fn the_project_folder_is_created_in_a_dot_graphene_folder() {
        let temp = Temp::new("project-dir");
        SnippetOp::CreateProjectDir(temp.0.clone()).write().unwrap();
        assert!(temp.0.join(".graphene/snippets").is_dir());
        // Created again, it is refused and left alone.
        assert!(SnippetOp::CreateProjectDir(temp.0.clone()).write().is_err());
    }

    fn sample(name: &str) -> Snippet {
        Snippet {
            name: name.into(),
            command: String::new(),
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

    #[test]
    fn the_form_lists_the_parameters_of_the_command_and_keeps_what_was_typed() {
        let mut draft = Draft::new(PathBuf::from("a.toml"));
        draft.command = "ssh {{host}} -p {{port}} {{host}}".into();
        draft.sync_params();
        let names: Vec<_> = draft.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["host", "port"]);

        draft.params[1].default = "22".into();
        draft.command = "ssh -p {{port}} {{user}}".into();
        draft.sync_params();
        assert_eq!(
            draft.params,
            [
                ParamDraft {
                    name: "port".into(),
                    default: "22".into(),
                    help: String::new()
                },
                ParamDraft {
                    name: "user".into(),
                    ..ParamDraft::default()
                },
            ]
        );
    }

    #[test]
    fn the_form_gives_back_the_snippet_it_was_made_from() {
        let mut snippet = sample("deploy");
        snippet.command = "deploy {{env}}".into();
        snippet.description = "Ships it".into();
        snippet.tags = vec!["ops".into(), "prod".into()];
        snippet.author = Some("me".into());
        snippet.params = vec![Param {
            name: "env".into(),
            default: "staging".into(),
            description: "Target".into(),
        }];
        let draft = Draft::of(PathBuf::from("d.toml"), &snippet);
        assert_eq!(draft.tags, "ops, prod");
        assert_eq!(draft.snippet(), snippet);
    }

    #[test]
    fn the_form_drops_empty_optional_values_and_untouched_parameters() {
        let draft = Draft {
            name: " s ".into(),
            command: "echo {{a}} {{b}}".into(),
            tags: " , x ,, ".into(),
            author: "  ".into(),
            params: vec![
                ParamDraft {
                    name: "a".into(),
                    ..ParamDraft::default()
                },
                ParamDraft {
                    name: "b".into(),
                    default: String::new(),
                    help: "Second".into(),
                },
            ],
            ..Draft::new(PathBuf::from("s.toml"))
        };
        let snippet = draft.snippet();
        assert_eq!(snippet.name, "s");
        assert_eq!(snippet.tags, ["x"]);
        assert_eq!(snippet.author, None);
        assert_eq!(snippet.params.len(), 1);
        assert_eq!(snippet.params[0].name, "b");
    }

    #[test]
    fn saving_the_form_adds_or_replaces_and_refuses_a_name_in_use() {
        let new = Draft {
            name: "up".into(),
            command: "docker compose up".into(),
            ..Draft::new(PathBuf::from("d.toml"))
        };
        assert!(matches!(new.op(&[]), Ok(SnippetOp::AddSnippet { .. })));
        assert_eq!(new.op(&["up".into()]), Err(NameProblem::Taken));

        let mut existing = Draft::of(PathBuf::from("d.toml"), &sample("up"));
        // Keeping its own name is fine, even though the file lists it.
        assert!(matches!(
            existing.op(&["up".into()]),
            Ok(SnippetOp::UpdateSnippet { ref name, .. }) if name == "up"
        ));
        existing.name = "down".into();
        assert!(existing.op(&[]).is_ok());
        assert_eq!(existing.op(&["down".into()]), Err(NameProblem::Taken));
        existing.name = "  ".into();
        assert_eq!(existing.op(&[]), Err(NameProblem::Invalid));
    }
}
