use super::*;

const DIRECTIONS: [Direction; 4] = [
    Direction::Left,
    Direction::Right,
    Direction::Up,
    Direction::Down,
];
const TARGETS: [CloseTarget; 5] = [
    CloseTarget::Pane,
    CloseTarget::Tab,
    CloseTarget::Window,
    CloseTarget::QuickTerminal,
    CloseTarget::Restart,
];

/// Index of the variant, through an exhaustive match: a new variant fails to compile
/// here until it gets an index, and `all_messages` must then cover it.
#[expect(clippy::too_many_lines, reason = "one arm per message")]
fn variant_index(msg: &Msg) -> usize {
    match msg {
        Msg::Copy => 0,
        Msg::Paste => 1,
        Msg::ScrollPageUp => 2,
        Msg::ScrollPageDown => 3,
        Msg::ScrollLineUp => 325,
        Msg::ScrollLineDown => 326,
        Msg::MoveTabLeft => 327,
        Msg::MoveTabRight => 328,
        Msg::ScrollToTop => 4,
        Msg::ScrollToBottom => 5,
        Msg::FontSizeIncrease => 6,
        Msg::FontSizeDecrease => 7,
        Msg::FontSizeReset => 8,
        Msg::FontSizeResetAll => 103,
        Msg::PreviousBlock => 9,
        Msg::NextBlock => 10,
        Msg::CopyCommand => 11,
        Msg::CopyOutput => 12,
        Msg::ToggleFold => 13,
        Msg::ToggleFoldAll => 14,
        Msg::NewTab => 15,
        Msg::ClosePane => 16,
        Msg::NextTab => 17,
        Msg::PreviousTab => 18,
        Msg::GoToTab(_) => 19,
        Msg::SplitRight => 20,
        Msg::SplitDown => 21,
        Msg::FocusPane(_) => 22,
        Msg::ResizePane(_) => 23,
        Msg::NextPane => 24,
        Msg::PreviousPane => 25,
        Msg::ToggleZoom => 26,
        Msg::ToggleBroadcastAll => 68,
        Msg::ZoomPane => 61,
        Msg::UnzoomPane => 62,
        Msg::SplitVertical => 63,
        Msg::SplitHorizontal => 64,
        Msg::Themes => 65,
        Msg::MoreThemes => 86,
        Msg::FoldBlock => 66,
        Msg::UnfoldBlock => 67,
        Msg::CommandPalette => 27,
        Msg::EqualisePanes => 28,
        Msg::DetachPane => 29,
        Msg::RenameTab => 100,
        Msg::SaveAsLayout => 218,
        Msg::Launch(_) => 226,
        Msg::DefaultProfileEntry(_) => 227,
        Msg::LayoutsAndProfiles => 228,
        Msg::ReplaceLayoutTitle(_) => 219,
        Msg::ReplaceLayoutMessage => 220,
        Msg::TabEntry { .. } => 30,
        Msg::PalettePlaceholder => 40,
        Msg::PaneEntry { .. } => 31,
        Msg::ConfirmCloseTitle(_) => 32,
        Msg::ProgramsRunning(_) => 33,
        Msg::Close => 34,
        Msg::Cancel => 35,
        Msg::UpdateAvailable(_) => 36,
        Msg::OpenRelease => 37,
        Msg::IgnoreVersion => 38,
        Msg::LinesHidden(_) => 39,
        Msg::OpenSettings => 41,
        Msg::CloseTab => 59,
        Msg::Quit => 60,
        Msg::QuitQuickTerminal => 128,
        Msg::RestartGraphene => 163,
        Msg::Section(_) => 42,
        Msg::SidebarGroup(_) => 348,
        Msg::Field(_) => 43,
        Msg::SystemMonospace => 44,
        Msg::UnknownKeys => 45,
        Msg::KeyAtLine { .. } => 46,
        Msg::FixFileByHand => 47,
        Msg::CannotSave(_) => 48,
        Msg::NotANumber => 49,
        Msg::EffectFile => 194,
        Msg::NotAShaderFile => 195,
        Msg::EffectsGuide => 196,
        Msg::NotAWholeNumber => 50,
        Msg::AtLeast(_) => 51,
        Msg::AtMost(_) => 52,
        Msg::AddShortcut => 53,
        Msg::AddShortcutHint => 104,
        Msg::ChangeShortcut => 99,
        Msg::RemoveShortcut => 54,
        Msg::NoShortcut => 55,
        Msg::PressShortcut => 56,
        Msg::AlreadyUsedBy { .. } => 57,
        Msg::PressKeys => 336,
        Msg::SequenceConflict { .. } => 337,
        Msg::Replace => 58,
        Msg::ThemeEditor => 69,
        Msg::EditedTheme => 70,
        Msg::Duplicate => 71,
        Msg::Rename => 72,
        Msg::Delete => 73,
        Msg::NewThemeName => 74,
        Msg::Confirm => 75,
        Msg::ConfirmDeleteTheme(_) => 76,
        Msg::BuiltInTheme => 77,
        Msg::KeepTextColor => 78,
        Msg::ThemeColorGroup(_) => 79,
        Msg::ThemeColor(_) => 80,
        Msg::ThemeNameError(_) => 81,
        Msg::ThemeEditorIntro => 82,
        Msg::ThemeColorsHint => 83,
        Msg::InvalidHexColor => 84,
        Msg::OpenThemesFolder => 85,
        Msg::SecretAnswer => 87,
        Msg::SecretAuthor => 88,
        Msg::SecretGraphene => 89,
        Msg::FilterActions => 90,
        Msg::NoActionMatches => 91,
        Msg::SearchShortcut => 92,
        Msg::NoActionForShortcut => 93,
        Msg::CommandFinished => 94,
        Msg::CommandFailed(_) => 95,
        Msg::Bell => 96,
        Msg::ShowPane => 97,
        Msg::QuickTerminalUnavailableOnWayland => 98,
        Msg::ActiveScreen => 101,
        Msg::PrimaryScreen => 102,
        Msg::ProgramExited(_) => 103,
        Msg::OpenSearch => 105,
        Msg::SearchPlaceholder => 106,
        Msg::InvalidRegex => 107,
        Msg::SearchZoneBoth => 108,
        Msg::SearchZoneCommand => 109,
        Msg::SearchZoneOutput => 110,
        Msg::SearchStatusAll => 111,
        Msg::SearchStatusSuccess => 112,
        Msg::SearchStatusFailure => 113,
        Msg::QuickTerminalDisabled => 114,
        Msg::DurationSeconds(_) => 115,
        Msg::DurationMinutes { .. } => 116,
        Msg::DurationHours { .. } => 117,
        Msg::ExportSucceeded => 234,
        Msg::ExportFailed(_) => 235,
        Msg::ExportBlock => 236,
        Msg::ExportTitle(_) => 237,
        Msg::ExportFormat(_) => 238,
        Msg::ExportTooLarge(_) => 239,
        Msg::ExportPictureFailed(_) => 240,
        Msg::ExportCopyFailed(_) => 241,
        Msg::ExportSave => 242,
        Msg::ExportSaveFailed(_) => 243,
        Msg::Config(_) => 118,
        Msg::MoreConfigErrors { .. } => 119,
        Msg::Choice(_) => 120,
        Msg::LocalPrograms => 121,
        Msg::KeepInBackground => 122,
        Msg::StopAll => 123,
        Msg::DontAskAgain => 124,
        Msg::SshDialogTitle(_) => 205,
        Msg::SshDialogMessage => 206,
        Msg::SshKeepCache => 207,
        Msg::SshNoTrace => 208,
        Msg::SshDisable => 209,
        Msg::SshUnsupported { .. } => 210,
        Msg::TmuxSession(_) => 349,
        Msg::TmuxConnecting => 350,
        Msg::TmuxHost => 351,
        Msg::TmuxWindows => 352,
        Msg::TmuxHint => 353,
        Msg::TmuxDetach => 354,
        Msg::TmuxDetaching => 355,
        Msg::TmuxForceExit => 356,
        Msg::TmuxTooOld(_) => 357,
        Msg::TmuxTab { .. } => 358,
        Msg::TmuxNested => 359,
        Msg::ToggleAssistant => 360,
        Msg::AssistantExplain => 381,
        Msg::AssistantFix => 382,
        Msg::AssistantSuggest => 383,
        Msg::AssistantAskAbout => 384,
        Msg::AssistantTitle => 361,
        Msg::AssistantLocal => 362,
        Msg::AssistantRemote => 363,
        Msg::AssistantChecking => 364,
        Msg::AssistantNoProvider => 365,
        Msg::AssistantYou => 366,
        Msg::AssistantSent => 367,
        Msg::AssistantWillSend => 368,
        Msg::AssistantHistory => 369,
        Msg::AssistantSendClear(_) => 370,
        Msg::AssistantSecretsHint => 371,
        Msg::AssistantAlsoSends(_) => 372,
        Msg::AssistantAddition(_) => 373,
        Msg::AssistantPlaceholder => 374,
        Msg::AssistantSend => 375,
        Msg::AssistantWaiting => 376,
        Msg::AssistantCancelled => 377,
        Msg::AssistantError(_) => 378,
        Msg::AiSettings(_) => 385,
        Msg::AssistantInsert => 379,
        Msg::AssistantRefusal(_) => 380,
        Msg::AssistantExecute => 386,
        Msg::AssistantDefaultModel => 387,
        Msg::AssistantImageError(_) => 388,
        Msg::AssistantImageHint => 389,
        Msg::AssistantImagesNotMasked => 390,
        Msg::AssistantRemoveImage => 391,
        Msg::AssistantRemoveImages => 392,
        Msg::SshHostPlaceholder => 211,
        Msg::SshHostAdd => 212,
        Msg::SshHostRemove => 213,
        Msg::SshHostsEmpty => 214,
        Msg::NoProfile => 217,
        Msg::SshHostsHint => 215,
        Msg::SshHostNew => 216,
        Msg::Reopen => 125,
        Msg::WindowsInBackground(_) => 126,
        Msg::LocalProgramsRefused { .. } => 127,
        Msg::VersionInstalled(_) => 129,
        Msg::Restart => 130,
        Msg::ActionGroup(_) => 131,
        Msg::ActionGroupCount { .. } => 132,
        Msg::UnfoldAll => 133,
        Msg::FoldAll => 134,
        Msg::ToggleHelp => 135,
        Msg::HelpBack => 136,
        Msg::HelpForward => 137,
        Msg::HelpOnline => 138,
        Msg::HelpSearch => 139,
        Msg::HelpNoResults => 140,
        Msg::FieldHint(_) => 141,
        Msg::HelpLearnMore => 142,
        Msg::HelpLightTheme => 143,
        Msg::HelpDarkTheme => 144,
        Msg::HelpClearSearch => 145,
        Msg::HelpResults(_) => 146,
        Msg::ShowShortcuts => 147,
        Msg::HelpShortcutsIntro => 148,
        Msg::HelpFilterShortcuts => 149,
        Msg::HelpEditShortcuts => 150,
        Msg::HelpNoShortcut => 151,
        Msg::HelpOr => 152,
        Msg::HelpShortcutsGuide => 153,
        Msg::HelpSheetGroup(_) => 154,
        Msg::HelpSheetKey(_) => 155,
        Msg::ActionDescription(_) => 156,
        Msg::PaletteHelp => 157,
        Msg::ModeResize => 329,
        Msg::ModePanes => 330,
        Msg::ModeTabs => 331,
        Msg::ModeScroll => 332,
        Msg::SwitchToMode(_) => 333,
        Msg::EnterMode(_) => 335,
        Msg::ExitMode => 334,
        Msg::ModesTitle => 338,
        Msg::ModesHint => 339,
        Msg::NewMode => 340,
        Msg::ModeName => 341,
        Msg::ModeShortcut => 347,
        Msg::ModeNameError(_) => 342,
        Msg::LeaveAfter => 343,
        Msg::AddModeKey => 344,
        Msg::ConfirmDeleteMode(_) => 345,
        Msg::Restore => 346,
        Msg::ShowWelcome => 158,
        Msg::TipBadge => 159,
        Msg::TipTitle(_) => 160,
        Msg::TipText(_) => 161,
        Msg::TipViaPalette => 162,
        Msg::PasteCleaned => 395,
        Msg::HiddenCharactersRefused(_) => 396,
        Msg::SshDialogOrigin(_) => 407,
        Msg::WhatsNewTitle => 164,
        Msg::WhatsNewSince(_) => 165,
        Msg::WhatsNewAll => 166,
        Msg::ChangeGroup(_) => 167,
        Msg::FixesCount(_) => 168,
        Msg::InsertSnippet => 169,
        Msg::SnippetGlobal => 170,
        Msg::SnippetsPlaceholder => 171,
        Msg::Add => 172,
        Msg::Remove => 173,
        Msg::SnippetsProjectRoot(_) => 174,
        Msg::SnippetsAdvanced => 175,
        Msg::SnippetsAddFolder => 176,
        Msg::SnippetsAddFolderHint => 177,
        Msg::SnippetsFolderMissing => 178,
        Msg::SnippetsCreateProjectDir => 179,
        Msg::SnippetsNewCategory => 180,
        Msg::SnippetsGlobalRoot => 181,
        Msg::SnippetsNewSnippet => 182,
        Msg::SnippetsNameInvalid => 183,
        Msg::SnippetsNameTaken => 184,
        Msg::SnippetsConfirmDelete(_) => 185,
        Msg::SnippetsEmpty => 186,
        Msg::SnippetLabel(_) => 187,
        Msg::ProfileEditor(_) => 229,
        Msg::ConfirmDeleteProfile(_) => 230,
        Msg::ProfileNameError(_) => 231,
        Msg::LayoutEditor(_) => 232,
        Msg::ConfirmDeleteLayout(_) => 233,
        Msg::SnippetSave => 188,
        Msg::Edit => 189,
        Msg::SnippetParamsHint => 190,
        Msg::SnippetNoticeDuplicate(_) => 191,
        Msg::SnippetNoticeUnused { .. } => 192,
        Msg::SnippetHint(_) => 193,
        Msg::ShortcutsTitle => 197,
        Msg::SettingsGroup(_) => 198,
        Msg::SnippetsSubcategory => 199,
        Msg::SnippetsNoCategory => 200,
        Msg::SnippetsSearch => 201,
        Msg::SnippetsMove => 202,
        Msg::SnippetsWarnings => 203,
        Msg::SnippetPopupKeys => 204,
        Msg::StartupPlaceholder => 221,
        Msg::RestoreLastSession => 222,
        Msg::EmptyWindow => 223,
        Msg::LayoutTag => 224,
        Msg::NoLayout => 225,
        Msg::OpenRulesHint => 244,
        Msg::OpenRulesEmpty => 245,
        Msg::OpenRuleExtensions => 246,
        Msg::OpenRuleCommand => 247,
        Msg::OpenRuleMode => 248,
        Msg::OpenRuleAdd => 249,
        Msg::OpenRuleRemove => 250,
        Msg::OpenRuleNeedsExtensions => 251,
        Msg::OpenRuleNeedsCommand => 252,
        Msg::OpenRuleOpenQuote => 253,
        Msg::HintPatternsHint => 257,
        Msg::HintPatternsEmpty => 258,
        Msg::HintPatternName => 259,
        Msg::HintPatternRegex => 260,
        Msg::HintPatternAdd => 261,
        Msg::HintPatternRemove => 262,
        Msg::HintPatternNeedsName => 263,
        Msg::HintPatternNeedsRegex => 264,
        Msg::HintPatternInvalid => 265,
        Msg::HintPatternMatchesEmpty => 266,
        Msg::Hints => 254,
        Msg::HintOpen => 255,
        Msg::HintInsert => 256,
        Msg::HintHelp => 267,
        Msg::HintCheck => 268,
        Msg::HintChecked(_) => 269,
        Msg::ToggleBookmark => 270,
        Msg::NameBookmark => 275,
        Msg::PreviousBookmark => 271,
        Msg::NextBookmark => 272,
        Msg::BookmarkBlock => 273,
        Msg::RemoveBookmark => 274,
        Msg::ListBookmarks => 276,
        Msg::BookmarksPlaceholder => 277,
        Msg::ToggleStructuredView => 278,
        Msg::ShowAsFormat(_) => 279,
        Msg::ShowAsText => 280,
        Msg::StructuredText => 281,
        Msg::StructuredTable => 282,
        Msg::StructuredFilter => 283,
        Msg::StructuredSlow => 284,
        Msg::CopyValue => 285,
        Msg::CopyRow => 286,
        Msg::CopySubtree => 287,
        Msg::CopyPath => 288,
        Msg::CopyAll => 289,
        Msg::CopyAllShown => 290,
        Msg::CopyAllData => 291,
        Msg::ExportData => 292,
        Msg::ExportShown => 293,
        Msg::ExportAllData => 294,
        Msg::TriggerPreset(_) => 295,
        Msg::TriggerPresetDescription(_) => 296,
        Msg::TriggerHighlightsMatch(_) => 297,
        Msg::TriggerHighlightsLine(_) => 298,
        Msg::TriggerNotifies => 299,
        Msg::TriggerBookmarks => 300,
        Msg::TriggerDoesNothing => 301,
        Msg::TriggersEmpty => 302,
        Msg::TriggersGuide => 303,
        Msg::ConfirmDeleteTrigger(_) => 304,
        Msg::TriggerAdd => 305,
        Msg::TriggerEdit => 306,
        Msg::TriggerCustomize => 307,
        Msg::TriggerEditorNew => 308,
        Msg::TriggerEditorExisting => 309,
        Msg::TriggerName => 310,
        Msg::TriggerPattern => 311,
        Msg::TriggerRegex => 312,
        Msg::TriggerCaseSensitive => 313,
        Msg::TriggerInvalidRegex => 314,
        Msg::TriggerHighlight => 315,
        Msg::TriggerNotify => 316,
        Msg::TriggerBookmark => 317,
        Msg::TriggerSave => 318,
        Msg::TriggerPreviewTitle => 319,
        Msg::TriggerPreviewNone => 320,
        Msg::TriggerHighlightMode(_) => 321,
        Msg::TriggerColor(_) => 322,
        Msg::TriggerPreviewCount { .. } => 323,
        Msg::CreateTrigger => 324,
        Msg::ConfigKeyIgnored(_) => 393,
        Msg::ViewSettings => 394,
        Msg::PasteDialogTitle(_) => 397,
        Msg::PasteDialogMessage => 398,
        Msg::PreviewMoreLines(_) => 399,
        Msg::ProgramCopied => 400,
        Msg::ProgramCopyRefused => 401,
        Msg::Copied => 402,
        Msg::ClipboardDialogTitle => 403,
        Msg::ClipboardDialogMessage => 404,
        Msg::OpenLinksDialogTitle(_) => 405,
        Msg::OpenLinksDialogMessage => 406,
    }
}
const VARIANT_COUNT: usize = 408;

