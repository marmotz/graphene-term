//! Translation of keyboard input into PTY bytes and application actions.

pub mod hidden;
pub mod ime;
pub mod input_editor;
pub mod keybindings;
pub mod keyboard_protocol;
pub mod line_edit;
pub mod mouse;
pub mod physical_keys;
pub mod platform;
pub mod shown_keys;

use crate::i18n::ActionMsg;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::theme::tab_color::{NamedTabColor, TabColorChoice};
use alacritty_terminal::term::TermMode;

use crate::i18n::{AssistantMsg, Direction, Msg, TerminalMsg};
use crate::input::input_editor::EditorCommand;
use crate::input::keyboard_protocol::KeyInput;
use crate::input::platform::Platform;
use crate::terminal::copy_mode::{CopyArrow, CopyMotion, CopySelect};

fn copy_move_name(motion: CopyMotion) -> &'static str {
    match motion {
        CopyMotion::Left => "copy_left",
        CopyMotion::Right => "copy_right",
        CopyMotion::Up => "copy_up",
        CopyMotion::Down => "copy_down",
        CopyMotion::WordNext => "copy_word_next",
        CopyMotion::WordPrevious => "copy_word_previous",
        CopyMotion::WordEnd => "copy_word_end",
        CopyMotion::LineStart => "copy_line_start",
        CopyMotion::LineEnd => "copy_line_end",
        CopyMotion::FirstNonBlank => "copy_first_non_blank",
        CopyMotion::PageUp => "copy_page_up",
        CopyMotion::PageDown => "copy_page_down",
        CopyMotion::BlockStart => "copy_block_start",
        CopyMotion::BlockEnd => "copy_block_end",
    }
}

fn copy_select_name(kind: CopySelect) -> &'static str {
    match kind {
        CopySelect::Chars => "copy_select",
        CopySelect::Lines => "copy_select_lines",
        CopySelect::Block => "copy_select_block",
    }
}

fn copy_extend_name(arrow: CopyArrow) -> &'static str {
    match arrow {
        CopyArrow::Left => "copy_extend_left",
        CopyArrow::Right => "copy_extend_right",
        CopyArrow::Up => "copy_extend_up",
        CopyArrow::Down => "copy_extend_down",
    }
}

