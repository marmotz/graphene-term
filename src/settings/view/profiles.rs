//! The profiles section: the list of profiles with the fields of the selected one, then
//! the rules switching the appearance of panes.

use std::collections::BTreeMap;

use alacritty_terminal::vte::ansi::Rgb;
use egui::{Button, ComboBox, Grid, Popup, Response, Shape, Stroke, TextEdit, TextStyle, Ui, vec2};

use super::font_list::font_list;
use super::naming::{Choice, naming_row, remembered_field};
use super::trigger_editor::{color32, swatch};
use super::{
    Edits, FIELD_WIDTH, HEX_CHARS, HINT_GAP, ROW_GAP, View, error_label, group, parse_hex,
    square_button,
};
use crate::config::edit::profiles::{ProfileOp, ProfileValue, RuleEntry};
use crate::config::profiles::{FontSize, Profile, ProfileFont};
use crate::config::rules::Expr;
use crate::config::{
    Config, ConfigError, ConfigErrorKind, MAX_FONT_SIZE, MAX_LETTER_SPACING, MAX_LINE_HEIGHT,
    MIN_FONT_SIZE, MIN_LETTER_SPACING, MIN_LINE_HEIGHT,
};
use crate::i18n::{
    self, ActionMsg, ConfigMsg, Lang, Msg, ProfileMsg, SettingsField as Field, SettingsGroup,
    SettingsMsg, TerminalMsg, UiText,
};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{self, SettingsModel};
use crate::theme::tab_color::{NamedTabColor, TabColor, TabColorChoice};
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
    /// The color picker open: its profile, target and color, written when it closes.
    picking: Option<(String, ColorTarget, Rgb)>,
}

/// What a color field of a profile writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ColorTarget {
    /// A color of the theme it replaces.
    Theme(ColorKey),
    TabColor,
}

impl ColorTarget {
    /// The id of the text field of its code.
    fn id(self) -> String {
        match self {
            Self::Theme(key) => format!("color.{}", key.path().join(".")),
            Self::TabColor => "tab_color".to_owned(),
        }
    }

    /// The change writing `color` to the profile `name`, `None` removing it.
    fn op(self, name: String, color: Option<Rgb>) -> ProfileOp {
        let value = color.map(|color| ProfileValue::Text(format_color(color)));
        let path: &[&str] = match self {
            Self::Theme(key) => key.path(),
            Self::TabColor => &["tab_color"],
        };
        set(&name, path, value)
    }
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
        let salt = ("profiles_text", id);
        remembered_field(ui, &mut self.texts, id, salt, current, example, width)
    }

    /// The text being typed in the field `id`, else `current`.
    fn shown<'a>(&'a self, id: &str, current: &'a str) -> &'a str {
        self.texts.get(id).map_or(current, String::as_str)
    }
}

