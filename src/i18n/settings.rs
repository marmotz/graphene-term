//! The messages of the settings window, and the values which name its sections, fields and
//! choices.

use std::sync::LazyLock;

use fluent_bundle::FluentArgs;

use super::{action_group_key, language_id, name_error_key};
use crate::config::options::{self, Control, Scalar};
use crate::config::{
    AiAuth, AiPreview, AiProviderType, BuiltinEffect, Config, CursorShape, Language,
    MinimumContrast, OnClose, OpenMode, ProgramWrite, QuickTerminalEdge, SshMode, StartupMode,
    TabPosition, UpdateInterval, WindowScope, WindowStartup,
};
use crate::input::ActionGroup;
use crate::theme::{ColorGroup, ColorKey, NameError};
use crate::timeline::triggers::{HighlightMode, TriggerColor, TriggerPreset};

messages! {
    /// A text of the settings window.
    pub enum SettingsMsg {
        AiSettings(text: AiText) => ai_id,
        /// Entry of the default layout choice that sets none.
        NoLayout => "no-layout",
        /// Button adding a folder of snippets to the list.
        Add => "add",
        /// Button removing a folder of snippets from the list.
        Remove => "remove",
        /// Location of the snippet selector: the global folder of snippets.
        SnippetsGlobalRoot => "snippets-global-root",
        /// Location of the snippet selector: the snippets of a project, named by its folder.
        SnippetsProjectRoot { name: String } => "snippets-project-root",
        /// Location of the snippet selector: the current directory of the active pane.
        SnippetsCurrentRoot { path: String } => "snippets-current-root",
        /// Hint under the current directory while it has no snippet folder yet.
        SnippetsCurrentPending => "snippets-current-pending",
        /// Button opening the field that adds a location of snippets.
        SnippetsAddFolder => "snippets-add-folder",
        /// What the field adding a folder accepts.
        SnippetsAddFolderHint => "snippets-add-folder-hint",
        /// The typed folder does not exist.
        SnippetsFolderMissing => "snippets-folder-missing",
        /// Button creating a category (a folder) in the snippet tree.
        SnippetsNewCategory => "snippets-new-category",
        /// Button creating a category inside a category.
        SnippetsSubcategory => "snippets-subcategory",
        /// Button adding a snippet to a category or to the root.
        SnippetsNewSnippet => "snippets-new-snippet",
        /// Name of the root of a location: snippets that are in no category.
        SnippetsNoCategory => "snippets-no-category",
        /// Hint of the search field of the snippet tree.
        SnippetsSearch => "snippets-search",
        /// Button moving a category into another one.
        SnippetsMove => "snippets-move",
        /// Title of the block listing what is wrong in the files of a location.
        SnippetsWarnings => "snippets-warnings",
        /// Title of the folded optional fields of the snippet form.
        SnippetsAdvanced => "snippets-advanced",
        /// A category or snippet name is empty or has a slash.
        SnippetsNameInvalid => "snippets-name-invalid",
        /// A category or snippet name is already used.
        SnippetsNameTaken => "snippets-name-taken",
        /// Confirmation of the deletion of a category or a snippet.
        SnippetsConfirmDelete { name: String } => "snippets-confirm-delete",
        /// Shown under a root that holds nothing.
        SnippetsEmpty => "snippets-empty",
        /// Label of the snippet form.
        SnippetLabel(label: SnippetLabel) => snippet_label_id,
        /// A label of the profile and rule editors.
        ProfileEditor(label: ProfileMsg) => profile_editor_id,
        LayoutEditor(label: LayoutMsg) => layout_editor_id,
        ConfirmDeleteLayout { name: String } => "confirm-delete-layout",
        /// Asks to confirm the deletion of the profile of this name.
        ConfirmDeleteProfile { name: String } => "confirm-delete-profile",
        /// Why a profile name is refused.
        ProfileNameError(error: NameError) => profile_name_error_id,
        /// Short help under a field of the snippet form.
        SnippetHint(hint: SnippetHint) => snippet_hint_id,
        /// Button saving the snippet form.
        SnippetSave => "snippet-save",
        /// Button opening a snippet in the form.
        Edit => "edit",
        /// Under the parameters of the snippet form: where they come from.
        SnippetParamsHint => "snippet-params-hint",
        /// A snippet is ignored: an earlier file defines the name.
        SnippetNoticeDuplicate { name: String } => "snippet-notice-duplicate",
        /// A declared parameter the command does not use.
        SnippetNoticeUnused { snippet: String, param: String } => "snippet-notice-unused",
        /// Heading of the shortcuts of the layouts and the profiles.
        LayoutsAndProfiles => "layouts-and-profiles",
        /// Title of the modes list of the keyboard section.
        ModesTitle => "modes-title",
        ModesHint => "modes-hint",
        NewMode => "new-mode",
        /// Label of the field naming a mode.
        ModeName => "mode-name",
        ModeShortcut => "mode-shortcut",
        ModeNameError(error: NameError) => mode_name_error_id,
        /// Checkbox of a key of a mode: the mode is left once it ran.
        LeaveAfter => "leave-after",
        /// Choice of what a new key of a mode runs.
        AddModeKey => "add-mode-key",
        ConfirmDeleteMode { name: String } => "confirm-delete-mode",
        Restore => "restore",
        /// Sidebar entry of the settings window.
        Section(section: SettingsSection) => section_id,
        /// Title of a group of sections in the sidebar of the settings window.
        SidebarGroup(group: SidebarGroup) => sidebar_group_id,
        /// Title of a group of settings fields.
        SettingsGroup(group: SettingsGroup) => settings_group_id,
        /// Label of a settings field.
        Field(field: SettingsField) => field_id,
        /// Line under a settings field: what it does and its default.
        FieldHint(field: SettingsField) => field_hint_id,
        /// Font family choice that leaves `font.family` empty.
        SystemMonospace => "system-monospace",
        /// Family choice of a bold or italic face that leaves it to the terminal font.
        TerminalFont => "terminal-font",
        /// Style choice that leaves the key of a face empty, with the style it then is.
        DefaultStyle { style: String } => "default-style",
        /// Screen choice under the mouse cursor (`quick_terminal.screen = "active"`).
        ActiveScreen => "active-screen",
        /// Primary screen choice (`quick_terminal.screen = "primary"`).
        PrimaryScreen => "primary-screen",
        /// Profile choice that leaves `profiles.default` empty.
        NoProfile => "no-profile",
        /// Heading of the unknown keys of the file.
        UnknownKeys => "unknown-keys",
        /// An unknown key of the file and its 1-based line.
        KeyAtLine { key: String, line: usize } => "key-at-line",
        /// Note shown when the file cannot be parsed and the settings are disabled.
        FixFileByHand => "fix-file-by-hand",
        /// Why the quick terminal section is disabled under Wayland.
        QuickTerminalUnavailableOnWayland => "quick-terminal-unavailable-on-wayland",
        /// Why the other quick terminal settings are disabled while it is turned off, and
        /// when turning it on applies.
        QuickTerminalDisabled => "quick-terminal-disabled",
        /// An error writing the file, as written.
        CannotSave { error: String } => "cannot-save",
        /// The entry of an effect list for a user shader.
        EffectFile => "effect-file",
        NotAShaderFile => "not-a-shader-file",
        /// Link of the effects section to the guide.
        EffectsGuide => "effects-guide",
        /// A number field holds text that is not a number.
        NotANumber => "not-a-number",
        /// An integer field holds a fractional number.
        NotAWholeNumber => "not-a-whole-number",
        /// A number field is below its minimum.
        AtLeast { min: f64 } => "at-least",
        /// A number field is above its maximum.
        AtMost { max: f64 } => "at-most",
        /// Button setting the shortcut of an empty shortcut field.
        AddShortcut => "add-shortcut",
        /// Tooltip of the button adding a shortcut to an action.
        AddShortcutHint => "add-shortcut-hint",
        /// Button capturing a new shortcut in place of the current one.
        ChangeShortcut => "change-shortcut",
        /// Tooltip of the button removing a shortcut.
        RemoveShortcut => "remove-shortcut",
        /// An action without shortcut.
        NoShortcut => "no-shortcut",
        /// Tooltip of the button giving a modified setting its default back.
        ResetToDefault { value: String } => "reset-to-default",
        /// Checkbox under the search field showing the modified settings only.
        ModifiedOnly => "modified-only",
        /// The page under this filter while no setting is modified.
        NoModifiedSettings => "no-modified-settings",
        /// The page under this filter when the section has no modified setting to show.
        NoModifiedShown => "no-modified-shown",
        /// Button asking to give every modified setting of a section its default back.
        ResetSection => "reset-section",
        /// Confirmation of this reset, naming the settings, separated by commas.
        ConfirmResetSection { names: String } => "confirm-reset-section",
        /// Button of this confirmation.
        ResetSectionConfirm => "reset-section-confirm",
        /// A switch on, as the default of a setting.
        DefaultOn => "default-on",
        /// A switch off, as the default of a setting.
        DefaultOff => "default-off",
        /// An empty text, as the default of a setting.
        DefaultEmpty => "default-empty",
        /// Shown while the next key press is captured as a shortcut.
        PressShortcut => "press-shortcut",
        PressKeys => "press-keys",
        /// A captured shortcut (its key names) is bound to this other action (its label).
        AlreadyUsedBy { shortcut: String, action: String } => "already-used-by",
        /// A captured shortcut (its key names) overlaps the sequence `other`: one starts
        /// the other.
        SequenceConflict { shortcut: String, other: String } => "sequence-conflict",
        /// Hint of the field filtering the shortcuts list by action name.
        FilterActions => "filter-actions",
        /// No action name contains the filter text.
        NoActionMatches => "no-action-matches",
        /// Button capturing a shortcut to find the actions bound to it.
        SearchShortcut => "search-shortcut",
        /// No action is bound to the shortcut searched for.
        NoActionForShortcut => "no-action-for-shortcut",
        /// Heading of a group of actions: its name and the count of its shortcuts.
        ActionGroupCount { group: ActionGroup, count: usize } => action_group_count_id,
        /// Title of the shortcuts list, under the keyboard settings.
        ShortcutsTitle => "settings-shortcuts-title",
        /// Button unfolding every group of the shortcuts list.
        UnfoldAll => "unfold-all",
        /// Button folding every group of the shortcuts list.
        FoldAll => "fold-all",
        // Theme editor of the settings window.
        /// Heading of the theme editor block.
        ThemeEditor => "theme-editor",
        /// What the theme editor is for, under its heading.
        ThemeEditorIntro => "theme-editor-intro",
        /// How to change a color, above the colors.
        ThemeColorsHint => "theme-colors-hint",
        /// A typed color code is not `#rrggbb`.
        InvalidHexColor => "invalid-hex-color",
        /// Button opening the user themes folder.
        OpenThemesFolder => "open-themes-folder",
        /// Button choosing a theme file of another terminal, and title of its dialog.
        ImportTheme => "import-theme",
        /// Heading of the section importing a theme, and what it is for.
        ThemeImport => "theme-import",
        ThemeImportIntro => "theme-import-intro",
        /// What an imported theme not saved yet is.
        ThemeImportPreview => "theme-import-preview",
        /// Label of the name field of an imported theme.
        ThemeImportName => "theme-import-name",
        /// Button saving an imported theme.
        ThemeImportSave => "theme-import-save",
        /// How to change a color of an imported theme, above the colors.
        ThemeImportColorsHint => "theme-import-colors-hint",
        /// A user theme has the name of the imported one.
        ThemeImportTaken { name: String } => "theme-import-taken",
        /// A built-in theme has the name of the imported one.
        ThemeImportBuiltIn { name: String } => "theme-import-built-in",
        /// Button saving an imported theme over the one of its name.
        ThemeImportReplace => "theme-import-replace",
        /// The chosen theme file cannot be read.
        ThemeImportReadError { error: String } => "theme-import-read-error",
        /// The chosen theme file is too large.
        ThemeImportTooLarge => "theme-import-too-large",
        /// The chosen file is not a valid property list or TOML document.
        ThemeImportSyntaxError { error: String } => "theme-import-syntax-error",
        /// The chosen file has neither a background nor a text color.
        ThemeImportNoColors => "theme-import-no-colors",
        /// A color of the imported file which is left out.
        ThemeImportUnsupportedColor { key: String, value: String } => "theme-import-unsupported-color",
        /// A file the imported theme includes, which is not read.
        ThemeImportInclude { file: String } => "theme-import-include",
        /// Count of the warnings of an import which are not listed.
        ThemeImportMoreWarnings { count: usize } => "theme-import-more-warnings",
        /// Label of the theme editor's theme selector.
        EditedTheme => "edited-theme",
        /// Button copying the edited theme to a new user theme.
        Duplicate => "duplicate",
        /// Button renaming the edited user theme.
        Rename => "rename",
        /// Button deleting the edited user theme.
        Delete => "delete",
        /// Label of the name field of a copy or a rename.
        NewThemeName => "new-theme-name",
        /// Button confirming the name of a copy or a rename.
        Confirm => "confirm",
        /// Confirmation of the deletion of this theme.
        ConfirmDeleteTheme { name: String } => "confirm-delete-theme",
        /// Hint shown for a built-in theme, which cannot be changed.
        BuiltInTheme => "built-in-theme",
        /// Checkbox leaving the selection foreground empty.
        KeepTextColor => "keep-text-color",
        /// Heading of a group of colors.
        ThemeColorGroup(group: ColorGroup) => theme_color_group_id,
        /// Label of a theme color.
        ThemeColor(key: ColorKey) => theme_color_id,
        /// Why a theme name is refused.
        ThemeNameError(error: NameError) => theme_name_error_id,
        SshHostPlaceholder => "ssh-host-placeholder",
        SshHostAdd => "ssh-host-add",
        SshHostNew => "ssh-host-new",
        SshHostRemove => "ssh-host-remove",
        SshHostsEmpty => "ssh-hosts-empty",
        SshHostsHint => "ssh-hosts-hint",
        HistoryStateOff => "history-state-off",
        HistoryStateStarting => "history-state-starting",
        HistoryStateActive => "history-state-active",
        /// Paused by a locked keychain, with the blocks waiting in memory.
        HistoryStatePaused { count: usize } => "history-state-paused",
        HistoryNoKeychain => "history-no-keychain",
        HistoryLocked => "history-locked",
        HistoryKeyMissing => "history-key-missing",
        /// Why the history cannot be used, as told by what failed.
        HistoryFailed { detail: String } => "history-failed",
        /// Size of the database on disk, in MiB.
        HistorySize { size: f64 } => "history-size",
        HistoryUnlock => "history-unlock",
        HistoryRetry => "history-retry",
        /// Button asking to erase everything, before its confirmation.
        HistoryEraseAsk => "history-erase-ask",
        HistoryEraseAll => "history-erase-all",
        HistoryEraseConfirm => "history-erase-confirm",
        HistoryEraseCancel => "history-erase-cancel",
        FontFallbackHint => "font-fallback-hint",
        FontFallbackEmpty => "font-fallback-empty",
        FontFallbackAdd => "font-fallback-add",
        FontFallbackRemove => "font-fallback-remove",
        HistoryHostsHint => "history-hosts-hint",
        HistoryHostsEmpty => "history-hosts-empty",
        HistoryHostAdd => "history-host-add",
        /// A host entry which is not `user@host`.
        HistoryHostInvalid => "history-host-invalid",
        HistoryCommandsHint => "history-commands-hint",
        HistoryCommandsEmpty => "history-commands-empty",
        HistoryCommandAdd => "history-command-add",
        HistoryDirectoriesHint => "history-directories-hint",
        HistoryDirectoriesEmpty => "history-directories-empty",
        HistoryDirectoryAdd => "history-directory-add",
        /// A directory entry which is not a full path.
        HistoryDirectoryInvalid => "history-directory-invalid",
        HistoryEntryRemove => "history-entry-remove",
        OpenRulesHint => "open-rules-hint",
        OpenRulesEmpty => "open-rules-empty",
        OpenRuleExtensions => "open-rule-extensions",
        OpenRuleCommand => "open-rule-command",
        OpenRuleMode => "open-rule-mode",
        OpenRuleAdd => "open-rule-add",
        OpenRuleRemove => "open-rule-remove",
        OpenRuleNeedsExtensions => "open-rule-needs-extensions",
        OpenRuleNeedsCommand => "open-rule-needs-command",
        OpenRuleOpenQuote => "open-rule-open-quote",
        HintPatternsHint => "hint-patterns-hint",
        SecretRulesHint => "secret-rules-hint",
        SecretRulesOwn => "secret-rules-own",
        SecretRulesBuiltIn => "secret-rules-built-in",
        SecretRuleNew => "secret-rule-new",
        SecretRuleName => "secret-rule-name",
        SecretRuleIgnore => "secret-rule-ignore",
        SecretRuleIgnoreHint => "secret-rule-ignore-hint",
        SecretRuleIgnoreInvalid => "secret-rule-ignore-invalid",
        SecretRuleRegex => "secret-rule-regex",
        SecretRuleAdd => "secret-rule-add",
        SecretRuleRemove => "secret-rule-remove",
        SecretRuleReset => "secret-rule-reset",
        SecretRuleNeedsName => "secret-rule-needs-name",
        SecretRuleNameTaken => "secret-rule-name-taken",
        SecretRuleNeedsRegex => "secret-rule-needs-regex",
        SecretRuleInvalid => "secret-rule-invalid",
        SecretRuleMatchesEmpty => "secret-rule-matches-empty",
        HintPatternsEmpty => "hint-patterns-empty",
        HintPatternName => "hint-pattern-name",
        HintPatternRegex => "hint-pattern-regex",
        HintPatternAdd => "hint-pattern-add",
        /// Name of a built-in trigger.
        TriggerPreset(preset: TriggerPreset) => trigger_preset_id,
        /// What a built-in trigger looks for, under its switch in the settings.
        TriggerPresetDescription(preset: TriggerPreset) => trigger_preset_description_id,
        /// What a match of a trigger does, in the settings.
        TriggerHighlightsMatch(color: TriggerColor) => trigger_highlights_match_id,
        TriggerHighlightsLine(color: TriggerColor) => trigger_highlights_line_id,
        TriggerNotifies => "trigger-notifies",
        TriggerBookmarks => "trigger-bookmarks",
        TriggerDoesNothing => "trigger-does-nothing",
        TriggersEmpty => "triggers-empty",
        TriggersGuide => "triggers-guide",
        ConfirmDeleteTrigger { name: String } => "confirm-delete-trigger",
        TriggerAdd => "trigger-add",
        TriggerEdit => "trigger-edit",
        TriggerCustomize => "trigger-customize",
        TriggerEditorNew => "trigger-editor-new",
        TriggerEditorExisting => "trigger-editor-existing",
        TriggerName => "trigger-name",
        TriggerPattern => "trigger-pattern",
        TriggerRegex => "trigger-regex",
        TriggerCaseSensitive => "trigger-case-sensitive",
        TriggerInvalidRegex => "trigger-invalid-regex",
        TriggerHighlight => "trigger-highlight",
        TriggerHighlightMode(mode: HighlightMode) => trigger_highlight_mode_id,
        TriggerColor(color: TriggerColor) => trigger_color_id,
        TriggerNotify => "trigger-notify",
        TriggerBookmark => "trigger-bookmark",
        TriggerSave => "trigger-save",
        TriggerPreviewTitle => "trigger-preview-title",
        TriggerPreviewCount { count: usize, capped: bool } => trigger_preview_count_id,
        TriggerPreviewNone => "trigger-preview-none",
        HintPatternRemove => "hint-pattern-remove",
        HintPatternNeedsName => "hint-pattern-needs-name",
        HintPatternNeedsRegex => "hint-pattern-needs-regex",
        HintPatternInvalid => "hint-pattern-invalid",
        HintPatternMatchesEmpty => "hint-pattern-matches-empty",
        // Settings lists.
        /// An entry of a choice list of the settings, for the value it writes.
        Choice(choice: ChoiceMsg) => choice_id,
    }
}

