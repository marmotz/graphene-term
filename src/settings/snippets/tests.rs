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

fn active(temp: &Temp, dir: &str) -> Env {
    Env {
        global: Some(temp.0.join("global")),
        active_dir: Some(temp.0.join(dir)),
        ..Env::default()
    }
}

#[test]
fn the_current_folder_comes_after_the_global_one_before_it_has_snippets() {
    let temp = Temp::new("current");
    temp.write("plain/x", "");

    let roots = roots(&active(&temp, "plain"), &[]);
    assert_eq!(kinds(&roots), [RootKind::Global, RootKind::Project]);
    assert!(!roots[0].current && roots[1].current);
    assert_eq!(roots[1].base, temp.0.join("plain"));
    assert_eq!(roots[1].dir, temp.0.join("plain/.graphene/snippets"));
    assert_eq!(roots[1].configured, None);
    assert!(roots[1].tree.is_empty());
    assert!(!roots[1].dir.exists(), "nothing is created by looking");
}

#[test]
fn the_current_folder_of_a_known_location_is_moved_up_and_listed_once() {
    let temp = Temp::new("current-dup");
    temp.write("app/.graphene/snippets/a.toml", "command = \"a\"\n");
    temp.write("other/.graphene/snippets/b.toml", "command = \"b\"\n");
    let env = Env {
        pane_dirs: vec![temp.0.join("other")],
        ..active(&temp, "app")
    };
    let found = roots(&env, &[temp.0.join("app")]);
    assert_eq!(found.len(), 3);
    assert!(found[1].current);
    assert_eq!(found[1].base, temp.0.join("app"));
    // It can still be removed from the added folders.
    assert_eq!(found[1].configured, Some(temp.0.join("app")));
    assert_eq!(found[1].tree.files.len(), 1);
    assert!(!found[2].current);
}

#[test]
fn the_folder_under_a_project_is_listed_beside_it() {
    let temp = Temp::new("current-sub");
    temp.write("app/.graphene/snippets/a.toml", "command = \"a\"\n");
    temp.write("app/src/x", "");
    let env = Env {
        pane_dirs: vec![temp.0.join("app/src")],
        ..active(&temp, "app/src")
    };
    let found = roots(&env, &[]);
    assert_eq!(found.len(), 3);
    assert_eq!(found[1].base, temp.0.join("app/src"));
    assert!(found[1].current && !found[2].current);
    assert_eq!(found[2].base, temp.0.join("app"));
}

#[test]
fn no_current_folder_is_added_without_one_or_inside_a_folder_of_snippets() {
    let temp = Temp::new("current-none");
    temp.write("plain/x", "");
    temp.write("global/g.toml", "command = \"g\"\n");
    assert!(roots(&active(&temp, "missing"), &[]).len() == 1);
    for (dir, folders) in [("global", vec![]), ("plain", vec![temp.0.join("plain")])] {
        let found = roots(&active(&temp, dir), &folders);
        assert!(found.iter().all(|root| !root.current), "{dir}: {found:?}");
    }
}

#[test]
fn the_first_snippet_of_the_current_folder_creates_its_folders() {
    let temp = Temp::new("current-first");
    temp.write("plain/x", "");
    let env = active(&temp, "plain");
    let root = roots(&env, &[]).remove(1);
    SnippetOp::CreateSnippet {
        folder: root.tree.path.clone(),
        snippet: Box::new(sample("first")),
    }
    .write()
    .unwrap();
    let root = roots(&env, &[]).remove(1);
    assert!(root.current && root.dir.is_dir());
    assert_eq!(snippet_names(&root.tree), ["first"]);
}

#[test]
fn the_current_folder_is_named_by_its_path_apart_from_the_homonyms() {
    let temp = Temp::new("current-label");
    temp.write("a/app/x", "");
    temp.write("b/app/.graphene/snippets/a.toml", "command = \"a\"\n");
    let env = Env {
        pane_dirs: vec![temp.0.join("b/app")],
        ..active(&temp, "a/app")
    };
    let labels = root_labels(&roots(&env, &[]));
    assert!(labels[1].current);
    assert_eq!(labels[1].path, Some(temp.0.join("a/app")));
    assert!(!labels[2].current);
    assert_eq!(labels[2].path, None);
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
    temp.write("dir/x", "");
    let check = |name: &str, keep: Option<&Path>| check_name(&temp.0, name, keep);
    assert_eq!(check("  ", None), Err(NameProblem::Invalid));
    assert_eq!(check("a/b", None), Err(NameProblem::Invalid));
    assert_eq!(check("..", None), Err(NameProblem::Invalid));
    assert_eq!(check("dir", None), Err(NameProblem::Taken));
    assert_eq!(check(" fresh ", None), Ok("fresh".to_owned()));
    // The folder being renamed may keep its name.
    let own = temp.0.join("dir");
    assert_eq!(check("dir", Some(&own)), Ok("dir".to_owned()));
}

