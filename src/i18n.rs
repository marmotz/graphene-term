//! UI translations: the language of the user interface and the text of every label.
//!
//! The texts live in one Fluent file per language under `i18n/`, embedded in the
//! binary: `en-US.ftl` is the reference, `fr.ftl` the French translation. [`Msg`] is
//! the API of the code: [`fluent`] maps each variant to its Fluent identifier and
//! arguments through an exhaustive `match`, and the tests check that every identifier
//! exists in every file.
//!
//! Numbers and dates follow the conventions of the language through ICU4X: the
//! numbers of the Fluent messages ([`text`]), the number fields of the settings
//! ([`format_number`], [`parse_number`]) and the dates ([`format_datetime`]).

use std::sync::LazyLock;

use crate::timeline::export::Format;
use crate::timeline::triggers::{HighlightMode, TriggerColor, TriggerPreset};
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::memoizer::MemoizerKind;
use fluent_bundle::{FluentArgs, FluentError, FluentResource, FluentValue};
use icu_calendar::Gregorian;
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::{YMD, YMDT};
use icu_datetime::input::{Date, DateTime};
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_locale::Locale;
use intl_memoizer::Memoizable;
use intl_memoizer::concurrent::IntlLangMemoizer;
use unic_langid::LanguageIdentifier;

use crate::assistant::answer::Refusal;
use crate::assistant::image::ImageError;
use crate::assistant::provider::{Addition, Failure};
use crate::config::{
    AiAuth, AiPreview, AiProviderType, BuiltinEffect, Config, CursorShape, Language,
    NotPrivateReason, OnClose, OpenMode, ProgramWrite, QuickTerminalEdge, SshMode, StartupMode,
    TabPosition, UpdateInterval, WindowScope, WindowStartup,
};
use crate::help::shortcuts::{FixedGroup, SheetKey};
use crate::help::tips::Tip;
use crate::input::keybindings::Launch;
use crate::input::{Action, ActionGroup};
use crate::platform::keychain::KeychainError;
use crate::theme::{ColorGroup, ColorKey, NameError};
use crate::update::changelog::ChangeType;

/// Language of the user interface. A regional variant only defines the texts that
/// differ from its [`Lang::parent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// English (United States), the reference every other language falls back to.
    #[default]
    EnUs,
    /// English (United Kingdom).
    EnGb,
    /// French.
    Fr,
    /// French (Canada).
    FrCa,
    /// Spanish.
    Es,
    /// German.
    De,
    /// Italian.
    It,
}

impl Lang {
    /// Language of the system locale, read from `LC_ALL`, then `LC_MESSAGES`, then
    /// `LANG`. On macOS, an app launched from Finder gets none of them: the first
    /// language preferred in the system settings comes next.
    pub fn detect() -> Self {
        let var = |name| std::env::var(name).ok();
        #[cfg(target_os = "macos")]
        let system = sys_locale::get_locale();
        #[cfg(not(target_os = "macos"))]
        let system: Option<String> = None;
        Self::from_locale_or_system(
            var("LC_ALL").as_deref(),
            var("LC_MESSAGES").as_deref(),
            var("LANG").as_deref(),
            system.as_deref(),
        )
    }

    /// Language of the first non-empty locale value, in POSIX precedence order. The
    /// language is the part before `_` or `-`, the region the part after it, without
    /// the encoding and modifier (`fr_CA.UTF-8` gives `fr` and `CA`). A region without
    /// a variant gives the base language (`fr_BE` gives French), and an unknown
    /// language, or no value at all, English (United States).
    pub fn from_locale(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        Self::from_locale_or_system(lc_all, lc_messages, lang, None)
    }

    /// [`Lang::from_locale`], then the `system` language, a BCP 47 tag such as
    /// `fr-FR`, when no variable has a value.
    pub fn from_locale_or_system(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
        system: Option<&str>,
    ) -> Self {
        let locale = [lc_all, lc_messages, lang, system]
            .into_iter()
            .flatten()
            .find(|value| !value.is_empty());
        let Some(locale) = locale else {
            return Lang::EnUs;
        };
        let name = locale.split(['.', '@']).next().unwrap_or_default();
        let mut subtags = name.split(['_', '-']);
        let language = subtags.next().unwrap_or_default();
        // The region follows the language, after an optional script (`zh-Hant-TW`).
        let has_region = |region: &str| {
            subtags
                .clone()
                .any(|subtag| subtag.eq_ignore_ascii_case(region))
        };
        if language.eq_ignore_ascii_case("fr") {
            if has_region("CA") {
                Lang::FrCa
            } else {
                Lang::Fr
            }
        } else if language.eq_ignore_ascii_case("en") && has_region("GB") {
            Lang::EnGb
        } else if language.eq_ignore_ascii_case("es") {
            Lang::Es
        } else if language.eq_ignore_ascii_case("de") {
            Lang::De
        } else if language.eq_ignore_ascii_case("it") {
            Lang::It
        } else {
            Lang::EnUs
        }
    }

    /// Language a missing text falls back to before English (United States): the base
    /// language of a regional variant, `None` for a base language.
    pub fn parent(self) -> Option<Lang> {
        match self {
            Lang::EnGb => Some(Lang::EnUs),
            Lang::FrCa => Some(Lang::Fr),
            Lang::EnUs | Lang::Fr | Lang::Es | Lang::De | Lang::It => None,
        }
    }

    /// BCP 47 tag of the language (`fr-CA`), also the name of its file in `i18n/`.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::EnUs => "en-US",
            Lang::EnGb => "en-GB",
            Lang::Fr => "fr",
            Lang::FrCa => "fr-CA",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::It => "it",
        }
    }
}

/// Direction of a pane focus or resize action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// What a confirmation dialog closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseTarget {
    Pane,
    Tab,
    Window,
    QuickTerminal,
    /// The window, reopened by the installed version.
    Restart,
}

/// A section of the settings tab, in sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsSection {
    #[default]
    Theme,
    Font,
    Cursor,
    Effects,
    Window,
    Tabs,
    Scrollback,
    Selection,
    Links,
    Hints,
    Notifications,
    Keyboard,
    Snippets,
    Triggers,
    QuickTerminal,
    Assistant,
    Profiles,
    Layouts,
    Ssh,
    Language,
    Updates,
    Help,
}

impl SettingsSection {
    /// Every section, in sidebar order.
    pub const ALL: [SettingsSection; 22] = [
        SettingsSection::Theme,
        SettingsSection::Font,
        SettingsSection::Cursor,
        SettingsSection::Effects,
        SettingsSection::Window,
        SettingsSection::Tabs,
        SettingsSection::Scrollback,
        SettingsSection::Selection,
        SettingsSection::Links,
        SettingsSection::Hints,
        SettingsSection::Notifications,
        SettingsSection::Keyboard,
        SettingsSection::Snippets,
        SettingsSection::Triggers,
        SettingsSection::QuickTerminal,
        SettingsSection::Assistant,
        SettingsSection::Profiles,
        SettingsSection::Layouts,
        SettingsSection::Ssh,
        SettingsSection::Language,
        SettingsSection::Updates,
        SettingsSection::Help,
    ];
}

/// A titled group of sections in the sidebar of the settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SidebarGroup {
    Appearance,
    Terminal,
    Automation,
    Sessions,
    Application,
}

impl SidebarGroup {
    /// Every group, in sidebar order.
    pub const ALL: [SidebarGroup; 5] = [
        SidebarGroup::Appearance,
        SidebarGroup::Terminal,
        SidebarGroup::Automation,
        SidebarGroup::Sessions,
        SidebarGroup::Application,
    ];

    /// The sections of the group, in sidebar order.
    pub fn sections(self) -> &'static [SettingsSection] {
        match self {
            SidebarGroup::Appearance => &[
                SettingsSection::Theme,
                SettingsSection::Font,
                SettingsSection::Cursor,
                SettingsSection::Effects,
                SettingsSection::Window,
                SettingsSection::Tabs,
            ],
            SidebarGroup::Terminal => &[
                SettingsSection::Scrollback,
                SettingsSection::Selection,
                SettingsSection::Links,
                SettingsSection::Hints,
                SettingsSection::Notifications,
            ],
            SidebarGroup::Automation => &[
                SettingsSection::Keyboard,
                SettingsSection::Snippets,
                SettingsSection::Triggers,
                SettingsSection::QuickTerminal,
                SettingsSection::Assistant,
            ],
            SidebarGroup::Sessions => &[
                SettingsSection::Profiles,
                SettingsSection::Layouts,
                SettingsSection::Ssh,
            ],
            SidebarGroup::Application => &[
                SettingsSection::Language,
                SettingsSection::Updates,
                SettingsSection::Help,
            ],
        }
    }
}

/// A fixed text of the providers of the assistant section of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiText {
    FirstProvider,
    LastUsedProvider,
    ProvidersHint,
    NoProviders,
    NewProvider,
    Name,
    NameHint,
    NameTaken,
    Type,
    TypeHint,
    Model,
    ModelHint,
    ModelHintClaude,
    ModelHintCodex,
    ModelsLoad,
    ModelsLoading,
    ModelsFilter,
    ModelsEmpty,
    ModelsNoMatch,
    Address,
    AddressHint,
    KeyVariable,
    KeyVariableHint,
    Auth,
    AuthHint,
    Headers,
    HeadersHint,
    HeaderName,
    HeaderValue,
    HeaderAdd,
    HeaderRemove,
    HeaderSecret,
    HeaderStored,
    Offered,
    OfferedHint,
    OfferedAdd,
    OfferedImages,
    Key,
    KeyHint,
    KeyPlaceholder,
    KeyRemove,
    KeyStored,
    KeyRemoved,
    UseVariable,
    Command,
    CommandHint,
    Preview,
    PreviewHint,
    Save,
    Delete,
    DeleteConfirm,
    Cancel,
    Test,
    TestHint,
    Testing,
    TestOk,
}

impl AiText {
    #[cfg(test)]
    pub const ALL: [AiText; 56] = [
        AiText::FirstProvider,
        AiText::LastUsedProvider,
        AiText::ProvidersHint,
        AiText::NoProviders,
        AiText::NewProvider,
        AiText::Name,
        AiText::NameHint,
        AiText::NameTaken,
        AiText::Type,
        AiText::TypeHint,
        AiText::Model,
        AiText::ModelHint,
        AiText::ModelHintClaude,
        AiText::ModelHintCodex,
        AiText::ModelsLoad,
        AiText::ModelsLoading,
        AiText::ModelsFilter,
        AiText::ModelsEmpty,
        AiText::ModelsNoMatch,
        AiText::Address,
        AiText::AddressHint,
        AiText::KeyVariable,
        AiText::KeyVariableHint,
        AiText::Auth,
        AiText::AuthHint,
        AiText::Headers,
        AiText::HeadersHint,
        AiText::HeaderName,
        AiText::HeaderValue,
        AiText::HeaderAdd,
        AiText::HeaderRemove,
        AiText::HeaderSecret,
        AiText::HeaderStored,
        AiText::Offered,
        AiText::OfferedHint,
        AiText::OfferedAdd,
        AiText::OfferedImages,
        AiText::Key,
        AiText::KeyHint,
        AiText::KeyPlaceholder,
        AiText::KeyRemove,
        AiText::KeyStored,
        AiText::KeyRemoved,
        AiText::UseVariable,
        AiText::Command,
        AiText::CommandHint,
        AiText::Preview,
        AiText::PreviewHint,
        AiText::Save,
        AiText::Delete,
        AiText::DeleteConfirm,
        AiText::Cancel,
        AiText::Test,
        AiText::TestHint,
        AiText::Testing,
        AiText::TestOk,
    ];
}

/// A titled group of fields in a section of the settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsGroup {
    Startup,
    Appearance,
    Effects,
    Closing,
    RemoteControl,
    Clipboard,
    Triggers,
    Limits,
    Display,
    Behavior,
    Hosts,
    OpenRules,
    HintPatterns,
    ProfileList,
    Rules,
    LayoutList,
    BuiltInTriggers,
    OwnTriggers,
    Providers,
}

impl SettingsGroup {
    #[cfg(test)]
    pub const ALL: [SettingsGroup; 19] = [
        SettingsGroup::Startup,
        SettingsGroup::Appearance,
        SettingsGroup::Effects,
        SettingsGroup::Closing,
        SettingsGroup::RemoteControl,
        SettingsGroup::Clipboard,
        SettingsGroup::Triggers,
        SettingsGroup::Limits,
        SettingsGroup::Display,
        SettingsGroup::Behavior,
        SettingsGroup::Hosts,
        SettingsGroup::OpenRules,
        SettingsGroup::HintPatterns,
        SettingsGroup::ProfileList,
        SettingsGroup::Rules,
        SettingsGroup::LayoutList,
        SettingsGroup::BuiltInTriggers,
        SettingsGroup::OwnTriggers,
        SettingsGroup::Providers,
    ];
}

/// A field of the settings tab, one per setting of the file but the keyboard
/// shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsField {
    Language,
    FontFamily,
    FontSize,
    FontLigatures,
    FontFeatures,
    StartupMode,
    WindowWidth,
    WindowHeight,
    Padding,
    BackgroundOpacity,
    WindowProgress,
    WindowStartup,
    DefaultLayout,
    OnClose,
    RemoteControl,
    ScrollbackLines,
    CursorShape,
    CursorBlinking,
    EffectsCursor,
    EffectsWindow,
    EffectsWindowScope,
    EffectsAnimated,
    EffectsReducedMotion,
    KeyboardIme,
    KeyboardSequenceTimeout,
    KeyboardKeyHintsDelay,
    WordSeparators,
    ProgramWrite,
    ConfirmPaste,
    /// Whether the paths of existing files are clickable.
    FilePaths,
    TabPosition,
    /// "Follow the system appearance": sets or removes `theme.light` and `theme.dark`.
    ThemeFollow,
    ThemeName,
    ThemeLight,
    ThemeDark,
    UpdatesCheck,
    UpdatesInterval,
    UpdatesWhatsNew,
    NotificationsProgram,
    NotificationsCommandFinished,
    NotificationsCommandThreshold,
    NotificationsBell,
    NotificationsBurstCount,
    NotificationsPerSecond,
    QuickTerminalEnabled,
    QuickTerminalHotkey,
    QuickTerminalEdge,
    QuickTerminalSize,
    QuickTerminalScreen,
    QuickTerminalAnimation,
    QuickTerminalHideOnFocusLoss,
    QuickTerminalAutostart,
    SnippetsProject,
    SshIntegration,
    DefaultProfile,
    HelpTips,
    AiEnabled,
    AiProvider,
}

impl SettingsField {
    /// Every field.
    pub const ALL: [SettingsField; 58] = [
        SettingsField::Language,
        SettingsField::FontFamily,
        SettingsField::FontSize,
        SettingsField::FontLigatures,
        SettingsField::FontFeatures,
        SettingsField::StartupMode,
        SettingsField::WindowWidth,
        SettingsField::WindowHeight,
        SettingsField::Padding,
        SettingsField::BackgroundOpacity,
        SettingsField::WindowProgress,
        SettingsField::WindowStartup,
        SettingsField::DefaultLayout,
        SettingsField::OnClose,
        SettingsField::RemoteControl,
        SettingsField::ScrollbackLines,
        SettingsField::CursorShape,
        SettingsField::CursorBlinking,
        SettingsField::EffectsCursor,
        SettingsField::EffectsWindow,
        SettingsField::EffectsWindowScope,
        SettingsField::EffectsAnimated,
        SettingsField::EffectsReducedMotion,
        SettingsField::KeyboardIme,
        SettingsField::KeyboardSequenceTimeout,
        SettingsField::KeyboardKeyHintsDelay,
        SettingsField::WordSeparators,
        SettingsField::ProgramWrite,
        SettingsField::ConfirmPaste,
        SettingsField::FilePaths,
        SettingsField::TabPosition,
        SettingsField::ThemeFollow,
        SettingsField::ThemeName,
        SettingsField::ThemeLight,
        SettingsField::ThemeDark,
        SettingsField::UpdatesCheck,
        SettingsField::UpdatesInterval,
        SettingsField::UpdatesWhatsNew,
        SettingsField::NotificationsProgram,
        SettingsField::NotificationsCommandFinished,
        SettingsField::NotificationsCommandThreshold,
        SettingsField::NotificationsBell,
        SettingsField::NotificationsBurstCount,
        SettingsField::NotificationsPerSecond,
        SettingsField::QuickTerminalEnabled,
        SettingsField::QuickTerminalHotkey,
        SettingsField::QuickTerminalEdge,
        SettingsField::QuickTerminalSize,
        SettingsField::QuickTerminalScreen,
        SettingsField::QuickTerminalAnimation,
        SettingsField::QuickTerminalHideOnFocusLoss,
        SettingsField::QuickTerminalAutostart,
        SettingsField::SnippetsProject,
        SettingsField::SshIntegration,
        SettingsField::DefaultProfile,
        SettingsField::HelpTips,
        SettingsField::AiEnabled,
        SettingsField::AiProvider,
    ];
}

