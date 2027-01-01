use crate::config::SecretCheck;
use std::collections::BTreeSet;

use crate::config::{
    AiAuth, AiPreview, AiProviderType, BuiltinEffect, Config, CursorShape, Language,
    MinimumContrast, OnClose, OpenMode, ProgramWrite, QuickTerminalEdge, SshMode, StartupMode,
    TabPosition, UpdateInterval, WindowScope, WindowStartup,
};
use crate::i18n::{
    ActionMsg, AiText, ChoiceMsg, LANGS, Lang, LayoutMsg, Msg, ProfileMsg, SettingsField,
    SettingsGroup, SettingsMsg, SettingsSection, SidebarGroup, SnippetHint, SnippetLabel,
    format_number, text,
};
use crate::input::ActionGroup;
use crate::theme::{ColorGroup, ColorKey, NameError};
use crate::timeline::triggers::{HighlightMode, TriggerColor, TriggerPreset};

/// Every entry of a choice list, by list, through an exhaustive match: a new kind
/// fails to compile here until it is listed.
pub(in crate::i18n) fn choice_lists() -> Vec<Vec<ChoiceMsg>> {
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
        list(&MinimumContrast::VALUES),
        list(&SecretCheck::VALUES),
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
            ChoiceMsg::MinimumContrast(_) => 16,
            ChoiceMsg::SecretCheck(_) => 17,
        };
        assert_eq!(index, i);
    }
    lists
}

