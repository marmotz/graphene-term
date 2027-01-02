//! Where the user guide explains each action: the help the command palette opens with
//! `F1` on the selected action.

use crate::input::Action;

/// The page of the guide explaining `action` and the anchor of its section, as the
/// English guide has it: the help panel finds the same heading in the other languages.
pub fn section(action: Action) -> (&'static str, &'static str) {
    match action {
        Action::NewTab
        | Action::CloseTab
        | Action::RenameTab
        | Action::NextTab
        | Action::PreviousTab
        | Action::MoveTabLeft
        | Action::MoveTabRight
        | Action::GoToTab(_) => ("tabs-and-panes.md", "tabs"),
        Action::TabColor(_) => ("tabs-and-panes.md", "tab-colors"),
        Action::TabIcon(_) => ("tabs-and-panes.md", "tab-icons"),
        Action::NewTabGroup
        | Action::RemoveTabFromGroup
        | Action::RenameTabGroup
        | Action::CollapseTabGroup
        | Action::UngroupTabs
        | Action::TabGroupColor(_) => ("tabs-and-panes.md", "tab-groups"),
        Action::SplitRight
        | Action::SplitDown
        | Action::ClosePane
        | Action::FocusPane(_)
        | Action::ResizePane(_)
        | Action::NextPane
        | Action::PreviousPane
        | Action::EqualisePanes
        | Action::DetachPane => ("tabs-and-panes.md", "panes"),
        Action::ToggleZoom => ("tabs-and-panes.md", "zoom"),
        Action::ToggleBroadcastAll => ("tabs-and-panes.md", "broadcast"),
        Action::TogglePresentationMode => ("tabs-and-panes.md", "presentation-mode"),
        Action::TogglePanePrivate | Action::ToggleTabPrivate => {
            ("command-blocks.md", "private-panes-and-tabs")
        }
        Action::NewWindow
        | Action::ToggleFullscreen
        | Action::MoveTabToNewWindow
        | Action::MoveTabToWindow => ("tabs-and-panes.md", "windows"),
        Action::CommandPalette => ("tabs-and-panes.md", "command-palette"),
        Action::Snippets => ("snippets.md", "inserting-a-snippet"),
        Action::Quit => ("tabs-and-panes.md", "closing-and-confirmation"),
        Action::ReopenClosed => ("tabs-and-panes.md", "reopening-closed-tabs-and-panes"),
        Action::Copy => ("selection-and-clipboard.md", "copying"),
        Action::Paste => ("selection-and-clipboard.md", "pasting"),
        Action::CreateTrigger => ("triggers.md", "creating-a-trigger-from-a-selection"),
        Action::PreviousBlock
        | Action::NextBlock
        | Action::SelectAllBlocks
        | Action::ClearBlockSelection => ("command-blocks.md", "selecting-a-block"),
        Action::ExportBlock => ("command-blocks.md", "exporting-blocks"),
        Action::CompareBlocks
        | Action::ComparePrevious
        | Action::MarkForCompare
        | Action::CompareWithMarked => ("command-blocks.md", "comparing-blocks"),
        Action::CopyCommand | Action::CopyOutput => {
            ("command-blocks.md", "copying-a-command-or-its-output")
        }
        Action::ToggleFold | Action::ToggleFoldAll => ("command-blocks.md", "folding"),
        Action::ToggleStructuredView => ("command-blocks.md", "structured-view"),
        Action::ToggleFilter => ("command-blocks.md", "filtering-an-output"),
        Action::RerunBlock => ("command-blocks.md", "rerunning-a-command"),
        Action::SshReconnect => ("command-blocks.md", "reconnecting"),
        Action::WatchBlock | Action::StopWatch => ("command-blocks.md", "rerunning-on-each-change"),
        Action::ToggleBookmark
        | Action::NameBookmark
        | Action::PreviousBookmark
        | Action::NextBookmark
        | Action::ListBookmarks => ("command-blocks.md", "bookmarks"),
        Action::ScrollPageUp
        | Action::ScrollPageDown
        | Action::ScrollLineUp
        | Action::ScrollLineDown
        | Action::ScrollToTop
        | Action::ScrollToBottom => ("command-blocks.md", "scrolling"),
        Action::OpenSearch => ("command-blocks.md", "searching-the-history"),
        Action::OpenHistory => ("command-blocks.md", "history-window"),
        Action::Hints => ("hints.md", "entering-the-mode"),
        Action::CopyMode | Action::CopyMove(_) | Action::CopySelect(_) | Action::CopyExtend(_) => {
            ("selection-and-clipboard.md", "copy-mode")
        }
        Action::FontSizeIncrease
        | Action::FontSizeDecrease
        | Action::FontSizeReset
        | Action::FontSizeResetAll => ("keybindings.md", "scrolling-and-font-size"),
        Action::ShowShortcuts => ("keybindings.md", "cheat-sheet"),
        Action::OpenSettings => ("configuration.md", "settings-window"),
        Action::ToggleHelp => ("getting-started.md", "the-help-panel"),
        Action::ToggleAssistant => ("assistant.md", "the-panel"),
        Action::AssistantExplain | Action::AssistantFix | Action::AssistantSuggest => {
            ("assistant.md", "from-a-block")
        }
        Action::ShowWelcome => ("getting-started.md", "the-welcome-page"),
        Action::ShowOnboarding => ("getting-started.md", "the-first-steps-window"),
        Action::Changelog => ("getting-started.md", "the-version-log"),
        Action::Restart => ("configuration.md", "restart-after-an-update"),
        Action::QuitQuickTerminal => ("quick-terminal.md", "quit-the-quick-terminal"),
    }
}