/// Actions handled by Graphene Term itself rather than forwarded to the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Copy,
    Paste,
    ScrollPageUp,
    ScrollPageDown,
    ScrollLineUp,
    ScrollLineDown,
    ScrollToTop,
    ScrollToBottom,
    FontSizeIncrease,
    FontSizeDecrease,
    FontSizeReset,
    /// Gives every pane the configured font size.
    FontSizeResetAll,
    PreviousBlock,
    NextBlock,
    /// Selects every finished block and the command running; no default key.
    SelectAllBlocks,
    /// Empties the block selection; no default key.
    ClearBlockSelection,
    CopyCommand,
    CopyOutput,
    ExportBlock,
    /// Compares the outputs of the two selected blocks in a tab of its own.
    CompareBlocks,
    /// Compares the targeted block with the previous run of its command; no default key.
    ComparePrevious,
    /// Marks the targeted block to be compared with another one; no default key.
    MarkForCompare,
    /// Compares the targeted block with the marked one; no default key.
    CompareWithMarked,
    ToggleFold,
    ToggleFoldAll,
    /// Runs the command of a block again; no default key.
    RerunBlock,
    /// Runs the `ssh` of the last dropped connection again.
    SshReconnect,
    /// Runs the command of a block on each file change; no default key.
    WatchBlock,
    /// Stops the watch of the pane; no default key.
    StopWatch,
    ToggleBookmark,
    ToggleStructuredView,
    /// Opens the filter of the output of a block, or closes it.
    ToggleFilter,
    NameBookmark,
    PreviousBookmark,
    NextBookmark,
    /// Lists the marked blocks of the active pane.
    ListBookmarks,
    /// Opens the trigger editor on the text selected in the active pane; no default key.
    CreateTrigger,
    /// Opens the search bar of the active pane, or gives it the keyboard back.
    OpenSearch,
    /// Labels the URLs, identifiers and numbers on screen.
    Hints,
    /// Enters the copy mode: a keyboard cursor over the history.
    CopyMode,
    /// Moves the cursor of the copy mode; nothing outside it, no default key.
    CopyMove(CopyMotion),
    /// Starts, changes or drops the selection of the copy mode; no default key outside it.
    CopySelect(CopySelect),
    /// Moves the cursor of the copy mode, selecting; no default key outside it.
    CopyExtend(CopyArrow),
    /// Splits the active pane, the new one on its right.
    SplitRight,
    /// Splits the active pane, the new one below it.
    SplitDown,
    ClosePane,
    /// Gives the focus to the neighbour pane in a direction.
    FocusPane(Direction),
    /// Grows the active pane toward a direction.
    ResizePane(Direction),
    NextPane,
    PreviousPane,
    /// Zooms the active pane to the whole tab, or back.
    ToggleZoom,
    /// Sends the typed input to every pane of the tab, or stops doing so.
    ToggleBroadcastAll,
    TogglePanePrivate,
    ToggleTabPrivate,
    /// Opens the history window, on the recorded blocks; no default key.
    OpenHistory,
    /// Gives every pane of the tab an equal share; no default key.
    EqualisePanes,
    /// Moves the active pane into a new tab; no default key.
    DetachPane,
    /// Opens a box renaming the active tab; no default key.
    RenameTab,
    /// Colors the active tab, or gives it its default look back; no default key.
    TabColor(TabColorChoice),
    /// Gives the active tab an icon, `None` for the automatic one; no default key.
    TabIcon(Option<TabIcon>),
    /// Asks a name for a new group holding the active tab; no default key.
    NewTabGroup,
    /// Takes the active tab out of its group; no default key.
    RemoveTabFromGroup,
    /// Opens a box renaming the group of the active tab; no default key.
    RenameTabGroup,
    /// Collapses the group of the active tab; no default key.
    CollapseTabGroup,
    /// Dissolves the group of the active tab; no default key.
    UngroupTabs,
    /// Colors the group of the active tab, `None` asking for a `#rrggbb` color; no
    /// default key.
    TabGroupColor(Option<NamedTabColor>),
    /// Opens a tab after the last one.
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    /// Moves the active tab one place; nothing at the edge; no default key.
    MoveTabLeft,
    MoveTabRight,
    /// Shows the tab of this number, counted from 1.
    GoToTab(u8),
    /// Opens the command palette.
    CommandPalette,
    /// Opens the command palette on the snippets only.
    Snippets,
    /// Shows the settings window.
    OpenSettings,
    /// Opens the help panel on the page seen last, or closes it.
    ToggleHelp,
    /// Opens the assistant panel, or closes it; nothing while the assistant is off.
    ToggleAssistant,
    /// Asks the assistant to explain a block or the selection.
    AssistantExplain,
    /// Asks the assistant to fix a failed command.
    AssistantFix,
    /// Asks the assistant for a command from a description.
    AssistantSuggest,
    /// Opens the help panel on the cheat sheet of the shortcuts, or closes it.
    ShowShortcuts,
    /// Opens the help panel on the welcome page.
    ShowWelcome,
    /// Opens the first steps window; no default key.
    ShowOnboarding,
    /// Opens the help panel on the version log, the whole history; no default key.
    Changelog,
    /// Opens another window, in the directory of the active pane.
    NewWindow,
    /// Fills the screen with the window, or gives it back its size.
    ToggleFullscreen,
    /// Opens the last closed tab or pane again, with new shells.
    ReopenClosed,
    /// Moves the active tab, its programs running on, to a window of its own; no default
    /// key.
    MoveTabToNewWindow,
    /// Asks which other window the active tab moves to; no default key.
    MoveTabToWindow,
    /// Closes the window; the quick terminal hides and starts over.
    Quit,
    /// Enters the presentation mode of the window, or leaves it; no default key.
    TogglePresentationMode,
    /// Ends the quick terminal process; no default key, nothing in an ordinary window.
    QuitQuickTerminal,
    /// Restarts Graphene on the installed binary, keeping the programs of a window that
    /// runs on the multiplexing server; no default key.
    Restart,
}

impl Action {
    /// Whether the action does something while a comparison covers the panes: those of
    /// the tabs, the window and the application. The others would act on what is hidden.
    pub fn acts_while_comparing(self) -> bool {
        matches!(
            self,
            Action::NewTab
                | Action::CloseTab
                | Action::NextTab
                | Action::PreviousTab
                | Action::GoToTab(_)
                | Action::ReopenClosed
                | Action::NewWindow
                | Action::ToggleFullscreen
                | Action::TogglePresentationMode
                | Action::Quit
                | Action::QuitQuickTerminal
                | Action::Restart
                | Action::CommandPalette
                | Action::OpenSettings
                | Action::ToggleHelp
                | Action::ShowShortcuts
                | Action::ShowWelcome
                | Action::ShowOnboarding
                | Action::Changelog
        )
    }