/// How a program run by `-E` ended, shown by the message of its pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// The program returned this exit code.
    Code(i32),
    /// The program was killed by this signal.
    Signal(i32),
    /// The status could not be read.
    Unknown,
}

impl From<Option<std::process::ExitStatus>> for Exit {
    fn from(status: Option<std::process::ExitStatus>) -> Self {
        use std::os::unix::process::ExitStatusExt;
        match status {
            Some(status) => match (status.code(), status.signal()) {
                (Some(code), _) => Exit::Code(code),
                (None, Some(signal)) => Exit::Signal(signal),
                (None, None) => Exit::Unknown,
            },
            None => Exit::Unknown,
        }
    }
}

/// What is wrong with a configuration error, without its file nor its line (see
/// [`crate::config::ConfigError`]). The texts the application does not write, the
/// detail of the `toml` crate and of an [`std::io::Error`], stay in English after a
/// translated prefix.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigMsg {
    /// The file is not valid TOML, with the detail of the `toml` crate.
    Syntax(String),
    /// The file cannot be read, with the text of the I/O error.
    CannotRead(String),
    /// The theme file cannot be read, with the text of the I/O error.
    CannotReadTheme(String),
    /// The file cannot be written, with the text of the I/O error.
    CannotWrite(String),
    /// The configuration directory of the system is unknown.
    NoConfigDir,
    /// A key the application does not know, by its path.
    UnknownKey(String),
    /// A key, by its path, that holds a value instead of a table.
    MustBeTable(String),
    /// A key, by its path, that does not hold the list of tables it expects.
    MustBeTableList(String),
    /// The keyboard shortcuts of `config.toml` now live in this file.
    KeybindingsMoved(String),
    /// `ai.provider` names a provider that has no table.
    UnknownProvider(String),
    /// A provider has no `type`, or an API no `model`: it is ignored.
    ProviderMissingKey { path: String, key: String },
    /// The key `path` of a provider means nothing for its type, `kind`.
    ProviderUnusedKey { path: String, kind: String },
    /// An API key is written in the file, at this path.
    ApiKeyInFile(String),
    /// `profiles.default` names a profile that has no file.
    UnknownProfile(String),
    /// A profile names a theme that does not exist.
    UnknownProfileTheme(String),
    /// There is no layout of this name.
    UnknownLayout(String),
    /// A pane of a layout names a profile that has no file.
    UnknownLayoutProfile(String),
    /// `window.startup` asks for the default layout, and none is set.
    NoDefaultLayout,
    /// No pane of the layout could be started.
    LayoutNotOpened(String),
    /// A layout cannot be named like this.
    InvalidLayoutName(String),
    /// The condition of a rule does not parse: the rule never applies.
    InvalidRule {
        path: String,
        column: usize,
        reason: RuleError,
    },
    /// A rule has no `profile` or no `when`.
    RuleMissingKey { path: String, key: String },
    /// A rule of `links.open` is ignored because of the value of the key `path`.
    InvalidOpenRule { path: String, reason: OpenRuleError },
    /// A pattern of `hints.patterns` is ignored because of the key or table `path`.
    InvalidHintPattern {
        path: String,
        reason: HintPatternError,
    },
    /// An entry of `triggers.toml`, or its key `path`, is ignored.
    InvalidTrigger { path: String, reason: TriggerError },
    /// The value of the key `path` is rejected: the previous value stays.
    InvalidValue { path: String, reason: ValueError },
    /// The value of the key `path` is out of `min..=max`: `used` is used instead.
    OutOfRange {
        path: String,
        value: f64,
        min: f64,
        max: f64,
        used: f64,
    },
    /// The value of the key `path` is above `max`, which is used instead.
    AboveMaximum { path: String, value: f64, max: f64 },
    /// The update interval `value` is not one of `expected`: `auto` is used.
    UnknownInterval {
        path: String,
        value: String,
        expected: String,
    },
    /// The effect `value` is neither one of `expected` nor a `.wgsl` path: `off` is used.
    /// The user shader of an effect key does not compile.
    EffectShader { path: String, message: String },
    UnknownEffect {
        path: String,
        value: String,
        expected: String,
    },
    /// The ssh mode `value` is not one of `expected`: `used` is used.
    UnknownSshMode {
        path: String,
        value: String,
        expected: String,
        used: String,
    },
    /// The ssh mode of a host is not one of `expected`: the entry is ignored.
    UnknownSshHostMode {
        path: String,
        value: String,
        expected: String,
    },
    /// The configured theme does not exist: `fallback` is used.
    UnknownTheme { name: String, fallback: String },
    /// The theme edited does not exist.
    ThemeNotFound(String),
    /// The name is not a valid theme name.
    InvalidThemeName(String),
    /// A user theme of this name already exists.
    ThemeExists(String),
    /// The global hotkey has no key on this system.
    HotkeyNoKey(String),
    /// Another application already holds the global hotkey.
    HotkeyTaken(String),
    /// The global hotkey cannot be registered, with the system's detail.
    HotkeyFailed(String),
}

/// Why the condition of a rule of `[[profiles.rules]]` does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    /// A test, `!` or `(` was expected.
    ExpectedCondition,
    /// The name compared is none of `user`, `host`, `dir`, `command`.
    UnknownField(String),
    /// `==`, `!=`, `~` or `!~` was expected.
    ExpectedOperator,
    /// A quoted string was expected.
    ExpectedString,
    UnterminatedString,
    ExpectedParenthesis,
    /// Something follows the end of the condition.
    Unexpected(char),
    /// Too many nested `!` and parentheses.
    TooDeep,
}

/// Why a rule of `links.open` is rejected ([`ConfigMsg::InvalidOpenRule`]).
#[derive(Debug, Clone, PartialEq)]
pub enum OpenRuleError {
    /// `extensions` is not a non-empty list of extensions.
    Extensions,
    /// `command` is not a non-empty text.
    Command,
    UnclosedQuote,
    Mode {
        value: String,
        expected: String,
    },
}

/// Why a pattern of `hints.patterns` is rejected ([`ConfigMsg::InvalidHintPattern`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintPatternError {
    /// `name` or `regex` is absent.
    MissingKey(String),
    /// `name` is not a non-empty text.
    Name,
    /// `regex` is not a text the regex search accepts.
    Regex,
    /// `regex` matches the empty text.
    MatchesEmpty,
}

/// Why a trigger is rejected ([`ConfigMsg::InvalidTrigger`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerError {
    /// `name` or `pattern` is absent from a trigger without `preset`.
    MissingKey(String),
    /// The value is not a non-empty text.
    NotText,
    NotBoolean,
    /// The pattern is not a regex the search accepts.
    Regex,
    /// A key that a built-in trigger does not let change.
    NotOnPreset,
    /// A value that is none of `expected`.
    Unknown {
        value: String,
        expected: String,
    },
}

/// Why the value of a configuration key is rejected ([`ConfigMsg::InvalidValue`]).
#[derive(Debug, Clone, PartialEq)]
pub enum ValueError {
    /// The detail of the `toml` crate: wrong type, unknown variant.
    Detail(String),
    NotANumber,
    NotNegative,
    AtLeast(f64),
    GreaterThanZero,
    NotEmpty,
    /// The value must be a string.
    NotString,
    /// An OpenType feature of `font.features` that does not parse.
    InvalidFeature(String),
    /// `quick_terminal.screen` is empty.
    EmptyScreen,
    UnknownModifier {
        modifier: String,
        shortcut: String,
    },
    /// The shortcut has no key after its modifiers.
    MissingKey(String),
    UnknownKeyName {
        key: String,
        shortcut: String,
    },
    UnknownAction(String),
    /// The sequence also being a shortcut, or the start of another one.
    SequencePrefix(String),
    /// `Escape` in a sequence or a mode: it cancels them.
    EscapeReserved,
    SequenceInMode,
    UnknownMode(String),
    ModeName,
    /// A color that is not a string.
    ColorNotString,
    /// A string that is not a `#rrggbb` color.
    NotAColor(String),
    /// A name that cannot be an environment variable.
    VariableName,
    /// A name that cannot be an HTTP header.
    HeaderName,
    /// A header Graphene writes itself.
    HeaderReserved,
    /// A header whose value is a secret, refused in clear.
    HeaderSecret,
    /// A header value with a control or non-ASCII character.
    HeaderValue,
    /// The same header twice, whatever the case.
    HeaderTwice,
    /// `models` of a provider which is not a list of tables with a name and `images`.
    ModelList,
    /// The same model twice.
    ModelTwice,
    /// `secret_headers` which is not a list.
    HeaderList,
    /// The `font.size` of a profile: points from `min` to `max`, or a signed string.
    FontSize {
        min: f64,
        max: f64,
    },
    /// The `direction` of a split of a layout.
    Direction,
    /// The `ratio` of a split of a layout.
    Ratio,
    /// The `tab` key of a layout is not a list of tables.
    TabTables,
    /// A value that is not one of `expected`.
    NotOneOf {
        value: String,
        expected: String,
    },
    /// The name of a provider of the assistant.
    ProviderName,
    /// Not the address of an API.
    BaseUrl,
    /// An `http` address of another computer.
    RemoteHttp,
}

/// Labels and hints of the layout editor of the settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMsg {
    New,
    SaveWindow,
    NoLayouts,
    Broken,
    NameTaken,
    AddTab,
    RemoveTab,
    MoveTabLeft,
    MoveTabRight,
    TabTitle,
    TabTitleExample,
    TabShown,
    Hint,
    SplitRight,
    SplitDown,
    RemovePane,
    PaneProfile,
    DefaultPaneProfile,
    PaneActive,
    Shell,
}

impl LayoutMsg {
    #[cfg(test)]
    pub const ALL: [LayoutMsg; 20] = [
        LayoutMsg::New,
        LayoutMsg::SaveWindow,
        LayoutMsg::NoLayouts,
        LayoutMsg::Broken,
        LayoutMsg::NameTaken,
        LayoutMsg::AddTab,
        LayoutMsg::RemoveTab,
        LayoutMsg::MoveTabLeft,
        LayoutMsg::MoveTabRight,
        LayoutMsg::TabTitle,
        LayoutMsg::TabTitleExample,
        LayoutMsg::TabShown,
        LayoutMsg::Hint,
        LayoutMsg::SplitRight,
        LayoutMsg::SplitDown,
        LayoutMsg::RemovePane,
        LayoutMsg::PaneProfile,
        LayoutMsg::DefaultPaneProfile,
        LayoutMsg::PaneActive,
        LayoutMsg::Shell,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::SaveWindow => "save-window",
            Self::NoLayouts => "no-layouts",
            Self::Broken => "broken",
            Self::NameTaken => "name-taken",
            Self::AddTab => "add-tab",
            Self::RemoveTab => "remove-tab",
            Self::MoveTabLeft => "move-tab-left",
            Self::MoveTabRight => "move-tab-right",
            Self::TabTitle => "tab-title",
            Self::TabTitleExample => "tab-title-example",
            Self::TabShown => "tab-shown",
            Self::Hint => "hint",
            Self::SplitRight => "split-right",
            Self::SplitDown => "split-down",
            Self::RemovePane => "remove-pane",
            Self::PaneProfile => "pane-profile",
            Self::DefaultPaneProfile => "default-pane-profile",
            Self::PaneActive => "pane-active",
            Self::Shell => "shell",
        }
    }
}

/// Labels and hints of the profile and rule editors of the settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileMsg {
    Command,
    CommandExample,
    CommandUnterminated,
    Directory,
    DirectoryExample,
    Environment,
    VariableName,
    VariableValue,
    Theme,
    WindowTheme,
    FontFamily,
    GlobalFont,
    FontSize,
    GlobalSize,
    Points,
    Relative,
    SizeInvalid,
    Colors,
    AddColor,
    RemoveValue,
    Add,
    New,
    NewName,
    NoProfiles,
    RulesHint,
    NoRules,
    ConditionExample,
    NewRule,
    AddRule,
    MoveUp,
    MoveDown,
    RemoveRule,
}

impl ProfileMsg {
    #[cfg(test)]
    pub const ALL: [ProfileMsg; 32] = [
        ProfileMsg::Command,
        ProfileMsg::CommandExample,
        ProfileMsg::CommandUnterminated,
        ProfileMsg::Directory,
        ProfileMsg::DirectoryExample,
        ProfileMsg::Environment,
        ProfileMsg::VariableName,
        ProfileMsg::VariableValue,
        ProfileMsg::Theme,
        ProfileMsg::WindowTheme,
        ProfileMsg::FontFamily,
        ProfileMsg::GlobalFont,
        ProfileMsg::FontSize,
        ProfileMsg::GlobalSize,
        ProfileMsg::Points,
        ProfileMsg::Relative,
        ProfileMsg::SizeInvalid,
        ProfileMsg::Colors,
        ProfileMsg::AddColor,
        ProfileMsg::RemoveValue,
        ProfileMsg::Add,
        ProfileMsg::New,
        ProfileMsg::NewName,
        ProfileMsg::NoProfiles,
        ProfileMsg::RulesHint,
        ProfileMsg::NoRules,
        ProfileMsg::ConditionExample,
        ProfileMsg::NewRule,
        ProfileMsg::AddRule,
        ProfileMsg::MoveUp,
        ProfileMsg::MoveDown,
        ProfileMsg::RemoveRule,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::CommandExample => "command-example",
            Self::CommandUnterminated => "command-unterminated",
            Self::Directory => "directory",
            Self::DirectoryExample => "directory-example",
            Self::Environment => "environment",
            Self::VariableName => "variable-name",
            Self::VariableValue => "variable-value",
            Self::Theme => "theme",
            Self::WindowTheme => "window-theme",
            Self::FontFamily => "font-family",
            Self::GlobalFont => "global-font",
            Self::FontSize => "font-size",
            Self::GlobalSize => "global-size",
            Self::Points => "points",
            Self::Relative => "relative",
            Self::SizeInvalid => "size-invalid",
            Self::Colors => "colors",
            Self::AddColor => "add-color",
            Self::RemoveValue => "remove",
            Self::Add => "add",
            Self::New => "new",
            Self::NewName => "new-name",
            Self::NoProfiles => "no-profiles",
            Self::RulesHint => "rules-hint",
            Self::NoRules => "no-rules",
            Self::ConditionExample => "condition-example",
            Self::NewRule => "new-rule",
            Self::AddRule => "add-rule",
            Self::MoveUp => "move-up",
            Self::MoveDown => "move-down",
            Self::RemoveRule => "remove-rule",
        }
    }
}

/// A label of the snippet form of the settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnippetLabel {
    Name,
    Category,
    Command,
    Description,
    Tags,
    Author,
    Url,
    Mail,
    Params,
    ParamDefault,
    ParamHelp,
}

impl SnippetLabel {
    /// Every label.
    #[cfg(test)]
    pub const ALL: [SnippetLabel; 11] = [
        SnippetLabel::Name,
        SnippetLabel::Category,
        SnippetLabel::Command,
        SnippetLabel::Description,
        SnippetLabel::Tags,
        SnippetLabel::Author,
        SnippetLabel::Url,
        SnippetLabel::Mail,
        SnippetLabel::Params,
        SnippetLabel::ParamDefault,
        SnippetLabel::ParamHelp,
    ];

    fn key(self) -> &'static str {
        match self {
            SnippetLabel::Name => "name",
            SnippetLabel::Category => "category",
            SnippetLabel::Command => "command",
            SnippetLabel::Description => "description",
            SnippetLabel::Tags => "tags",
            SnippetLabel::Author => "author",
            SnippetLabel::Url => "url",
            SnippetLabel::Mail => "mail",
            SnippetLabel::Params => "params",
            SnippetLabel::ParamDefault => "param-default",
            SnippetLabel::ParamHelp => "param-help",
        }
    }
}

/// A short help of the snippet form, shown under the field it explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnippetHint {
    Name,
    Command,
    Description,
    Tags,
    /// Author, URL and e-mail: optional, they credit a shared snippet.
    Credits,
    /// The parameters found in the command.
    Params,
}

impl SnippetHint {
    /// Every hint.
    #[cfg(test)]
    pub const ALL: [SnippetHint; 6] = [
        SnippetHint::Name,
        SnippetHint::Command,
        SnippetHint::Description,
        SnippetHint::Tags,
        SnippetHint::Credits,
        SnippetHint::Params,
    ];

    fn key(self) -> &'static str {
        match self {
            SnippetHint::Name => "name",
            SnippetHint::Command => "command",
            SnippetHint::Description => "description",
            SnippetHint::Tags => "tags",
            SnippetHint::Credits => "credits",
            SnippetHint::Params => "params",
        }
    }
}

