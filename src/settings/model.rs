//! What the settings window shows and writes: field values from the applied
//! configuration, errors routed by key, the locked state of an unreadable file, and the
//! changes an edit makes to `config.toml`. Pure; drawn by `view`.

mod draft;
mod modes;

use draft::ThemeDraft;

use crate::i18n::ActionMsg;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use alacritty_terminal::vte::ansi::Rgb;
use cosmic_text::fontdb;
use winit::keyboard::{Key, ModifiersState, PhysicalKey};

use super::snippets;
use crate::config::LAST_USED;
use crate::config::edit::profiles::RuleEntry;
use crate::config::layouts::{self, LayoutFile};
use crate::config::options::{self, Choices, Control, Scalar};
use crate::config::profiles;
use crate::config::profiles::Profile;
use crate::config::{
    self, BuiltinEffect, Config, ConfigError, ConfigErrorKind, EffectSource, FaceStyle, FontFace,
    HintPattern, OpenMode, OpenRule, QuickTerminalScreen, SecretRegexError, SecretRule, Slant,
    SshMode, TriggerConfig,
};
use crate::i18n::{
    self, AiText, ChoiceMsg, HintPatternError, Lang, LayoutMsg, Msg, ProfileMsg,
    SettingsField as Field, SettingsGroup, SettingsMsg, SettingsSection as Section, UiText,
};
use crate::input::keybindings::{
    self, Binding, KeySequence, Keybindings, Launch, ModeId, NONE_ACTION,
};
use crate::input::platform::Platform;
use crate::input::{Action, ActionGroup};
use crate::state::history::writer as history;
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

/// A key the application does not know, in the file it was found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownKey<'a> {
    pub file: &'a Path,
    /// The [`ConfigError::key`] of its report.
    pub key: &'a str,
    pub line: Option<usize>,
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
            Self::Actions(group) => Msg::Action(ActionMsg::ActionGroup(group)),
            Self::Launches => Msg::Settings(SettingsMsg::LayoutsAndProfiles),
        }
    }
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

/// A list of the `[history]` section, edited row by row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryList {
    Hosts,
    Commands,
    Directories,
}

impl HistoryList {
    /// In the order of the settings window.
    pub const ALL: [Self; 3] = [Self::Hosts, Self::Commands, Self::Directories];

    /// Its key in the section.
    fn key(self) -> &'static str {
        match self {
            Self::Hosts => "hosts",
            Self::Commands => "exclude_commands",
            Self::Directories => "exclude_directories",
        }
    }

    /// What it does, at the top of its box.
    pub fn hint(self) -> SettingsMsg {
        match self {
            Self::Hosts => SettingsMsg::HistoryHostsHint,
            Self::Commands => SettingsMsg::HistoryCommandsHint,
            Self::Directories => SettingsMsg::HistoryDirectoriesHint,
        }
    }
}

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
    /// The changed and added rules of `secrets.rules`, written as inline tables.
    SecretRules(Vec<SecretRule>),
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
            Value::SecretRules(rules) => toml_edit::Value::Array(secret_rules_array(rules)),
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

/// `rules` as an array of inline tables, one per line: a built-in rule holds its name and
/// what differs from it, another one its keys.
fn secret_rules_array(rules: Vec<SecretRule>) -> toml_edit::Array {
    let tables = rules.into_iter().map(|rule| {
        let original = config::builtin_secret_rule(&rule.name);
        let mut table = toml_edit::InlineTable::new();
        table.insert("name", rule.name.into());
        if original.is_none_or(|original| original.regex != rule.regex) {
            table.insert("regex", rule.regex.into());
        }
        if original.map_or("", |original| original.ignore.as_str()) != rule.ignore {
            table.insert("ignore", rule.ignore.into());
        }
        if !rule.enabled {
            table.insert("enabled", false.into());
        }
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
        .ok_or(Msg::Settings(SettingsMsg::OpenRuleNeedsExtensions))?;
    let command = command.trim();
    if command.is_empty() {
        return Err(Msg::Settings(SettingsMsg::OpenRuleNeedsCommand));
    }
    if shlex::split(command).is_none() {
        return Err(Msg::Settings(SettingsMsg::OpenRuleOpenQuote));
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
        return Err(Msg::Settings(SettingsMsg::HintPatternNeedsRegex));
    }
    config::check_hint_pattern(name.trim(), regex).map_err(|reason| match reason {
        HintPatternError::Name => Msg::Settings(SettingsMsg::HintPatternNeedsName),
        HintPatternError::MissingKey(_) => Msg::Settings(SettingsMsg::HintPatternNeedsRegex),
        HintPatternError::Regex => Msg::Settings(SettingsMsg::HintPatternInvalid),
        HintPatternError::MatchesEmpty => Msg::Settings(SettingsMsg::HintPatternMatchesEmpty),
    })
}

/// The rule typed in a row of the secret rules. The error says what keeps it from being
/// written.
pub fn parse_secret_rule(
    name: &str,
    regex: &str,
    ignore: &str,
    enabled: bool,
) -> Result<SecretRule, Msg> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Msg::Settings(SettingsMsg::SecretRuleNeedsName));
    }
    if regex.is_empty() {
        return Err(Msg::Settings(SettingsMsg::SecretRuleNeedsRegex));
    }
    config::check_secret_regex(regex).map_err(|reason| {
        Msg::Settings(match reason {
            SecretRegexError::Invalid => SettingsMsg::SecretRuleInvalid,
            SecretRegexError::MatchesEmpty => SettingsMsg::SecretRuleMatchesEmpty,
        })
    })?;
    if !config::check_secret_ignore(ignore) {
        return Err(Msg::Settings(SettingsMsg::SecretRuleIgnoreInvalid));
    }
    Ok(SecretRule {
        name: name.to_owned(),
        regex: regex.to_owned(),
        ignore: ignore.to_owned(),
        enabled,
    })
}