/// Every entry of a choice list, by list, through an exhaustive match: a new kind
/// fails to compile here until it is listed.
fn choice_lists() -> Vec<Vec<ChoiceMsg>> {
    fn list<T: Copy + Into<ChoiceMsg>>(values: &[(&str, T)]) -> Vec<ChoiceMsg> {
        values.iter().map(|&(_, value)| value.into()).collect()
    }
    let lists = vec![
        list(&Language::VALUES),
        list(&CursorShape::VALUES),
        list(&TabPosition::VALUES),
        list(&StartupMode::VALUES),
        list(&WindowStartup::VALUES),
        list(&UpdateInterval::VALUES),
        list(&QuickTerminalEdge::VALUES),
        list(&OnClose::VALUES),
        list(&ProgramWrite::VALUES),
        list(&SshMode::VALUES),
        list(&OpenMode::VALUES),
        [
            None,
            Some(BuiltinEffect::Glide),
            Some(BuiltinEffect::Fade),
            Some(BuiltinEffect::Crt),
        ]
        .map(ChoiceMsg::Effect)
        .to_vec(),
        list(&WindowScope::VALUES),
        list(&AiProviderType::VALUES),
        list(&AiPreview::VALUES),
        list(&AiAuth::VALUES),
    ];
    for (i, choices) in lists.iter().enumerate() {
        let index = match choices[0] {
            ChoiceMsg::Language(_) => 0,
            ChoiceMsg::CursorShape(_) => 1,
            ChoiceMsg::TabPosition(_) => 2,
            ChoiceMsg::StartupMode(_) => 3,
            ChoiceMsg::WindowStartup(_) => 4,
            ChoiceMsg::UpdateInterval(_) => 5,
            ChoiceMsg::QuickTerminalEdge(_) => 6,
            ChoiceMsg::OnClose(_) => 7,
            ChoiceMsg::ProgramWrite(_) => 8,
            ChoiceMsg::SshMode(_) => 9,
            ChoiceMsg::OpenMode(_) => 10,
            ChoiceMsg::Effect(_) => 11,
            ChoiceMsg::WindowScope(_) => 12,
            ChoiceMsg::AiProviderType(_) => 13,
            ChoiceMsg::AiPreview(_) => 14,
            ChoiceMsg::AiAuth(_) => 15,
        };
        assert_eq!(index, i);
    }
    lists
}

/// Index of the configuration error, through an exhaustive match: a new variant
/// fails to compile here until `config_messages` covers it.
fn config_index(detail: &ConfigMsg) -> usize {
    match detail {
        ConfigMsg::Syntax(_) => 0,
        ConfigMsg::CannotRead(_) => 1,
        ConfigMsg::CannotReadTheme(_) => 2,
        ConfigMsg::CannotWrite(_) => 3,
        ConfigMsg::UnknownKey(_) => 4,
        ConfigMsg::MustBeTable(_) => 5,
        ConfigMsg::KeybindingsMoved(_) => 6,
        ConfigMsg::InvalidValue { .. } => 7,
        ConfigMsg::OutOfRange { .. } => 8,
        ConfigMsg::AboveMaximum { .. } => 9,
        ConfigMsg::UnknownInterval { .. } => 10,
        ConfigMsg::UnknownTheme { .. } => 11,
        ConfigMsg::ThemeNotFound(_) => 12,
        ConfigMsg::InvalidThemeName(_) => 13,
        ConfigMsg::ThemeExists(_) => 14,
        ConfigMsg::HotkeyNoKey(_) => 15,
        ConfigMsg::HotkeyTaken(_) => 16,
        ConfigMsg::HotkeyFailed(_) => 17,
        ConfigMsg::NoConfigDir => 18,
        ConfigMsg::UnknownEffect { .. } => 19,
        ConfigMsg::EffectShader { .. } => 20,
        ConfigMsg::UnknownSshMode { .. } => 21,
        ConfigMsg::UnknownSshHostMode { .. } => 22,
        ConfigMsg::UnknownProfile(_) => 23,
        ConfigMsg::UnknownProfileTheme(_) => 24,
        ConfigMsg::UnknownLayout(_) => 25,
        ConfigMsg::UnknownLayoutProfile(_) => 26,
        ConfigMsg::LayoutNotOpened(_) => 27,
        ConfigMsg::InvalidLayoutName(_) => 28,
        ConfigMsg::NoDefaultLayout => 29,
        ConfigMsg::InvalidRule { .. } => 30,
        ConfigMsg::RuleMissingKey { .. } => 31,
        ConfigMsg::InvalidOpenRule { .. } => 32,
        ConfigMsg::InvalidHintPattern { .. } => 33,
        ConfigMsg::InvalidTrigger { .. } => 34,
        ConfigMsg::UnknownProvider(_) => 35,
        ConfigMsg::ProviderMissingKey { .. } => 36,
        ConfigMsg::ProviderUnusedKey { .. } => 37,
        ConfigMsg::ApiKeyInFile(_) => 38,
        ConfigMsg::MustBeTableList(_) => 39,
    }
}
const CONFIG_COUNT: usize = 40;

