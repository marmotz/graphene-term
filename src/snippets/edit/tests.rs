use super::*;
use crate::snippets::{Origin, file};

const TODAY: LocalDate = LocalDate {
    year: 2026,
    month: 12,
    day: 9,
};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-snippets-edit-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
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

fn snippet(name: &str, command: &str) -> Snippet {
    Snippet {
        name: name.into(),
        command: command.into(),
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

fn param(name: &str, default: &str, description: &str) -> Param {
    Param {
        name: name.into(),
        default: default.into(),
        description: description.into(),
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn parsed(path: &Path) -> file::Parsed {
    let parsed = file::parse(&read(path), &stem(path), &Origin::Global);
    assert_eq!(parsed.problems, Vec::new(), "{}", read(path));
    parsed
}

fn save_at(file: &Path, current: Option<&str>, snippet: &Snippet) -> Result<(), ConfigError> {
    save(file, current, snippet, Some(TODAY))
}

fn message(result: Result<impl std::fmt::Debug, ConfigError>) -> String {
    format!("{:?}", result.unwrap_err().detail)
}

#[test]
fn names_cannot_hold_a_path() {
    assert!(is_valid_name("docker"));
    assert!(is_valid_name("my snippets"));
    for bad in ["", "  ", ".", "..", "a/b", "a\\b", "a\0b"] {
        assert!(!is_valid_name(bad), "{bad:?}");
    }
}

#[test]
fn folders_are_created_renamed_and_deleted() {
    let temp = Temp::new("folders");
    let created = create_folder(&temp.0.join("snippets"), "docker").unwrap();
    assert!(created.is_dir());

    let renamed = rename_folder(&created, "containers").unwrap();
    assert!(!created.exists());
    assert_eq!(renamed, temp.0.join("snippets/containers"));
    temp.write("snippets/containers/up.toml", "command = \"up\"\n");

    delete_folder(&renamed).unwrap();
    assert!(!renamed.exists());
}

#[test]
fn a_folder_is_not_created_or_renamed_over_another_nor_with_a_bad_name() {
    let temp = Temp::new("folder-refused");
    let a = create_folder(&temp.0, "a").unwrap();
    create_folder(&temp.0, "b").unwrap();

    assert!(message(create_folder(&temp.0, "a")).contains("already exists"));
    assert!(message(rename_folder(&a, "b")).contains("already exists"));
    assert!(message(create_folder(&temp.0, "x/y")).contains("not a valid name"));
    assert!(message(rename_folder(&a, "..")).contains("not a valid name"));
    assert!(a.is_dir());
}

#[test]
fn a_snippet_is_created_in_its_own_file_named_after_it() {
    let temp = Temp::new("create-snippet");
    let folder = temp.0.join("docker");
    let file = create_snippet_at(&folder, &snippet("up", "docker up"), Some(TODAY)).unwrap();
    assert_eq!(file, folder.join("up.toml"));
    assert!(!read(&file).contains("name"), "{}", read(&file));
    let parsed = parsed(&file);
    assert_eq!(parsed.snippets[0].name, "up");
    assert_eq!(parsed.snippets[0].command, "docker up");
}

#[test]
fn a_created_snippet_gets_a_free_file_name_and_keeps_its_name() {
    let temp = Temp::new("create-collision");
    let one = create_snippet_at(&temp.0, &snippet("a/b", "x"), Some(TODAY)).unwrap();
    assert_eq!(one, temp.0.join("a-b.toml"));
    assert_eq!(parsed(&one).snippets[0].name, "a/b");
    let two = create_snippet_at(&temp.0, &snippet("a/b", "y"), Some(TODAY)).unwrap();
    let three = create_snippet_at(&temp.0, &snippet("a/b", "z"), Some(TODAY)).unwrap();
    assert_eq!(two, temp.0.join("a-b-2.toml"));
    assert_eq!(three, temp.0.join("a-b-3.toml"));
    assert_eq!(parsed(&three).snippets[0].name, "a/b");
    let dots = create_snippet_at(&temp.0, &snippet("..", "x"), Some(TODAY)).unwrap();
    assert_eq!(dots, temp.0.join("snippet.toml"));
    assert_eq!(parsed(&dots).snippets[0].name, "..");
    assert!(message(create_snippet_at(&temp.0, &snippet("  ", "x"), None)).contains("name"));
}

#[test]
fn a_root_snippet_moves_with_its_comments_and_unknown_keys() {
    let temp = Temp::new("move-root");
    let source = temp.write(
        "a/up.toml",
        "# my comment\ncommand = \"up\" # trailing\nextra = 1\n[params.x]\ndefault = \"1\"\n",
    );
    let target = temp.0.join("b");
    let mut moved = snippet("up", "up");
    moved.params = vec![param("x", "1", "")];
    let file = move_snippet_at(&source, "up", &target, &moved, Some(TODAY)).unwrap();
    assert_eq!(file, target.join("up.toml"));
    assert!(!source.exists());
    let text = read(&file);
    assert!(text.contains("# my comment"), "{text}");
    assert!(text.contains("# trailing"), "{text}");
    assert!(text.contains("extra = 1"), "{text}");
    assert!(text.contains("[params.x]"), "{text}");
    let kept = file::parse(&text, &stem(&file), &Origin::Global);
    assert_eq!(kept.snippets[0].name, "up");
    assert_eq!(kept.snippets[0].params.len(), 1);
}

#[test]
fn a_snippet_moves_out_of_an_array_file_and_the_others_stay() {
    let temp = Temp::new("move-array");
    let source = temp.write(
            "a/many.toml",
            "[[snippets]]\nname = \"one\"\ncommand = \"1\"\n\n# second\n[[snippets]]\nname = \"two\"\ncommand = \"2\"\nextra = true\n",
        );
    let target = temp.0.join("b");
    let file = move_snippet_at(&source, "two", &target, &snippet("two", "2"), Some(TODAY)).unwrap();
    let text = read(&file);
    assert!(text.contains("extra = true"), "{text}");
    assert!(!text.contains("snippets"), "{text}");
    let moved = file::parse(&text, &stem(&file), &Origin::Global);
    assert_eq!(moved.snippets[0].name, "two");
    let rest = parsed(&source);
    assert_eq!(rest.snippets.len(), 1);
    assert_eq!(rest.snippets[0].name, "one");
}

#[test]
fn a_single_snippet_array_file_moves_whole_and_a_taken_file_name_gets_a_suffix() {
    let temp = Temp::new("move-whole");
    let source = temp.write(
        "a/x.toml",
        "# top\n[[snippets]]\nname = \"up\"\ncommand = \"1\"\n",
    );
    temp.write("b/up.toml", "command = \"other\"\n");
    let file = move_snippet_at(
        &source,
        "up",
        &temp.0.join("b"),
        &snippet("up", "1"),
        Some(TODAY),
    )
    .unwrap();
    assert_eq!(file, temp.0.join("b/up-2.toml"));
    assert!(
        read(&file).starts_with("# top\n[[snippets]]"),
        "{}",
        read(&file)
    );
    assert_eq!(parsed(&file).snippets[0].name, "up");
    assert!(!source.exists());
    assert_eq!(read(&temp.0.join("b/up.toml")), "command = \"other\"\n");
}

#[test]
fn moving_a_missing_snippet_changes_nothing() {
    let temp = Temp::new("move-missing");
    let source = temp.write("a/up.toml", "command = \"up\"\n");
    let target = temp.0.join("b");
    assert!(
        message(move_snippet_at(
            &source,
            "nope",
            &target,
            &snippet("nope", "x"),
            None
        ))
        .contains("no snippet")
    );
    assert!(source.exists());
    assert!(!target.exists());
}

#[test]
fn a_folder_moves_into_another_but_not_over_one_nor_into_itself() {
    let temp = Temp::new("move-folder");
    let docker = temp.0.join("docker");
    temp.write("docker/compose/up.toml", "command = \"up\"\n");
    temp.write("vcs/docker/x.toml", "command = \"x\"\n");
    let vcs = temp.0.join("vcs");
    let ops = temp.0.join("ops");
    fs::create_dir_all(&ops).unwrap();

    assert!(message(move_folder(&docker, &vcs)).contains("already exists"));
    assert!(message(move_folder(&docker, &docker)).contains("itself"));
    assert!(message(move_folder(&docker, &docker.join("compose"))).contains("itself"));
    assert!(docker.is_dir());

    let moved = move_folder(&docker, &ops).unwrap();
    assert_eq!(moved, ops.join("docker"));
    assert!(!docker.exists());
    assert!(ops.join("docker/compose/up.toml").is_file());
}

#[test]
fn updating_a_root_snippet_keeps_its_comments_and_stamps_the_date() {
    let temp = Temp::new("update-root");
    let file = temp.write(
            "up.toml",
            "# Start the stack.\ncommand = 'docker compose up'   # the command\ndescription = \"Up\"\n\n# tail comment\n",
        );
    let mut changed = snippet("up", "docker compose up -d");
    changed.description = "Up".into();
    save_at(&file, Some("up"), &changed).unwrap();

    let text = read(&file);
    assert!(text.starts_with("# Start the stack.\ncommand = \"docker compose up -d\""));
    assert!(text.contains("   # the command"));
    assert!(text.contains("description = \"Up\"\n"));
    assert!(text.contains("updated = 2026-12-09"));
    assert!(text.ends_with("# tail comment\n"));
    assert!(!text.contains("name ="));
    let snippets = parsed(&file).snippets;
    assert_eq!(snippets[0].name, "up");
    assert_eq!(snippets[0].command, "docker compose up -d");
    assert_eq!(snippets[0].updated.unwrap().to_string(), "2026-12-09");
}

#[test]
fn a_value_that_does_not_change_keeps_its_quotes() {
    let temp = Temp::new("same-quotes");
    let file = temp.write("up.toml", "command = 'echo \"hi\"'\n");
    save_at(&file, Some("up"), &snippet("up", "echo \"hi\"")).unwrap();
    assert!(read(&file).starts_with("command = 'echo \"hi\"'\n"));
}

#[test]
fn the_updated_date_is_replaced_at_every_save() {
    let temp = Temp::new("updated");
    let file = temp.write("up.toml", "command = \"up\"\nupdated = 2020-01-02  # old\n");
    save_at(&file, Some("up"), &snippet("up", "up")).unwrap();
    let text = read(&file);
    assert!(text.contains("updated = 2026-12-09  # old"), "{text}");
    assert!(!text.contains("2020"));
}

#[test]
fn without_a_known_date_updated_is_left_alone() {
    let temp = Temp::new("no-date");
    let file = temp.write("up.toml", "command = \"up\"\nupdated = 2020-01-02\n");
    save(&file, Some("up"), &snippet("up", "up -d"), None).unwrap();
    assert!(read(&file).contains("updated = 2020-01-02"));
}

#[test]
fn renaming_a_root_snippet_writes_its_name() {
    let temp = Temp::new("rename-root");
    let file = temp.write("up.toml", "command = \"up\"\n");
    save_at(&file, Some("up"), &snippet("start", "up")).unwrap();
    let snippets = parsed(&file).snippets;
    assert_eq!(snippets[0].name, "start");
    assert!(read(&file).contains("name = \"start\""));
}

#[test]
fn a_multi_line_command_is_written_as_a_multi_line_string() {
    let temp = Temp::new("multiline");
    let file = temp.write("up.toml", "command = \"up\"\n");
    save_at(&file, Some("up"), &snippet("up", "cd app\nmake up\n")).unwrap();
    let text = read(&file);
    assert!(text.contains("\"\"\""), "{text}");
    assert_eq!(parsed(&file).snippets[0].command, "cd app\nmake up\n");
}

#[test]
fn the_optional_keys_are_written_and_removed() {
    let temp = Temp::new("optional");
    let file = temp.write(
        "up.toml",
        "command = \"up\"\ndescription = \"old\"\ntags = [\"a\"]\nauthor = \"me\"\n",
    );
    let mut changed = snippet("up", "up");
    changed.tags = vec!["x".into(), "y".into()];
    changed.url = Some("https://example.org".into());
    changed.mail = Some("me@example.org".into());
    save_at(&file, Some("up"), &changed).unwrap();

    let text = read(&file);
    assert!(!text.contains("description"));
    assert!(!text.contains("author"));
    let saved = &parsed(&file).snippets[0];
    assert_eq!(saved.tags, ["x", "y"]);
    assert_eq!(saved.url.as_deref(), Some("https://example.org"));
    assert_eq!(saved.mail.as_deref(), Some("me@example.org"));
    assert_eq!(saved.author, None);
}

#[test]
fn the_parameters_are_written_updated_and_removed() {
    let temp = Temp::new("params");
    let file = temp.write(
            "co.toml",
            "command = \"git checkout {{branch}} {{old}}\"\n\n# the branch\n[params.branch]\ndefault = \"main\"  # usual\ndescription = \"Branch\"\n\n[params.old]\ndefault = \"x\"\n",
        );
    let mut changed = snippet("co", "git checkout {{branch}} {{new}}");
    changed.params = vec![
        param("branch", "develop", "Branch"),
        param("new", "", "A new one"),
    ];
    save_at(&file, Some("co"), &changed).unwrap();

    let text = read(&file);
    assert!(text.contains("# the branch\n[params.branch]"), "{text}");
    assert!(text.contains("default = \"develop\"  # usual"), "{text}");
    assert!(!text.contains("old"), "{text}");
    let saved = &parsed(&file).snippets[0];
    assert_eq!(
        saved.params,
        [
            param("branch", "develop", "Branch"),
            param("new", "", "A new one")
        ]
    );

    changed.params.clear();
    save_at(&file, Some("co"), &changed).unwrap();
    assert!(!read(&file).contains("params"));
}

#[test]
fn adding_to_a_root_file_turns_it_into_snippets_tables() {
    let temp = Temp::new("add-root");
    let file = temp.write(
            "docker.toml",
            "# Containers.\ncommand = \"docker ps\"  # list\ntags = [\"docker\"]\n\n[params.all]\ndefault = \"-a\"\n",
        );
    let mut second = snippet("images", "docker images");
    second.description = "Images".into();
    add_snippet_at(&file, &second);

    let text = read(&file);
    assert!(text.contains("# Containers.\n[[snippets]]"), "{text}");
    assert!(
        text.contains("name = \"docker\"\ncommand = \"docker ps\"  # list"),
        "{text}"
    );
    assert!(text.contains("[snippets.params.all]"), "{text}");
    assert!(text.contains("updated = 2026-12-09"));
    let snippets = parsed(&file).snippets;
    assert_eq!(
        snippets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["docker", "images"]
    );
    assert_eq!(snippets[0].tags, ["docker"]);
    assert_eq!(snippets[0].params, [param("all", "-a", "")]);
    assert_eq!(snippets[1].description, "Images");
}

fn add_snippet_at(file: &Path, snippet: &Snippet) {
    save_at(file, None, snippet).unwrap();
}

#[test]
fn a_root_name_given_in_the_file_is_kept_when_adding() {
    let temp = Temp::new("add-named");
    let file = temp.write("f.toml", "name = \"first\"\ncommand = \"a\"\n");
    add_snippet_at(&file, &snippet("second", "b"));
    let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["first", "second"]);
    assert_eq!(read(&file).matches("name =").count(), 2);
}

#[test]
fn adding_to_a_snippets_file_keeps_the_other_snippets_as_they_are() {
    let temp = Temp::new("add-array");
    let original = "# my snippets\n\n[[snippets]]\nname = 'a'   # first\ncommand = 'echo a'\n";
    let file = temp.write("f.toml", original);
    add_snippet_at(&file, &snippet("b", "echo b"));

    let text = read(&file);
    assert!(text.starts_with(original), "{text}");
    let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn updating_one_snippet_of_a_file_leaves_the_others_untouched() {
    let temp = Temp::new("update-array");
    let file = temp.write(
            "f.toml",
            "[[snippets]]\nname = \"a\"\ncommand = 'echo a'  # a\n\n[[snippets]]\nname = \"b\"\ncommand = \"echo b\"\n",
        );
    let mut changed = snippet("b", "echo bb");
    changed.tags = vec!["t".into()];
    save_at(&file, Some("b"), &changed).unwrap();

    let text = read(&file);
    assert!(text.contains("command = 'echo a'  # a"), "{text}");
    assert!(!text.contains("2026-12-09\n\n[[snippets]]"));
    let snippets = parsed(&file).snippets;
    assert_eq!(snippets[0].updated, None);
    assert_eq!(snippets[1].command, "echo bb");
    assert!(snippets[1].updated.is_some());
}

#[test]
fn renaming_a_snippet_of_a_file_refuses_a_taken_name() {
    let temp = Temp::new("rename-array");
    let file = temp.write(
            "f.toml",
            "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n\n[[snippets]]\nname = \"b\"\ncommand = \"b\"\n",
        );
    assert!(message(save_at(&file, Some("b"), &snippet("a", "b"))).contains("already exists"));
    save_at(&file, Some("b"), &snippet("c", "b")).unwrap();
    let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["a", "c"]);
}

#[test]
fn a_name_already_in_the_file_cannot_be_added() {
    let temp = Temp::new("add-taken");
    let root = temp.write("r.toml", "command = \"a\"\n");
    assert!(message(save_at(&root, None, &snippet("r", "b"))).contains("already exists"));
    assert_eq!(read(&root), "command = \"a\"\n");

    let array = temp.write("f.toml", "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n");
    assert!(message(save_at(&array, None, &snippet("a", "b"))).contains("already exists"));
}

#[test]
fn a_missing_snippet_is_refused() {
    let temp = Temp::new("missing");
    let root = temp.write("r.toml", "command = \"a\"\n");
    let array = temp.write("f.toml", "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n");
    for file in [&root, &array] {
        assert!(message(save_at(file, Some("nope"), &snippet("x", "x"))).contains("no snippet"));
        assert!(message(delete_snippet(file, "nope")).contains("no snippet"));
        assert!(file.exists());
    }
}

#[test]
fn a_snippet_without_a_name_is_refused() {
    let temp = Temp::new("no-name");
    let file = temp.write("r.toml", "command = \"a\"\n");
    assert!(message(save_at(&file, None, &snippet("  ", "x"))).contains("needs a name"));
}

#[test]
fn deleting_a_snippet_keeps_the_others_and_their_comments() {
    let temp = Temp::new("delete-array");
    let file = temp.write(
            "f.toml",
            "[[snippets]]\nname = \"a\"\ncommand = \"a\"  # keep\n\n[[snippets]]\nname = \"b\"\ncommand = \"b\"\n",
        );
    delete_snippet(&file, "b").unwrap();
    let text = read(&file);
    assert!(text.contains("command = \"a\"  # keep"));
    assert!(!text.contains("\"b\""));
    assert_eq!(parsed(&file).snippets.len(), 1);
}

#[test]
fn deleting_the_last_snippet_deletes_the_file() {
    let temp = Temp::new("delete-last");
    let array = temp.write("f.toml", "[[snippets]]\nname = \"a\"\ncommand = \"a\"\n");
    delete_snippet(&array, "a").unwrap();
    assert!(!array.exists());

    let root = temp.write("r.toml", "command = \"a\"\n");
    delete_snippet(&root, "r").unwrap();
    assert!(!root.exists());
}

#[test]
fn a_file_that_mixes_the_two_forms_is_refused_untouched() {
    let temp = Temp::new("mixed");
    let text = "command = \"a\"\n\n[[snippets]]\nname = \"b\"\ncommand = \"b\"\n";
    let file = temp.write("m.toml", text);
    assert!(message(save_at(&file, None, &snippet("c", "c"))).contains("cannot be mixed"));
    assert_eq!(read(&file), text);
}

#[test]
fn an_invalid_file_is_refused_untouched() {
    let temp = Temp::new("invalid");
    let file = temp.write("bad.toml", "command = \n");
    let error = save_at(&file, None, &snippet("c", "c")).unwrap_err();
    assert_eq!(error.kind, crate::config::ConfigErrorKind::Syntax);
    assert_eq!(read(&file), "command = \n");
}

#[test]
fn a_snippets_key_that_is_not_an_array_of_tables_is_refused() {
    let temp = Temp::new("not-array");
    let file = temp.write("n.toml", "snippets = \"a\"\n");
    assert!(message(save_at(&file, None, &snippet("c", "c"))).contains("array of tables"));
    assert_eq!(read(&file), "snippets = \"a\"\n");
}

#[test]
fn an_inline_array_of_tables_is_edited_too() {
    let temp = Temp::new("inline");
    let file = temp.write("i.toml", "snippets = [{ name = \"a\", command = \"a\" }]\n");
    add_snippet_at(&file, &snippet("b", "b"));
    let names: Vec<_> = parsed(&file).snippets.into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn a_missing_file_is_a_read_error() {
    let temp = Temp::new("no-file");
    let error = save_at(&temp.0.join("none.toml"), None, &snippet("a", "a")).unwrap_err();
    assert_eq!(error.kind, crate::config::ConfigErrorKind::Read);
}

#[test]
fn the_public_operations_stamp_the_local_date() {
    let temp = Temp::new("public");
    let file = temp.write("f.toml", "command = \"a\"\n");
    save(&file, None, &snippet("b", "b"), clock::local_date()).unwrap();
    update_snippet(&file, "f", &snippet("f", "aa")).unwrap();
    let snippets = parsed(&file).snippets;
    assert!(snippets.iter().all(|s| s.updated.is_some()));
    delete_snippet(&file, "b").unwrap();
    assert_eq!(parsed(&file).snippets.len(), 1);
}