/// A message of every variant, and of every value which has its own identifier: the
/// tests of `i18n` check their texts.
#[expect(clippy::too_many_lines, reason = "list of every message")]
pub(in crate::i18n) fn all_messages() -> Vec<SettingsMsg> {
    let mut messages = vec![
        SettingsMsg::NoLayout,
        SettingsMsg::SecretRulesHint,
        SettingsMsg::SecretRulesOwn,
        SettingsMsg::SecretRulesBuiltIn,
        SettingsMsg::SecretRuleNew,
        SettingsMsg::SecretRuleName,
        SettingsMsg::SecretRuleCheck,
        SettingsMsg::SecretRuleRegex,
        SettingsMsg::SecretCheckHintAny,
        SettingsMsg::SecretCheckHintDigit,
        SettingsMsg::SecretCheckHintLiteral,
        SettingsMsg::SecretCheckHintLongLiteral,
        SettingsMsg::SecretCheckHintAssigned,
        SettingsMsg::SecretRuleAdd,
        SettingsMsg::SecretRuleRemove,
        SettingsMsg::SecretRuleReset,
        SettingsMsg::SecretRuleNeedsName,
        SettingsMsg::SecretRuleNameTaken,
        SettingsMsg::SecretRuleNeedsRegex,
        SettingsMsg::SecretRuleInvalid,
        SettingsMsg::SecretRuleMatchesEmpty,
        SettingsMsg::Add,
        SettingsMsg::Remove,
        SettingsMsg::SnippetsGlobalRoot,
        SettingsMsg::SnippetsProjectRoot {
            name: "my-project".into(),
        },
        SettingsMsg::SnippetsCurrentRoot {
            path: "~/work/app".into(),
        },
        SettingsMsg::SnippetsCurrentPending,
        SettingsMsg::SnippetsAddFolder,
        SettingsMsg::SnippetsAddFolderHint,
        SettingsMsg::SnippetsFolderMissing,
        SettingsMsg::SnippetsNewCategory,
        SettingsMsg::SnippetsSubcategory,
        SettingsMsg::SnippetsNoCategory,
        SettingsMsg::SnippetsSearch,
        SettingsMsg::SnippetsMove,
        SettingsMsg::SnippetsWarnings,
        SettingsMsg::SnippetsAdvanced,
        SettingsMsg::SnippetsNewSnippet,
        SettingsMsg::SnippetsNameInvalid,
        SettingsMsg::SnippetsNameTaken,
        SettingsMsg::SnippetsConfirmDelete {
            name: "my-snippet".into(),
        },
        SettingsMsg::SnippetsEmpty,
        SettingsMsg::SnippetSave,
        SettingsMsg::Edit,
        SettingsMsg::SnippetParamsHint,
        SettingsMsg::SnippetNoticeDuplicate {
            name: "my-snippet".into(),
        },
        SettingsMsg::SnippetNoticeUnused {
            snippet: "my-snippet".into(),
            param: "branch".into(),
        },
        SettingsMsg::LayoutsAndProfiles,
        SettingsMsg::SshHostPlaceholder,
        SettingsMsg::SshHostAdd,
        SettingsMsg::SshHostRemove,
        SettingsMsg::SshHostsEmpty,
        SettingsMsg::SshHostsHint,
        SettingsMsg::SshHostNew,
        SettingsMsg::OpenRulesHint,
        SettingsMsg::OpenRulesEmpty,
        SettingsMsg::OpenRuleExtensions,
        SettingsMsg::OpenRuleCommand,
        SettingsMsg::OpenRuleMode,
        SettingsMsg::OpenRuleAdd,
        SettingsMsg::OpenRuleRemove,
        SettingsMsg::OpenRuleNeedsExtensions,
        SettingsMsg::OpenRuleNeedsCommand,
        SettingsMsg::OpenRuleOpenQuote,
        SettingsMsg::HintPatternsHint,
        SettingsMsg::HintPatternsEmpty,
        SettingsMsg::HintPatternName,
        SettingsMsg::HintPatternRegex,
        SettingsMsg::HintPatternAdd,
        SettingsMsg::TriggerPreset(TriggerPreset::Errors),
        SettingsMsg::TriggerPreset(TriggerPreset::Warnings),
        SettingsMsg::TriggerPreset(TriggerPreset::BuildFinished),
        SettingsMsg::TriggerPreset(TriggerPreset::Password),
        SettingsMsg::TriggerPresetDescription(TriggerPreset::Errors),
        SettingsMsg::TriggerPresetDescription(TriggerPreset::Warnings),
        SettingsMsg::TriggerPresetDescription(TriggerPreset::BuildFinished),
        SettingsMsg::TriggerPresetDescription(TriggerPreset::Password),
        SettingsMsg::TriggerHighlightsMatch(TriggerColor::Red),
        SettingsMsg::TriggerHighlightsLine(TriggerColor::Red),
        SettingsMsg::TriggerNotifies,
        SettingsMsg::TriggerBookmarks,
        SettingsMsg::TriggerDoesNothing,
        SettingsMsg::TriggersEmpty,
        SettingsMsg::TriggersGuide,
        SettingsMsg::ConfirmDeleteTrigger {
            name: "Deploy".into(),
        },
        SettingsMsg::TriggerAdd,
        SettingsMsg::TriggerEdit,
        SettingsMsg::TriggerCustomize,
        SettingsMsg::TriggerEditorNew,
        SettingsMsg::TriggerEditorExisting,
        SettingsMsg::TriggerName,
        SettingsMsg::TriggerPattern,
        SettingsMsg::TriggerRegex,
        SettingsMsg::TriggerCaseSensitive,
        SettingsMsg::TriggerInvalidRegex,
        SettingsMsg::TriggerHighlight,
        SettingsMsg::TriggerNotify,
        SettingsMsg::TriggerBookmark,
        SettingsMsg::TriggerSave,
        SettingsMsg::TriggerPreviewTitle,
        SettingsMsg::TriggerPreviewNone,
        SettingsMsg::TriggerHighlightMode(HighlightMode::Line),
        SettingsMsg::TriggerColor(TriggerColor::Red),
        SettingsMsg::TriggerPreviewCount {
            count: 1,
            capped: false,
        },
        SettingsMsg::TriggerPreviewCount {
            count: 3,
            capped: true,
        },
        SettingsMsg::HintPatternRemove,
        SettingsMsg::HintPatternNeedsName,
        SettingsMsg::HintPatternNeedsRegex,
        SettingsMsg::HintPatternInvalid,
        SettingsMsg::HintPatternMatchesEmpty,
        SettingsMsg::SystemMonospace,
        SettingsMsg::NoProfile,
        SettingsMsg::ActiveScreen,
        SettingsMsg::PrimaryScreen,
        SettingsMsg::UnknownKeys,
        SettingsMsg::KeyAtLine {
            key: "font.sise".into(),
            line: 12,
        },
        SettingsMsg::FixFileByHand,
        SettingsMsg::QuickTerminalUnavailableOnWayland,
        SettingsMsg::QuickTerminalDisabled,
        SettingsMsg::CannotSave {
            error: "config.toml: cannot write the file: denied".into(),
        },
        SettingsMsg::NotANumber,
        SettingsMsg::EffectFile,
        SettingsMsg::NotAShaderFile,
        SettingsMsg::EffectsGuide,
        SettingsMsg::NotAWholeNumber,
        SettingsMsg::AtLeast { min: 6.0 },
        SettingsMsg::AtMost { max: 72.0 },
        SettingsMsg::AddShortcut,
        SettingsMsg::AddShortcutHint,
        SettingsMsg::ChangeShortcut,
        SettingsMsg::RemoveShortcut,
        SettingsMsg::NoShortcut,
        SettingsMsg::ResetToDefault { value: "14".into() },
        SettingsMsg::DefaultOn,
        SettingsMsg::ModifiedOnly,
        SettingsMsg::NoModifiedSettings,
        SettingsMsg::NoModifiedShown,
        SettingsMsg::ResetSection,
        SettingsMsg::ConfirmResetSection {
            names: "Font size, Line height".into(),
        },
        SettingsMsg::ResetSectionConfirm,
        SettingsMsg::DefaultOff,
        SettingsMsg::DefaultEmpty,
        SettingsMsg::PressShortcut,
        SettingsMsg::AlreadyUsedBy {
            shortcut: "Ctrl+C".into(),
            action: "Copy".into(),
        },
        SettingsMsg::PressKeys,
        SettingsMsg::SequenceConflict {
            shortcut: "Ctrl+A".into(),
            other: "Ctrl+A V".into(),
        },
        SettingsMsg::FilterActions,
        SettingsMsg::NoActionMatches,
        SettingsMsg::SearchShortcut,
        SettingsMsg::NoActionForShortcut,
        SettingsMsg::ShortcutsTitle,
        SettingsMsg::UnfoldAll,
        SettingsMsg::FoldAll,
        SettingsMsg::ThemeEditor,
        SettingsMsg::ThemeEditorIntro,
        SettingsMsg::ThemeColorsHint,
        SettingsMsg::InvalidHexColor,
        SettingsMsg::OpenThemesFolder,
        SettingsMsg::ImportTheme,
        SettingsMsg::ThemeImport,
        SettingsMsg::ThemeImportIntro,
        SettingsMsg::ThemeImportPreview,
        SettingsMsg::ThemeImportName,
        SettingsMsg::ThemeImportSave,
        SettingsMsg::ThemeImportColorsHint,
        SettingsMsg::ThemeImportTaken { name: "dev".into() },
        SettingsMsg::ThemeImportBuiltIn {
            name: "nord".into(),
        },
        SettingsMsg::ThemeImportReplace,
        SettingsMsg::ThemeImportReadError {
            error: "denied".into(),
        },
        SettingsMsg::ThemeImportTooLarge,
        SettingsMsg::ThemeImportSyntaxError {
            error: "line 1".into(),
        },
        SettingsMsg::ThemeImportNoColors,
        SettingsMsg::ThemeImportUnsupportedColor {
            key: "color1".into(),
            value: "red".into(),
        },
        SettingsMsg::ThemeImportInclude {
            file: "base.conf".into(),
        },
        SettingsMsg::ThemeImportMoreWarnings { count: 2 },
        SettingsMsg::EditedTheme,
        SettingsMsg::Duplicate,
        SettingsMsg::Rename,
        SettingsMsg::Delete,
        SettingsMsg::NewThemeName,
        SettingsMsg::Confirm,
        SettingsMsg::ConfirmDeleteTheme {
            name: "my-theme".into(),
        },
        SettingsMsg::BuiltInTheme,
        SettingsMsg::KeepTextColor,
        SettingsMsg::ModesTitle,
        SettingsMsg::ModesHint,
        SettingsMsg::NewMode,
        SettingsMsg::ModeName,
        SettingsMsg::ModeShortcut,
        SettingsMsg::LeaveAfter,
        SettingsMsg::AddModeKey,
        SettingsMsg::ConfirmDeleteMode { name: "git".into() },
        SettingsMsg::Restore,
        SettingsMsg::HistoryStateOff,
        SettingsMsg::HistoryStateStarting,
        SettingsMsg::HistoryStateActive,
        SettingsMsg::HistoryStatePaused { count: 2 },
        SettingsMsg::HistoryNoKeychain,
        SettingsMsg::HistoryLocked,
        SettingsMsg::HistoryKeyMissing,
        SettingsMsg::HistoryFailed {
            detail: "disk full".into(),
        },
        SettingsMsg::HistorySize { size: 1.5 },
        SettingsMsg::HistoryUnlock,
        SettingsMsg::HistoryRetry,
        SettingsMsg::HistoryEraseAsk,
        SettingsMsg::HistoryEraseAll,
        SettingsMsg::HistoryEraseConfirm,
        SettingsMsg::HistoryEraseCancel,
        SettingsMsg::FontFallbackHint,
        SettingsMsg::FontFallbackEmpty,
        SettingsMsg::FontFallbackAdd,
        SettingsMsg::FontFallbackRemove,
        SettingsMsg::HistoryHostsHint,
        SettingsMsg::HistoryHostsEmpty,
        SettingsMsg::HistoryHostAdd,
        SettingsMsg::HistoryHostInvalid,
        SettingsMsg::HistoryCommandsHint,
        SettingsMsg::HistoryCommandsEmpty,
        SettingsMsg::HistoryCommandAdd,
        SettingsMsg::HistoryDirectoriesHint,
        SettingsMsg::HistoryDirectoriesEmpty,
        SettingsMsg::HistoryDirectoryAdd,
        SettingsMsg::HistoryDirectoryInvalid,
        SettingsMsg::HistoryEntryRemove,
        SettingsMsg::TerminalFont,
        SettingsMsg::DefaultStyle {
            style: "Bold".into(),
        },
    ];
    messages.extend(SettingsSection::ALL.map(SettingsMsg::Section));
    messages.extend(AiText::ALL.map(SettingsMsg::AiSettings));
    messages.extend(SidebarGroup::ALL.map(SettingsMsg::SidebarGroup));
    messages.extend(SettingsGroup::ALL.map(SettingsMsg::SettingsGroup));
    messages.extend(SettingsField::ALL.map(SettingsMsg::Field));
    messages.extend(SettingsField::ALL.map(SettingsMsg::FieldHint));
    messages.extend(ColorGroup::ALL.map(SettingsMsg::ThemeColorGroup));
    messages
        .extend(ActionGroup::ALL.map(|group| SettingsMsg::ActionGroupCount { group, count: 8 }));
    messages.extend(
        [NameError::Empty, NameError::Invalid, NameError::Taken].map(SettingsMsg::ModeNameError),
    );
    messages.extend(ColorKey::ALL.map(SettingsMsg::ThemeColor));
    messages.extend(SnippetLabel::ALL.map(SettingsMsg::SnippetLabel));
    messages.extend(ProfileMsg::ALL.map(SettingsMsg::ProfileEditor));
    messages.extend(LayoutMsg::ALL.map(SettingsMsg::LayoutEditor));
    messages.push(SettingsMsg::ConfirmDeleteLayout { name: "dev".into() });
    messages.push(SettingsMsg::ConfirmDeleteProfile {
        name: "work".into(),
    });
    messages.extend(
        [NameError::Empty, NameError::Invalid, NameError::Taken].map(SettingsMsg::ProfileNameError),
    );
    messages.extend(SnippetHint::ALL.map(SettingsMsg::SnippetHint));
    messages.extend(
        [NameError::Empty, NameError::Invalid, NameError::Taken].map(SettingsMsg::ThemeNameError),
    );
    messages.extend(
        choice_lists()
            .into_iter()
            .flatten()
            .map(SettingsMsg::Choice),
    );
    messages
}