/// Index of the reason, through an exhaustive match: a new variant fails to
/// compile here until `reasons` covers it.
fn reason_index(reason: &ValueError) -> usize {
    match reason {
        ValueError::Detail(_) => 0,
        ValueError::NotANumber => 1,
        ValueError::NotNegative => 2,
        ValueError::AtLeast(_) => 3,
        ValueError::GreaterThanZero => 4,
        ValueError::NotEmpty => 5,
        ValueError::InvalidFeature(_) => 6,
        ValueError::EmptyScreen => 7,
        ValueError::UnknownModifier { .. } => 8,
        ValueError::MissingKey(_) => 9,
        ValueError::UnknownKeyName { .. } => 10,
        ValueError::UnknownAction(_) => 11,
        ValueError::ColorNotString => 12,
        ValueError::NotAColor(_) => 13,
        ValueError::VariableName => 14,
        ValueError::FontSize { .. } => 15,
        ValueError::Direction => 16,
        ValueError::Ratio => 17,
        ValueError::TabTables => 18,
        ValueError::NotString => 19,
        ValueError::SequencePrefix(_) => 20,
        ValueError::EscapeReserved => 21,
        ValueError::SequenceInMode => 22,
        ValueError::UnknownMode(_) => 23,
        ValueError::ModeName => 24,
        ValueError::NotOneOf { .. } => 25,
        ValueError::ProviderName => 26,
        ValueError::BaseUrl => 27,
        ValueError::RemoteHttp => 28,
        ValueError::HeaderName => 29,
        ValueError::HeaderReserved => 30,
        ValueError::HeaderSecret => 31,
        ValueError::HeaderValue => 32,
        ValueError::HeaderTwice => 33,
        ValueError::ModelList => 35,
        ValueError::ModelTwice => 36,
        ValueError::HeaderList => 34,
    }
}
const REASON_COUNT: usize = 37;

/// Every reason of a rejected value.
fn reasons() -> Vec<ValueError> {
    vec![
        ValueError::Detail("invalid type: string, expected a boolean".into()),
        ValueError::Direction,
        ValueError::Ratio,
        ValueError::TabTables,
        ValueError::NotOneOf {
            value: "gemini".into(),
            expected: "\"openai\", \"codex\"".into(),
        },
        ValueError::ProviderName,
        ValueError::BaseUrl,
        ValueError::RemoteHttp,
        ValueError::HeaderName,
        ValueError::HeaderReserved,
        ValueError::HeaderSecret,
        ValueError::HeaderValue,
        ValueError::HeaderTwice,
        ValueError::ModelList,
        ValueError::ModelTwice,
        ValueError::HeaderList,
        ValueError::NotANumber,
        ValueError::NotNegative,
        ValueError::AtLeast(1.0),
        ValueError::GreaterThanZero,
        ValueError::NotEmpty,
        ValueError::NotString,
        ValueError::SequencePrefix("Ctrl+A".into()),
        ValueError::EscapeReserved,
        ValueError::SequenceInMode,
        ValueError::UnknownMode("git".into()),
        ValueError::ModeName,
        ValueError::InvalidFeature("liga=x".into()),
        ValueError::EmptyScreen,
        ValueError::UnknownModifier {
            modifier: "Hyper".into(),
            shortcut: "Hyper+C".into(),
        },
        ValueError::MissingKey("Ctrl+".into()),
        ValueError::UnknownKeyName {
            key: "PgUp".into(),
            shortcut: "Ctrl+PgUp".into(),
        },
        ValueError::UnknownAction("fly".into()),
        ValueError::ColorNotString,
        ValueError::NotAColor("#12".into()),
        ValueError::VariableName,
        ValueError::FontSize {
            min: 6.0,
            max: 72.0,
        },
    ]
}

/// Every configuration error, with every reason of a rejected value.
#[expect(clippy::too_many_lines, reason = "list of every message")]
fn config_messages() -> Vec<ConfigMsg> {
    let mut messages = vec![
        ConfigMsg::Syntax("expected `]`".into()),
        ConfigMsg::CannotRead("Permission denied (os error 13)".into()),
        ConfigMsg::CannotReadTheme("Permission denied (os error 13)".into()),
        ConfigMsg::CannotWrite("No space left on device (os error 28)".into()),
        ConfigMsg::NoConfigDir,
        ConfigMsg::UnknownProvider("work".into()),
        ConfigMsg::ProviderMissingKey {
            path: "ai.providers.work".into(),
            key: "model".into(),
        },
        ConfigMsg::ProviderUnusedKey {
            path: "ai.providers.work.command".into(),
            kind: "openai".into(),
        },
        ConfigMsg::ApiKeyInFile("ai.providers.work.api_key".into()),
        ConfigMsg::UnknownProfile("work".into()),
        ConfigMsg::UnknownProfileTheme("neon".into()),
        ConfigMsg::UnknownLayout("dev".into()),
        ConfigMsg::UnknownLayoutProfile("prod".into()),
        ConfigMsg::LayoutNotOpened("dev".into()),
        ConfigMsg::NoDefaultLayout,
        ConfigMsg::InvalidLayoutName("a/b".into()),
        ConfigMsg::UnknownKey("font.sise".into()),
        ConfigMsg::MustBeTable("font".into()),
        ConfigMsg::MustBeTableList("links.open".into()),
        ConfigMsg::KeybindingsMoved("keybindings.toml".into()),
        ConfigMsg::OutOfRange {
            path: "font.size".into(),
            value: 1234.5,
            min: 6.0,
            max: 72.0,
            used: 72.0,
        },
        ConfigMsg::AboveMaximum {
            path: "scrollback.lines".into(),
            value: 2_000_000.0,
            max: 1_000_000.0,
        },
        ConfigMsg::UnknownInterval {
            path: "updates.interval".into(),
            value: "hourly".into(),
            expected: "\"auto\", \"daily\"".into(),
        },
        ConfigMsg::EffectShader {
            path: "effects.cursor".into(),
            message: "unexpected token".into(),
        },
        ConfigMsg::UnknownEffect {
            path: "effects.cursor".into(),
            value: "sparks".into(),
            expected: "\"off\", \"glide\"".into(),
        },
        ConfigMsg::UnknownSshMode {
            path: "ssh.integration".into(),
            value: "always".into(),
            expected: "\"cache\", \"off\"".into(),
            used: "cache".into(),
        },
        ConfigMsg::UnknownSshHostMode {
            path: "ssh.hosts.\"prod\"".into(),
            value: "always".into(),
            expected: "\"cache\", \"off\"".into(),
        },
        ConfigMsg::UnknownTheme {
            name: "nope".into(),
            fallback: "graphene-night".into(),
        },
        ConfigMsg::ThemeNotFound("nope".into()),
        ConfigMsg::InvalidThemeName("a/b".into()),
        ConfigMsg::ThemeExists("mine".into()),
        ConfigMsg::HotkeyNoKey("Ctrl+€".into()),
        ConfigMsg::HotkeyTaken("Ctrl+`".into()),
        ConfigMsg::HotkeyFailed("no X11 connection".into()),
        ConfigMsg::RuleMissingKey {
            path: "profiles.rules[0]".into(),
            key: "when".into(),
        },
    ];
    messages.extend(
        [
            TriggerError::MissingKey("name".into()),
            TriggerError::NotText,
            TriggerError::NotBoolean,
            TriggerError::Regex,
            TriggerError::NotOnPreset,
            TriggerError::Unknown {
                value: "pink".into(),
                expected: "red, cyan".into(),
            },
        ]
        .map(|reason| ConfigMsg::InvalidTrigger {
            path: "trigger[0].color".into(),
            reason,
        }),
    );
    messages.extend(
        [
            OpenRuleError::Extensions,
            OpenRuleError::Command,
            OpenRuleError::UnclosedQuote,
            OpenRuleError::Mode {
                value: "tab".into(),
                expected: "\"auto\", \"pane\"".into(),
            },
        ]
        .map(|reason| ConfigMsg::InvalidOpenRule {
            path: "links.open[0].mode".into(),
            reason,
        }),
    );
    messages.extend(
        [
            HintPatternError::MissingKey("regex".into()),
            HintPatternError::Name,
            HintPatternError::Regex,
            HintPatternError::MatchesEmpty,
        ]
        .map(|reason| ConfigMsg::InvalidHintPattern {
            path: "hints.patterns[0]".into(),
            reason,
        }),
    );
    let rule_errors = [
        RuleError::ExpectedCondition,
        RuleError::UnknownField("uid".into()),
        RuleError::ExpectedOperator,
        RuleError::ExpectedString,
        RuleError::UnterminatedString,
        RuleError::ExpectedParenthesis,
        RuleError::Unexpected('x'),
        RuleError::TooDeep,
    ];
    messages.extend(
        rule_errors
            .into_iter()
            .map(|reason| ConfigMsg::InvalidRule {
                path: "profiles.rules[0].when".into(),
                column: 6,
                reason,
            }),
    );
    messages.extend(reasons().into_iter().map(|reason| ConfigMsg::InvalidValue {
        path: "font.size".into(),
        reason,
    }));
    messages
}

fn ssh_unsupported(reason: &str) -> Msg {
    Msg::SshUnsupported {
        host: "me@prod".into(),
        reason: reason.into(),
        detail: "sh".into(),
    }
}