/// A section of the settings window, in sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsSection {
    #[default]
    Theme,
    Font,
    Cursor,
    Effects,
    Window,
    Tabs,
    Presentation,
    Scrollback,
    Blocks,
    History,
    Selection,
    Links,
    Hints,
    Secrets,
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
    /// The section named `key`, its identifier between processes.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|section| section_key(*section) == key)
    }

    /// The name of the section between processes, read back by [`Self::from_key`].
    pub fn key(self) -> &'static str {
        section_key(self)
    }

    /// Every section, in sidebar order.
    pub const ALL: [SettingsSection; 26] = [
        SettingsSection::Theme,
        SettingsSection::Font,
        SettingsSection::Cursor,
        SettingsSection::Effects,
        SettingsSection::Window,
        SettingsSection::Tabs,
        SettingsSection::Presentation,
        SettingsSection::Scrollback,
        SettingsSection::Blocks,
        SettingsSection::History,
        SettingsSection::Selection,
        SettingsSection::Links,
        SettingsSection::Hints,
        SettingsSection::Secrets,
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

/// A titled group of sections in the sidebar of the settings window.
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
                SettingsSection::Presentation,
            ],
            SidebarGroup::Terminal => &[
                SettingsSection::Scrollback,
                SettingsSection::Blocks,
                SettingsSection::History,
                SettingsSection::Selection,
                SettingsSection::Links,
                SettingsSection::Hints,
                SettingsSection::Secrets,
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

/// A titled group of fields in a section of the settings window.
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
    HistoryState,
    HistoryHosts,
    HistoryCommands,
    HistoryDirectories,
    OpenRules,
    HintPatterns,
    SecretRules,
    FontFaces,
    FontFallback,
    ProfileList,
    Rules,
    LayoutList,
    BuiltInTriggers,
    OwnTriggers,
    Providers,
    FailedBlocks,
}

