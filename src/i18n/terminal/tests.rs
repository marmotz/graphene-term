use std::collections::BTreeSet;

use crate::app::Period;
use crate::config::NotPrivateReason;
use crate::help::shortcuts::{FixedGroup, SheetKey};
use crate::help::tips::Tip;
use crate::i18n::{CloseTarget, Exit, Lang, Msg, TerminalMsg, text};
use crate::timeline::export::Format;
use crate::update::changelog::ChangeType;

const TARGETS: [CloseTarget; 5] = [
    CloseTarget::Pane,
    CloseTarget::Tab,
    CloseTarget::Window,
    CloseTarget::QuickTerminal,
    CloseTarget::Restart,
];

fn ssh_unsupported(reason: &str) -> TerminalMsg {
    TerminalMsg::SshUnsupported {
        host: "me@prod".into(),
        reason: reason.into(),
        detail: "sh".into(),
    }
}

/// A message of every variant, and of every value which has its own identifier: the
/// tests of `i18n` check their texts.
#[expect(clippy::too_many_lines, reason = "one sample per variant")]
pub(in crate::i18n) fn all_messages() -> Vec<TerminalMsg> {
    let refused = |reason| TerminalMsg::LocalProgramsRefused {
        dir: "/tmp/graphene-1000".into(),
        reason,
    };
    let mut messages = vec![
        TerminalMsg::GlobalShortcutDescription,
        TerminalMsg::HintHelp,
        TerminalMsg::HintChecked { count: 2 },
        TerminalMsg::SearchPlaceholder,
        TerminalMsg::InvalidRegex,
        TerminalMsg::SearchZoneBoth,
        TerminalMsg::SearchZoneCommand,
        TerminalMsg::SearchZoneOutput,
        TerminalMsg::SearchStatusAll,
        TerminalMsg::SearchStatusSuccess,
        TerminalMsg::SearchStatusFailure,
        TerminalMsg::StructuredText,
        TerminalMsg::StructuredTable,
        TerminalMsg::StructuredFilter,
        TerminalMsg::StructuredSlow,
        TerminalMsg::FilterLabel,
        TerminalMsg::FilterKeep,
        TerminalMsg::FilterExclude,
        TerminalMsg::FilterBefore,
        TerminalMsg::FilterAfter,
        TerminalMsg::FilterAddText,
        TerminalMsg::FilterWaiting,
        TerminalMsg::FilterNotJson,
        TerminalMsg::FilterTruncated,
        TerminalMsg::FilterLines { shown: 2 },
        TerminalMsg::FilterCount { shown: 2, total: 9 },
        TerminalMsg::BlockMenu,
        TerminalMsg::RerunNoCommand,
        TerminalMsg::RerunOtherHost,
        TerminalMsg::RerunNoDirectoryChange,
        TerminalMsg::ReconnectNoConnection,
        TerminalMsg::WatchRemote,
        TerminalMsg::WatchNoThread,
        TerminalMsg::WatchIndicator,
        TerminalMsg::WatchStopTooltip {
            path: "/work".to_owned(),
        },
        TerminalMsg::WatchBoxTitle,
        TerminalMsg::WatchBoxDirectory,
        TerminalMsg::WatchBoxPatterns,
        TerminalMsg::WatchBoxPatternsHint,
        TerminalMsg::WatchBoxKeys {
            modifier: "Ctrl".to_owned(),
        },
        TerminalMsg::WatchNoDirectory,
        TerminalMsg::WatchInvalidPattern {
            pattern: "a{b".to_owned(),
        },
        TerminalMsg::WatchDirectoryGone,
        TerminalMsg::WatchLimit,
        TerminalMsg::WatchFailed {
            error: "denied".to_owned(),
        },
        TerminalMsg::WatchStoppedCleared,
        TerminalMsg::WatchStoppedHost,
        TerminalMsg::RerunDirectoryTitle,
        TerminalMsg::RerunDirectoryMessage,
        TerminalMsg::RerunDirectoryUnavailable,
        TerminalMsg::RerunDirectoryOriginal {
            path: "/work".into(),
        },
        TerminalMsg::RerunDirectoryCurrent {
            path: "/home".into(),
        },
        TerminalMsg::RerunHere,
        TerminalMsg::RerunOriginal,
        TerminalMsg::RerunDirectoryFailed {
            path: "/work".into(),
        },
        TerminalMsg::BlocksSelected { count: 2 },
        TerminalMsg::CompareTab {
            command: "ls".to_owned(),
        },
        TerminalMsg::CompareTabUnnamed,
        TerminalMsg::CompareOlder,
        TerminalMsg::CompareNewer,
        TerminalMsg::CompareNoCommand,
        TerminalMsg::CompareNoPreviousRun,
        TerminalMsg::CompareNoRecordedRun,
        TerminalMsg::CompareSecretsHidden,
        TerminalMsg::CompareMarked,
        TerminalMsg::CompareSucceeded,
        TerminalMsg::CompareComputing,
        TerminalMsg::CompareIdentical,
        TerminalMsg::CompareIdenticalNoise,
        TerminalMsg::CompareUnified,
        TerminalMsg::CompareSideBySide,
        TerminalMsg::CompareSwap,
        TerminalMsg::CompareCopy,
        TerminalMsg::CompareIgnoreNoise,
        TerminalMsg::ComparePrevious,
        TerminalMsg::ComparePreviousTip,
        TerminalMsg::CompareNext,
        TerminalMsg::CompareNextTip,
        TerminalMsg::CompareFolded { count: 2 },
        TerminalMsg::SelectionExport,
        TerminalMsg::BlockStatusBar {
            modifier: "Ctrl".into(),
        },
        TerminalMsg::ReplaceLayoutTitle { name: "dev".into() },
        TerminalMsg::ReplaceLayoutMessage,
        TerminalMsg::HelpBack,
        TerminalMsg::HelpForward,
        TerminalMsg::HelpOnline,
        TerminalMsg::HelpSearch,
        TerminalMsg::HelpNoResults,
        TerminalMsg::HelpLearnMore,
        TerminalMsg::HelpLightTheme,
        TerminalMsg::HelpDarkTheme,
        TerminalMsg::HelpClearSearch,
        TerminalMsg::HelpResults { count: 1 },
        TerminalMsg::HelpResults { count: 12 },
        TerminalMsg::HelpShortcutsIntro,
        TerminalMsg::HelpFilterShortcuts,
        TerminalMsg::HelpEditShortcuts,
        TerminalMsg::HelpNoShortcut,
        TerminalMsg::HelpOr,
        TerminalMsg::HelpShortcutsGuide,
        TerminalMsg::ProgramsRunning(vec!["vim".into()]),
        TerminalMsg::ProgramsRunning(vec!["vim".into(), "cargo".into()]),
        TerminalMsg::Close,
        TerminalMsg::Cancel,
        TerminalMsg::KeepInBackground,
        TerminalMsg::StopAll,
        TerminalMsg::DontAskAgain,
        TerminalMsg::SshDialogTitle {
            host: "deploy@prod".into(),
        },
        TerminalMsg::SshDialogOrigin {
            host: "me@bastion".into(),
        },
        TerminalMsg::SshDialogMessage,
        TerminalMsg::SshKeepCache,
        TerminalMsg::SshNoTrace,
        TerminalMsg::SshDisable,
        ssh_unsupported("shell"),
        ssh_unsupported("base64"),
        ssh_unsupported("write"),
        ssh_unsupported("package"),
        TerminalMsg::WindowsInBackground { count: 1 },
        TerminalMsg::WindowsInBackground { count: 3 },
        TerminalMsg::UpdateAvailable {
            tag: "v0.2.0".into(),
        },
        TerminalMsg::OpenRelease,
        TerminalMsg::IgnoreVersion,
        TerminalMsg::VersionInstalled {
            version: "0.6.0".into(),
        },
        TerminalMsg::Restart,
        TerminalMsg::LocalPrograms,
        refused(NotPrivateReason::Symlink),
        refused(NotPrivateReason::NotADirectory),
        refused(NotPrivateReason::OtherOwner),
        TerminalMsg::LinesHidden { rows: 1 },
        TerminalMsg::LinesHidden { rows: 42 },
        TerminalMsg::FailureCommandNotFound { name: "gti".into() },
        TerminalMsg::FailureCommandUnknown,
        TerminalMsg::FailureNotExecutable {
            path: "./run".into(),
        },
        TerminalMsg::FailurePermission {
            path: "/etc/shadow".into(),
        },
        TerminalMsg::FailurePermissionUnknown,
        TerminalMsg::FailureNoSuchFile {
            path: "notes".into(),
        },
        TerminalMsg::FailureNoSuchFileUnknown,
        TerminalMsg::FailurePortInUse {
            port: "8080".into(),
        },
        TerminalMsg::FailurePortInUseUnknown,
        TerminalMsg::FailureDiskFull,
        TerminalMsg::FailureInsert,
        TerminalMsg::FailureRun,
        TerminalMsg::ExportTitle { count: 1 },
        TerminalMsg::ExportTitle { count: 3 },
        TerminalMsg::ExportTooLarge { max: 8192 },
        TerminalMsg::ExportMaskSecrets,
        TerminalMsg::ExportMaskIdentity,
        TerminalMsg::ExportMaskHint,
        TerminalMsg::ExportMaskSelection,
        TerminalMsg::ExportMarkRestore,
        TerminalMsg::ExportMarkHide,
        TerminalMsg::ExportPictureCorrections,
        TerminalMsg::ExportPictureFailed {
            error: "lost".into(),
        },
        TerminalMsg::ExportCopyFailed {
            error: "busy".into(),
        },
        TerminalMsg::ExportSave,
        TerminalMsg::ExportSaveFailed {
            error: "denied".into(),
        },
        TerminalMsg::OnboardingTitle,
        TerminalMsg::OnboardingTheme,
        TerminalMsg::OnboardingThemeHint,
        TerminalMsg::OnboardingFont,
        TerminalMsg::OnboardingFontHint,
        TerminalMsg::OnboardingShortcuts,
        TerminalMsg::OnboardingShortcutsHint,
        TerminalMsg::OnboardingAssistant,
        TerminalMsg::OnboardingAssistantHint,
        TerminalMsg::OnboardingOpenHelp,
        TerminalMsg::OnboardingHelp,
        TerminalMsg::OnboardingHelpHint,
        TerminalMsg::OnboardingPrevious,
        TerminalMsg::OnboardingNext,
        TerminalMsg::OnboardingFinish,
        TerminalMsg::OnboardingSkip,
        TerminalMsg::Replace,
        TerminalMsg::CommandFinished,
        TerminalMsg::CommandFailed { code: 2 },
        TerminalMsg::Bell,
        TerminalMsg::ShowPane,
        TerminalMsg::ProgramExited(Exit::Code(1)),
        TerminalMsg::ProgramExited(Exit::Signal(9)),
        TerminalMsg::ProgramExited(Exit::Unknown),
        TerminalMsg::ViewSettings,
        TerminalMsg::PasteDialogTitle { count: 2 },
        TerminalMsg::PasteDialogMessage,
        TerminalMsg::PreviewMoreLines { count: 3 },
        TerminalMsg::ProgramCopied,
        TerminalMsg::TabNotMoved,
        TerminalMsg::TabLeftDetached,
        TerminalMsg::ProgramCopyRefused,
        TerminalMsg::Copied,
        TerminalMsg::ClipboardDialogTitle,
        TerminalMsg::ClipboardDialogMessage,
        TerminalMsg::OpenLinksDialogTitle { count: 2 },
        TerminalMsg::OpenLinksDialogMessage,
    ];
    messages.extend(TARGETS.map(TerminalMsg::ConfirmCloseTitle));
    messages.extend(FixedGroup::ALL.map(TerminalMsg::HelpSheetGroup));
    messages.extend(SheetKey::ALL.map(TerminalMsg::HelpSheetKey));
    messages.extend(Format::ALL.map(TerminalMsg::ExportFormat));
    messages.extend(Period::ALL.map(TerminalMsg::HistoryWindowPeriod));
    messages.extend([
        TerminalMsg::HistoryWindowTitle,
        TerminalMsg::HistoryWindowSearch,
        TerminalMsg::HistoryWindowFailedOnly,
        TerminalMsg::HistoryWindowThisFolder,
        TerminalMsg::HistoryWindowAllHosts,
        TerminalMsg::HistoryWindowLocalHost,
        TerminalMsg::HistoryWindowCount { count: 1 },
        TerminalMsg::HistoryWindowCount { count: 3 },
        TerminalMsg::HistoryWindowCountMore { count: 100 },
        TerminalMsg::HistoryWindowLoading,
        TerminalMsg::HistoryWindowEmpty,
        TerminalMsg::HistoryWindowNoMatch,
        TerminalMsg::HistoryWindowExit { code: 2 },
        TerminalMsg::HistoryWindowInterrupted,
        TerminalMsg::RestoredOutput,
        TerminalMsg::RestoredOutputHint,
        TerminalMsg::HistoryWindowTurnOn,
        TerminalMsg::HistoryWindowLocked,
        TerminalMsg::HistoryWindowStartOver,
        TerminalMsg::HistoryWindowStartOverConfirm,
        TerminalMsg::HistoryWindowReinsert,
        TerminalMsg::HistoryWindowReinsertHint,
        TerminalMsg::HistoryWindowCopy,
        TerminalMsg::HistoryWindowCopyCommand,
        TerminalMsg::HistoryWindowCopyOutput,
        TerminalMsg::HistoryWindowCopyBoth,
        TerminalMsg::HistoryWindowExport,
        TerminalMsg::HistoryWindowCompare,
        TerminalMsg::HistoryWindowErase,
        TerminalMsg::HistoryWindowEraseBlock,
        TerminalMsg::HistoryWindowErasePeriod,
        TerminalMsg::HistoryWindowEraseBlockAsk,
        TerminalMsg::HistoryWindowErasePeriodAsk,
        TerminalMsg::HistoryWindowEraseConfirm,
        TerminalMsg::HistoryWindowEraseFailed,
    ]);
    messages.extend([
        TerminalMsg::TmuxSession {
            name: "work".into(),
        },
        TerminalMsg::TmuxConnecting,
        TerminalMsg::TmuxHost,
        TerminalMsg::TmuxWindows,
        TerminalMsg::TmuxHint,
        TerminalMsg::TmuxDetach,
        TerminalMsg::TmuxDetaching,
        TerminalMsg::TmuxForceExit,
        TerminalMsg::TmuxTooOld(Some("3.1c".into())),
        TerminalMsg::TmuxTooOld(None),
        TerminalMsg::TmuxTab {
            session: "work".into(),
            host: "prod".into(),
        },
        TerminalMsg::TmuxNested,
    ]);
    messages.push(TerminalMsg::TipBadge);
    messages.extend(Tip::ALL.map(TerminalMsg::TipTitle));
    messages.extend(Tip::ALL.map(TerminalMsg::TipText));
    messages.push(TerminalMsg::TipViaPalette);
    messages.push(TerminalMsg::PresentationStarted);
    messages.push(TerminalMsg::PresentationStartedMasked);
    messages.push(TerminalMsg::PasteCleaned);
    messages.extend([
        TerminalMsg::CopyFailed {
            error: "denied".into(),
        },
        TerminalMsg::ImageNotCopied {
            error: "denied".into(),
        },
        TerminalMsg::PasteRefused,
        TerminalMsg::AddressRefused {
            address: "file://other/a".into(),
            reason: "remote-file".into(),
        },
        TerminalMsg::AddressNotOpened,
        TerminalMsg::PathRefused { name: "a b".into() },
        TerminalMsg::ShellNotStarted {
            error: "denied".into(),
        },
        TerminalMsg::EditorNotStarted {
            name: "vim".into(),
            error: "denied".into(),
        },
        TerminalMsg::FileNotWritten {
            file: "palette.json".into(),
            error: "denied".into(),
        },
        TerminalMsg::CommandNotInserted {
            reason: "Why.".into(),
        },
        TerminalMsg::CommandNotRun {
            reason: "Why.".into(),
        },
    ]);
    messages.push(TerminalMsg::HiddenCharactersRefused {
        text: "<U+202E>".into(),
    });
    messages.push(TerminalMsg::WhatsNewTitle);
    messages.push(TerminalMsg::WhatsNewSince {
        version: "0.6.1".into(),
    });
    messages.push(TerminalMsg::WhatsNewAll);
    messages.push(TerminalMsg::WhatsNewAllChanges);
    messages.extend(ChangeType::ALL.map(TerminalMsg::ChangeGroup));
    messages.push(TerminalMsg::FixesCount { count: 1 });
    messages.push(TerminalMsg::FixesCount { count: 12 });
    messages
}