pub use crate::config::options::NumberRange;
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
            InputError::NotANumber => Msg::Settings(SettingsMsg::NotANumber),
            InputError::NotAWholeNumber => Msg::Settings(SettingsMsg::NotAWholeNumber),
            InputError::AtLeast(min) => Msg::Settings(SettingsMsg::AtLeast { min: *min }),
            InputError::AtMost(max) => Msg::Settings(SettingsMsg::AtMost { max: *max }),
            InputError::NotAShaderFile => Msg::Settings(SettingsMsg::NotAShaderFile),
        }
    }
}

/// Section of the file holding the keys of each settings section.
const SECTION_KEYS: [(&str, Section); 27] = [
    ("language", Section::Language),
    ("font", Section::Font),
    ("window", Section::Window),
    ("scrollback", Section::Scrollback),
    ("blocks", Section::Blocks),
    ("history", Section::History),
    ("cursor", Section::Cursor),
    ("effects", Section::Effects),
    ("selection", Section::Selection),
    ("clipboard", Section::Selection),
    ("links", Section::Links),
    ("hints", Section::Hints),
    ("secrets", Section::Secrets),
    ("tabs", Section::Tabs),
    ("presentation", Section::Presentation),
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
#[expect(clippy::too_many_lines, reason = "one table of the sections")]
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
        Section::Font => &[
            (None, &FONT_FIELDS),
            (Some(SettingsGroup::FontFaces), &FACE_FIELDS),
        ],
        Section::Scrollback => const { &[(None, section_fields(Section::Scrollback))] },
        Section::Effects => const { &[(None, section_fields(Section::Effects))] },
        Section::Blocks => &[
            (
                None,
                &[
                    Field::BlocksShowDuration,
                    Field::BlocksShowExitCode,
                    Field::BlocksShowStartTime,
                    Field::BlocksRerunButton,
                    Field::BlocksCopyCommandButton,
                    Field::BlocksCopyOutputButton,
                    Field::BlocksMenuButton,
                ],
            ),
            (
                Some(SettingsGroup::FailedBlocks),
                &[Field::BlocksFailureDashes],
            ),
        ],
        Section::History => &[
            (None, &[Field::HistoryEnabled]),
            (
                Some(SettingsGroup::Limits),
                &[Field::HistoryMaxSizeMb, Field::HistoryMaxAgeDays],
            ),
        ],
        Section::Selection => &[
            (None, &[Field::WordSeparators]),
            (
                Some(SettingsGroup::Clipboard),
                &[Field::ProgramWrite, Field::ConfirmPaste],
            ),
        ],
        Section::Links => const { &[(None, section_fields(Section::Links))] },
        Section::Hints => const { &[(None, section_fields(Section::Hints))] },
        Section::Secrets => const { &[(None, section_fields(Section::Secrets))] },
        Section::Tabs => const { &[(None, section_fields(Section::Tabs))] },
        Section::Presentation => const { &[(None, section_fields(Section::Presentation))] },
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
        Section::Font => &[SettingsGroup::FontFallback],
        Section::Links => &[SettingsGroup::OpenRules],
        Section::Hints => &[SettingsGroup::HintPatterns],
        Section::Secrets => &[SettingsGroup::SecretRules],
        Section::Ssh => &[SettingsGroup::Hosts],
        Section::History => &[
            SettingsGroup::HistoryState,
            SettingsGroup::HistoryHosts,
            SettingsGroup::HistoryCommands,
            SettingsGroup::HistoryDirectories,
        ],
        Section::Assistant => &[SettingsGroup::Providers],
        Section::Profiles => &[SettingsGroup::ProfileList, SettingsGroup::Rules],
        Section::Layouts => &[SettingsGroup::LayoutList],
        Section::Triggers => &[SettingsGroup::BuiltInTriggers, SettingsGroup::OwnTriggers],
        _ => &[],
    }
}