impl SettingsGroup {
    #[cfg(test)]
    pub const ALL: [SettingsGroup; 27] = [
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
        SettingsGroup::HistoryState,
        SettingsGroup::HistoryHosts,
        SettingsGroup::HistoryCommands,
        SettingsGroup::HistoryDirectories,
        SettingsGroup::OpenRules,
        SettingsGroup::HintPatterns,
        SettingsGroup::SecretRules,
        SettingsGroup::FontFaces,
        SettingsGroup::FontFallback,
        SettingsGroup::ProfileList,
        SettingsGroup::Rules,
        SettingsGroup::LayoutList,
        SettingsGroup::BuiltInTriggers,
        SettingsGroup::OwnTriggers,
        SettingsGroup::Providers,
        SettingsGroup::FailedBlocks,
    ];
}

/// A field of the settings window, one per setting of the file but the keyboard
/// shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsField {
    Language,
    FontFamily,
    FontSize,
    FontLineHeight,
    FontLetterSpacing,
    FontLigatures,
    FontFeatures,
    FontBoldFamily,
    FontBoldStyle,
    FontItalicFamily,
    FontItalicStyle,
    FontBoldItalicFamily,
    FontBoldItalicStyle,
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
    StandardMarks,
    SubshellIntegration,
    BlocksShowDuration,
    BlocksShowExitCode,
    BlocksShowStartTime,
    BlocksRerunButton,
    BlocksCopyCommandButton,
    BlocksCopyOutputButton,
    BlocksMenuButton,
    BlocksFailureDashes,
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
    /// Whether tabs show an icon of their program.
    TabIcons,
    /// "Follow the system appearance": sets or removes `theme.light` and `theme.dark`.
    ThemeFollow,
    ThemeName,
    ThemeLight,
    ThemeDark,
    ThemeMinimumContrast,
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
    HistoryEnabled,
    HistoryMaxSizeMb,
    HistoryMaxAgeDays,
    SnippetsProject,
    SshIntegration,
    DefaultProfile,
    HelpTips,
    PresentationTextSize,
    PresentationShowKeys,
    PresentationMuteNotifications,
    PresentationMaskSecrets,
    AiEnabled,
    AiProvider,
}

