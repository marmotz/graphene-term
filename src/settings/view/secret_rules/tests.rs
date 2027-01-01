use std::path::Path;

use egui::{Pos2, Rect, Shape};

use super::*;
use crate::config::{Config, builtin_secret_rules};
use crate::i18n::SettingsSection;
use crate::renderer::egui_layer::fonts;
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

/// The texts drawn by the secrets section in a window of `width` by 900 points, with
/// their rects, and the rect of its frame.
fn drawn(view: &mut View, model: &SettingsModel, width: f32) -> Vec<(String, Rect)> {
    texts_of(&output(view, model, width))
}

/// What [`drawn`] reads, every shape included.
fn output(view: &mut View, model: &SettingsModel, width: f32) -> egui::FullOutput {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 900.0))),
        ..Default::default()
    };
    view.section = SettingsSection::Secrets;
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, Lang::EnUs, model);
    });
    output.textures_delta.clear();
    output
}

fn texts_of(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

fn rect_of(texts: &[(String, Rect)], wanted: &str) -> Rect {
    texts
        .iter()
        .find(|(text, _)| text == wanted)
        .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
        .1
}

#[test]
fn the_rules_are_listed_on_the_left_and_the_selected_one_fills_the_right() {
    let model = model("[secrets]\nrules = [{ name = \"mine\", regex = \"MINE-[0-9]+\" }]\n");
    let mut view = View::default();
    let texts = drawn(&mut view, &model, 1600.0);
    let own = rect_of(&texts, "mine");
    let built_in = rect_of(&texts, "private-key");
    assert!(
        own.top() < built_in.top(),
        "the rules of the user come first"
    );
    let regex = rect_of(&texts, "MINE-[0-9]+");
    assert!(regex.left() > own.right(), "{regex:?} vs {own:?}");
    let jwt = &builtin_secret_rules()[11];
    assert!(texts.iter().all(|(text, _)| *text != jwt.regex));
    let label = rect_of(&texts, "Regular expression");
    assert!(label.left() < 600.0, "{label:?}");

    view.secret_selected = view
        .secret_rules
        .rows
        .iter()
        .find(|r| r.name == "jwt")
        .map(|r| r.id);
    let texts = drawn(&mut view, &model, 1600.0);
    rect_of(&texts, &jwt.regex);
}

#[test]
fn a_long_expression_wraps_inside_a_narrow_window() {
    let model = model("");
    let mut view = View::default();
    let texts = drawn(&mut view, &model, 760.0);
    let regex = rect_of(&texts, &builtin_secret_rules()[0].regex);
    assert!(regex.right() <= 760.0, "{regex:?}");
    assert!(regex.height() > 30.0, "{regex:?}");
}

#[test]
fn a_changed_or_invalid_rule_shows_its_reset_and_its_error_under_the_expression() {
    let model = model("[secrets]\nrules = [{ name = \"private-key\", regex = \"changed\" }]\n");
    let mut view = View::default();
    let texts = drawn(&mut view, &model, 1000.0);
    assert!(rect_of(&texts, "Reset").bottom() <= 900.0);
    view.secret_rules.rows[0].regex = "(".to_owned();
    let texts = drawn(&mut view, &model, 1000.0);
    let error = rect_of(&texts, "Invalid regular expression.");
    assert!(error.bottom() < rect_of(&texts, "Reset").top(), "{error:?}");
}

#[test]
fn the_hint_under_the_check_follows_the_one_selected() {
    let model = model("");
    let mut view = View::default();
    for (_, check) in SecretCheck::VALUES {
        let hint = i18n::text(Lang::EnUs, &Msg::Settings(check_hint(check))).into_string();
        drawn(&mut view, &model, 1000.0);
        view.secret_rules.rows[0].check = check;
        let texts = drawn(&mut view, &model, 1000.0);
        let label = rect_of(&texts, "Regular expression");
        assert!(rect_of(&texts, &hint).bottom() <= label.top(), "{check:?}");
    }
}

#[test]
fn the_box_ends_inside_the_window_so_that_the_page_does_not_scroll() {
    let model = model("");
    let mut view = View::default();
    for _ in 0..2 {
        let output = output(&mut view, &model, 1000.0);
        // The box: the only outlined rect holding both sides.
        let bottom = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(shape) if shape.rect.width() > 700.0 && !shape.stroke.is_empty() => {
                    Some(shape.rect.bottom())
                }
                _ => None,
            })
            .reduce(f32::max)
            .expect("the box of the rules");
        // The panel keeps a margin of 8 points under the page.
        let limit = 900.0 - 8.0 - super::super::GROUP_GAP;
        assert!(bottom <= limit, "{bottom} > {limit}");
    }
}
