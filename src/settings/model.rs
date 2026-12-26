//! What the settings tab shows and writes: field values from the applied
//! configuration, errors routed by key, the locked state of an unreadable file, and the
//! changes an edit makes to `config.toml`. Pure; drawn by `view`.

mod modes;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use alacritty_terminal::vte::ansi::Rgb;
use cosmic_text::fontdb;
use winit::keyboard::{Key, ModifiersState, PhysicalKey};

use super::snippets;
use crate::config::LAST_USED;
use crate::config::edit::profiles::RuleEntry;
use crate::config::layouts::{self, LayoutFile};
use crate::config::profiles;
use crate::config::profiles::Profile;
use crate::config::{
    self, BuiltinEffect, Config, ConfigError, ConfigErrorKind, CursorShape, EffectSource,
    HintPattern, Language, MAX_FONT_SIZE, MAX_KEY_HINTS_DELAY_MS, MAX_QUICK_TERMINAL_ANIMATION_MS,
    MAX_QUICK_TERMINAL_SIZE, MAX_SCROLLBACK_LINES, MAX_SEQUENCE_TIMEOUT_MS, MIN_FONT_SIZE,
    MIN_QUICK_TERMINAL_SIZE, OnClose, OpenMode, OpenRule, QuickTerminalEdge, QuickTerminalScreen,
    SshMode, StartupMode, TabPosition, TriggerConfig, UpdateInterval, WindowScope, WindowStartup,
};
use crate::i18n::{
    self, AiText, ChoiceMsg, HintPatternError, Lang, LayoutMsg, Msg, ProfileMsg,
    SettingsField as Field, SettingsGroup, SettingsSection as Section, UiText,
};
use crate::input::keybindings::{
    self, Binding, KeySequence, Keybindings, Launch, ModeId, NONE_ACTION,
};
use crate::input::{Action, ActionGroup};
use crate::theme::appearance::Appearance;
use crate::theme::palette::Palette;
use crate::theme::{self, ColorGroup, ColorKey, NameError};
use crate::timeline::triggers::TriggerPreset;

/// Errors of the last load of the configuration file, of its theme and of the profiles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoadErrors {
    pub config: Vec<ConfigError>,
    pub theme: Vec<ConfigError>,
    pub profiles: Vec<ConfigError>,
}

/// How a field is edited.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Widget {
    /// One value of [`SettingsModel::choices`], written on change.
    Choice,
    /// A number typed in a text field, written on `Enter` or focus loss.
    Number(NumberRange),
    /// A slider, written when the drag ends and on each keyboard step.
    Slider { min: f64, max: f64, step: f64 },
    /// A checkbox, written on change.
    Toggle,
    /// Free text, written on `Enter` or focus loss.
    Text,
    /// A shortcut captured from a key press, or cleared, written at once.
    Shortcut,
}

/// A group of the shortcuts list: a group of actions, or the layouts and profiles,
/// listed under them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShortcutGroup {
    Actions(ActionGroup),
    Launches,
}

impl ShortcutGroup {
    /// The groups, in the order of the list.
    pub fn all() -> impl Iterator<Item = Self> {
        ActionGroup::ALL
            .into_iter()
            .map(Self::Actions)
            .chain([Self::Launches])
    }

    pub fn of(binding: &Binding) -> Self {
        match binding {
            Binding::Action(action) => Self::Actions(action.group()),
            Binding::Launch(_) => Self::Launches,
        }
    }

    pub fn name(self) -> Msg {
        match self {
            Self::Actions(group) => Msg::ActionGroup(group),
            Self::Launches => Msg::LayoutsAndProfiles,
        }
    }
}

/// Accepted values of a number field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberRange {
    pub min: f64,
    pub max: Option<f64>,
    pub integer: bool,
}

/// An entry of a choice field: the value written to the file, and a label when the
/// value itself is not shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: Option<Msg>,
}

/// What the user did to a field.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Choice(String),
    Toggle(bool),
    Text(String),
    Number(f64),
}

/// Entry of an effect list opening the path field of a user shader; never written.
pub const FILE_CHOICE: &str = "file";

/// A value written to the file.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Integer(i64),
    Float(f64),
    Text(String),
    /// An array of strings.
    List(Vec<String>),
    /// The rules of `links.open`, written as inline tables, one per line.
    Rules(Vec<OpenRule>),
    /// The patterns of `hints.patterns`, written as inline tables, one per line.
    HintPatterns(Vec<HintPattern>),
}

impl From<Value> for toml_edit::Value {
    fn from(value: Value) -> Self {
        match value {
            Value::Bool(value) => value.into(),
            Value::Integer(value) => value.into(),
            Value::Float(value) => value.into(),
            Value::Text(value) => value.into(),
            Value::List(items) => toml_edit::Value::Array(items.into_iter().collect()),
            Value::Rules(rules) => toml_edit::Value::Array(rules_array(rules)),
            Value::HintPatterns(patterns) => toml_edit::Value::Array(patterns_array(patterns)),
        }
    }
}

/// `rules` as an array of inline tables, one per line, without the default mode.
fn rules_array(rules: Vec<OpenRule>) -> toml_edit::Array {
    let tables = rules.into_iter().map(|rule| {
        let mut table = toml_edit::InlineTable::new();
        let extensions: toml_edit::Array = rule.extensions.into_iter().collect();
        table.insert("extensions", extensions.into());
        table.insert("command", rule.command.into());
        if rule.mode != OpenMode::Auto
            && let Some(&(name, _)) = OpenMode::VALUES.iter().find(|(_, m)| *m == rule.mode)
        {
            table.insert("mode", name.into());
        }
        table
    });
    lines_array(tables)
}

/// `patterns` as an array of inline tables, one per line.
fn patterns_array(patterns: Vec<HintPattern>) -> toml_edit::Array {
    let tables = patterns.into_iter().map(|pattern| {
        let mut table = toml_edit::InlineTable::new();
        table.insert("name", pattern.name.into());
        table.insert("regex", pattern.regex.into());
        table
    });
    lines_array(tables)
}

/// `tables` as an array written one table per line.
fn lines_array(tables: impl Iterator<Item = toml_edit::InlineTable>) -> toml_edit::Array {
    let mut array: toml_edit::Array = tables
        .map(|table| {
            let mut value = toml_edit::Value::InlineTable(table);
            value.decor_mut().set_prefix("\n  ");
            value
        })
        .collect();
    if !array.is_empty() {
        array.set_trailing("\n");
        array.set_trailing_comma(true);
    }
    array
}

/// The rule typed in a row of the rules table: extensions separated by commas or
/// spaces, a command and a mode. The error says what keeps it from being written.
pub fn parse_open_rule(extensions: &str, command: &str, mode: OpenMode) -> Result<OpenRule, Msg> {
    let extensions = extensions
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let extension = part.strip_prefix('.').unwrap_or(part);
            (!extension.is_empty()).then(|| extension.to_owned())
        })
        .collect::<Option<Vec<_>>>()
        .filter(|list| !list.is_empty())
        .ok_or(Msg::OpenRuleNeedsExtensions)?;
    let command = command.trim();
    if command.is_empty() {
        return Err(Msg::OpenRuleNeedsCommand);
    }
    if shlex::split(command).is_none() {
        return Err(Msg::OpenRuleOpenQuote);
    }
    Ok(OpenRule {
        extensions,
        command: command.to_owned(),
        mode,
    })
}

/// The pattern typed in a row of the patterns table. The error says what keeps it from
/// being written.
pub fn parse_hint_pattern(name: &str, regex: &str) -> Result<HintPattern, Msg> {
    if regex.is_empty() && !name.trim().is_empty() {
        return Err(Msg::HintPatternNeedsRegex);
    }
    config::check_hint_pattern(name.trim(), regex).map_err(|reason| match reason {
        HintPatternError::Name => Msg::HintPatternNeedsName,
        HintPatternError::MissingKey(_) => Msg::HintPatternNeedsRegex,
        HintPatternError::Regex => Msg::HintPatternInvalid,
        HintPatternError::MatchesEmpty => Msg::HintPatternMatchesEmpty,
    })
}

pub use modes::{ModeRow, target_label};

/// A change to `config.toml`, by raw key segments (`["font", "size"]`).
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Set(Vec<String>, Value),
    Remove(Vec<String>),
    /// An empty table of `keybindings.toml`: a new mode.
    AddTable(Vec<String>),
    /// Renames a mode of `keybindings.toml`, with the `switch_mode:` naming it.
    RenameMode {
        from: String,
        to: String,
    },
}

/// A change to a theme file, made on the theme being edited
/// ([`SettingsModel::edited_theme`]).
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeOp {
    /// Sets one color; `None` empties it (only `selection_foreground`).
    SetColor(ColorKey, Option<Rgb>),
    /// Copies the theme to a new user theme of this name.
    Duplicate(String),
    /// Renames the user theme.
    Rename(String),
    /// Deletes the user theme.
    Delete,
}

/// Why a typed value is not written.
#[derive(Debug, Clone, PartialEq)]
pub enum InputError {
    NotANumber,
    NotAWholeNumber,
    AtLeast(f64),
    AtMost(f64),
    NotAShaderFile,
}

impl InputError {
    pub fn msg(&self) -> Msg {
        match self {
            InputError::NotANumber => Msg::NotANumber,
            InputError::NotAWholeNumber => Msg::NotAWholeNumber,
            InputError::AtLeast(min) => Msg::AtLeast(*min),
            InputError::AtMost(max) => Msg::AtMost(*max),
            InputError::NotAShaderFile => Msg::NotAShaderFile,
        }
    }
}

/// Section of the file holding the keys of each settings section.
const SECTION_KEYS: [(&str, Section); 22] = [
    ("language", Section::Language),
    ("font", Section::Font),
    ("window", Section::Window),
    ("scrollback", Section::Scrollback),
    ("cursor", Section::Cursor),
    ("effects", Section::Effects),
    ("selection", Section::Selection),
    ("links", Section::Links),
    ("hints", Section::Hints),
    ("tabs", Section::Tabs),
    ("theme", Section::Theme),
    ("keyboard", Section::Keyboard),
    ("keybindings", Section::Keyboard),
    ("notifications", Section::Notifications),
    ("quick_terminal", Section::QuickTerminal),
    ("snippets", Section::Snippets),
    ("ssh", Section::Ssh),
    ("profiles", Section::Profiles),
    ("layouts", Section::Layouts),
    ("updates", Section::Updates),
    ("help", Section::Help),
    ("ai", Section::Assistant),
];

/// A box of fields of a section, with its title if it has one.
pub type FieldGroup = (Option<SettingsGroup>, &'static [Field]);

/// The boxes of `section`, in display order: one after the other, their fields are
/// [`section_fields`]. The quick terminal switch is alone in the first one of its
/// section, which the view draws without a box.
pub fn section_groups(section: Section) -> &'static [FieldGroup] {
    match section {
        Section::Layouts => &[(None, &[Field::DefaultLayout])],
        Section::Assistant => &[(None, &[Field::AiEnabled]), (None, &[Field::AiProvider])],
        Section::Window => &[
            (
                Some(SettingsGroup::Startup),
                &[
                    Field::WindowStartup,
                    Field::StartupMode,
                    Field::WindowWidth,
                    Field::WindowHeight,
                ],
            ),
            (
                Some(SettingsGroup::Appearance),
                &[
                    Field::Padding,
                    Field::BackgroundOpacity,
                    Field::WindowProgress,
                ],
            ),
            (
                Some(SettingsGroup::Effects),
                &[Field::EffectsWindow, Field::EffectsWindowScope],
            ),
            (Some(SettingsGroup::Closing), &[Field::OnClose]),
            (Some(SettingsGroup::RemoteControl), &[Field::RemoteControl]),
        ],
        Section::Cursor => &[
            (None, &[Field::CursorShape, Field::CursorBlinking]),
            (Some(SettingsGroup::Effects), &[Field::EffectsCursor]),
        ],
        Section::Notifications => &[
            (
                Some(SettingsGroup::Triggers),
                &[
                    Field::NotificationsProgram,
                    Field::NotificationsCommandFinished,
                    Field::NotificationsCommandThreshold,
                    Field::NotificationsBell,
                ],
            ),
            (
                Some(SettingsGroup::Limits),
                &[
                    Field::NotificationsBurstCount,
                    Field::NotificationsPerSecond,
                ],
            ),
        ],
        Section::QuickTerminal => &[
            (None, &[Field::QuickTerminalEnabled]),
            (
                Some(SettingsGroup::Display),
                &[
                    Field::QuickTerminalEdge,
                    Field::QuickTerminalSize,
                    Field::QuickTerminalScreen,
                    Field::QuickTerminalAnimation,
                ],
            ),
            (
                Some(SettingsGroup::Behavior),
                &[
                    Field::QuickTerminalHotkey,
                    Field::QuickTerminalHideOnFocusLoss,
                    Field::QuickTerminalAutostart,
                ],
            ),
        ],
        Section::Language => const { &[(None, section_fields(Section::Language))] },
        Section::Font => const { &[(None, section_fields(Section::Font))] },
        Section::Scrollback => const { &[(None, section_fields(Section::Scrollback))] },
        Section::Effects => const { &[(None, section_fields(Section::Effects))] },
        Section::Selection => const { &[(None, section_fields(Section::Selection))] },
        Section::Links => const { &[(None, section_fields(Section::Links))] },
        Section::Hints => const { &[(None, section_fields(Section::Hints))] },
        Section::Tabs => const { &[(None, section_fields(Section::Tabs))] },
        Section::Theme => const { &[(None, section_fields(Section::Theme))] },
        Section::Keyboard => const { &[(None, section_fields(Section::Keyboard))] },
        Section::Snippets => const { &[(None, section_fields(Section::Snippets))] },
        Section::Ssh => const { &[(None, section_fields(Section::Ssh))] },
        Section::Profiles => const { &[(None, section_fields(Section::Profiles))] },
        Section::Updates => const { &[(None, section_fields(Section::Updates))] },
        Section::Help => const { &[(None, section_fields(Section::Help))] },
        Section::Triggers => const { &[(None, section_fields(Section::Triggers))] },
    }
}

/// The titles of the boxes of `section` under its fields, which have a view of their own.
fn own_boxes(section: Section) -> &'static [SettingsGroup] {
    match section {
        Section::Links => &[SettingsGroup::OpenRules],
        Section::Hints => &[SettingsGroup::HintPatterns],
        Section::Ssh => &[SettingsGroup::Hosts],
        Section::Assistant => &[SettingsGroup::Providers],
        Section::Profiles => &[SettingsGroup::ProfileList, SettingsGroup::Rules],
        Section::Layouts => &[SettingsGroup::LayoutList],
        Section::Triggers => &[SettingsGroup::BuiltInTriggers, SettingsGroup::OwnTriggers],
        _ => &[],
    }
}

/// Fields of `section`, in display order.
pub const fn section_fields(section: Section) -> &'static [Field] {
    match section {
        Section::Font => &[
            Field::FontFamily,
            Field::FontSize,
            Field::FontLigatures,
            Field::FontFeatures,
        ],
        Section::Layouts => &[Field::DefaultLayout],
        Section::Assistant => &[Field::AiEnabled, Field::AiProvider],
        Section::Window => &[
            Field::WindowStartup,
            Field::StartupMode,
            Field::WindowWidth,
            Field::WindowHeight,
            Field::Padding,
            Field::BackgroundOpacity,
            Field::WindowProgress,
            Field::EffectsWindow,
            Field::EffectsWindowScope,
            Field::OnClose,
            Field::RemoteControl,
        ],
        Section::Scrollback => &[Field::ScrollbackLines],
        Section::Cursor => &[
            Field::CursorShape,
            Field::CursorBlinking,
            Field::EffectsCursor,
        ],
        Section::Effects => &[
            Field::EffectsCursor,
            Field::EffectsWindow,
            Field::EffectsWindowScope,
            Field::EffectsAnimated,
            Field::EffectsReducedMotion,
        ],
        Section::Selection => &[Field::WordSeparators],
        Section::Links => &[Field::FilePaths],
        Section::Hints => &[],
        Section::Tabs => &[Field::TabPosition],
        Section::Language => &[Field::Language],
        Section::Theme => &[
            Field::ThemeFollow,
            Field::ThemeName,
            Field::ThemeLight,
            Field::ThemeDark,
        ],
        Section::Keyboard => &[
            Field::KeyboardIme,
            Field::KeyboardSequenceTimeout,
            Field::KeyboardKeyHintsDelay,
        ],
        Section::Notifications => &[
            Field::NotificationsProgram,
            Field::NotificationsCommandFinished,
            Field::NotificationsCommandThreshold,
            Field::NotificationsBell,
            Field::NotificationsBurstCount,
            Field::NotificationsPerSecond,
        ],
        Section::QuickTerminal => &[
            Field::QuickTerminalEnabled,
            Field::QuickTerminalEdge,
            Field::QuickTerminalSize,
            Field::QuickTerminalScreen,
            Field::QuickTerminalAnimation,
            Field::QuickTerminalHotkey,
            Field::QuickTerminalHideOnFocusLoss,
            Field::QuickTerminalAutostart,
        ],
        Section::Updates => &[
            Field::UpdatesCheck,
            Field::UpdatesInterval,
            Field::UpdatesWhatsNew,
        ],
        Section::Snippets => &[Field::SnippetsProject],
        Section::Ssh => &[Field::SshIntegration],
        Section::Profiles => &[Field::DefaultProfile],
        Section::Help => &[Field::HelpTips],
        // Its switches write `triggers.toml`, not a key of the configuration.
        Section::Triggers => &[],
    }
}