impl SettingsField {
    /// Every field.
    pub const ALL: [SettingsField; 85] = [
        SettingsField::Language,
        SettingsField::FontFamily,
        SettingsField::FontSize,
        SettingsField::FontLineHeight,
        SettingsField::FontLetterSpacing,
        SettingsField::FontLigatures,
        SettingsField::FontFeatures,
        SettingsField::FontBoldFamily,
        SettingsField::FontBoldStyle,
        SettingsField::FontItalicFamily,
        SettingsField::FontItalicStyle,
        SettingsField::FontBoldItalicFamily,
        SettingsField::FontBoldItalicStyle,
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
        SettingsField::StandardMarks,
        SettingsField::SubshellIntegration,
        SettingsField::BlocksShowDuration,
        SettingsField::BlocksShowExitCode,
        SettingsField::BlocksShowStartTime,
        SettingsField::BlocksRerunButton,
        SettingsField::BlocksCopyCommandButton,
        SettingsField::BlocksCopyOutputButton,
        SettingsField::BlocksMenuButton,
        SettingsField::BlocksFailureDashes,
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
        SettingsField::TabIcons,
        SettingsField::ThemeFollow,
        SettingsField::ThemeName,
        SettingsField::ThemeLight,
        SettingsField::ThemeDark,
        SettingsField::ThemeMinimumContrast,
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
        SettingsField::HistoryEnabled,
        SettingsField::HistoryMaxSizeMb,
        SettingsField::HistoryMaxAgeDays,
        SettingsField::SnippetsProject,
        SettingsField::SshIntegration,
        SettingsField::DefaultProfile,
        SettingsField::HelpTips,
        SettingsField::PresentationTextSize,
        SettingsField::PresentationShowKeys,
        SettingsField::PresentationMuteNotifications,
        SettingsField::PresentationMaskSecrets,
        SettingsField::AiEnabled,
        SettingsField::AiProvider,
    ];
}

