//! The folders, files and snippets of one root, as the editor of the settings tab shows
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
mod tests {
    use std::fs;

    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "graphene-snippets-tree-{name}-{}",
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

    fn names(tree: &Tree) -> Vec<&str> {
        tree.files
            .iter()
            .flat_map(|file| file.snippets.iter().map(|snippet| snippet.name.as_str()))
            .collect()
    }

    #[test]
    fn a_missing_folder_is_an_empty_tree() {
        let tree = scan(Path::new("/nonexistent/graphene"), &Origin::Global);
        assert!(tree.is_empty());
    }

    #[test]
    fn the_tree_keeps_empty_folders_and_sorts_by_name() {
        let temp = Temp::new("shape");
        temp.write("b.toml", "command = \"b\"\n");
        temp.write("a.toml", "command = \"a\"\n");
        temp.write("docker/up.toml", "command = \"up\"\n");
        temp.write("notes.txt", "not a snippet");
        fs::create_dir_all(temp.0.join("empty")).unwrap();

        let tree = scan(&temp.0, &Origin::Global);
        assert_eq!(names(&tree), ["a", "b"]);
        let folders: Vec<_> = tree
            .folders
            .iter()
            .map(|folder| folder.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(folders, ["docker", "empty"]);
        assert_eq!(names(&tree.folders[0]), ["up"]);
        assert!(tree.folders[1].is_empty());
    }

    #[test]
    fn a_file_keeps_its_path_and_its_problems() {
        let temp = Temp::new("problems");
        let bad = temp.write("bad.toml", "command = [");
        let nameless = temp.write("many.toml", "[[snippets]]\ncommand = \"x\"\n");

        let tree = scan(&temp.0, &Origin::Global);
        let bad_file = tree.files.iter().find(|f| f.path == bad).unwrap();
        assert!(matches!(
            bad_file.notices.as_slice(),
            [Notice::Problem(Problem::Syntax(_))]
        ));
        assert!(bad_file.notices[0].is_error());
        let many = tree.files.iter().find(|f| f.path == nameless).unwrap();
        assert_eq!(
            many.notices,
            [Notice::Problem(Problem::MissingName { index: 0 })]
        );
    }

    #[test]
    fn the_later_file_of_a_name_is_marked_as_a_duplicate() {
        let temp = Temp::new("duplicates");
        temp.write("a.toml", "name = \"up\"\ncommand = \"first\"\n");
        temp.write("z/b.toml", "name = \"up\"\ncommand = \"second\"\n");
        temp.write(
            "c.toml",
            "[[snippets]]\nname = \"x\"\ncommand = \"1\"\n[[snippets]]\nname = \"x\"\ncommand = \"2\"\n",
        );

        let tree = scan(&temp.0, &Origin::Global);
        assert!(tree.files[0].notices.is_empty());
        assert_eq!(tree.files[1].notices, [Notice::Duplicate("x".into())]);
        assert_eq!(
            tree.folders[0].files[0].notices,
            [Notice::Duplicate("up".into())]
        );
        assert!(tree.folders[0].files[0].notices[0].is_error());
    }

    #[test]
    fn a_declared_parameter_the_command_does_not_use_is_a_warning() {
        let temp = Temp::new("unused");
        temp.write(
            "run.toml",
            "command = \"echo {{who}}\"\n[params.who]\ndefault = \"me\"\n[params.extra]\ndefault = \"\"\n",
        );

        let tree = scan(&temp.0, &Origin::Global);
        let notices = &tree.files[0].notices;
        assert_eq!(
            notices,
            &[Notice::UnusedParam {
                snippet: "run".into(),
                param: "extra".into()
            }]
        );
        assert!(!notices[0].is_error());
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_to_a_parent_does_not_loop() {
        let temp = Temp::new("loop");
        temp.write("a.toml", "command = \"a\"\n");
        std::os::unix::fs::symlink(&temp.0, temp.0.join("again")).unwrap();

        let tree = scan(&temp.0, &Origin::Global);
        assert_eq!(names(&tree), ["a"]);
        assert!(tree.folders.iter().all(|folder| folder.files.is_empty()));
    }
}