/// A translatable label. Messages carrying a value have fields.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    // The assistant panel.
    ToggleAssistant,
    AssistantExplain,
    AssistantFix,
    AssistantSuggest,
    /// The menu entry of a free question.
    AssistantAskAbout,
    AssistantTitle,
    AssistantLocal,
    AssistantRemote,
    /// Whether the provider is local is being asked.
    AssistantChecking,
    AssistantNoProvider,
    AssistantYou,
    AssistantSent,
    AssistantWillSend,
    AssistantHistory,
    /// The number of a masked secret.
    AssistantSendClear(usize),
    AssistantSecretsHint,
    /// The list of what a command adds.
    AssistantAlsoSends(String),
    AssistantImageError(ImageError),
    AssistantImageHint,
    AssistantImagesNotMasked,
    AssistantRemoveImage,
    AssistantRemoveImages,
    AssistantAddition(Addition),
    AssistantPlaceholder,
    AssistantSend,
    AssistantWaiting,
    AssistantCancelled,
    AssistantError(Failure),
    AiSettings(AiText),
    /// The button of a proposed command.
    AssistantInsert,
    AssistantExecute,
    /// The default model of a provider which names none.
    AssistantDefaultModel,
    /// Why a proposed command cannot be inserted.
    AssistantRefusal(Refusal),
    // Existing terminal actions.
    Copy,
    Paste,
    ScrollPageUp,
    ScrollPageDown,
    ScrollLineUp,
    ScrollLineDown,
    MoveTabLeft,
    MoveTabRight,
    ScrollToTop,
    ScrollToBottom,
    FontSizeIncrease,
    FontSizeDecrease,
    FontSizeReset,
    FontSizeResetAll,
    // Command blocks actions.
    PreviousBlock,
    NextBlock,
    CopyCommand,
    CopyOutput,
    ToggleFold,
    ToggleFoldAll,
    /// The action opening the search bar of a pane.
    OpenSearch,
    Hints,
    HintOpen,
    HintHelp,
    HintCheck,
    HintChecked(usize),
    HintInsert,
    /// Placeholder of the empty search field.
    SearchPlaceholder,
    /// Counter of the search bar when its query is not a valid regex.
    InvalidRegex,
    /// Zone selector of the search bar: headers and outputs.
    SearchZoneBoth,
    /// Zone selector of the search bar: the commands only.
    SearchZoneCommand,
    /// Zone selector of the search bar: the outputs only.
    SearchZoneOutput,
    /// Status selector of the search bar: every block.
    SearchStatusAll,
    /// Status selector of the search bar: the blocks that succeeded.
    SearchStatusSuccess,
    /// Status selector of the search bar: the blocks that failed.
    SearchStatusFailure,
    // Tabs and panes actions.
    NewTab,
    CloseTab,
    ClosePane,
    NextTab,
    PreviousTab,
    /// 1-based tab number.
    GoToTab(usize),
    SplitRight,
    SplitDown,
    FocusPane(Direction),
    ResizePane(Direction),
    NextPane,
    PreviousPane,
    ToggleZoom,
    ToggleBroadcastAll,
    ZoomPane,
    UnzoomPane,
    SplitVertical,
    SplitHorizontal,
    Themes,
    /// Last row of a theme menu, opening the themes that do not fit in it.
    MoreThemes,
    FoldBlock,
    UnfoldBlock,
    ToggleBookmark,
    /// Name of the action switching the structured view.
    ToggleStructuredView,
    /// Menu entry opening the structured view, with the format name.
    ShowAsFormat(String),
    ShowAsText,
    /// Entries of the menu of a structured view.
    CopyValue,
    CopyRow,
    CopySubtree,
    CopyPath,
    CopyAll,
    CopyAllShown,
    CopyAllData,
    ExportData,
    ExportShown,
    ExportAllData,
    /// Label of an open structured view, going back to the text.
    StructuredText,
    /// Name of the column aligned format.
    StructuredTable,
    /// Label of the filter line of a structured view.
    StructuredFilter,
    /// Tooltip of the label of a large output.
    StructuredSlow,
    NameBookmark,
    PreviousBookmark,
    NextBookmark,
    ListBookmarks,
    CreateTrigger,
    BookmarkBlock,
    RemoveBookmark,
    CommandPalette,
    /// The action inserting a snippet.
    InsertSnippet,
    /// Hint of the search field of the palette showing only the snippets.
    SnippetsPlaceholder,
    /// Hint of the search field of the list of bookmarks.
    BookmarksPlaceholder,
    /// Hint of the search field of the list asking what to open at launch.
    StartupPlaceholder,
    /// Entry of that list reopening the last session.
    RestoreLastSession,
    /// Entry of that list keeping the window with one pane.
    EmptyWindow,
    /// Right of a layout in that list.
    LayoutTag,
    /// Entry of the default layout choice that sets none.
    NoLayout,
    /// Reminder of the keys of the popup filling a snippet in place.
    SnippetPopupKeys,
    /// Right of a snippet of the palette: it comes from the global folder.
    SnippetGlobal,
    /// Button adding a folder of snippets to the list.
    Add,
    /// Button removing a folder of snippets from the list.
    Remove,
    /// Location of the snippet selector: the global folder of snippets.
    SnippetsGlobalRoot,
    /// Location of the snippet selector: the snippets of a project, named by its folder.
    SnippetsProjectRoot(String),
    /// Button opening the field that adds a location of snippets.
    SnippetsAddFolder,
    /// What the field adding a folder accepts.
    SnippetsAddFolderHint,
    /// The typed folder does not exist.
    SnippetsFolderMissing,
    /// Button creating `.graphene/snippets` in the current folder.
    SnippetsCreateProjectDir,
    /// Button creating a category (a folder) in the snippet tree.
    SnippetsNewCategory,
    /// Button creating a category inside a category.
    SnippetsSubcategory,
    /// Button adding a snippet to a category or to the root.
    SnippetsNewSnippet,
    /// Name of the root of a location: snippets that are in no category.
    SnippetsNoCategory,
    /// Hint of the search field of the snippet tree.
    SnippetsSearch,
    /// Button moving a category into another one.
    SnippetsMove,
    /// Title of the block listing what is wrong in the files of a location.
    SnippetsWarnings,
    /// Title of the folded optional fields of the snippet form.
    SnippetsAdvanced,
    /// A category or snippet name is empty or has a slash.
    SnippetsNameInvalid,
    /// A category or snippet name is already used.
    SnippetsNameTaken,
    /// Confirmation of the deletion of a category or a snippet.
    SnippetsConfirmDelete(String),
    /// Shown under a root that holds nothing.
    SnippetsEmpty,
    /// Label of the snippet form.
    SnippetLabel(SnippetLabel),
    /// A label of the profile and rule editors.
    ProfileEditor(ProfileMsg),
    LayoutEditor(LayoutMsg),
    ConfirmDeleteLayout(String),
    /// Asks to confirm the deletion of the profile of this name.
    ConfirmDeleteProfile(String),
    /// Why a profile name is refused.
    ProfileNameError(NameError),
    /// Short help under a field of the snippet form.
    SnippetHint(SnippetHint),
    /// Button saving the snippet form.
    SnippetSave,
    /// Button opening a snippet in the form.
    Edit,
    /// Under the parameters of the snippet form: where they come from.
    SnippetParamsHint,
    /// A snippet is ignored: an earlier file defines the name.
    SnippetNoticeDuplicate(String),
    /// A declared parameter the command does not use.
    SnippetNoticeUnused {
        snippet: String,
        param: String,
    },
    EqualisePanes,
    DetachPane,
    /// The rename action, the tab menu entry and the heading of the rename box.
    RenameTab,
    /// Heading of the box naming the layout the window is saved as.
    SaveAsLayout,
    /// Name of what opens a layout or a pane of a profile.
    Launch(Launch),
    /// The default profile in the menu of the new tab button.
    DefaultProfileEntry(String),
    /// Heading of the shortcuts of the layouts and the profiles.
    LayoutsAndProfiles,
    /// Question before a layout of the same name is replaced.
    ReplaceLayoutTitle(String),
    ReplaceLayoutMessage,
    /// The settings action.
    OpenSettings,
    Quit,
    QuitQuickTerminal,
    /// The restart action of the palette.
    RestartGraphene,
    /// The help action, opening or closing the help panel.
    ToggleHelp,
    /// Button of the help panel going back to the page seen before.
    HelpBack,
    /// Button of the help panel going forward again.
    HelpForward,
    /// Link of the help panel opening the page shown in the browser.
    HelpOnline,
    /// Hint of the search field of the help panel.
    HelpSearch,
    /// The search of the help panel found nothing.
    HelpNoResults,
    /// Link opening the help panel on the topic of what it follows.
    HelpLearnMore,
    /// Tooltip of the button of the help panel switching it to its light shade.
    HelpLightTheme,
    /// Tooltip of the button of the help panel switching it to its dark shade.
    HelpDarkTheme,
    /// Tooltip of the button emptying the search field of the help panel.
    HelpClearSearch,
    /// Count of the sections the search of the help panel found.
    HelpResults(usize),
    /// The action showing the cheat sheet of the shortcuts, and its title.
    ShowShortcuts,
    /// The action opening the help panel on the welcome page.
    ShowWelcome,
    /// What the cheat sheet of the shortcuts shows, under its title.
    HelpShortcutsIntro,
    /// Hint of the field filtering the cheat sheet of the shortcuts.
    HelpFilterShortcuts,
    /// Button of the cheat sheet opening the shortcuts section of the settings.
    HelpEditShortcuts,
    /// An action of the cheat sheet without shortcut.
    HelpNoShortcut,
    /// Between two shortcuts of one action in the cheat sheet.
    HelpOr,
    /// Link of the cheat sheet to the page of the guide on the shortcuts.
    HelpShortcutsGuide,
    /// Name of a group of the cheat sheet whose keys cannot be changed.
    HelpSheetGroup(FixedGroup),
    /// What keys of the prompt or of the palette do, in the cheat sheet.
    HelpSheetKey(SheetKey),
    /// What an action does, under its name in the command palette.
    ActionDescription(Action),
    /// Foot of the command palette, after the `F1` key: it opens the help.
    PaletteHelp,
    ModeResize,
    ModePanes,
    ModeTabs,
    ModeScroll,
    /// What a key switching to the mode of that title runs.
    SwitchToMode(String),
    /// The palette entry entering the mode of that title.
    EnterMode(String),
    ExitMode,
    /// Title of the modes list of the keyboard section.
    ModesTitle,
    ModesHint,
    NewMode,
    /// Label of the field naming a mode.
    ModeName,
    ModeShortcut,
    ModeNameError(NameError),
    /// Checkbox of a key of a mode: the mode is left once it ran.
    LeaveAfter,
    /// Choice of what a new key of a mode runs.
    AddModeKey,
    ConfirmDeleteMode(String),
    Restore,
    /// The small label above the title of a contextual tip.
    TipBadge,
    /// Title of a contextual tip.
    TipTitle(Tip),
    /// Text of a contextual tip, under its title.
    TipText(Tip),
    /// Before the keys of the command palette, in a tip, for an action without a
    /// shortcut of its own: the palette finds it.
    TipViaPalette,
    /// Toast saying that control characters were removed from a paste.
    PasteCleaned,
    /// Toast saying that a program wrote the clipboard.
    ProgramCopied,
    /// Toast saying that a program was not let write the clipboard.
    ProgramCopyRefused,
    /// Toast saying that the copy the user allowed is done.
    Copied,
    /// Title of the version log page of the help panel, and the entry of its menu.
    WhatsNewTitle,
    /// Title of the version log page after an update: the version seen last.
    WhatsNewSince(String),
    /// Link of the version log page to the whole history.
    WhatsNewAll,
    /// Title of a group of changes of the version log.
    ChangeGroup(ChangeType),
    /// A folded group of fixes of the version log: how many it holds.
    FixesCount(usize),
    /// Sidebar entry of the settings tab.
    Section(SettingsSection),
    /// Title of a group of sections in the sidebar of the settings tab.
    SidebarGroup(SidebarGroup),
    /// Title of a group of settings fields.
    SettingsGroup(SettingsGroup),
    /// Label of a settings field.
    Field(SettingsField),
    /// Line under a settings field: what it does and its default.
    FieldHint(SettingsField),
    /// Font family choice that leaves `font.family` empty.
    SystemMonospace,
    /// Screen choice under the mouse cursor (`quick_terminal.screen = "active"`).
    ActiveScreen,
    /// Primary screen choice (`quick_terminal.screen = "primary"`).
    PrimaryScreen,
    /// Profile choice that leaves `profiles.default` empty.
    NoProfile,
    /// Heading of the unknown keys of the file.
    UnknownKeys,
    /// An unknown key of the file and its 1-based line.
    KeyAtLine {
        key: String,
        line: usize,
    },
    /// Note shown when the file cannot be parsed and the settings are disabled.
    FixFileByHand,
    /// Why the quick terminal section is disabled under Wayland.
    QuickTerminalUnavailableOnWayland,
    /// Why the other quick terminal settings are disabled while it is turned off, and
    /// when turning it on applies.
    QuickTerminalDisabled,
    /// An error writing the file, as written.
    CannotSave(String),
    /// A number field holds text that is not a number.
    /// The entry of an effect list for a user shader.
    EffectFile,
    NotAShaderFile,
    /// Link of the effects section to the guide.
    EffectsGuide,
    NotANumber,
    /// An integer field holds a fractional number.
    NotAWholeNumber,
    /// A number field is below its minimum.
    AtLeast(f64),
    /// A number field is above its maximum.
    AtMost(f64),
    /// A duration below a minute, in seconds (`42 s`).
    DurationSeconds(u64),
    /// A duration below an hour, in minutes and seconds (`2 min 13 s`).
    DurationMinutes {
        minutes: u64,
        seconds: u64,
    },
    /// A longer duration, in hours and minutes (`1 h 5 min`).
    DurationHours {
        hours: u64,
        minutes: u64,
    },
    /// Status of an exported command that succeeded.
    ExportSucceeded,
    /// Status of an exported command that failed, by its exit code.
    ExportFailed(i32),
    /// The action opening the export window, and its menu entry.
    ExportBlock,
    /// Title of the export window, by the number of blocks.
    ExportTitle(usize),
    ExportFormat(Format),
    /// Why there is no picture: over the `max` pixels of the graphics card.
    ExportTooLarge(u32),
    ExportPictureFailed(String),
    ExportCopyFailed(String),
    /// Button of the export window saving to a file.
    ExportSave,
    ExportSaveFailed(String),
    /// Button setting the shortcut of an empty shortcut field.
    AddShortcut,
    /// Tooltip of the button adding a shortcut to an action.
    AddShortcutHint,
    /// Button capturing a new shortcut in place of the current one.
    ChangeShortcut,
    /// Tooltip of the button removing a shortcut.
    RemoveShortcut,
    /// An action without shortcut.
    NoShortcut,
    /// Shown while the next key press is captured as a shortcut.
    PressShortcut,
    PressKeys,
    /// A captured shortcut (its key names) is bound to this other action (its label).
    AlreadyUsedBy {
        shortcut: String,
        action: String,
    },
    /// A captured shortcut (its key names) overlaps the sequence `other`: one starts
    /// the other.
    SequenceConflict {
        shortcut: String,
        other: String,
    },
    /// Button binding a captured shortcut over the other action.
    Replace,
    /// Hint of the field filtering the shortcuts list by action name.
    FilterActions,
    /// No action name contains the filter text.
    NoActionMatches,
    /// Button capturing a shortcut to find the actions bound to it.
    SearchShortcut,
    /// No action is bound to the shortcut searched for.
    NoActionForShortcut,
    /// Name of a group of actions in the shortcuts list.
    ActionGroup(ActionGroup),
    /// Heading of a group of actions: its name and the count of its shortcuts.
    ActionGroupCount {
        group: ActionGroup,
        count: usize,
    },
    /// Button unfolding every group of the shortcuts list.
    /// Title of the shortcuts list, under the keyboard settings.
    ShortcutsTitle,
    UnfoldAll,
    /// Button folding every group of the shortcuts list.
    FoldAll,
    // Theme editor of the settings tab.
    /// Heading of the theme editor block.
    ThemeEditor,
    /// What the theme editor is for, under its heading.
    ThemeEditorIntro,
    /// How to change a color, above the colors.
    ThemeColorsHint,
    /// A typed color code is not `#rrggbb`.
    InvalidHexColor,
    /// Button opening the user themes folder.
    OpenThemesFolder,
    /// Label of the theme editor's theme selector.
    EditedTheme,
    /// Button copying the edited theme to a new user theme.
    Duplicate,
    /// Button renaming the edited user theme.
    Rename,
    /// Button deleting the edited user theme.
    Delete,
    /// Label of the name field of a copy or a rename.
    NewThemeName,
    /// Button confirming the name of a copy or a rename.
    Confirm,
    /// Confirmation of the deletion of this theme.
    ConfirmDeleteTheme(String),
    /// Hint shown for a built-in theme, which cannot be changed.
    BuiltInTheme,
    /// Checkbox leaving the selection foreground empty.
    KeepTextColor,
    /// Heading of a group of colors.
    ThemeColorGroup(ColorGroup),
    /// Label of a theme color.
    ThemeColor(ColorKey),
    /// Why a theme name is refused.
    ThemeNameError(NameError),
    /// Hint shown in the command palette's empty search field.
    PalettePlaceholder,
    // Secret command palette entries.
    SecretAnswer,
    SecretAuthor,
    SecretGraphene,
    // Command palette entries for open tabs and panes (1-based numbers).
    TabEntry {
        tab: usize,
        title: String,
    },
    PaneEntry {
        tab: usize,
        pane: usize,
        title: String,
    },
    // Close confirmation dialog.
    ConfirmCloseTitle(CloseTarget),
    /// Foreground programs still running, at least one.
    ProgramsRunning(Vec<String>),
    Close,
    Cancel,
    /// Closes the window, its programs left running in the background.
    KeepInBackground,
    /// Closes the window and stops its programs.
    StopAll,
    /// The box that makes the answer the `window.on_close` setting.
    DontAskAgain,
    // Dialog asking before a paste which may run lines at once.
    /// Title, counting the lines of the text.
    PasteDialogTitle(usize),
    PasteDialogMessage,
    /// The dialog showing the text a program asks to put in the clipboard.
    ClipboardDialogTitle,
    ClipboardDialogMessage,
    // Dialog asking before addresses a program chose are opened.
    /// Title, counting the addresses.
    OpenLinksDialogTitle(usize),
    OpenLinksDialogMessage,
    /// The lines a preview leaves out.
    PreviewMoreLines(usize),
    // Dialog asking how to integrate the shell of an `ssh` host.
    /// Title, naming the `user@host`.
    SshDialogTitle(String),
    /// The `user@host` the request comes from, under the title.
    SshDialogOrigin(String),
    SshDialogMessage,
    SshKeepCache,
    SshNoTrace,
    SshDisable,
    SshHostPlaceholder,
    SshHostAdd,
    SshHostNew,
    SshHostRemove,
    SshHostsEmpty,
    SshHostsHint,
    OpenRulesHint,
    OpenRulesEmpty,
    OpenRuleExtensions,
    OpenRuleCommand,
    OpenRuleMode,
    OpenRuleAdd,
    OpenRuleRemove,
    OpenRuleNeedsExtensions,
    OpenRuleNeedsCommand,
    OpenRuleOpenQuote,
    HintPatternsHint,
    HintPatternsEmpty,
    HintPatternName,
    HintPatternRegex,
    HintPatternAdd,
    /// Name of a built-in trigger.
    TriggerPreset(TriggerPreset),
    /// What a built-in trigger looks for, under its switch in the settings.
    TriggerPresetDescription(TriggerPreset),
    /// What a match of a trigger does, in the settings.
    TriggerHighlightsMatch(TriggerColor),
    TriggerHighlightsLine(TriggerColor),
    TriggerNotifies,
    TriggerBookmarks,
    TriggerDoesNothing,
    TriggersEmpty,
    TriggersGuide,
    ConfirmDeleteTrigger(String),
    TriggerAdd,
    TriggerEdit,
    TriggerCustomize,
    TriggerEditorNew,
    TriggerEditorExisting,
    TriggerName,
    TriggerPattern,
    TriggerRegex,
    TriggerCaseSensitive,
    TriggerInvalidRegex,
    TriggerHighlight,
    TriggerHighlightMode(HighlightMode),
    TriggerColor(TriggerColor),
    TriggerNotify,
    TriggerBookmark,
    TriggerSave,
    TriggerPreviewTitle,
    TriggerPreviewCount {
        count: usize,
        capped: bool,
    },
    TriggerPreviewNone,
    HintPatternRemove,
    HintPatternNeedsName,
    HintPatternNeedsRegex,
    HintPatternInvalid,
    HintPatternMatchesEmpty,
    /// Banner of an `ssh` host without command blocks. `reason` is the code sent by the
    /// bootstrap script, `detail` its argument (the shell name).
    SshUnsupported {
        host: String,
        reason: String,
        detail: String,
    },
    // Card of a tmux control pane.
    /// Its title: the name of the session.
    TmuxSession(String),
    /// Its title until tmux answers.
    TmuxConnecting,
    TmuxHost,
    TmuxWindows,
    TmuxHint,
    TmuxDetach,
    TmuxDetaching,
    TmuxForceExit,
    /// Banner of a tmux too old for its control mode: its version, `None` when it is
    /// unreadable.
    TmuxTooOld(Option<String>),
    /// Banner of a snippet or a hint not inserted: the part of it showing its hidden
    /// characters.
    HiddenCharactersRefused(String),
    /// Tooltip of a tmux tab.
    TmuxTab {
        session: String,
        host: String,
    },
    /// Written in a pane of tmux where `tmux -CC` is started again.
    TmuxNested,
    // Icon of the windows kept in the background.
    /// Entry of the menu of the icon, and action of its notification: opens Graphene,
    /// which takes the detached windows back.
    Reopen,
    /// Tooltip of the icon and body of its notification: the detached windows, at least
    /// one.
    WindowsInBackground(usize),
    // Update banner.
    /// A newer release, by its tag.
    UpdateAvailable(String),
    OpenRelease,
    IgnoreVersion,
    // Banner of a newer version installed while Graphene runs.
    /// The installed version.
    VersionInstalled(String),
    /// Restarts Graphene, from the banner and its confirmation dialog.
    Restart,
    // Banner of a window that runs its programs itself.
    LocalPrograms,
    /// Same, because the runtime folder `dir` is refused.
    LocalProgramsRefused {
        dir: String,
        reason: NotPrivateReason,
    },
    // Command blocks.
    /// Summary of a folded block: its hidden output rows.
    LinesHidden(usize),
    // Desktop notifications.
    /// Title of the notification of a command that succeeded, or whose status is
    /// unknown.
    CommandFinished,
    /// Title of the notification of a command that failed, by its exit code.
    CommandFailed(i32),
    /// Body of the notification of a bell.
    Bell,
    /// Action of a notification: shows the pane that raised it.
    ShowPane,
    // `-E`.
    /// Shown in the pane once its program ended: how, and that a key closes it.
    ProgramExited(Exit),
    // Configuration errors.
    /// What is wrong with a configuration file.
    Config(ConfigMsg),
    /// The first configuration error, as written, followed by the count of the others.
    MoreConfigErrors {
        first: String,
        more: usize,
    },
    /// Banner of unknown keys only: the first error, as written, followed by what becomes
    /// of the key.
    ConfigKeyIgnored(String),
    /// Action of that banner: opens the settings.
    ViewSettings,
    // Settings lists.
    /// An entry of a choice list of the settings, for the value it writes.
    Choice(ChoiceMsg),
}

