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
use super::{Origin, Snippet};
use crate::config::SnippetsConfig;

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// Folder of a project holding its snippets, relative to the project.
pub const PROJECT_DIR: &str = ".graphene/snippets";
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// Folder of the global snippets, relative to the config directory.
pub const GLOBAL_DIR: &str = "snippets";

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// A problem of a file, with the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProblem {
    pub file: PathBuf,
    pub problem: Problem,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// The snippets found in one folder tree.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Level {
    pub snippets: Vec<Snippet>,
    pub problems: Vec<FileProblem>,
    /// Names of the snippets dropped because an earlier file of the level has them.
    pub duplicates: Vec<String>,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// What [`discover`] found, deepest level first, one snippet per name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Discovery {
    pub snippets: Vec<Snippet>,
    pub problems: Vec<FileProblem>,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// The global folder of snippets, when a config directory can be resolved.
pub fn global_dir() -> Option<PathBuf> {
    crate::config::config_dir().map(|dir| dir.join(GLOBAL_DIR))
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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
    discovery
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
fn depth(path: &Path) -> usize {
    path.components()
        .filter(|component| matches!(component, Component::Normal(_)))
        .count()
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
fn expand_home(path: &Path, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A temporary folder removed on drop.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("graphene-snippets-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir.canonicalize().unwrap())
        }

        fn path(&self) -> &Path {
            &self.0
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

    fn config(project: bool, folders: Vec<PathBuf>) -> SnippetsConfig {
        SnippetsConfig { project, folders }
    }

    fn command(text: &str) -> String {
        format!("command = \"{text}\"\n")
    }

    fn find<'a>(discovery: &'a Discovery, name: &str) -> &'a Snippet {
        discovery.snippets.iter().find(|s| s.name == name).unwrap()
    }

    #[test]
    fn the_whole_ancestry_is_walked_and_the_deepest_wins() {
        let temp = Temp::new("ancestry");
        temp.write("a/.graphene/snippets/up.toml", &command("up"));
        temp.write("a/.graphene/snippets/same.toml", &command("outer"));
        temp.write("a/b/c/.graphene/snippets/same.toml", &command("inner"));
        let cwd = temp.path().join("a/b/c/d");
        fs::create_dir_all(&cwd).unwrap();

        let found = discover(Some(&cwd), &config(true, vec![]), None, None);

        assert_eq!(found.snippets.len(), 2);
        assert_eq!(find(&found, "same").command, "inner");
        assert_eq!(
            find(&found, "same").origin,
            Origin::Dir(temp.path().join("a/b/c"))
        );
        assert_eq!(
            find(&found, "up").origin,
            Origin::Dir(temp.path().join("a"))
        );
        assert_eq!(found.snippets[0].name, "same");
    }

    #[test]
    fn projects_are_ignored_when_turned_off() {
        let temp = Temp::new("noproject");
        temp.write("p/.graphene/snippets/a.toml", &command("a"));
        let global = temp.path().join("global");
        temp.write("global/g.toml", &command("g"));

        let found = discover(
            Some(&temp.path().join("p")),
            &config(false, vec![]),
            Some(&global),
            None,
        );

        assert_eq!(found.snippets.len(), 1);
        assert_eq!(found.snippets[0].name, "g");
        assert_eq!(found.snippets[0].origin, Origin::Global);
    }

    #[test]
    fn global_comes_last_and_loses_by_name() {
        let temp = Temp::new("global");
        temp.write("p/.graphene/snippets/x.toml", &command("project"));
        temp.write("global/x.toml", &command("global"));
        let global = temp.path().join("global");

        let found = discover(
            Some(&temp.path().join("p")),
            &config(true, vec![]),
            Some(&global),
            None,
        );

        assert_eq!(found.snippets.len(), 1);
        assert_eq!(found.snippets[0].command, "project");
    }

    #[test]
    fn without_a_directory_only_the_global_level_is_loaded() {
        let temp = Temp::new("nocwd");
        temp.write("global/g.toml", &command("g"));
        let found = discover(
            None,
            &config(true, vec![]),
            Some(&temp.path().join("global")),
            None,
        );
        assert_eq!(found.snippets.len(), 1);
    }

    #[test]
    fn a_folder_of_snippets_applies_below_it_only() {
        let temp = Temp::new("folders");
        temp.write("team/s.toml", &command("team"));
        let folder = temp.path().join("team");
        let inside = temp.path().join("team/repo");
        fs::create_dir_all(&inside).unwrap();
        let outside = temp.path().join("other");
        fs::create_dir_all(&outside).unwrap();
        let cfg = config(true, vec![folder.clone()]);

        let below = discover(Some(&inside), &cfg, None, None);
        let at = discover(Some(&folder), &cfg, None, None);
        let away = discover(Some(&outside), &cfg, None, None);

        assert_eq!(below.snippets.len(), 1);
        assert_eq!(below.snippets[0].origin, Origin::Dir(folder));
        assert_eq!(at.snippets.len(), 1);
        assert!(away.snippets.is_empty());
    }

    #[test]
    fn a_project_listed_in_folders_adds_nothing_of_its_own() {
        let temp = Temp::new("projectfolder");
        temp.write("p/.graphene/snippets/a.toml", &command("a"));
        temp.write("p/stray.toml", &command("stray"));
        let project = temp.path().join("p");

        let found = discover(
            Some(&project),
            &config(true, vec![project.clone()]),
            None,
            None,
        );

        assert_eq!(found.snippets.len(), 1);
        assert_eq!(found.snippets[0].name, "a");
    }

    #[test]
    fn a_folder_competes_with_projects_by_depth() {
        let temp = Temp::new("depth");
        temp.write("a/.graphene/snippets/x.toml", &command("project"));
        temp.write("a/b/team/x.toml", &command("folder"));
        let cwd = temp.path().join("a/b/team/c");
        fs::create_dir_all(&cwd).unwrap();
        let cfg = config(true, vec![temp.path().join("a/b/team")]);

        let found = discover(Some(&cwd), &cfg, None, None);

        assert_eq!(found.snippets.len(), 1);
        assert_eq!(found.snippets[0].command, "folder");
    }

    #[test]
    fn a_leading_tilde_is_expanded_with_the_home_folder() {
        let temp = Temp::new("tilde");
        temp.write("home/snips/s.toml", &command("s"));
        let cwd = temp.path().join("home/snips/x");
        fs::create_dir_all(&cwd).unwrap();
        let cfg = config(true, vec![PathBuf::from("~/snips")]);

        let found = discover(Some(&cwd), &cfg, None, Some(&temp.path().join("home")));

        assert_eq!(found.snippets.len(), 1);
    }

    #[test]
    fn duplicates_at_one_level_keep_the_first_sorted_path() {
        let temp = Temp::new("dupes");
        temp.write("d/b.toml", "name = \"x\"\ncommand = \"second\"\n");
        temp.write("d/a/z.toml", "name = \"x\"\ncommand = \"first\"\n");

        let level = load_dir(&temp.path().join("d"), &Origin::Global);

        assert_eq!(level.snippets.len(), 1);
        assert_eq!(level.snippets[0].command, "first");
        assert_eq!(level.duplicates, ["x"]);
    }

    #[test]
    fn subfolders_are_read_and_other_files_ignored() {
        let temp = Temp::new("tree");
        temp.write("d/docker/exec.toml", &command("exec"));
        temp.write("d/notes.md", "# not a snippet");
        temp.write("d/data.json", "{}");

        let level = load_dir(&temp.path().join("d"), &Origin::Global);

        assert_eq!(level.snippets.len(), 1);
        assert_eq!(level.snippets[0].name, "exec");
        assert!(level.problems.is_empty());
    }

    #[test]
    fn an_invalid_file_is_skipped_and_reported() {
        let temp = Temp::new("invalid");
        temp.write("d/bad.toml", "command = \n");
        let good = temp.write("d/good.toml", &command("ok"));

        let level = load_dir(&temp.path().join("d"), &Origin::Global);

        assert_eq!(level.snippets.len(), 1);
        assert_eq!(level.problems.len(), 1);
        assert!(level.problems[0].file.ends_with("bad.toml"));
        assert_ne!(level.problems[0].file, good);
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_are_followed_and_loops_stop() {
        let temp = Temp::new("symlink");
        temp.write("real/s.toml", &command("s"));
        temp.write("d/own.toml", &command("own"));
        std::os::unix::fs::symlink(temp.path().join("real"), temp.path().join("d/link")).unwrap();
        std::os::unix::fs::symlink(temp.path().join("d"), temp.path().join("d/loop")).unwrap();

        let level = load_dir(&temp.path().join("d"), &Origin::Global);

        let mut names: Vec<_> = level.snippets.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["own", "s"]);
    }

    #[test]
    fn the_global_folder_is_snippets_in_the_config_directory() {
        assert!(global_dir().is_none_or(|dir| dir.ends_with(GLOBAL_DIR)));
    }

    #[test]
    fn a_missing_folder_gives_an_empty_level() {
        let level = load_dir(Path::new("/nonexistent/graphene/snippets"), &Origin::Global);
        assert_eq!(level, Level::default());
    }
}