/// Labels and hints of the layout editor of the settings window.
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
    NoGroup,
    NewGroupName,
    GroupName,
    GroupColor,
    GroupCollapsed,
}

impl LayoutMsg {
    #[cfg(test)]
    pub const ALL: [LayoutMsg; 25] = [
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
        LayoutMsg::NoGroup,
        LayoutMsg::NewGroupName,
        LayoutMsg::GroupName,
        LayoutMsg::GroupColor,
        LayoutMsg::GroupCollapsed,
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
            Self::NoGroup => "no-group",
            Self::NewGroupName => "new-group-name",
            Self::GroupName => "group-name",
            Self::GroupColor => "group-color",
            Self::GroupCollapsed => "group-collapsed",
        }
    }
}

/// Labels and hints of the profile and rule editors of the settings window.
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
    LineHeight,
    LetterSpacing,
    FallbackFonts,
    GlobalValue,
    CustomValue,
    LineHeightInvalid,
    LetterSpacingInvalid,
    Colors,
    AddColor,
    TabColor,
    NoTabColor,
    TabColorHint,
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
    pub const ALL: [ProfileMsg; 42] = [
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
        ProfileMsg::LineHeight,
        ProfileMsg::LetterSpacing,
        ProfileMsg::FallbackFonts,
        ProfileMsg::GlobalValue,
        ProfileMsg::CustomValue,
        ProfileMsg::LineHeightInvalid,
        ProfileMsg::LetterSpacingInvalid,
        ProfileMsg::Colors,
        ProfileMsg::AddColor,
        ProfileMsg::TabColor,
        ProfileMsg::NoTabColor,
        ProfileMsg::TabColorHint,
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
            Self::LineHeight => "line-height",
            Self::LetterSpacing => "letter-spacing",
            Self::FallbackFonts => "fallback-fonts",
            Self::GlobalValue => "global-value",
            Self::CustomValue => "custom-value",
            Self::LineHeightInvalid => "line-height-invalid",
            Self::LetterSpacingInvalid => "letter-spacing-invalid",
            Self::Colors => "colors",
            Self::AddColor => "add-color",
            Self::TabColor => "tab-color",
            Self::NoTabColor => "no-tab-color",
            Self::TabColorHint => "tab-color-hint",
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

/// A label of the snippet form of the settings window.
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
    MinimumContrast(MinimumContrast),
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
    MinimumContrast,
    ProgramWrite,
    SshMode,
    OpenMode,
    WindowScope,
    AiProviderType,
    AiPreview,
    AiAuth
);