/// A value of a choice list of the settings, shown by its label rather than by the
/// value written to the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChoiceMsg {
    /// A language is shown by its name in itself, the same in every language; `auto`
    /// is translated.
    Language(Language),
    CursorShape(CursorShape),
    TabPosition(TabPosition),
    StartupMode(StartupMode),
    WindowStartup(WindowStartup),
    UpdateInterval(UpdateInterval),
    QuickTerminalEdge(QuickTerminalEdge),
    OnClose(OnClose),
    ProgramWrite(ProgramWrite),
    SshMode(SshMode),
    OpenMode(OpenMode),
    /// A built-in effect, `None` for no effect.
    Effect(Option<BuiltinEffect>),
    WindowScope(WindowScope),
    AiProviderType(AiProviderType),
    AiPreview(AiPreview),
    AiAuth(AiAuth),
}

macro_rules! choice_from {
    ($($kind:ident),*) => {
        $(impl From<$kind> for ChoiceMsg {
            fn from(value: $kind) -> Self {
                ChoiceMsg::$kind(value)
            }
        })*
    };
}
choice_from!(
    Language,
    CursorShape,
    TabPosition,
    StartupMode,
    WindowStartup,
    UpdateInterval,
    QuickTerminalEdge,
    OnClose,
    ProgramWrite,
    SshMode,
    OpenMode,
    WindowScope,
    AiProviderType,
    AiPreview,
    AiAuth
);

/// Every language, in [`Lang`] order.
pub const LANGS: [Lang; 7] = [
    Lang::EnUs,
    Lang::EnGb,
    Lang::Fr,
    Lang::FrCa,
    Lang::Es,
    Lang::De,
    Lang::It,
];

impl Lang {
    /// Fluent source of the language, embedded in the binary.
    fn source(self) -> &'static str {
        match self {
            Lang::EnUs => include_str!("../i18n/en-US.ftl"),
            Lang::EnGb => include_str!("../i18n/en-GB.ftl"),
            Lang::Fr => include_str!("../i18n/fr.ftl"),
            Lang::FrCa => include_str!("../i18n/fr-CA.ftl"),
            Lang::Es => include_str!("../i18n/es.ftl"),
            Lang::De => include_str!("../i18n/de.ftl"),
            Lang::It => include_str!("../i18n/it.ftl"),
        }
    }

    /// Languages searched for a text, in order: this one, its parent, then English
    /// (United States).
    fn fallbacks(self) -> impl Iterator<Item = Lang> {
        let parent = self.parent();
        let reference = (self != Lang::EnUs && parent != Some(Lang::EnUs)).then_some(Lang::EnUs);
        [Some(self), parent, reference].into_iter().flatten()
    }
}

type Bundle = FluentBundle<FluentResource>;

/// The bundle of every language, in [`Lang`] order, parsed on first use. The
/// concurrent bundle is `Sync`: notifications are formatted on another thread.
static BUNDLES: LazyLock<[Bundle; LANGS.len()]> = LazyLock::new(|| LANGS.map(bundle));

/// Bundle of `lang`, from its embedded file. A file that does not parse panics: the
/// tests parse every file, so it cannot ship.
fn bundle(lang: Lang) -> Bundle {
    let tag = lang.tag();
    #[expect(
        clippy::expect_used,
        reason = "the tags are constants, all parsed by the tests"
    )]
    let id: LanguageIdentifier = tag.parse().expect("valid language tag");
    let resource = FluentResource::try_new(lang.source().to_owned())
        .unwrap_or_else(|(_, errors)| panic!("i18n/{tag}.ftl: {errors:?}"));
    let names = FluentResource::try_new(LANGUAGE_NAMES.to_owned())
        .unwrap_or_else(|(_, errors)| panic!("i18n/languages.ftl: {errors:?}"));
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // No RTL in the interface, and the isolation marks would show in the grid font.
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(format_fluent_number));
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("i18n/{tag}.ftl: {errors:?}"));
    // An identifier of the file that is also a language name fails here.
    bundle
        .add_resource(names)
        .unwrap_or_else(|errors| panic!("i18n/languages.ftl in {tag}: {errors:?}"));
    bundle
}

/// The name of every language in itself, shared by every bundle: a language reads the
/// same whatever the language of the interface.
const LANGUAGE_NAMES: &str = include_str!("../i18n/languages.ftl");

/// Formatter of the Fluent numbers: each [`FluentValue::Number`] is written in the
/// locale of its bundle, with the formatter kept by the bundle's memoizer. The
/// selection of a plural still reads the raw number; other values keep Fluent's text.
fn format_fluent_number(value: &FluentValue, intls: &IntlLangMemoizer) -> Option<String> {
    let FluentValue::Number(number) = value else {
        return None;
    };
    // Fluent's text keeps the minimum fraction digits of the number.
    let decimal: Decimal = number.as_string().parse().ok()?;
    intls
        .with_try_get_threadsafe::<NumberFormatter, _, _>((), |formatter| {
            formatter.0.format_to_string(&decimal)
        })
        .ok()
}

/// Decimal formatter of a bundle's locale, built once by its memoizer.
struct NumberFormatter(DecimalFormatter);

impl Memoizable for NumberFormatter {
    type Args = ();
    type Error = ();

    fn construct(lang: LanguageIdentifier, (): ()) -> Result<Self, ()> {
        let locale: Locale = lang.to_string().parse().map_err(|_| ())?;
        DecimalFormatter::try_new(locale.into(), Default::default())
            .map(NumberFormatter)
            .map_err(|_| ())
    }
}

impl Lang {
    /// ICU locale of the language, from its [tag](Lang::tag).
    #[expect(
        clippy::expect_used,
        reason = "the tags are constants, all parsed by the tests"
    )]
    fn locale(self) -> Locale {
        self.tag().parse().expect("valid language tag")
    }
}

/// How a language writes numbers, from the formatting of a known number.
struct NumberSymbols {
    formatter: DecimalFormatter,
    /// Between the integer part and the fraction (`.` in English, `,` in French).
    decimal: String,
    /// Between the groups of three digits (`,` in English, a narrow space in French).
    group: String,
}

impl NumberSymbols {
    #[expect(
        clippy::expect_used,
        reason = "the ICU data is embedded, and the tests format numbers in every language"
    )]
    fn new(lang: Lang) -> Self {
        let formatter = DecimalFormatter::try_new(lang.locale().into(), Default::default())
            .expect("decimal data of every language");
        // Seven digits: some languages only group numbers of five digits or more.
        let sample = formatter.format_to_string(&"1234567.8".parse().expect("valid decimal"));
        let between = |before: char, after: char| -> String {
            let start = sample.find(before).expect("digit in the sample") + before.len_utf8();
            let end = sample[start..].find(after).expect("digit in the sample") + start;
            sample[start..end].to_owned()
        };
        Self {
            decimal: between('7', '8'),
            group: between('1', '2'),
            formatter,
        }
    }
}

/// The number symbols of every language, in [`Lang`] order, built on first use.
static NUMBER_SYMBOLS: LazyLock<[NumberSymbols; LANGS.len()]> =
    LazyLock::new(|| LANGS.map(NumberSymbols::new));

/// `number` as `lang` writes it: `1,234.5` in English, `1 234,5` in French. It keeps
/// the shortest digits that read back as `number`.
pub fn format_number(lang: Lang, number: f64) -> String {
    let symbols = &NUMBER_SYMBOLS[lang as usize];
    match number.to_string().parse::<Decimal>() {
        Ok(decimal) => symbols.formatter.format_to_string(&decimal),
        // Infinite or NaN: no localized form.
        Err(_) => number.to_string(),
    }
}

/// A number typed in `lang`: the decimal separator of the language or a point, and
/// the group separator of the language ignored (any space when it is a space). A
/// point that groups the digits in the language is a group separator, not a decimal
/// one. `None` when the text is not a number.
pub fn parse_number(lang: Lang, text: &str) -> Option<f64> {
    let symbols = &NUMBER_SYMBOLS[lang as usize];
    let group_is_space = symbols.group.chars().all(char::is_whitespace);
    let mut digits = text.trim().to_owned();
    if group_is_space {
        digits.retain(|c| !c.is_whitespace());
    } else {
        digits = digits.replace(&symbols.group, "");
    }
    let digits = digits
        .replace(&symbols.decimal, ".")
        .replace('\u{2212}', "-");
    digits.parse().ok()
}

/// Date and time formatter of each language, in [`Lang`] order, built on first use.
/// The Gregorian calendar is the one of every language of the interface, and fixing
/// it leaves out the data of the others.
#[cfg_attr(not(test), expect(dead_code, reason = "no date is shown yet"))]
#[expect(
    clippy::expect_used,
    reason = "the ICU data is embedded, and the tests format dates in every language"
)]
static DATETIME_FORMATTERS: LazyLock<
    [FixedCalendarDateTimeFormatter<Gregorian, YMDT>; LANGS.len()],
> = LazyLock::new(|| {
    LANGS.map(|lang| {
        FixedCalendarDateTimeFormatter::try_new(lang.locale().into(), YMD::medium().with_time_hm())
            .expect("date data of every language")
    })
});

/// `datetime` as `lang` writes it, with the date in medium length and the time in
/// hours and minutes: `Jan 15, 2025, 4:09 PM` in English, `15 janv. 2025, 16:09` in
/// French.
#[cfg_attr(not(test), expect(dead_code, reason = "no date is shown yet"))]
pub fn format_datetime(lang: Lang, datetime: &DateTime<Gregorian>) -> String {
    DATETIME_FORMATTERS[lang as usize]
        .format(datetime)
        .to_string()
}

/// Date formatter of each language, in [`Lang`] order, built on first use.
#[expect(
    clippy::expect_used,
    reason = "the ICU data is embedded, and the tests format dates in every language"
)]
static DATE_FORMATTERS: LazyLock<[FixedCalendarDateTimeFormatter<Gregorian, YMD>; LANGS.len()]> =
    LazyLock::new(|| {
        LANGS.map(|lang| {
            FixedCalendarDateTimeFormatter::try_new(lang.locale().into(), YMD::medium())
                .expect("date data of every language")
        })
    });