#[test]
fn all_messages_covers_every_variant() {
    let covered: BTreeSet<usize> = all_messages()
        .iter()
        .map(SettingsMsg::variant_index)
        .collect();
    assert_eq!(
        covered.len(),
        SettingsMsg::VARIANT_COUNT,
        "covered variants: {covered:?}"
    );
}

#[test]
fn languages_are_named_in_themselves_whatever_the_language() {
    let name = |lang, language| {
        text(
            lang,
            &Msg::Settings(SettingsMsg::Choice(ChoiceMsg::Language(language))),
        )
    };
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
    let choice = |lang, choice: ChoiceMsg| text(lang, &Msg::Settings(SettingsMsg::Choice(choice)));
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
fn field_hints_give_the_default_of_number_fields_in_the_format_of_the_language() {
    let hint = |lang| {
        text(
            lang,
            &Msg::Settings(SettingsMsg::FieldHint(SettingsField::ScrollbackLines)),
        )
    };
    assert_eq!(
        hint(Lang::EnUs),
        "History lines kept by each pane. Default: 10,000."
    );
    assert!(
        hint(Lang::Fr).ends_with(&format!("{}.", format_number(Lang::Fr, 10_000.0))),
        "{}",
        hint(Lang::Fr)
    );
    assert!(
        text(
            Lang::De,
            &Msg::Settings(SettingsMsg::FieldHint(SettingsField::BackgroundOpacity))
        )
        .ends_with(": 1."),
    );
    let config = Config::default();
    let animation = text(
        Lang::EnUs,
        &Msg::Settings(SettingsMsg::FieldHint(
            SettingsField::QuickTerminalAnimation,
        )),
    );
    assert!(
        animation.contains(&format!("{}", config.quick_terminal.animation_ms)),
        "{animation}"
    );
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
    assert_eq!(
        text(Lang::EnUs, &Msg::Action(ActionMsg::OpenSettings)),
        "Settings"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Action(ActionMsg::OpenSettings)),
        "Paramètres"
    );
    assert_eq!(
        text(Lang::EnUs, &Msg::Settings(SettingsMsg::ShortcutsTitle)),
        "Keyboard shortcuts"
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::Section(SettingsSection::Updates))
        ),
        "Mises à jour"
    );
    // Sidebar entries are distinct within a language.
    for lang in LANGS {
        let mut labels: Vec<_> = SettingsSection::ALL
            .map(|section| text(lang, &Msg::Settings(SettingsMsg::Section(section))))
            .to_vec();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), SettingsSection::ALL.len(), "{lang:?}");
    }
    assert_eq!(
        text(Lang::EnUs, &Msg::Settings(SettingsMsg::AddShortcutHint)),
        "Add shortcut"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Settings(SettingsMsg::AddShortcutHint)),
        "Ajouter un raccourci"
    );
    let key = || {
        Msg::Settings(SettingsMsg::KeyAtLine {
            key: "font.sise".into(),
            line: 12,
        })
    };
    assert_eq!(text(Lang::EnUs, &key()), "font.sise (line 12)");
    assert_eq!(text(Lang::Fr, &key()), "font.sise (ligne 12)");
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::Field(SettingsField::ThemeFollow))
        ),
        "Suivre l'apparence du système"
    );
}

#[test]
fn theme_color_labels_are_distinct_within_a_language() {
    for lang in LANGS {
        let mut labels: Vec<_> = ColorKey::ALL
            .map(|key| text(lang, &Msg::Settings(SettingsMsg::ThemeColor(key))))
            .to_vec();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), ColorKey::ALL.len(), "{lang:?}");
    }
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::ConfirmDeleteTheme {
                name: "mine".into()
            })
        ),
        "Supprimer le thème mine ? Son fichier est effacé."
    );
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Settings(SettingsMsg::ThemeNameError(NameError::Invalid))
        ),
        "A name cannot contain / or \\ nor start with a dot"
    );
}