fn ai_id(text: &AiText, _: &mut FluentArgs) -> &'static str {
    ai_key(*text)
}

fn snippet_label_id(label: &SnippetLabel, args: &mut FluentArgs) -> &'static str {
    args.set("label", label.key());
    "snippet-label"
}

fn profile_editor_id(label: &ProfileMsg, args: &mut FluentArgs) -> &'static str {
    args.set("label", label.key());
    "profile-editor"
}

fn layout_editor_id(label: &LayoutMsg, args: &mut FluentArgs) -> &'static str {
    args.set("label", label.key());
    "layout-editor"
}

fn profile_name_error_id(error: &NameError, args: &mut FluentArgs) -> &'static str {
    args.set("error", name_error_key(*error));
    "profile-name-error"
}

fn snippet_hint_id(hint: &SnippetHint, args: &mut FluentArgs) -> &'static str {
    args.set("hint", hint.key());
    "snippet-hint"
}

fn mode_name_error_id(error: &NameError, args: &mut FluentArgs) -> &'static str {
    args.set("error", name_error_key(*error));
    "mode-name-error"
}

fn section_id(section: &SettingsSection, args: &mut FluentArgs) -> &'static str {
    args.set("section", section_key(*section));
    "settings-section"
}

fn sidebar_group_id(group: &SidebarGroup, args: &mut FluentArgs) -> &'static str {
    args.set("group", sidebar_group_key(*group));
    "settings-sidebar-group"
}

