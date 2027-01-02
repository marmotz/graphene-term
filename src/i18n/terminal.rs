//! The messages of the terminal: its banners, panels, dialogs, blocks, notifications
//! and tmux.

use fluent_bundle::FluentArgs;

use crate::app::Period;
use crate::config::NotPrivateReason;
use crate::help::shortcuts::{FixedGroup, SheetKey};
use crate::help::tips::Tip;
use crate::timeline::export::Format;
use crate::update::changelog::ChangeType;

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

messages! {
    /// A text of the terminal.
    pub enum TerminalMsg {
        /// What the global hotkey does, shown by the desktop under Wayland.
        GlobalShortcutDescription => "global-shortcut-description",
        HintHelp => "hint-help",
        HintChecked { count: usize } => "hint-checked",
        /// Placeholder of the empty search field.
        SearchPlaceholder => "search-placeholder",
        /// Counter of the search bar when its query is not a valid regex.
        InvalidRegex => "invalid-regex",
        /// Zone selector of the search bar: headers and outputs.
        SearchZoneBoth => "search-zone-both",
        /// Zone selector of the search bar: the commands only.
        SearchZoneCommand => "search-zone-command",
        /// Zone selector of the search bar: the outputs only.
        SearchZoneOutput => "search-zone-output",
        /// Status selector of the search bar: every block.
        SearchStatusAll => "search-status-all",
        /// Status selector of the search bar: the blocks that succeeded.
        SearchStatusSuccess => "search-status-success",
        /// Status selector of the search bar: the blocks that failed.
        SearchStatusFailure => "search-status-failure",
        /// Label of an open structured view, going back to the text.
        StructuredText => "structured-text",
        /// Name of the column aligned format.
        StructuredTable => "structured-table",
        /// Label of the filter line of a structured view.
        StructuredFilter => "structured-filter",
        /// Tooltip of the label of a large output.
        StructuredSlow => "structured-slow",
        /// Label of a command line opening the filter of its output.
        FilterLabel => "filter-label",
        /// Mode of a filter step showing the matching lines.
        FilterKeep => "filter-keep",
        /// Mode of a filter step leaving the matching lines out.
        FilterExclude => "filter-exclude",
        /// Field of the lines shown before each match.
        FilterBefore => "filter-before",
        /// Field of the lines shown after each match.
        FilterAfter => "filter-after",
        /// Control adding a text step to a filter.
        FilterAddText => "filter-add-text",
        FilterWaiting => "filter-waiting",
        FilterNotJson => "filter-not-json",
        FilterTruncated => "filter-truncated",
        FilterLines { shown: usize } => "filter-lines",
        /// Lines a filter shows, among those of the output.
        FilterCount { shown: usize, total: usize } => "filter-count",
        BlockMenu => "block-menu",
        /// Why a block cannot be run again.
        RerunNoCommand => "rerun-no-command",
        RerunOtherHost => "rerun-other-host",
        /// Why a block cannot be run again in its directory.
        RerunNoDirectoryChange => "rerun-no-directory-change",
        /// Refusal of the Reconnect action without a dropped connection.
        ReconnectNoConnection => "reconnect-no-connection",
        WatchRemote => "watch-remote",
        WatchNoThread => "watch-no-thread",
        WatchIndicator => "watch-indicator",
        WatchStopTooltip { path: String } => "watch-stop-tooltip",
        WatchBoxTitle => "watch-box-title",
        WatchBoxDirectory => "watch-box-directory",
        WatchBoxPatterns => "watch-box-patterns",
        WatchBoxPatternsHint => "watch-box-patterns-hint",
        WatchBoxKeys { modifier: String } => "watch-box-keys",
        WatchNoDirectory => "watch-no-directory",
        WatchInvalidPattern { pattern: String } => "watch-invalid-pattern",
        WatchDirectoryGone => "watch-directory-gone",
        WatchLimit => "watch-limit",
        WatchFailed { error: String } => "watch-failed",
        WatchStoppedCleared => "watch-stopped-cleared",
        WatchStoppedHost => "watch-stopped-host",
        /// Question before running a block whose directory is not the one of the prompt.
        RerunDirectoryTitle => "rerun-directory-title",
        RerunDirectoryMessage => "rerun-directory-message",
        /// The same question when the shell cannot go to the directory of the block.
        RerunDirectoryUnavailable => "rerun-directory-unavailable",
        /// Line of that dialog: the directory of the block.
        RerunDirectoryOriginal { path: String } => "rerun-directory-original",
        /// Line of that dialog: the directory of the prompt.
        RerunDirectoryCurrent { path: String } => "rerun-directory-current",
        /// Button running the block in the directory of the prompt.
        RerunHere => "rerun-here",
        /// Button running the block in its directory.
        RerunOriginal => "rerun-original",
        /// The shell could not go to the directory of the block.
        RerunDirectoryFailed { path: String } => "rerun-directory-failed",
        /// Count of the selection bar.
        BlocksSelected { count: usize } => "blocks-selected",
        /// Title of a comparison tab, and that of one whose blocks have no command.
        CompareTab { command: String } => "compare-tab",
        CompareTabUnnamed => "compare-tab-unnamed",
        /// The sides of a comparison.
        CompareOlder => "compare-older",
        CompareNewer => "compare-newer",
        CompareNoCommand => "compare-no-command",
        /// Toasts about a comparison with the previous run and about the mark.
        CompareNoPreviousRun => "compare-no-previous-run",
        CompareNoRecordedRun => "compare-no-recorded-run",
        CompareSecretsHidden => "compare-secrets-hidden",
        CompareMarked => "compare-marked",
        CompareSucceeded => "compare-succeeded",
        CompareComputing => "compare-computing",
        CompareIdentical => "compare-identical",
        CompareIdenticalNoise => "compare-identical-noise",
        /// A folded stretch of a comparison.
        CompareFolded { count: usize } => "compare-folded",
        /// The two layouts of a comparison.
        CompareUnified => "compare-unified",
        CompareSideBySide => "compare-side-by-side",
        /// Button swapping the sides of a comparison.
        CompareSwap => "compare-swap",
        CompareCopy => "compare-copy",
        /// Checkbox leaving dates, durations and identifiers out of the comparisons.
        CompareIgnoreNoise => "compare-ignore-noise",
        /// Buttons moving between the differences, and their tooltips.
        ComparePrevious => "compare-previous",
        ComparePreviousTip => "compare-previous-tip",
        CompareNext => "compare-next",
        CompareNextTip => "compare-next-tip",
        /// Button of the selection bar opening the export window.
        SelectionExport => "selection-export",
        /// Tooltip of the status bar of a block. `modifier`: `Ctrl`, or `Cmd` on macOS.
        BlockStatusBar { modifier: String } => "block-status-bar",
        /// Question before a layout of the same name is replaced.
        ReplaceLayoutTitle { name: String } => "replace-layout-title",
        ReplaceLayoutMessage => "replace-layout-message",
        /// Button of the help panel going back to the page seen before.
        HelpBack => "help-back",
        /// Button of the help panel going forward again.
        HelpForward => "help-forward",
        /// Link of the help panel opening the page shown in the browser.
        HelpOnline => "help-online",
        /// Hint of the search field of the help panel.
        HelpSearch => "help-search",
        /// The search of the help panel found nothing.
        HelpNoResults => "help-no-results",
        /// Link opening the help panel on the topic of what it follows.
        HelpLearnMore => "help-learn-more",
        /// Tooltip of the button of the help panel switching it to its light shade.
        HelpLightTheme => "help-light-theme",
        /// Tooltip of the button of the help panel switching it to its dark shade.
        HelpDarkTheme => "help-dark-theme",
        /// Tooltip of the button emptying the search field of the help panel.
        HelpClearSearch => "help-clear-search",
        /// Count of the sections the search of the help panel found.
        HelpResults { count: usize } => "help-results",
        /// What the cheat sheet of the shortcuts shows, under its title.
        HelpShortcutsIntro => "help-shortcuts-intro",
        /// Hint of the field filtering the cheat sheet of the shortcuts.
        HelpFilterShortcuts => "help-filter-shortcuts",
        /// Button of the cheat sheet opening the shortcuts section of the settings.
        HelpEditShortcuts => "help-edit-shortcuts",
        /// An action of the cheat sheet without shortcut.
        HelpNoShortcut => "help-no-shortcut",
        /// Between two shortcuts of one action in the cheat sheet.
        HelpOr => "help-or",
        /// Link of the cheat sheet to the page of the guide on the shortcuts.
        HelpShortcutsGuide => "help-shortcuts-guide",
        /// Name of a group of the cheat sheet whose keys cannot be changed.
        HelpSheetGroup(group: FixedGroup) => help_sheet_group_id,
        /// What keys of the prompt or of the palette do, in the cheat sheet.
        HelpSheetKey(key: SheetKey) => help_sheet_key_id,
        /// The small label above the title of a contextual tip.
        TipBadge => "tip-badge",
        /// Title of a contextual tip.
        TipTitle(tip: Tip) => tip_title_id,
        /// Text of a contextual tip, under its title.
        TipText(tip: Tip) => tip_text_id,
        /// Before the keys of the command palette, in a tip, for an action without a
        /// shortcut of its own: the palette finds it.
        TipViaPalette => "tip-via-palette",
        /// Toast saying that control characters were removed from a paste.
        PresentationStarted => "presentation-started",
        /// The same with the secrets masked, whose detection has limits.
        PresentationStartedMasked => "presentation-started-masked",
        PasteCleaned => "paste-cleaned",
        /// Toast saying that a program wrote the clipboard.
        ProgramCopied => "program-copied",
        /// The server refused to move the tab: nothing changed.
        TabNotMoved => "tab-not-moved",
        /// The tab left its window but reached no other one.
        TabLeftDetached => "tab-left-detached",
        /// Toast saying that a program was not let write the clipboard.
        ProgramCopyRefused => "program-copy-refused",
        /// Toast saying that the copy the user allowed is done.
        Copied => "copied",
        /// Title of the version log page of the help panel, and the entry of its menu.
        WhatsNewTitle => "whats-new-title",
        /// Title of the version log page after an update: the version seen last.
        WhatsNewSince { version: String } => "whats-new-since",
        /// Link of the version log page to the whole history.
        WhatsNewAll => "whats-new-all",
        /// Link under a version of the version log to its release on GitHub.
        WhatsNewAllChanges => "whats-new-all-changes",
        /// Title of a group of changes of the version log.
        ChangeGroup(kind: ChangeType) => change_group_id,
        /// A folded group of fixes of the version log: how many it holds.
        FixesCount { count: usize } => "fixes-count",
        /// Title of the export window, by the number of blocks.
        ExportTitle { count: usize } => "export-title",
        ExportFormat(format: Format) => export_format_id,
        /// Checkbox of the export window hiding the detected secrets.
        ExportMaskSecrets => "export-mask-secrets",
        /// Checkbox of the export window hiding the user, the machine and the home
        /// directory.
        ExportMaskIdentity => "export-mask-identity",
        /// Under the checkboxes: the detection is not exhaustive.
        ExportMaskHint => "export-mask-hint",
        /// Button of the export window hiding the text selected in its preview.
        ExportMaskSelection => "export-mask-selection",
        /// Under the value of a hidden part, in its tooltip.
        ExportMarkRestore => "export-mark-restore",
        /// Under a value shown again, in its tooltip.
        ExportMarkHide => "export-mark-hide",
        /// Above the picture of the export window.
        ExportPictureCorrections => "export-picture-corrections",
        /// Why there is no picture: over the `max` pixels of the graphics card.
        ExportTooLarge { max: u32 } => "export-too-large",
        ExportPictureFailed { error: String } => "export-picture-failed",
        ExportCopyFailed { error: String } => "export-copy-failed",
        /// Button of the export window saving to a file.
        ExportSave => "export-save",
        ExportSaveFailed { error: String } => "export-save-failed",
        /// Title of the first steps window.
        OnboardingTitle => "onboarding-title",
        /// Title of the theme step.
        OnboardingTheme => "onboarding-theme",
        /// What the theme step is for.
        OnboardingThemeHint => "onboarding-theme-hint",
        /// Title of the font step.
        OnboardingFont => "onboarding-font",
        /// What the font step is for.
        OnboardingFontHint => "onboarding-font-hint",
        /// Heading of the step of the first steps window on the shortcuts.
        OnboardingShortcuts => "onboarding-shortcuts",
        /// What the shortcuts step lists, under its heading.
        OnboardingShortcutsHint => "onboarding-shortcuts-hint",
        /// Heading of the step of the first steps window on the assistant.
        /// First steps window: title of the help step.
        OnboardingHelp => "onboarding-help",
        /// First steps window: what the help step is for.
        OnboardingHelpHint => "onboarding-help-hint",
        OnboardingAssistant => "onboarding-assistant",
        /// What the assistant step is for.
        OnboardingAssistantHint => "onboarding-assistant-hint",
        /// Link of the first steps window opening the help.
        OnboardingOpenHelp => "onboarding-open-help",
        /// Button of the first steps window going back a step.
        OnboardingPrevious => "onboarding-previous",
        /// Button of the first steps window going to the next step.
        OnboardingNext => "onboarding-next",
        /// Button of the last step of the first steps window, closing it.
        OnboardingFinish => "onboarding-finish",
        /// Button closing the first steps window at any step.
        OnboardingSkip => "onboarding-skip",
        // The history window.
        HistoryWindowTitle => "history-window-title",
        /// Hint of the empty search field.
        HistoryWindowSearch => "history-window-search",
        HistoryWindowFailedOnly => "history-window-failed-only",
        HistoryWindowThisFolder => "history-window-this-folder",
        HistoryWindowAllHosts => "history-window-all-hosts",
        HistoryWindowLocalHost => "history-window-local-host",
        /// A period of the filter.
        HistoryWindowPeriod(period: Period) => history_period_id,
        HistoryWindowCount { count: usize } => "history-window-count",
        /// The count when older blocks are not listed yet.
        HistoryWindowCountMore { count: usize } => "history-window-count-more",
        HistoryWindowLoading => "history-window-loading",
        HistoryWindowEmpty => "history-window-empty",
        HistoryWindowNoMatch => "history-window-no-match",
        /// Exit code of a command which failed.
        HistoryWindowExit { code: i32 } => "history-window-exit",
        /// A command whose pane was closed while it ran.
        HistoryWindowInterrupted => "history-window-interrupted",
        HistoryWindowTurnOn => "history-window-turn-on",
        /// Line under the output read back into a reopened pane.
        RestoredOutput => "restored-output",
        /// Line of a reopened pane when the block history is off.
        RestoredOutputHint => "restored-output-hint",
        HistoryWindowLocked => "history-window-locked",
        /// Button asking to erase a history which cannot be opened.
        HistoryWindowStartOver => "history-window-start-over",
        HistoryWindowStartOverConfirm => "history-window-start-over-confirm",
        /// Button putting the command of a recorded block at the prompt.
        HistoryWindowReinsert => "history-window-reinsert",
        HistoryWindowReinsertHint => "history-window-reinsert-hint",
        /// Menu of the copy actions.
        HistoryWindowCopy => "history-window-copy",
        /// Menu of the erasures.
        HistoryWindowErase => "history-window-erase",
        HistoryWindowCopyCommand => "history-window-copy-command",
        HistoryWindowCopyOutput => "history-window-copy-output",
        HistoryWindowCopyBoth => "history-window-copy-both",
        HistoryWindowExport => "history-window-export",
        HistoryWindowCompare => "history-window-compare",
        HistoryWindowEraseBlock => "history-window-erase-block",
        HistoryWindowErasePeriod => "history-window-erase-period",
        HistoryWindowEraseBlockAsk => "history-window-erase-block-ask",
        HistoryWindowErasePeriodAsk => "history-window-erase-period-ask",
        HistoryWindowEraseConfirm => "history-window-erase-confirm",
        HistoryWindowEraseFailed => "history-window-erase-failed",
        /// Button binding a captured shortcut over the other action.
        Replace => "replace",
        // Close confirmation dialog.
        ConfirmCloseTitle(target: CloseTarget) => confirm_close_title_id,
        /// Foreground programs still running, at least one.
        ProgramsRunning(programs: Vec<String>) => programs_running_id,
        Close => "close",
        Cancel => "cancel",
        /// Closes the window, its programs left running in the background.
        KeepInBackground => "keep-in-background",
        /// Closes the window and stops its programs.
        StopAll => "stop-all",
        /// The box that makes the answer the `window.on_close` setting.
        DontAskAgain => "dont-ask-again",
        // Dialog asking before a paste which may run lines at once.
        /// Title, counting the lines of the text.
        PasteDialogTitle { count: usize } => "paste-dialog-title",
        PasteDialogMessage => "paste-dialog-message",
        /// The dialog showing the text a program asks to put in the clipboard.
        ClipboardDialogTitle => "clipboard-dialog-title",
        ClipboardDialogMessage => "clipboard-dialog-message",
        // Dialog asking before addresses a program chose are opened.
        /// Title, counting the addresses.
        OpenLinksDialogTitle { count: usize } => "open-links-dialog-title",
        OpenLinksDialogMessage => "open-links-dialog-message",
        /// The lines a preview leaves out.
        PreviewMoreLines { count: usize } => "preview-more-lines",
        // Dialog asking how to integrate the shell of an `ssh` host.
        /// Title, naming the `user@host`.
        SshDialogTitle { host: String } => "ssh-dialog-title",
        /// The `user@host` the request comes from, under the title.
        SshDialogOrigin { host: String } => "ssh-dialog-origin",
        SshDialogMessage => "ssh-dialog-message",
        SshKeepCache => "ssh-keep-cache",
        SshNoTrace => "ssh-no-trace",
        SshDisable => "ssh-disable",
        /// Banner of an `ssh` host without command blocks. `reason` is the code sent by the
        /// bootstrap script, `detail` its argument (the shell name).
        SshUnsupported { host: String, reason: String, detail: String } => "ssh-unsupported",
        // Card of a tmux control pane.
        /// Its title: the name of the session.
        TmuxSession { name: String } => "tmux-session",
        /// Its title until tmux answers.
        TmuxConnecting => "tmux-connecting",
        TmuxHost => "tmux-host",
        TmuxWindows => "tmux-windows",
        TmuxHint => "tmux-hint",
        TmuxDetach => "tmux-detach",
        TmuxDetaching => "tmux-detaching",
        TmuxForceExit => "tmux-force-exit",
        /// Banner of a tmux too old for its control mode: its version, `None` when it is
        /// unreadable.
        TmuxTooOld(version: Option<String>) => tmux_too_old_id,
        /// Banner of a snippet or a hint not inserted: the part of it showing its hidden
        /// characters.
        HiddenCharactersRefused { text: String } => "hidden-characters-refused",
        // Toasts of failures.
        CopyFailed { error: String } => "copy-failed",
        ImageNotCopied { error: String } => "image-not-copied",
        /// A box is open over the window.
        PasteRefused => "paste-refused",
        /// `reason` is `remote-file`, `no-scheme` or `scheme`.
        AddressRefused { address: String, reason: String } => "address-refused",
        /// A box is open over the window.
        AddressNotOpened => "address-not-opened",
        /// The name of a dropped file which may not be typed.
        PathRefused { name: String } => "path-refused",
        ShellNotStarted { error: String } => "shell-not-started",
        EditorNotStarted { name: String, error: String } => "editor-not-started",
        FileNotWritten { file: String, error: String } => "file-not-written",
        /// `reason` is the translated sentence saying why.
        CommandNotInserted { reason: String } => "command-not-inserted",
        /// `reason` is the translated sentence saying why.
        CommandNotRun { reason: String } => "command-not-run",
        /// Tooltip of a tmux tab.
        TmuxTab { session: String, host: String } => "tmux-tab",
        /// Written in a pane of tmux where `tmux -CC` is started again.
        TmuxNested => "tmux-nested",
        // Icon of the windows kept in the background.
        /// Tooltip of the icon and body of its notification: the detached windows, at least
        /// one.
        WindowsInBackground { count: usize } => "windows-in-background",
        // Update banner.
        /// A newer release, by its tag.
        UpdateAvailable { tag: String } => "update-available",
        OpenRelease => "open-release",
        IgnoreVersion => "ignore-version",
        // Banner of a newer version installed while Graphene runs.
        /// The installed version.
        VersionInstalled { version: String } => "version-installed",
        /// Restarts Graphene, from the banner and its confirmation dialog.
        Restart => "restart",
        // Banner of a window that runs its programs itself.
        LocalPrograms => "local-programs",
        /// Same, because the runtime folder `dir` is refused.
        LocalProgramsRefused { dir: String, reason: NotPrivateReason } => local_programs_refused_id,
        // Command blocks.
        /// Summary of a folded block: its hidden output rows.
        LinesHidden { rows: usize } => "lines-hidden",
        /// Explanation of a failure: the shell does not find the command.
        FailureCommandNotFound { name: String } => "failure-command-not-found",
        /// The same without the name of the command.
        FailureCommandUnknown => "failure-command-unknown",
        /// Explanation of a failure: a script lacks the permission to be run.
        FailureNotExecutable { path: String } => "failure-not-executable",
        /// Explanation of a failure: a file is not allowed to the user.
        FailurePermission { path: String } => "failure-permission",
        /// The same without the name of the file.
        FailurePermissionUnknown => "failure-permission-unknown",
        /// Explanation of a failure: a file or folder does not exist.
        FailureNoSuchFile { path: String } => "failure-no-such-file",
        /// The same without the name of the file.
        FailureNoSuchFileUnknown => "failure-no-such-file-unknown",
        /// Explanation of a failure: a network port is taken.
        FailurePortInUse { port: String } => "failure-port-in-use",
        /// The same without the number of the port.
        FailurePortInUseUnknown => "failure-port-in-use-unknown",
        /// Explanation of a failure: the disk is full.
        FailureDiskFull => "failure-disk-full",
        /// Button inserting the suggested command at the prompt, without running it.
        FailureInsert => "failure-insert",
        /// Button running the suggested command at once.
        FailureRun => "failure-run",
        // Desktop notifications.
        /// Title of the notification of a command that succeeded, or whose status is
        /// unknown.
        CommandFinished => "command-finished",
        /// Title of the notification of a command that failed, by its exit code.
        CommandFailed { code: i32 } => "command-failed",
        /// Body of the notification of a bell.
        Bell => "bell",
        /// Action of a notification: shows the pane that raised it.
        ShowPane => "show-pane",
        // `-E`.
        /// Shown in the pane once its program ended: how, and that a key closes it.
        ProgramExited(exit: Exit) => program_exited_id,
        /// Action of the configuration banner: opens the settings.
        ViewSettings => "view-settings",
    }
}

