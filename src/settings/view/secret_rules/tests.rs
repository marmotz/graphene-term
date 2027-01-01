use std::path::Path;

use super::*;
use crate::config::{Config, builtin_secret_rules};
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

fn table(model: &SettingsModel) -> SecretRulesUi {
    let mut table = SecretRulesUi::default();
    table.sync(model.secret_rules());
    table
}

fn written(change: Option<Change>) -> Vec<SecretRule> {
    match change {
        Some(Change::Set(path, Value::SecretRules(rules))) => {
            assert_eq!(path, ["secrets", "rules"]);
            rules
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_what_differs_from_the_built_in_rules_is_written() {
    let model = model("");
    let mut table = table(&model);
    assert_eq!(table.rows.len(), builtin_secret_rules().len());
    assert_eq!(table.commit(&model), None);
    table.rows[1].enabled = false;
    let off = written(table.commit(&model));
    assert_eq!(off.len(), 1);
    assert_eq!(
        (off[0].name.as_str(), off[0].enabled),
        ("github-token", false)
    );
    assert_eq!(
        toml_edit::Value::from(Value::SecretRules(off)).to_string(),
        "[\n  { name = \"github-token\", enabled = false },\n]"
    );
}

#[test]
fn a_rule_of_the_user_is_added_once_valid_and_removed() {
    let model = model("");
    let mut table = table(&model);
    table.add();
    let row = table.rows.len() - 1;
    table.rows[row].name = "mine".to_owned();
    for (regex, error) in [
        ("", SettingsMsg::SecretRuleNeedsRegex),
        ("(", SettingsMsg::SecretRuleInvalid),
        ("a*", SettingsMsg::SecretRuleMatchesEmpty),
    ] {
        table.rows[row].regex = regex.to_owned();
        assert_eq!(table.rows[row].parse(), Err(Msg::Settings(error)));
    }
    table.rows[row].regex = "MINE".to_owned();
    table.rows[row].name = "jwt".to_owned();
    assert_eq!(
        table.rows[row].parse(),
        Err(Msg::Settings(SettingsMsg::SecretRuleNameTaken))
    );
    assert_eq!(table.commit(&model), None);
    table.rows[row].name = "mine".to_owned();
    assert_eq!(written(table.commit(&model))[0].regex, "MINE");

    let model = self::model("[secrets]\nrules = [{ name = \"mine\", regex = \"MINE\" }]\n");
    let mut table = self::table(&model);
    table.rows.pop();
    assert_eq!(
        table.commit(&model),
        Some(Change::Remove(vec![
            "secrets".to_owned(),
            "rules".to_owned()
        ]))
    );
}