/// Every variant, with every value of its enum fields.
#[expect(clippy::too_many_lines, reason = "list of every message")]
fn all_messages() -> Vec<Msg> {
    let refused = |reason| Msg::LocalProgramsRefused {
        dir: "/tmp/graphene-1000".into(),
        reason,
    };
    let mut messages = vec![
        Msg::Copy,
        Msg::Paste,
        Msg::ScrollPageUp,
        Msg::ScrollPageDown,
        Msg::ScrollLineUp,
        Msg::ScrollLineDown,
        Msg::MoveTabLeft,
        Msg::MoveTabRight,
        Msg::ScrollToTop,
        Msg::ScrollToBottom,
        Msg::FontSizeIncrease,
        Msg::FontSizeDecrease,
        Msg::FontSizeReset,
        Msg::FontSizeResetAll,
        Msg::PreviousBlock,
        Msg::NextBlock,
        Msg::CopyCommand,
        Msg::CopyOutput,
        Msg::ToggleFold,
        Msg::ToggleFoldAll,
        Msg::OpenSearch,
        Msg::Hints,
        Msg::HintOpen,
        Msg::HintHelp,
        Msg::HintCheck,
        Msg::HintChecked(2),
        Msg::HintInsert,
        Msg::SearchPlaceholder,
        Msg::InvalidRegex,
        Msg::SearchZoneBoth,
        Msg::SearchZoneCommand,
        Msg::SearchZoneOutput,
        Msg::SearchStatusAll,
        Msg::SearchStatusSuccess,
        Msg::SearchStatusFailure,
        Msg::NewTab,
        Msg::CloseTab,
        Msg::ClosePane,
        Msg::NextTab,
        Msg::PreviousTab,
        Msg::GoToTab(3),
        Msg::SplitRight,
        Msg::SplitDown,
        Msg::NextPane,
        Msg::PreviousPane,
        Msg::ToggleZoom,
        Msg::ToggleBroadcastAll,
        Msg::ZoomPane,
        Msg::UnzoomPane,
        Msg::SplitVertical,
        Msg::SplitHorizontal,
        Msg::Themes,
        Msg::MoreThemes,
        Msg::FoldBlock,
        Msg::UnfoldBlock,
        Msg::ToggleBookmark,
        Msg::ToggleStructuredView,
        Msg::ShowAsFormat("JSON".to_owned()),
        Msg::ShowAsText,
        Msg::StructuredText,
        Msg::StructuredTable,
        Msg::StructuredFilter,
        Msg::StructuredSlow,
        Msg::CopyValue,
        Msg::CopyRow,
        Msg::CopySubtree,
        Msg::CopyPath,
        Msg::CopyAll,
        Msg::CopyAllShown,
        Msg::CopyAllData,
        Msg::ExportData,
        Msg::ExportShown,
        Msg::ExportAllData,
        Msg::NameBookmark,
        Msg::PreviousBookmark,
        Msg::NextBookmark,
        Msg::ListBookmarks,
        Msg::CreateTrigger,
        Msg::BookmarksPlaceholder,
        Msg::BookmarkBlock,
        Msg::RemoveBookmark,
        Msg::CommandPalette,
        Msg::InsertSnippet,
        Msg::SnippetsPlaceholder,
        Msg::SnippetPopupKeys,
        Msg::StartupPlaceholder,
        Msg::RestoreLastSession,
        Msg::EmptyWindow,
        Msg::LayoutTag,
        Msg::NoLayout,
        Msg::SnippetGlobal,
        Msg::Add,
        Msg::Remove,
        Msg::SnippetsGlobalRoot,
        Msg::SnippetsProjectRoot("my-project".into()),
        Msg::SnippetsAddFolder,
        Msg::SnippetsAddFolderHint,
        Msg::SnippetsFolderMissing,
        Msg::SnippetsCreateProjectDir,
        Msg::SnippetsNewCategory,
        Msg::SnippetsSubcategory,
        Msg::SnippetsNoCategory,
        Msg::SnippetsSearch,
        Msg::SnippetsMove,
        Msg::SnippetsWarnings,
        Msg::SnippetsAdvanced,
        Msg::SnippetsNewSnippet,
        Msg::SnippetsNameInvalid,
        Msg::SnippetsNameTaken,
        Msg::SnippetsConfirmDelete("my-snippet".into()),
        Msg::SnippetsEmpty,
        Msg::SnippetSave,
        Msg::Edit,
        Msg::SnippetParamsHint,
        Msg::SnippetNoticeDuplicate("my-snippet".into()),
        Msg::SnippetNoticeUnused {
            snippet: "my-snippet".into(),
            param: "branch".into(),
        },
        Msg::EqualisePanes,
        Msg::DetachPane,
        Msg::RenameTab,
        Msg::SaveAsLayout,
        Msg::Launch(Launch::OpenLayout("dev".into())),
        Msg::Launch(Launch::NewTab("work".into())),
        Msg::Launch(Launch::SplitRight("work".into())),
        Msg::Launch(Launch::SplitDown("work".into())),
        Msg::DefaultProfileEntry("work".into()),
        Msg::LayoutsAndProfiles,
        Msg::ReplaceLayoutTitle("dev".into()),
        Msg::ReplaceLayoutMessage,
        Msg::OpenSettings,
        Msg::Quit,
        Msg::QuitQuickTerminal,
        Msg::RestartGraphene,
        Msg::ToggleHelp,
        Msg::HelpBack,
        Msg::HelpForward,
        Msg::HelpOnline,
        Msg::HelpSearch,
        Msg::HelpNoResults,
        Msg::HelpLearnMore,
        Msg::HelpLightTheme,
        Msg::HelpDarkTheme,
        Msg::HelpClearSearch,
        Msg::HelpResults(1),
        Msg::HelpResults(12),
        Msg::ShowShortcuts,
        Msg::ShowWelcome,
        Msg::HelpShortcutsIntro,
        Msg::HelpFilterShortcuts,
        Msg::HelpEditShortcuts,
        Msg::HelpNoShortcut,
        Msg::HelpOr,
        Msg::HelpShortcutsGuide,
        Msg::PalettePlaceholder,
        Msg::SecretAnswer,
        Msg::SecretAuthor,
        Msg::SecretGraphene,
        Msg::TabEntry {
            tab: 2,
            title: "~/dev".into(),
        },
        Msg::PaneEntry {
            tab: 2,
            pane: 3,
            title: "vim".into(),
        },
        Msg::ProgramsRunning(vec!["vim".into()]),
        Msg::ProgramsRunning(vec!["vim".into(), "cargo".into()]),
        Msg::Close,
        Msg::Cancel,
        Msg::KeepInBackground,
        Msg::StopAll,
        Msg::DontAskAgain,
        Msg::SshDialogTitle("deploy@prod".into()),
        Msg::SshDialogOrigin("me@bastion".into()),
        Msg::SshDialogMessage,
        Msg::SshKeepCache,
        Msg::SshNoTrace,
        Msg::SshDisable,
        Msg::SshHostPlaceholder,
        Msg::SshHostAdd,
        Msg::SshHostRemove,
        Msg::SshHostsEmpty,
        Msg::SshHostsHint,
        Msg::SshHostNew,
        Msg::OpenRulesHint,
        Msg::OpenRulesEmpty,
        Msg::OpenRuleExtensions,
        Msg::OpenRuleCommand,
        Msg::OpenRuleMode,
        Msg::OpenRuleAdd,
        Msg::OpenRuleRemove,
        Msg::OpenRuleNeedsExtensions,
        Msg::OpenRuleNeedsCommand,
        Msg::OpenRuleOpenQuote,
        Msg::HintPatternsHint,
        Msg::HintPatternsEmpty,
        Msg::HintPatternName,
        Msg::HintPatternRegex,
        Msg::HintPatternAdd,
        Msg::TriggerPreset(TriggerPreset::Errors),
        Msg::TriggerPreset(TriggerPreset::Warnings),
        Msg::TriggerPreset(TriggerPreset::BuildFinished),
        Msg::TriggerPreset(TriggerPreset::Password),
        Msg::TriggerPresetDescription(TriggerPreset::Errors),
        Msg::TriggerPresetDescription(TriggerPreset::Warnings),
        Msg::TriggerPresetDescription(TriggerPreset::BuildFinished),
        Msg::TriggerPresetDescription(TriggerPreset::Password),
        Msg::TriggerHighlightsMatch(TriggerColor::Red),
        Msg::TriggerHighlightsLine(TriggerColor::Red),
        Msg::TriggerNotifies,
        Msg::TriggerBookmarks,
        Msg::TriggerDoesNothing,
        Msg::TriggersEmpty,
        Msg::TriggersGuide,
        Msg::ConfirmDeleteTrigger("Deploy".into()),
        Msg::TriggerAdd,
        Msg::TriggerEdit,
        Msg::TriggerCustomize,
        Msg::TriggerEditorNew,
        Msg::TriggerEditorExisting,
        Msg::TriggerName,
        Msg::TriggerPattern,
        Msg::TriggerRegex,
        Msg::TriggerCaseSensitive,
        Msg::TriggerInvalidRegex,
        Msg::TriggerHighlight,
        Msg::TriggerNotify,
        Msg::TriggerBookmark,
        Msg::TriggerSave,
        Msg::TriggerPreviewTitle,
        Msg::TriggerPreviewNone,
        Msg::TriggerHighlightMode(HighlightMode::Line),
        Msg::TriggerColor(TriggerColor::Red),
        Msg::TriggerPreviewCount {
            count: 1,
            capped: false,
        },
        Msg::TriggerPreviewCount {
            count: 3,
            capped: true,
        },
        Msg::HintPatternRemove,
        Msg::HintPatternNeedsName,
        Msg::HintPatternNeedsRegex,
        Msg::HintPatternInvalid,
        Msg::HintPatternMatchesEmpty,
        ssh_unsupported("shell"),
        ssh_unsupported("base64"),
        ssh_unsupported("write"),
        ssh_unsupported("package"),
        Msg::Reopen,
        Msg::WindowsInBackground(1),
        Msg::WindowsInBackground(3),
        Msg::UpdateAvailable("v0.2.0".into()),
        Msg::OpenRelease,
        Msg::IgnoreVersion,
        Msg::VersionInstalled("0.6.0".into()),
        Msg::Restart,
        Msg::LocalPrograms,
        refused(NotPrivateReason::Symlink),
        refused(NotPrivateReason::NotADirectory),
        refused(NotPrivateReason::OtherOwner),
        Msg::LinesHidden(1),
        Msg::LinesHidden(42),
        Msg::SystemMonospace,
        Msg::NoProfile,
        Msg::ActiveScreen,
        Msg::PrimaryScreen,
        Msg::UnknownKeys,
        Msg::KeyAtLine {
            key: "font.sise".into(),
            line: 12,
        },
        Msg::FixFileByHand,
        Msg::QuickTerminalUnavailableOnWayland,
        Msg::QuickTerminalDisabled,
        Msg::CannotSave("config.toml: cannot write the file: denied".into()),
        Msg::NotANumber,
        Msg::EffectFile,
        Msg::NotAShaderFile,
        Msg::EffectsGuide,
        Msg::NotAWholeNumber,
        Msg::AtLeast(6.0),
        Msg::AtMost(72.0),
        Msg::DurationSeconds(42),
        Msg::DurationMinutes {
            minutes: 2,
            seconds: 13,
        },
        Msg::DurationHours {
            hours: 1,
            minutes: 5,
        },
        Msg::ExportSucceeded,
        Msg::ExportFailed(2),
        Msg::ExportBlock,
        Msg::ExportTitle(1),
        Msg::ExportTitle(3),
        Msg::ExportTooLarge(8192),
        Msg::ExportPictureFailed("lost".into()),
        Msg::ExportCopyFailed("busy".into()),
        Msg::ExportSave,
        Msg::ExportSaveFailed("denied".into()),
        Msg::AddShortcut,
        Msg::AddShortcutHint,
        Msg::ChangeShortcut,
        Msg::RemoveShortcut,
        Msg::NoShortcut,
        Msg::PressShortcut,
        Msg::AlreadyUsedBy {
            shortcut: "Ctrl+C".into(),
            action: "Copy".into(),
        },
        Msg::PressKeys,
        Msg::SequenceConflict {
            shortcut: "Ctrl+A".into(),
            other: "Ctrl+A V".into(),
        },
        Msg::Replace,
        Msg::FilterActions,
        Msg::NoActionMatches,
        Msg::SearchShortcut,
        Msg::NoActionForShortcut,
        Msg::ShortcutsTitle,
        Msg::UnfoldAll,
        Msg::FoldAll,
        Msg::ThemeEditor,
        Msg::ThemeEditorIntro,
        Msg::ThemeColorsHint,
        Msg::InvalidHexColor,
        Msg::OpenThemesFolder,
        Msg::EditedTheme,
        Msg::Duplicate,
        Msg::Rename,
        Msg::Delete,
        Msg::NewThemeName,
        Msg::Confirm,
        Msg::ConfirmDeleteTheme("my-theme".into()),
        Msg::BuiltInTheme,
        Msg::KeepTextColor,
        Msg::CommandFinished,
        Msg::CommandFailed(2),
        Msg::Bell,
        Msg::ShowPane,
        Msg::ProgramExited(Exit::Code(1)),
        Msg::ProgramExited(Exit::Signal(9)),
        Msg::ProgramExited(Exit::Unknown),
        Msg::MoreConfigErrors {
            first: "config.toml:3: unknown key `a`".into(),
            more: 2,
        },
        Msg::ConfigKeyIgnored("config.toml:3: unknown key `a`".into()),
        Msg::ViewSettings,
        Msg::PasteDialogTitle(2),
        Msg::PasteDialogMessage,
        Msg::PreviewMoreLines(3),
        Msg::ProgramCopied,
        Msg::ProgramCopyRefused,
        Msg::Copied,
        Msg::ClipboardDialogTitle,
        Msg::ClipboardDialogMessage,
        Msg::OpenLinksDialogTitle(2),
        Msg::OpenLinksDialogMessage,
    ];
    messages.extend(DIRECTIONS.map(Msg::FocusPane));
    messages.extend(DIRECTIONS.map(Msg::ResizePane));
    messages.extend(TARGETS.map(Msg::ConfirmCloseTitle));
    messages.extend(SettingsSection::ALL.map(Msg::Section));
    messages.extend(AiText::ALL.map(Msg::AiSettings));
    messages.extend(SidebarGroup::ALL.map(Msg::SidebarGroup));
    messages.extend(SettingsGroup::ALL.map(Msg::SettingsGroup));
    messages.extend(SettingsField::ALL.map(Msg::Field));
    messages.extend(SettingsField::ALL.map(Msg::FieldHint));
    messages.extend(ColorGroup::ALL.map(Msg::ThemeColorGroup));
    messages.extend(ActionGroup::ALL.map(Msg::ActionGroup));
    messages.extend(ActionGroup::ALL.map(|group| Msg::ActionGroupCount { group, count: 8 }));
    messages.extend(FixedGroup::ALL.map(Msg::HelpSheetGroup));
    messages.extend(SheetKey::ALL.map(Msg::HelpSheetKey));
    messages.extend(Action::ALL.map(Msg::ActionDescription));
    messages.extend(Format::ALL.map(Msg::ExportFormat));
    messages.push(Msg::PaletteHelp);
    messages.extend([
        Msg::ModeResize,
        Msg::ModePanes,
        Msg::ModeTabs,
        Msg::ModeScroll,
        Msg::SwitchToMode("git".into()),
        Msg::EnterMode("git".into()),
        Msg::ExitMode,
        Msg::ModesTitle,
        Msg::ModesHint,
        Msg::NewMode,
        Msg::ModeName,
        Msg::ModeShortcut,
        Msg::LeaveAfter,
        Msg::AddModeKey,
        Msg::ConfirmDeleteMode("git".into()),
        Msg::Restore,
    ]);
    messages
        .extend([NameError::Empty, NameError::Invalid, NameError::Taken].map(Msg::ModeNameError));
    messages.extend([
        Msg::TmuxSession("work".into()),
        Msg::TmuxConnecting,
        Msg::TmuxHost,
        Msg::TmuxWindows,
        Msg::TmuxHint,
        Msg::TmuxDetach,
        Msg::TmuxDetaching,
        Msg::TmuxForceExit,
        Msg::TmuxTooOld(Some("3.1c".into())),
        Msg::TmuxTooOld(None),
        Msg::TmuxTab {
            session: "work".into(),
            host: "prod".into(),
        },
        Msg::TmuxNested,
        Msg::ToggleAssistant,
        Msg::AssistantExplain,
        Msg::AssistantFix,
        Msg::AssistantSuggest,
        Msg::AssistantAskAbout,
        Msg::AssistantTitle,
        Msg::AssistantLocal,
        Msg::AssistantRemote,
        Msg::AssistantChecking,
        Msg::AssistantNoProvider,
        Msg::AssistantYou,
        Msg::AssistantSent,
        Msg::AssistantWillSend,
        Msg::AssistantHistory,
        Msg::AssistantSendClear(2),
        Msg::AssistantSecretsHint,
        Msg::AssistantAlsoSends("the date".into()),
        Msg::AssistantAddition(Addition::AccountEmail),
        Msg::AssistantAddition(Addition::WorkingDirectory),
        Msg::AssistantAddition(Addition::System),
        Msg::AssistantAddition(Addition::Shell),
        Msg::AssistantAddition(Addition::Model),
        Msg::AssistantAddition(Addition::Date),
        Msg::AssistantAddition(Addition::CodexInstructions),
        Msg::AssistantPlaceholder,
        Msg::AssistantSend,
        Msg::AssistantWaiting,
        Msg::AssistantCancelled,
        Msg::AssistantInsert,
        Msg::AssistantRefusal(Refusal::HiddenCharacter),
        Msg::AssistantRefusal(Refusal::NotAtPrompt),
        Msg::AssistantRefusal(Refusal::ControlCharacter),
        Msg::AssistantRefusal(Refusal::SeveralLines),
        Msg::AssistantRefusal(Refusal::CannotKeepLine),
        Msg::AssistantExecute,
        Msg::AssistantDefaultModel,
        Msg::AssistantImageError(ImageError::NotAccepted),
        Msg::AssistantImageError(ImageError::TooMany),
        Msg::AssistantImageError(ImageError::TooLarge),
        Msg::AssistantImageError(ImageError::Unreadable),
        Msg::AssistantImageHint,
        Msg::AssistantImagesNotMasked,
        Msg::AssistantRemoveImage,
        Msg::AssistantRemoveImages,
        Msg::AssistantError(Failure::MissingKey),
        Msg::AssistantError(Failure::MissingVariable("KEY".into())),
        Msg::AssistantError(Failure::MissingHeader("x-team".into())),
        Msg::AssistantError(Failure::Keychain(KeychainError::Missing)),
        Msg::AssistantError(Failure::Keychain(KeychainError::Unavailable)),
        Msg::AssistantError(Failure::Keychain(KeychainError::Locked)),
        Msg::AssistantError(Failure::Keychain(KeychainError::Failed("x".into()))),
        Msg::AssistantError(Failure::Network("x".into())),
        Msg::AssistantError(Failure::Redirected),
        Msg::AssistantError(Failure::NoModelList),
        Msg::AssistantError(Failure::Status {
            code: 401,
            detail: "x".into(),
        }),
        Msg::AssistantError(Failure::Server("x".into())),
        Msg::AssistantError(Failure::Interrupted),
        Msg::AssistantError(Failure::Refused),
        Msg::AssistantError(Failure::Truncated),
        Msg::AssistantError(Failure::NotFound("claude".into())),
        Msg::AssistantError(Failure::OldVersion {
            found: "1.0.0".into(),
            needed: "2.0.0".into(),
        }),
        Msg::AssistantError(Failure::Unrestricted),
        Msg::AssistantError(Failure::Unsupported),
        Msg::AssistantError(Failure::Command("x".into())),
    ]);
    messages.push(Msg::TipBadge);
    messages.extend(Tip::ALL.map(Msg::TipTitle));
    messages.extend(Tip::ALL.map(Msg::TipText));
    messages.push(Msg::TipViaPalette);
    messages.push(Msg::PasteCleaned);
    messages.push(Msg::HiddenCharactersRefused("<U+202E>".into()));
    messages.push(Msg::WhatsNewTitle);
    messages.push(Msg::WhatsNewSince("0.6.1".into()));
    messages.push(Msg::WhatsNewAll);
    messages.extend(ChangeType::ALL.map(Msg::ChangeGroup));
    messages.push(Msg::FixesCount(1));
    messages.push(Msg::FixesCount(12));
    messages.extend(ColorKey::ALL.map(Msg::ThemeColor));
    messages.extend(SnippetLabel::ALL.map(Msg::SnippetLabel));
    messages.extend(ProfileMsg::ALL.map(Msg::ProfileEditor));
    messages.extend(LayoutMsg::ALL.map(Msg::LayoutEditor));
    messages.push(Msg::ConfirmDeleteLayout("dev".into()));
    messages.push(Msg::ConfirmDeleteProfile("work".into()));
    messages.extend(
        [NameError::Empty, NameError::Invalid, NameError::Taken].map(Msg::ProfileNameError),
    );
    messages.extend(SnippetHint::ALL.map(Msg::SnippetHint));
    messages
        .extend([NameError::Empty, NameError::Invalid, NameError::Taken].map(Msg::ThemeNameError));
    messages.extend(config_messages().into_iter().map(Msg::Config));
    messages.extend(choice_lists().into_iter().flatten().map(Msg::Choice));
    messages
}

