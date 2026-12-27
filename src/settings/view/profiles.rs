//! The profiles section: the list of profiles with the fields of the selected one, then
//! the rules switching the appearance of panes.

use std::collections::BTreeMap;

use alacritty_terminal::vte::ansi::Rgb;
use egui::{Button, ComboBox, Grid, Popup, Response, Shape, Stroke, TextEdit, TextStyle, Ui, vec2};

use super::{
    Edits, FIELD_WIDTH, HEX_CHARS, HINT_GAP, ROW_GAP, View, error_label, group, parse_hex,
    square_button,
};
use crate::config::edit::profiles::{ProfileOp, ProfileValue, RuleEntry};
use crate::config::profiles::{FontSize, Profile};
use crate::config::rules::Expr;
use crate::config::{ConfigError, ConfigErrorKind, MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::i18n::{
    self, ConfigMsg, Lang, Msg, ProfileMsg, SettingsGroup, SettingsMsg, TerminalMsg, UiText,
};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::SettingsModel;
use crate::theme::{ColorKey, NameError, format_color};

/// Width of the list of profiles, beside the fields of the selected one.
const LIST_WIDTH: f32 = 160.0;
/// Space between the list of profiles and the fields.
const LIST_GAP: f32 = 20.0;
/// Width of the combo box of the profile of a rule.
const RULE_PROFILE_WIDTH: f32 = 140.0;
/// Width of the field of the condition of a rule.
const CONDITION_WIDTH: f32 = 340.0;
/// Width of the field of an environment variable name.
const VARIABLE_WIDTH: f32 = 140.0;
/// Width of a font size field.
const SIZE_WIDTH: f32 = 60.0;

const REMOVE: &str = "\u{00d7}";
/// Half the width and half the height of the triangle of a move button, in points.
const ARROW: (f32, f32) = (5.0, 3.5);

/// What is selected and pending in the section.
#[derive(Debug, Default)]
pub(super) struct ProfilesUi {
    /// The profile whose fields are shown; the first one when unset or gone.
    selected: Option<String>,
    /// The name of a new, copied or renamed profile, being typed.
    naming: Option<Naming>,
    /// Whether the deletion of the selected profile waits for its confirmation.
    confirm_delete: bool,
    /// Text of the fields being edited, until the files are read again.
    texts: BTreeMap<String, String>,
    /// The environment variable being added: name and value.
    new_variable: (String, String),
    /// The rule being added.
    new_rule: RuleEntry,
    /// The color picker open: its profile, key and color, written when it closes.
    picking: Option<(String, ColorKey, Rgb)>,
}

#[derive(Debug)]
struct Naming {
    action: NameAction,
    text: String,
    error: Option<NameError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameAction {
    New,
    Duplicate,
    Rename,
}

impl ProfilesUi {
    /// Drops what is pending when the section is left; the selected profile stays.
    pub fn clear(&mut self) {
        *self = Self {
            selected: self.selected.take(),
            // Written by the frame that leaves the section.
            picking: self.picking.take(),
            ..Self::default()
        };
    }

    /// Dismisses what is pending, for `Escape`; `false` when nothing was.
    pub fn escape(&mut self) -> bool {
        self.naming.take().is_some() || std::mem::take(&mut self.confirm_delete)
    }

    /// Shows the fields as the files have them again.
    pub fn reset_inputs(&mut self) {
        self.texts.clear();
    }

    fn select(&mut self, name: String) {
        if self.selected.as_ref() != Some(&name) {
            self.texts.clear();
            self.new_variable = Default::default();
            self.naming = None;
            self.confirm_delete = false;
            self.selected = Some(name);
        }
    }

    /// A single line field holding `current`; returns the typed text once the field
    /// loses focus, when it differs.
    fn text(
        &mut self,
        ui: &mut Ui,
        id: &str,
        current: &str,
        example: UiText,
        width: f32,
    ) -> Option<String> {
        let mut text = self
            .texts
            .get(id)
            .cloned()
            .unwrap_or_else(|| current.to_owned());
        let response = ui.add(
            TextEdit::singleline(&mut text)
                .id_salt(("profiles_text", id))
                .hint_text(example)
                .desired_width(width),
        );
        if response.has_focus() || response.changed() {
            self.texts.insert(id.to_owned(), text.clone());
        }
        (response.lost_focus() && text != current).then_some(text)
    }

    /// The text being typed in the field `id`, else `current`.
    fn shown<'a>(&'a self, id: &str, current: &'a str) -> &'a str {
        self.texts.get(id).map_or(current, String::as_str)
    }
}

impl View {
    /// Closes the open color picker of a profile; returns its color to write.
    pub fn finish_profile_color(&mut self) -> Option<ProfileOp> {
        let (name, key, color) = self.profiles.picking.take()?;
        Some(set_color(name, key, Some(color)))
    }

    pub(super) fn profiles_section(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        for message in model.section_errors(self.section) {
            error_label(ui, message);
        }
        ui.add_space(4.0);
        // The default profile governs the panes opened without one: above the list.
        let Edits {
            changes,
            help,
            profile_ops,
            ..
        } = edits;
        self.field_groups(ui, lang, model, changes, help);
        for message in model.profile_errors() {
            error_label(ui, message);
        }
        self.marks.title(ui, lang, SettingsGroup::ProfileList);
        group(ui, None, |ui| {
            self.profile_box(ui, lang, model, profile_ops);
        });
        self.marks.title(ui, lang, SettingsGroup::Rules);
        group(ui, None, |ui| {
            self.rules_box(ui, lang, model, profile_ops);
        });
    }

    fn profile_box(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let names = model.profile_names();
        let state = &mut self.profiles;
        if state
            .selected
            .as_ref()
            .is_none_or(|selected| !names.contains(selected))
            // A profile just created or renamed is selected before it is read.
            && ops.is_empty()
            && let Some(first) = names.first()
        {
            state.select(first.clone());
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let state = &mut self.profiles;
                ui.set_width(LIST_WIDTH);
                for name in names {
                    let selected = state.selected.as_ref() == Some(name);
                    let shown = self.marks.text(UiText::user(name.clone()));
                    if self.marks.selectable(ui, selected, shown).clicked() {
                        state.select(name.clone());
                    }
                }
                if !names.is_empty() {
                    ui.add_space(HINT_GAP);
                }
                let selected = state
                    .selected
                    .clone()
                    .filter(|selected| names.contains(selected));
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::ProfileEditor(
                        ProfileMsg::New,
                    ))))
                    .clicked()
                {
                    state.start_naming(NameAction::New, String::new());
                }
                if ui
                    .add_enabled(
                        selected.is_some(),
                        Button::new(label(Msg::Settings(SettingsMsg::Duplicate))),
                    )
                    .clicked()
                    && let Some(name) = &selected
                {
                    state.start_naming(NameAction::Duplicate, format!("{name}-copy"));
                }
                if ui
                    .add_enabled(
                        selected.is_some(),
                        Button::new(label(Msg::Settings(SettingsMsg::Rename))),
                    )
                    .clicked()
                    && let Some(name) = &selected
                {
                    state.start_naming(NameAction::Rename, name.clone());
                }
                if ui
                    .add_enabled(
                        selected.is_some(),
                        Button::new(label(Msg::Settings(SettingsMsg::Delete))),
                    )
                    .clicked()
                {
                    state.naming = None;
                    state.confirm_delete = true;
                }
            });
            ui.add_space(LIST_GAP);
            ui.vertical(|ui| {
                self.profiles.naming_row(ui, lang, model, ops);
                self.profiles.delete_row(ui, lang, ops);
                let selected = self.profiles.selected.clone();
                match selected.and_then(|name| Some((model.profile(&name)?, name))) {
                    Some((profile, name)) => {
                        ui.push_id(&name, |ui| {
                            self.profile_fields(ui, lang, model, &name, profile, ops);
                        });
                    }
                    None if names.is_empty() => {
                        ui.show_label(
                            label(Msg::Settings(SettingsMsg::ProfileEditor(
                                ProfileMsg::NoProfiles,
                            )))
                            .weak(),
                        );
                    }
                    None => {}
                }
            });
        });
    }

    fn profile_fields(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        name: &str,
        profile: &Profile,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        Grid::new("profile_fields")
            .num_columns(2)
            .spacing([16.0, ROW_GAP * 2.0])
            .show(ui, |ui| {
                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::Command)));
                ui.vertical(|ui| {
                    let command = profile.command.as_deref().map(join_command);
                    let command = command.unwrap_or_default();
                    let typed = self.profiles.text(
                        ui,
                        "command",
                        &command,
                        label(ProfileMsg::CommandExample),
                        FIELD_WIDTH,
                    );
                    if let Some(words) = typed.as_deref().and_then(split_command) {
                        let value = (!words.is_empty()).then_some(ProfileValue::List(words));
                        ops.push(set(name, &["command"], value));
                    }
                    if split_command(self.profiles.shown("command", &command)).is_none() {
                        error_label(ui, label(ProfileMsg::CommandUnterminated));
                    }
                });
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::Directory)));
                let cwd = profile
                    .cwd
                    .as_ref()
                    .map(|cwd| cwd.display().to_string())
                    .unwrap_or_default();
                if let Some(typed) = self.profiles.text(
                    ui,
                    "cwd",
                    &cwd,
                    label(ProfileMsg::DirectoryExample),
                    FIELD_WIDTH,
                ) {
                    ops.push(set(name, &["cwd"], non_empty(typed)));
                }
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::Environment)));
                ui.vertical(|ui| self.variables(ui, lang, name, profile, ops));
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::Theme)));
                theme_list(ui, lang, model, name, profile, ops);
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::FontFamily)));
                family_list(ui, lang, model, name, profile, ops);
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::FontSize)));
                ui.vertical(|ui| self.size_field(ui, lang, model, name, profile, ops));
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::Colors)));
                ui.vertical(|ui| self.colors(ui, lang, model, name, profile, ops));
                ui.end_row();
            });
    }

    /// The environment variables: one row each, then the row adding one.
    fn variables(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        name: &str,
        profile: &Profile,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        for (variable, value) in &profile.env {
            ui.horizontal(|ui| {
                ui.scope(|ui| {
                    ui.set_min_width(VARIABLE_WIDTH);
                    ui.show_label(UiText::user(variable.clone()));
                });
                let id = format!("env.{variable}");
                let width = FIELD_WIDTH - VARIABLE_WIDTH;
                if let Some(typed) = self.profiles.text(ui, &id, value, UiText::default(), width) {
                    let value = Some(ProfileValue::Text(typed));
                    ops.push(set(name, &["env", variable], value));
                }
                if square_button(ui, REMOVE)
                    .on_hover_text(label(ProfileMsg::RemoveValue))
                    .clicked()
                {
                    ops.push(set(name, &["env", variable], None));
                }
            });
        }
        ui.horizontal(|ui| {
            let (variable, value) = &mut self.profiles.new_variable;
            ui.add(
                TextEdit::singleline(variable)
                    .hint_text(label(ProfileMsg::VariableName))
                    .desired_width(VARIABLE_WIDTH),
            );
            ui.add(
                TextEdit::singleline(value)
                    .hint_text(label(ProfileMsg::VariableValue))
                    .desired_width(FIELD_WIDTH - VARIABLE_WIDTH),
            );
            let valid = !variable.is_empty()
                && !variable.contains('=')
                && !profile.env.iter().any(|(taken, _)| taken == variable);
            let clicked = ui
                .add_enabled(valid, Button::new(label(ProfileMsg::Add)))
                .clicked();
            if clicked {
                let added = Some(ProfileValue::Text(std::mem::take(value)));
                ops.push(set(name, &["env", &std::mem::take(variable)], added));
            }
        });
    }

    /// How the font size is given, then its number.
    fn size_field(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        name: &str,
        profile: &Profile,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        let size = profile.font.size;
        let current = match size {
            None => ProfileMsg::GlobalSize,
            Some(FontSize::Absolute(_)) => ProfileMsg::Points,
            Some(FontSize::Relative(_)) => ProfileMsg::Relative,
        };
        let path = ["font", "size"];
        let typed = ui
            .horizontal(|ui| {
                let mut picked = current;
                ComboBox::from_id_salt("profile_size_mode")
                    .width(FIELD_WIDTH - SIZE_WIDTH)
                    .selected_text(label(current))
                    .show_ui(ui, |ui| {
                        for mode in [
                            ProfileMsg::GlobalSize,
                            ProfileMsg::Points,
                            ProfileMsg::Relative,
                        ] {
                            if ui.show_selectable(mode == picked, label(mode)).clicked() {
                                picked = mode;
                            }
                        }
                    });
                if picked != current {
                    self.profiles.texts.remove("size");
                    let value = match picked {
                        ProfileMsg::Points => {
                            Some(ProfileValue::Float(model.config().font.size.into()))
                        }
                        ProfileMsg::Relative => Some(ProfileValue::Text("+0".to_owned())),
                        _ => None,
                    };
                    ops.push(set(name, &path, value));
                }
                let number = match size? {
                    FontSize::Absolute(size) => size.to_string(),
                    FontSize::Relative(change) => format!("{change:+}"),
                };
                let typed = self
                    .profiles
                    .text(ui, "size", &number, UiText::default(), SIZE_WIDTH);
                let relative = matches!(size, Some(FontSize::Relative(_)));
                if let Some(value) = typed.as_deref().and_then(|text| size_value(text, relative)) {
                    ops.push(set(name, &path, Some(value)));
                }
                Some((number, relative))
            })
            .inner;
        if let Some((number, relative)) = typed
            && size_value(self.profiles.shown("size", &number), relative).is_none()
        {
            error_label(ui, label(ProfileMsg::SizeInvalid));
        }
    }

    /// The colors replacing those of the theme, then the list adding one.
    fn colors(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        name: &str,
        profile: &Profile,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        Grid::new("profile_colors")
            .num_columns(2)
            .spacing([12.0, ROW_GAP])
            .show(ui, |ui| {
                for &(key, color) in &profile.colors {
                    ui.show_label(i18n::text(
                        lang,
                        &Msg::Settings(SettingsMsg::ThemeColor(key)),
                    ));
                    ui.push_id(key, |ui| {
                        ui.horizontal(|ui| {
                            self.color(ui, name, key, color, ops);
                            if square_button(ui, REMOVE)
                                .on_hover_text(label(ProfileMsg::RemoveValue))
                                .clicked()
                            {
                                self.profiles.texts.remove(&color_id(key));
                                ops.push(set_color(name.to_owned(), key, None));
                            }
                        });
                    });
                    ui.end_row();
                }
            });
        let mut added = None;
        ComboBox::from_id_salt("profile_add_color")
            .width(FIELD_WIDTH)
            .selected_text(label(ProfileMsg::AddColor))
            .show_ui(ui, |ui| {
                for key in ColorKey::ALL {
                    if profile.colors.iter().any(|&(taken, _)| taken == key) {
                        continue;
                    }
                    let text = i18n::text(lang, &Msg::Settings(SettingsMsg::ThemeColor(key)));
                    if ui.show_selectable(false, text).clicked() {
                        added = Some(key);
                    }
                }
            });
        if let Some(key) = added {
            // It starts from the color of the window, to be changed.
            let palette = model.active_palette();
            let color = key.get(&palette).unwrap_or(palette.foreground);
            ops.push(set_color(name.to_owned(), key, Some(color)));
        }
    }

    /// The color button, which opens a picker, and the hexadecimal code.
    fn color(
        &mut self,
        ui: &mut Ui,
        name: &str,
        key: ColorKey,
        saved: Rgb,
        ops: &mut Vec<ProfileOp>,
    ) {
        let state = &mut self.profiles;
        let picking = |state: &ProfilesUi| {
            state
                .picking
                .as_ref()
                .filter(|(profile, picked, _)| profile == name && *picked == key)
                .map(|&(_, _, color)| color)
        };
        let shown = picking(state).unwrap_or(saved);
        let mut srgb = [shown.r, shown.g, shown.b];
        // The id the button gives its popup: the next automatic id of its `Ui`.
        let popup = ui.auto_id_with("popup");
        egui::color_picker::color_edit_button_srgb(ui, &mut srgb);
        let [r, g, b] = srgb;
        let color = Rgb { r, g, b };
        if Popup::is_id_open(ui.ctx(), popup) {
            if picking(state).is_none()
                && let Some((other, key, color)) = state.picking.take()
            {
                ops.push(set_color(other, key, Some(color)));
            }
            state.texts.remove(&color_id(key));
            state.picking = Some((name.to_owned(), key, color));
        } else if picking(state).is_some() {
            state.picking = None;
            if color != saved {
                ops.push(set_color(name.to_owned(), key, Some(color)));
            }
        }
        let font = TextStyle::Monospace.resolve(ui.style());
        let width = HEX_CHARS * ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
        let code = format_color(picking(state).unwrap_or(saved));
        let id = color_id(key);
        if let Some(typed) = state.text(ui, &id, &code, UiText::default(), width) {
            match parse_hex(&typed) {
                Some(color) => ops.push(set_color(name.to_owned(), key, Some(color))),
                // An invalid code is dropped: the field shows the color again.
                None => {
                    state.texts.remove(&id);
                }
            }
        }
    }

    /// The ordered rules, each with its profile and condition, then the rule being added.
    fn rules_box(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        let names = model.profile_names();
        let rules = model.rules();
        let hint = self.marks.text(label(ProfileMsg::RulesHint));
        self.marks.label(ui, hint.weak().small());
        ui.add_space(HINT_GAP);
        if rules.is_empty() {
            ui.show_label(label(ProfileMsg::NoRules).weak());
        }
        for (index, rule) in rules.iter().enumerate() {
            ui.push_id(index, |ui| {
                let id = format!("rule.{index}");
                ui.horizontal(|ui| {
                    if let Some(profile) = profile_list(ui, names, &rule.profile) {
                        ops.push(ProfileOp::SetRuleProfile { index, profile });
                    }
                    let example = label(ProfileMsg::ConditionExample);
                    if let Some(when) =
                        self.profiles
                            .text(ui, &id, &rule.when, example, CONDITION_WIDTH)
                    {
                        ops.push(ProfileOp::SetRuleWhen { index, when });
                    }
                    for (up, enabled, hint) in [
                        (true, index > 0, ProfileMsg::MoveUp),
                        (false, index + 1 < rules.len(), ProfileMsg::MoveDown),
                    ] {
                        let clicked = ui
                            .add_enabled_ui(enabled, |ui| {
                                arrow_button(ui, up).on_hover_text(label(hint)).clicked()
                            })
                            .inner;
                        if clicked {
                            self.profiles.texts.clear();
                            ops.push(ProfileOp::MoveRule { index, up });
                        }
                    }
                    if square_button(ui, REMOVE)
                        .on_hover_text(label(ProfileMsg::RemoveRule))
                        .clicked()
                    {
                        self.profiles.texts.clear();
                        ops.push(ProfileOp::RemoveRule(index));
                    }
                });
                if let Some(error) = condition_error(index, self.profiles.shown(&id, &rule.when)) {
                    error_label(ui, error.message(lang));
                }
            });
        }
        ui.add_space(HINT_GAP * 2.0);
        let new = self.marks.text(label(ProfileMsg::NewRule));
        self.marks.label(ui, new);
        ui.horizontal(|ui| {
            let new = &mut self.profiles.new_rule;
            if !names.contains(&new.profile) {
                new.profile = names.first().cloned().unwrap_or_default();
            }
            if let Some(profile) = profile_list(ui, names, &new.profile) {
                new.profile = profile;
            }
            ui.add(
                TextEdit::singleline(&mut new.when)
                    .hint_text(label(ProfileMsg::ConditionExample))
                    .desired_width(CONDITION_WIDTH),
            );
            // Only a condition that parses is added.
            let valid = !new.profile.is_empty() && Expr::parse(&new.when).is_ok();
            if ui
                .add_enabled(valid, Button::new(label(ProfileMsg::AddRule)))
                .clicked()
            {
                ops.push(ProfileOp::AddRule(RuleEntry {
                    profile: new.profile.clone(),
                    when: std::mem::take(&mut new.when),
                }));
            }
        });
        let typed = &self.profiles.new_rule.when;
        if !typed.is_empty()
            && let Some(error) = condition_error(rules.len(), typed)
        {
            error_label(ui, error.message(lang));
        }
    }
}