/// Key of `field` in the file; `None` for the appearance toggle, which has none.
fn path(field: Field) -> Option<&'static [&'static str]> {
    Some(match field {
        Field::Language => &["language"],
        Field::FontFamily => &["font", "family"],
        Field::FontSize => &["font", "size"],
        Field::FontLigatures => &["font", "ligatures"],
        Field::FontFeatures => &["font", "features"],
        Field::StartupMode => &["window", "startup_mode"],
        Field::WindowWidth => &["window", "width"],
        Field::WindowHeight => &["window", "height"],
        Field::Padding => &["window", "padding"],
        Field::BackgroundOpacity => &["window", "background_opacity"],
        Field::WindowProgress => &["window", "progress"],
        Field::WindowStartup => &["window", "startup"],
        Field::DefaultLayout => &["layouts", "default"],
        Field::OnClose => &["window", "on_close"],
        Field::RemoteControl => &["window", "remote_control"],
        Field::ScrollbackLines => &["scrollback", "lines"],
        Field::CursorShape => &["cursor", "shape"],
        Field::CursorBlinking => &["cursor", "blinking"],
        Field::EffectsCursor => &["effects", "cursor"],
        Field::EffectsWindow => &["effects", "window"],
        Field::EffectsWindowScope => &["effects", "window_scope"],
        Field::EffectsAnimated => &["effects", "animated"],
        Field::EffectsReducedMotion => &["effects", "reduced_motion"],
        Field::KeyboardIme => &["keyboard", "ime"],
        Field::KeyboardSequenceTimeout => &["keyboard", "sequence_timeout_ms"],
        Field::KeyboardKeyHintsDelay => &["keyboard", "key_hints_delay_ms"],
        Field::WordSeparators => &["selection", "word_separators"],
        Field::FilePaths => &["links", "file_paths"],
        Field::TabPosition => &["tabs", "position"],
        Field::ThemeFollow => return None,
        Field::ThemeName => &["theme", "name"],
        Field::ThemeLight => &["theme", "light"],
        Field::ThemeDark => &["theme", "dark"],
        Field::UpdatesCheck => &["updates", "check"],
        Field::UpdatesInterval => &["updates", "interval"],
        Field::UpdatesWhatsNew => &["updates", "whats_new"],
        Field::NotificationsProgram => &["notifications", "program"],
        Field::NotificationsCommandFinished => &["notifications", "command_finished"],
        Field::NotificationsCommandThreshold => &["notifications", "command_threshold"],
        Field::NotificationsBell => &["notifications", "bell"],
        Field::NotificationsBurstCount => &["notifications", "rate_limit", "burst_count"],
        Field::NotificationsPerSecond => &["notifications", "rate_limit", "per_second"],
        Field::QuickTerminalEnabled => &["quick_terminal", "enabled"],
        Field::QuickTerminalHotkey => &["quick_terminal", "hotkey"],
        Field::QuickTerminalEdge => &["quick_terminal", "edge"],
        Field::QuickTerminalSize => &["quick_terminal", "size"],
        Field::QuickTerminalScreen => &["quick_terminal", "screen"],
        Field::QuickTerminalAnimation => &["quick_terminal", "animation_ms"],
        Field::QuickTerminalHideOnFocusLoss => &["quick_terminal", "hide_on_focus_loss"],
        Field::QuickTerminalAutostart => &["quick_terminal", "autostart"],
        Field::SnippetsProject => &["snippets", "project"],
        Field::HelpTips => &["help", "tips"],
        Field::SshIntegration => &["ssh", "integration"],
        Field::DefaultProfile => &["profiles", "default"],
        Field::AiEnabled => &["ai", "enabled"],
        Field::AiProvider => &["ai", "provider"],
    })
}

/// Key of `field` as written in the documentation, `font.size`; `None` for the appearance
/// toggle, which has none.
pub fn key(field: Field) -> Option<String> {
    path(field).map(|path| path.join("."))
}

/// Where the configuration reference documents `field`: its table, empty for a key at
/// the top of the file, and its key. The appearance toggle is documented with the
/// `theme.light` and `theme.dark` it writes.
pub fn reference(field: Field) -> (&'static [&'static str], &'static str) {
    let path = path(field).unwrap_or(&["theme", "light"]);
    match path.split_last() {
        Some((key, table)) => (table, key),
        None => (&[], ""),
    }
}

fn owned(path: &[&str]) -> Vec<String> {
    path.iter().map(|segment| (*segment).to_owned()).collect()
}

/// How `field` is edited.
pub fn widget(field: Field) -> Widget {
    let window_size = NumberRange {
        min: 1.0,
        max: Some(f64::from(u32::MAX)),
        integer: true,
    };
    match field {
        Field::Language
        | Field::FontFamily
        | Field::StartupMode
        | Field::WindowStartup
        | Field::DefaultLayout
        | Field::OnClose
        | Field::CursorShape
        | Field::EffectsCursor
        | Field::EffectsWindow
        | Field::EffectsWindowScope
        | Field::TabPosition
        | Field::ThemeName
        | Field::ThemeLight
        | Field::ThemeDark
        | Field::UpdatesInterval
        | Field::SshIntegration
        | Field::DefaultProfile
        | Field::AiProvider
        | Field::QuickTerminalEdge
        | Field::QuickTerminalScreen => Widget::Choice,
        Field::FontSize => Widget::Number(NumberRange {
            min: f64::from(MIN_FONT_SIZE),
            max: Some(f64::from(MAX_FONT_SIZE)),
            integer: false,
        }),
        Field::WindowWidth | Field::WindowHeight => Widget::Number(window_size),
        Field::Padding | Field::NotificationsPerSecond => Widget::Number(NumberRange {
            min: 0.0,
            max: None,
            integer: false,
        }),
        Field::ScrollbackLines => Widget::Number(NumberRange {
            min: 0.0,
            max: Some(MAX_SCROLLBACK_LINES as f64),
            integer: true,
        }),
        Field::BackgroundOpacity => Widget::Slider {
            min: 0.0,
            max: 1.0,
            step: 0.01,
        },
        Field::NotificationsCommandThreshold | Field::NotificationsBurstCount => {
            Widget::Number(NumberRange {
                min: 1.0,
                max: Some(f64::from(u32::MAX)),
                integer: true,
            })
        }
        Field::QuickTerminalSize => Widget::Number(NumberRange {
            min: f64::from(MIN_QUICK_TERMINAL_SIZE),
            max: Some(f64::from(MAX_QUICK_TERMINAL_SIZE)),
            integer: true,
        }),
        Field::QuickTerminalAnimation => Widget::Number(NumberRange {
            min: 0.0,
            max: Some(f64::from(MAX_QUICK_TERMINAL_ANIMATION_MS)),
            integer: true,
        }),
        Field::KeyboardSequenceTimeout => Widget::Number(NumberRange {
            min: 0.0,
            max: Some(f64::from(MAX_SEQUENCE_TIMEOUT_MS)),
            integer: true,
        }),
        Field::KeyboardKeyHintsDelay => Widget::Number(NumberRange {
            min: 0.0,
            max: Some(f64::from(MAX_KEY_HINTS_DELAY_MS)),
            integer: true,
        }),
        Field::FontLigatures
        | Field::CursorBlinking
        | Field::EffectsAnimated
        | Field::EffectsReducedMotion
        | Field::KeyboardIme
        | Field::UpdatesCheck
        | Field::UpdatesWhatsNew
        | Field::WindowProgress
        | Field::RemoteControl
        | Field::ThemeFollow
        | Field::NotificationsProgram
        | Field::NotificationsCommandFinished
        | Field::NotificationsBell
        | Field::QuickTerminalEnabled
        | Field::QuickTerminalHideOnFocusLoss
        | Field::QuickTerminalAutostart
        | Field::SnippetsProject
        | Field::HelpTips
        | Field::FilePaths
        | Field::AiEnabled => Widget::Toggle,
        Field::WordSeparators | Field::FontFeatures => Widget::Text,
        Field::QuickTerminalHotkey => Widget::Shortcut,
    }
}