/// `date`, written `YYYY-MM-DD`, as `lang` writes it, in medium length: `Jan 15, 2025`
/// in English, `15 janv. 2025` in French. A text that is not a date is given back as
/// it is.
pub fn format_date(lang: Lang, date: &str) -> String {
    let mut parts = date.split('-');
    let parsed = (|| {
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Date::try_new_gregorian(year, month, day).ok()
    })();
    match parsed {
        Some(date) => DATE_FORMATTERS[lang as usize].format(&date).to_string(),
        None => date.to_owned(),
    }
}

/// Text of the message `id` with `args` in `bundle`, and the formatting errors.
/// `None` when the bundle has no such message.
fn format(bundle: &Bundle, id: &str, args: &FluentArgs) -> Option<(String, Vec<FluentError>)> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle
        .format_pattern(pattern, Some(args), &mut errors)
        .into_owned();
    Some((text, errors))
}

/// A text shown in the interface. It is built only by [`text`], from a translated
/// message, by [`UiText::user`], for content that is not a text of the application,
/// or by [`UiText::symbol`]: a string literal does not become a label by mistake.
///
/// It reads as a `str` ([`Deref`](std::ops::Deref), [`Display`](std::fmt::Display))
/// and turns back into a `String`, but no `String` turns into it.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UiText(String);