impl ProfilesUi {
    fn start_naming(&mut self, action: NameAction, text: String) {
        self.confirm_delete = false;
        self.naming = Some(Naming {
            action,
            text,
            error: None,
        });
    }

    /// The name field of a new, copied or renamed profile; `Enter` confirms.
    fn naming_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let Some(naming) = &mut self.naming else {
            return;
        };
        let (mut confirm, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.show_label(label(Msg::Settings(SettingsMsg::ProfileEditor(
                ProfileMsg::NewName,
            ))));
            let response = ui.add(TextEdit::singleline(&mut naming.text).desired_width(LIST_WIDTH));
            confirm =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            confirm |= ui
                .show_button(label(Msg::Settings(SettingsMsg::Confirm)))
                .clicked();
            cancel = ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked();
        });
        if let Some(error) = naming.error {
            error_label(
                ui,
                label(Msg::Settings(SettingsMsg::ProfileNameError(error))),
            );
        }
        ui.add_space(HINT_GAP);
        if cancel {
            self.naming = None;
        } else if confirm {
            self.confirm_naming(model, ops);
        }
    }

    /// Takes the typed name: a valid one gives its operation and is selected, a refused
    /// one stays shown with its error.
    fn confirm_naming(&mut self, model: &SettingsModel, ops: &mut Vec<ProfileOp>) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let renamed = naming.action == NameAction::Rename;
        if renamed && self.selected.as_deref() == Some(naming.text.trim()) {
            self.naming = None;
            return;
        }
        let name = match model.new_profile_name(&naming.text) {
            Ok(name) => name,
            Err(error) => {
                naming.error = Some(error);
                return;
            }
        };
        let from = self.selected.clone().unwrap_or_default();
        ops.push(match naming.action {
            NameAction::New => ProfileOp::Create(name.clone()),
            NameAction::Duplicate => ProfileOp::Duplicate {
                from,
                to: name.clone(),
            },
            NameAction::Rename => ProfileOp::Rename {
                from,
                to: name.clone(),
            },
        });
        self.select(name);
    }

    /// The confirmation of the deletion of the selected profile.
    fn delete_row(&mut self, ui: &mut Ui, lang: Lang, ops: &mut Vec<ProfileOp>) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let Some(name) = self.selected.clone().filter(|_| self.confirm_delete) else {
            return;
        };
        super::warn_label(
            ui,
            label(Msg::Settings(SettingsMsg::ConfirmDeleteProfile {
                name: name.clone(),
            })),
        );
        ui.horizontal(|ui| {
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                .clicked()
            {
                ops.push(ProfileOp::Delete(name));
                self.confirm_delete = false;
                self.selected = None;
                self.texts.clear();
            }
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked()
            {
                self.confirm_delete = false;
            }
        });
        ui.add_space(HINT_GAP);
    }
}