/// The fixed texts of the theme editor.
fn theme_editor_texts() -> Vec<Msg> {
    let colors = ColorGroup::ALL.into_iter().flat_map(|group| {
        let names = group
            .keys()
            .map(|value| Msg::Settings(SettingsMsg::ThemeColor(value)));
        std::iter::once(Msg::Settings(SettingsMsg::ThemeColorGroup(group))).chain(names)
    });
    [
        Msg::Settings(SettingsMsg::ThemeImport),
        Msg::Settings(SettingsMsg::ThemeImportIntro),
        Msg::Settings(SettingsMsg::ThemeEditor),
        Msg::Settings(SettingsMsg::ThemeEditorIntro),
        Msg::Settings(SettingsMsg::EditedTheme),
        Msg::Settings(SettingsMsg::ThemeColorsHint),
        Msg::Settings(SettingsMsg::KeepTextColor),
    ]
    .into_iter()
    .chain(colors)
    .collect()
}

/// The fields of the first box of the font section.
const FONT_FIELDS: [Field; 6] = [
    Field::FontFamily,
    Field::FontSize,
    Field::FontLineHeight,
    Field::FontLetterSpacing,
    Field::FontLigatures,
    Field::FontFeatures,
];

/// The fields of the bold and italic fonts, which the profile editor shows too.
pub const FACE_FIELDS: [Field; 6] = [
    Field::FontBoldFamily,
    Field::FontBoldStyle,
    Field::FontItalicFamily,
    Field::FontItalicStyle,
    Field::FontBoldItalicFamily,
    Field::FontBoldItalicStyle,
];

/// Fields of `section`, in display order.
#[expect(clippy::too_many_lines, reason = "one table of the sections")]
pub const fn section_fields(section: Section) -> &'static [Field] {
    match section {
        Section::Font => &[
            Field::FontFamily,
            Field::FontSize,
            Field::FontLineHeight,
            Field::FontLetterSpacing,
            Field::FontLigatures,
            Field::FontFeatures,
            Field::FontBoldFamily,
            Field::FontBoldStyle,
            Field::FontItalicFamily,
            Field::FontItalicStyle,
            Field::FontBoldItalicFamily,
            Field::FontBoldItalicStyle,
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
        Section::Scrollback => &[
            Field::ScrollbackLines,
            Field::StandardMarks,
            Field::SubshellIntegration,
        ],
        Section::History => &[
            Field::HistoryEnabled,
            Field::HistoryMaxSizeMb,
            Field::HistoryMaxAgeDays,
        ],
        Section::Blocks => &[
            Field::BlocksShowDuration,
            Field::BlocksShowExitCode,
            Field::BlocksShowStartTime,
            Field::BlocksRerunButton,
            Field::BlocksCopyCommandButton,
            Field::BlocksCopyOutputButton,
            Field::BlocksMenuButton,
            Field::BlocksFailureDashes,
        ],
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
        Section::Selection => &[
            Field::WordSeparators,
            Field::ProgramWrite,
            Field::ConfirmPaste,
        ],
        Section::Links => &[Field::FilePaths],
        Section::Hints => &[],
        Section::Secrets => &[],
        Section::Tabs => &[Field::TabPosition, Field::TabIcons],
        Section::Presentation => &[
            Field::PresentationTextSize,
            Field::PresentationShowKeys,
            Field::PresentationMuteNotifications,
            Field::PresentationMaskSecrets,
        ],
        Section::Language => &[Field::Language],
        Section::Theme => &[
            Field::ThemeFollow,
            Field::ThemeName,
            Field::ThemeLight,
            Field::ThemeDark,
            Field::ThemeMinimumContrast,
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
    options::spec(field).map(|option| option.path)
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
    // The appearance toggle is the only field without an option.
    let Some(option) = options::spec(field) else {
        return Widget::Toggle;
    };
    match option.control {
        Control::Toggle => Widget::Toggle,
        Control::Number(range) => Widget::Number(range),
        Control::Slider { min, max, step } => Widget::Slider { min, max, step },
        Control::Choice(_) => Widget::Choice,
        Control::Text => Widget::Text,
        Control::Shortcut => Widget::Shortcut,
    }
}

fn labelled(values: impl IntoIterator<Item = (&'static str, ChoiceMsg)>) -> Vec<Choice> {
    values
        .into_iter()
        .map(|(name, label)| Choice {
            value: name.to_owned(),
            label: Some(Msg::Settings(SettingsMsg::Choice(label))),
        })
        .collect()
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
                label: Some(Msg::Settings(SettingsMsg::Choice(ChoiceMsg::Effect(
                    builtin,
                )))),
            }
        })
        .collect();
    choices.push(Choice {
        value: FILE_CHOICE.to_owned(),
        label: Some(Msg::Settings(SettingsMsg::EffectFile)),
    });
    choices
}