    /// Every action the command palette lists, in its default order. The tabs are
    /// listed by the palette itself, so `GoToTab` is left out, and so is the palette.
    pub const ALL: [Action; 147] = [
        Action::NewTab,
        Action::CloseTab,
        Action::RenameTab,
        Action::TabColor(TabColorChoice::Named(NamedTabColor::Red)),
        Action::TabColor(TabColorChoice::Named(NamedTabColor::Green)),
        Action::TabColor(TabColorChoice::Named(NamedTabColor::Yellow)),
        Action::TabColor(TabColorChoice::Named(NamedTabColor::Blue)),
        Action::TabColor(TabColorChoice::Named(NamedTabColor::Magenta)),
        Action::TabColor(TabColorChoice::Named(NamedTabColor::Cyan)),
        Action::TabColor(TabColorChoice::Custom),
        Action::TabColor(TabColorChoice::Default),
        Action::TabIcon(Some(TabIcon::Shell)),
        Action::TabIcon(Some(TabIcon::Editor)),
        Action::TabIcon(Some(TabIcon::Ssh)),
        Action::TabIcon(Some(TabIcon::Docker)),
        Action::TabIcon(Some(TabIcon::Kubernetes)),
        Action::TabIcon(Some(TabIcon::Git)),
        Action::TabIcon(Some(TabIcon::Python)),
        Action::TabIcon(Some(TabIcon::Rust)),
        Action::TabIcon(Some(TabIcon::Javascript)),
        Action::TabIcon(Some(TabIcon::Java)),
        Action::TabIcon(Some(TabIcon::Database)),
        Action::TabIcon(Some(TabIcon::Build)),
        Action::TabIcon(Some(TabIcon::Packages)),
        Action::TabIcon(Some(TabIcon::Files)),
        Action::TabIcon(Some(TabIcon::Pager)),
        Action::TabIcon(Some(TabIcon::Monitor)),
        Action::TabIcon(Some(TabIcon::Network)),
        Action::TabIcon(Some(TabIcon::Assistant)),
        Action::TabIcon(Some(TabIcon::Program)),
        Action::TabIcon(None),
        Action::NewTabGroup,
        Action::RemoveTabFromGroup,
        Action::RenameTabGroup,
        Action::CollapseTabGroup,
        Action::UngroupTabs,
        Action::TabGroupColor(Some(NamedTabColor::Red)),
        Action::TabGroupColor(Some(NamedTabColor::Green)),
        Action::TabGroupColor(Some(NamedTabColor::Yellow)),
        Action::TabGroupColor(Some(NamedTabColor::Blue)),
        Action::TabGroupColor(Some(NamedTabColor::Magenta)),
        Action::TabGroupColor(Some(NamedTabColor::Cyan)),
        Action::TabGroupColor(None),
        Action::ClosePane,
        Action::SplitRight,
        Action::SplitDown,
        Action::NextTab,
        Action::PreviousTab,
        Action::MoveTabLeft,
        Action::MoveTabRight,
        Action::MoveTabToNewWindow,
        Action::MoveTabToWindow,
        Action::NextPane,
        Action::PreviousPane,
        Action::FocusPane(Direction::Left),
        Action::FocusPane(Direction::Right),
        Action::FocusPane(Direction::Up),
        Action::FocusPane(Direction::Down),
        Action::ResizePane(Direction::Left),
        Action::ResizePane(Direction::Right),
        Action::ResizePane(Direction::Up),
        Action::ResizePane(Direction::Down),
        Action::ToggleZoom,
        Action::ToggleBroadcastAll,
        Action::TogglePanePrivate,
        Action::ToggleTabPrivate,
        Action::EqualisePanes,
        Action::DetachPane,
        Action::Copy,
        Action::Paste,
        Action::CreateTrigger,
        Action::CopyCommand,
        Action::CopyOutput,
        Action::ExportBlock,
        Action::CompareBlocks,
        Action::ComparePrevious,
        Action::MarkForCompare,
        Action::CompareWithMarked,
        Action::PreviousBlock,
        Action::NextBlock,
        Action::SelectAllBlocks,
        Action::ClearBlockSelection,
        Action::ToggleFold,
        Action::ToggleFoldAll,
        Action::RerunBlock,
        Action::SshReconnect,
        Action::WatchBlock,
        Action::StopWatch,
        Action::ToggleBookmark,
        Action::ToggleStructuredView,
        Action::ToggleFilter,
        Action::NameBookmark,
        Action::PreviousBookmark,
        Action::NextBookmark,
        Action::ListBookmarks,
        Action::OpenSearch,
        Action::OpenHistory,
        Action::Hints,
        Action::CopyMode,
        Action::CopyMove(CopyMotion::Left),
        Action::CopyMove(CopyMotion::Right),
        Action::CopyMove(CopyMotion::Up),
        Action::CopyMove(CopyMotion::Down),
        Action::CopyMove(CopyMotion::WordNext),
        Action::CopyMove(CopyMotion::WordPrevious),
        Action::CopyMove(CopyMotion::WordEnd),
        Action::CopyMove(CopyMotion::LineStart),
        Action::CopyMove(CopyMotion::LineEnd),
        Action::CopyMove(CopyMotion::FirstNonBlank),
        Action::CopyMove(CopyMotion::PageUp),
        Action::CopyMove(CopyMotion::PageDown),
        Action::CopyMove(CopyMotion::BlockStart),
        Action::CopyMove(CopyMotion::BlockEnd),
        Action::CopySelect(CopySelect::Chars),
        Action::CopySelect(CopySelect::Lines),
        Action::CopySelect(CopySelect::Block),
        Action::CopyExtend(CopyArrow::Left),
        Action::CopyExtend(CopyArrow::Right),
        Action::CopyExtend(CopyArrow::Up),
        Action::CopyExtend(CopyArrow::Down),
        Action::ScrollPageUp,
        Action::ScrollPageDown,
        Action::ScrollLineUp,
        Action::ScrollLineDown,
        Action::ScrollToTop,
        Action::ScrollToBottom,
        Action::FontSizeIncrease,
        Action::FontSizeDecrease,
        Action::FontSizeReset,
        Action::FontSizeResetAll,
        Action::OpenSettings,
        Action::ToggleHelp,
        Action::ToggleAssistant,
        Action::AssistantExplain,
        Action::AssistantFix,
        Action::AssistantSuggest,
        Action::ShowShortcuts,
        Action::ShowWelcome,
        Action::ShowOnboarding,
        Action::Changelog,
        Action::Restart,
        Action::NewWindow,
        Action::ToggleFullscreen,
        Action::TogglePresentationMode,
        Action::ReopenClosed,
        Action::Quit,
        Action::QuitQuickTerminal,
    ];