/// A square button showing a triangle pointing up or down. The fonts of the window
/// have no arrow, so it is drawn.
pub(super) fn arrow_button(ui: &mut Ui, up: bool) -> Response {
    let response = square_button(ui, "");
    let center = response.rect.center();
    let (half_width, half_height) = ARROW;
    let tip = if up { -half_height } else { half_height };
    let points = vec![
        center + vec2(0.0, tip),
        center + vec2(half_width, -tip),
        center + vec2(-half_width, -tip),
    ];
    let color = ui.style().interact(&response).fg_stroke.color;
    ui.painter()
        .add(Shape::convex_polygon(points, color, Stroke::NONE));
    response
}

/// The theme of the profile, or the one of the window.
fn theme_list(
    ui: &mut Ui,
    lang: Lang,
    model: &SettingsModel,
    name: &str,
    profile: &Profile,
    ops: &mut Vec<ProfileOp>,
) {
    let window = || {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::WindowTheme)),
        )
    };
    let current = profile.theme.as_deref().unwrap_or_default();
    if let Some(picked) = name_list(ui, "profile_theme", current, window, model.theme_choices()) {
        ops.push(set(name, &["theme"], non_empty(picked)));
    }
}

/// The font family of the profile, or the one of the settings.
fn family_list(
    ui: &mut Ui,
    lang: Lang,
    model: &SettingsModel,
    name: &str,
    profile: &Profile,
    ops: &mut Vec<ProfileOp>,
) {
    let global = || {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::GlobalFont)),
        )
    };
    let current = profile.font.family.as_deref().unwrap_or_default();
    if let Some(picked) = name_list(ui, "profile_family", current, global, model.font_families()) {
        ops.push(set(name, &["font", "family"], non_empty(picked)));
    }
}