fn name_of<T: PartialEq + Copy>(values: &[(&'static str, T)], value: T) -> &'static str {
    values
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("", |(name, _)| name)
}

/// Entries of the `values` of an enum: the value written to the file, shown by its
/// translated label.
fn names<T: Copy + Into<ChoiceMsg>>(values: &[(&'static str, T)]) -> Vec<Choice> {
    values
        .iter()
        .map(|&(name, value)| Choice {
            value: name.to_owned(),
            label: Some(Msg::Choice(value.into())),
        })
        .collect()
}

/// The value of an effect slot as written in the file: its name or its path.
fn effect_name(source: &EffectSource, values: &[(&str, EffectSource)]) -> String {
    match source {
        EffectSource::File(path) => path.to_string_lossy().into_owned(),
        named => values
            .iter()
            .find(|(_, value)| value == named)
            .map_or_else(String::new, |(name, _)| (*name).to_owned()),
    }
}

/// Entries of an effect list: the built-in effects by name, then the user shader.
fn effect_choices(values: &[(&str, EffectSource)]) -> Vec<Choice> {
    let mut choices: Vec<Choice> = values
        .iter()
        .map(|(name, source)| {
            let builtin: Option<BuiltinEffect> = match source {
                EffectSource::Builtin(effect) => Some(*effect),
                EffectSource::Off | EffectSource::File(_) => None,
            };
            Choice {
                value: (*name).to_owned(),
                label: Some(Msg::Choice(ChoiceMsg::Effect(builtin))),
            }
        })
        .collect();
    choices.push(Choice {
        value: FILE_CHOICE.to_owned(),
        label: Some(Msg::EffectFile),
    });
    choices
}

/// Monospace families of `db`, sorted, each once.
pub fn monospace_families(db: &fontdb::Database) -> Vec<String> {
    let mut families: Vec<String> = db
        .faces()
        .filter(|face| face.monospaced)
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    families.sort();
    families.dedup();
    families
}

/// Parses a number of `range` typed in `lang`: its decimal separator or a point, its
/// group separator ignored ([`i18n::parse_number`]).
fn parse_number(text: &str, range: NumberRange, lang: Lang) -> Result<Value, InputError> {
    let number = i18n::parse_number(lang, text)
        .filter(|n| n.is_finite())
        .ok_or(InputError::NotANumber)?;
    if range.integer && number.fract() != 0.0 {
        return Err(InputError::NotAWholeNumber);
    }
    if number < range.min {
        return Err(InputError::AtLeast(range.min));
    }
    if let Some(max) = range.max
        && number > max
    {
        return Err(InputError::AtMost(max));
    }
    Ok(if range.integer {
        Value::Integer(number as i64)
    } else {
        Value::Float(number)
    })
}

/// Whether writing `new` over `current` changes nothing. Floats are compared at the
/// precision the configuration keeps them (`f32`).
fn same(current: &Value, new: &Value) -> bool {
    match (current, new) {
        (Value::Float(a), Value::Float(b)) => *a as f32 == *b as f32,
        (a, b) => a == b,
    }
}

/// The settings tab's state.
#[derive(Debug, Clone)]
pub struct SettingsModel {
    config: Config,
    errors: LoadErrors,
    /// Error of the last write, cleared by the next write or reload.
    write_error: Option<ConfigError>,
    theme_choices: Vec<String>,
    /// Names of the files of the profiles folder.
    profile_choices: Vec<String>,
    /// The profiles of those files, their paths as written (`~` kept).
    profile_files: BTreeMap<String, Profile>,
    /// The rules of `config.toml`, faulty ones included, in the order of the file.
    rules: Vec<RuleEntry>,
    /// Names of the files of the layouts folder.
    layout_choices: Vec<String>,
    /// The layouts of those files, each with the errors of its file.
    layout_files: BTreeMap<String, (LayoutFile, Vec<ConfigError>)>,
    font_families: Vec<String>,
    /// Names of the connected screens, offered by `quick_terminal.screen`.
    screens: Vec<String>,
    /// The shortcut table of `config`.
    keybindings: Keybindings,
    /// The config directory, holding the user themes; `None` for built-in themes only.
    dir: Option<PathBuf>,
    /// The system appearance, which picks the active theme when following it.
    appearance: Appearance,
    /// The theme shown in the theme editor: the active theme when the window opens.
    edited_theme: String,
    /// The colors of `edited_theme`, read again on each reload.
    edited_palette: Palette,
    /// Whether `edited_theme` has no user file, and so cannot be changed.
    edited_is_built_in: bool,
    /// Whether the process runs under Wayland, where the quick terminal is unavailable.
    wayland: bool,
    /// Language the number fields are written and typed in.
    lang: Lang,
    /// Where the roots of the snippet tree come from besides the configuration.
    snippet_env: snippets::Env,
    /// The roots of the snippet tree, read from the disk again after each change.
    snippet_roots: Vec<snippets::Root>,
}

impl SettingsModel {
    /// The model of the applied `config` and the `errors` of its last load, with the
    /// user themes of `dir` under the system `appearance`. The theme editor shows the
    /// active theme.
    pub fn new(
        config: &Config,
        errors: &LoadErrors,
        dir: Option<PathBuf>,
        appearance: Appearance,
    ) -> Self {
        let edited_theme = config.theme.active(appearance).to_owned();
        let mut model = Self {
            config: config.clone(),
            errors: errors.clone(),
            write_error: None,
            theme_choices: theme::available(dir.as_deref(), &config.theme.unlocked),
            profile_choices: Vec::new(),
            profile_files: BTreeMap::new(),
            rules: Vec::new(),
            layout_choices: Vec::new(),
            layout_files: BTreeMap::new(),
            font_families: Vec::new(),
            screens: Vec::new(),
            keybindings: Keybindings::with_modes(&config.keybindings, &config.modes),
            dir,
            appearance,
            edited_theme,
            edited_palette: theme::default_palette().clone(),
            edited_is_built_in: true,
            wayland: false,
            lang: Lang::default(),
            snippet_env: snippets::Env::default(),
            snippet_roots: Vec::new(),
        };
        model.reload_edited_theme();
        model.read_snippet_roots();
        model.read_profiles();
        model.read_layouts();
        model
    }

    /// Reads the profile files and the rules from the disk again: after a change of
    /// them.
    pub fn read_profiles(&mut self) {
        let Some(dir) = self.dir.as_deref() else {
            return;
        };
        self.profile_choices = profiles::list(dir);
        self.profile_files = self
            .profile_choices
            .iter()
            .filter_map(|name| {
                let (profile, _) = profiles::load(dir, name, None)?;
                Some((name.clone(), profile))
            })
            .collect();
        self.rules = crate::config::edit::profiles::read_rules(dir);
    }

    /// Names of the profiles, sorted.
    pub fn profile_names(&self) -> &[String] {
        &self.profile_choices
    }

    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profile_files.get(name)
    }

    /// The rules of `config.toml`, in the order of their priority.
    pub fn rules(&self) -> &[RuleEntry] {
        &self.rules
    }

    /// `typed` as the name of a new profile, refused when it cannot name a file or is
    /// taken.
    pub fn new_profile_name(&self, typed: &str) -> Result<String, NameError> {
        let name = typed.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if profiles::file(Path::new(""), name).is_none() {
            return Err(NameError::Invalid);
        }
        if self.profile_choices.iter().any(|taken| taken == name) {
            return Err(NameError::Taken);
        }
        Ok(name.to_owned())
    }

    /// Reads the layout files from the disk again: after a change of them.
    pub fn read_layouts(&mut self) {
        let Some(dir) = self.dir.as_deref() else {
            return;
        };
        let home = std::env::var_os("HOME").map(PathBuf::from);
        self.layout_choices = layouts::list(dir);
        self.layout_files = self
            .layout_choices
            .iter()
            .filter_map(|name| Some((name.clone(), layouts::load(dir, name, home.as_deref())?)))
            .collect();
    }

    /// Names of the layouts, sorted.
    pub fn layout_names(&self) -> &[String] {
        &self.layout_choices
    }

    /// The layout `name` and the errors of its file.
    pub fn layout(&self, name: &str) -> Option<(&LayoutFile, &[ConfigError])> {
        let (layout, errors) = self.layout_files.get(name)?;
        Some((layout, errors))
    }

    /// `typed` as the name of a new layout, refused when it cannot name a file or is
    /// taken.
    pub fn new_layout_name(&self, typed: &str) -> Result<String, NameError> {
        let name = typed.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if layouts::file(Path::new(""), name).is_none() {
            return Err(NameError::Invalid);
        }
        if self.layout_choices.iter().any(|taken| taken == name) {
            return Err(NameError::Taken);
        }
        Ok(name.to_owned())
    }

    /// The monospaced font families offered.
    pub fn font_families(&self) -> &[String] {
        &self.font_families
    }

    /// Takes where the snippet roots come from, and reads the tree again.
    pub fn set_snippet_env(&mut self, env: snippets::Env) {
        self.snippet_env = env;
        self.read_snippet_roots();
    }

    /// Reads the snippet tree again: after a change of the folders, the files or the panes.
    pub fn read_snippet_roots(&mut self) {
        self.snippet_roots = snippets::roots(&self.snippet_env, &self.config.snippets.folders);
    }

    /// The roots of the snippet tree.
    pub fn snippet_roots(&self) -> &[snippets::Root] {
        &self.snippet_roots
    }

    /// The folder where `.graphene/snippets/` can be created, if any.
    pub fn creatable_project(&self) -> Option<PathBuf> {
        snippets::creatable_project(&self.snippet_env, &self.snippet_roots)
    }

    /// The directories the snippet roots are found from.
    pub fn snippet_env(&self) -> &snippets::Env {
        &self.snippet_env
    }

    /// The change adding `typed` to `snippets.folders`.
    pub fn add_snippet_folder(&self, typed: &str) -> Result<Option<Change>, snippets::FolderError> {
        snippets::add_folder(
            &self.config.snippets.folders,
            typed,
            self.snippet_env.home.as_deref(),
        )
    }

    /// The change removing `entry` from `snippets.folders`.
    pub fn remove_snippet_folder(&self, entry: &std::path::Path) -> Change {
        snippets::remove_folder(&self.config.snippets.folders, entry)
    }

    /// Takes a reloaded configuration, its errors and the system appearance.
    pub fn refresh(&mut self, config: &Config, errors: &LoadErrors, appearance: Appearance) {
        self.config = config.clone();
        self.errors = errors.clone();
        self.appearance = appearance;
        self.write_error = None;
        self.keybindings = Keybindings::with_modes(&self.config.keybindings, &self.config.modes);
        self.reload_edited_theme();
        self.read_snippet_roots();
        self.read_profiles();
        self.read_layouts();
    }

    /// Takes the configuration parsed from the file just written, before the reload
    /// reports it; the theme errors stay those of the last load.
    pub fn written(&mut self, config: Config, config_errors: Vec<ConfigError>) {
        self.config = config;
        self.errors.config = config_errors;
        self.write_error = None;
        self.keybindings = Keybindings::with_modes(&self.config.keybindings, &self.config.modes);
        self.reload_edited_theme();
        self.read_snippet_roots();
        self.read_profiles();
        self.read_layouts();
    }

    /// The theme the configuration loads under the current appearance.
    pub fn active_theme(&self) -> &str {
        self.config.theme.active(self.appearance)
    }

    /// The colors of the active theme, as the reload loads them.
    pub fn active_palette(&self) -> Palette {
        theme::load(self.active_theme(), self.dir.as_deref()).0
    }

    /// The colors to show in the terminal window while `picked` is chosen for its key:
    /// the edited palette with that color, only when the edited theme is the active one.
    pub fn live_preview(&self, picked: Option<(ColorKey, Rgb)>) -> Option<Palette> {
        let (key, color) = picked?;
        if self.edited_theme != self.active_theme() {
            return None;
        }
        let mut palette = self.edited_palette.clone();
        key.set(&mut palette, Some(color));
        Some(palette)
    }

    /// The theme shown in the theme editor.
    pub fn edited_theme(&self) -> &str {
        &self.edited_theme
    }

    /// The colors of the edited theme.
    pub fn edited_palette(&self) -> &Palette {
        &self.edited_palette
    }

    /// Whether the edited theme is built in (no user file): it cannot be changed, only
    /// duplicated.
    pub fn edited_is_built_in(&self) -> bool {
        self.edited_is_built_in
    }

    /// Shows `name` in the theme editor, independently of the active theme.
    pub fn edit_theme(&mut self, name: &str) {
        name.clone_into(&mut self.edited_theme);
        self.reload_edited_theme();
    }

    /// Reads the edited theme again; one that no longer exists (deleted or renamed)
    /// gives way to the active theme.
    fn reload_edited_theme(&mut self) {
        let dir = self.dir.as_deref();
        if !theme::available(dir, &self.config.theme.unlocked).contains(&self.edited_theme) {
            self.edited_theme = self.config.theme.active(self.appearance).to_owned();
        }
        self.edited_palette = theme::load(&self.edited_theme, dir).0;
        self.edited_is_built_in = !dir
            .and_then(|dir| theme::user_file(dir, &self.edited_theme))
            .is_some_and(|file| file.is_file());
    }

    /// Checks `op` on the edited theme and returns the changes it makes to
    /// `config.toml`, to write before `op` itself:
    /// - duplicating points the active theme's key to the copy;
    /// - renaming moves each of `theme.name`, `theme.light` and `theme.dark` naming the
    ///   edited theme to the new name;
    /// - deleting sets those keys back to `graphene-night`.
    ///
    /// The new name of a copy or a rename must be free ([`theme::valid_name`]).
    pub fn theme_op(&self, op: ThemeOp) -> Result<(Vec<Change>, ThemeOp), NameError> {
        let changes = match &op {
            ThemeOp::SetColor(..) => Vec::new(),
            ThemeOp::Duplicate(name) => {
                theme::valid_name(name, self.dir.as_deref())?;
                let key = self.config.theme.active_key(self.appearance);
                vec![Change::Set(owned(key), Value::Text(name.clone()))]
            }
            ThemeOp::Rename(name) => {
                theme::valid_name(name, self.dir.as_deref())?;
                self.theme_keys_naming_edited(name)
            }
            ThemeOp::Delete => self.theme_keys_naming_edited(theme::DEFAULT_THEME),
        };
        Ok((changes, op))
    }

    /// Sets to `name` each of `theme.name`, `theme.light` and `theme.dark` that names
    /// the edited theme.
    fn theme_keys_naming_edited(&self, name: &str) -> Vec<Change> {
        let theme = &self.config.theme;
        [
            ("name", Some(&theme.name)),
            ("light", theme.light.as_ref()),
            ("dark", theme.dark.as_ref()),
        ]
        .into_iter()
        .filter(|(_, value)| value.is_some_and(|value| *value == self.edited_theme))
        .map(|(key, _)| Change::Set(owned(&["theme", key]), Value::Text(name.to_owned())))
        .collect()
    }

    /// Records a failed write.
    pub fn write_failed(&mut self, error: &ConfigError) {
        self.write_error = Some(error.clone());
    }

    /// The user and built-in themes.
    pub fn theme_choices(&self) -> &[String] {
        &self.theme_choices
    }

    pub fn set_theme_choices(&mut self, choices: Vec<String>) {
        self.theme_choices = choices;
    }

    pub fn set_font_families(&mut self, families: Vec<String>) {
        self.font_families = families;
    }

    /// Sets the names of the connected screens, without duplicates nor the reserved
    /// `active` and `primary` values.
    pub fn set_screens(&mut self, screens: Vec<String>) {
        let mut kept: Vec<String> = Vec::new();
        for name in screens {
            let reserved = matches!(
                QuickTerminalScreen::parse(&name),
                Err(_) | Ok(QuickTerminalScreen::Active | QuickTerminalScreen::Primary)
            );
            if !reserved && !kept.contains(&name) {
                kept.push(name);
            }
        }
        self.screens = kept;
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The changes unlocking the hidden theme and making it the active one: adds it to
    /// `theme.unlocked` unless it already is there, and sets the key of the active theme
    /// (`theme.name`, or `theme.light` / `theme.dark` when following the appearance).
    pub fn unlock_hidden_theme(&self) -> Vec<Change> {
        let hidden = crate::easter_eggs::HIDDEN_THEME;
        let theme = &self.config.theme;
        let mut changes = Vec::new();
        if !theme.unlocked.iter().any(|name| name == hidden) {
            let mut unlocked = theme.unlocked.clone();
            unlocked.push(hidden.to_owned());
            changes.push(Change::Set(
                owned(&["theme", "unlocked"]),
                Value::List(unlocked),
            ));
        }
        let key = theme.active_key(self.appearance);
        changes.push(Change::Set(owned(key), Value::Text(hidden.to_owned())));
        changes
    }

    /// The syntax or read error of `config.toml` that keeps the fields of the sections
    /// from being edited, if any.
    pub fn locked(&self) -> Option<&ConfigError> {
        self.blocking_error(false)
    }

    /// The syntax or read error of `keybindings.toml` that keeps the keyboard shortcuts
    /// from being edited, if any.
    pub fn shortcuts_locked(&self) -> Option<&ConfigError> {
        self.blocking_error(true)
    }

    fn blocking_error(&self, shortcuts: bool) -> Option<&ConfigError> {
        self.errors.config.iter().find(|error| {
            matches!(error.kind, ConfigErrorKind::Syntax | ConfigErrorKind::Read)
                && !in_triggers_file(error)
                && in_keybindings_file(error) == shortcuts
        })
    }

    /// The syntax or read error of `triggers.toml` that keeps the triggers from being
    /// edited, if any.
    pub fn triggers_locked(&self) -> Option<&ConfigError> {
        self.errors.config.iter().find(|error| {
            matches!(error.kind, ConfigErrorKind::Syntax | ConfigErrorKind::Read)
                && in_triggers_file(error)
        })
    }

    /// The entries of `triggers.toml` that could be read, in the order of the file.
    pub fn triggers(&self) -> &[TriggerConfig] {
        &self.config.triggers
    }

    /// Whether an entry turns `preset` on.
    pub fn preset_on(&self, preset: TriggerPreset) -> bool {
        self.config
            .triggers
            .iter()
            .any(|trigger| trigger.preset == Some(preset) && trigger.enabled)
    }

    /// Sets the language the number fields are written and typed in.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    /// Records whether the process runs under Wayland.
    pub fn set_wayland(&mut self, wayland: bool) {
        self.wayland = wayland;
    }

    /// Why `section` is not available on this platform, if it is not: the quick
    /// terminal under Wayland. The section is shown disabled with this message.
    pub fn unavailable(&self, section: Section) -> Option<Msg> {
        (self.wayland && section == Section::QuickTerminal)
            .then_some(Msg::QuickTerminalUnavailableOnWayland)
    }

    /// Whether the quick terminal section shows that it is turned off: its other
    /// fields are disabled, but the section itself is neither locked nor unavailable.
    pub fn quick_terminal_disabled(&self, section: Section) -> bool {
        section == Section::QuickTerminal
            && !self.config.quick_terminal.enabled
            && self.locked().is_none()
            && self.unavailable(section).is_none()
    }

    /// Whether `field` can be edited, within a section that can: the quick terminal
    /// settings other than its switch are disabled while it is turned off.
    /// The area of the window effect is disabled without a window effect.
    pub fn field_enabled(&self, field: Field) -> bool {
        if field == Field::EffectsWindowScope {
            return self.config.effects.window != EffectSource::Off;
        }
        self.config.quick_terminal.enabled
            || field == Field::QuickTerminalEnabled
            || !section_fields(Section::QuickTerminal).contains(&field)
    }

    /// The last failed write, in the language of the model.
    pub fn write_error(&self) -> Option<UiText> {
        self.write_error.as_ref().map(|error| error.text(self.lang))
    }

    /// Whether `field` is shown: the theme name without the appearance toggle, the
    /// light and dark themes with it.
    pub fn visible(&self, field: Field) -> bool {
        let follows = self.config.theme.follows_appearance();
        match field {
            Field::ThemeName => !follows,
            Field::ThemeLight | Field::ThemeDark => follows,
            _ => true,
        }
    }

    /// The titles of the boxes shown in `section`.
    pub fn box_titles(&self, section: Section) -> impl Iterator<Item = SettingsGroup> {
        let of_fields = section_groups(section)
            .iter()
            .filter(|(_, fields)| fields.iter().any(|&field| self.visible(field)))
            .filter_map(|&(title, _)| title);
        of_fields.chain(own_boxes(section).iter().copied())
    }

    /// The fixed texts drawn in the own boxes of `section`, but their titles: hints,
    /// columns, labels of the selected profile or layout, theme colors and built-in triggers. A message of an empty list is not
    /// one of them.
    pub fn box_texts(&self, section: Section) -> Vec<Msg> {
        let columns = |shown: bool, columns: &[Msg]| {
            let shown = if shown { columns } else { &[] };
            shown.to_vec()
        };
        match section {
            Section::Ssh => vec![Msg::SshHostsHint, Msg::SshHostNew],
            Section::Assistant => self.assistant_texts(),
            Section::Links => {
                let mut texts = vec![Msg::OpenRulesHint];
                texts.extend(columns(
                    !self.open_rules().is_empty(),
                    &[
                        Msg::OpenRuleExtensions,
                        Msg::OpenRuleCommand,
                        Msg::OpenRuleMode,
                    ],
                ));
                texts
            }
            Section::Hints => {
                let mut texts = vec![Msg::HintPatternsHint];
                texts.extend(columns(
                    !self.hint_patterns().is_empty(),
                    &[Msg::HintPatternName, Msg::HintPatternRegex],
                ));
                texts
            }
            Section::Profiles => {
                let mut texts = [ProfileMsg::RulesHint, ProfileMsg::NewRule]
                    .map(Msg::ProfileEditor)
                    .to_vec();
                texts.extend(columns(
                    !self.profile_files.is_empty(),
                    &[
                        ProfileMsg::Command,
                        ProfileMsg::Directory,
                        ProfileMsg::Environment,
                        ProfileMsg::Theme,
                        ProfileMsg::FontFamily,
                        ProfileMsg::FontSize,
                        ProfileMsg::Colors,
                    ]
                    .map(Msg::ProfileEditor),
                ));
                texts
            }
            Section::Layouts => columns(
                !self.layout_files.is_empty(),
                &[
                    Msg::LayoutEditor(LayoutMsg::TabTitle),
                    Msg::LayoutEditor(LayoutMsg::TabShown),
                    Msg::LayoutEditor(LayoutMsg::Hint),
                    Msg::LayoutEditor(LayoutMsg::PaneProfile),
                    Msg::ProfileEditor(ProfileMsg::Command),
                    Msg::ProfileEditor(ProfileMsg::Directory),
                    Msg::ProfileEditor(ProfileMsg::Environment),
                    Msg::LayoutEditor(LayoutMsg::PaneActive),
                ],
            ),
            Section::Triggers => TriggerPreset::ALL
                .into_iter()
                .flat_map(|preset| {
                    [
                        Msg::TriggerPreset(preset),
                        Msg::TriggerPresetDescription(preset),
                    ]
                })
                .collect(),
            Section::Theme => {
                let colors = ColorGroup::ALL.into_iter().flat_map(|group| {
                    let names = group.keys().map(Msg::ThemeColor);
                    std::iter::once(Msg::ThemeColorGroup(group)).chain(names)
                });
                [
                    Msg::ThemeEditor,
                    Msg::ThemeEditorIntro,
                    Msg::EditedTheme,
                    Msg::ThemeColorsHint,
                    Msg::KeepTextColor,
                ]
                .into_iter()
                .chain(colors)
                .collect()
            }
            _ => Vec::new(),
        }
    }

    /// The names the user gave to what `section` lists: profiles, layouts, snippets of
    /// every location or triggers.
    pub fn entry_names(&self, section: Section) -> Vec<String> {
        match section {
            Section::Profiles => self.profile_names().to_vec(),
            Section::Layouts => self.layout_names().to_vec(),
            Section::Assistant => self.ai_provider_names(),
            Section::Snippets => self
                .snippet_roots
                .iter()
                .flat_map(|root| snippets::snippet_names(&root.tree))
                .collect(),
            Section::Triggers => self
                .triggers()
                .iter()
                .filter(|trigger| trigger.preset.is_none())
                .map(|trigger| trigger.name.clone())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Current value of a field that has a key.
    fn value(&self, field: Field) -> Value {
        let c = &self.config;
        let text = |name: &str| Value::Text(name.to_owned());
        match field {
            Field::Language => text(name_of(&Language::VALUES, c.language)),
            Field::FontFamily => text(c.font.family.as_deref().unwrap_or_default()),
            Field::FontSize => Value::Float(f64::from(c.font.size)),
            Field::FontLigatures => Value::Bool(c.font.ligatures),
            Field::FontFeatures => text(&c.font.features.to_string()),
            Field::StartupMode => text(name_of(&StartupMode::VALUES, c.window.startup_mode)),
            Field::WindowWidth => Value::Integer(i64::from(c.window.width)),
            Field::WindowHeight => Value::Integer(i64::from(c.window.height)),
            Field::Padding => Value::Float(f64::from(c.window.padding)),
            Field::BackgroundOpacity => Value::Float(f64::from(c.window.background_opacity)),
            Field::WindowProgress => Value::Bool(c.window.progress),
            Field::WindowStartup => text(name_of(&WindowStartup::VALUES, c.window.startup)),
            Field::DefaultLayout => text(c.layouts.default.as_deref().unwrap_or_default()),
            Field::OnClose => text(name_of(&OnClose::VALUES, c.window.on_close)),
            Field::RemoteControl => Value::Bool(c.window.remote_control),
            Field::ScrollbackLines => Value::Integer(c.scrollback_lines as i64),
            Field::CursorShape => text(name_of(&CursorShape::VALUES, c.cursor.shape)),
            Field::CursorBlinking => Value::Bool(c.cursor.blinking),
            Field::EffectsCursor => {
                Value::Text(effect_name(&c.effects.cursor, &EffectSource::CURSOR_VALUES))
            }
            Field::EffectsWindow => {
                Value::Text(effect_name(&c.effects.window, &EffectSource::WINDOW_VALUES))
            }
            Field::EffectsWindowScope => {
                text(name_of(&WindowScope::VALUES, c.effects.window_scope))
            }
            Field::EffectsAnimated => Value::Bool(c.effects.animated),
            Field::EffectsReducedMotion => Value::Bool(c.effects.reduced_motion),
            Field::KeyboardIme => Value::Bool(c.keyboard.ime),
            Field::KeyboardSequenceTimeout => {
                Value::Integer(i64::from(c.keyboard.sequence_timeout_ms))
            }
            Field::KeyboardKeyHintsDelay => {
                Value::Integer(i64::from(c.keyboard.key_hints_delay_ms))
            }
            Field::WordSeparators => text(&c.word_separators),
            Field::FilePaths => Value::Bool(c.links.file_paths),
            Field::TabPosition => text(name_of(&TabPosition::VALUES, c.tab_position)),
            Field::ThemeFollow => Value::Bool(c.theme.follows_appearance()),
            Field::ThemeName => text(&c.theme.name),
            Field::ThemeLight => text(c.theme.light.as_deref().unwrap_or(&c.theme.name)),
            Field::ThemeDark => text(c.theme.dark.as_deref().unwrap_or(&c.theme.name)),
            Field::UpdatesCheck => Value::Bool(c.updates.check),
            Field::UpdatesInterval => text(name_of(&UpdateInterval::VALUES, c.updates.interval)),
            Field::UpdatesWhatsNew => Value::Bool(c.updates.whats_new),
            Field::NotificationsProgram => Value::Bool(c.notifications.program),
            Field::NotificationsCommandFinished => Value::Bool(c.notifications.command_finished),
            Field::NotificationsCommandThreshold => {
                Value::Integer(i64::try_from(c.notifications.command_threshold).unwrap_or(i64::MAX))
            }
            Field::NotificationsBell => Value::Bool(c.notifications.bell),
            Field::NotificationsBurstCount => {
                Value::Integer(i64::from(c.notifications.rate_limit.burst_count))
            }
            Field::NotificationsPerSecond => {
                Value::Float(f64::from(c.notifications.rate_limit.per_second))
            }
            Field::QuickTerminalEnabled => Value::Bool(c.quick_terminal.enabled),
            Field::SnippetsProject => Value::Bool(c.snippets.project),
            Field::QuickTerminalHotkey => text(&c.quick_terminal.hotkey),
            Field::QuickTerminalEdge => {
                text(name_of(&QuickTerminalEdge::VALUES, c.quick_terminal.edge))
            }
            Field::QuickTerminalSize => Value::Integer(i64::from(c.quick_terminal.size)),
            Field::QuickTerminalScreen => text(&c.quick_terminal.screen.to_string()),
            Field::QuickTerminalAnimation => {
                Value::Integer(i64::from(c.quick_terminal.animation_ms))
            }
            Field::QuickTerminalHideOnFocusLoss => Value::Bool(c.quick_terminal.hide_on_focus_loss),
            Field::QuickTerminalAutostart => Value::Bool(c.quick_terminal.autostart),
            Field::HelpTips => Value::Bool(c.help.tips),
            Field::SshIntegration => text(c.ssh.integration.name()),
            Field::DefaultProfile => text(c.profiles.default.as_deref().unwrap_or_default()),
            Field::AiEnabled => Value::Bool(c.ai.enabled),
            Field::AiProvider => text(c.ai.provider.as_deref().unwrap_or_default()),
        }
    }

    /// Text of a choice, text or number field. A number is written in the language
    /// of the model ([`SettingsModel::set_lang`]); the file keeps the point.
    pub fn text(&self, field: Field) -> String {
        match self.value(field) {
            Value::Text(text) => text,
            Value::Integer(n) => i18n::format_number(self.lang, n as f64),
            // At the precision the configuration keeps it, in its shortest digits.
            Value::Float(n) => {
                let shown = (n as f32).to_string().parse().unwrap_or(n);
                i18n::format_number(self.lang, shown)
            }
            Value::Bool(_) | Value::List(_) | Value::Rules(_) | Value::HintPatterns(_) => {
                String::new()
            }
        }
    }

    /// The names of the providers of the assistant.
    fn ai_provider_names(&self) -> Vec<String> {
        self.config.ai.providers.keys().cloned().collect()
    }

    /// The fixed texts of the providers box: those of the form only while there is a
    /// provider to show, with the keys their types use.
    fn assistant_texts(&self) -> Vec<Msg> {
        let providers = &self.config.ai.providers;
        let mut texts = vec![AiText::ProvidersHint, AiText::NewProvider];
        if !providers.is_empty() {
            texts.extend([
                AiText::Name,
                AiText::Type,
                AiText::Model,
                AiText::Offered,
                AiText::OfferedAdd,
                AiText::Preview,
            ]);
            if providers
                .values()
                .any(|provider| !provider.models.is_empty())
            {
                texts.push(AiText::OfferedImages);
            }
            if providers.values().any(|provider| !provider.kind.is_cli()) {
                texts.extend([
                    AiText::ModelsLoad,
                    AiText::Address,
                    AiText::KeyVariable,
                    AiText::Headers,
                    AiText::Key,
                ]);
            }
            if providers.values().any(|provider| provider.kind.is_cli()) {
                texts.push(AiText::Command);
            }
        }
        texts.into_iter().map(Msg::AiSettings).collect()
    }

    /// The exceptions of `[ssh.hosts]`, by host.
    pub fn ssh_hosts(&self) -> impl Iterator<Item = (&str, SshMode)> {
        self.config
            .ssh
            .hosts
            .iter()
            .map(|(host, &mode)| (host.as_str(), mode))
    }

    /// The host an added exception would take from `typed`: a `user@host` or a host
    /// without spaces that has no entry yet.
    pub fn new_ssh_host<'a>(&self, typed: &'a str) -> Option<&'a str> {
        let host = typed.trim();
        let valid = !host.is_empty()
            && !host.contains(char::is_whitespace)
            && !self.config.ssh.hosts.contains_key(host);
        valid.then_some(host)
    }

    /// Writes `mode` as the exception of `host`, unless it already is.
    pub fn set_ssh_host(&self, host: &str, mode: SshMode) -> Vec<Change> {
        if self.config.ssh.hosts.get(host) == Some(&mode) {
            return Vec::new();
        }
        vec![Change::Set(
            owned(&["ssh", "hosts", host]),
            Value::Text(mode.name().to_owned()),
        )]
    }

    /// Removes the exception of `host`, which then follows `ssh.integration`.
    pub fn remove_ssh_host(&self, host: &str) -> Change {
        Change::Remove(owned(&["ssh", "hosts", host]))
    }

    /// The valid rules of `links.open`, in the order of the file.
    pub fn open_rules(&self) -> &[OpenRule] {
        &self.config.links.open
    }

    /// The change writing `rules` as `links.open`, `None` when they are the current
    /// ones. An empty list removes the key.
    pub fn set_open_rules(&self, rules: &[OpenRule]) -> Option<Change> {
        if self.config.links.open == rules {
            return None;
        }
        let path = owned(&["links", "open"]);
        Some(if rules.is_empty() {
            Change::Remove(path)
        } else {
            Change::Set(path, Value::Rules(rules.to_vec()))
        })
    }

    /// The valid patterns of `hints.patterns`, in the order of the file.
    pub fn hint_patterns(&self) -> &[HintPattern] {
        &self.config.hints.patterns
    }

    /// The change writing `patterns` as `hints.patterns`, `None` when they are the
    /// current ones. An empty list removes the key.
    pub fn set_hint_patterns(&self, patterns: &[HintPattern]) -> Option<Change> {
        if self.config.hints.patterns == patterns {
            return None;
        }
        let path = owned(&["hints", "patterns"]);
        Some(if patterns.is_empty() {
            Change::Remove(path)
        } else {
            Change::Set(path, Value::HintPatterns(patterns.to_vec()))
        })
    }

    /// State of a toggle field.
    pub fn on(&self, field: Field) -> bool {
        self.value(field) == Value::Bool(true)
    }

    /// Value of a slider field.
    pub fn number(&self, field: Field) -> f64 {
        match self.value(field) {
            Value::Float(n) => n,
            Value::Integer(n) => n as f64,
            Value::Bool(_)
            | Value::Text(_)
            | Value::List(_)
            | Value::Rules(_)
            | Value::HintPatterns(_) => 0.0,
        }
    }

    /// The entry of a choice field that is selected: its value, or [`FILE_CHOICE`] for
    /// an effect slot holding a user shader.
    pub fn selected(&self, field: Field) -> String {
        let effects = &self.config.effects;
        match field {
            Field::EffectsCursor if matches!(effects.cursor, EffectSource::File(_)) => {
                FILE_CHOICE.to_owned()
            }
            Field::EffectsWindow if matches!(effects.window, EffectSource::File(_)) => {
                FILE_CHOICE.to_owned()
            }
            _ => self.text(field),
        }
    }

    /// Entries of a choice field; the current value is kept when it is not one of them
    /// (a theme that no longer exists, a family not installed).
    pub fn choices(&self, field: Field) -> Vec<Choice> {
        let named = |names: &[String]| -> Vec<Choice> {
            names
                .iter()
                .map(|name| Choice {
                    value: name.clone(),
                    label: None,
                })
                .collect()
        };
        let mut choices = match field {
            Field::Language => names(&Language::VALUES),
            Field::FontFamily => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::SystemMonospace),
                }];
                choices.extend(named(&self.font_families));
                choices
            }
            Field::StartupMode => names(&StartupMode::VALUES),
            Field::WindowStartup => names(&WindowStartup::VALUES),
            Field::DefaultLayout => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::NoLayout),
                }];
                choices.extend(named(&self.layout_choices));
                choices
            }
            Field::OnClose => names(&OnClose::VALUES),
            Field::SshIntegration => names(&SshMode::VALUES),
            Field::DefaultProfile => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::NoProfile),
                }];
                choices.extend(named(&self.profile_choices));
                choices
            }
            Field::AiProvider => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::AiSettings(AiText::FirstProvider)),
                }];
                choices.push(Choice {
                    value: LAST_USED.to_owned(),
                    label: Some(Msg::AiSettings(AiText::LastUsedProvider)),
                });
                choices.extend(named(&self.ai_provider_names()));
                choices
            }
            Field::CursorShape => names(&CursorShape::VALUES),
            Field::EffectsCursor => effect_choices(&EffectSource::CURSOR_VALUES),
            Field::EffectsWindow => effect_choices(&EffectSource::WINDOW_VALUES),
            Field::EffectsWindowScope => names(&WindowScope::VALUES),
            Field::TabPosition => names(&TabPosition::VALUES),
            Field::ThemeName | Field::ThemeLight | Field::ThemeDark => named(&self.theme_choices),
            Field::UpdatesInterval => names(&UpdateInterval::VALUES),
            Field::QuickTerminalEdge => names(&QuickTerminalEdge::VALUES),
            Field::QuickTerminalScreen => {
                let mut choices = vec![
                    Choice {
                        value: QuickTerminalScreen::Active.to_string(),
                        label: Some(Msg::ActiveScreen),
                    },
                    Choice {
                        value: QuickTerminalScreen::Primary.to_string(),
                        label: Some(Msg::PrimaryScreen),
                    },
                ];
                choices.extend(named(&self.screens));
                choices
            }
            _ => return Vec::new(),
        };
        let current = self.selected(field);
        if !choices.iter().any(|choice| choice.value == current) {
            choices.push(Choice {
                value: current,
                label: None,
            });
        }
        choices
    }

    /// The changes `input` makes to the file; empty when it changes nothing.
    pub fn edit(&self, field: Field, input: Input) -> Result<Vec<Change>, InputError> {
        if field == Field::ThemeFollow {
            return Ok(self.follow_appearance(input == Input::Toggle(true)));
        }
        let Some(path) = path(field) else {
            return Ok(Vec::new());
        };
        let effect = matches!(field, Field::EffectsCursor | Field::EffectsWindow);
        let new = match (widget(field), input) {
            // Picking the user shader entry only opens its path field.
            (Widget::Choice, Input::Choice(value)) if effect && value == FILE_CHOICE => {
                return Ok(Vec::new());
            }
            (Widget::Choice, Input::Text(typed)) if effect => {
                let typed = typed.trim();
                if typed.is_empty() {
                    return Ok(Vec::new());
                }
                if EffectSource::parse(typed, &[]).is_none() {
                    return Err(InputError::NotAShaderFile);
                }
                Value::Text(typed.to_owned())
            }
            (Widget::Choice, Input::Choice(value))
            | (Widget::Text | Widget::Shortcut, Input::Text(value)) => Value::Text(value),
            (Widget::Toggle, Input::Toggle(on)) => Value::Bool(on),
            (Widget::Number(range), Input::Text(text)) => parse_number(&text, range, self.lang)?,
            (Widget::Slider { min, max, step }, Input::Number(number)) => {
                Value::Float(((number / step).round() * step).clamp(min, max))
            }
            _ => return Ok(Vec::new()),
        };
        if same(&self.value(field), &new) {
            return Ok(Vec::new());
        }
        Ok(vec![Change::Set(owned(path), new)])
    }

    /// Turning the appearance toggle on sets `light` and `dark` (to the current theme
    /// when unset); turning it off removes both, leaving `name`.
    fn follow_appearance(&self, on: bool) -> Vec<Change> {
        let theme = &self.config.theme;
        if on == theme.follows_appearance()
            && (on || (theme.light.is_none() && theme.dark.is_none()))
        {
            return Vec::new();
        }
        let light = owned(&["theme", "light"]);
        let dark = owned(&["theme", "dark"]);
        if on {
            let pick = |name: &Option<String>| {
                Value::Text(name.clone().unwrap_or_else(|| theme.name.clone()))
            };
            vec![
                Change::Set(light, pick(&theme.light)),
                Change::Set(dark, pick(&theme.dark)),
            ]
        } else {
            vec![Change::Remove(light), Change::Remove(dark)]
        }
    }

    /// Messages of the configuration errors of `field`, in the language of the model.
    pub fn field_errors(&self, field: Field) -> Vec<UiText> {
        let Some(path) = path(field).map(config::key_path) else {
            return Vec::new();
        };
        self.value_errors()
            .filter(|error| error.key.as_deref() == Some(path.as_str()))
            .map(|error| error.message(self.lang))
            .collect()
    }

    /// Messages of the configuration errors of `section` tied to no field (a section
    /// that is not a table, a keybinding).
    pub fn section_errors(&self, section: Section) -> Vec<UiText> {
        // The errors of `triggers.toml` name their file and line.
        if section == Section::Triggers {
            return self
                .value_errors()
                .filter(|error| in_triggers_file(error))
                .map(|error| error.text(self.lang))
                .collect();
        }
        self.value_errors()
            .filter(|error| {
                let key = error.key.as_deref().unwrap_or_default();
                !in_triggers_file(error)
                    && field_of_key(key).is_none()
                    && section_of_key(key) == Some(section)
            })
            .map(|error| error.message(self.lang))
            .collect()
    }

    /// The errors of the profile files, in the language of the model.
    pub fn profile_errors(&self) -> Vec<UiText> {
        self.errors
            .profiles
            .iter()
            .map(|error| error.text(self.lang))
            .collect()
    }

    /// Errors of the theme file and theme name, shown in the Theme section.
    pub fn theme_errors(&self) -> Vec<UiText> {
        self.errors
            .theme
            .iter()
            .map(|error| error.text(self.lang))
            .collect()
    }

    /// Unknown keys of the file, with their line.
    pub fn unknown_keys(&self) -> Vec<(&str, Option<usize>)> {
        self.errors
            .config
            .iter()
            .filter(|error| error.kind == ConfigErrorKind::UnknownKey)
            .map(|error| (error.key.as_deref().unwrap_or_default(), error.line))
            .collect()
    }

    /// Value errors tied to neither a field nor a section.
    pub fn other_errors(&self) -> Vec<UiText> {
        self.value_errors()
            .filter(|error| {
                let key = error.key.as_deref().unwrap_or_default();
                !in_triggers_file(error)
                    && field_of_key(key).is_none()
                    && section_of_key(key).is_none()
            })
            .map(|error| error.text(self.lang))
            .collect()
    }

    /// The action a key event runs with the shortcuts of the files.
    pub fn action(&self, key: &Key, physical: PhysicalKey, mods: ModifiersState) -> Option<Action> {
        self.keybindings.action(key, physical, mods)
    }

    /// One row per action of the keyboard shortcuts section, with its shortcuts, in the
    /// order the help's cheat sheet shows too (see [`Keybindings::rows`]).
    pub fn shortcut_rows(&self) -> Vec<(Action, Vec<KeySequence>)> {
        self.keybindings.rows()
    }

    /// The rows of the shortcuts opening the layouts and the panes of the profiles.
    pub fn launch_rows(&self) -> Vec<(Launch, Vec<KeySequence>)> {
        self.keybindings
            .launch_rows(&self.profile_choices, &self.layout_choices)
    }

    /// Every row of the shortcuts list: the actions, then the layouts and the profiles.
    pub fn binding_rows(&self) -> Vec<(Binding, Vec<KeySequence>)> {
        let actions = self.shortcut_rows().into_iter();
        let launches = self.launch_rows().into_iter();
        actions
            .map(|(action, shortcuts)| (Binding::Action(action), shortcuts))
            .chain(launches.map(|(launch, shortcuts)| (Binding::Launch(launch), shortcuts)))
            .collect()
    }

    /// The action `shortcut` triggers now.
    pub fn bound(&self, shortcut: impl Into<KeySequence>) -> Option<Binding> {
        self.keybindings.bound(&shortcut.into())
    }

    /// Binds `shortcut` to `action`; `Err` with what it conflicts with: another action
    /// or a mode it already runs (see [`Self::replace_shortcut`]), or a sequence it
    /// would start or be started by, which is refused.
    pub fn add_shortcut(
        &self,
        binding: impl Into<Binding>,
        shortcut: impl Into<KeySequence>,
    ) -> Result<Vec<Change>, ShortcutConflict> {
        let shortcut = shortcut.into();
        let binding = binding.into();
        match self.bound(shortcut.clone()) {
            Some(bound) if bound == binding => Ok(Vec::new()),
            Some(other) => Err(ShortcutConflict::Binding(other)),
            None => match self.keybindings.mode_bound(&shortcut) {
                Some(mode) => Err(ShortcutConflict::Mode(mode)),
                None => match self.keybindings.prefix_conflict(&shortcut) {
                    Some(other) => Err(ShortcutConflict::Prefix(other)),
                    None => Ok(self.replace_shortcut(binding, shortcut)),
                },
            },
        }
    }

    /// The title of the mode `id` in `lang`.
    pub fn mode_title(&self, id: ModeId, lang: Lang) -> Option<UiText> {
        self.keybindings.mode(id).map(|mode| mode.title(lang))
    }

    /// Binds `shortcut` to `action`, over any action it is bound to: the entries of the
    /// file naming it are replaced by `"<label>" = "<action>"`, or just removed when
    /// that is its default.
    pub fn replace_shortcut(
        &self,
        binding: impl Into<Binding>,
        shortcut: impl Into<KeySequence>,
    ) -> Vec<Change> {
        let shortcut = shortcut.into();
        let binding = binding.into();
        if self.bound(shortcut.clone()).as_ref() == Some(&binding) {
            return Vec::new();
        }
        let label = shortcut.label();
        let mut changes = self.remove_entries(&shortcut, &label);
        if is_default(&shortcut, &binding) {
            if self.config.keybindings.contains_key(&label) {
                changes.push(Change::Remove(keybinding(&label)));
            }
        } else {
            changes.push(Change::Set(keybinding(&label), Value::Text(binding.id())));
        }
        changes
    }

    /// Unbinds `shortcut` from `action`: its entries in the file are removed, and a
    /// default shortcut of `action` is set to `"none"`.
    pub fn remove_shortcut(
        &self,
        binding: impl Into<Binding>,
        shortcut: impl Into<KeySequence>,
    ) -> Vec<Change> {
        let shortcut = shortcut.into();
        let binding = binding.into();
        if self.bound(shortcut.clone()).as_ref() != Some(&binding) {
            return Vec::new();
        }
        let label = shortcut.label();
        let mut changes = self.remove_entries(&shortcut, &label);
        if is_default(&shortcut, &binding) {
            changes.push(Change::Set(
                keybinding(&label),
                Value::Text(NONE_ACTION.to_owned()),
            ));
        } else if self.config.keybindings.contains_key(&label) {
            changes.push(Change::Remove(keybinding(&label)));
        }
        changes
    }

    /// Removals of the `[keybindings]` entries naming `shortcut` but written another
    /// way than `label` (`ctrl+shift+c`), so a single entry is left to set.
    fn remove_entries(&self, shortcut: &KeySequence, label: &str) -> Vec<Change> {
        self.config
            .keybindings
            .keys()
            .filter(|keys| {
                keys.as_str() != label && KeySequence::parse(keys).as_ref() == Ok(shortcut)
            })
            .map(|keys| Change::Remove(keybinding(keys)))
            .collect()
    }

    fn value_errors(&self) -> impl Iterator<Item = &ConfigError> {
        self.errors.config.iter().filter(|error| {
            matches!(
                error.kind,
                ConfigErrorKind::InvalidValue | ConfigErrorKind::Write
            )
        })
    }
}