    /// Stable name of the action: the snake_case of its variant, the direction or tab
    /// number appended (`focus_pane_left`, `go_to_tab_3`). Stored in the palette's
    /// recent file, and the name the keybindings use.
    #[expect(clippy::too_many_lines, reason = "one arm per action")]
    pub fn id(self) -> String {
        let direction = |direction| match direction {
            Direction::Left => "left",
            Direction::Right => "right",
            Direction::Up => "up",
            Direction::Down => "down",
        };
        let name = match self {
            Action::Copy => "copy",
            Action::Paste => "paste",
            Action::ScrollPageUp => "scroll_page_up",
            Action::ScrollPageDown => "scroll_page_down",
            Action::ScrollLineUp => "scroll_line_up",
            Action::ScrollLineDown => "scroll_line_down",
            Action::ScrollToTop => "scroll_to_top",
            Action::ScrollToBottom => "scroll_to_bottom",
            Action::FontSizeIncrease => "font_size_increase",
            Action::FontSizeDecrease => "font_size_decrease",
            Action::FontSizeReset => "font_size_reset",
            Action::FontSizeResetAll => "font_size_reset_all",
            Action::PreviousBlock => "previous_block",
            Action::NextBlock => "next_block",
            Action::SelectAllBlocks => "select_all_blocks",
            Action::ClearBlockSelection => "clear_block_selection",
            Action::CopyCommand => "copy_command",
            Action::CopyOutput => "copy_output",
            Action::ExportBlock => "export_block",
            Action::CompareBlocks => "compare_blocks",
            Action::ComparePrevious => "compare_previous",
            Action::MarkForCompare => "mark_for_compare",
            Action::CompareWithMarked => "compare_with_marked",
            Action::ToggleFold => "toggle_fold",
            Action::ToggleFoldAll => "toggle_fold_all",
            Action::RerunBlock => "rerun_block",
            Action::SshReconnect => "ssh_reconnect",
            Action::WatchBlock => "watch_block",
            Action::StopWatch => "stop_watch",
            Action::ToggleBookmark => "toggle_bookmark",
            Action::ToggleStructuredView => "toggle_structured_view",
            Action::ToggleFilter => "toggle_filter",
            Action::NameBookmark => "name_bookmark",
            Action::PreviousBookmark => "previous_bookmark",
            Action::NextBookmark => "next_bookmark",
            Action::ListBookmarks => "list_bookmarks",
            Action::OpenSearch => "open_search",
            Action::OpenHistory => "open_history",
            Action::Hints => "hints",
            Action::CopyMode => "copy_mode",
            Action::CopyMove(motion) => copy_move_name(motion),
            Action::CopySelect(kind) => copy_select_name(kind),
            Action::CopyExtend(arrow) => copy_extend_name(arrow),
            Action::CreateTrigger => "create_trigger",
            Action::SplitRight => "split_right",
            Action::SplitDown => "split_down",
            Action::ClosePane => "close_pane",
            Action::FocusPane(d) => return format!("focus_pane_{}", direction(d)),
            Action::ResizePane(d) => return format!("resize_pane_{}", direction(d)),
            Action::NextPane => "next_pane",
            Action::PreviousPane => "previous_pane",
            Action::ToggleZoom => "toggle_zoom",
            Action::ToggleBroadcastAll => "toggle_broadcast_all",
            Action::TogglePanePrivate => "toggle_pane_private",
            Action::ToggleTabPrivate => "toggle_tab_private",
            Action::EqualisePanes => "equalise_panes",
            Action::DetachPane => "detach_pane",
            Action::RenameTab => "rename_tab",
            Action::TabColor(choice) => return format!("tab_color_{}", choice.name()),
            Action::TabIcon(icon) => {
                return format!("tab_icon_{}", icon.map_or("automatic", TabIcon::name));
            }
            Action::NewTabGroup => "new_tab_group",
            Action::RemoveTabFromGroup => "remove_tab_from_group",
            Action::RenameTabGroup => "rename_tab_group",
            Action::CollapseTabGroup => "collapse_tab_group",
            Action::UngroupTabs => "ungroup_tabs",
            Action::TabGroupColor(color) => {
                return format!(
                    "tab_group_color_{}",
                    color.map_or("custom", NamedTabColor::name)
                );
            }
            Action::NewTab => "new_tab",
            Action::CloseTab => "close_tab",
            Action::NextTab => "next_tab",
            Action::PreviousTab => "previous_tab",
            Action::MoveTabLeft => "move_tab_left",
            Action::MoveTabRight => "move_tab_right",
            Action::MoveTabToNewWindow => "move_tab_to_new_window",
            Action::MoveTabToWindow => "move_tab_to_window",
            Action::GoToTab(number) => return format!("go_to_tab_{number}"),
            Action::CommandPalette => "command_palette",
            Action::Snippets => "snippets",
            Action::OpenSettings => "open_settings",
            Action::ToggleHelp => "toggle_help",
            Action::ToggleAssistant => "toggle_assistant",
            Action::AssistantExplain => "assistant_explain",
            Action::AssistantFix => "assistant_fix",
            Action::AssistantSuggest => "assistant_suggest",
            Action::ShowShortcuts => "show_shortcuts",
            Action::ShowWelcome => "show_welcome",
            Action::ShowOnboarding => "show_onboarding",
            Action::Changelog => "changelog",
            Action::NewWindow => "new_window",
            Action::ToggleFullscreen => "toggle_fullscreen",
            Action::TogglePresentationMode => "toggle_presentation_mode",
            Action::ReopenClosed => "reopen_closed",
            Action::Quit => "quit",
            Action::QuitQuickTerminal => "quit_quick_terminal",
            Action::Restart => "restart",
        };
        name.to_owned()
    }