/// A combo box of `names` after an entry `unset`, picked as an empty name; returns the
/// name picked when it changed.
pub(super) fn name_list(
    ui: &mut Ui,
    id: &str,
    current: &str,
    unset: impl Fn() -> UiText,
    names: &[String],
) -> Option<String> {
    let mut picked = None;
    let selected = if current.is_empty() {
        unset()
    } else {
        UiText::user(current.to_owned())
    };
    ComboBox::from_id_salt(id)
        .width(FIELD_WIDTH)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if ui.show_selectable(current.is_empty(), unset()).clicked() && !current.is_empty() {
                picked = Some(String::new());
            }
            for name in names {
                if ui
                    .show_selectable(name == current, UiText::user(name.clone()))
                    .clicked()
                    && name != current
                {
                    picked = Some(name.clone());
                }
            }
        });
    picked
}

/// The combo box of the profile of a rule; returns the one picked when it changed.
fn profile_list(ui: &mut Ui, names: &[String], current: &str) -> Option<String> {
    let mut picked = None;
    ComboBox::from_id_salt("rule_profile")
        .width(RULE_PROFILE_WIDTH)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for name in names {
                if ui
                    .show_selectable(name == current, UiText::user(name.clone()))
                    .clicked()
                    && name != current
                {
                    picked = Some(name.clone());
                }
            }
        });
    picked
}