fn help_sheet_group_id<'a>(group: &FixedGroup, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("group", group.key());
    "help-sheet-group"
}

fn help_sheet_key_id<'a>(key: &SheetKey, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("key", key.key());
    "help-sheet-key"
}

fn tip_title_id<'a>(tip: &Tip, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("tip", tip.id().replace('_', "-"));
    "tip-title"
}

fn tip_text_id<'a>(tip: &Tip, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("tip", tip.id().replace('_', "-"));
    "tip-text"
}

fn change_group_id<'a>(kind: &ChangeType, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("kind", change_key(*kind));
    "change-group"
}

fn export_format_id<'a>(format: &Format, args: &mut FluentArgs<'a>) -> &'static str {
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

fn history_period_id<'a>(period: &Period, args: &mut FluentArgs<'a>) -> &'static str {
    args.set(
        "period",
        match period {
            Period::Any => "any",
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
            Period::Quarter => "quarter",
        },
    );
    "history-window-period"
}

fn confirm_close_title_id<'a>(target: &CloseTarget, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("target", close_target_key(*target));
    "confirm-close-title"
}

fn programs_running_id<'a>(programs: &'a [String], args: &mut FluentArgs<'a>) -> &'static str {
    args.set("count", programs.len());
    args.set("programs", programs.join(", "));
    "programs-running"
}

/// An unreadable version has its own message.
fn tmux_too_old_id<'a>(version: &'a Option<String>, args: &mut FluentArgs<'a>) -> &'static str {
    match version {
        None => "tmux-unreadable",
        Some(version) => {
            args.set("version", version.as_str());
            "tmux-too-old"
        }
    }
}

fn local_programs_refused_id<'a>(
    dir: &'a str,
    reason: &NotPrivateReason,
    args: &mut FluentArgs<'a>,
) -> &'static str {
    args.set("reason", not_private_key(*reason));
    args.set("dir", dir);
    "local-programs-refused"
}

fn program_exited_id<'a>(exit: &Exit, args: &mut FluentArgs<'a>) -> &'static str {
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

#[cfg(test)]
pub(super) mod tests;