    /// The action of an [`Action::id`]: the palette's actions, the palette itself, its
    /// snippets and `go_to_tab_N` for any tab number from 1.
    pub fn from_id(id: &str) -> Option<Action> {
        if let Some(number) = id.strip_prefix("go_to_tab_") {
            // `u8::from_str` accepts a leading `+`.
            if !number.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            return number.parse().ok().filter(|&n| n > 0).map(Action::GoToTab);
        }
        Action::ALL
            .into_iter()
            .chain([Action::CommandPalette, Action::Snippets])
            .find(|action| action.id() == id)
    }

    /// Label of the action in the user's language.
    pub fn label(self) -> Msg {
        match self {
            Action::Copy => Msg::Action(ActionMsg::Copy),
            Action::Paste => Msg::Action(ActionMsg::Paste),
            Action::ScrollPageUp => Msg::Action(ActionMsg::ScrollPageUp),
            Action::ScrollPageDown => Msg::Action(ActionMsg::ScrollPageDown),
            Action::ScrollLineUp => Msg::Action(ActionMsg::ScrollLineUp),
            Action::ScrollLineDown => Msg::Action(ActionMsg::ScrollLineDown),
            Action::ScrollToTop => Msg::Action(ActionMsg::ScrollToTop),
            Action::ScrollToBottom => Msg::Action(ActionMsg::ScrollToBottom),
            Action::FontSizeIncrease => Msg::Action(ActionMsg::FontSizeIncrease),
            Action::FontSizeDecrease => Msg::Action(ActionMsg::FontSizeDecrease),
            Action::FontSizeReset => Msg::Action(ActionMsg::FontSizeReset),
            Action::FontSizeResetAll => Msg::Action(ActionMsg::FontSizeResetAll),
            Action::PreviousBlock => Msg::Action(ActionMsg::PreviousBlock),
            Action::NextBlock => Msg::Action(ActionMsg::NextBlock),
            Action::SelectAllBlocks => Msg::Action(ActionMsg::SelectAllBlocks),
            Action::ClearBlockSelection => Msg::Action(ActionMsg::ClearBlockSelection),
            Action::CopyCommand => Msg::Action(ActionMsg::CopyCommand),
            Action::CopyOutput => Msg::Action(ActionMsg::CopyOutput),
            Action::ExportBlock => Msg::Action(ActionMsg::ExportBlock),
            Action::CompareBlocks => Msg::Action(ActionMsg::CompareBlocks),
            Action::ComparePrevious => Msg::Action(ActionMsg::ComparePreviousRun),
            Action::MarkForCompare => Msg::Action(ActionMsg::MarkForCompare),
            Action::CompareWithMarked => Msg::Action(ActionMsg::CompareWithMarked),
            Action::ToggleFold => Msg::Action(ActionMsg::ToggleFold),
            Action::ToggleFoldAll => Msg::Action(ActionMsg::ToggleFoldAll),
            Action::RerunBlock => Msg::Action(ActionMsg::RerunBlock),
            Action::SshReconnect => Msg::Action(ActionMsg::SshReconnect),
            Action::WatchBlock => Msg::Action(ActionMsg::WatchBlock),
            Action::StopWatch => Msg::Action(ActionMsg::StopWatch),
            Action::ToggleBookmark => Msg::Action(ActionMsg::ToggleBookmark),
            Action::ToggleStructuredView => Msg::Action(ActionMsg::ToggleStructuredView),
            Action::ToggleFilter => Msg::Action(ActionMsg::ToggleFilter),
            Action::NameBookmark => Msg::Action(ActionMsg::NameBookmark),
            Action::PreviousBookmark => Msg::Action(ActionMsg::PreviousBookmark),
            Action::NextBookmark => Msg::Action(ActionMsg::NextBookmark),
            Action::ListBookmarks => Msg::Action(ActionMsg::ListBookmarks),
            Action::OpenSearch => Msg::Action(ActionMsg::OpenSearch),
            Action::OpenHistory => Msg::Action(ActionMsg::OpenHistory),
            Action::Hints => Msg::Action(ActionMsg::Hints),
            Action::CopyMode => Msg::Action(ActionMsg::CopyMode),
            Action::CopyMove(motion) => Msg::Action(ActionMsg::CopyMove(motion)),
            Action::CopySelect(kind) => Msg::Action(ActionMsg::CopySelect(kind)),
            Action::CopyExtend(arrow) => Msg::Action(ActionMsg::CopyExtend(arrow)),
            Action::CreateTrigger => Msg::Action(ActionMsg::CreateTrigger),
            Action::SplitRight => Msg::Action(ActionMsg::SplitRight),
            Action::SplitDown => Msg::Action(ActionMsg::SplitDown),
            Action::ClosePane => Msg::Action(ActionMsg::ClosePane),
            Action::FocusPane(d) => Msg::Action(ActionMsg::FocusPane(d)),
            Action::ResizePane(d) => Msg::Action(ActionMsg::ResizePane(d)),
            Action::NextPane => Msg::Action(ActionMsg::NextPane),
            Action::PreviousPane => Msg::Action(ActionMsg::PreviousPane),
            Action::ToggleZoom => Msg::Action(ActionMsg::ToggleZoom),
            Action::ToggleBroadcastAll => Msg::Action(ActionMsg::ToggleBroadcastAll),
            Action::TogglePanePrivate => Msg::Action(ActionMsg::TogglePanePrivate),
            Action::ToggleTabPrivate => Msg::Action(ActionMsg::ToggleTabPrivate),
            Action::EqualisePanes => Msg::Action(ActionMsg::EqualisePanes),
            Action::DetachPane => Msg::Action(ActionMsg::DetachPane),
            Action::RenameTab => Msg::Action(ActionMsg::RenameTab),
            Action::TabColor(choice) => Msg::Action(ActionMsg::TabColor(choice)),
            Action::TabIcon(icon) => Msg::Action(ActionMsg::TabIcon(icon)),
            Action::NewTabGroup => Msg::Action(ActionMsg::NewTabGroup),
            Action::RemoveTabFromGroup => Msg::Action(ActionMsg::RemoveTabFromGroup),
            Action::RenameTabGroup => Msg::Action(ActionMsg::RenameTabGroup),
            Action::CollapseTabGroup => Msg::Action(ActionMsg::CollapseTabGroup),
            Action::UngroupTabs => Msg::Action(ActionMsg::UngroupTabs),
            Action::TabGroupColor(color) => Msg::Action(ActionMsg::TabGroupColor(color)),
            Action::NewTab => Msg::Action(ActionMsg::NewTab),
            Action::CloseTab => Msg::Action(ActionMsg::CloseTab),
            Action::NextTab => Msg::Action(ActionMsg::NextTab),
            Action::PreviousTab => Msg::Action(ActionMsg::PreviousTab),
            Action::MoveTabLeft => Msg::Action(ActionMsg::MoveTabLeft),
            Action::MoveTabRight => Msg::Action(ActionMsg::MoveTabRight),
            Action::MoveTabToNewWindow => Msg::Action(ActionMsg::MoveTabToNewWindow),
            Action::MoveTabToWindow => Msg::Action(ActionMsg::MoveTabToWindow),
            Action::GoToTab(number) => Msg::Action(ActionMsg::GoToTab {
                tab: usize::from(number),
            }),
            Action::CommandPalette => Msg::Action(ActionMsg::CommandPalette),
            Action::Snippets => Msg::Action(ActionMsg::InsertSnippet),
            Action::OpenSettings => Msg::Action(ActionMsg::OpenSettings),
            Action::ToggleHelp => Msg::Action(ActionMsg::ToggleHelp),
            Action::ToggleAssistant => Msg::Action(ActionMsg::ToggleAssistant),
            Action::AssistantExplain => Msg::Assistant(AssistantMsg::Explain),
            Action::AssistantFix => Msg::Assistant(AssistantMsg::Fix),
            Action::AssistantSuggest => Msg::Assistant(AssistantMsg::Suggest),
            Action::ShowShortcuts => Msg::Action(ActionMsg::ShowShortcuts),
            Action::ShowWelcome => Msg::Action(ActionMsg::ShowWelcome),
            Action::ShowOnboarding => Msg::Action(ActionMsg::ShowOnboarding),
            Action::Changelog => Msg::Terminal(TerminalMsg::WhatsNewTitle),
            Action::NewWindow => Msg::Action(ActionMsg::NewWindow),
            Action::ToggleFullscreen => Msg::Action(ActionMsg::ToggleFullscreen),
            Action::TogglePresentationMode => Msg::Action(ActionMsg::TogglePresentationMode),
            Action::ReopenClosed => Msg::Action(ActionMsg::ReopenClosed),
            Action::Quit => Msg::Action(ActionMsg::Quit),
            Action::QuitQuickTerminal => Msg::Action(ActionMsg::QuitQuickTerminal),
            Action::Restart => Msg::Action(ActionMsg::RestartGraphene),
        }
    }
}

