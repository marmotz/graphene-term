use super::*;
use crate::snippets::Origin;
use crate::snippets::tree;

#[test]
fn the_home_folder_is_written_as_a_tilde() {
    let home = Path::new("/home/me");
    assert_eq!(shown_path(Path::new("/home/me"), Some(home)), "~");
    assert_eq!(
        shown_path(Path::new("/home/me/work/app"), Some(home)),
        "~/work/app"
    );
    assert_eq!(shown_path(Path::new("/srv/app"), Some(home)), "/srv/app");
    assert_eq!(shown_path(Path::new("/home/me/x"), None), "/home/me/x");
}

#[test]
fn a_new_name_gives_the_operation_of_its_target() {
    let dir = std::env::temp_dir().join(format!("graphene-snippets-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("taken")).unwrap();
    let mut ui = SnippetsUi::default();
    let mut edits = Edits::default();

    ui.start_naming(NameTarget::NewFolder(dir.clone()), "taken".into());
    ui.confirm_naming(&mut edits);
    // Refused: the field stays, with its error.
    assert!(edits.snippet_ops.is_empty());
    assert_eq!(ui.naming.as_ref().unwrap().error, Some(NameProblem::Taken));

    ui.naming.as_mut().unwrap().text = " fresh ".into();
    ui.confirm_naming(&mut edits);
    assert_eq!(
        edits.snippet_ops,
        [SnippetOp::CreateFolder {
            parent: dir.clone(),
            name: "fresh".into()
        }]
    );
    assert!(ui.naming.is_none());

    // A rename that keeps the name changes nothing.
    ui.start_naming(NameTarget::RenameFolder(dir.join("taken")), "taken".into());
    ui.confirm_naming(&mut edits);
    assert_eq!(edits.snippet_ops.len(), 1);
    assert!(ui.naming.is_none());

    ui.start_naming(NameTarget::RenameFolder(dir.join("taken")), "other".into());
    ui.confirm_naming(&mut edits);
    assert_eq!(
        edits.snippet_ops[1],
        SnippetOp::RenameFolder {
            folder: dir.join("taken"),
            name: "other".into()
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_confirmed_deletion_gives_its_operation_and_escape_drops_it() {
    let mut edits = Edits::default();
    let mut ui = SnippetsUi {
        confirm: Some(Confirm::Snippet {
            file: PathBuf::from("/s/a.toml"),
            name: "up".into(),
        }),
        ..SnippetsUi::default()
    };
    assert!(ui.escape());
    assert!(ui.confirm.is_none());
    assert!(!ui.escape());

    ui.confirm = Some(Confirm::Snippet {
        file: PathBuf::from("/s/a.toml"),
        name: "up".into(),
    });
    ui.confirm_delete(&mut edits);
    ui.confirm = Some(Confirm::Folder(PathBuf::from("/s/docker")));
    ui.confirm_delete(&mut edits);
    assert_eq!(
        edits.snippet_ops,
        [
            SnippetOp::DeleteSnippet {
                file: PathBuf::from("/s/a.toml"),
                name: "up".into()
            },
            SnippetOp::DeleteFolder(PathBuf::from("/s/docker")),
        ]
    );
}

#[test]
fn starting_a_form_a_name_or_a_move_drops_what_was_pending() {
    let mut ui = SnippetsUi {
        confirm: Some(Confirm::Folder(PathBuf::from("/s/a"))),
        ..SnippetsUi::default()
    };
    ui.start_naming(NameTarget::NewFolder(PathBuf::from("/s")), String::new());
    assert!(ui.confirm.is_none() && ui.naming.is_some());
    ui.start_snippet(PathBuf::from("/s"));
    assert!(ui.naming.is_none() && ui.draft.is_some());
    assert_eq!(ui.anchor, Some(PathBuf::from("/s")));
    assert!(ui.new_form_in(Path::new("/s")));
    assert!(!ui.new_form_in(Path::new("/s/a")));
    assert!(ui.escape());
    assert!(ui.draft.is_none() && ui.anchor.is_none());
}

#[test]
fn a_move_starts_at_the_first_destination_and_not_where_there_is_none() {
    let dir = std::env::temp_dir().join(format!("graphene-snippets-mv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a")).unwrap();
    std::fs::create_dir_all(dir.join("b")).unwrap();
    let root = Root {
        kind: RootKind::Folder,
        base: dir.clone(),
        dir: dir.clone(),
        configured: None,
        current: false,
        tree: tree::scan(&dir, &Origin::Global),
    };
    let mut ui = SnippetsUi::default();
    ui.start_moving(&root, &dir.join("a"));
    let moving = ui.moving.as_ref().unwrap();
    // Not into the parent it is in already: the other folder is the only choice.
    assert_eq!(moving.to, dir.join("b"));
    assert!(ui.escape() && ui.moving.is_none());

    // The root and the other folder are its parent and a sibling; a lone folder has
    // nowhere to go.
    std::fs::remove_dir_all(dir.join("b")).unwrap();
    let root = Root {
        tree: tree::scan(&dir, &Origin::Global),
        ..root
    };
    ui.start_moving(&root, &dir.join("a"));
    assert!(ui.moving.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clearing_keeps_the_closed_folders_and_the_location() {
    let mut ui = SnippetsUi {
        selected: Some(PathBuf::from("/s")),
        search: "git".into(),
        ..SnippetsUi::default()
    };
    ui.closed.insert(PathBuf::from("/s/docker"));
    ui.start_snippet(PathBuf::from("/s"));
    ui.clear();
    assert!(ui.draft.is_none() && ui.search.is_empty());
    assert_eq!(ui.selected, Some(PathBuf::from("/s")));
    assert!(ui.closed.contains(Path::new("/s/docker")));
}

#[test]
fn a_location_is_named_by_its_kind_and_its_path_tells_two_of_a_name_apart() {
    let home = Some(Path::new("/home/me"));
    let label = |kind, path: Option<&str>| RootLabel {
        kind,
        name: "work".into(),
        current: false,
        path: path.map(PathBuf::from),
    };
    let text = |label: &RootLabel| root_text(Lang::EnUs, label, home).into_string();
    assert_eq!(text(&label(RootKind::Global, None)), "Global snippets");
    assert_eq!(text(&label(RootKind::Project, None)), "Project work");
    assert_eq!(text(&label(RootKind::Folder, None)), "work");
    assert_eq!(
        text(&label(RootKind::Folder, Some("/home/me/a/work"))),
        "work (~/a/work)"
    );
}

#[test]
fn the_current_folder_is_named_by_its_path() {
    let label = RootLabel {
        kind: RootKind::Project,
        name: "work".into(),
        current: true,
        path: Some(PathBuf::from("/home/me/work")),
    };
    assert_eq!(
        root_text(Lang::EnUs, &label, Some(Path::new("/home/me"))).into_string(),
        "Current folder: ~/work"
    );
}

#[test]
fn a_command_is_previewed_by_its_first_line() {
    assert_eq!(preview("git status\ngit log"), "git status");
    assert_eq!(preview("  "), "");
    let long = "x".repeat(COMMAND_PREVIEW + 5);
    assert_eq!(preview(&long).chars().count(), COMMAND_PREVIEW + 1);
    assert!(preview(&long).ends_with('…'));
}

#[test]
fn a_path_is_cut_at_its_start() {
    let within = |max: usize| move |text: &str| text.chars().count() <= max;
    assert_eq!(cut_start("~/a/bb/ccc", within(20)), "~/a/bb/ccc");
    assert_eq!(cut_start("~/a/bb/ccc", within(8)), "\u{2026}/bb/ccc");
    assert_eq!(cut_start("~/a/bb/ccc", within(6)), "\u{2026}/ccc");
    assert_eq!(cut_start("~/a/bb/ccc", within(3)), "\u{2026}cc");
    assert_eq!(cut_start("~/a/bb/ccc", within(0)), "\u{2026}");
}