fn settings_group_id(group: &SettingsGroup, args: &mut FluentArgs) -> &'static str {
    args.set("group", group_key(*group));
    "settings-group"
}

fn field_id(field: &SettingsField, args: &mut FluentArgs) -> &'static str {
    args.set("field", field_key(*field));
    "settings-field"
}

fn field_hint_id(field: &SettingsField, args: &mut FluentArgs) -> &'static str {
    args.set("field", field_key(*field));
    if let Some(default) = number_default(*field) {
        args.set("default", default);
    }
    "settings-field-hint"
}

fn action_group_count_id(
    group: &ActionGroup,
    count: &usize,
    args: &mut FluentArgs,
) -> &'static str {
    args.set("group", action_group_key(*group));
    args.set("count", *count);
    "action-group-count"
}

fn theme_color_group_id(group: &ColorGroup, args: &mut FluentArgs) -> &'static str {
    args.set("group", color_group_key(*group));
    "theme-color-group"
}

fn theme_color_id(key: &ColorKey, args: &mut FluentArgs) -> &'static str {
    args.set("key", color_key(*key));
    "theme-color"
}

fn theme_name_error_id(error: &NameError, args: &mut FluentArgs) -> &'static str {
    args.set("error", name_error_key(*error));
    "theme-name-error"
}

fn trigger_preset_id(preset: &TriggerPreset, _: &mut FluentArgs) -> &'static str {
    match preset {
        TriggerPreset::Errors => "trigger-preset-errors",
        TriggerPreset::Warnings => "trigger-preset-warnings",
        TriggerPreset::BuildFinished => "trigger-preset-build-finished",
        TriggerPreset::Password => "trigger-preset-password",
    }
}

fn trigger_preset_description_id(preset: &TriggerPreset, args: &mut FluentArgs) -> &'static str {
    args.set("preset", preset.id());
    "trigger-preset-description"
}

fn trigger_highlights_match_id(color: &TriggerColor, args: &mut FluentArgs) -> &'static str {
    args.set("color", color.name());
    "trigger-highlights-match"
}

fn trigger_highlights_line_id(color: &TriggerColor, args: &mut FluentArgs) -> &'static str {
    args.set("color", color.name());
    "trigger-highlights-line"
}

fn trigger_highlight_mode_id(mode: &HighlightMode, args: &mut FluentArgs) -> &'static str {
    args.set("mode", mode.name());
    "trigger-highlight-mode"
}

fn trigger_color_id(color: &TriggerColor, args: &mut FluentArgs) -> &'static str {
    args.set("color", color.name());
    "trigger-color"
}

fn trigger_preview_count_id(count: &usize, capped: &bool, args: &mut FluentArgs) -> &'static str {
    args.set("count", *count as i64);
    if *capped {
        "trigger-preview-capped"
    } else {
        "trigger-preview-count"
    }
}