/// What keeps a captured sequence from being bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutConflict {
    /// Another action or launch runs it.
    Binding(Binding),
    /// It enters a mode.
    Mode(ModeId),
    /// This sequence starts it, or starts with it: it cannot be replaced.
    Prefix(KeySequence),
}

/// Whether `shortcut` runs `binding` by default.
fn is_default(shortcut: &KeySequence, binding: &Binding) -> bool {
    let &[shortcut] = shortcut.keys() else {
        return false;
    };
    keybindings::default_action(shortcut)
        .map(Binding::Action)
        .as_ref()
        == Some(binding)
}

/// Whether `error` was found in `keybindings.toml`.
fn in_keybindings_file(error: &ConfigError) -> bool {
    error
        .file
        .file_name()
        .is_some_and(|name| name == config::KEYBINDINGS_FILE)
}

/// Whether `error` was found in `triggers.toml`.
fn in_triggers_file(error: &ConfigError) -> bool {
    error
        .file
        .file_name()
        .is_some_and(|name| name == config::TRIGGERS_FILE)
}

/// Raw path of a `[keybindings]` entry.
fn keybinding(keys: &str) -> Vec<String> {
    vec!["keybindings".to_owned(), keys.to_owned()]
}

fn field_of_key(key: &str) -> Option<Field> {
    Field::ALL
        .into_iter()
        .find(|&field| path(field).is_some_and(|path| config::key_path(path) == key))
}