impl UiText {
    /// Content that is not a text of the application, shown as is: a tab title, a
    /// program, theme or font name, a command, a path, an error from the system.
    pub fn user(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// A symbol written the same in every language, such as `×`.
    pub fn symbol(symbol: &'static str) -> Self {
        Self(symbol.to_owned())
    }

    /// This text after `prefix`, content that is not a text of the application either,
    /// such as a file name and a line number.
    pub fn after(self, prefix: impl Into<String>) -> Self {
        let mut text = prefix.into();
        text.push_str(&self.0);
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::ops::Deref for UiText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for UiText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for UiText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<UiText> for String {
    fn from(text: UiText) -> Self {
        text.0
    }
}

impl PartialEq<str> for UiText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for UiText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for UiText {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

/// Text of `msg` in `lang`, or in the first of its [fallbacks](Lang::fallbacks) that
/// defines it.
pub fn text(lang: Lang, msg: &Msg) -> UiText {
    let (id, args) = fluent(msg);
    let found = lang.fallbacks().find_map(|lang| {
        format(&BUNDLES[lang as usize], id, &args).map(|formatted| (lang, formatted))
    });
    match found {
        Some((lang, (text, errors))) => {
            if !errors.is_empty() {
                log::warn!("i18n: {id} in {}: {errors:?}", lang.tag());
            }
            UiText(text)
        }
        // The tests check that every message exists in every base language.
        None => UiText(id.to_owned()),
    }
}

/// Fluent identifier and arguments of a request of the assistant that failed.
fn assistant_error<'a>(failure: &'a Failure, args: &mut FluentArgs<'a>) -> &'static str {
    match failure {
        Failure::MissingKey | Failure::Keychain(KeychainError::Missing) => {
            "assistant-error-missing-key"
        }
        Failure::MissingVariable(name) => {
            args.set("name", name.as_str());
            "assistant-error-missing-variable"
        }
        Failure::Keychain(KeychainError::Unavailable) => "assistant-error-keychain-unavailable",
        Failure::Keychain(KeychainError::Locked) => "assistant-error-keychain-locked",
        Failure::Keychain(KeychainError::Failed(detail)) => {
            args.set("detail", detail.as_str());
            "assistant-error-keychain"
        }
        Failure::Network(detail) => {
            args.set("detail", detail.as_str());
            "assistant-error-network"
        }
        Failure::Redirected => "assistant-error-redirected",
        Failure::Status { code, detail } => {
            // As text: a status code takes no thousands separator.
            args.set("code", code.to_string());
            args.set("detail", detail.as_str());
            "assistant-error-status"
        }
        Failure::Server(detail) => {
            args.set("detail", detail.as_str());
            "assistant-error-server"
        }
        Failure::Interrupted => "assistant-error-interrupted",
        Failure::Refused => "assistant-error-refused",
        Failure::Truncated => "assistant-error-truncated",
        Failure::NoModelList => "assistant-error-no-model-list",
        Failure::MissingHeader(name) => {
            args.set("name", name.as_str());
            "assistant-error-missing-header"
        }
        Failure::NotFound(name) => {
            args.set("name", name.as_str());
            "assistant-error-not-found"
        }
        Failure::OldVersion { found, needed } => {
            args.set("found", found.as_str());
            args.set("needed", needed.as_str());
            "assistant-error-old-version"
        }
        Failure::Unrestricted => "assistant-error-unrestricted",
        Failure::Unsupported => "assistant-error-unsupported",
        Failure::Command(detail) => {
            args.set("detail", detail.as_str());
            "assistant-error-command"
        }
    }
}

/// Fluent identifier of `msg` and its arguments. Exhaustive: a new [`Msg`] variant
/// fails to compile here until it gets an identifier, and the tests then require it
/// in the file of every language.
#[expect(clippy::too_many_lines, reason = "one arm per message")]
fn fluent(msg: &Msg) -> (&'static str, FluentArgs<'_>) {
    let mut args = FluentArgs::new();
    let id = match msg {
        Msg::ToggleAssistant => "toggle-assistant",
        Msg::AssistantExplain => "assistant-explain",
        Msg::AssistantFix => "assistant-fix",
        Msg::AssistantSuggest => "assistant-suggest",
        Msg::AssistantAskAbout => "assistant-ask-about",
        Msg::AssistantTitle => "assistant-title",
        Msg::AssistantLocal => "assistant-local",
        Msg::AssistantRemote => "assistant-remote",
        Msg::AssistantChecking => "assistant-checking",
        Msg::AssistantNoProvider => "assistant-no-provider",
        Msg::AssistantYou => "assistant-you",
        Msg::AssistantSent => "assistant-sent",
        Msg::AssistantWillSend => "assistant-will-send",
        Msg::AssistantHistory => "assistant-history",
        Msg::AssistantSendClear(number) => {
            args.set("number", *number);
            "assistant-send-clear"
        }
        Msg::AssistantSecretsHint => "assistant-secrets-hint",
        Msg::AssistantImageError(error) => match error {
            ImageError::NotAccepted => "assistant-image-not-accepted",
            ImageError::TooMany => "assistant-image-too-many",
            ImageError::TooLarge => "assistant-image-too-large",
            ImageError::Unreadable => "assistant-image-unreadable",
        },
        Msg::AssistantImageHint => "assistant-image-hint",
        Msg::AssistantImagesNotMasked => "assistant-images-not-masked",
        Msg::AssistantRemoveImage => "assistant-remove-image",
        Msg::AssistantRemoveImages => "assistant-remove-images",
        Msg::AssistantAlsoSends(list) => {
            args.set("list", list.as_str());
            "assistant-also-sends"
        }
        Msg::AssistantAddition(addition) => match addition {
            Addition::AccountEmail => "assistant-addition-email",
            Addition::WorkingDirectory => "assistant-addition-directory",
            Addition::System => "assistant-addition-system",
            Addition::Shell => "assistant-addition-shell",
            Addition::Model => "assistant-addition-model",
            Addition::Date => "assistant-addition-date",
            Addition::CodexInstructions => "assistant-addition-codex",
        },
        Msg::AssistantPlaceholder => "assistant-placeholder",
        Msg::AssistantSend => "assistant-send",
        Msg::AssistantWaiting => "assistant-waiting",
        Msg::AssistantCancelled => "assistant-cancelled",
        Msg::AssistantError(failure) => assistant_error(failure, &mut args),
        Msg::AiSettings(text) => ai_key(*text),
        Msg::AssistantInsert => "assistant-insert",
        Msg::AssistantExecute => "assistant-execute",
        Msg::AssistantDefaultModel => "assistant-default-model",
        Msg::AssistantRefusal(refusal) => match refusal {
            Refusal::HiddenCharacter => "assistant-insert-hidden-character",
            Refusal::NotAtPrompt => "assistant-insert-not-at-prompt",
            Refusal::ControlCharacter => "assistant-insert-control-character",
            Refusal::SeveralLines => "assistant-insert-several-lines",
            Refusal::CannotKeepLine => "assistant-execute-cannot-keep-line",
        },
        Msg::Copy => "copy",
        Msg::CreateTrigger => "create-trigger",
        Msg::Paste => "paste",
        Msg::ScrollPageUp => "scroll-page-up",
        Msg::ScrollPageDown => "scroll-page-down",
        Msg::ScrollLineUp => "scroll-line-up",
        Msg::ScrollLineDown => "scroll-line-down",
        Msg::MoveTabLeft => "move-tab-left",
        Msg::MoveTabRight => "move-tab-right",
        Msg::ScrollToTop => "scroll-to-top",
        Msg::ScrollToBottom => "scroll-to-bottom",
        Msg::FontSizeIncrease => "font-size-increase",
        Msg::FontSizeDecrease => "font-size-decrease",
        Msg::FontSizeReset => "font-size-reset",
        Msg::FontSizeResetAll => "font-size-reset-all",
        Msg::PreviousBlock => "previous-block",
        Msg::NextBlock => "next-block",
        Msg::CopyCommand => "copy-command",
        Msg::CopyOutput => "copy-output",
        Msg::ToggleFold => "toggle-fold",
        Msg::ToggleFoldAll => "toggle-fold-all",
        Msg::OpenSearch => "open-search",
        Msg::Hints => "hints",
        Msg::HintOpen => "hint-open",
        Msg::HintHelp => "hint-help",
        Msg::HintCheck => "hint-check",
        Msg::HintChecked(count) => {
            args.set("count", *count);
            "hint-checked"
        }
        Msg::HintInsert => "hint-insert",
        Msg::SearchPlaceholder => "search-placeholder",
        Msg::InvalidRegex => "invalid-regex",
        Msg::SearchZoneBoth => "search-zone-both",
        Msg::SearchZoneCommand => "search-zone-command",
        Msg::SearchZoneOutput => "search-zone-output",
        Msg::SearchStatusAll => "search-status-all",
        Msg::SearchStatusSuccess => "search-status-success",
        Msg::SearchStatusFailure => "search-status-failure",
        Msg::NewTab => "new-tab",
        Msg::CloseTab => "close-tab",
        Msg::ClosePane => "close-pane",
        Msg::NextTab => "next-tab",
        Msg::PreviousTab => "previous-tab",
        Msg::GoToTab(tab) => {
            args.set("tab", *tab);
            "go-to-tab"
        }
        Msg::SplitRight => "split-right",
        Msg::SplitDown => "split-down",
        Msg::FocusPane(direction) => {
            args.set("direction", direction_key(*direction));
            "focus-pane"
        }
        Msg::ResizePane(direction) => {
            args.set("direction", direction_key(*direction));
            "resize-pane"
        }
        Msg::NextPane => "next-pane",
        Msg::PreviousPane => "previous-pane",
        Msg::ToggleZoom => "toggle-zoom",
        Msg::ToggleBroadcastAll => "toggle-broadcast-all",
        Msg::ZoomPane => "zoom-pane",
        Msg::UnzoomPane => "unzoom-pane",
        Msg::SplitVertical => "split-vertical",
        Msg::SplitHorizontal => "split-horizontal",
        Msg::Themes => "themes",
        Msg::MoreThemes => "more-themes",
        Msg::FoldBlock => "fold-block",
        Msg::UnfoldBlock => "unfold-block",
        Msg::ToggleBookmark => "toggle-bookmark",
        Msg::ToggleStructuredView => "toggle-structured-view",
        Msg::ShowAsFormat(format) => {
            args.set("format", format.as_str());
            "show-as-format"
        }
        Msg::ShowAsText => "show-as-text",
        Msg::CopyValue => "copy-value",
        Msg::CopyRow => "copy-row",
        Msg::CopySubtree => "copy-subtree",
        Msg::CopyPath => "copy-path",
        Msg::CopyAll => "copy-all",
        Msg::CopyAllShown => "copy-all-shown",
        Msg::CopyAllData => "copy-all-data",
        Msg::ExportData => "export-data",
        Msg::ExportShown => "export-data-shown",
        Msg::ExportAllData => "export-data-all",
        Msg::StructuredText => "structured-text",
        Msg::StructuredTable => "structured-table",
        Msg::StructuredFilter => "structured-filter",
        Msg::StructuredSlow => "structured-slow",
        Msg::NameBookmark => "name-bookmark",
        Msg::PreviousBookmark => "previous-bookmark",
        Msg::NextBookmark => "next-bookmark",
        Msg::ListBookmarks => "list-bookmarks",
        Msg::BookmarkBlock => "bookmark-block",
        Msg::RemoveBookmark => "remove-bookmark",
        Msg::CommandPalette => "command-palette",
        Msg::InsertSnippet => "insert-snippet",
        Msg::SnippetsPlaceholder => "snippets-placeholder",
        Msg::BookmarksPlaceholder => "bookmarks-placeholder",
        Msg::StartupPlaceholder => "startup-placeholder",
        Msg::RestoreLastSession => "restore-last-session",
        Msg::EmptyWindow => "empty-window",
        Msg::LayoutTag => "layout-tag",
        Msg::NoLayout => "no-layout",
        Msg::SnippetPopupKeys => "snippet-popup-keys",
        Msg::SnippetGlobal => "snippet-global",
        Msg::Add => "add",
        Msg::Remove => "remove",
        Msg::SnippetsGlobalRoot => "snippets-global-root",
        Msg::SnippetsProjectRoot(name) => {
            args.set("name", name.as_str());
            "snippets-project-root"
        }
        Msg::SnippetsAddFolder => "snippets-add-folder",
        Msg::SnippetsAddFolderHint => "snippets-add-folder-hint",
        Msg::SnippetsFolderMissing => "snippets-folder-missing",
        Msg::SnippetsCreateProjectDir => "snippets-create-project-dir",
        Msg::SnippetsNewCategory => "snippets-new-category",
        Msg::SnippetsSubcategory => "snippets-subcategory",
        Msg::SnippetsNoCategory => "snippets-no-category",
        Msg::SnippetsSearch => "snippets-search",
        Msg::SnippetsMove => "snippets-move",
        Msg::SnippetsWarnings => "snippets-warnings",
        Msg::SnippetsAdvanced => "snippets-advanced",
        Msg::SnippetsNewSnippet => "snippets-new-snippet",
        Msg::SnippetsNameInvalid => "snippets-name-invalid",
        Msg::SnippetsNameTaken => "snippets-name-taken",
        Msg::SnippetsConfirmDelete(name) => {
            args.set("name", name.as_str());
            "snippets-confirm-delete"
        }
        Msg::SnippetsEmpty => "snippets-empty",
        Msg::LayoutEditor(label) => {
            args.set("label", label.key());
            "layout-editor"
        }
        Msg::ConfirmDeleteLayout(name) => {
            args.set("name", name.as_str());
            "confirm-delete-layout"
        }
        Msg::ProfileEditor(label) => {
            args.set("label", label.key());
            "profile-editor"
        }
        Msg::ConfirmDeleteProfile(name) => {
            args.set("name", name.clone());
            "confirm-delete-profile"
        }
        Msg::ProfileNameError(error) => {
            args.set("error", name_error_key(*error));
            "profile-name-error"
        }
        Msg::SnippetLabel(label) => {
            args.set("label", label.key());
            "snippet-label"
        }
        Msg::SnippetHint(hint) => {
            args.set("hint", hint.key());
            "snippet-hint"
        }
        Msg::SnippetSave => "snippet-save",
        Msg::Edit => "edit",
        Msg::SnippetParamsHint => "snippet-params-hint",
        Msg::SnippetNoticeDuplicate(name) => {
            args.set("name", name.as_str());
            "snippet-notice-duplicate"
        }
        Msg::SnippetNoticeUnused { snippet, param } => {
            args.set("snippet", snippet.as_str());
            args.set("param", param.as_str());
            "snippet-notice-unused"
        }
        Msg::EqualisePanes => "equalise-panes",
        Msg::DetachPane => "detach-pane",
        Msg::RenameTab => "rename-tab",
        Msg::SaveAsLayout => "save-as-layout",
        Msg::Launch(launch) => {
            let (key, name) = match launch {
                Launch::OpenLayout(name) => ("open-layout-named", name.as_str()),
                Launch::NewTab(name) => ("new-tab-with-profile", name.as_str()),
                Launch::SplitRight(name) => ("split-right-with-profile", name.as_str()),
                Launch::SplitDown(name) => ("split-down-with-profile", name.as_str()),
                Launch::SaveLayout => ("save-as-layout", ""),
            };
            args.set("name", name);
            key
        }
        Msg::DefaultProfileEntry(name) => {
            args.set("name", name.as_str());
            "default-profile-entry"
        }
        Msg::LayoutsAndProfiles => "layouts-and-profiles",
        Msg::ReplaceLayoutTitle(name) => {
            args.set("name", name.as_str());
            "replace-layout-title"
        }
        Msg::ReplaceLayoutMessage => "replace-layout-message",
        Msg::OpenSettings => "open-settings",
        Msg::Quit => "quit",
        Msg::QuitQuickTerminal => "quit-quick-terminal",
        Msg::RestartGraphene => "restart-graphene",
        Msg::ToggleHelp => "toggle-help",
        Msg::HelpBack => "help-back",
        Msg::HelpForward => "help-forward",
        Msg::HelpOnline => "help-online",
        Msg::HelpSearch => "help-search",
        Msg::HelpNoResults => "help-no-results",
        Msg::HelpLearnMore => "help-learn-more",
        Msg::HelpLightTheme => "help-light-theme",
        Msg::HelpDarkTheme => "help-dark-theme",
        Msg::HelpClearSearch => "help-clear-search",
        Msg::HelpResults(count) => {
            args.set("count", *count);
            "help-results"
        }
        Msg::ShowShortcuts => "show-shortcuts",
        Msg::ShowWelcome => "show-welcome",
        Msg::HelpShortcutsIntro => "help-shortcuts-intro",
        Msg::HelpFilterShortcuts => "help-filter-shortcuts",
        Msg::HelpEditShortcuts => "help-edit-shortcuts",
        Msg::HelpNoShortcut => "help-no-shortcut",
        Msg::HelpOr => "help-or",
        Msg::HelpShortcutsGuide => "help-shortcuts-guide",
        Msg::HelpSheetGroup(group) => {
            args.set("group", group.key());
            "help-sheet-group"
        }
        Msg::HelpSheetKey(key) => {
            args.set("key", key.key());
            "help-sheet-key"
        }
        Msg::ActionDescription(action) => {
            args.set("action", action.id().replace('_', "-"));
            "action-description"
        }
        Msg::PaletteHelp => "palette-help",
        Msg::ModeResize => "mode-resize",
        Msg::ModePanes => "mode-panes",
        Msg::ModeTabs => "mode-tabs",
        Msg::ModeScroll => "mode-scroll",
        Msg::SwitchToMode(name) => {
            args.set("name", name.as_str());
            "switch-to-mode"
        }
        Msg::EnterMode(name) => {
            args.set("name", name.as_str());
            "enter-mode"
        }
        Msg::ExitMode => "exit-mode",
        Msg::ModesTitle => "modes-title",
        Msg::ModesHint => "modes-hint",
        Msg::NewMode => "new-mode",
        Msg::ModeName => "mode-name",
        Msg::ModeShortcut => "mode-shortcut",
        Msg::ModeNameError(error) => {
            args.set("error", name_error_key(*error));
            "mode-name-error"
        }
        Msg::LeaveAfter => "leave-after",
        Msg::AddModeKey => "add-mode-key",
        Msg::ConfirmDeleteMode(name) => {
            args.set("name", name.as_str());
            "confirm-delete-mode"
        }
        Msg::Restore => "restore",
        Msg::TipBadge => "tip-badge",
        Msg::TipTitle(tip) => {
            args.set("tip", tip.id().replace('_', "-"));
            "tip-title"
        }
        Msg::TipText(tip) => {
            args.set("tip", tip.id().replace('_', "-"));
            "tip-text"
        }
        Msg::TipViaPalette => "tip-via-palette",
        Msg::PasteCleaned => "paste-cleaned",
        Msg::ProgramCopied => "program-copied",
        Msg::ProgramCopyRefused => "program-copy-refused",
        Msg::Copied => "copied",
        Msg::WhatsNewTitle => "whats-new-title",
        Msg::WhatsNewSince(version) => {
            args.set("version", version.as_str());
            "whats-new-since"
        }
        Msg::WhatsNewAll => "whats-new-all",
        Msg::ChangeGroup(kind) => {
            args.set("kind", change_key(*kind));
            "change-group"
        }
        Msg::FixesCount(count) => {
            args.set("count", *count);
            "fixes-count"
        }
        Msg::Section(section) => {
            args.set("section", section_key(*section));
            "settings-section"
        }
        Msg::SidebarGroup(group) => {
            args.set("group", sidebar_group_key(*group));
            "settings-sidebar-group"
        }
        Msg::SettingsGroup(group) => {
            args.set("group", group_key(*group));
            "settings-group"
        }
        Msg::Field(field) => {
            args.set("field", field_key(*field));
            "settings-field"
        }
        Msg::FieldHint(field) => {
            args.set("field", field_key(*field));
            if let Some(default) = field_default(*field) {
                args.set("default", default);
            }
            "settings-field-hint"
        }
        Msg::SystemMonospace => "system-monospace",
        Msg::NoProfile => "no-profile",
        Msg::ActiveScreen => "active-screen",
        Msg::PrimaryScreen => "primary-screen",
        Msg::UnknownKeys => "unknown-keys",
        Msg::KeyAtLine { key, line } => {
            args.set("key", key.as_str());
            args.set("line", *line);
            "key-at-line"
        }
        Msg::FixFileByHand => "fix-file-by-hand",
        Msg::QuickTerminalUnavailableOnWayland => "quick-terminal-unavailable-on-wayland",
        Msg::QuickTerminalDisabled => "quick-terminal-disabled",
        Msg::CannotSave(error) => {
            args.set("error", error.as_str());
            "cannot-save"
        }
        Msg::NotANumber => "not-a-number",
        Msg::EffectFile => "effect-file",
        Msg::NotAShaderFile => "not-a-shader-file",
        Msg::EffectsGuide => "effects-guide",
        Msg::NotAWholeNumber => "not-a-whole-number",
        Msg::AtLeast(min) => {
            args.set("min", *min);
            "at-least"
        }
        Msg::AtMost(max) => {
            args.set("max", *max);
            "at-most"
        }
        Msg::DurationSeconds(seconds) => {
            args.set("s", *seconds);
            "duration-seconds"
        }
        Msg::DurationMinutes { minutes, seconds } => {
            args.set("min", *minutes);
            args.set("s", *seconds);
            "duration-minutes"
        }
        Msg::DurationHours { hours, minutes } => {
            args.set("h", *hours);
            args.set("min", *minutes);
            "duration-hours"
        }
        Msg::ExportSucceeded => "export-succeeded",
        Msg::ExportFailed(code) => {
            args.set("code", *code);
            "export-failed"
        }
        Msg::ExportBlock => "export-block",
        Msg::ExportTitle(count) => {
            args.set("count", *count);
            "export-title"
        }
        Msg::ExportFormat(format) => {
            args.set(
                "format",
                match format {
                    Format::Markdown => "markdown",
                    Format::Html => "html",
                    Format::Ansi => "ansi",
                    Format::Png => "png",
                },
            );
            "export-format"
        }
        Msg::ExportTooLarge(max) => {
            args.set("max", *max);
            "export-too-large"
        }
        Msg::ExportPictureFailed(error) => {
            args.set("error", error.clone());
            "export-picture-failed"
        }
        Msg::ExportCopyFailed(error) => {
            args.set("error", error.clone());
            "export-copy-failed"
        }
        Msg::ExportSave => "export-save",
        Msg::ExportSaveFailed(error) => {
            args.set("error", error.clone());
            "export-save-failed"
        }
        Msg::AddShortcut => "add-shortcut",
        Msg::AddShortcutHint => "add-shortcut-hint",
        Msg::ChangeShortcut => "change-shortcut",
        Msg::RemoveShortcut => "remove-shortcut",
        Msg::NoShortcut => "no-shortcut",
        Msg::PressShortcut => "press-shortcut",
        Msg::PressKeys => "press-keys",
        Msg::AlreadyUsedBy { shortcut, action } => {
            args.set("shortcut", shortcut.as_str());
            args.set("action", action.as_str());
            "already-used-by"
        }
        Msg::SequenceConflict { shortcut, other } => {
            args.set("shortcut", shortcut.as_str());
            args.set("other", other.as_str());
            "sequence-conflict"
        }
        Msg::Replace => "replace",
        Msg::FilterActions => "filter-actions",
        Msg::NoActionMatches => "no-action-matches",
        Msg::SearchShortcut => "search-shortcut",
        Msg::NoActionForShortcut => "no-action-for-shortcut",
        Msg::ActionGroup(group) => {
            args.set("group", action_group_key(*group));
            "action-group"
        }
        Msg::ActionGroupCount { group, count } => {
            args.set("group", action_group_key(*group));
            args.set("count", *count);
            "action-group-count"
        }
        Msg::ShortcutsTitle => "settings-shortcuts-title",
        Msg::UnfoldAll => "unfold-all",
        Msg::FoldAll => "fold-all",
        Msg::ThemeEditor => "theme-editor",
        Msg::ThemeEditorIntro => "theme-editor-intro",
        Msg::ThemeColorsHint => "theme-colors-hint",
        Msg::InvalidHexColor => "invalid-hex-color",
        Msg::OpenThemesFolder => "open-themes-folder",
        Msg::EditedTheme => "edited-theme",
        Msg::Duplicate => "duplicate",
        Msg::Rename => "rename",
        Msg::Delete => "delete",
        Msg::NewThemeName => "new-theme-name",
        Msg::Confirm => "confirm",
        Msg::ConfirmDeleteTheme(name) => {
            args.set("name", name.as_str());
            "confirm-delete-theme"
        }
        Msg::BuiltInTheme => "built-in-theme",
        Msg::KeepTextColor => "keep-text-color",
        Msg::ThemeColorGroup(group) => {
            args.set("group", color_group_key(*group));
            "theme-color-group"
        }
        Msg::ThemeColor(key) => {
            args.set("key", color_key(*key));
            "theme-color"
        }
        Msg::ThemeNameError(error) => {
            args.set("error", name_error_key(*error));
            "theme-name-error"
        }
        Msg::PalettePlaceholder => "palette-placeholder",
        Msg::SecretAnswer => "secret-answer",
        Msg::SecretAuthor => "secret-author",
        Msg::SecretGraphene => "secret-graphene",
        Msg::TabEntry { tab, title } => {
            args.set("tab", *tab);
            args.set("title", title.as_str());
            "tab-entry"
        }
        Msg::PaneEntry { tab, pane, title } => {
            args.set("tab", *tab);
            args.set("pane", *pane);
            args.set("title", title.as_str());
            "pane-entry"
        }
        Msg::ConfirmCloseTitle(target) => {
            args.set("target", close_target_key(*target));
            "confirm-close-title"
        }
        Msg::ProgramsRunning(programs) => {
            args.set("count", programs.len());
            args.set("programs", programs.join(", "));
            "programs-running"
        }
        Msg::Close => "close",
        Msg::Cancel => "cancel",
        Msg::KeepInBackground => "keep-in-background",
        Msg::StopAll => "stop-all",
        Msg::DontAskAgain => "dont-ask-again",
        Msg::PasteDialogTitle(count) => {
            args.set("count", *count);
            "paste-dialog-title"
        }
        Msg::PasteDialogMessage => "paste-dialog-message",
        Msg::ClipboardDialogTitle => "clipboard-dialog-title",
        Msg::ClipboardDialogMessage => "clipboard-dialog-message",
        Msg::OpenLinksDialogTitle(count) => {
            args.set("count", *count);
            "open-links-dialog-title"
        }
        Msg::OpenLinksDialogMessage => "open-links-dialog-message",
        Msg::PreviewMoreLines(count) => {
            args.set("count", *count);
            "preview-more-lines"
        }
        Msg::SshDialogTitle(host) => {
            args.set("host", host.as_str());
            "ssh-dialog-title"
        }
        Msg::SshDialogOrigin(host) => {
            args.set("host", host.as_str());
            "ssh-dialog-origin"
        }
        Msg::SshDialogMessage => "ssh-dialog-message",
        Msg::SshKeepCache => "ssh-keep-cache",
        Msg::SshNoTrace => "ssh-no-trace",
        Msg::SshDisable => "ssh-disable",
        Msg::SshHostPlaceholder => "ssh-host-placeholder",
        Msg::SshHostAdd => "ssh-host-add",
        Msg::SshHostNew => "ssh-host-new",
        Msg::SshHostRemove => "ssh-host-remove",
        Msg::SshHostsEmpty => "ssh-hosts-empty",
        Msg::SshHostsHint => "ssh-hosts-hint",
        Msg::OpenRulesHint => "open-rules-hint",
        Msg::OpenRulesEmpty => "open-rules-empty",
        Msg::OpenRuleExtensions => "open-rule-extensions",
        Msg::OpenRuleCommand => "open-rule-command",
        Msg::OpenRuleMode => "open-rule-mode",
        Msg::OpenRuleAdd => "open-rule-add",
        Msg::OpenRuleRemove => "open-rule-remove",
        Msg::OpenRuleNeedsExtensions => "open-rule-needs-extensions",
        Msg::OpenRuleNeedsCommand => "open-rule-needs-command",
        Msg::OpenRuleOpenQuote => "open-rule-open-quote",
        Msg::HintPatternsHint => "hint-patterns-hint",
        Msg::HintPatternsEmpty => "hint-patterns-empty",
        Msg::HintPatternName => "hint-pattern-name",
        Msg::HintPatternRegex => "hint-pattern-regex",
        Msg::HintPatternAdd => "hint-pattern-add",
        Msg::TriggerPreset(preset) => match preset {
            TriggerPreset::Errors => "trigger-preset-errors",
            TriggerPreset::Warnings => "trigger-preset-warnings",
            TriggerPreset::BuildFinished => "trigger-preset-build-finished",
            TriggerPreset::Password => "trigger-preset-password",
        },
        Msg::TriggerPresetDescription(preset) => {
            args.set("preset", preset.id());
            "trigger-preset-description"
        }
        Msg::TriggerHighlightsMatch(color) => {
            args.set("color", color.name());
            "trigger-highlights-match"
        }
        Msg::TriggerHighlightsLine(color) => {
            args.set("color", color.name());
            "trigger-highlights-line"
        }
        Msg::TriggerNotifies => "trigger-notifies",
        Msg::TriggerBookmarks => "trigger-bookmarks",
        Msg::TriggerDoesNothing => "trigger-does-nothing",
        Msg::TriggersEmpty => "triggers-empty",
        Msg::TriggersGuide => "triggers-guide",
        Msg::ConfirmDeleteTrigger(name) => {
            args.set("name", name.as_str());
            "confirm-delete-trigger"
        }
        Msg::TriggerAdd => "trigger-add",
        Msg::TriggerEdit => "trigger-edit",
        Msg::TriggerCustomize => "trigger-customize",
        Msg::TriggerEditorNew => "trigger-editor-new",
        Msg::TriggerEditorExisting => "trigger-editor-existing",
        Msg::TriggerName => "trigger-name",
        Msg::TriggerPattern => "trigger-pattern",
        Msg::TriggerRegex => "trigger-regex",
        Msg::TriggerCaseSensitive => "trigger-case-sensitive",
        Msg::TriggerInvalidRegex => "trigger-invalid-regex",
        Msg::TriggerHighlight => "trigger-highlight",
        Msg::TriggerNotify => "trigger-notify",
        Msg::TriggerBookmark => "trigger-bookmark",
        Msg::TriggerSave => "trigger-save",
        Msg::TriggerPreviewTitle => "trigger-preview-title",
        Msg::TriggerPreviewNone => "trigger-preview-none",
        Msg::TriggerHighlightMode(mode) => {
            args.set("mode", mode.name());
            "trigger-highlight-mode"
        }
        Msg::TriggerColor(color) => {
            args.set("color", color.name());
            "trigger-color"
        }
        Msg::TriggerPreviewCount { count, capped } => {
            args.set("count", *count as i64);
            if *capped {
                "trigger-preview-capped"
            } else {
                "trigger-preview-count"
            }
        }
        Msg::HintPatternRemove => "hint-pattern-remove",
        Msg::HintPatternNeedsName => "hint-pattern-needs-name",
        Msg::HintPatternNeedsRegex => "hint-pattern-needs-regex",
        Msg::HintPatternInvalid => "hint-pattern-invalid",
        Msg::HintPatternMatchesEmpty => "hint-pattern-matches-empty",
        Msg::SshUnsupported {
            host,
            reason,
            detail,
        } => {
            args.set("host", host.as_str());
            args.set("reason", reason.as_str());
            args.set("detail", detail.as_str());
            "ssh-unsupported"
        }
        Msg::TmuxSession(name) => {
            args.set("name", name.as_str());
            "tmux-session"
        }
        Msg::TmuxConnecting => "tmux-connecting",
        Msg::TmuxHost => "tmux-host",
        Msg::TmuxWindows => "tmux-windows",
        Msg::TmuxHint => "tmux-hint",
        Msg::TmuxDetach => "tmux-detach",
        Msg::TmuxDetaching => "tmux-detaching",
        Msg::TmuxForceExit => "tmux-force-exit",
        Msg::HiddenCharactersRefused(text) => {
            args.set("text", text.as_str());
            "hidden-characters-refused"
        }
        Msg::TmuxTooOld(None) => "tmux-unreadable",
        Msg::TmuxTooOld(Some(version)) => {
            args.set("version", version.as_str());
            "tmux-too-old"
        }
        Msg::TmuxTab { session, host } => {
            args.set("session", session.as_str());
            args.set("host", host.as_str());
            "tmux-tab"
        }
        Msg::TmuxNested => "tmux-nested",
        Msg::Reopen => "reopen",
        Msg::WindowsInBackground(count) => {
            args.set("count", *count);
            "windows-in-background"
        }
        Msg::UpdateAvailable(tag) => {
            args.set("tag", tag.as_str());
            "update-available"
        }
        Msg::OpenRelease => "open-release",
        Msg::IgnoreVersion => "ignore-version",
        Msg::VersionInstalled(version) => {
            args.set("version", version.as_str());
            "version-installed"
        }
        Msg::Restart => "restart",
        Msg::LocalPrograms => "local-programs",
        Msg::LocalProgramsRefused { dir, reason } => {
            args.set("reason", not_private_key(*reason));
            args.set("dir", dir.as_str());
            "local-programs-refused"
        }
        Msg::LinesHidden(rows) => {
            args.set("rows", *rows);
            "lines-hidden"
        }
        Msg::CommandFinished => "command-finished",
        Msg::CommandFailed(code) => {
            args.set("code", *code);
            "command-failed"
        }
        Msg::Bell => "bell",
        Msg::ShowPane => "show-pane",
        Msg::ProgramExited(exit) => {
            let (kind, value) = match exit {
                Exit::Code(code) => ("code", Some(*code)),
                Exit::Signal(signal) => ("signal", Some(*signal)),
                Exit::Unknown => ("unknown", None),
            };
            args.set("exit", kind);
            if let Some(value) = value {
                args.set("value", value);
            }
            "program-exited"
        }
        Msg::Config(detail) => config_fluent(detail, &mut args),
        Msg::MoreConfigErrors { first, more } => {
            args.set("first", first.as_str());
            args.set("more", *more);
            "more-config-errors"
        }
        Msg::ConfigKeyIgnored(error) => {
            args.set("error", error.as_str());
            "config-key-ignored"
        }
        Msg::ViewSettings => "view-settings",
        Msg::Choice(choice) => choice_fluent(*choice, &mut args),
    };
    (id, args)
}

/// Fluent identifier of a choice of the settings, its arguments set in `args`.
#[expect(clippy::too_many_lines, reason = "one arm per message")]
fn choice_fluent(choice: ChoiceMsg, args: &mut FluentArgs) -> &'static str {
    match choice {
        ChoiceMsg::Language(language) => language.lang().map_or("language-auto", language_id),
        ChoiceMsg::CursorShape(shape) => {
            args.set(
                "shape",
                match shape {
                    CursorShape::Block => "block",
                    CursorShape::Beam => "beam",
                    CursorShape::Underline => "underline",
                },
            );
            "choice-cursor-shape"
        }
        ChoiceMsg::TabPosition(position) => {
            args.set(
                "side",
                match position {
                    TabPosition::Top => "top",
                    TabPosition::Bottom => "bottom",
                    TabPosition::Left => "left",
                    TabPosition::Right => "right",
                },
            );
            "choice-side"
        }
        ChoiceMsg::QuickTerminalEdge(edge) => {
            args.set(
                "side",
                match edge {
                    QuickTerminalEdge::Top => "top",
                    QuickTerminalEdge::Bottom => "bottom",
                    QuickTerminalEdge::Left => "left",
                    QuickTerminalEdge::Right => "right",
                },
            );
            "choice-side"
        }
        ChoiceMsg::StartupMode(mode) => {
            args.set(
                "mode",
                match mode {
                    StartupMode::Default => "default",
                    StartupMode::Maximized => "maximized",
                    StartupMode::Remember => "remember",
                },
            );
            "choice-startup-mode"
        }
        ChoiceMsg::WindowStartup(mode) => {
            args.set(
                "mode",
                match mode {
                    WindowStartup::Session => "session",
                    WindowStartup::Layout => "layout",
                    WindowStartup::Picker => "picker",
                    WindowStartup::Fresh => "fresh",
                },
            );
            "choice-window-startup"
        }
        ChoiceMsg::AiProviderType(kind) => {
            args.set("kind", kind.name());
            "choice-ai-type"
        }
        ChoiceMsg::AiPreview(preview) => {
            args.set("preview", preview.name());
            "choice-ai-preview"
        }
        ChoiceMsg::AiAuth(auth) => {
            args.set("auth", auth.name());
            "choice-ai-auth"
        }
        ChoiceMsg::SshMode(mode) => {
            args.set("mode", mode.name());
            "choice-ssh-mode"
        }
        ChoiceMsg::OpenMode(mode) => {
            let name = OpenMode::VALUES
                .iter()
                .find(|(_, value)| *value == mode)
                .map_or("", |(name, _)| name);
            args.set("mode", name);
            "choice-open-mode"
        }
        ChoiceMsg::OnClose(choice) => {
            args.set(
                "choice",
                match choice {
                    OnClose::Ask => "ask",
                    OnClose::Keep => "keep",
                    OnClose::Stop => "stop",
                },
            );
            "choice-on-close"
        }
        ChoiceMsg::ProgramWrite(choice) => {
            args.set(
                "choice",
                match choice {
                    ProgramWrite::Allow => "allow",
                    ProgramWrite::Ask => "ask",
                    ProgramWrite::Deny => "deny",
                },
            );
            "choice-program-write"
        }
        ChoiceMsg::UpdateInterval(interval) => {
            // Fluent keys cannot start with a digit.
            args.set(
                "interval",
                match interval {
                    UpdateInterval::Auto => "auto",
                    UpdateInterval::Hours6 => "hours-6",
                    UpdateInterval::Hours12 => "hours-12",
                    UpdateInterval::Hours24 => "hours-24",
                    UpdateInterval::Days2 => "days-2",
                    UpdateInterval::Days3 => "days-3",
                    UpdateInterval::Week1 => "week-1",
                },
            );
            "choice-update-interval"
        }
        ChoiceMsg::Effect(effect) => {
            args.set(
                "effect",
                match effect {
                    None => "off",
                    Some(BuiltinEffect::Glide) => "glide",
                    Some(BuiltinEffect::Fade) => "fade",
                    Some(BuiltinEffect::Crt) => "crt",
                },
            );
            "choice-effect"
        }
        ChoiceMsg::WindowScope(scope) => {
            args.set(
                "scope",
                match scope {
                    WindowScope::Terminal => "terminal",
                    WindowScope::Interface => "interface",
                    WindowScope::Window => "window",
                },
            );
            "choice-window-scope"
        }
    }
}

/// Identifier of the name of `lang` in `languages.ftl`.
fn language_id(lang: Lang) -> &'static str {
    match lang {
        Lang::EnUs => "language-en-US",
        Lang::EnGb => "language-en-GB",
        Lang::Fr => "language-fr",
        Lang::FrCa => "language-fr-CA",
        Lang::Es => "language-es",
        Lang::De => "language-de",
        Lang::It => "language-it",
    }
}

/// Fluent identifier of a configuration error, its arguments set in `args`.
#[expect(clippy::too_many_lines, reason = "one arm per message")]
fn config_fluent<'a>(detail: &'a ConfigMsg, args: &mut FluentArgs<'a>) -> &'static str {
    match detail {
        ConfigMsg::Syntax(detail) => {
            args.set("detail", detail.as_str());
            "config-syntax"
        }
        ConfigMsg::CannotRead(detail) => {
            args.set("detail", detail.as_str());
            "config-cannot-read"
        }
        ConfigMsg::CannotReadTheme(detail) => {
            args.set("detail", detail.as_str());
            "config-cannot-read-theme"
        }
        ConfigMsg::CannotWrite(detail) => {
            args.set("detail", detail.as_str());
            "config-cannot-write"
        }
        ConfigMsg::NoConfigDir => "config-no-config-dir",
        ConfigMsg::UnknownKey(path) => {
            args.set("path", path.as_str());
            "config-unknown-key"
        }
        ConfigMsg::MustBeTable(path) => {
            args.set("path", path.as_str());
            "config-must-be-table"
        }
        ConfigMsg::MustBeTableList(path) => {
            args.set("path", path.as_str());
            "config-must-be-table-list"
        }
        ConfigMsg::UnknownProvider(name) => {
            args.set("name", name.as_str());
            "config-unknown-provider"
        }
        ConfigMsg::ProviderMissingKey { path, key } => {
            args.set("path", path.as_str());
            args.set("key", key.as_str());
            "config-provider-missing-key"
        }
        ConfigMsg::ProviderUnusedKey { path, kind } => {
            args.set("path", path.as_str());
            args.set("type", kind.as_str());
            "config-provider-unused-key"
        }
        ConfigMsg::ApiKeyInFile(path) => {
            args.set("path", path.as_str());
            "config-api-key-in-file"
        }
        ConfigMsg::UnknownProfile(name) => {
            args.set("name", name.as_str());
            "config-unknown-profile"
        }
        ConfigMsg::UnknownProfileTheme(name) => {
            args.set("name", name.as_str());
            "config-unknown-profile-theme"
        }
        ConfigMsg::UnknownLayout(name) => {
            args.set("name", name.as_str());
            "config-unknown-layout"
        }
        ConfigMsg::UnknownLayoutProfile(name) => {
            args.set("name", name.as_str());
            "config-unknown-layout-profile"
        }
        ConfigMsg::NoDefaultLayout => "config-no-default-layout",
        ConfigMsg::InvalidRule {
            path,
            column,
            reason,
        } => {
            args.set("path", path.as_str());
            args.set("column", column.to_string());
            match reason {
                RuleError::ExpectedCondition => "config-rule-expected-condition",
                RuleError::UnknownField(name) => {
                    args.set("name", name.as_str());
                    "config-rule-unknown-field"
                }
                RuleError::ExpectedOperator => "config-rule-expected-operator",
                RuleError::ExpectedString => "config-rule-expected-string",
                RuleError::UnterminatedString => "config-rule-unterminated-string",
                RuleError::ExpectedParenthesis => "config-rule-expected-parenthesis",
                RuleError::Unexpected(character) => {
                    args.set("character", character.to_string());
                    "config-rule-unexpected"
                }
                RuleError::TooDeep => "config-rule-too-deep",
            }
        }
        ConfigMsg::RuleMissingKey { path, key } => {
            args.set("path", path.as_str());
            args.set("key", key.as_str());
            "config-rule-missing-key"
        }
        ConfigMsg::InvalidOpenRule { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                OpenRuleError::Extensions => "config-open-rule-extensions",
                OpenRuleError::Command => "config-open-rule-command",
                OpenRuleError::UnclosedQuote => "config-open-rule-quote",
                OpenRuleError::Mode { value, expected } => {
                    args.set("value", value.as_str());
                    args.set("expected", expected.as_str());
                    "config-open-rule-mode"
                }
            }
        }
        ConfigMsg::InvalidHintPattern { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                HintPatternError::MissingKey(key) => {
                    args.set("key", key.as_str());
                    "config-hint-pattern-missing-key"
                }
                HintPatternError::Name => "config-hint-pattern-name",
                HintPatternError::Regex => "config-hint-pattern-regex",
                HintPatternError::MatchesEmpty => "config-hint-pattern-empty",
            }
        }
        ConfigMsg::InvalidTrigger { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                TriggerError::MissingKey(key) => {
                    args.set("key", key.as_str());
                    "config-trigger-missing-key"
                }
                TriggerError::NotText => "config-trigger-text",
                TriggerError::NotBoolean => "config-trigger-boolean",
                TriggerError::Regex => "config-trigger-regex",
                TriggerError::NotOnPreset => "config-trigger-preset-key",
                TriggerError::Unknown { value, expected } => {
                    args.set("value", value.as_str());
                    args.set("expected", expected.as_str());
                    "config-trigger-unknown"
                }
            }
        }
        ConfigMsg::LayoutNotOpened(name) => {
            args.set("name", name.as_str());
            "config-layout-not-opened"
        }
        ConfigMsg::InvalidLayoutName(name) => {
            args.set("name", name.as_str());
            "config-invalid-layout-name"
        }
        ConfigMsg::KeybindingsMoved(file) => {
            args.set("file", file.as_str());
            "config-keybindings-moved"
        }
        ConfigMsg::InvalidValue { path, reason } => {
            args.set("path", path.as_str());
            let reason = reason_fluent(reason, args);
            args.set("reason", reason);
            "config-invalid-value"
        }
        ConfigMsg::OutOfRange {
            path,
            value,
            min,
            max,
            used,
        } => {
            args.set("path", path.as_str());
            args.set("value", *value);
            args.set("min", *min);
            args.set("max", *max);
            args.set("used", *used);
            "config-out-of-range"
        }
        ConfigMsg::AboveMaximum { path, value, max } => {
            args.set("path", path.as_str());
            args.set("value", *value);
            args.set("max", *max);
            "config-above-maximum"
        }
        ConfigMsg::UnknownInterval {
            path,
            value,
            expected,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            "config-unknown-interval"
        }
        ConfigMsg::EffectShader { path, message } => {
            args.set("path", path.as_str());
            args.set("message", message.as_str());
            "config-effect-shader"
        }
        ConfigMsg::UnknownEffect {
            path,
            value,
            expected,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            "config-unknown-effect"
        }
        ConfigMsg::UnknownSshMode {
            path,
            value,
            expected,
            used,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            args.set("used", used.as_str());
            "config-unknown-ssh-mode"
        }
        ConfigMsg::UnknownSshHostMode {
            path,
            value,
            expected,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            "config-unknown-ssh-host-mode"
        }
        ConfigMsg::UnknownTheme { name, fallback } => {
            args.set("name", name.as_str());
            args.set("fallback", fallback.as_str());
            "config-unknown-theme"
        }
        ConfigMsg::ThemeNotFound(name) => {
            args.set("name", name.as_str());
            "config-theme-not-found"
        }
        ConfigMsg::InvalidThemeName(name) => {
            args.set("name", name.as_str());
            "config-invalid-theme-name"
        }
        ConfigMsg::ThemeExists(name) => {
            args.set("name", name.as_str());
            "config-theme-exists"
        }
        ConfigMsg::HotkeyNoKey(hotkey) => {
            args.set("hotkey", hotkey.as_str());
            "config-hotkey-no-key"
        }
        ConfigMsg::HotkeyTaken(hotkey) => {
            args.set("hotkey", hotkey.as_str());
            "config-hotkey-taken"
        }
        ConfigMsg::HotkeyFailed(detail) => {
            args.set("detail", detail.as_str());
            "config-hotkey-failed"
        }
    }
}