/// Every family of `db`, sorted, each once: a fallback font does not need to be
/// monospace.
pub fn installed_families(db: &fontdb::Database) -> Vec<String> {
    sorted_families(db.faces())
}

/// The first name of each of `faces`, sorted, each once.
fn sorted_families<'a>(faces: impl Iterator<Item = &'a fontdb::FaceInfo>) -> Vec<String> {
    let mut families: Vec<String> = faces
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    families.sort();
    families.dedup();
    families
}

/// Monospace families of `db`, sorted, each once.
pub fn monospace_families(db: &fontdb::Database) -> Vec<String> {
    sorted_families(db.faces().filter(|face| face.monospaced))
}

/// The styles of each monospace family of `db`, lightest first, upright before slanted.
/// A variable font has every weight of its range.
pub fn monospace_styles(db: &fontdb::Database) -> BTreeMap<String, Vec<FaceStyle>> {
    let mut styles = BTreeMap::<String, Vec<FaceStyle>>::new();
    for face in db.faces().filter(|face| face.monospaced) {
        let Some((family, _)) = face.families.first() else {
            continue;
        };
        let slant = match face.style {
            fontdb::Style::Normal => Slant::Upright,
            fontdb::Style::Italic => Slant::Italic,
            fontdb::Style::Oblique => Slant::Oblique,
        };
        let weights = db.with_face_data(face.id, weight_range).flatten();
        let known = styles.entry(family.clone()).or_default();
        match weights {
            Some((lightest, boldest)) => known.extend(
                (1..=9)
                    .map(|hundred| hundred * 100)
                    .filter(|weight| (lightest..=boldest).contains(&f32::from(*weight)))
                    .map(|weight| FaceStyle { weight, slant }),
            ),
            None => known.push(FaceStyle::nearest(face.weight.0, slant)),
        }
    }
    for list in styles.values_mut() {
        list.sort();
        list.dedup();
    }
    styles
}

/// The range of the weight axis of a variable font.
fn weight_range(data: &[u8], index: u32) -> Option<(f32, f32)> {
    let face = ttf_parser::Face::parse(data, index).ok()?;
    face.variation_axes()
        .into_iter()
        .find(|axis| axis.tag == ttf_parser::Tag::from_bytes(b"wght"))
        .map(|axis| (axis.min_value, axis.max_value))
}