#[test]
fn program_exited_texts_tell_how_and_that_a_key_closes() {
    assert_eq!(
        text(Lang::EnUs, &Msg::ProgramExited(Exit::Code(0))),
        "Program ended (code 0). Press any key to close."
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::ProgramExited(Exit::Signal(9))),
        "Program ended (signal 9). Press any key to close."
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::ProgramExited(Exit::Unknown)),
        "Program ended. Press any key to close."
    );
    assert_eq!(
        text(Lang::Fr, &Msg::ProgramExited(Exit::Code(2))),
        "Programme terminé (code 2). Appuyez sur une touche pour fermer."
    );
    assert_eq!(
        text(Lang::Fr, &Msg::ProgramExited(Exit::Signal(15))),
        "Programme terminé (signal 15). Appuyez sur une touche pour fermer."
    );
    assert_eq!(
        text(Lang::Fr, &Msg::ProgramExited(Exit::Unknown)),
        "Programme terminé. Appuyez sur une touche pour fermer."
    );
}

#[test]
fn exit_reads_the_code_then_the_signal_of_the_status() {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    // Raw wait statuses: the code in the second byte, the signal in the first.
    assert_eq!(Exit::from(Some(ExitStatus::from_raw(0))), Exit::Code(0));
    assert_eq!(
        Exit::from(Some(ExitStatus::from_raw(3 << 8))),
        Exit::Code(3)
    );
    assert_eq!(Exit::from(Some(ExitStatus::from_raw(9))), Exit::Signal(9));
    assert_eq!(Exit::from(None), Exit::Unknown);
}

#[test]
fn all_messages_covers_every_variant() {
    let mut covered = [false; VARIANT_COUNT];
    for msg in all_messages() {
        covered[variant_index(&msg)] = true;
    }
    assert!(covered.iter().all(|&c| c), "missing variants: {covered:?}");
}

#[test]
fn config_messages_cover_every_error_and_every_reason() {
    let mut covered = [false; CONFIG_COUNT];
    for detail in config_messages() {
        covered[config_index(&detail)] = true;
    }
    assert!(covered.iter().all(|&c| c), "missing errors: {covered:?}");
    let mut covered = [false; REASON_COUNT];
    for reason in reasons() {
        covered[reason_index(&reason)] = true;
    }
    assert!(covered.iter().all(|&c| c), "missing reasons: {covered:?}");
}

#[test]
fn config_errors_are_translated_around_the_texts_of_other_crates() {
    let syntax = Msg::Config(ConfigMsg::Syntax("expected `]`".into()));
    assert_eq!(text(Lang::EnUs, &syntax), "invalid syntax: expected `]`");
    assert_eq!(text(Lang::Fr, &syntax), "syntaxe invalide : expected `]`");
    let range = Msg::Config(ConfigMsg::OutOfRange {
        path: "font.size".into(),
        value: 1234.5,
        min: 6.0,
        max: 72.0,
        used: 72.0,
    });
    assert_eq!(
        text(Lang::EnUs, &range),
        "`font.size`: 1,234.5 is out of 6 to 72, using 72"
    );
    assert_eq!(
        text(Lang::Fr, &range),
        "`font.size` : 1\u{202f}234,5 est hors de l'intervalle 6 à 72, 72 est utilisé"
    );
    let color = Msg::Config(ConfigMsg::InvalidValue {
        path: "colors.foreground".into(),
        reason: ValueError::NotAColor("#12".into()),
    });
    assert_eq!(
        text(Lang::EnUs, &color),
        "invalid value for `colors.foreground`: `#12` is not a \"#rrggbb\" color"
    );
    assert_eq!(
        text(Lang::EnGb, &color),
        "invalid value for `colors.foreground`: `#12` is not a \"#rrggbb\" colour"
    );
    assert_eq!(
        text(Lang::Fr, &color),
        "valeur invalide pour `colors.foreground` : `#12` n'est pas une couleur \"#rrggbb\""
    );
}

#[test]
fn the_count_of_the_other_config_errors_follows_the_plural_of_the_language() {
    let more = |more| Msg::MoreConfigErrors {
        first: "config.toml:2: e".into(),
        more,
    };
    assert_eq!(text(Lang::EnUs, &more(1)), "config.toml:2: e (+1 more)");
    assert_eq!(text(Lang::EnUs, &more(2)), "config.toml:2: e (+2 more)");
    assert_eq!(text(Lang::Fr, &more(1)), "config.toml:2: e (+1 autre)");
    assert_eq!(text(Lang::Fr, &more(2)), "config.toml:2: e (+2 autres)");
}

#[test]
fn every_message_has_a_text_in_every_language() {
    for lang in LANGS {
        for msg in all_messages() {
            assert!(!text(lang, &msg).trim().is_empty(), "{lang:?} {msg:?}");
        }
    }
}

/// Identifiers of the messages defined in the Fluent file of `lang`.
fn message_ids(lang: Lang) -> Vec<&'static str> {
    let resource = fluent_syntax::parser::parse(lang.source())
        .unwrap_or_else(|(_, errors)| panic!("{lang:?}: {errors:?}"));
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            fluent_syntax::ast::Entry::Message(message) => Some(message.id.name),
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SelectorSchema {
    selector: String,
    keys: Vec<String>,
    default: String,
}

/// Cardinal plural categories of each supported locale; update when adding a locale.
fn plural_categories(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::EnUs | Lang::EnGb | Lang::Fr | Lang::FrCa | Lang::Es | Lang::De | Lang::It => {
            &["one", "other"]
        }
    }
}