/// Selector key of a rejected value in `config-invalid-value`, its arguments set in
/// `args`.
fn reason_fluent<'a>(reason: &'a ValueError, args: &mut FluentArgs<'a>) -> &'static str {
    match reason {
        ValueError::Detail(detail) => {
            args.set("detail", detail.as_str());
            "detail"
        }
        ValueError::NotANumber => "not-a-number",
        ValueError::NotNegative => "not-negative",
        ValueError::AtLeast(min) => {
            args.set("min", *min);
            "at-least"
        }
        ValueError::GreaterThanZero => "greater-than-zero",
        ValueError::NotEmpty => "not-empty",
        ValueError::NotString => "not-string",
        ValueError::Direction => "direction",
        ValueError::Ratio => "ratio",
        ValueError::TabTables => "tab-tables",
        ValueError::NotOneOf { value, expected } => {
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            "not-one-of"
        }
        ValueError::ProviderName => "provider-name",
        ValueError::BaseUrl => "base-url",
        ValueError::RemoteHttp => "remote-http",
        ValueError::InvalidFeature(item) => {
            args.set("item", item.as_str());
            "invalid-feature"
        }
        ValueError::EmptyScreen => "empty-screen",
        ValueError::UnknownModifier { modifier, shortcut } => {
            args.set("modifier", modifier.as_str());
            args.set("shortcut", shortcut.as_str());
            "unknown-modifier"
        }
        ValueError::MissingKey(shortcut) => {
            args.set("shortcut", shortcut.as_str());
            "missing-key"
        }
        ValueError::UnknownKeyName { key, shortcut } => {
            args.set("key", key.as_str());
            args.set("shortcut", shortcut.as_str());
            "unknown-key-name"
        }
        ValueError::UnknownAction(action) => {
            args.set("action", action.as_str());
            "unknown-action"
        }
        ValueError::SequencePrefix(shortcut) => {
            args.set("shortcut", shortcut.as_str());
            "sequence-prefix"
        }
        ValueError::EscapeReserved => "escape-reserved",
        ValueError::SequenceInMode => "sequence-in-mode",
        ValueError::UnknownMode(mode) => {
            args.set("mode", mode.as_str());
            "unknown-mode"
        }
        ValueError::ModeName => "mode-name",
        ValueError::ColorNotString => "color-not-string",
        ValueError::NotAColor(text) => {
            args.set("text", text.as_str());
            "not-a-color"
        }
        ValueError::VariableName => "variable-name",
        ValueError::HeaderName => "header-name",
        ValueError::HeaderReserved => "header-reserved",
        ValueError::HeaderSecret => "header-secret",
        ValueError::HeaderValue => "header-value",
        ValueError::HeaderTwice => "header-twice",
        ValueError::ModelList => "model-list",
        ValueError::ModelTwice => "model-twice",
        ValueError::HeaderList => "header-list",
        ValueError::FontSize { min, max } => {
            args.set("min", *min);
            args.set("max", *max);
            "font-size"
        }
    }
}