#[test]
fn all_messages_covers_every_variant() {
    let covered: BTreeSet<usize> = all_messages()
        .iter()
        .map(TerminalMsg::variant_index)
        .collect();
    assert_eq!(
        covered.len(),
        TerminalMsg::VARIANT_COUNT,
        "covered variants: {covered:?}"
    );
}

#[test]
fn program_exited_texts_tell_how_and_that_a_key_closes() {
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Terminal(TerminalMsg::ProgramExited(Exit::Code(0)))
        ),
        "Program ended (code 0). Press any key to close."
    );
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Terminal(TerminalMsg::ProgramExited(Exit::Signal(9)))
        ),
        "Program ended (signal 9). Press any key to close."
    );
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Terminal(TerminalMsg::ProgramExited(Exit::Unknown))
        ),
        "Program ended. Press any key to close."
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Terminal(TerminalMsg::ProgramExited(Exit::Code(2)))
        ),
        "Programme terminé (code 2). Appuyez sur une touche pour fermer."
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Terminal(TerminalMsg::ProgramExited(Exit::Signal(15)))
        ),
        "Programme terminé (signal 15). Appuyez sur une touche pour fermer."
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Terminal(TerminalMsg::ProgramExited(Exit::Unknown))
        ),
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
fn plurals_follow_the_rules_of_the_language() {
    let hidden = |lang, rows| text(lang, &Msg::Terminal(TerminalMsg::LinesHidden { rows }));
    for (lang, rows, expected) in [
        // French takes the singular for 0, the others the plural.
        (Lang::EnUs, 0, "0 lines hidden"),
        (Lang::EnUs, 1, "1 line hidden"),
        (Lang::EnUs, 12, "12 lines hidden"),
        (Lang::Fr, 0, "0 ligne masquée"),
        (Lang::Fr, 1, "1 ligne masquée"),
        (Lang::Fr, 12, "12 lignes masquées"),
        // The plural reads the raw number, the text shows it in the language.
        (Lang::Fr, 1234, "1\u{202f}234 lignes masquées"),
        (Lang::Es, 0, "0 líneas ocultas"),
        (Lang::Es, 1, "1 línea oculta"),
        (Lang::De, 0, "0 Zeilen ausgeblendet"),
        (Lang::De, 1, "1 Zeile ausgeblendet"),
        (Lang::It, 0, "0 righe nascoste"),
        (Lang::It, 1, "1 riga nascosta"),
    ] {
        assert_eq!(hidden(lang, rows), expected, "{lang:?} {rows}");
    }
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Terminal(TerminalMsg::ProgramsRunning(vec!["vim".into()]))
        ),
        "vim est toujours en cours d'exécution"
    );
    for (lang, count, expected) in [
        (Lang::EnUs, 1, "1 fix"),
        (Lang::EnUs, 12, "12 fixes"),
        (Lang::Fr, 12, "12 correctifs"),
    ] {
        assert_eq!(
            text(lang, &Msg::Terminal(TerminalMsg::FixesCount { count })),
            expected,
            "{lang:?} {count}"
        );
    }
}

#[test]
fn messages_with_values_include_them() {
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Terminal(TerminalMsg::CommandFailed { code: 2 })
        ),
        "Command failed (code 2)"
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Terminal(TerminalMsg::CommandFailed { code: 127 })
        ),
        "Commande échouée (code 127)"
    );
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Terminal(TerminalMsg::ProgramsRunning(vec!["vim".into()]))
        ),
        "vim is still running"
    );
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Terminal(TerminalMsg::ProgramsRunning(vec![
                "vim".into(),
                "cargo".into()
            ]))
        ),
        "2 programs are still running: vim, cargo"
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Terminal(TerminalMsg::UpdateAvailable {
                tag: "v0.2.0".into()
            })
        ),
        "Graphene v0.2.0 est disponible"
    );
}