fn is_plural_selector(schema: &SelectorSchema) -> bool {
    matches!(schema.selector.as_str(), "$count" | "$more" | "$rows")
}

fn expected_selector_schema(lang: Lang, schema: &SelectorSchema) -> SelectorSchema {
    if !is_plural_selector(schema) {
        return schema.clone();
    }
    SelectorSchema {
        selector: schema.selector.clone(),
        keys: plural_categories(lang)
            .iter()
            .map(|key| (*key).to_owned())
            .collect(),
        default: "other".into(),
    }
}

/// Selector keys of every message in a Fluent source, including nested selectors.
fn selector_schemas(source: &str) -> std::collections::BTreeMap<String, Vec<SelectorSchema>> {
    use fluent_syntax::ast::{
        Entry, Expression, InlineExpression, Pattern, PatternElement, VariantKey,
    };

    fn inline_expression(expression: &InlineExpression<&str>, selectors: &mut Vec<SelectorSchema>) {
        if let InlineExpression::Placeable { expression } = expression {
            expression_selectors(expression, selectors);
        }
    }

    fn expression_selectors(expression: &Expression<&str>, selectors: &mut Vec<SelectorSchema>) {
        match expression {
            Expression::Select { selector, variants } => {
                let selector_name = match selector {
                    InlineExpression::VariableReference { id } => {
                        format!("${}", id.name)
                    }
                    _ => format!("{selector:?}"),
                };
                let mut keys: Vec<_> = variants
                    .iter()
                    .map(|variant| {
                        let key = match &variant.key {
                            VariantKey::Identifier { name } => name.to_string(),
                            VariantKey::NumberLiteral { value } => format!("={value}"),
                        };
                        (key, variant.default)
                    })
                    .collect();
                keys.sort_by(|left, right| left.0.cmp(&right.0));
                let default = keys
                    .iter()
                    .find(|(_, is_default)| *is_default)
                    .map(|(key, _)| key.clone())
                    .expect("every selector has a default variant");
                selectors.push(SelectorSchema {
                    selector: selector_name,
                    keys: keys.into_iter().map(|(key, _)| key).collect(),
                    default,
                });
                inline_expression(selector, selectors);
                for variant in variants {
                    pattern_selectors(&variant.value, selectors);
                }
            }
            Expression::Inline(expression) => inline_expression(expression, selectors),
        }
    }

    fn pattern_selectors(pattern: &Pattern<&str>, selectors: &mut Vec<SelectorSchema>) {
        for element in &pattern.elements {
            if let PatternElement::Placeable { expression } = element {
                expression_selectors(expression, selectors);
            }
        }
    }

    let resource = fluent_syntax::parser::parse(source).expect("valid Fluent source");
    let mut result = std::collections::BTreeMap::new();
    for entry in resource.body {
        let Entry::Message(message) = entry else {
            continue;
        };
        let mut selectors = Vec::new();
        if let Some(value) = &message.value {
            pattern_selectors(value, &mut selectors);
        }
        for attribute in &message.attributes {
            pattern_selectors(&attribute.value, &mut selectors);
        }
        selectors.sort();
        if !selectors.is_empty() {
            result.insert(message.id.name.to_owned(), selectors);
        }
    }
    result
}

#[test]
fn every_translation_keeps_its_parent_selector_keys() {
    for lang in LANGS {
        let parent = lang.parent().unwrap_or(Lang::EnUs);
        let parent_selectors = selector_schemas(parent.source());
        let local_selectors = selector_schemas(lang.source());
        let local_ids: std::collections::BTreeSet<_> = message_ids(lang).into_iter().collect();
        let expected: std::collections::BTreeMap<_, _> = parent_selectors
            .iter()
            .map(|(id, schemas)| {
                (
                    id.clone(),
                    schemas
                        .iter()
                        .map(|schema| expected_selector_schema(lang, schema))
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        let local_only: Vec<_> = local_selectors
            .keys()
            .filter(|id| !parent_selectors.contains_key(*id))
            .map(String::as_str)
            .collect();
        let expected_local_only: &[&str] = match lang {
            // These languages pluralize a message that is a plain string in en-US.
            Lang::Fr | Lang::De | Lang::It => &["more-config-errors"],
            Lang::EnUs | Lang::EnGb | Lang::FrCa | Lang::Es => &[],
        };
        assert_eq!(local_only, expected_local_only, "{lang:?}");

        for (id, expected) in &expected {
            // A regional variant may omit a whole message and inherit it.
            if !local_ids.contains(id.as_str()) {
                continue;
            }
            assert_eq!(
                local_selectors.get(id),
                Some(expected),
                "{lang:?} changes the selector keys of {id} from {parent:?}"
            );
        }
    }
}

#[test]
fn localized_plural_selector_keeps_both_forms() {
    for lang in [Lang::Fr, Lang::De, Lang::It] {
        let selectors = selector_schemas(lang.source());
        let expected = vec![SelectorSchema {
            selector: "$more".into(),
            keys: plural_categories(lang)
                .iter()
                .map(|key| (*key).to_owned())
                .collect(),
            default: "other".into(),
        }];
        assert_eq!(
            selectors.get("more-config-errors"),
            Some(&expected),
            "{lang:?}"
        );
    }
    // The reference and Spanish use wording that does not need a plural selector.
    for lang in [Lang::EnUs, Lang::EnGb, Lang::FrCa, Lang::Es] {
        let selectors = selector_schemas(lang.source());
        assert!(!selectors.contains_key("more-config-errors"), "{lang:?}");
    }
}

#[test]
fn every_message_is_in_the_file_of_every_base_language_and_formats_without_error() {
    for lang in LANGS.into_iter().filter(|lang| lang.parent().is_none()) {
        // A bundle of this file alone: a message missing from it is not hidden by
        // the bundle of another language.
        let bundle = bundle(lang);
        for msg in all_messages() {
            let (id, args) = fluent(&msg);
            let (text, errors) = format(&bundle, id, &args)
                .unwrap_or_else(|| panic!("{id} missing from i18n/{}.ftl", lang.tag()));
            assert!(errors.is_empty(), "{lang:?} {msg:?}: {errors:?}");
            assert!(!text.trim().is_empty(), "{lang:?} {msg:?}");
        }
    }
}

#[test]
fn no_file_defines_an_identifier_unknown_to_the_reference() {
    let reference = message_ids(Lang::EnUs);
    for lang in LANGS {
        for id in message_ids(lang) {
            assert!(
                reference.contains(&id),
                "{id} of {lang:?} is not in en-US.ftl"
            );
        }
    }
}

#[test]
fn every_identifier_of_the_reference_is_used_by_a_message() {
    let used: Vec<_> = all_messages().iter().map(|msg| fluent(msg).0).collect();
    for id in message_ids(Lang::EnUs) {
        assert!(used.contains(&id), "{id} of en-US.ftl has no Msg");
    }
}

#[test]
fn every_language_name_is_used_and_no_language_file_redefines_one() {
    let resource = fluent_syntax::parser::parse(LANGUAGE_NAMES).expect("parses");
    let names: Vec<_> = resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            fluent_syntax::ast::Entry::Message(message) => Some(message.id.name),
            _ => None,
        })
        .collect();
    let named: Vec<_> = LANGS.map(language_id).to_vec();
    assert_eq!(names, named);
    for lang in LANGS {
        for id in message_ids(lang) {
            assert!(!names.contains(&id), "{id} of {lang:?} is a language name");
        }
    }
}

#[test]
fn languages_are_named_in_themselves_whatever_the_language() {
    let name = |lang, language| text(lang, &Msg::Choice(ChoiceMsg::Language(language)));
    for lang in LANGS {
        assert_eq!(name(lang, Language::EnUs), "English (US)");
        assert_eq!(name(lang, Language::EnGb), "English (UK)");
        assert_eq!(name(lang, Language::Fr), "Français");
        assert_eq!(name(lang, Language::FrCa), "Français (Canada)");
        assert_eq!(name(lang, Language::Es), "Español");
        assert_eq!(name(lang, Language::De), "Deutsch");
        assert_eq!(name(lang, Language::It), "Italiano");
    }
    // `auto` is translated.
    assert_eq!(name(Lang::EnUs, Language::Auto), "System language");
    assert_eq!(name(Lang::Fr, Language::Auto), "Langue du système");
    assert_eq!(name(Lang::Es, Language::Auto), "Idioma del sistema");
    assert_eq!(name(Lang::De, Language::Auto), "Systemsprache");
    assert_eq!(name(Lang::It, Language::Auto), "Lingua del sistema");
}

#[test]
fn choices_are_translated() {
    let choice = |lang, choice: ChoiceMsg| text(lang, &Msg::Choice(choice));
    assert_eq!(choice(Lang::EnUs, CursorShape::Beam.into()), "Beam");
    assert_eq!(choice(Lang::Fr, CursorShape::Beam.into()), "Barre");
    assert_eq!(choice(Lang::Fr, TabPosition::Left.into()), "À gauche");
    assert_eq!(choice(Lang::Fr, QuickTerminalEdge::Left.into()), "À gauche");
    assert_eq!(
        choice(Lang::Fr, UpdateInterval::Days2.into()),
        "Tous les 2 jours"
    );
    assert_eq!(
        choice(Lang::EnGb, StartupMode::Maximized.into()),
        "Maximised"
    );
    assert_eq!(
        choice(Lang::FrCa, StartupMode::Maximized.into()),
        "Maximisée"
    );
}

#[test]
fn every_file_starts_with_its_review_status() {
    for lang in LANGS {
        let first = lang.source().lines().next();
        assert!(
            matches!(
                first,
                Some("## Status: reviewed") | Some("## Status: unreviewed")
            ),
            "{lang:?}: {first:?}"
        );
    }
}

#[test]
fn every_message_of_a_variant_formats_without_error_and_differs_from_its_parent() {
    for lang in LANGS {
        let Some(parent) = lang.parent() else {
            continue;
        };
        let bundle = bundle(lang);
        let ids = message_ids(lang);
        assert!(!ids.is_empty(), "{lang:?} defines no message");
        for msg in all_messages() {
            let (id, args) = fluent(&msg);
            if !ids.contains(&id) {
                continue;
            }
            let (_, errors) = format(&bundle, id, &args).expect("defined");
            assert!(errors.is_empty(), "{lang:?} {msg:?}: {errors:?}");
        }
        // A variant only keeps its differences: the rest falls back.
        for id in &ids {
            let differs = all_messages()
                .iter()
                .filter(|msg| fluent(msg).0 == *id)
                .any(|msg| text(lang, msg) != text(parent, msg));
            assert!(differs, "{id} of {lang:?} is the same as in {parent:?}");
        }
    }
}

#[test]
fn a_text_missing_from_a_variant_falls_back_to_its_parent() {
    assert_eq!(text(Lang::EnGb, &Msg::Copy), text(Lang::EnUs, &Msg::Copy));
    assert_eq!(text(Lang::FrCa, &Msg::Copy), text(Lang::Fr, &Msg::Copy));
    assert_eq!(text(Lang::FrCa, &Msg::CloseTab), "Fermer l'onglet");
    // The variant's own texts win over the parent's.
    assert_eq!(
        text(Lang::EnGb, &Msg::KeepTextColor),
        "Keep the text colour"
    );
    assert_eq!(
        text(Lang::FrCa, &Msg::ConfirmCloseTitle(CloseTarget::Pane)),
        "Fermer ce panneau?"
    );
}

#[test]
fn a_language_falls_back_to_its_parent_then_to_english() {
    let chain = |lang: Lang| lang.fallbacks().collect::<Vec<_>>();
    assert_eq!(chain(Lang::EnUs), [Lang::EnUs]);
    assert_eq!(chain(Lang::EnGb), [Lang::EnGb, Lang::EnUs]);
    assert_eq!(chain(Lang::Fr), [Lang::Fr, Lang::EnUs]);
    assert_eq!(chain(Lang::FrCa), [Lang::FrCa, Lang::Fr, Lang::EnUs]);
}

#[test]
fn languages_are_listed_in_their_order_with_their_tag() {
    for (i, lang) in LANGS.into_iter().enumerate() {
        assert_eq!(lang as usize, i, "{lang:?}");
    }
    let tags: Vec<_> = LANGS.map(Lang::tag).to_vec();
    assert_eq!(tags, ["en-US", "en-GB", "fr", "fr-CA", "es", "de", "it"]);
}

#[test]
fn every_selector_value_has_its_own_text() {
    // A selector key missing from a file falls back to the default variant
    // silently: distinct texts show that each value has its own.
    let mut groups: Vec<Vec<Msg>> = vec![
        reasons()
            .into_iter()
            .map(|reason| {
                Msg::Config(ConfigMsg::InvalidValue {
                    path: "a".into(),
                    reason,
                })
            })
            .collect(),
        DIRECTIONS.map(Msg::FocusPane).to_vec(),
        DIRECTIONS.map(Msg::ResizePane).to_vec(),
        TARGETS.map(Msg::ConfirmCloseTitle).to_vec(),
        SidebarGroup::ALL.map(Msg::SidebarGroup).to_vec(),
        SettingsGroup::ALL.map(Msg::SettingsGroup).to_vec(),
        SettingsField::ALL.map(Msg::Field).to_vec(),
        SettingsField::ALL.map(Msg::FieldHint).to_vec(),
        ColorGroup::ALL.map(Msg::ThemeColorGroup).to_vec(),
        ActionGroup::ALL.map(Msg::ActionGroup).to_vec(),
        ActionGroup::ALL
            .map(|group| Msg::ActionGroupCount { group, count: 1 })
            .to_vec(),
        FixedGroup::ALL.map(Msg::HelpSheetGroup).to_vec(),
        SheetKey::ALL.map(Msg::HelpSheetKey).to_vec(),
        Action::ALL.map(Msg::ActionDescription).to_vec(),
        Tip::ALL.map(Msg::TipTitle).to_vec(),
        Tip::ALL.map(Msg::TipText).to_vec(),
        ChangeType::ALL.map(Msg::ChangeGroup).to_vec(),
        SnippetLabel::ALL.map(Msg::SnippetLabel).to_vec(),
        SnippetHint::ALL.map(Msg::SnippetHint).to_vec(),
        [NameError::Empty, NameError::Invalid, NameError::Taken]
            .map(Msg::ThemeNameError)
            .to_vec(),
        [Exit::Code(1), Exit::Signal(1), Exit::Unknown]
            .map(Msg::ProgramExited)
            .to_vec(),
    ];
    groups.extend(
        choice_lists()
            .into_iter()
            .map(|choices| choices.into_iter().map(Msg::Choice).collect()),
    );
    for lang in LANGS {
        for group in &groups {
            let mut texts: Vec<_> = group.iter().map(|msg| text(lang, msg)).collect();
            texts.sort();
            texts.dedup();
            assert_eq!(texts.len(), group.len(), "{lang:?} {group:?}");
        }
    }
}

#[test]
fn the_heading_of_an_action_group_shows_its_name_and_its_count() {
    let heading = |lang, count| {
        text(
            lang,
            &Msg::ActionGroupCount {
                group: ActionGroup::Tabs,
                count,
            },
        )
    };
    assert_eq!(heading(Lang::EnUs, 8), "Tabs (8)");
    assert_eq!(heading(Lang::Fr, 0), "Onglets (0)");
    assert_eq!(
        text(Lang::Fr, &Msg::ActionGroup(ActionGroup::Scroll)),
        "Défilement et recherche"
    );
}

#[test]
fn plurals_follow_the_rules_of_the_language() {
    // French takes the singular for 0, English the plural.
    assert_eq!(text(Lang::EnUs, &Msg::LinesHidden(0)), "0 lines hidden");
    assert_eq!(text(Lang::Fr, &Msg::LinesHidden(0)), "0 ligne masquée");
    assert_eq!(
        text(Lang::Fr, &Msg::ProgramsRunning(vec!["vim".into()])),
        "vim est toujours en cours d'exécution"
    );
    // The plural reads the raw number, the text shows it in the language.
    assert_eq!(
        text(Lang::Fr, &Msg::LinesHidden(1234)),
        "1\u{202f}234 lignes masquées"
    );
    assert_eq!(text(Lang::EnUs, &Msg::FixesCount(1)), "1 fix");
    assert_eq!(text(Lang::EnUs, &Msg::FixesCount(12)), "12 fixes");
    assert_eq!(text(Lang::Fr, &Msg::FixesCount(12)), "12 correctifs");
    // Spanish, German and Italian take the plural for 0, like English.
    assert_eq!(text(Lang::Es, &Msg::LinesHidden(1)), "1 línea oculta");
    assert_eq!(text(Lang::Es, &Msg::LinesHidden(0)), "0 líneas ocultas");
    assert_eq!(text(Lang::De, &Msg::LinesHidden(1)), "1 Zeile ausgeblendet");
    assert_eq!(
        text(Lang::De, &Msg::LinesHidden(0)),
        "0 Zeilen ausgeblendet"
    );
    assert_eq!(text(Lang::It, &Msg::LinesHidden(1)), "1 riga nascosta");
    assert_eq!(text(Lang::It, &Msg::LinesHidden(0)), "0 righe nascoste");
    // No isolation marks around the values.
    assert_eq!(text(Lang::EnUs, &Msg::GoToTab(12)), "Go to tab 12");
}

#[test]
fn numbers_are_written_in_the_format_of_the_language() {
    assert_eq!(format_number(Lang::EnUs, 1234.5), "1,234.5");
    assert_eq!(format_number(Lang::EnGb, 1234.5), "1,234.5");
    assert_eq!(format_number(Lang::Fr, 1234.5), "1\u{202f}234,5");
    assert_eq!(format_number(Lang::FrCa, 1234.5), "1\u{a0}234,5");
    // Spanish and Italian only group from five digits.
    assert_eq!(format_number(Lang::Es, 1234.5), "1234,5");
    assert_eq!(format_number(Lang::Es, 12345.5), "12.345,5");
    assert_eq!(format_number(Lang::De, 1234.5), "1.234,5");
    assert_eq!(format_number(Lang::It, 1234.5), "1234,5");
    assert_eq!(format_number(Lang::It, 12345.5), "12.345,5");
    // The shortest digits, without trailing zeros.
    assert_eq!(format_number(Lang::Fr, 0.9), "0,9");
    assert_eq!(format_number(Lang::EnUs, 72.0), "72");
    assert_eq!(format_number(Lang::EnUs, -3.0), "-3");
}

#[test]
fn numbers_of_the_messages_are_written_in_the_format_of_the_language() {
    assert_eq!(
        text(Lang::EnUs, &Msg::AtLeast(1234.5)),
        "Must be at least 1,234.5"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::AtMost(1234.5)),
        "Doit valoir au plus 1\u{202f}234,5"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::AtLeast(0.5)),
        "Doit valoir au moins 0,5"
    );
}