/// The error of the condition `when` of the rule `index`, worded as the banner does.
fn condition_error(index: usize, when: &str) -> Option<ConfigError> {
    let error = Expr::parse(when).err()?;
    let path = format!("profiles.rules[{index}].when");
    Some(ConfigError {
        file: crate::config::CONFIG_FILE.into(),
        line: None,
        key: Some(path.clone()),
        kind: ConfigErrorKind::InvalidValue,
        detail: Box::new(ConfigMsg::InvalidRule {
            path,
            column: error.column,
            reason: error.reason,
        }),
    })
}

fn set(name: &str, path: &[&str], value: Option<ProfileValue>) -> ProfileOp {
    ProfileOp::Set {
        name: name.to_owned(),
        path: path.iter().map(|key| (*key).to_owned()).collect(),
        value,
    }
}

fn set_color(name: String, key: ColorKey, color: Option<Rgb>) -> ProfileOp {
    set(
        &name,
        key.path(),
        color.map(|color| ProfileValue::Text(format_color(color))),
    )
}

fn color_id(key: ColorKey) -> String {
    format!("color.{}", key.path().join("."))
}

/// `text` as a value, an empty one removing the key.
pub(super) fn non_empty(text: String) -> Option<ProfileValue> {
    (!text.is_empty()).then_some(ProfileValue::Text(text))
}