/// The face a field of the bold and italic fonts edits, and whether it is its style.
pub fn face_field(field: Field) -> Option<(FontFace, bool)> {
    Some(match field {
        Field::FontBoldFamily => (FontFace::Bold, false),
        Field::FontBoldStyle => (FontFace::Bold, true),
        Field::FontItalicFamily => (FontFace::Italic, false),
        Field::FontItalicStyle => (FontFace::Italic, true),
        Field::FontBoldItalicFamily => (FontFace::BoldItalic, false),
        Field::FontBoldItalicStyle => (FontFace::BoldItalic, true),
        _ => return None,
    })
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

/// The configuration without any file, which the modified settings are compared to.
static DEFAULTS: LazyLock<Config> = LazyLock::new(Config::default);

/// The value of `field` in `config`.
fn value_in(config: &Config, field: Field) -> Value {
    // The appearance toggle is the only field without an option.
    let Some(option) = options::spec(field) else {
        return Value::Bool(config.theme.follows_appearance());
    };
    match (option.get)(config) {
        Scalar::Bool(value) => Value::Bool(value),
        Scalar::Integer(value) => Value::Integer(value),
        Scalar::Float(value) => Value::Float(value),
        Scalar::Text(value) => Value::Text(value),
    }
}

/// The settings window's state.
#[derive(Debug, Clone)]
pub struct SettingsModel {
    config: Config,
    /// Where the block history stands, as its thread last told.
    history: history::Status,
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
    /// The styles of the monospace families.
    font_styles: BTreeMap<String, Vec<FaceStyle>>,
    /// The monospace family of the system.
    system_monospace: Option<String>,
    installed_families: Vec<String>,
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
    /// The imported theme shown in the theme editor instead of `edited_theme`, until it
    /// is saved or dropped.
    draft: Option<ThemeDraft>,
    /// Whether the quick terminal cannot run: a Wayland session without XWayland.
    quick_unsupported: bool,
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
            history: history::Status::default(),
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
            font_styles: BTreeMap::new(),
            system_monospace: None,
            installed_families: Vec::new(),
            screens: Vec::new(),
            keybindings: Keybindings::with_modes(&config.keybindings, &config.modes),
            dir,
            appearance,
            edited_theme,
            edited_palette: theme::default_palette().clone(),
            edited_is_built_in: true,
            draft: None,
            quick_unsupported: false,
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

    /// The shortcut table of the configuration, over the defaults of the same platform.
    fn rebuild_keybindings(&mut self) {
        self.keybindings = Keybindings::for_platform(
            self.keybindings.platform(),
            &self.config.keybindings,
            &self.config.modes,
        );
    }

    /// The platform whose shortcuts are edited, and shown with its symbols.
    pub fn platform(&self) -> Platform {
        self.keybindings.platform()
    }

    /// The same model over the defaults of `platform`.
    #[cfg(test)]
    pub(crate) fn with_platform(mut self, platform: Platform) -> Self {
        self.keybindings =
            Keybindings::for_platform(platform, &self.config.keybindings, &self.config.modes);
        self
    }

    /// Takes a reloaded configuration, its errors and the system appearance.
    pub fn refresh(&mut self, config: &Config, errors: &LoadErrors, appearance: Appearance) {
        self.config = config.clone();
        self.errors = errors.clone();
        self.appearance = appearance;
        self.write_error = None;
        self.rebuild_keybindings();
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
        self.rebuild_keybindings();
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
    /// An imported theme not saved yet is shown whatever the active theme.
    pub fn live_preview(&self, picked: Option<(ColorKey, Rgb)>) -> Option<Palette> {
        let shown =
            self.draft.is_some() || (picked.is_some() && self.edited_theme == self.active_theme());
        if !shown {
            return None;
        }
        let mut palette = self.edited_palette().clone();
        if let Some((key, color)) = picked {
            key.set(&mut palette, Some(color));
        }
        Some(palette)
    }

    /// The theme shown in the theme editor.
    pub fn edited_theme(&self) -> &str {
        self.draft
            .as_ref()
            .map_or(&self.edited_theme, |draft| &draft.name)
    }

    /// The colors of the edited theme.
    pub fn edited_palette(&self) -> &Palette {
        self.draft
            .as_ref()
            .map_or(&self.edited_palette, |draft| &draft.palette)
    }

    /// Whether the edited theme is built in (no user file): it cannot be changed, only
    /// duplicated.
    pub fn edited_is_built_in(&self) -> bool {
        self.draft.is_none() && self.edited_is_built_in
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

    /// Whether these edits pick the theme of the current appearance while following the
    /// system: a choice of its key, unlocking the hidden theme or duplicating a theme.
    /// Renaming and deleting keep the choice made.
    pub fn picks_theme(&self, changes: &[Change], theme_ops: &[(Vec<Change>, ThemeOp)]) -> bool {
        let theme = &self.config.theme;
        if !theme.follows_appearance() {
            return false;
        }
        let key = owned(theme.active_key(self.appearance));
        let copies = theme_ops
            .iter()
            .filter(|(_, op)| matches!(op, ThemeOp::Duplicate(_)))
            .flat_map(|(changes, _)| changes);
        changes
            .iter()
            .chain(copies)
            .any(|change| matches!(change, Change::Set(path, _) if *path == key))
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

    /// Every installed family, offered to the fallback list.
    pub fn installed_families(&self) -> &[String] {
        &self.installed_families
    }

    pub fn set_installed_families(&mut self, families: Vec<String>) {
        self.installed_families = families;
    }

    /// The change writing `families` as `font.fallback`, `None` when they are the
    /// current ones. An empty list removes the key.
    pub fn set_fallback(&self, families: &[String]) -> Option<Change> {
        if self.config.font.fallback == families {
            return None;
        }
        let path = owned(&["font", "fallback"]);
        Some(if families.is_empty() {
            Change::Remove(path)
        } else {
            Change::Set(path, Value::List(families.to_vec()))
        })
    }

    pub fn set_font_families(&mut self, families: Vec<String>) {
        self.font_families = families;
    }

    /// Sets the styles of the monospace families and the name of that of the system.
    pub fn set_font_styles(
        &mut self,
        styles: BTreeMap<String, Vec<FaceStyle>>,
        system_monospace: Option<String>,
    ) {
        self.font_styles = styles;
        self.system_monospace = system_monospace;
    }

    /// The styles of `family`, of `font.family` without one, else of the monospace
    /// family of the system.
    pub fn face_styles(&self, family: Option<&str>) -> Vec<String> {
        family
            .or(self.config.font.family.as_deref())
            .or(self.system_monospace.as_deref())
            .and_then(|family| self.font_styles.get(family))
            .map(|styles| styles.iter().map(ToString::to_string).collect())
            .unwrap_or_default()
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

    /// Records whether the quick terminal can run ([`crate::quick_terminal::supported`]).
    pub fn set_history(&mut self, status: history::Status) {
        self.history = status;
    }

    pub fn history(&self) -> &history::Status {
        &self.history
    }

    /// Whether the configuration turns the history on.
    pub fn history_enabled(&self) -> bool {
        self.config.history.enabled
    }

    pub fn set_quick_supported(&mut self, supported: bool) {
        self.quick_unsupported = !supported;
    }

    /// Why `section` is not available on this platform, if it is not: the quick
    /// terminal under Wayland without XWayland. The section is shown disabled with this
    /// message.
    pub fn unavailable(&self, section: Section) -> Option<Msg> {
        (self.quick_unsupported && section == Section::QuickTerminal).then_some(Msg::Settings(
            SettingsMsg::QuickTerminalUnavailableOnWayland,
        ))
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
            Section::Font => vec![Msg::Settings(SettingsMsg::FontFallbackHint)],
            Section::Ssh => vec![
                Msg::Settings(SettingsMsg::SshHostsHint),
                Msg::Settings(SettingsMsg::SshHostNew),
            ],
            Section::Assistant => self.assistant_texts(),
            Section::History => HistoryList::ALL
                .map(|list| Msg::Settings(list.hint()))
                .to_vec(),
            Section::Links => {
                let mut texts = vec![Msg::Settings(SettingsMsg::OpenRulesHint)];
                texts.extend(columns(
                    !self.open_rules().is_empty(),
                    &[
                        Msg::Settings(SettingsMsg::OpenRuleExtensions),
                        Msg::Settings(SettingsMsg::OpenRuleCommand),
                        Msg::Settings(SettingsMsg::OpenRuleMode),
                    ],
                ));
                texts
            }
            Section::Hints => {
                let mut texts = vec![Msg::Settings(SettingsMsg::HintPatternsHint)];
                texts.extend(columns(
                    !self.hint_patterns().is_empty(),
                    &[
                        Msg::Settings(SettingsMsg::HintPatternName),
                        Msg::Settings(SettingsMsg::HintPatternRegex),
                    ],
                ));
                texts
            }
            Section::Secrets => {
                vec![Msg::Settings(SettingsMsg::SecretRulesHint)]
            }
            Section::Profiles => {
                let mut texts = [ProfileMsg::RulesHint, ProfileMsg::NewRule]
                    .map(|value| Msg::Settings(SettingsMsg::ProfileEditor(value)))
                    .to_vec();
                texts.extend(columns(
                    !self.profile_files.is_empty(),
                    &[
                        ProfileMsg::Command,
                        ProfileMsg::Directory,
                        ProfileMsg::Environment,
                        ProfileMsg::Theme,
                        ProfileMsg::TabColor,
                        ProfileMsg::TabColorHint,
                        ProfileMsg::FontFamily,
                        ProfileMsg::FontSize,
                        ProfileMsg::LineHeight,
                        ProfileMsg::LetterSpacing,
                        ProfileMsg::FallbackFonts,
                        ProfileMsg::Colors,
                    ]
                    .map(|value| Msg::Settings(SettingsMsg::ProfileEditor(value))),
                ));
                texts.extend(columns(
                    !self.profile_files.is_empty(),
                    &FACE_FIELDS.map(|field| Msg::Settings(SettingsMsg::Field(field))),
                ));
                texts
            }
            Section::Layouts => columns(
                !self.layout_files.is_empty(),
                &[
                    Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::TabTitle)),
                    Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::TabShown)),
                    Msg::Action(ActionMsg::TabColorMenu),
                    Msg::Action(ActionMsg::TabIconMenu),
                    Msg::Action(ActionMsg::TabGroupMenu),
                    Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::Hint)),
                    Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::PaneProfile)),
                    Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::Command)),
                    Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::Directory)),
                    Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::Environment)),
                    Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::PaneActive)),
                ],
            ),
            Section::Triggers => TriggerPreset::ALL
                .into_iter()
                .flat_map(|preset| {
                    [
                        Msg::Settings(SettingsMsg::TriggerPreset(preset)),
                        Msg::Settings(SettingsMsg::TriggerPresetDescription(preset)),
                    ]
                })
                .collect(),
            Section::Theme => theme_editor_texts(),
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

    /// Current value of a field.
    fn value(&self, field: Field) -> Value {
        value_in(&self.config, field)
    }

    /// Value of `field` without any key in the file.
    pub fn default_value(&self, field: Field) -> Value {
        value_in(&DEFAULTS, field)
    }

    /// Whether the value of `field` differs from its default: a key written with the
    /// default value does not count. The appearance toggle stands for `theme.light` and
    /// `theme.dark`, which have no mark of their own.
    pub fn is_modified(&self, field: Field) -> bool {
        match field {
            Field::ThemeFollow => {
                self.config.theme.light.is_some() || self.config.theme.dark.is_some()
            }
            Field::ThemeLight | Field::ThemeDark => false,
            _ => self.value(field) != self.default_value(field),
        }
    }

    /// The changes giving `field` its default back, by removing its key from the file,
    /// so that it follows the defaults of the next versions. Empty when not modified.
    pub fn reset(&self, field: Field) -> Vec<Change> {
        if !self.is_modified(field) {
            return Vec::new();
        }
        if field == Field::ThemeFollow {
            return self.follow_appearance(false);
        }
        path(field)
            .map(|path| Change::Remove(owned(path)))
            .into_iter()
            .collect()
    }

    /// The modified fields of `section`, hidden ones included, in display order.
    pub fn modified_fields(&self, section: Section) -> Vec<Field> {
        section_fields(section)
            .iter()
            .copied()
            .filter(|&field| self.is_modified(field))
            .collect()
    }

    /// Text of a choice, text or number field. A number is written in the language
    /// of the model ([`SettingsModel::set_lang`]); the file keeps the point.
    pub fn text(&self, field: Field) -> String {
        self.value_text(self.value(field))
    }

    /// `value` as a field shows it, empty for a switch and a list.
    pub fn value_text(&self, value: Value) -> String {
        match value {
            Value::Text(text) => text,
            Value::Integer(n) => i18n::format_number(self.lang, n as f64),
            // At the precision the configuration keeps it, in its shortest digits.
            Value::Float(n) => {
                let shown = (n as f32).to_string().parse().unwrap_or(n);
                i18n::format_number(self.lang, shown)
            }
            Value::Bool(_)
            | Value::List(_)
            | Value::Rules(_)
            | Value::HintPatterns(_)
            | Value::SecretRules(_) => String::new(),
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
        texts
            .into_iter()
            .map(|value| Msg::Settings(SettingsMsg::AiSettings(value)))
            .collect()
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

    /// The entries of a list of the `[history]` section, in the order of the file.
    pub fn history_list(&self, list: HistoryList) -> &[String] {
        let history = &self.config.history;
        match list {
            HistoryList::Hosts => &history.hosts,
            HistoryList::Commands => &history.exclude_commands,
            HistoryList::Directories => &history.exclude_directories,
        }
    }

    /// The change writing `entries` as `list`, `None` when they are the current ones. An
    /// empty list removes the key.
    pub fn set_history_list(&self, list: HistoryList, entries: &[String]) -> Option<Change> {
        if self.history_list(list) == entries {
            return None;
        }
        let path = owned(&["history", list.key()]);
        Some(if entries.is_empty() {
            Change::Remove(path)
        } else {
            Change::Set(path, Value::List(entries.to_vec()))
        })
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

    /// The rules of `secrets.rules` as they apply, the built-in ones first.
    pub fn secret_rules(&self) -> &[SecretRule] {
        &self.config.secrets.rules
    }

    /// The change writing `rules` as `secrets.rules`, `None` when they are the current
    /// ones. A repeated name keeps its first rule; with only built-in rules left as
    /// shipped, the key is removed.
    pub fn set_secret_rules(&self, rules: &[SecretRule]) -> Option<Change> {
        let mut names = std::collections::HashSet::new();
        let rules: Vec<SecretRule> = rules
            .iter()
            .filter(|rule| names.insert(rule.name.as_str()))
            .cloned()
            .collect();
        if self.config.secrets.rules == rules {
            return None;
        }
        let path = owned(&["secrets", "rules"]);
        let changed: Vec<SecretRule> = config::secret_rule_changes(&rules)
            .into_iter()
            .cloned()
            .collect();
        Some(if changed.is_empty() {
            Change::Remove(path)
        } else {
            Change::Set(path, Value::SecretRules(changed))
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
            | Value::HintPatterns(_)
            | Value::SecretRules(_) => 0.0,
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
        let fixed = options::spec(field).and_then(|option| match option.control {
            Control::Choice(Choices::Fixed(values)) => Some(labelled(values())),
            _ => None,
        });
        let mut choices = match field {
            _ if let Some(choices) = fixed => choices,
            Field::FontFamily => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::Settings(SettingsMsg::SystemMonospace)),
                }];
                choices.extend(named(&self.font_families));
                choices
            }
            _ if let Some((face, style)) = face_field(field) => self.face_choices(face, style),
            Field::DefaultLayout => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::Settings(SettingsMsg::NoLayout)),
                }];
                choices.extend(named(&self.layout_choices));
                choices
            }
            Field::DefaultProfile => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::Settings(SettingsMsg::NoProfile)),
                }];
                choices.extend(named(&self.profile_choices));
                choices
            }
            Field::AiProvider => {
                let mut choices = vec![Choice {
                    value: String::new(),
                    label: Some(Msg::Settings(SettingsMsg::AiSettings(
                        AiText::FirstProvider,
                    ))),
                }];
                choices.push(Choice {
                    value: LAST_USED.to_owned(),
                    label: Some(Msg::Settings(SettingsMsg::AiSettings(
                        AiText::LastUsedProvider,
                    ))),
                });
                choices.extend(named(&self.ai_provider_names()));
                choices
            }
            Field::EffectsCursor => effect_choices(&EffectSource::CURSOR_VALUES),
            Field::EffectsWindow => effect_choices(&EffectSource::WINDOW_VALUES),
            Field::ThemeName | Field::ThemeLight | Field::ThemeDark => named(&self.theme_choices),
            Field::QuickTerminalScreen => {
                let mut choices = vec![
                    Choice {
                        value: QuickTerminalScreen::Active.to_string(),
                        label: Some(Msg::Settings(SettingsMsg::ActiveScreen)),
                    },
                    Choice {
                        value: QuickTerminalScreen::Primary.to_string(),
                        label: Some(Msg::Settings(SettingsMsg::PrimaryScreen)),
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

    /// The entries of the family, or of the `style`, of `face`.
    fn face_choices(&self, face: FontFace, style: bool) -> Vec<Choice> {
        let (unset, names) = if style {
            let default = SettingsMsg::DefaultStyle {
                style: face.default_style().to_string(),
            };
            let family = self.config.font.faces[face].family.as_deref();
            (default, self.face_styles(family))
        } else {
            (SettingsMsg::TerminalFont, self.font_families.clone())
        };
        let unset = Choice {
            value: String::new(),
            label: Some(Msg::Settings(unset)),
        };
        std::iter::once(unset)
            .chain(names.into_iter().map(|name| Choice {
                value: name,
                label: None,
            }))
            .collect()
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

    /// The errors of the profile files but their unknown keys, listed by
    /// [`Self::unknown_keys`], in the language of the model.
    pub fn profile_errors(&self) -> Vec<UiText> {
        self.errors
            .profiles
            .iter()
            .filter(|error| error.kind != ConfigErrorKind::UnknownKey)
            .map(|error| error.text(self.lang))
            .collect()
    }

    /// Errors of the theme file and theme name but their unknown keys, shown in the
    /// Theme section.
    pub fn theme_errors(&self) -> Vec<UiText> {
        self.errors
            .theme
            .iter()
            .filter(|error| error.kind != ConfigErrorKind::UnknownKey)
            .map(|error| error.text(self.lang))
            .collect()
    }

    /// Unknown keys of the configuration, theme and profile files, each once.
    pub fn unknown_keys(&self) -> Vec<UnknownKey<'_>> {
        let mut keys: Vec<UnknownKey<'_>> = Vec::new();
        let errors = &self.errors;
        for error in errors
            .config
            .iter()
            .chain(&errors.theme)
            .chain(&errors.profiles)
        {
            let Some(key) = error.key.as_deref() else {
                continue;
            };
            let unknown = UnknownKey {
                file: &error.file,
                key,
                line: error.line,
            };
            // A theme used by a profile reports its keys twice.
            if error.kind == ConfigErrorKind::UnknownKey && !keys.contains(&unknown) {
                keys.push(unknown);
            }
        }
        keys
    }

    /// The name of `file` as shown to the user: from the config directory when in it,
    /// which tells a theme from a profile of the same name.
    pub fn file_name(&self, file: &Path) -> String {
        let relative = self
            .dir
            .as_deref()
            .and_then(|dir| file.strip_prefix(dir).ok());
        relative
            .or_else(|| file.file_name().map(Path::new))
            .unwrap_or(file)
            .display()
            .to_string()
    }

    /// Drops the report of the unknown key `key` of `file`, once it is gone from the
    /// file: the theme and profile errors are only read again by the reload.
    pub fn forget_unknown_key(&mut self, file: &Path, key: &str) {
        let errors = &mut self.errors;
        for list in [&mut errors.config, &mut errors.theme, &mut errors.profiles] {
            list.retain(|error| {
                error.kind != ConfigErrorKind::UnknownKey
                    || error.file != file
                    || error.key.as_deref() != Some(key)
            });
        }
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
        let label = shortcut.label_on(self.keybindings.platform());
        let mut changes = self.remove_entries(&shortcut, &label);
        if is_default(self.keybindings.platform(), &shortcut, &binding) {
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
        let label = shortcut.label_on(self.keybindings.platform());
        let mut changes = self.remove_entries(&shortcut, &label);
        if is_default(self.keybindings.platform(), &shortcut, &binding) {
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
fn is_default(platform: Platform, shortcut: &KeySequence, binding: &Binding) -> bool {
    let &[shortcut] = shortcut.keys() else {
        return false;
    };
    keybindings::default_action(platform, shortcut)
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
mod tests;

#[cfg(test)]
mod option_tests;