/// A group of actions in the shortcuts list of the settings, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionGroup {
    /// Opening, closing, renaming and switching tabs.
    Tabs,
    /// Splitting, focusing, resizing and moving panes.
    Panes,
    /// Copying and pasting.
    Clipboard,
    /// Moving between and folding command blocks.
    Blocks,
    /// Scrolling and the search bar.
    Scroll,
    /// Font size.
    Font,
    /// The command palette, the settings, the help and quitting.
    Application,
}

impl ActionGroup {
    /// Every group, in display order.
    pub const ALL: [ActionGroup; 7] = [
        Self::Tabs,
        Self::Panes,
        Self::Clipboard,
        Self::Blocks,
        Self::Scroll,
        Self::Font,
        Self::Application,
    ];
}

impl Action {
    /// Whether the action only exists while the assistant is on.
    pub fn is_assistant(self) -> bool {
        matches!(
            self,
            Action::ToggleAssistant
                | Action::AssistantExplain
                | Action::AssistantFix
                | Action::AssistantSuggest
        )
    }
}

impl Action {
    /// Whether the action only does something as a key of the copy mode.
    pub fn is_copy_mode_key(self) -> bool {
        matches!(
            self,
            Action::CopyMove(_) | Action::CopySelect(_) | Action::CopyExtend(_)
        )
    }