/// The typed font size as written in a profile; `None` out of bounds.
fn size_value(text: &str, relative: bool) -> Option<ProfileValue> {
    let number: f32 = text.trim().replace(',', ".").parse().ok()?;
    if relative {
        (number.abs() <= MAX_FONT_SIZE).then(|| ProfileValue::Text(format!("{number:+}")))
    } else {
        (MIN_FONT_SIZE..=MAX_FONT_SIZE)
            .contains(&number)
            .then(|| ProfileValue::Float(number.into()))
    }
}

/// The words of a command line. Single quotes keep everything, double quotes keep all
/// but `\"`, and outside quotes a backslash only escapes a space or a quote, so that
/// Windows paths stay as typed. `None` when a quote is not closed.
pub(super) fn split_command(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        end if end == c => break,
                        '\\' if c == '"' && chars.peek() == Some(&'"') => {
                            word.extend(chars.next());
                        }
                        other => word.push(other),
                    }
                }
            }
            '\\' if chars
                .peek()
                .is_some_and(|next| next.is_whitespace() || matches!(next, '\'' | '"')) =>
            {
                word.get_or_insert_default().extend(chars.next());
            }
            c if c.is_whitespace() => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    Some(words)
}

/// The command line showing `words`, split back into them.
pub(super) fn join_command(words: &[String]) -> String {
    let quoted = |word: &String| {
        let plain = !word.is_empty()
            && !word.contains(|c: char| c.is_whitespace() || matches!(c, '\'' | '"'));
        if plain {
            word.clone()
        } else if word.contains('\'') {
            format!("\"{}\"", word.replace('"', "\\\""))
        } else {
            format!("'{word}'")
        }
    };
    words.iter().map(quoted).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests;
