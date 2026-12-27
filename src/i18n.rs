//! UI translations: the language of the user interface and the text of every label.
//!
//! The texts live in one Fluent file per language under `i18n/`, embedded in the
//! binary: `en-US.ftl` is the reference, `fr.ftl` the French translation. [`Msg`] is
//! the API of the code: [`fluent`] maps each variant to its Fluent identifier and
//! arguments through an exhaustive `match`, and the tests check that every identifier
//! exists in every file. A domain has its own enum in a module of `i18n`, declared
//! with `messages!` and held by a variant of [`Msg`] ([`AssistantMsg`], [`SettingsMsg`]).
//!
//! Numbers and dates follow the conventions of the language through ICU4X: the
//! numbers of the Fluent messages ([`text`]), the number fields of the settings
//! ([`format_number`], [`parse_number`]) and the dates ([`format_datetime`]).

use std::sync::LazyLock;

use crate::timeline::export::Format;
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

#[macro_use]
mod macros;
mod assistant;
mod settings;

pub use assistant::AssistantMsg;
pub use settings::{
    AiText, ChoiceMsg, LayoutMsg, ProfileMsg, SettingsField, SettingsGroup, SettingsMsg,
    SettingsSection, SidebarGroup, SnippetHint, SnippetLabel,
};

use crate::config::NotPrivateReason;
use crate::help::shortcuts::{FixedGroup, SheetKey};
use crate::help::tips::Tip;
use crate::input::keybindings::Launch;
use crate::input::{Action, ActionGroup};
use crate::theme::NameError;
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

/// A translatable label. Messages carrying a value have fields.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    // The assistant panel.
    ToggleAssistant,
    /// The texts of the assistant panel.
    Assistant(AssistantMsg),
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
    /// Reminder of the keys of the popup filling a snippet in place.
    SnippetPopupKeys,
    /// Right of a snippet of the palette: it comes from the global folder.
    SnippetGlobal,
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
    /// Button binding a captured shortcut over the other action.
    Replace,
    /// Name of a group of actions in the shortcuts list.
    ActionGroup(ActionGroup),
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
    /// The texts of the settings tab.
    Settings(SettingsMsg),
}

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

/// Fluent identifier of `msg` and its arguments. Exhaustive: a new [`Msg`] variant
/// fails to compile here until it gets an identifier, and the tests then require it
/// in the file of every language.
#[expect(clippy::too_many_lines, reason = "one arm per message")]
fn fluent(msg: &Msg) -> (&'static str, FluentArgs<'_>) {
    let mut args = FluentArgs::new();
    let id = match msg {
        Msg::ToggleAssistant => "toggle-assistant",
        Msg::Assistant(msg) => msg.fluent(&mut args),
        Msg::Settings(msg) => msg.fluent(&mut args),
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
        Msg::SnippetPopupKeys => "snippet-popup-keys",
        Msg::SnippetGlobal => "snippet-global",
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
        Msg::Replace => "replace",
        Msg::ActionGroup(group) => {
            args.set("group", action_group_key(*group));
            "action-group"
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
    };
    (id, args)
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