    /// The group the action is listed under. No default arm: a new action does not
    /// compile until it has a group.
    pub fn group(self) -> ActionGroup {
        match self {
            Action::NewTab
            | Action::CloseTab
            | Action::RenameTab
            | Action::TabColor(_)
            | Action::TabIcon(_)
            | Action::NewTabGroup
            | Action::RemoveTabFromGroup
            | Action::RenameTabGroup
            | Action::CollapseTabGroup
            | Action::UngroupTabs
            | Action::TabGroupColor(_)
            | Action::NextTab
            | Action::PreviousTab
            | Action::MoveTabLeft
            | Action::MoveTabRight
            | Action::MoveTabToNewWindow
            | Action::MoveTabToWindow
            | Action::GoToTab(_) => ActionGroup::Tabs,
            Action::SplitRight
            | Action::SplitDown
            | Action::ClosePane
            | Action::NextPane
            | Action::PreviousPane
            | Action::FocusPane(_)
            | Action::ResizePane(_)
            | Action::ToggleZoom
            | Action::ToggleBroadcastAll
            | Action::TogglePanePrivate
            | Action::ToggleTabPrivate
            | Action::EqualisePanes
            | Action::DetachPane => ActionGroup::Panes,
            Action::Copy
            | Action::Paste
            | Action::Hints
            | Action::CopyMode
            | Action::CopyMove(_)
            | Action::CopySelect(_)
            | Action::CopyExtend(_)
            | Action::CreateTrigger
            | Action::CopyCommand
            | Action::CopyOutput => ActionGroup::Clipboard,
            Action::PreviousBlock
            | Action::ExportBlock
            | Action::CompareBlocks
            | Action::ComparePrevious
            | Action::MarkForCompare
            | Action::CompareWithMarked
            | Action::NextBlock
            | Action::SelectAllBlocks
            | Action::ClearBlockSelection
            | Action::ToggleFold
            | Action::ToggleFoldAll
            | Action::RerunBlock
            | Action::SshReconnect
            | Action::WatchBlock
            | Action::StopWatch
            | Action::ToggleBookmark
            | Action::ToggleStructuredView
            | Action::ToggleFilter
            | Action::NameBookmark
            | Action::PreviousBookmark
            | Action::NextBookmark
            | Action::ListBookmarks
            | Action::OpenHistory => ActionGroup::Blocks,
            Action::OpenSearch
            | Action::ScrollPageUp
            | Action::ScrollPageDown
            | Action::ScrollLineUp
            | Action::ScrollLineDown
            | Action::ScrollToTop
            | Action::ScrollToBottom => ActionGroup::Scroll,
            Action::FontSizeIncrease
            | Action::FontSizeDecrease
            | Action::FontSizeReset
            | Action::FontSizeResetAll => ActionGroup::Font,
            Action::CommandPalette
            | Action::Snippets
            | Action::OpenSettings
            | Action::ToggleHelp
            | Action::ToggleAssistant
            | Action::AssistantExplain
            | Action::AssistantFix
            | Action::AssistantSuggest
            | Action::ShowShortcuts
            | Action::ShowWelcome
            | Action::ShowOnboarding
            | Action::Changelog
            | Action::NewWindow
            | Action::ToggleFullscreen
            | Action::TogglePresentationMode
            | Action::ReopenClosed
            | Action::Quit
            | Action::QuitQuickTerminal
            | Action::Restart => ActionGroup::Application,
        }
    }
}