/// Selector key of a direction in the Fluent files.
fn direction_key(direction: Direction) -> &'static str {
    match direction {
        Direction::Left => "left",
        Direction::Right => "right",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}

/// Selector key of a close target in the Fluent files.
fn close_target_key(target: CloseTarget) -> &'static str {
    match target {
        CloseTarget::Pane => "pane",
        CloseTarget::Tab => "tab",
        CloseTarget::Window => "window",
        CloseTarget::QuickTerminal => "quick-terminal",
        CloseTarget::Restart => "restart",
    }
}

/// Selector key of the reason why a folder is refused in the Fluent files.
fn not_private_key(reason: NotPrivateReason) -> &'static str {
    match reason {
        NotPrivateReason::Symlink => "symlink",
        NotPrivateReason::NotADirectory => "not-a-directory",
        NotPrivateReason::OtherOwner => "other-owner",
    }
}

/// Selector key of a kind of change of the version log in the Fluent files.
fn change_key(kind: ChangeType) -> &'static str {
    match kind {
        ChangeType::Feature => "feature",
        ChangeType::Breaking => "breaking",
        ChangeType::Removed => "removed",
        ChangeType::Deprecated => "deprecated",
        ChangeType::Change => "change",
        ChangeType::Performance => "performance",
        ChangeType::Security => "security",
        ChangeType::Fix => "fix",
    }
}

/// Selector key of a settings section in the Fluent files.
fn group_key(group: SettingsGroup) -> &'static str {
    match group {
        SettingsGroup::Startup => "startup",
        SettingsGroup::Appearance => "appearance",
        SettingsGroup::Effects => "effects",
        SettingsGroup::Closing => "closing",
        SettingsGroup::RemoteControl => "remote-control",
        SettingsGroup::Clipboard => "clipboard",
        SettingsGroup::Triggers => "triggers",
        SettingsGroup::Limits => "limits",
        SettingsGroup::Display => "display",
        SettingsGroup::Behavior => "behavior",
        SettingsGroup::Hosts => "hosts",
        SettingsGroup::OpenRules => "open-rules",
        SettingsGroup::HintPatterns => "hint-patterns",
        SettingsGroup::ProfileList => "profile-list",
        SettingsGroup::Rules => "rules",
        SettingsGroup::LayoutList => "layout-list",
        SettingsGroup::BuiltInTriggers => "built-in-triggers",
        SettingsGroup::OwnTriggers => "own-triggers",
        SettingsGroup::Providers => "providers",
    }
}

/// Selector key of a group of the settings sidebar in the Fluent files.
fn sidebar_group_key(group: SidebarGroup) -> &'static str {
    match group {
        SidebarGroup::Appearance => "appearance",
        SidebarGroup::Terminal => "terminal",
        SidebarGroup::Automation => "automation",
        SidebarGroup::Sessions => "sessions",
        SidebarGroup::Application => "application",
    }
}

fn section_key(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::Language => "language",
        SettingsSection::Font => "font",
        SettingsSection::Window => "window",
        SettingsSection::Scrollback => "scrollback",
        SettingsSection::Cursor => "cursor",
        SettingsSection::Effects => "effects",
        SettingsSection::Selection => "selection",
        SettingsSection::Links => "links",
        SettingsSection::Hints => "hints",
        SettingsSection::Tabs => "tabs",
        SettingsSection::Theme => "theme",
        SettingsSection::Profiles => "profiles",
        SettingsSection::Layouts => "layouts",
        SettingsSection::Keyboard => "keyboard",
        SettingsSection::Notifications => "notifications",
        SettingsSection::Triggers => "triggers",
        SettingsSection::QuickTerminal => "quick-terminal",
        SettingsSection::Assistant => "assistant",
        SettingsSection::Snippets => "snippets",
        SettingsSection::Ssh => "ssh",
        SettingsSection::Updates => "updates",
        SettingsSection::Help => "help",
    }
}

/// The default of a number field, shown in its hint; `None` for the other fields,
/// whose hint names their default itself.
fn field_default(field: SettingsField) -> Option<f64> {
    static DEFAULTS: LazyLock<Config> = LazyLock::new(Config::default);
    let config = &*DEFAULTS;
    Some(match field {
        SettingsField::FontSize => f64::from(config.font.size),
        SettingsField::WindowWidth => f64::from(config.window.width),
        SettingsField::WindowHeight => f64::from(config.window.height),
        SettingsField::Padding => f64::from(config.window.padding),
        SettingsField::BackgroundOpacity => f64::from(config.window.background_opacity),
        SettingsField::ScrollbackLines => config.scrollback_lines as f64,
        SettingsField::NotificationsCommandThreshold => {
            config.notifications.command_threshold as f64
        }
        SettingsField::NotificationsBurstCount => {
            f64::from(config.notifications.rate_limit.burst_count)
        }
        SettingsField::NotificationsPerSecond => {
            f64::from(config.notifications.rate_limit.per_second)
        }
        SettingsField::QuickTerminalSize => f64::from(config.quick_terminal.size),
        SettingsField::QuickTerminalAnimation => f64::from(config.quick_terminal.animation_ms),
        SettingsField::KeyboardSequenceTimeout => f64::from(config.keyboard.sequence_timeout_ms),
        SettingsField::KeyboardKeyHintsDelay => f64::from(config.keyboard.key_hints_delay_ms),
        _ => return None,
    })
}

/// Selector key of a settings field in the Fluent files.
fn field_key(field: SettingsField) -> &'static str {
    match field {
        SettingsField::Language => "language",
        SettingsField::FontFamily => "font-family",
        SettingsField::FontSize => "font-size",
        SettingsField::FontLigatures => "font-ligatures",
        SettingsField::FontFeatures => "font-features",
        SettingsField::StartupMode => "startup-mode",
        SettingsField::WindowWidth => "window-width",
        SettingsField::WindowHeight => "window-height",
        SettingsField::Padding => "padding",
        SettingsField::BackgroundOpacity => "background-opacity",
        SettingsField::WindowProgress => "window-progress",
        SettingsField::WindowStartup => "window-startup",
        SettingsField::DefaultLayout => "default-layout",
        SettingsField::OnClose => "on-close",
        SettingsField::RemoteControl => "remote-control",
        SettingsField::ScrollbackLines => "scrollback-lines",
        SettingsField::CursorShape => "cursor-shape",
        SettingsField::CursorBlinking => "cursor-blinking",
        SettingsField::EffectsCursor => "effects-cursor",
        SettingsField::EffectsWindow => "effects-window",
        SettingsField::EffectsWindowScope => "effects-window-scope",
        SettingsField::EffectsAnimated => "effects-animated",
        SettingsField::EffectsReducedMotion => "effects-reduced-motion",
        SettingsField::KeyboardIme => "keyboard-ime",
        SettingsField::KeyboardSequenceTimeout => "keyboard-sequence-timeout",
        SettingsField::KeyboardKeyHintsDelay => "keyboard-key-hints-delay",
        SettingsField::WordSeparators => "word-separators",
        SettingsField::ProgramWrite => "program-write",
        SettingsField::ConfirmPaste => "confirm-paste",
        SettingsField::FilePaths => "file-paths",
        SettingsField::TabPosition => "tab-position",
        SettingsField::ThemeFollow => "theme-follow",
        SettingsField::ThemeName => "theme-name",
        SettingsField::ThemeLight => "theme-light",
        SettingsField::ThemeDark => "theme-dark",
        SettingsField::UpdatesCheck => "updates-check",
        SettingsField::UpdatesInterval => "updates-interval",
        SettingsField::UpdatesWhatsNew => "updates-whats-new",
        SettingsField::NotificationsProgram => "notifications-program",
        SettingsField::NotificationsCommandFinished => "notifications-command-finished",
        SettingsField::NotificationsCommandThreshold => "notifications-command-threshold",
        SettingsField::NotificationsBell => "notifications-bell",
        SettingsField::NotificationsBurstCount => "notifications-burst-count",
        SettingsField::NotificationsPerSecond => "notifications-per-second",
        SettingsField::QuickTerminalEnabled => "quick-terminal-enabled",
        SettingsField::QuickTerminalHotkey => "quick-terminal-hotkey",
        SettingsField::QuickTerminalEdge => "quick-terminal-edge",
        SettingsField::QuickTerminalSize => "quick-terminal-size",
        SettingsField::QuickTerminalScreen => "quick-terminal-screen",
        SettingsField::QuickTerminalAnimation => "quick-terminal-animation",
        SettingsField::QuickTerminalHideOnFocusLoss => "quick-terminal-hide-on-focus-loss",
        SettingsField::QuickTerminalAutostart => "quick-terminal-autostart",
        SettingsField::SnippetsProject => "snippets-project",
        SettingsField::SshIntegration => "ssh-integration",
        SettingsField::DefaultProfile => "default-profile",
        SettingsField::HelpTips => "help-tips",
        SettingsField::AiEnabled => "ai-enabled",
        SettingsField::AiProvider => "ai-provider",
    }
}

/// Fluent identifier of a text of the providers of the assistant.
fn ai_key(text: AiText) -> &'static str {
    match text {
        AiText::FirstProvider => "settings-ai-first-provider",
        AiText::LastUsedProvider => "settings-ai-last-used-provider",
        AiText::ProvidersHint => "settings-ai-providers-hint",
        AiText::NoProviders => "settings-ai-no-providers",
        AiText::NewProvider => "settings-ai-new-provider",
        AiText::Name => "settings-ai-name",
        AiText::NameHint => "settings-ai-name-hint",
        AiText::NameTaken => "settings-ai-name-taken",
        AiText::Type => "settings-ai-type",
        AiText::TypeHint => "settings-ai-type-hint",
        AiText::Model => "settings-ai-model",
        AiText::ModelHint => "settings-ai-model-hint",
        AiText::ModelHintClaude => "settings-ai-model-hint-claude",
        AiText::ModelHintCodex => "settings-ai-model-hint-codex",
        AiText::ModelsLoad => "settings-ai-models-load",
        AiText::ModelsLoading => "settings-ai-models-loading",
        AiText::ModelsFilter => "settings-ai-models-filter",
        AiText::ModelsEmpty => "settings-ai-models-empty",
        AiText::ModelsNoMatch => "settings-ai-models-no-match",
        AiText::Address => "settings-ai-address",
        AiText::AddressHint => "settings-ai-address-hint",
        AiText::KeyVariable => "settings-ai-key-variable",
        AiText::KeyVariableHint => "settings-ai-key-variable-hint",
        AiText::Auth => "settings-ai-auth",
        AiText::AuthHint => "settings-ai-auth-hint",
        AiText::Headers => "settings-ai-headers",
        AiText::HeadersHint => "settings-ai-headers-hint",
        AiText::HeaderName => "settings-ai-header-name",
        AiText::HeaderValue => "settings-ai-header-value",
        AiText::HeaderAdd => "settings-ai-header-add",
        AiText::HeaderRemove => "settings-ai-header-remove",
        AiText::HeaderSecret => "settings-ai-header-secret",
        AiText::HeaderStored => "settings-ai-header-stored",
        AiText::Offered => "settings-ai-offered",
        AiText::OfferedHint => "settings-ai-offered-hint",
        AiText::OfferedAdd => "settings-ai-offered-add",
        AiText::OfferedImages => "settings-ai-offered-images",
        AiText::Key => "settings-ai-key",
        AiText::KeyHint => "settings-ai-key-hint",
        AiText::KeyPlaceholder => "settings-ai-key-placeholder",
        AiText::KeyRemove => "settings-ai-key-remove",
        AiText::KeyStored => "settings-ai-key-stored",
        AiText::KeyRemoved => "settings-ai-key-removed",
        AiText::UseVariable => "settings-ai-use-variable",
        AiText::Command => "settings-ai-command",
        AiText::CommandHint => "settings-ai-command-hint",
        AiText::Preview => "settings-ai-preview",
        AiText::PreviewHint => "settings-ai-preview-hint",
        AiText::Save => "settings-ai-save",
        AiText::Delete => "settings-ai-delete",
        AiText::DeleteConfirm => "settings-ai-delete-confirm",
        AiText::Cancel => "settings-ai-cancel",
        AiText::Test => "settings-ai-test",
        AiText::TestHint => "settings-ai-test-hint",
        AiText::Testing => "settings-ai-testing",
        AiText::TestOk => "settings-ai-test-ok",
    }
}

/// Selector key of a group of actions in the Fluent files.
fn action_group_key(group: ActionGroup) -> &'static str {
    match group {
        ActionGroup::Tabs => "tabs",
        ActionGroup::Panes => "panes",
        ActionGroup::Clipboard => "clipboard",
        ActionGroup::Blocks => "blocks",
        ActionGroup::Scroll => "scroll",
        ActionGroup::Font => "font",
        ActionGroup::Application => "application",
    }
}

/// Selector key of a group of theme colors in the Fluent files.
fn color_group_key(group: ColorGroup) -> &'static str {
    match group {
        ColorGroup::Terminal => "terminal",
        ColorGroup::Normal => "normal",
        ColorGroup::Bright => "bright",
        ColorGroup::Interface => "interface",
    }
}

/// Selector key of a theme color in the Fluent files.
fn color_key(key: ColorKey) -> &'static str {
    match key {
        ColorKey::Foreground => "foreground",
        ColorKey::Background => "background",
        ColorKey::Cursor => "cursor",
        ColorKey::CursorText => "cursor-text",
        ColorKey::SelectionBackground => "selection-background",
        ColorKey::SelectionForeground => "selection-foreground",
        ColorKey::NormalBlack => "normal-black",
        ColorKey::NormalRed => "normal-red",
        ColorKey::NormalGreen => "normal-green",
        ColorKey::NormalYellow => "normal-yellow",
        ColorKey::NormalBlue => "normal-blue",
        ColorKey::NormalMagenta => "normal-magenta",
        ColorKey::NormalCyan => "normal-cyan",
        ColorKey::NormalWhite => "normal-white",
        ColorKey::BrightBlack => "bright-black",
        ColorKey::BrightRed => "bright-red",
        ColorKey::BrightGreen => "bright-green",
        ColorKey::BrightYellow => "bright-yellow",
        ColorKey::BrightBlue => "bright-blue",
        ColorKey::BrightMagenta => "bright-magenta",
        ColorKey::BrightCyan => "bright-cyan",
        ColorKey::BrightWhite => "bright-white",
        ColorKey::TabBarBackground => "tab-bar-background",
        ColorKey::TabActiveBackground => "tab-active-background",
        ColorKey::TabActiveText => "tab-active-text",
        ColorKey::TabInactiveText => "tab-inactive-text",
        ColorKey::PaneBorder => "pane-border",
        ColorKey::PaneBroadcast => "pane-broadcast",
        ColorKey::PaletteBackground => "palette-background",
        ColorKey::PaletteText => "palette-text",
        ColorKey::PaletteMatch => "palette-match",
        ColorKey::PaletteSelectionBackground => "palette-selection-background",
        ColorKey::BannerBackground => "banner-background",
        ColorKey::BannerText => "banner-text",
        ColorKey::SearchMatchBackground => "search-match-background",
        ColorKey::SearchCurrentBackground => "search-current-background",
        ColorKey::HintLabelForeground => "hint-label-foreground",
        ColorKey::HintLabelBackground => "hint-label-background",
        ColorKey::HintTargetBackground => "hint-target-background",
        ColorKey::HintCheckedBackground => "hint-checked-background",
    }
}

/// Selector key of a theme name error in the Fluent files.
fn name_error_key(error: NameError) -> &'static str {
    match error {
        NameError::Empty => "empty",
        NameError::Invalid => "invalid",
        NameError::Taken => "taken",
    }
}

#[cfg(test)]
mod tests;