impl View {
    /// Closes the open color picker of a profile; returns its color to write.
    pub fn finish_profile_color(&mut self) -> Option<ProfileOp> {
        let (name, target, color) = self.profiles.picking.take()?;
        Some(target.op(name, Some(color)))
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
        self.field_groups(ui, lang, model, None, changes, help);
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
                    .label(ui, self.marks.text(label(ProfileMsg::TabColor)));
                self.tab_color(ui, lang, model, name, profile, ops);
                ui.end_row();

                // The hint has a row of its own, so that the label stays level with the
                // list. A column takes the width of a label on one line.
                ui.allocate_space(egui::Vec2::ZERO);
                ui.scope(|ui| {
                    ui.set_max_width(FIELD_WIDTH);
                    let hint = self.marks.text(label(ProfileMsg::TabColorHint));
                    self.marks.wrapped(ui, hint.weak().small());
                });
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::FontFamily)));
                family_list(ui, lang, model, name, profile, ops);
                ui.end_row();

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::FontSize)));
                ui.vertical(|ui| self.size_field(ui, lang, model, name, profile, ops));
                ui.end_row();

                for field in FontNumber::ALL {
                    self.marks.label(ui, self.marks.text(label(field.label())));
                    ui.vertical(|ui| {
                        self.number_field(ui, lang, model, name, profile, field, ops);
                    });
                    ui.end_row();
                }

                for field in model::FACE_FIELDS {
                    self.marks.label(ui, self.marks.field(lang, field));
                    face_list(ui, lang, model, name, profile, field, ops);
                    ui.end_row();
                }

                self.marks
                    .label(ui, self.marks.text(label(ProfileMsg::FallbackFonts)));
                ui.vertical(|ui| fallback_field(ui, lang, model, name, profile, ops));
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

    /// Whether the profile changes `field`, then its number.
    #[expect(
        clippy::too_many_arguments,
        reason = "one row of the profile editor, like the other fields"
    )]
    fn number_field(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        name: &str,
        profile: &Profile,
        field: FontNumber,
        ops: &mut Vec<ProfileOp>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        let value = field.of(&profile.font);
        let current = match value {
            None => ProfileMsg::GlobalValue,
            Some(_) => ProfileMsg::CustomValue,
        };
        let key = field.key();
        let path = ["font", key];
        let typed = ui
            .horizontal(|ui| {
                let mut picked = current;
                ComboBox::from_id_salt(("profile_number_mode", key))
                    .width(FIELD_WIDTH - SIZE_WIDTH)
                    .selected_text(label(current))
                    .show_ui(ui, |ui| {
                        for mode in [ProfileMsg::GlobalValue, ProfileMsg::CustomValue] {
                            if ui.show_selectable(mode == picked, label(mode)).clicked() {
                                picked = mode;
                            }
                        }
                    });
                if picked != current {
                    self.profiles.texts.remove(key);
                    let global = number(field.configured(model.config()));
                    let value =
                        (picked == ProfileMsg::CustomValue).then_some(ProfileValue::Float(global));
                    ops.push(set(name, &path, value));
                }
                let shown = number(value?).to_string();
                let typed = self
                    .profiles
                    .text(ui, key, &shown, UiText::default(), SIZE_WIDTH);
                if let Some(value) = typed.as_deref().and_then(|text| field.value(text)) {
                    ops.push(set(name, &path, Some(value)));
                }
                Some(shown)
            })
            .inner;
        if let Some(shown) = typed
            && field.value(self.profiles.shown(key, &shown)).is_none()
        {
            error_label(ui, label(field.invalid()));
        }
    }

    /// The color given to the tabs: none, a named one or a free one.
    fn tab_color(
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
        let entry = |color: Option<TabColor>| match color {
            None => label(ProfileMsg::NoTabColor),
            Some(color) => {
                let choice = match color {
                    TabColor::Named(named) => TabColorChoice::Named(named),
                    TabColor::Custom(_) => TabColorChoice::Custom,
                };
                i18n::text(lang, &Msg::Action(ActionMsg::TabColorName(choice)))
            }
        };
        let current = profile.tab_color;
        let palette = model.active_palette();
        // A free color starts from the one shown, else from the red of the theme.
        let start = current
            .unwrap_or(TabColor::Named(NamedTabColor::Red))
            .resolve(&palette);
        let custom = match current {
            Some(TabColor::Custom(rgb)) => rgb,
            _ => start,
        };
        let choices = std::iter::once(None)
            .chain(NamedTabColor::ALL.map(|named| Some(TabColor::Named(named))))
            .chain([Some(TabColor::Custom(custom))]);
        ui.horizontal(|ui| {
            let mut picked = current;
            ComboBox::from_id_salt("profile_tab_color")
                .width(FIELD_WIDTH)
                .selected_text(entry(current))
                .show_ui(ui, |ui| {
                    for choice in choices {
                        ui.horizontal(|ui| {
                            let fill = choice.map(|color| color32(color.resolve(&palette)));
                            swatch(ui, fill.unwrap_or_default());
                            if ui
                                .show_selectable(choice == current, entry(choice))
                                .clicked()
                            {
                                picked = choice;
                            }
                        });
                    }
                });
            if picked != current {
                self.profiles.texts.remove(&ColorTarget::TabColor.id());
                let value = picked.map(|color| ProfileValue::Text(color.to_string()));
                ops.push(set(name, &["tab_color"], value));
            }
            match current {
                Some(TabColor::Custom(rgb)) => {
                    self.color(ui, name, ColorTarget::TabColor, rgb, ops);
                }
                Some(named) => swatch(ui, color32(named.resolve(&palette))),
                None => {}
            }
        });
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
                            self.color(ui, name, ColorTarget::Theme(key), color, ops);
                            if square_button(ui, REMOVE)
                                .on_hover_text(label(ProfileMsg::RemoveValue))
                                .clicked()
                            {
                                let target = ColorTarget::Theme(key);
                                self.profiles.texts.remove(&target.id());
                                ops.push(target.op(name.to_owned(), None));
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
            ops.push(ColorTarget::Theme(key).op(name.to_owned(), Some(color)));
        }
    }

    /// The color button, which opens a picker, and the hexadecimal code.
    fn color(
        &mut self,
        ui: &mut Ui,
        name: &str,
        target: ColorTarget,
        saved: Rgb,
        ops: &mut Vec<ProfileOp>,
    ) {
        let state = &mut self.profiles;
        let picking = |state: &ProfilesUi| {
            state
                .picking
                .as_ref()
                .filter(|(profile, picked, _)| profile == name && *picked == target)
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
                && let Some((other, other_target, color)) = state.picking.take()
            {
                ops.push(other_target.op(other, Some(color)));
            }
            state.texts.remove(&target.id());
            state.picking = Some((name.to_owned(), target, color));
        } else if picking(state).is_some() {
            state.picking = None;
            if color != saved {
                ops.push(target.op(name.to_owned(), Some(color)));
            }
        }
        let font = TextStyle::Monospace.resolve(ui.style());
        let width = HEX_CHARS * ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
        let code = format_color(picking(state).unwrap_or(saved));
        let id = target.id();
        if let Some(typed) = state.text(ui, &id, &code, UiText::default(), width) {
            match parse_hex(&typed) {
                Some(color) => ops.push(target.op(name.to_owned(), Some(color))),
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
        let Some(naming) = &mut self.naming else {
            return;
        };
        let error = naming
            .error
            .map(|error| Msg::Settings(SettingsMsg::ProfileNameError(error)));
        match naming_row(ui, lang, &mut naming.text, LIST_WIDTH, error) {
            Some(Choice::Cancel) => self.naming = None,
            Some(Choice::Confirm) => self.confirm_naming(model, ops),
            None => {}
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

/// The family or the style of a bold or italic face the profile sets, or the one of the
/// settings.
fn face_list(
    ui: &mut Ui,
    lang: Lang,
    model: &SettingsModel,
    name: &str,
    profile: &Profile,
    field: Field,
    ops: &mut Vec<ProfileOp>,
) {
    let Some((face, style)) = model::face_field(field) else {
        return;
    };
    let choice = &profile.font.faces[face];
    let (key, current, names) = if style {
        // The styles of the family the face has in the panes of the profile.
        let family = choice
            .family
            .as_deref()
            .or(model.config().font.faces[face].family.as_deref())
            .or(profile.font.family.as_deref());
        let current = choice.style.map(|style| style.to_string());
        (face.style_key(), current, model.face_styles(family))
    } else {
        let names = model.font_families().to_vec();
        (face.family_key(), choice.family.clone(), names)
    };
    let global = || {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::GlobalValue)),
        )
    };
    let current = current.unwrap_or_default();
    if let Some(picked) = name_list(ui, key, &current, global, &names) {
        ops.push(set(name, &["font", key], non_empty(picked)));
    }
}

/// Whether the profile replaces the fallback list, then its own list.
fn fallback_field(
    ui: &mut Ui,
    lang: Lang,
    model: &SettingsModel,
    name: &str,
    profile: &Profile,
    ops: &mut Vec<ProfileOp>,
) {
    let label = |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
    let path = ["font", "fallback"];
    let families = profile.font.fallback.as_deref();
    let current = match families {
        None => ProfileMsg::GlobalValue,
        Some(_) => ProfileMsg::CustomValue,
    };
    let mut picked = current;
    ComboBox::from_id_salt("profile_fallback_mode")
        .width(FIELD_WIDTH)
        .selected_text(label(current))
        .show_ui(ui, |ui| {
            for mode in [ProfileMsg::GlobalValue, ProfileMsg::CustomValue] {
                if ui.show_selectable(mode == picked, label(mode)).clicked() {
                    picked = mode;
                }
            }
        });
    if picked != current {
        // It starts from the list of the settings, to be changed.
        let value = (picked == ProfileMsg::CustomValue)
            .then(|| ProfileValue::List(model.config().font.fallback.clone()));
        ops.push(set(name, &path, value));
    }
    if let Some(families) = families
        && let Some(edited) = font_list(ui, lang, families, model.installed_families())
    {
        ops.push(set(name, &path, Some(ProfileValue::List(edited))));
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

/// A number of `[font]` a profile can change, besides the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FontNumber {
    LineHeight,
    LetterSpacing,
}

impl FontNumber {
    const ALL: [Self; 2] = [Self::LineHeight, Self::LetterSpacing];

    /// Its key in `[font]`.
    fn key(self) -> &'static str {
        match self {
            Self::LineHeight => "line_height",
            Self::LetterSpacing => "letter_spacing",
        }
    }

    fn label(self) -> ProfileMsg {
        match self {
            Self::LineHeight => ProfileMsg::LineHeight,
            Self::LetterSpacing => ProfileMsg::LetterSpacing,
        }
    }

    fn invalid(self) -> ProfileMsg {
        match self {
            Self::LineHeight => ProfileMsg::LineHeightInvalid,
            Self::LetterSpacing => ProfileMsg::LetterSpacingInvalid,
        }
    }

    fn of(self, font: &ProfileFont) -> Option<f32> {
        match self {
            Self::LineHeight => font.line_height,
            Self::LetterSpacing => font.letter_spacing,
        }
    }

    fn configured(self, config: &Config) -> f32 {
        match self {
            Self::LineHeight => config.font.line_height,
            Self::LetterSpacing => config.font.letter_spacing,
        }
    }

    /// The typed number as written in a profile; `None` out of bounds.
    fn value(self, text: &str) -> Option<ProfileValue> {
        let (min, max) = match self {
            Self::LineHeight => (MIN_LINE_HEIGHT, MAX_LINE_HEIGHT),
            Self::LetterSpacing => (MIN_LETTER_SPACING, MAX_LETTER_SPACING),
        };
        let typed: f32 = text.trim().replace(',', ".").parse().ok()?;
        (min..=max)
            .contains(&typed)
            .then(|| ProfileValue::Float(number(typed)))
    }
}

/// `value` as typed, without the digits an `f32` gains as an `f64`.
fn number(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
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