/// What a pane does with a key press, given its own state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// An editor command at the prompt.
    Editor(EditorCommand),
    /// A Graphene shortcut: run once by the active pane, never sent to the others.
    Shortcut,
    /// Typed input: `replacing` is what the key types over an input selection (tried
    /// first, at the prompt), `bytes` what is written to the shell otherwise.
    Input {
        replacing: Option<Vec<u8>>,
        bytes: Option<Vec<u8>>,
    },
}

/// How a pane with the rich flag `rich`, the terminal mode `mode` and the
/// modifyOtherKeys level `modify_other_keys` handles a key. `is_shortcut` tells whether
/// the key is bound to an action, `platform` which editor keys apply. The order is the editor commands, then the
/// shortcuts, then the input, encoded by [`keyboard_protocol::encode`].
pub fn resolve_key(
    input: &KeyInput,
    rich: bool,
    mode: TermMode,
    modify_other_keys: u8,
    is_shortcut: bool,
    platform: Platform,
) -> Delivery {
    if let Some(command) = input_editor::prompt_command(&input.key, input.mods, rich, platform) {
        return Delivery::Editor(command);
    }
    if is_shortcut {
        return Delivery::Shortcut;
    }
    let replacing = if rich {
        input_editor::replacing_text(&input.key, input.text.as_deref(), input.mods)
    } else {
        None
    };
    Delivery::Input {
        replacing,
        bytes: keyboard_protocol::encode(input, mode, modify_other_keys),
    }
}

impl Delivery {
    /// The bytes written to the program, given whether the key `replaced` an input
    /// selection instead: only typed input that is not replaced reaches it, and only
    /// such a press owes the program its release.
    pub fn written(&self, replaced: bool) -> Option<&[u8]> {
        match self {
            Delivery::Input {
                bytes: Some(bytes), ..
            } if !replaced => Some(bytes),
            _ => None,
        }
    }
}

/// A paste, ready to be written to the program.
#[derive(Debug, PartialEq, Eq)]
pub struct PasteBytes {
    pub bytes: Vec<u8>,
    /// Whether control characters were taken out of the text.
    pub removed: bool,
}

/// Filters pasted text and wraps it according to the terminal mode.
///
/// Line breaks (`CR`, `CRLF`) become `\n`, then every control character (C0, `DEL`, C1)
/// but tab and newline is removed, bracketed paste or not: the shell would take them as
/// key presses.
pub fn paste_bytes(text: &str, mode: TermMode) -> PasteBytes {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut removed = false;
    let sanitized: String = text
        .chars()
        .filter(|&c| {
            let keep = !c.is_control() || c == '\t' || c == '\n';
            removed |= !keep;
            keep
        })
        .collect();
    let bytes = if mode.contains(TermMode::BRACKETED_PASTE) {
        format!("\x1b[200~{sanitized}\x1b[201~").into_bytes()
    } else {
        sanitized.replace('\n', "\r").into_bytes()
    };
    PasteBytes { bytes, removed }
}

#[cfg(test)]
mod tests;
