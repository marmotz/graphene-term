use crate::input::platform::Platform;
use std::path::PathBuf;

use super::*;
use crate::config::Config;
use crate::settings::model::LoadErrors;
use crate::theme::appearance::Appearance;

fn model(text: &str) -> SettingsModel {
    let file = PathBuf::from("/tmp/keybindings.toml");
    let (tables, errors, _) = Config::parse_keybindings(text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    let config = Config {
        keybindings: tables.keybindings,
        modes: tables.modes,
        ..Config::default()
    };
    SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
        .with_platform(Platform::Linux)
}

fn key(text: &str) -> Shortcut {
    Shortcut::parse(text).unwrap()
}

fn target(id: &str) -> Target {
    parse_mode_binding("A", id).unwrap().1.unwrap().0
}

fn set(name: &str, keys: &str, value: &str) -> Change {
    Change::Set(mode_key(name, keys), Value::Text(value.into()))
}

fn row(model: &SettingsModel, name: &str) -> ModeRow {
    let rows = model.mode_rows(Lang::EnUs);
    rows.into_iter().find(|row| row.name == name).unwrap()
}

#[test]
fn the_modes_list_their_keys_from_the_file() {
    let model = model("[modes.resize]\n\"Q\" = \"exit_mode\"\n[modes.git]\n");
    let resize = row(&model, "resize");
    assert!(resize.builtin && resize.modified);
    assert!(resize.keys.contains(&(key("Q"), Target::ExitMode, false)));
    assert!(!row(&model, "panes").modified);
    let git = row(&model, "git");
    assert!(!git.builtin && git.keys.is_empty());
    assert!(
        model
            .mode_targets()
            .contains(&Target::SwitchMode("git".into()))
    );
}

#[test]
fn a_key_is_added_replaced_and_removed() {
    let empty = model("[modes.git]\n");
    let copy = target("copy");
    assert_eq!(
        empty.add_mode_key("git", key("C"), &copy),
        Ok(vec![set("git", "C", "copy")])
    );
    let model = model("[modes.git]\n\"c\" = \"copy\"\n");
    assert_eq!(model.add_mode_key("git", key("C"), &copy), Ok(Vec::new()));
    let paste = target("paste");
    assert_eq!(
        model.add_mode_key("git", key("C"), &paste),
        Err(copy.clone())
    );
    assert_eq!(
        model.set_mode_key("git", key("C"), &paste, true),
        vec![
            Change::Remove(mode_key("git", "c")),
            set("git", "C", "paste, exit")
        ]
    );
    assert_eq!(
        model.remove_mode_key("git", key("C")),
        vec![Change::Remove(mode_key("git", "c"))]
    );
}

#[test]
fn a_default_key_of_a_shipped_mode_is_set_to_none_and_restored_by_removal() {
    let empty = model("");
    assert_eq!(
        empty.remove_mode_key("resize", key("H")),
        vec![set("resize", "H", "none")]
    );
    let changed = model("[modes.resize]\n\"H\" = \"copy\"\n");
    assert_eq!(
        changed.set_mode_key("resize", key("H"), &target("resize_pane_left"), false),
        vec![Change::Remove(mode_key("resize", "H"))]
    );
    // Leaving the mode differs from the default.
    assert_eq!(
        empty.set_mode_key("resize", key("H"), &target("resize_pane_left"), true),
        vec![set("resize", "H", "resize_pane_left, exit")]
    );
}

#[test]
fn a_new_mode_name_is_checked() {
    let model = model("[modes.git]\n");
    assert_eq!(model.new_mode_name(" work_2 ", None), Ok("work_2".into()));
    assert_eq!(model.new_mode_name("", None), Err(NameError::Empty));
    assert_eq!(model.new_mode_name("Git_2", None), Ok("Git_2".into()));
    assert_eq!(model.new_mode_name("é", None), Err(NameError::Invalid));
    assert_eq!(model.new_mode_name("Resize", None), Err(NameError::Taken));
    for taken in ["git", "resize"] {
        assert_eq!(model.new_mode_name(taken, None), Err(NameError::Taken));
    }
}

#[test]
fn deleting_a_mode_removes_what_enters_it() {
    let model = model(
        "[keybindings]\n\"F7\" = \"switch_mode:git\"\n\"F8\" = \"switch_mode:gitx\"\n\
             [modes.git]\n[modes.gitx]\n\"G\" = \"switch_mode:git, exit\"\n",
    );
    assert_eq!(
        model.delete_mode("git"),
        vec![
            Change::Remove(vec!["keybindings".into(), "F7".into()]),
            Change::Remove(mode_key("gitx", "G")),
            Change::Remove(mode_table("git")),
        ]
    );
}

#[test]
fn shortcuts_entering_a_mode_are_added_and_removed() {
    let model = model("");
    let keys = KeySequence::parse("Ctrl+A R").unwrap();
    assert!(model.mode_shortcuts("resize").is_empty());
    assert_eq!(
        model.add_mode_shortcut("resize", &keys),
        Ok(vec![Change::Set(
            vec!["keybindings".into(), "Ctrl+A R".into()],
            Value::Text("switch_mode:resize".into())
        )])
    );
    let taken = KeySequence::parse("Ctrl+Shift+T").unwrap();
    assert!(matches!(
        model.add_mode_shortcut("resize", &taken),
        Err(ShortcutConflict::Binding(_))
    ));
    assert!(model.remove_mode_shortcut("resize", &keys).is_empty());
}
