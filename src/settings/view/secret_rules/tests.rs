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
    output_in(view, model, Lang::EnUs, Vec2::new(width, 900.0))
}

fn output_in(view: &mut View, model: &SettingsModel, lang: Lang, size: Vec2) -> egui::FullOutput {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    // The sizes of the application: the heights depend on them.
    ctx.all_styles_mut(|style| style.text_styles = fonts::text_styles());
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };
    view.section = SettingsSection::Secrets;
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, lang, model);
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
fn the_ignored_values_are_edited_under_the_expression() {
    let model = model("");
    let mut view = View::default();
    let texts = drawn(&mut view, &model, 1000.0);
    let label = rect_of(&texts, "Values to ignore");
    assert!(label.top() > rect_of(&texts, "Regular expression").bottom());
    let mut table = table(&model);
    table.rows[0].ignore = "(".to_owned();
    assert_eq!(
        table.rows[0].parse(),
        Err(Msg::Settings(SettingsMsg::SecretRuleIgnoreInvalid))
    );
    table.rows[0].ignore = "^x".to_owned();
    assert_eq!(written(table.commit(&model))[0].ignore, "^x");
}

#[test]
fn the_box_ends_inside_the_window_so_that_the_page_does_not_scroll() {
    let model = model("[secrets]\nrules = [{ name = \"mine\", regex = \"MYT-[0-9]+\" }]\n");
    let mut view = View::default();
    // The hint of the ignored values wraps on two lines in French.
    for (lang, width, height) in [
        (Lang::EnUs, 1000.0, 900.0),
        (Lang::Fr, 1000.0, 720.0),
        (Lang::Fr, 760.0, 720.0),
    ] {
        let size = Vec2::new(width, height);
        output_in(&mut view, &model, lang, size);
        let output = output_in(&mut view, &model, lang, size);
        // The box: the only outlined rect holding both sides.
        let bottom = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(shape)
                    if shape.rect.width() > width / 2.0 && !shape.stroke.is_empty() =>
                {
                    Some(shape.rect.bottom())
                }
                _ => None,
            })
            .reduce(f32::max)
            .expect("the box of the rules");
        // Under the box: its space, the item spacing and the margins of the panel.
        // A side taller than asked pushes the box past it.
        let limit = height - 14.0 - super::super::GROUP_GAP;
        assert!(bottom <= limit, "{lang:?} {size:?}: {bottom} > {limit}");
    }
}

#[test]
fn an_expression_which_fits_its_field_does_not_scroll_it() {
    let model = model("");
    let mut view = View::default();
    // The height left for the field is rarely a whole number of lines.
    for height in (720..740).step_by(3) {
        let size = Vec2::new(1000.0, height as f32);
        output_in(&mut view, &model, Lang::EnUs, size);
        let output = output_in(&mut view, &model, Lang::EnUs, size);
        // The field of the expression: the first tall rect of the right side.
        let (field, clip) = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(shape) if shape.rect.left() > 450.0 && shape.rect.height() > 100.0 => {
                    Some((shape.rect, clipped.clip_rect))
                }
                _ => None,
            })
            .next()
            .expect("the field of the expression");
        assert!(
            field.bottom() <= clip.bottom() + 0.5,
            "{height}: {field:?} outside {clip:?}"
        );
    }
}