#[test]
fn typed_numbers_take_the_decimal_separator_of_the_language_or_a_point() {
    assert_eq!(parse_number(Lang::Fr, "0,9"), Some(0.9));
    assert_eq!(parse_number(Lang::Fr, "0.9"), Some(0.9));
    assert_eq!(parse_number(Lang::EnUs, "0.9"), Some(0.9));
    assert_eq!(parse_number(Lang::Fr, " -12 "), Some(-12.0));
    assert_eq!(parse_number(Lang::Fr, "abc"), None);
    assert_eq!(parse_number(Lang::Fr, ""), None);
}

#[test]
fn typed_numbers_ignore_the_group_separator_of_the_language() {
    assert_eq!(parse_number(Lang::EnUs, "1,234.5"), Some(1234.5));
    // A comma groups the digits in English.
    assert_eq!(parse_number(Lang::EnUs, "1,5"), Some(15.0));
    // Any space groups the digits in French, the one typed or the one shown.
    for space in [" ", "\u{a0}", "\u{202f}"] {
        assert_eq!(
            parse_number(Lang::Fr, &format!("1{space}234,5")),
            Some(1234.5)
        );
    }
}

#[test]
fn a_written_number_reads_back_in_every_language() {
    for lang in LANGS {
        for number in [0.0, 0.9, 6.5, 72.0, 1280.0, 100_000.0, 1234.5, -3.25] {
            let written = format_number(lang, number);
            assert_eq!(
                parse_number(lang, &written),
                Some(number),
                "{lang:?} {written}"
            );
        }
    }
}

#[test]
fn dates_are_written_in_the_format_of_the_language() {
    use icu_datetime::input::Time;
    let datetime = DateTime {
        date: Date::try_new_gregorian(2025, 1, 15).unwrap(),
        time: Time::try_new(16, 9, 35, 0).unwrap(),
    };
    assert_eq!(
        format_datetime(Lang::EnUs, &datetime),
        "Jan 15, 2025, 4:09\u{202f}PM"
    );
    assert_eq!(format_datetime(Lang::Fr, &datetime), "15 janv. 2025, 16:09");
    for lang in LANGS {
        assert!(
            format_datetime(lang, &datetime).contains("2025"),
            "{lang:?}"
        );
    }
}

#[test]
fn a_date_is_written_in_the_format_of_the_language_without_a_time() {
    assert_eq!(format_date(Lang::EnUs, "2025-01-15"), "Jan 15, 2025");
    assert_eq!(format_date(Lang::Fr, "2025-01-15"), "15 janv. 2025");
    for lang in LANGS {
        assert!(format_date(lang, "2025-01-15").contains("2025"), "{lang:?}");
    }
    for not_a_date in ["", "soon", "2025-13-01", "2025-01-15-3", "2025-01"] {
        assert_eq!(format_date(Lang::EnUs, not_a_date), not_a_date);
    }
}

#[test]
fn texts_differ_between_languages() {
    // Names that are the same in every language.
    let same = [
        Msg::SecretGraphene,
        Msg::TriggerRegex,
        Msg::ExportFormat(Format::Markdown),
        Msg::ExportFormat(Format::Html),
        Msg::Section(SettingsSection::Notifications),
        Msg::Section(SettingsSection::Triggers),
        Msg::Section(SettingsSection::QuickTerminal),
        Msg::Section(SettingsSection::Snippets),
        Msg::Section(SettingsSection::Ssh),
        Msg::Section(SettingsSection::Layouts),
        Msg::SidebarGroup(SidebarGroup::Terminal),
        Msg::SidebarGroup(SidebarGroup::Sessions),
        Msg::SidebarGroup(SidebarGroup::Application),
        Msg::OpenRuleExtensions,
        Msg::SettingsGroup(SettingsGroup::LayoutList),
        Msg::LayoutEditor(LayoutMsg::Shell),
        Msg::SnippetLabel(SnippetLabel::Description),
        Msg::SnippetLabel(SnippetLabel::Url),
        Msg::SnippetLabel(SnippetLabel::Mail),
        Msg::Field(SettingsField::FontLigatures),
        Msg::Section(SettingsSection::Hints),
        Msg::ActionGroup(ActionGroup::Application),
        Msg::TipViaPalette,
        Msg::ToggleAssistant,
        Msg::AssistantExplain,
        Msg::AssistantFix,
        Msg::AssistantSuggest,
        Msg::AssistantAskAbout,
        Msg::AssistantTitle,
        Msg::AssistantLocal,
        Msg::AiSettings(AiText::Type),
        Msg::AiSettings(AiText::HeaderSecret),
        // Product names.
        Msg::Choice(ChoiceMsg::AiProviderType(AiProviderType::ClaudeCode)),
        Msg::Choice(ChoiceMsg::AiProviderType(AiProviderType::Codex)),
        // HTTP header names.
        Msg::Choice(ChoiceMsg::AiAuth(AiAuth::Bearer)),
        Msg::Choice(ChoiceMsg::AiAuth(AiAuth::XApiKey)),
        Msg::LayoutTag,
        Msg::ModesTitle,
        Msg::SnippetGlobal,
        Msg::ProfileEditor(ProfileMsg::Points),
        Msg::ActionGroupCount {
            group: ActionGroup::Application,
            count: 8,
        },
        // Unit symbols, and numbers too small to be grouped.
        Msg::DurationSeconds(42),
        Msg::DurationMinutes {
            minutes: 2,
            seconds: 13,
        },
        Msg::DurationHours {
            hours: 1,
            minutes: 5,
        },
    ];
    // Language names, written in the language they name.
    let named = |msg: &Msg| matches!(msg, Msg::Choice(ChoiceMsg::Language(language)) if language.lang().is_some());
    for msg in all_messages()
        .into_iter()
        .filter(|msg| !same.contains(msg) && !named(msg))
    {
        assert_ne!(text(Lang::EnUs, &msg), text(Lang::Fr, &msg), "{msg:?}");
    }
}

