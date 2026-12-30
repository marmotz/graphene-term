use std::path::Path;

use super::*;
use crate::config::Config;
use crate::settings::model::{LoadErrors, Value};
use crate::theme::appearance::Appearance;

fn model(text: &str) -> SettingsModel {
    let (config, errors) = Config::parse(text, &Config::default(), Path::new("config.toml"));
    let errors = LoadErrors {
        config: errors,
        ..LoadErrors::default()
    };
    SettingsModel::new(&config, &errors, None, Appearance::DARK)
}

const ONE: &str = "[links]\nopen = [{ extensions = [\"md\"], command = \"nvim {file}\" }]\n";

fn rule(extension: &str, command: &str) -> OpenRule {
    OpenRule {
        extensions: vec![extension.to_owned()],
        command: command.to_owned(),
        mode: OpenMode::Auto,
    }
}

fn written(change: Option<Change>) -> Vec<OpenRule> {
    match change {
        Some(Change::Set(path, Value::Rules(rules))) => {
            assert_eq!(path, ["links", "open"]);
            rules
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_new_row_is_written_once_complete() {
    let model = model(ONE);
    let mut table = OpenRulesUi::default();
    table.sync(model.open_rules());
    table.add();
    assert_eq!(table.commit(&model), None);
    table.rows[1].extensions = ".png, jpg".to_owned();
    assert_eq!(table.commit(&model), None);
    table.rows[1].command = "gimp {file}".to_owned();
    let rules = written(table.commit(&model));
    assert_eq!(rules[0], rule("md", "nvim {file}"));
    assert_eq!(rules[1].extensions, ["png", "jpg"]);
}

#[test]
fn a_rule_edited_into_an_incomplete_one_stays_in_the_file() {
    let model = model(ONE);
    let mut table = OpenRulesUi::default();
    table.sync(model.open_rules());
    table.rows[0].command.clear();
    assert_eq!(table.commit(&model), None);
    table.rows[0].command = "vim 'x".to_owned();
    assert_eq!(table.commit(&model), None);
    assert_eq!(
        table.rows[0].parse(),
        Err(Msg::Settings(SettingsMsg::OpenRuleOpenQuote))
    );
    table.rows[0].command = "vim {file}".to_owned();
    assert_eq!(written(table.commit(&model)), [rule("md", "vim {file}")]);
}

#[test]
fn changing_the_mode_and_removing_a_row_write_the_list() {
    let model = model(ONE);
    let mut table = OpenRulesUi::default();
    table.sync(model.open_rules());
    table.rows[0].mode = OpenMode::Pane;
    assert_eq!(written(table.commit(&model))[0].mode, OpenMode::Pane);
    table.rows.remove(0);
    assert_eq!(
        table.commit(&model),
        Some(Change::Remove(vec!["links".to_owned(), "open".to_owned()]))
    );
}

#[test]
fn its_own_write_keeps_the_rows_and_an_outside_change_rebuilds_them() {
    let before = model(ONE);
    let mut table = OpenRulesUi::default();
    table.sync(before.open_rules());
    table.add();
    table.rows[0].extensions = "md , ".to_owned();
    table.rows[0].command = "vim {file}".to_owned();
    let rules = written(table.commit(&before));
    table.sync(&rules);
    assert_eq!(table.rows[0].extensions, "md , ");
    assert_eq!(table.rows.len(), 2);

    table.sync(&[rule("rs", "hx {file}")]);
    let shown: Vec<&str> = table.rows.iter().map(|r| r.extensions.as_str()).collect();
    assert_eq!(shown, ["rs", ""]);
}