/// Section of a key path, by its first segment.
fn section_of_key(key: &str) -> Option<Section> {
    let first = key.split('.').next()?;
    SECTION_KEYS
        .iter()
        .find(|(name, _)| *name == first)
        .map(|&(_, section)| section)
}

#[cfg(test)]
mod tests {
    use crate::input::keybindings::Shortcut;
    use std::path::{Path, PathBuf};
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::config::{ConfigError, ConfigErrorKind};
    use crate::i18n::{ConfigMsg, ValueError};

    fn file() -> PathBuf {
        PathBuf::from("/home/user/.config/graphene/config.toml")
    }

    /// `text` read as `config.toml` and `keybindings.toml` at once: both files share the
    /// same TOML here, each reading only its own part.
    fn parse_both(text: &str, previous: &Config) -> (Config, Vec<ConfigError>) {
        let (mut config, mut errors) = Config::parse(text, previous, &file());
        errors.retain(|error| error.kind != ConfigErrorKind::Moved);
        let (keybindings, keybinding_errors, _) =
            Config::parse_keybindings(text, previous, &file());
        config.keybindings = keybindings.keybindings;
        errors.extend(
            keybinding_errors
                .into_iter()
                .filter(|error| error.kind != ConfigErrorKind::UnknownKey),
        );
        errors.sort_by_key(|error| error.line);
        (config, errors)
    }

    /// The model of `text` parsed over the defaults.
    fn model(text: &str) -> SettingsModel {
        let (config, errors) = parse_both(text, &Config::default());
        SettingsModel::new(
            &config,
            &LoadErrors {
                config: errors,
                theme: Vec::new(),
                ..Default::default()
            },
            None,
            Appearance::Dark,
        )
    }

    fn set(path: &[&str], value: Value) -> Vec<Change> {
        vec![Change::Set(owned(path), value)]
    }

    fn text(value: &str) -> Value {
        Value::Text(value.to_owned())
    }

    #[test]
    fn the_default_layout_can_be_chosen_ahead_of_the_layout_startup() {
        assert!(model("").field_enabled(Field::DefaultLayout));
        let m = model("[window]\nstartup = \"layout\"\n");
        assert!(m.field_enabled(Field::DefaultLayout));
        assert_eq!(m.choices(Field::DefaultLayout)[0].value, "");
        assert_eq!(
            m.edit(Field::DefaultLayout, Input::Choice("dev".to_owned())),
            Ok(set(&["layouts", "default"], Value::Text("dev".into())))
        );
    }

    #[test]
    fn the_groups_of_a_section_are_its_fields_in_order() {
        for section in Section::ALL {
            let grouped: Vec<Field> = section_groups(section)
                .iter()
                .flat_map(|(_, fields)| fields.iter().copied())
                .collect();
            assert_eq!(grouped, section_fields(section), "{section:?}");
        }
    }

    #[test]
    fn every_field_is_in_one_section_and_some_effects_also_with_what_they_change() {
        for field in Field::ALL {
            let sections: Vec<_> = Section::ALL
                .into_iter()
                .filter(|&section| section_fields(section).contains(&field))
                .collect();
            match field {
                Field::EffectsCursor => {
                    assert_eq!(sections, [Section::Cursor, Section::Effects]);
                }
                Field::EffectsWindow | Field::EffectsWindowScope => {
                    assert_eq!(sections, [Section::Effects, Section::Window]);
                }
                _ => assert_eq!(sections.len(), 1, "{field:?}"),
            }
        }
    }

    #[test]
    fn every_key_of_a_field_is_read_by_the_configuration() {
        // A key the parser does not know would be reported as unknown.
        for field in Field::ALL {
            let Some(path) = path(field) else { continue };
            let m = model(&format!("{} = 1", config::key_path(path)));
            assert!(m.unknown_keys().is_empty(), "{field:?}");
        }
    }