#[test]
fn user_content_is_shown_as_is() {
    for content in ["~/src", "  vim  ", "Ctrl+C", "", "été 🌞", "{ $tab }"] {
        let text = UiText::user(content);
        assert_eq!(text, content);
        assert_eq!(text.as_str(), content);
        assert_eq!(text.to_string(), content);
        assert_eq!(String::from(text), content);
    }
    assert_eq!(UiText::user(String::from("Dark")), "Dark");
    assert_eq!(UiText::symbol("×"), "×");
}

#[test]
fn a_text_after_user_content_keeps_both() {
    let message = text(Lang::Fr, &Msg::Bell);
    assert_eq!(
        message.clone().after("config.toml:12: "),
        format!("config.toml:12: {message}")
    );
    assert_eq!(UiText::user("b").after(""), "b");
}

#[test]
fn messages_with_values_include_them() {
    assert_eq!(text(Lang::EnUs, &Msg::GoToTab(4)), "Go to tab 4");
    let used = |action: &str| Msg::AlreadyUsedBy {
        shortcut: "Ctrl+T".into(),
        action: action.into(),
    };
    assert_eq!(
        text(Lang::EnUs, &used("New tab")),
        "Ctrl+T: Already used by New tab"
    );
    assert_eq!(
        text(Lang::Fr, &used("Nouvel onglet")),
        "Ctrl+T : Déjà utilisé par Nouvel onglet"
    );
    assert_eq!(text(Lang::EnUs, &Msg::LinesHidden(1)), "1 line hidden");
    assert_eq!(text(Lang::EnUs, &Msg::LinesHidden(12)), "12 lines hidden");
    assert_eq!(text(Lang::Fr, &Msg::LinesHidden(1)), "1 ligne masquée");
    assert_eq!(text(Lang::Fr, &Msg::LinesHidden(12)), "12 lignes masquées");
    assert_eq!(
        text(Lang::EnUs, &Msg::CommandFailed(2)),
        "Command failed (code 2)"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::CommandFailed(127)),
        "Commande échouée (code 127)"
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::PaneEntry {
                tab: 2,
                pane: 3,
                title: "vim".into()
            }
        ),
        "Onglet 2 > panneau 3 : vim"
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::ProgramsRunning(vec!["vim".into()])),
        "vim is still running"
    );
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::ProgramsRunning(vec!["vim".into(), "cargo".into()])
        ),
        "2 programs are still running: vim, cargo"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::UpdateAvailable("v0.2.0".into())),
        "Graphene v0.2.0 est disponible"
    );
}

#[test]
fn field_hints_give_the_default_of_number_fields_in_the_format_of_the_language() {
    let hint = |lang| text(lang, &Msg::FieldHint(SettingsField::ScrollbackLines));
    assert_eq!(
        hint(Lang::EnUs),
        "History lines kept by each pane. Default: 10,000."
    );
    assert!(
        hint(Lang::Fr).ends_with(&format!("{}.", format_number(Lang::Fr, 10_000.0))),
        "{}",
        hint(Lang::Fr)
    );
    assert!(text(Lang::De, &Msg::FieldHint(SettingsField::BackgroundOpacity)).ends_with(": 1."),);
    let config = Config::default();
    assert_eq!(
        field_default(SettingsField::QuickTerminalAnimation),
        Some(f64::from(config.quick_terminal.animation_ms))
    );
    assert_eq!(field_default(SettingsField::CursorShape), None);
}

#[test]
fn the_sidebar_groups_hold_every_section_in_order() {
    let grouped: Vec<_> = SidebarGroup::ALL
        .into_iter()
        .flat_map(SidebarGroup::sections)
        .copied()
        .collect();
    assert_eq!(grouped, SettingsSection::ALL);
    // The settings open on the first section of the sidebar.
    assert_eq!(SettingsSection::default(), SettingsSection::ALL[0]);
}

#[test]
fn settings_texts() {
    assert_eq!(text(Lang::EnUs, &Msg::OpenSettings), "Settings");
    assert_eq!(text(Lang::Fr, &Msg::OpenSettings), "Paramètres");
    assert_eq!(text(Lang::EnUs, &Msg::ShortcutsTitle), "Keyboard shortcuts");
    assert_eq!(
        text(Lang::Fr, &Msg::Section(SettingsSection::Updates)),
        "Mises à jour"
    );
    // Sidebar entries are distinct within a language.
    for lang in LANGS {
        let mut labels: Vec<_> = SettingsSection::ALL
            .map(|section| text(lang, &Msg::Section(section)))
            .to_vec();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), SettingsSection::ALL.len(), "{lang:?}");
    }
    assert_eq!(text(Lang::EnUs, &Msg::AddShortcutHint), "Add shortcut");
    assert_eq!(
        text(Lang::Fr, &Msg::AddShortcutHint),
        "Ajouter un raccourci"
    );
    let key = || Msg::KeyAtLine {
        key: "font.sise".into(),
        line: 12,
    };
    assert_eq!(text(Lang::EnUs, &key()), "font.sise (line 12)");
    assert_eq!(text(Lang::Fr, &key()), "font.sise (ligne 12)");
    assert_eq!(text(Lang::EnUs, &Msg::AtLeast(6.0)), "Must be at least 6");
    assert_eq!(text(Lang::Fr, &Msg::AtMost(72.0)), "Doit valoir au plus 72");
    assert_eq!(
        text(Lang::Fr, &Msg::Field(SettingsField::ThemeFollow)),
        "Suivre l'apparence du système"
    );
}

#[test]
fn theme_color_labels_are_distinct_within_a_language() {
    for lang in LANGS {
        let mut labels: Vec<_> = ColorKey::ALL
            .map(|key| text(lang, &Msg::ThemeColor(key)))
            .to_vec();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), ColorKey::ALL.len(), "{lang:?}");
    }
    assert_eq!(
        text(Lang::Fr, &Msg::ConfirmDeleteTheme("mine".into())),
        "Supprimer le thème mine ? Son fichier est effacé."
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::ThemeNameError(NameError::Invalid)),
        "A name cannot contain / or \\ nor start with a dot"
    );
}

#[test]
fn tab_and_quit_action_texts() {
    assert_eq!(text(Lang::EnUs, &Msg::CloseTab), "Close the tab");
    assert_eq!(text(Lang::Fr, &Msg::CloseTab), "Fermer l'onglet");
    assert_eq!(text(Lang::EnUs, &Msg::Quit), "Quit Graphene");
    assert_eq!(text(Lang::Fr, &Msg::Quit), "Quitter Graphene");
    assert_eq!(text(Lang::EnUs, &Msg::RestartGraphene), "Restart Graphene");
    assert_eq!(text(Lang::Fr, &Msg::RestartGraphene), "Redémarrer Graphene");
    assert_eq!(
        text(Lang::Fr, &Msg::QuitQuickTerminal),
        "Quitter le quick terminal"
    );
}

#[test]
fn detect_takes_the_language_before_territory_and_encoding() {
    assert_eq!(Lang::from_locale(None, None, Some("fr_FR.UTF-8")), Lang::Fr);
    assert_eq!(Lang::from_locale(None, None, Some("fr")), Lang::Fr);
    assert_eq!(Lang::from_locale(None, None, Some("fr.UTF-8")), Lang::Fr);
    assert_eq!(Lang::from_locale(None, None, Some("fr_BE@euro")), Lang::Fr);
    assert_eq!(
        Lang::from_locale(None, None, Some("en_US.UTF-8")),
        Lang::EnUs
    );
}

#[test]
fn detect_reads_the_region_of_a_regional_variant() {
    let detect = |locale| Lang::from_locale(None, None, Some(locale));
    assert_eq!(detect("fr_CA.UTF-8"), Lang::FrCa);
    assert_eq!(detect("fr-CA"), Lang::FrCa);
    assert_eq!(detect("fr_ca"), Lang::FrCa);
    assert_eq!(detect("fr_CA@euro"), Lang::FrCa);
    assert_eq!(detect("en_GB"), Lang::EnGb);
    assert_eq!(detect("en_GB.UTF-8"), Lang::EnGb);
    // A region without a variant gives the base language.
    assert_eq!(detect("fr_BE"), Lang::Fr);
    assert_eq!(detect("en_AU"), Lang::EnUs);
    // The region belongs to the language: `CA` alone is not French.
    assert_eq!(detect("en_CA"), Lang::EnUs);
    assert_eq!(detect("de_GB"), Lang::De);
}

#[test]
fn detect_reads_spanish_german_and_italian_whatever_the_region() {
    let detect = |locale| Lang::from_locale(None, None, Some(locale));
    for (locale, lang) in [
        ("es_ES.UTF-8", Lang::Es),
        ("es_MX", Lang::Es),
        ("es-419", Lang::Es),
        ("ES", Lang::Es),
        ("de_DE.UTF-8", Lang::De),
        ("de_AT", Lang::De),
        ("de-CH", Lang::De),
        ("it_IT.UTF-8", Lang::It),
        ("it_CH@euro", Lang::It),
    ] {
        assert_eq!(detect(locale), lang, "{locale}");
    }
    assert_eq!(
        Lang::from_locale_or_system(None, None, None, Some("de-DE")),
        Lang::De
    );
}

#[test]
fn detect_precedence_is_lc_all_then_lc_messages_then_lang() {
    let fr = Some("fr_FR.UTF-8");
    let de = Some("de_DE.UTF-8");
    assert_eq!(Lang::from_locale(fr, de, de), Lang::Fr);
    assert_eq!(Lang::from_locale(de, fr, fr), Lang::De);
    assert_eq!(Lang::from_locale(None, fr, de), Lang::Fr);
    assert_eq!(Lang::from_locale(None, de, fr), Lang::De);
    assert_eq!(Lang::from_locale(None, None, fr), Lang::Fr);
}

#[test]
fn detect_skips_empty_values() {
    let fr = Some("fr_FR.UTF-8");
    assert_eq!(Lang::from_locale(Some(""), Some(""), fr), Lang::Fr);
    assert_eq!(Lang::from_locale(Some(""), fr, Some("en_US")), Lang::Fr);
}

#[test]
fn detect_uses_the_system_language_without_locale_variables() {
    assert_eq!(
        Lang::from_locale_or_system(None, None, None, Some("fr-FR")),
        Lang::Fr
    );
    assert_eq!(
        Lang::from_locale_or_system(None, None, None, Some("fr")),
        Lang::Fr
    );
    assert_eq!(
        Lang::from_locale_or_system(Some(""), None, Some(""), Some("fr-CA")),
        Lang::FrCa
    );
    assert_eq!(
        Lang::from_locale_or_system(None, None, None, Some("en-US")),
        Lang::EnUs
    );
    // A locale variable wins over the system language.
    assert_eq!(
        Lang::from_locale_or_system(None, None, Some("en_US.UTF-8"), Some("fr-FR")),
        Lang::EnUs
    );
}

#[test]
fn detect_falls_back_to_english() {
    assert_eq!(Lang::from_locale(None, None, None), Lang::EnUs);
    assert_eq!(Lang::from_locale(Some(""), None, Some("")), Lang::EnUs);
    assert_eq!(Lang::from_locale(None, None, Some("C")), Lang::EnUs);
    assert_eq!(Lang::from_locale(None, None, Some("POSIX")), Lang::EnUs);
    assert_eq!(
        Lang::from_locale(None, None, Some("ja_JP.UTF-8")),
        Lang::EnUs
    );
}
