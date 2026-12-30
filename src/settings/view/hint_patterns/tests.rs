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

fn pattern(name: &str, regex: &str) -> HintPattern {
    HintPattern {
        name: name.to_owned(),
        regex: regex.to_owned(),
    }
}

fn written(change: Option<Change>) -> Vec<HintPattern> {
    match change {
        Some(Change::Set(path, Value::HintPatterns(patterns))) => {
            assert_eq!(path, ["hints", "patterns"]);
            patterns
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_row_is_written_once_valid_and_removing_the_last_one_removes_the_key() {
    let model = model("");
    let mut table = HintPatternsUi::default();
    table.sync(model.hint_patterns());
    table.add();
    assert_eq!(table.commit(&model), None);
    table.rows[0].name = " ticket ".to_owned();
    assert_eq!(
        table.rows[0].parse(),
        Err(Msg::Settings(SettingsMsg::HintPatternNeedsRegex))
    );
    table.rows[0].regex = "[".to_owned();
    assert_eq!(
        table.rows[0].parse(),
        Err(Msg::Settings(SettingsMsg::HintPatternInvalid))
    );
    table.rows[0].regex = "x*".to_owned();
    assert_eq!(
        table.rows[0].parse(),
        Err(Msg::Settings(SettingsMsg::HintPatternMatchesEmpty))
    );
    assert_eq!(table.commit(&model), None);
    table.rows[0].regex = "x+".to_owned();
    assert_eq!(written(table.commit(&model)), [pattern("ticket", "x+")]);

    let model = self::model("[hints]\npatterns = [{ name = \"a\", regex = \"a+\" }]\n");
    let mut table = HintPatternsUi::default();
    table.sync(model.hint_patterns());
    table.rows[0].name.clear();
    assert_eq!(
        table.rows[0].parse(),
        Err(Msg::Settings(SettingsMsg::HintPatternNeedsName))
    );
    assert_eq!(
        table.commit(&model),
        None,
        "the file keeps the last valid row"
    );
    table.rows.remove(0);
    assert_eq!(
        table.commit(&model),
        Some(Change::Remove(vec![
            "hints".to_owned(),
            "patterns".to_owned()
        ]))
    );
}
