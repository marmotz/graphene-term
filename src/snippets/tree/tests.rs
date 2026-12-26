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