    #[test]
    fn every_key_of_a_field_is_documented_in_the_default_file() {
        let mut section = String::new();
        let mut documented = Vec::new();
        for line in config::DEFAULT_CONFIG.lines() {
            let line = line.trim_start_matches('#').trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.to_owned();
            } else if let Some((key, _)) = line.split_once(" = ") {
                documented.push(if section.is_empty() {
                    key.to_owned()
                } else {
                    format!("{section}.{key}")
                });
            }
        }
        for field in Field::ALL {
            let Some(path) = path(field) else { continue };
            let key = config::key_path(path);
            assert!(
                documented.contains(&key),
                "{key} is missing from config.default.toml"
            );
        }
    }

    #[test]
    fn fields_show_the_configured_values() {
        let m = model(
            r#"
language = "fr"
[font]
family = "Fira Code"
size = 16.5
[window]
startup_mode = "maximized"
width = 1200
height = 700
padding = 4.0
background_opacity = 0.9
progress = false
on_close = "keep"
remote_control = false
[scrollback]
lines = 500
[cursor]
shape = "beam"
blinking = true
[keyboard]
ime = false
[selection]
word_separators = " ,"
[tabs]
position = "left"
[theme]
name = "gruvbox-dark"
[updates]
check = false
interval = "1w"
whats_new = false
[notifications]
program = false
command_finished = false
command_threshold = 25
bell = true
[notifications.rate_limit]
burst_count = 1500
per_second = 0.2
"#,
        );
        let texts = [
            (Field::Language, "fr"),
            (Field::FontFamily, "Fira Code"),
            (Field::FontSize, "16.5"),
            (Field::StartupMode, "maximized"),
            (Field::OnClose, "keep"),
            (Field::WindowWidth, "1,200"),
            (Field::WindowHeight, "700"),
            (Field::Padding, "4"),
            (Field::ScrollbackLines, "500"),
            (Field::CursorShape, "beam"),
            (Field::WordSeparators, " ,"),
            (Field::TabPosition, "left"),
            (Field::ThemeName, "gruvbox-dark"),
            (Field::UpdatesInterval, "1w"),
            (Field::NotificationsCommandThreshold, "25"),
            (Field::NotificationsBurstCount, "1,500"),
            (Field::NotificationsPerSecond, "0.2"),
        ];
        for (field, expected) in texts {
            assert_eq!(m.text(field), expected, "{field:?}");
        }
        assert!((m.number(Field::BackgroundOpacity) - 0.9).abs() < 1e-6);
        assert!(m.on(Field::CursorBlinking));
        assert!(!m.on(Field::KeyboardIme));
        assert!(!m.on(Field::UpdatesCheck));
        assert!(!m.on(Field::UpdatesWhatsNew));
        assert!(!m.on(Field::WindowProgress));
        assert!(!m.on(Field::RemoteControl));
        assert!(!m.on(Field::ThemeFollow));
        assert!(!m.on(Field::NotificationsProgram));
        assert!(!m.on(Field::NotificationsCommandFinished));
        assert!(m.on(Field::NotificationsBell));
        assert!(m.locked().is_none());
    }

    #[test]
    fn defaults_show_the_built_in_values() {
        let m = model("");
        assert_eq!(m.text(Field::FontFamily), "");
        assert_eq!(m.text(Field::FontSize), "14");
        assert_eq!(m.text(Field::Language), "auto");
        assert_eq!(m.text(Field::UpdatesInterval), "auto");
        assert!(m.on(Field::UpdatesCheck));
        assert!(m.on(Field::UpdatesWhatsNew));
        assert!(m.on(Field::WindowProgress));
        assert!(m.on(Field::RemoteControl));
        assert_eq!(m.text(Field::WindowStartup), "fresh");
        assert_eq!(m.text(Field::OnClose), "ask");
        assert!(m.on(Field::KeyboardIme));
        assert!(m.on(Field::NotificationsProgram));
        assert!(m.on(Field::NotificationsCommandFinished));
        assert_eq!(m.text(Field::NotificationsCommandThreshold), "10");
        assert!(!m.on(Field::NotificationsBell));
        assert_eq!(m.text(Field::NotificationsBurstCount), "5");
        assert_eq!(m.text(Field::NotificationsPerSecond), "1");
    }

    #[test]
    fn keyboard_section_has_the_ime_toggle() {
        assert_eq!(
            section_fields(Section::Keyboard),
            &[
                Field::KeyboardIme,
                Field::KeyboardSequenceTimeout,
                Field::KeyboardKeyHintsDelay
            ]
        );
        assert_eq!(widget(Field::KeyboardIme), Widget::Toggle);
        assert_eq!(path(Field::KeyboardIme), Some(&["keyboard", "ime"][..]));
    }

    #[test]
    fn window_section_has_the_remote_control_toggle_in_a_group_of_its_own() {
        assert_eq!(
            section_groups(Section::Window).last(),
            Some(&(
                Some(SettingsGroup::RemoteControl),
                &[Field::RemoteControl][..]
            ))
        );
        assert_eq!(widget(Field::RemoteControl), Widget::Toggle);
        let m = model("");
        assert_eq!(
            m.edit(Field::RemoteControl, Input::Toggle(false)),
            Ok(set(&["window", "remote_control"], Value::Bool(false)))
        );
    }

    #[test]
    fn help_section_has_the_tips_toggle() {
        assert_eq!(section_fields(Section::Help), &[Field::HelpTips]);
        assert_eq!(widget(Field::HelpTips), Widget::Toggle);
        assert_eq!(path(Field::HelpTips), Some(&["help", "tips"][..]));
        assert!(model("").on(Field::HelpTips));
        let m = model("[help]\ntips = false\n");
        assert!(!m.on(Field::HelpTips));
        assert_eq!(
            m.edit(Field::HelpTips, Input::Toggle(true)),
            Ok(set(&["help", "tips"], Value::Bool(true)))
        );
    }

    #[test]
    fn font_section_has_the_ligature_toggle_and_the_features_field() {
        assert_eq!(
            section_fields(Section::Font),
            &[
                Field::FontFamily,
                Field::FontSize,
                Field::FontLigatures,
                Field::FontFeatures,
            ]
        );
        assert_eq!(path(Field::FontLigatures), Some(&["font", "ligatures"][..]));
        assert_eq!(path(Field::FontFeatures), Some(&["font", "features"][..]));
        assert_eq!(widget(Field::FontLigatures), Widget::Toggle);
        assert_eq!(widget(Field::FontFeatures), Widget::Text);
    }

    #[test]
    fn font_ligatures_and_features_show_the_configured_values() {
        let defaults = model("");
        assert!(defaults.on(Field::FontLigatures));
        assert_eq!(defaults.text(Field::FontFeatures), "");

        // The features are shown in their canonical form.
        let m = model("[font]\nligatures = false\nfeatures = \"+ss01, calt=0 cv05=2\"");
        assert!(!m.on(Field::FontLigatures));
        assert_eq!(m.text(Field::FontFeatures), "ss01 -calt cv05=2");
    }

    #[test]
    fn font_ligatures_and_features_write_their_key() {
        let m = model("");
        assert_eq!(
            m.edit(Field::FontLigatures, Input::Toggle(false)),
            Ok(set(&["font", "ligatures"], Value::Bool(false)))
        );
        assert_eq!(
            m.edit(Field::FontLigatures, Input::Toggle(true)),
            Ok(Vec::new())
        );
        assert_eq!(
            m.edit(Field::FontFeatures, Input::Text("ss01 -calt".into())),
            Ok(set(&["font", "features"], text("ss01 -calt")))
        );
        assert_eq!(
            m.edit(Field::FontFeatures, Input::Text(String::new())),
            Ok(Vec::new())
        );
    }

    #[test]
    fn an_invalid_feature_is_an_error_of_the_features_field() {
        let m = model("[font]\nfeatures = \"ss01 toolong\"");
        let errors = m.field_errors(Field::FontFeatures);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("toolong"), "{errors:?}");
        assert!(m.field_errors(Field::FontLigatures).is_empty());
        assert!(m.section_errors(Section::Font).is_empty());
        assert!(m.other_errors().is_empty());
    }

    #[test]
    fn notification_fields_write_their_key() {
        let m = model("");
        assert_eq!(
            m.edit(Field::NotificationsProgram, Input::Toggle(false)),
            Ok(set(&["notifications", "program"], Value::Bool(false)))
        );
        assert_eq!(
            m.edit(Field::NotificationsCommandFinished, Input::Toggle(false)),
            Ok(set(
                &["notifications", "command_finished"],
                Value::Bool(false)
            ))
        );
        assert_eq!(
            m.edit(Field::NotificationsBell, Input::Toggle(true)),
            Ok(set(&["notifications", "bell"], Value::Bool(true)))
        );
        assert_eq!(
            m.edit(
                Field::NotificationsCommandThreshold,
                Input::Text("30".into())
            ),
            Ok(set(
                &["notifications", "command_threshold"],
                Value::Integer(30)
            ))
        );
        assert_eq!(
            m.edit(
                Field::NotificationsCommandThreshold,
                Input::Text("10".into())
            ),
            Ok(Vec::new())
        );
        assert_eq!(
            m.edit(
                Field::NotificationsCommandThreshold,
                Input::Text("0".into())
            ),
            Err(InputError::AtLeast(1.0))
        );
        assert_eq!(
            m.edit(
                Field::NotificationsCommandThreshold,
                Input::Text("2.5".into())
            ),
            Err(InputError::NotAWholeNumber)
        );
        assert_eq!(
            section_fields(Section::Notifications),
            &[
                Field::NotificationsProgram,
                Field::NotificationsCommandFinished,
                Field::NotificationsCommandThreshold,
                Field::NotificationsBell,
                Field::NotificationsBurstCount,
                Field::NotificationsPerSecond,
            ]
        );
    }

    #[test]
    fn notification_rate_limit_fields_write_their_nested_key() {
        let burst = |value| {
            set(
                &["notifications", "rate_limit", "burst_count"],
                Value::Integer(value),
            )
        };
        let rate = |value| {
            set(
                &["notifications", "rate_limit", "per_second"],
                Value::Float(value),
            )
        };
        let max = u32::MAX;
        let mut m = model("");
        let cases = [
            (Field::NotificationsBurstCount, "3", Ok(burst(3))),
            (Field::NotificationsBurstCount, "1", Ok(burst(1))),
            (Field::NotificationsBurstCount, "5", Ok(Vec::new())),
            (
                Field::NotificationsBurstCount,
                "0",
                Err(InputError::AtLeast(1.0)),
            ),
            (
                Field::NotificationsBurstCount,
                "2.5",
                Err(InputError::NotAWholeNumber),
            ),
            (
                Field::NotificationsBurstCount,
                "4294967295",
                Ok(burst(i64::from(max))),
            ),
            (
                Field::NotificationsBurstCount,
                "4294967296",
                Err(InputError::AtMost(f64::from(max))),
            ),
            (Field::NotificationsPerSecond, "0.2", Ok(rate(0.2))),
            (Field::NotificationsPerSecond, "0", Ok(rate(0.0))),
            (Field::NotificationsPerSecond, "1", Ok(Vec::new())),
            (
                Field::NotificationsPerSecond,
                "-1",
                Err(InputError::AtLeast(0.0)),
            ),
            (
                Field::NotificationsPerSecond,
                "inf",
                Err(InputError::NotANumber),
            ),
        ];
        for (field, typed, expected) in cases {
            assert_eq!(
                m.edit(field, Input::Text(typed.into())),
                expected,
                "{field:?} {typed}"
            );
        }
        m.set_lang(Lang::Fr);
        assert_eq!(
            m.edit(Field::NotificationsPerSecond, Input::Text("0,2".into())),
            Ok(rate(0.2))
        );
    }

    #[test]
    fn notification_rate_limit_edits_are_read_back_from_the_file() {
        for before in ["", "[notifications]\nbell = true\n"] {
            let m = model(before);
            let mut changes = m
                .edit(Field::NotificationsBurstCount, Input::Text("3".into()))
                .unwrap();
            changes.extend(
                m.edit(Field::NotificationsPerSecond, Input::Text("0.2".into()))
                    .unwrap(),
            );
            let (text, m) = apply(before, &changes);
            assert_eq!(m.text(Field::NotificationsBurstCount), "3", "{text}");
            assert_eq!(m.text(Field::NotificationsPerSecond), "0.2", "{text}");
            assert_eq!(m.on(Field::NotificationsBell), !before.is_empty());
            assert!(m.unknown_keys().is_empty(), "{text}");
        }
    }

    #[test]
    fn notification_rate_limit_errors_go_under_their_field() {
        let m = model("[notifications.rate_limit]\nburst_count = 0\nper_second = -1\n");
        assert_eq!(m.field_errors(Field::NotificationsBurstCount).len(), 1);
        assert_eq!(m.field_errors(Field::NotificationsPerSecond).len(), 1);
        assert!(m.section_errors(Section::Notifications).is_empty());

        let m = model("[notifications]\nrate_limit = 3\n");
        assert_eq!(m.section_errors(Section::Notifications).len(), 1);
    }

    #[test]
    fn quick_terminal_switch_shows_and_writes_its_key() {
        let m = model("");
        assert_eq!(
            section_fields(Section::QuickTerminal)[0],
            Field::QuickTerminalEnabled
        );
        assert_eq!(widget(Field::QuickTerminalEnabled), Widget::Toggle);
        assert!(!m.on(Field::QuickTerminalEnabled));
        assert_eq!(
            m.edit(Field::QuickTerminalEnabled, Input::Toggle(true)),
            Ok(set(&["quick_terminal", "enabled"], Value::Bool(true)))
        );
        assert!(model("[quick_terminal]\nenabled = true\n").on(Field::QuickTerminalEnabled));
    }

    #[test]
    fn a_disabled_quick_terminal_disables_its_other_fields() {
        let m = model("");
        assert!(m.field_enabled(Field::QuickTerminalEnabled));
        for &field in &section_fields(Section::QuickTerminal)[1..] {
            assert!(!m.field_enabled(field), "{field:?}");
        }
        assert!(m.field_enabled(Field::NotificationsBell));
        assert!(m.quick_terminal_disabled(Section::QuickTerminal));
        assert!(!m.quick_terminal_disabled(Section::Notifications));
    }

    #[test]
    fn an_enabled_quick_terminal_enables_all_its_fields() {
        let m = model("[quick_terminal]\nenabled = true\n");
        for &field in section_fields(Section::QuickTerminal) {
            assert!(m.field_enabled(field), "{field:?}");
        }
        assert!(!m.quick_terminal_disabled(Section::QuickTerminal));
    }

    #[test]
    fn turning_the_quick_terminal_on_enables_its_fields_once_written() {
        let mut m = model("");
        assert!(!m.field_enabled(Field::QuickTerminalHotkey));
        let mut config = Config::default();
        config.quick_terminal.enabled = true;
        m.written(config, Vec::new());
        assert!(m.field_enabled(Field::QuickTerminalHotkey));
    }

    #[test]
    fn the_disabled_notice_gives_way_to_wayland_and_locked_files() {
        let mut m = model("");
        m.set_wayland(true);
        assert!(!m.quick_terminal_disabled(Section::QuickTerminal));
        let m = model("[quick_terminal\n");
        assert!(!m.quick_terminal_disabled(Section::QuickTerminal));
    }

    #[test]
    fn quick_terminal_fields_show_and_write_their_key() {
        let m = model(
            "[quick_terminal]\nhotkey = \"Ctrl+F12\"\nedge = \"left\"\nsize = 60\nscreen = \"HDMI-1\"\nanimation_ms = 0\nhide_on_focus_loss = false\nautostart = true\n",
        );
        assert_eq!(m.text(Field::QuickTerminalHotkey), "Ctrl+F12");
        assert_eq!(m.text(Field::QuickTerminalEdge), "left");
        assert_eq!(m.text(Field::QuickTerminalSize), "60");
        assert_eq!(m.text(Field::QuickTerminalScreen), "HDMI-1");
        assert_eq!(m.text(Field::QuickTerminalAnimation), "0");
        assert!(!m.on(Field::QuickTerminalHideOnFocusLoss));
        assert!(m.on(Field::QuickTerminalAutostart));
        let values: Vec<_> = m
            .choices(Field::QuickTerminalEdge)
            .into_iter()
            .map(|choice| choice.value)
            .collect();
        assert_eq!(values, ["top", "bottom", "left", "right"]);

        let m = model("");
        assert_eq!(m.text(Field::QuickTerminalScreen), "active");
        assert_eq!(
            m.edit(Field::QuickTerminalHotkey, Input::Text("Ctrl+`".into())),
            Ok(set(&["quick_terminal", "hotkey"], text("Ctrl+`")))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalEdge, Input::Choice("bottom".into())),
            Ok(set(&["quick_terminal", "edge"], text("bottom")))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalScreen, Input::Choice("primary".into())),
            Ok(set(&["quick_terminal", "screen"], text("primary")))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalHideOnFocusLoss, Input::Toggle(false)),
            Ok(set(
                &["quick_terminal", "hide_on_focus_loss"],
                Value::Bool(false)
            ))
        );
        assert!(!m.on(Field::QuickTerminalAutostart));
        assert_eq!(
            m.edit(Field::QuickTerminalAutostart, Input::Toggle(true)),
            Ok(set(&["quick_terminal", "autostart"], Value::Bool(true)))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalSize, Input::Text("100".into())),
            Ok(set(&["quick_terminal", "size"], Value::Integer(100)))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalSize, Input::Text("9".into())),
            Err(InputError::AtLeast(10.0))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalSize, Input::Text("101".into())),
            Err(InputError::AtMost(100.0))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalAnimation, Input::Text("0".into())),
            Ok(set(&["quick_terminal", "animation_ms"], Value::Integer(0)))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalAnimation, Input::Text("1001".into())),
            Err(InputError::AtMost(1000.0))
        );
    }

    #[test]
    fn sequence_delays_are_bounded_numbers() {
        let m = model("");
        assert_eq!(m.text(Field::KeyboardSequenceTimeout), "5,000");
        assert_eq!(m.text(Field::KeyboardKeyHintsDelay), "500");
        assert_eq!(
            m.edit(Field::KeyboardSequenceTimeout, Input::Text("0".into())),
            Ok(set(&["keyboard", "sequence_timeout_ms"], Value::Integer(0)))
        );
        assert_eq!(
            m.edit(Field::KeyboardSequenceTimeout, Input::Text("60001".into())),
            Err(InputError::AtMost(60000.0))
        );
        assert_eq!(
            m.edit(Field::KeyboardKeyHintsDelay, Input::Text("10001".into())),
            Err(InputError::AtMost(10000.0))
        );
    }

    #[test]
    fn quick_terminal_hotkey_is_a_shortcut_field_that_can_be_cleared() {
        assert_eq!(widget(Field::QuickTerminalHotkey), Widget::Shortcut);
        let m = model("[quick_terminal]\nhotkey = \"Ctrl+F12\"\n");
        assert_eq!(
            m.edit(Field::QuickTerminalHotkey, Input::Text(String::new())),
            Ok(set(&["quick_terminal", "hotkey"], text("")))
        );
        assert_eq!(
            m.edit(Field::QuickTerminalHotkey, Input::Text("Ctrl+F12".into())),
            Ok(Vec::new())
        );
    }

    #[test]
    fn invalid_quick_terminal_hotkey_is_shown_under_its_field() {
        let m = model("[quick_terminal]\nhotkey = \"Hyper+X\"\n");
        assert_eq!(m.field_errors(Field::QuickTerminalHotkey).len(), 1);
        assert!(m.section_errors(Section::QuickTerminal).is_empty());
    }

    #[test]
    fn quick_terminal_section_is_unavailable_only_under_wayland() {
        let mut m = model("");
        for section in Section::ALL {
            assert_eq!(m.unavailable(section), None, "{section:?}");
        }
        m.set_wayland(true);
        assert_eq!(
            m.unavailable(Section::QuickTerminal),
            Some(Msg::QuickTerminalUnavailableOnWayland)
        );
        for section in Section::ALL
            .into_iter()
            .filter(|&s| s != Section::QuickTerminal)
        {
            assert_eq!(m.unavailable(section), None, "{section:?}");
        }
        assert!(m.locked().is_none());
        assert_eq!(
            section_fields(Section::QuickTerminal).last(),
            Some(&Field::QuickTerminalAutostart)
        );
    }

    #[test]
    fn choice_toggle_and_text_edits_write_their_key() {
        let m = model("");
        assert_eq!(
            m.edit(Field::CursorShape, Input::Choice("beam".into())),
            Ok(set(&["cursor", "shape"], text("beam")))
        );
        assert_eq!(
            m.edit(Field::Language, Input::Choice("fr".into())),
            Ok(set(&["language"], text("fr")))
        );
        assert_eq!(
            m.edit(Field::FontFamily, Input::Choice("Fira Code".into())),
            Ok(set(&["font", "family"], text("Fira Code")))
        );
        assert_eq!(
            m.edit(Field::CursorBlinking, Input::Toggle(true)),
            Ok(set(&["cursor", "blinking"], Value::Bool(true)))
        );
        assert_eq!(
            m.edit(Field::KeyboardIme, Input::Toggle(false)),
            Ok(set(&["keyboard", "ime"], Value::Bool(false)))
        );
        assert_eq!(
            m.edit(Field::UpdatesCheck, Input::Toggle(false)),
            Ok(set(&["updates", "check"], Value::Bool(false)))
        );
        assert_eq!(
            m.edit(Field::UpdatesWhatsNew, Input::Toggle(false)),
            Ok(set(&["updates", "whats_new"], Value::Bool(false)))
        );
        assert_eq!(
            m.edit(Field::WindowProgress, Input::Toggle(false)),
            Ok(set(&["window", "progress"], Value::Bool(false)))
        );
        assert_eq!(
            m.edit(Field::WindowStartup, Input::Choice("session".into())),
            Ok(set(&["window", "startup"], text("session")))
        );
        assert_eq!(
            m.edit(Field::WordSeparators, Input::Text(" ;".into())),
            Ok(set(&["selection", "word_separators"], text(" ;")))
        );
        assert_eq!(
            m.edit(Field::ThemeName, Input::Choice("gruvbox-dark".into())),
            Ok(set(&["theme", "name"], text("gruvbox-dark")))
        );
        assert_eq!(
            m.edit(Field::UpdatesInterval, Input::Choice("6h".into())),
            Ok(set(&["updates", "interval"], text("6h")))
        );
    }

    #[test]
    fn number_edits_write_their_key() {
        let m = model("");
        assert_eq!(
            m.edit(Field::FontSize, Input::Text(" 16 ".into())),
            Ok(set(&["font", "size"], Value::Float(16.0)))
        );
        assert_eq!(
            m.edit(Field::WindowWidth, Input::Text("1280".into())),
            Ok(set(&["window", "width"], Value::Integer(1280)))
        );
        assert_eq!(
            m.edit(Field::Padding, Input::Text("0".into())),
            Ok(set(&["window", "padding"], Value::Float(0.0)))
        );
        assert_eq!(
            m.edit(Field::ScrollbackLines, Input::Text("100000".into())),
            Ok(set(&["scrollback", "lines"], Value::Integer(100_000)))
        );
    }

    #[test]
    fn slider_edits_are_rounded_to_their_step() {
        let m = model("");
        assert_eq!(
            m.edit(Field::BackgroundOpacity, Input::Number(0.854_321)),
            Ok(set(&["window", "background_opacity"], Value::Float(0.85)))
        );
        assert_eq!(
            m.edit(Field::BackgroundOpacity, Input::Number(1.2)),
            Ok(Vec::new()),
            "clamped to 1.0, the current value"
        );
    }

    #[test]
    fn unchanged_values_write_nothing() {
        let m = model("[font]\nsize = 16.0");
        assert_eq!(
            m.edit(Field::FontSize, Input::Text("16".into())),
            Ok(vec![])
        );
        assert_eq!(
            m.edit(Field::CursorShape, Input::Choice("block".into())),
            Ok(vec![])
        );
        assert_eq!(
            m.edit(Field::CursorBlinking, Input::Toggle(false)),
            Ok(vec![])
        );
        assert_eq!(
            m.edit(Field::BackgroundOpacity, Input::Number(1.0)),
            Ok(vec![])
        );
    }

    #[test]
    fn numbers_out_of_range_are_rejected() {
        let m = model("");
        let cases = [
            (Field::FontSize, "5.5", InputError::AtLeast(6.0)),
            (Field::FontSize, "73", InputError::AtMost(72.0)),
            (Field::FontSize, "big", InputError::NotANumber),
            (Field::FontSize, "NaN", InputError::NotANumber),
            (Field::FontSize, "", InputError::NotANumber),
            (Field::WindowWidth, "0", InputError::AtLeast(1.0)),
            (Field::WindowHeight, "600.5", InputError::NotAWholeNumber),
            (
                Field::WindowWidth,
                "5000000000",
                InputError::AtMost(f64::from(u32::MAX)),
            ),
            (Field::Padding, "-1", InputError::AtLeast(0.0)),
            (
                Field::ScrollbackLines,
                "100001",
                InputError::AtMost(100000.0),
            ),
        ];
        for (field, input, error) in cases {
            assert_eq!(
                m.edit(field, Input::Text(input.into())),
                Err(error),
                "{field:?} {input}"
            );
        }
    }

    #[test]
    fn number_fields_are_written_and_typed_in_the_language_of_the_model() {
        let mut m = model("[font]\nsize = 16.5\n[window]\nwidth = 1280");
        m.set_lang(Lang::Fr);
        assert_eq!(m.text(Field::FontSize), "16,5");
        assert_eq!(m.text(Field::WindowWidth), "1\u{202f}280");
        // The decimal separator of the language or a point; the file keeps the point.
        for typed in ["13,5", "13.5"] {
            assert_eq!(
                m.edit(Field::FontSize, Input::Text(typed.into())),
                Ok(set(&["font", "size"], Value::Float(13.5))),
                "{typed}"
            );
        }
        // The shown value reads back unchanged.
        assert_eq!(
            m.edit(Field::WindowWidth, Input::Text(m.text(Field::WindowWidth))),
            Ok(vec![])
        );
        assert_eq!(
            m.edit(Field::WindowWidth, Input::Text("1 920".into())),
            Ok(set(&["window", "width"], Value::Integer(1920)))
        );
    }

    #[test]
    fn errors_go_under_their_field() {
        let m = model(
            "[font]\nsize = 100.0\n[window]\nwidth = 0\n[keybindings]\n\"Ctrl+X\" = \"nope\"",
        );
        assert_eq!(m.field_errors(Field::FontSize).len(), 1);
        assert!(m.field_errors(Field::FontSize)[0].contains("font.size"));
        assert_eq!(m.field_errors(Field::WindowWidth).len(), 1);
        assert!(m.field_errors(Field::WindowHeight).is_empty());
        // A keybinding has no field: its error is shown in its section.
        assert_eq!(m.section_errors(Section::Keyboard).len(), 1);
        assert!(m.section_errors(Section::Font).is_empty());
        assert!(m.other_errors().is_empty());
        assert!(m.unknown_keys().is_empty());
    }

    #[test]
    fn both_keyboard_tables_belong_to_the_keyboard_section() {
        assert_eq!(section_of_key("keyboard.ime"), Some(Section::Keyboard));
        assert_eq!(
            section_of_key("keybindings.Ctrl+X"),
            Some(Section::Keyboard)
        );
    }

    #[test]
    fn a_section_that_is_not_a_table_is_a_section_error() {
        let m = model("font = 3");
        assert_eq!(m.section_errors(Section::Font), ["`font` must be a table"]);
        assert!(m.field_errors(Field::FontSize).is_empty());
    }

    #[test]
    fn unknown_keys_are_listed_with_their_line() {
        let m = model("\nfoo = 1\n[font]\nweight = 3");
        assert_eq!(
            m.unknown_keys(),
            [("foo", Some(2)), ("font.weight", Some(4))]
        );
        assert!(m.field_errors(Field::FontFamily).is_empty());
        assert!(m.section_errors(Section::Font).is_empty());
    }

    #[test]
    fn theme_errors_are_kept_apart() {
        let theme_error = ConfigError {
            file: PathBuf::from("/c/themes/mine.toml"),
            line: Some(3),
            key: Some("colors.foreground".into()),
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::InvalidValue {
                path: "colors.foreground".into(),
                reason: ValueError::NotAColor("red".into()),
            }),
        };
        let m = SettingsModel::new(
            &Config::default(),
            &LoadErrors {
                config: Vec::new(),
                theme: vec![theme_error],
                ..Default::default()
            },
            None,
            Appearance::Dark,
        );
        assert_eq!(
            m.theme_errors(),
            [
                "mine.toml:3: invalid value for `colors.foreground`: `red` is not a \"#rrggbb\" color"
            ]
        );
        assert!(m.other_errors().is_empty());
        assert!(m.section_errors(Section::Theme).is_empty());
    }

    #[test]
    fn a_syntax_error_locks_until_a_valid_reload() {
        let mut m = model("[font]\nsize = 16.0");
        let previous = m.config().clone();
        let (config, errors) = Config::parse("[font\n", &previous, &file());
        m.refresh(
            &config,
            &LoadErrors {
                config: errors,
                theme: Vec::new(),
                ..Default::default()
            },
            Appearance::Dark,
        );
        let locked = m.locked().expect("locked by the syntax error");
        assert_eq!(locked.kind, ConfigErrorKind::Syntax);
        assert_eq!(locked.line, Some(1));
        // The previous values stay shown.
        assert_eq!(m.text(Field::FontSize), "16");

        let (config, errors) = Config::parse("[font]\nsize = 18.0", &previous, &file());
        m.refresh(
            &config,
            &LoadErrors {
                config: errors,
                theme: Vec::new(),
                ..Default::default()
            },
            Appearance::Dark,
        );
        assert!(m.locked().is_none());
        assert_eq!(m.text(Field::FontSize), "18");
    }

    #[test]
    fn a_read_error_locks() {
        let m = SettingsModel::new(
            &Config::default(),
            &LoadErrors {
                config: vec![ConfigError::read(
                    file(),
                    ConfigMsg::CannotRead("denied".into()),
                )],
                theme: Vec::new(),
                ..Default::default()
            },
            None,
            Appearance::Dark,
        );
        assert!(m.locked().is_some());
        assert!(m.shortcuts_locked().is_none());
    }

    #[test]
    fn each_file_locks_only_its_own_settings() {
        let keybindings_error = ConfigError::read(
            PathBuf::from("/home/user/.config/graphene/keybindings.toml"),
            ConfigMsg::CannotRead("denied".into()),
        );
        let m = SettingsModel::new(
            &Config::default(),
            &LoadErrors {
                config: vec![keybindings_error],
                theme: Vec::new(),
                ..Default::default()
            },
            None,
            Appearance::Dark,
        );
        assert!(m.shortcuts_locked().is_some());
        assert!(m.locked().is_none());

        let m = SettingsModel::new(
            &Config::default(),
            &LoadErrors {
                config: vec![ConfigError::read(
                    file(),
                    ConfigMsg::CannotRead("denied".into()),
                )],
                theme: Vec::new(),
                ..Default::default()
            },
            None,
            Appearance::Dark,
        );
        assert!(m.shortcuts_locked().is_none());
        assert!(m.locked().is_some());
    }

    #[test]
    fn following_the_appearance_writes_or_removes_light_and_dark() {
        let m = model("[theme]\nname = \"gruvbox-dark\"");
        assert!(m.visible(Field::ThemeName));
        assert!(!m.visible(Field::ThemeLight));
        assert_eq!(
            m.edit(Field::ThemeFollow, Input::Toggle(true)),
            Ok(vec![
                Change::Set(owned(&["theme", "light"]), text("gruvbox-dark")),
                Change::Set(owned(&["theme", "dark"]), text("gruvbox-dark")),
            ])
        );
        assert_eq!(m.edit(Field::ThemeFollow, Input::Toggle(false)), Ok(vec![]));

        let m = model("[theme]\nlight = \"graphene-day\"\ndark = \"graphene-night\"");
        assert!(m.on(Field::ThemeFollow));
        assert!(!m.visible(Field::ThemeName));
        assert!(m.visible(Field::ThemeDark));
        assert_eq!(m.text(Field::ThemeLight), "graphene-day");
        assert_eq!(
            m.edit(Field::ThemeFollow, Input::Toggle(false)),
            Ok(vec![
                Change::Remove(owned(&["theme", "light"])),
                Change::Remove(owned(&["theme", "dark"])),
            ])
        );
        assert_eq!(m.edit(Field::ThemeFollow, Input::Toggle(true)), Ok(vec![]));
        assert_eq!(
            m.edit(Field::ThemeLight, Input::Choice("gruvbox-light".into())),
            Ok(set(&["theme", "light"], text("gruvbox-light")))
        );
    }

    #[test]
    fn half_set_appearance_themes_are_completed_or_removed() {
        let m = model("[theme]\nname = \"gruvbox-dark\"\nlight = \"graphene-day\"");
        assert!(!m.on(Field::ThemeFollow));
        assert_eq!(
            m.edit(Field::ThemeFollow, Input::Toggle(true)),
            Ok(vec![
                Change::Set(owned(&["theme", "light"]), text("graphene-day")),
                Change::Set(owned(&["theme", "dark"]), text("gruvbox-dark")),
            ])
        );
        assert_eq!(
            m.edit(Field::ThemeFollow, Input::Toggle(false)),
            Ok(vec![
                Change::Remove(owned(&["theme", "light"])),
                Change::Remove(owned(&["theme", "dark"])),
            ])
        );
    }

    #[test]
    fn quick_terminal_screen_offers_the_connected_screens() {
        assert_eq!(widget(Field::QuickTerminalScreen), Widget::Choice);
        let mut m = model("[quick_terminal]\nscreen = \"HDMI-1\"\n");
        m.set_screens(vec![
            "DP-2".into(),
            "active".into(),
            "DP-2".into(),
            String::new(),
            "eDP-1".into(),
        ]);
        let choices = m.choices(Field::QuickTerminalScreen);
        let values: Vec<_> = choices.iter().map(|choice| choice.value.as_str()).collect();
        assert_eq!(values, ["active", "primary", "DP-2", "eDP-1", "HDMI-1"]);
        assert_eq!(choices[0].label, Some(Msg::ActiveScreen));
        assert_eq!(choices[1].label, Some(Msg::PrimaryScreen));
        assert_eq!(choices[2].label, None);
        assert_eq!(
            m.edit(Field::QuickTerminalScreen, Input::Choice("DP-2".into())),
            Ok(set(&["quick_terminal", "screen"], text("DP-2")))
        );
    }

    #[test]
    fn the_effects_are_read_and_written() {
        let m = model(
            "[effects]\ncursor = \"glide\"\nwindow = \"shaders/glow.wgsl\"\n\
             window_scope = \"interface\"\nanimated = true\n",
        );
        assert_eq!(m.selected(Field::EffectsCursor), "glide");
        assert_eq!(m.selected(Field::EffectsWindow), FILE_CHOICE);
        assert_eq!(m.text(Field::EffectsWindow), "shaders/glow.wgsl");
        assert_eq!(m.text(Field::EffectsWindowScope), "interface");
        assert!(m.on(Field::EffectsAnimated));
        assert!(!m.on(Field::EffectsReducedMotion));
        assert_eq!(
            m.edit(Field::EffectsCursor, Input::Choice("fade".into())),
            Ok(set(&["effects", "cursor"], text("fade")))
        );
        assert_eq!(
            m.edit(Field::EffectsWindow, Input::Choice("crt".into())),
            Ok(set(&["effects", "window"], text("crt")))
        );
        assert_eq!(
            m.edit(Field::EffectsWindowScope, Input::Choice("window".into())),
            Ok(set(&["effects", "window_scope"], text("window")))
        );
        assert_eq!(
            m.edit(Field::EffectsReducedMotion, Input::Toggle(true)),
            Ok(set(&["effects", "reduced_motion"], Value::Bool(true)))
        );
        assert_eq!(
            m.edit(Field::EffectsAnimated, Input::Toggle(false)),
            Ok(set(&["effects", "animated"], Value::Bool(false)))
        );
    }

    #[test]
    fn a_user_shader_is_written_from_its_typed_path() {
        let m = model("");
        let typed = |text: &str| m.edit(Field::EffectsCursor, Input::Text(text.into()));
        let pick = Input::Choice(FILE_CHOICE.into());
        assert_eq!(m.edit(Field::EffectsCursor, pick), Ok(Vec::new()));
        assert_eq!(
            typed(" ~/glow.wgsl "),
            Ok(set(&["effects", "cursor"], text("~/glow.wgsl")))
        );
        assert_eq!(typed(""), Ok(Vec::new()));
        assert_eq!(typed("glide"), Err(InputError::NotAShaderFile));
        assert_eq!(typed("glow.glsl"), Err(InputError::NotAShaderFile));
    }

    #[test]
    fn the_effect_lists_offer_the_built_in_effects_and_a_file() {
        let m = model("");
        let values = |field| -> Vec<String> {
            m.choices(field)
                .into_iter()
                .map(|choice| choice.value)
                .collect()
        };
        assert_eq!(
            values(Field::EffectsCursor),
            ["off", "glide", "fade", "file"]
        );
        assert_eq!(values(Field::EffectsWindow), ["off", "crt", "file"]);
        assert_eq!(
            values(Field::EffectsWindowScope),
            ["terminal", "interface", "window"]
        );
    }

    #[test]
    fn the_effect_area_needs_a_window_effect() {
        assert!(!model("").field_enabled(Field::EffectsWindowScope));
        let m = model("[effects]\nwindow = \"crt\"\n");
        assert!(m.field_enabled(Field::EffectsWindowScope));
    }

    #[test]
    fn choices_keep_the_current_value() {
        let mut m = model("[theme]\nname = \"gone\"\n[font]\nfamily = \"Missing Mono\"");
        m.set_font_families(vec!["Fira Code".into()]);
        let values = |field| -> Vec<String> {
            m.choices(field)
                .into_iter()
                .map(|choice| choice.value)
                .collect()
        };
        assert_eq!(values(Field::FontFamily), ["", "Fira Code", "Missing Mono"]);
        assert_eq!(
            m.choices(Field::FontFamily)[0].label,
            Some(Msg::SystemMonospace)
        );
        assert_eq!(
            values(Field::ThemeName).last().map(String::as_str),
            Some("gone")
        );
        assert_eq!(values(Field::CursorShape), ["block", "beam", "underline"]);
        assert_eq!(values(Field::OnClose), ["ask", "keep", "stop"]);
        assert_eq!(
            values(Field::Language),
            ["auto", "en-US", "en-GB", "fr", "fr-CA", "es", "de", "it"]
        );
        assert_eq!(
            values(Field::UpdatesInterval).len(),
            UpdateInterval::VALUES.len()
        );
    }

    #[test]
    fn enum_choices_write_their_value_and_show_a_translated_label() {
        let m = model("[cursor]\nshape = \"beam\"\n");
        let choices = m.choices(Field::CursorShape);
        let shown = |lang| -> Vec<UiText> {
            choices
                .iter()
                .map(|choice| i18n::text(lang, choice.label.as_ref().expect("label")))
                .collect()
        };
        assert_eq!(shown(Lang::EnUs), ["Block", "Beam", "Underline"]);
        assert_eq!(shown(Lang::Fr), ["Bloc", "Barre", "Soulignement"]);
        // The value written to the file does not change.
        assert_eq!(m.text(Field::CursorShape), "beam");
        assert_eq!(
            m.edit(Field::CursorShape, Input::Choice("underline".into())),
            Ok(set(&["cursor", "shape"], text("underline")))
        );
        for field in [
            Field::Language,
            Field::StartupMode,
            Field::OnClose,
            Field::TabPosition,
            Field::UpdatesInterval,
            Field::QuickTerminalEdge,
        ] {
            assert!(
                m.choices(field).iter().all(|choice| choice.label.is_some()),
                "{field:?}"
            );
        }
        let languages: Vec<_> = m
            .choices(Field::Language)
            .iter()
            .map(|choice| i18n::text(Lang::Fr, choice.label.as_ref().expect("label")))
            .collect();
        assert_eq!(
            languages,
            [
                "Langue du système",
                "English (US)",
                "English (UK)",
                "Français",
                "Français (Canada)",
                "Español",
                "Deutsch",
                "Italiano"
            ]
        );
    }

    #[test]
    fn monospace_families_of_an_empty_database() {
        assert!(monospace_families(&fontdb::Database::new()).is_empty());
    }

    #[test]
    fn written_configuration_replaces_the_values_and_clears_the_write_error() {
        let mut m = model("");
        m.write_failed(&ConfigError {
            file: file(),
            line: None,
            key: None,
            kind: ConfigErrorKind::Write,
            detail: Box::new(ConfigMsg::CannotWrite("denied".into())),
        });
        assert_eq!(
            m.write_error().as_deref(),
            Some("config.toml: cannot write the file: denied")
        );
        m.set_lang(Lang::Fr);
        assert_eq!(
            m.write_error().as_deref(),
            Some("config.toml: impossible d'écrire le fichier : denied")
        );
        let (config, errors) = Config::parse("[font]\nsize = 20.0", m.config(), &file());
        m.written(config, errors);
        assert_eq!(m.text(Field::FontSize), "20");
        assert_eq!(m.write_error(), None);
    }

    fn shortcut(label: &str) -> Shortcut {
        Shortcut::parse(label).unwrap()
    }

    fn binding(keys: &str) -> Vec<String> {
        keybinding(keys)
    }

    /// The file `text` once `changes` are applied, and its model.
    fn apply(text: &str, changes: &[Change]) -> (String, SettingsModel) {
        let mut edit = crate::config::edit::ConfigEdit::parse(text, &file()).unwrap();
        for change in changes {
            match change {
                Change::Set(path, value) => {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    edit.set(&path, value.clone()).unwrap();
                }
                Change::Remove(path) => {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    edit.remove(&path);
                }
                Change::AddTable(path) => {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    edit.add_table(&path).unwrap();
                }
                Change::RenameMode { from, to } => edit.rename_mode(from, to),
            }
        }
        let text = edit.to_string();
        let m = model(&text);
        assert_eq!(m.errors.config, vec![], "{text}");
        (text, m)
    }

    fn labels(m: &SettingsModel, action: Action) -> Vec<String> {
        m.shortcut_rows()
            .into_iter()
            .find(|(a, _)| *a == action)
            .map(|(_, shortcuts)| shortcuts.into_iter().map(|s| s.label()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn the_file_paths_switch_shows_and_writes_its_key() {
        let m = model("");
        assert_eq!(widget(Field::FilePaths), Widget::Toggle);
        assert!(m.on(Field::FilePaths));
        assert_eq!(
            m.edit(Field::FilePaths, Input::Toggle(false)),
            Ok(set(&["links", "file_paths"], Value::Bool(false)))
        );
        assert!(!model("[links]\nfile_paths = false\n").on(Field::FilePaths));
    }

    #[test]
    fn the_open_rules_are_written_as_inline_tables_and_read_back() {
        let rules = vec![
            OpenRule {
                extensions: vec!["png".into(), "jpg".into()],
                command: "gimp \"{file}\"".into(),
                mode: OpenMode::External,
            },
            OpenRule {
                extensions: vec!["md".into()],
                command: "nvim +{line} {file}".into(),
                mode: OpenMode::Auto,
            },
        ];
        for before in [
            "",
            "[links]\nfile_paths = false\nopen = []\n",
            "[[links.open]]\nextensions = [\"rs\"]\ncommand = \"hx\"\n\n[font]\nsize = 12\n",
            "[links]\nfile_paths = false\n\n[[links.open]]\nextensions = [\"rs\"]\ncommand = \"hx\"\n",
        ] {
            let change = model(before).set_open_rules(&rules).unwrap();
            let (text, m) = apply(before, &[change]);
            assert_eq!(m.open_rules(), rules, "{text}");
            assert_eq!(text.matches("extensions").count(), 2, "{text}");
            assert_eq!(text.matches("mode").count(), 1, "{text}");
            assert!(m.set_open_rules(&rules).is_none());

            let change = m.set_open_rules(&[]).unwrap();
            let (text, m) = apply(&text, &[change]);
            assert!(m.open_rules().is_empty(), "{text}");
        }
    }

    #[test]
    fn hint_patterns_are_written_as_inline_tables_and_read_back() {
        let patterns = vec![HintPattern {
            name: "ticket".to_owned(),
            regex: "[A-Z]+-\\d+".to_owned(),
        }];
        let change = model("").set_hint_patterns(&patterns).unwrap();
        let Change::Set(path, value) = change else {
            panic!("{change:?}");
        };
        let mut document = toml_edit::DocumentMut::new();
        document["hints"] = toml_edit::table();
        document["hints"][path[1].as_str()] = toml_edit::Item::Value(value.into());
        let text = document.to_string();
        assert!(
            text.contains("patterns = [\n  { name = \"ticket\""),
            "{text}"
        );
        let m = model(&text);
        assert_eq!(m.hint_patterns(), patterns, "{text}");
        assert!(m.set_hint_patterns(&patterns).is_none());
    }

    #[test]
    fn invalid_hint_patterns_are_reported_in_the_hints_section() {
        let m = model("[hints]\npatterns = [{ name = \"a\", regex = \"[\" }]\n");
        assert_eq!(m.section_errors(Section::Hints).len(), 1);
        assert!(m.hint_patterns().is_empty());
    }

    #[test]
    fn invalid_open_rules_are_reported_in_the_links_section() {
        let m = model("[links]\nopen = [{ extensions = [\"md\"], command = \"\" }]\n");
        assert_eq!(m.section_errors(Section::Links).len(), 1);
        assert!(m.open_rules().is_empty());
    }

    #[test]
    fn a_typed_open_rule_says_what_it_lacks() {
        let parse = |extensions, command| parse_open_rule(extensions, command, OpenMode::Auto);
        assert_eq!(parse(" , ", "vim"), Err(Msg::OpenRuleNeedsExtensions));
        assert_eq!(parse(".", "vim"), Err(Msg::OpenRuleNeedsExtensions));
        assert_eq!(parse("md", "  "), Err(Msg::OpenRuleNeedsCommand));
        assert_eq!(parse("md", "vim 'a"), Err(Msg::OpenRuleOpenQuote));
        let rule = parse(".md txt,rs", " vim ").unwrap();
        assert_eq!(rule.extensions, ["md", "txt", "rs"]);
        assert_eq!(rule.command, "vim");
    }

    #[test]
    fn shortcut_rows_show_the_defaults_with_the_file_applied() {
        let m = model("");
        let rows = m.shortcut_rows();
        let actions: Vec<Action> = rows.iter().map(|(action, _)| *action).collect();
        assert_eq!(&actions[..Action::ALL.len()], &Action::ALL);
        assert!(actions.contains(&Action::CommandPalette));
        assert!(actions.contains(&Action::GoToTab(9)));
        assert!(!actions.contains(&Action::GoToTab(10)));
        assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Copy"]);
        assert!(labels(&m, Action::EqualisePanes).is_empty());
        assert_eq!(labels(&m, Action::GoToTab(1)), ["Alt+1"]);

        let m = model(
            "[keybindings]\n\"Ctrl+Alt+C\" = \"copy\"\n\"Copy\" = \"none\"\n\"Alt+0\" = \"go_to_tab_10\"\n",
        );
        assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Ctrl+Alt+C"]);
        assert_eq!(labels(&m, Action::GoToTab(10)), ["Alt+0"]);
        assert_eq!(m.bound(shortcut("Copy")), None);
    }

    #[test]
    fn removing_a_default_shortcut_writes_none() {
        let m = model("");
        let changes = m.remove_shortcut(Action::Copy, shortcut("Ctrl+Shift+C"));
        assert_eq!(changes, set(&["keybindings", "Ctrl+Shift+C"], text("none")));
        let (_, m) = apply("", &changes);
        assert_eq!(labels(&m, Action::Copy), ["Copy"]);
        assert_eq!(m.bound(shortcut("Ctrl+Shift+C")), None);
    }

    #[test]
    fn removing_a_configured_shortcut_deletes_its_entry() {
        let file = "# mine\n[keybindings]\n\"Ctrl+Alt+T\" = \"new_tab\"\n\"F7\" = \"copy\"\n";
        let m = model(file);
        let changes = m.remove_shortcut(Action::NewTab, shortcut("Ctrl+Alt+T"));
        assert_eq!(changes, vec![Change::Remove(binding("Ctrl+Alt+T"))]);
        let (text, m) = apply(file, &changes);
        assert!(text.starts_with("# mine\n"), "{text}");
        assert_eq!(labels(&m, Action::NewTab), ["Ctrl+Shift+T"]);
        assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Copy", "F7"]);
        // A shortcut not bound to the action changes nothing.
        assert_eq!(m.remove_shortcut(Action::Paste, shortcut("F7")), vec![]);
    }

    #[test]
    fn removing_an_entry_written_another_way_removes_every_spelling() {
        let file = "[keybindings]\n\"ctrl+shift+c\" = \"copy\"\n\"ctrl+alt+x\" = \"paste\"\n";
        let m = model(file);
        // The default `Ctrl+Shift+C`, also configured in lowercase.
        let changes = m.remove_shortcut(Action::Copy, shortcut("Ctrl+Shift+C"));
        let (text, m) = apply(file, &changes);
        assert!(!text.contains("ctrl+shift+c"), "{text}");
        assert_eq!(labels(&m, Action::Copy), ["Copy"]);
        let changes = m.remove_shortcut(Action::Paste, shortcut("Ctrl+Alt+X"));
        assert_eq!(changes, vec![Change::Remove(binding("ctrl+alt+x"))]);
    }

    #[test]
    fn adding_a_shortcut_writes_its_label_and_action() {
        let m = model("");
        let changes = m.add_shortcut(Action::EqualisePanes, shortcut("Ctrl+Alt+E"));
        assert_eq!(
            changes,
            Ok(set(&["keybindings", "Ctrl+Alt+E"], text("equalise_panes")))
        );
        let (_, m) = apply("", &changes.unwrap());
        assert_eq!(labels(&m, Action::EqualisePanes), ["Ctrl+Alt+E"]);
        // Already bound to the action: nothing to write.
        assert_eq!(
            m.add_shortcut(Action::EqualisePanes, shortcut("Ctrl+Alt+E")),
            Ok(vec![])
        );
    }

    #[test]
    fn restoring_a_removed_default_deletes_its_none_entry() {
        let file = "[keybindings]\n\"Ctrl+Shift+C\" = \"none\"\n";
        let m = model(file);
        let changes = m
            .add_shortcut(Action::Copy, shortcut("Ctrl+Shift+C"))
            .unwrap();
        assert_eq!(changes, vec![Change::Remove(binding("Ctrl+Shift+C"))]);
        let (_, m) = apply(file, &changes);
        assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Copy"]);
    }

    #[test]
    fn a_shortcut_bound_to_another_action_is_a_conflict_until_replaced() {
        let m = model("");
        let taken = shortcut("Ctrl+Shift+T");
        assert_eq!(
            m.add_shortcut(Action::NextTab, taken),
            Err(ShortcutConflict::Binding(Action::NewTab.into()))
        );
        let changes = m.replace_shortcut(Action::NextTab, taken);
        assert_eq!(
            changes,
            set(&["keybindings", "Ctrl+Shift+T"], text("next_tab"))
        );
        let (_, m) = apply("", &changes);
        assert_eq!(m.bound(taken), Some(Action::NextTab.into()));
        assert!(labels(&m, Action::NewTab).is_empty());
        assert_eq!(
            labels(&m, Action::NextTab),
            ["Ctrl+PageDown", "Ctrl+Shift+T"]
        );
    }

    #[test]
    fn shortcuts_follow_a_written_configuration() {
        let mut m = model("");
        let (config, errors) = parse_both(
            "[keybindings]\n\"F7\" = \"detach_pane\"\n",
            &Config::default(),
        );
        m.written(config, errors);
        assert_eq!(labels(&m, Action::DetachPane), ["F7"]);
        m.refresh(&Config::default(), &LoadErrors::default(), Appearance::Dark);
        assert!(labels(&m, Action::DetachPane).is_empty());
    }

    /// A config directory of its own, holding the user themes `names` (each a copy of
    /// `graphene-day` with another background).
    fn theme_dir(test: &str, names: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "graphene-settings-model-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(theme::THEMES_DIR)).unwrap();
        for name in names {
            std::fs::write(
                theme::user_file(&dir, name).unwrap(),
                "[colors]\nbackground = \"#123456\"\n",
            )
            .unwrap();
        }
        dir
    }

    /// The model of `text` with the user themes of `dir`, under `appearance`.
    fn theme_model(text: &str, dir: &Path, appearance: Appearance) -> SettingsModel {
        let (config, errors) = parse_both(text, &Config::default());
        SettingsModel::new(
            &config,
            &LoadErrors {
                config: errors,
                theme: Vec::new(),
                ..Default::default()
            },
            Some(dir.to_path_buf()),
            appearance,
        )
    }

    const FOLLOWING: &str = "[theme]\nname = \"mine\"\nlight = \"mine\"\ndark = \"other\"\n";

    #[test]
    fn the_editor_shows_the_active_theme() {
        let dir = theme_dir("active", &["mine", "other"]);
        let m = theme_model(FOLLOWING, &dir, Appearance::Dark);
        assert_eq!(m.active_theme(), "other");
        assert_eq!(m.edited_theme(), "other");
        assert!(!m.edited_is_built_in());
        assert_eq!(
            m.edited_palette().background,
            Rgb {
                r: 0x12,
                g: 0x34,
                b: 0x56
            }
        );

        let m = theme_model("", &dir, Appearance::Light);
        assert_eq!(m.edited_theme(), theme::DEFAULT_THEME);
        assert!(m.edited_is_built_in());
        assert_eq!(m.edited_palette(), theme::default_palette());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_edited_theme_is_independent_of_the_active_theme() {
        let dir = theme_dir("independent", &["mine"]);
        let mut m = theme_model("", &dir, Appearance::Dark);
        m.edit_theme("mine");
        assert_eq!(m.edited_theme(), "mine");
        assert_eq!(m.active_theme(), theme::DEFAULT_THEME);
        assert!(!m.edited_is_built_in());

        // A reload keeps it and reads its colors again.
        std::fs::write(
            theme::user_file(&dir, "mine").unwrap(),
            "[colors]\nbackground = \"#654321\"\n",
        )
        .unwrap();
        m.refresh(&Config::default(), &LoadErrors::default(), Appearance::Dark);
        assert_eq!(m.edited_theme(), "mine");
        assert_eq!(
            m.edited_palette().background,
            Rgb {
                r: 0x65,
                g: 0x43,
                b: 0x21
            }
        );

        m.edit_theme("graphene-day");
        assert!(m.edited_is_built_in());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_removed_edited_theme_falls_back_to_the_active_theme() {
        let dir = theme_dir("fallback", &["mine", "other"]);
        let mut m = theme_model("[theme]\nname = \"other\"\n", &dir, Appearance::Dark);
        m.edit_theme("mine");
        std::fs::remove_file(theme::user_file(&dir, "mine").unwrap()).unwrap();
        let config = m.config().clone();
        m.written(config, Vec::new());
        assert_eq!(m.edited_theme(), "other");
        assert!(!m.edited_is_built_in());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn set_color_changes_no_configuration() {
        let dir = theme_dir("set-color", &["mine"]);
        let m = theme_model("", &dir, Appearance::Dark);
        let op = ThemeOp::SetColor(ColorKey::SelectionForeground, None);
        assert_eq!(m.theme_op(op.clone()), Ok((Vec::new(), op)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn duplicating_points_the_active_key_to_the_copy() {
        let dir = theme_dir("duplicate", &["mine", "other"]);
        let copy = ThemeOp::Duplicate("copy".to_owned());

        let m = theme_model("", &dir, Appearance::Dark);
        assert_eq!(
            m.theme_op(copy.clone()),
            Ok((set(&["theme", "name"], text("copy")), copy.clone()))
        );
        for (appearance, key) in [(Appearance::Light, "light"), (Appearance::Dark, "dark")] {
            let m = theme_model(FOLLOWING, &dir, appearance);
            assert_eq!(
                m.theme_op(copy.clone()),
                Ok((set(&["theme", key], text("copy")), copy.clone()))
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renaming_moves_every_key_naming_the_edited_theme() {
        let dir = theme_dir("rename", &["mine", "other"]);
        let mut m = theme_model(FOLLOWING, &dir, Appearance::Dark);
        m.edit_theme("mine");
        let op = ThemeOp::Rename("renamed".to_owned());
        let (changes, returned) = m.theme_op(op.clone()).unwrap();
        assert_eq!(returned, op);
        assert_eq!(
            changes,
            [
                Change::Set(owned(&["theme", "name"]), text("renamed")),
                Change::Set(owned(&["theme", "light"]), text("renamed")),
            ]
        );

        // A theme no key names changes no configuration.
        let mut m = theme_model("", &dir, Appearance::Dark);
        m.edit_theme("other");
        assert_eq!(m.theme_op(op.clone()), Ok((Vec::new(), op)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deleting_sets_the_keys_naming_the_edited_theme_back_to_the_default() {
        let dir = theme_dir("delete", &["mine", "other"]);
        let m = theme_model(FOLLOWING, &dir, Appearance::Dark);
        assert_eq!(m.edited_theme(), "other");
        assert_eq!(
            m.theme_op(ThemeOp::Delete),
            Ok((
                set(&["theme", "dark"], text(theme::DEFAULT_THEME)),
                ThemeOp::Delete
            ))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn new_names_must_be_valid_and_free() {
        let dir = theme_dir("names", &["mine"]);
        let mut m = theme_model("", &dir, Appearance::Dark);
        m.edit_theme("mine");
        for op in [ThemeOp::Duplicate, ThemeOp::Rename] {
            for (name, error) in [
                ("", NameError::Empty),
                ("a/b", NameError::Invalid),
                (".hidden", NameError::Invalid),
                ("mine", NameError::Taken),
                ("graphene-day", NameError::Taken),
            ] {
                assert_eq!(m.theme_op(op(name.to_owned())), Err(error), "{name:?}");
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    const GREEN: Rgb = Rgb {
        r: 0,
        g: 0xff,
        b: 0,
    };

    #[test]
    fn the_picked_color_of_the_active_theme_is_previewed() {
        let dir = theme_dir("preview", &["mine"]);
        let m = theme_model("[theme]\nname = \"mine\"\n", &dir, Appearance::Dark);
        assert_eq!(m.live_preview(None), None);
        let preview = m
            .live_preview(Some((ColorKey::Cursor, GREEN)))
            .expect("the edited theme is active");
        let mut expected = m.edited_palette().clone();
        expected.cursor = GREEN;
        assert_eq!(preview, expected);

        // Once written, the reload loads the same colors.
        crate::theme::edit::set_color(&dir, "mine", ColorKey::Cursor, Some(GREEN)).unwrap();
        assert_eq!(m.active_palette(), preview);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_theme_that_is_not_active_is_not_previewed() {
        let dir = theme_dir("no-preview", &["mine", "other"]);
        let mut m = theme_model("[theme]\nname = \"other\"\n", &dir, Appearance::Dark);
        m.edit_theme("mine");
        assert_eq!(m.live_preview(Some((ColorKey::Cursor, GREEN))), None);
        assert_eq!(m.active_palette(), theme::load("other", Some(&dir)).0);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn the_snippets_section_has_the_project_switch_and_reads_the_added_folders() {
        assert_eq!(section_fields(Section::Snippets), &[Field::SnippetsProject]);
        assert_eq!(widget(Field::SnippetsProject), Widget::Toggle);
        assert_eq!(
            reference(Field::SnippetsProject),
            (&["snippets"][..], "project")
        );
        let mut m = model("");
        assert!(m.on(Field::SnippetsProject));
        assert_eq!(
            m.edit(Field::SnippetsProject, Input::Toggle(false))
                .unwrap(),
            vec![Change::Set(
                vec!["snippets".into(), "project".into()],
                Value::Bool(false)
            )]
        );

        let dir =
            std::env::temp_dir().join(format!("graphene-model-snippets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("extra")).unwrap();
        std::fs::write(dir.join("extra/a.toml"), "command = \"a\"\n").unwrap();
        m.set_snippet_env(snippets::Env {
            global: Some(dir.join("global")),
            home: Some(dir.clone()),
            pane_dirs: Vec::new(),
            active_dir: Some(dir.join("extra")),
        });
        // Only the global root while nothing is added; it is not there yet.
        assert_eq!(m.snippet_roots().len(), 1);
        assert_eq!(m.creatable_project(), Some(dir.join("extra")));

        // The change adds the folder as typed; after the reload the root is read.
        let Ok(Some(change)) = m.add_snippet_folder("~/extra") else {
            panic!("the folder exists");
        };
        let (text, _) = apply("", &[change]);
        let (config, _) = parse_both(&text, &Config::default());
        m.written(config, Vec::new());
        assert_eq!(m.snippet_roots().len(), 2);
        assert_eq!(
            m.snippet_roots()[1].configured,
            Some(PathBuf::from("~/extra"))
        );
        assert_eq!(m.snippet_roots()[1].tree.files.len(), 1);
        // A folder of snippets is not offered another one inside.
        assert_eq!(m.creatable_project(), None);
        assert_eq!(
            m.remove_snippet_folder(std::path::Path::new("~/extra")),
            Change::Set(
                vec!["snippets".into(), "folders".into()],
                Value::List(Vec::new())
            )
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_ssh_mode_and_hosts_write_their_keys() {
        let model = model("[ssh.hosts]\n\"deploy@prod.example.com\" = \"off\"\n");
        assert_eq!(model.text(Field::SshIntegration), "cache");
        assert_eq!(
            model.edit(Field::SshIntegration, Input::Choice("ask".to_owned())),
            Ok(set(&["ssh", "integration"], text("ask")))
        );
        assert_eq!(
            model.ssh_hosts().collect::<Vec<_>>(),
            [("deploy@prod.example.com", SshMode::Off)]
        );
        let host = "deploy@prod.example.com";
        assert_eq!(model.set_ssh_host(host, SshMode::Off), []);
        assert_eq!(
            model.set_ssh_host(host, SshMode::Ephemeral),
            set(&["ssh", "hosts", host], text("ephemeral"))
        );
        assert_eq!(
            model.remove_ssh_host(host),
            Change::Remove(owned(&["ssh", "hosts", host]))
        );
    }

    #[test]
    fn a_new_ssh_host_is_trimmed_without_spaces_and_not_listed_yet() {
        let model = model("[ssh.hosts]\n\"prod\" = \"off\"\n");
        assert_eq!(model.new_ssh_host("  me@other "), Some("me@other"));
        for refused in ["", "   ", "two words", "prod"] {
            assert_eq!(model.new_ssh_host(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn the_default_profile_is_picked_among_the_profile_files() {
        let dir =
            std::env::temp_dir().join(format!("graphene-model-profiles-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        std::fs::write(dir.join("profiles/work.toml"), "").unwrap();
        let m = SettingsModel::new(
            &Config::default(),
            &LoadErrors::default(),
            Some(dir.clone()),
            Appearance::default(),
        );
        assert_eq!(m.text(Field::DefaultProfile), "");
        let choices: Vec<String> = m
            .choices(Field::DefaultProfile)
            .into_iter()
            .map(|choice| choice.value)
            .collect();
        assert_eq!(choices, ["", "work"]);
        assert_eq!(
            m.edit(Field::DefaultProfile, Input::Choice("work".to_owned()))
                .unwrap(),
            vec![Change::Set(
                vec!["profiles".into(), "default".into()],
                Value::Text("work".to_owned())
            )]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn profiles_and_rules_are_read_from_the_files_and_names_are_checked() {
        let dir = std::env::temp_dir().join(format!(
            "graphene-model-profile-files-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        std::fs::write(dir.join("profiles/work.toml"), "cwd = \"~/work\"\n").unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[[profiles.rules]]\nprofile = \"work\"\nwhen = \"dir ~\"\n\n[[profiles.rules]]\nprofile = \"gone\"\n",
        )
        .unwrap();
        let mut m = SettingsModel::new(
            &Config::default(),
            &LoadErrors::default(),
            Some(dir.clone()),
            Appearance::default(),
        );
        assert_eq!(m.profile_names(), ["work"]);
        // Paths stay as written.
        assert_eq!(
            m.profile("work").and_then(|profile| profile.cwd.clone()),
            Some(PathBuf::from("~/work"))
        );
        let rules: Vec<(&str, &str)> = m
            .rules()
            .iter()
            .map(|rule| (rule.profile.as_str(), rule.when.as_str()))
            .collect();
        // Faulty rules are shown too, to be fixed or removed.
        assert_eq!(rules, [("work", "dir ~"), ("gone", "")]);

        assert_eq!(m.new_profile_name(" prod "), Ok("prod".to_owned()));
        assert_eq!(m.new_profile_name("  "), Err(NameError::Empty));
        assert_eq!(m.new_profile_name("a/b"), Err(NameError::Invalid));
        assert_eq!(m.new_profile_name("work"), Err(NameError::Taken));

        std::fs::write(dir.join("profiles/prod.toml"), "").unwrap();
        m.written(Config::default(), Vec::new());
        assert_eq!(m.profile_names(), ["prod", "work"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_launch_is_bound_and_unbound_like_an_action() {
        let launch = Launch::NewTab("work".into());
        let taken = shortcut("F9");
        let m = model("");
        let changes = m.add_shortcut(launch.clone(), taken).unwrap();
        assert_eq!(
            changes,
            set(&["keybindings", "F9"], text("new_tab_profile:work"))
        );
        let m = model("[keybindings]\n\"F9\" = \"new_tab_profile:work\"\n");
        assert!(
            m.launch_rows()
                .contains(&(launch.clone(), vec![taken.into()]))
        );
        assert_eq!(
            m.add_shortcut(Action::Copy, taken),
            Err(ShortcutConflict::Binding(launch.clone().into()))
        );
        assert_eq!(
            m.remove_shortcut(launch, taken),
            vec![Change::Remove(keybinding("F9"))]
        );
    }

    #[test]
    fn a_key_event_gives_the_action_of_the_configured_shortcuts() {
        let ctrl_shift = ModifiersState::CONTROL | ModifiersState::SHIFT;
        let action = |model: &SettingsModel, key: &str, code, mods| {
            model.action(&Key::Character(key.into()), PhysicalKey::Code(code), mods)
        };
        let config = Config::default();
        let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::Dark);
        let search = Some(Action::OpenSearch);
        assert_eq!(action(&model, "F", KeyCode::KeyF, ctrl_shift), search);
        let config = Config {
            keybindings: BTreeMap::from([("Ctrl+Alt+Y".to_owned(), "open_search".to_owned())]),
            ..Config::default()
        };
        let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::Dark);
        let ctrl_alt = ModifiersState::CONTROL | ModifiersState::ALT;
        assert_eq!(action(&model, "y", KeyCode::KeyY, ctrl_alt), search);
    }

    #[test]
    fn the_assistant_fields_write_their_keys_and_list_the_providers() {
        let model =
            model("[ai.providers.b]\ntype = \"codex\"\n[ai.providers.a]\ntype = \"claude-code\"\n");
        assert_eq!(widget(Field::AiEnabled), Widget::Toggle);
        assert!(!model.on(Field::AiEnabled));
        assert_eq!(
            model.edit(Field::AiEnabled, Input::Toggle(true)),
            Ok(set(&["ai", "enabled"], Value::Bool(true)))
        );
        let choices: Vec<String> = model
            .choices(Field::AiProvider)
            .into_iter()
            .map(|choice| choice.value)
            .collect();
        assert_eq!(choices, ["", "@last-used", "a", "b"]);
        assert_eq!(
            model.edit(Field::AiProvider, Input::Choice("@last-used".to_owned())),
            Ok(set(&["ai", "provider"], text("@last-used")))
        );
        assert_eq!(
            model.edit(Field::AiProvider, Input::Choice("b".to_owned())),
            Ok(set(&["ai", "provider"], text("b")))
        );
        assert_eq!(model.entry_names(Section::Assistant), ["a", "b"]);
        let texts = model.box_texts(Section::Assistant);
        assert!(texts.contains(&Msg::AiSettings(AiText::Command)));
        assert!(!texts.contains(&Msg::AiSettings(AiText::Key)));
    }
}