fn choice_id(choice: &ChoiceMsg, args: &mut FluentArgs) -> &'static str {
    choice_fluent(*choice, args)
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
        ChoiceMsg::MinimumContrast(choice) => {
            args.set(
                "choice",
                match choice {
                    MinimumContrast::Off => "off",
                    MinimumContrast::Readable => "readable",
                    MinimumContrast::Strong => "strong",
                },
            );
            "choice-minimum-contrast"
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
        SettingsGroup::HistoryState => "history-state",
        SettingsGroup::HistoryHosts => "history-hosts",
        SettingsGroup::HistoryCommands => "history-commands",
        SettingsGroup::HistoryDirectories => "history-directories",
        SettingsGroup::OpenRules => "open-rules",
        SettingsGroup::HintPatterns => "hint-patterns",
        SettingsGroup::SecretRules => "secret-rules",
        SettingsGroup::FontFaces => "font-faces",
        SettingsGroup::FontFallback => "font-fallback",
        SettingsGroup::ProfileList => "profile-list",
        SettingsGroup::Rules => "rules",
        SettingsGroup::LayoutList => "layout-list",
        SettingsGroup::BuiltInTriggers => "built-in-triggers",
        SettingsGroup::OwnTriggers => "own-triggers",
        SettingsGroup::Providers => "providers",
        SettingsGroup::FailedBlocks => "failed-blocks",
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
        SettingsSection::Blocks => "blocks",
        SettingsSection::History => "history",
        SettingsSection::Cursor => "cursor",
        SettingsSection::Effects => "effects",
        SettingsSection::Selection => "selection",
        SettingsSection::Links => "links",
        SettingsSection::Hints => "hints",
        SettingsSection::Secrets => "secrets",
        SettingsSection::Tabs => "tabs",
        SettingsSection::Presentation => "presentation",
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

/// The default of a number or slider field, shown in its hint; `None` for the other
/// fields, whose hint names their default itself.
fn number_default(field: SettingsField) -> Option<f64> {
    static DEFAULTS: LazyLock<Config> = LazyLock::new(Config::default);
    let option = options::spec(field)?;
    if !matches!(option.control, Control::Number(_) | Control::Slider { .. }) {
        return None;
    }
    match (option.get)(&DEFAULTS) {
        Scalar::Integer(value) => Some(value as f64),
        Scalar::Float(value) => Some(value),
        Scalar::Bool(_) | Scalar::Text(_) => None,
    }
}

/// Selector key of a settings field in the Fluent files.
fn field_key(field: SettingsField) -> &'static str {
    match field {
        SettingsField::Language => "language",
        SettingsField::FontFamily => "font-family",
        SettingsField::FontSize => "font-size",
        SettingsField::FontLineHeight => "font-line-height",
        SettingsField::FontLetterSpacing => "font-letter-spacing",
        SettingsField::FontLigatures => "font-ligatures",
        SettingsField::FontFeatures => "font-features",
        SettingsField::FontBoldFamily => "font-bold-family",
        SettingsField::FontBoldStyle => "font-bold-style",
        SettingsField::FontItalicFamily => "font-italic-family",
        SettingsField::FontItalicStyle => "font-italic-style",
        SettingsField::FontBoldItalicFamily => "font-bold-italic-family",
        SettingsField::FontBoldItalicStyle => "font-bold-italic-style",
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
        SettingsField::StandardMarks => "standard-marks",
        SettingsField::SubshellIntegration => "subshell-integration",
        SettingsField::BlocksShowDuration => "blocks-show-duration",
        SettingsField::BlocksShowExitCode => "blocks-show-exit-code",
        SettingsField::BlocksShowStartTime => "blocks-show-start-time",
        SettingsField::BlocksRerunButton => "blocks-rerun-button",
        SettingsField::BlocksCopyCommandButton => "blocks-copy-command-button",
        SettingsField::BlocksCopyOutputButton => "blocks-copy-output-button",
        SettingsField::BlocksMenuButton => "blocks-menu-button",
        SettingsField::BlocksFailureDashes => "blocks-failure-dashes",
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
        SettingsField::TabIcons => "tab-icons",
        SettingsField::ThemeFollow => "theme-follow",
        SettingsField::ThemeName => "theme-name",
        SettingsField::ThemeLight => "theme-light",
        SettingsField::ThemeDark => "theme-dark",
        SettingsField::ThemeMinimumContrast => "theme-minimum-contrast",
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
        SettingsField::HistoryEnabled => "history-enabled",
        SettingsField::HistoryMaxSizeMb => "history-max-size-mb",
        SettingsField::HistoryMaxAgeDays => "history-max-age-days",
        SettingsField::SnippetsProject => "snippets-project",
        SettingsField::SshIntegration => "ssh-integration",
        SettingsField::DefaultProfile => "default-profile",
        SettingsField::HelpTips => "help-tips",
        SettingsField::PresentationTextSize => "presentation-text-size",
        SettingsField::PresentationShowKeys => "presentation-show-keys",
        SettingsField::PresentationMuteNotifications => "presentation-mute-notifications",
        SettingsField::PresentationMaskSecrets => "presentation-mask-secrets",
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

#[cfg(test)]
pub(super) mod tests;