#[test]
fn operations_write_the_folders_and_the_snippets() {
    let temp = Temp::new("ops");
    let root = temp.0.join("snips");
    let write = |op: SnippetOp| op.write().unwrap();

    write(SnippetOp::CreateFolder {
        parent: temp.0.clone(),
        name: "snips".into(),
    });
    let tree = tree::scan(&root, &Origin::Global);
    let draft = Draft {
        name: "git".into(),
        command: "git checkout {{branch}}".into(),
        params: vec![ParamDraft {
            name: "branch".into(),
            default: "main".into(),
            help: String::new(),
        }],
        ..Draft::new(root.clone())
    };
    write(draft.op(&tree).unwrap());
    let file = root.join("git.toml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("git checkout {{branch}}"), "{text}");
    assert!(text.contains("main"), "{text}");

    let tree = tree::scan(&root, &Origin::Global);
    write(
        Draft {
            name: "status".into(),
            command: "git status".into(),
            ..Draft::new(root.clone())
        }
        .op(&tree)
        .unwrap(),
    );
    write(SnippetOp::DeleteSnippet {
        file: file.clone(),
        name: "git".into(),
    });
    let tree = tree::scan(&root, &Origin::Global);
    let names = snippet_names(&tree);
    assert_eq!(names, ["status"]);

    write(SnippetOp::RenameFolder {
        folder: root.clone(),
        name: "renamed".into(),
    });
    assert!(temp.0.join("renamed/status.toml").is_file());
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
fn the_search_matches_the_snippets_without_case_and_drops_the_folders_without_a_result() {
    let temp = Temp::new("filter");
    let tree = model_tree(&temp);
    // Name, command, description and tags are searched.
    let found = |query: &str| snippet_names(&filter(&tree, query));
    assert_eq!(found("UP"), ["up"]);
    assert_eq!(found("docker ps"), ["ps"]);
    assert_eq!(found("stack"), ["up"]);
    assert_eq!(found("containers"), ["up"]);
    assert_eq!(found("nothing here"), Vec::<String>::new());
    assert_eq!(snippet_names(&filter(&tree, "  ")).len(), 4);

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
    let mut draft = Draft::new(PathBuf::from("a"));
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
    let draft = Draft::of(PathBuf::from("d/d.toml"), PathBuf::from("d"), &snippet);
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
        ..Draft::new(PathBuf::from("s"))
    };
    let snippet = draft.snippet();
    assert_eq!(snippet.name, "s");
    assert_eq!(snippet.tags, ["x"]);
    assert_eq!(snippet.author, None);
    assert_eq!(snippet.params.len(), 1);
    assert_eq!(snippet.params[0].name, "b");
}

#[test]
fn saving_the_form_creates_replaces_or_moves_and_refuses_a_name_in_use() {
    let temp = Temp::new("form-op");
    temp.write("a/up.toml", "command = \"up\"\n");
    temp.write("b/down.toml", "command = \"down\"\n");
    let tree = tree::scan(&temp.0, &Origin::Global);
    let (a, b) = (temp.0.join("a"), temp.0.join("b"));

    let new = Draft {
        name: "fresh".into(),
        command: "echo".into(),
        ..Draft::new(a.clone())
    };
    assert!(matches!(
        new.op(&tree),
        Ok(SnippetOp::CreateSnippet { ref folder, .. }) if *folder == a
    ));
    // A name of another folder is refused too.
    let taken = Draft {
        name: "down".into(),
        ..Draft::new(a.clone())
    };
    assert_eq!(taken.op(&tree), Err(NameProblem::Taken));

    let mut existing = Draft::of(a.join("up.toml"), a.clone(), &sample("up"));
    // Keeping its own name is fine.
    assert!(matches!(
        existing.op(&tree),
        Ok(SnippetOp::UpdateSnippet { ref name, .. }) if name == "up"
    ));
    existing.name = "down".into();
    assert_eq!(existing.op(&tree), Err(NameProblem::Taken));
    existing.name = "renamed".into();
    assert!(matches!(
        existing.op(&tree),
        Ok(SnippetOp::UpdateSnippet { .. })
    ));
    // Another category moves it.
    existing.category = b.clone();
    assert!(matches!(
        existing.op(&tree),
        Ok(SnippetOp::MoveSnippet { ref folder, ref name, .. }) if *folder == b && name == "up"
    ));
    existing.name = "  ".into();
    assert_eq!(existing.op(&tree), Err(NameProblem::Invalid));
}
