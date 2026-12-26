//! Translation of keyboard input into PTY bytes and application actions.

pub mod ime;
pub mod input_editor;
pub mod keybindings;
pub mod keyboard_protocol;
pub mod line_edit;
pub mod mouse;

use alacritty_terminal::term::TermMode;

use crate::i18n::{Direction, Msg};
use crate::input::input_editor::EditorCommand;
use crate::input::keyboard_protocol::KeyInput;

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
    CopyCommand,
    CopyOutput,
    ExportBlock,
    ToggleFold,
    ToggleFoldAll,
    ToggleBookmark,
    ToggleStructuredView,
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
    /// Gives every pane of the tab an equal share; no default key.
    EqualisePanes,
    /// Moves the active pane into a new tab; no default key.
    DetachPane,
    /// Opens a box renaming the active tab; no default key.
    RenameTab,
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
    /// Shows the settings tab.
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
    /// Opens the help panel on the version log, the whole history; no default key.
    Changelog,
    /// Closes the window; the quick terminal hides and starts over.
    Quit,
    /// Ends the quick terminal process; no default key, nothing in an ordinary window.
    QuitQuickTerminal,
    /// Restarts Graphene on the installed binary, keeping the programs of a window that
    /// runs on the multiplexing server; no default key.
    Restart,
}

impl Action {
    /// Every action the command palette lists, in its default order. The tabs are
    /// listed by the palette itself, so `GoToTab` is left out, and so is the palette.
    pub const ALL: [Action; 64] = [
        Action::NewTab,
        Action::CloseTab,
        Action::RenameTab,
        Action::ClosePane,
        Action::SplitRight,
        Action::SplitDown,
        Action::NextTab,
        Action::PreviousTab,
        Action::MoveTabLeft,
        Action::MoveTabRight,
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
        Action::EqualisePanes,
        Action::DetachPane,
        Action::Copy,
        Action::Paste,
        Action::CreateTrigger,
        Action::CopyCommand,
        Action::CopyOutput,
        Action::ExportBlock,
        Action::PreviousBlock,
        Action::NextBlock,
        Action::ToggleFold,
        Action::ToggleFoldAll,
        Action::ToggleBookmark,
        Action::ToggleStructuredView,
        Action::NameBookmark,
        Action::PreviousBookmark,
        Action::NextBookmark,
        Action::ListBookmarks,
        Action::OpenSearch,
        Action::Hints,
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
        Action::Changelog,
        Action::Restart,
        Action::Quit,
        Action::QuitQuickTerminal,
    ];

    /// Stable name of the action: the snake_case of its variant, the direction or tab
    /// number appended (`focus_pane_left`, `go_to_tab_3`). Stored in the palette's
    /// recent file, and the name the keybindings use.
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
            Action::CopyCommand => "copy_command",
            Action::CopyOutput => "copy_output",
            Action::ExportBlock => "export_block",
            Action::ToggleFold => "toggle_fold",
            Action::ToggleFoldAll => "toggle_fold_all",
            Action::ToggleBookmark => "toggle_bookmark",
            Action::ToggleStructuredView => "toggle_structured_view",
            Action::NameBookmark => "name_bookmark",
            Action::PreviousBookmark => "previous_bookmark",
            Action::NextBookmark => "next_bookmark",
            Action::ListBookmarks => "list_bookmarks",
            Action::OpenSearch => "open_search",
            Action::Hints => "hints",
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
            Action::EqualisePanes => "equalise_panes",
            Action::DetachPane => "detach_pane",
            Action::RenameTab => "rename_tab",
            Action::NewTab => "new_tab",
            Action::CloseTab => "close_tab",
            Action::NextTab => "next_tab",
            Action::PreviousTab => "previous_tab",
            Action::MoveTabLeft => "move_tab_left",
            Action::MoveTabRight => "move_tab_right",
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
            Action::Changelog => "changelog",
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
            Action::Copy => Msg::Copy,
            Action::Paste => Msg::Paste,
            Action::ScrollPageUp => Msg::ScrollPageUp,
            Action::ScrollPageDown => Msg::ScrollPageDown,
            Action::ScrollLineUp => Msg::ScrollLineUp,
            Action::ScrollLineDown => Msg::ScrollLineDown,
            Action::ScrollToTop => Msg::ScrollToTop,
            Action::ScrollToBottom => Msg::ScrollToBottom,
            Action::FontSizeIncrease => Msg::FontSizeIncrease,
            Action::FontSizeDecrease => Msg::FontSizeDecrease,
            Action::FontSizeReset => Msg::FontSizeReset,
            Action::FontSizeResetAll => Msg::FontSizeResetAll,
            Action::PreviousBlock => Msg::PreviousBlock,
            Action::NextBlock => Msg::NextBlock,
            Action::CopyCommand => Msg::CopyCommand,
            Action::CopyOutput => Msg::CopyOutput,
            Action::ExportBlock => Msg::ExportBlock,
            Action::ToggleFold => Msg::ToggleFold,
            Action::ToggleFoldAll => Msg::ToggleFoldAll,
            Action::ToggleBookmark => Msg::ToggleBookmark,
            Action::ToggleStructuredView => Msg::ToggleStructuredView,
            Action::NameBookmark => Msg::NameBookmark,
            Action::PreviousBookmark => Msg::PreviousBookmark,
            Action::NextBookmark => Msg::NextBookmark,
            Action::ListBookmarks => Msg::ListBookmarks,
            Action::OpenSearch => Msg::OpenSearch,
            Action::Hints => Msg::Hints,
            Action::CreateTrigger => Msg::CreateTrigger,
            Action::SplitRight => Msg::SplitRight,
            Action::SplitDown => Msg::SplitDown,
            Action::ClosePane => Msg::ClosePane,
            Action::FocusPane(d) => Msg::FocusPane(d),
            Action::ResizePane(d) => Msg::ResizePane(d),
            Action::NextPane => Msg::NextPane,
            Action::PreviousPane => Msg::PreviousPane,
            Action::ToggleZoom => Msg::ToggleZoom,
            Action::ToggleBroadcastAll => Msg::ToggleBroadcastAll,
            Action::EqualisePanes => Msg::EqualisePanes,
            Action::DetachPane => Msg::DetachPane,
            Action::RenameTab => Msg::RenameTab,
            Action::NewTab => Msg::NewTab,
            Action::CloseTab => Msg::CloseTab,
            Action::NextTab => Msg::NextTab,
            Action::PreviousTab => Msg::PreviousTab,
            Action::MoveTabLeft => Msg::MoveTabLeft,
            Action::MoveTabRight => Msg::MoveTabRight,
            Action::GoToTab(number) => Msg::GoToTab(usize::from(number)),
            Action::CommandPalette => Msg::CommandPalette,
            Action::Snippets => Msg::InsertSnippet,
            Action::OpenSettings => Msg::OpenSettings,
            Action::ToggleHelp => Msg::ToggleHelp,
            Action::ToggleAssistant => Msg::ToggleAssistant,
            Action::AssistantExplain => Msg::AssistantExplain,
            Action::AssistantFix => Msg::AssistantFix,
            Action::AssistantSuggest => Msg::AssistantSuggest,
            Action::ShowShortcuts => Msg::ShowShortcuts,
            Action::ShowWelcome => Msg::ShowWelcome,
            Action::Changelog => Msg::WhatsNewTitle,
            Action::Quit => Msg::Quit,
            Action::QuitQuickTerminal => Msg::QuitQuickTerminal,
            Action::Restart => Msg::RestartGraphene,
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
    /// The group the action is listed under. No default arm: a new action does not
    /// compile until it has a group.
    pub fn group(self) -> ActionGroup {
        match self {
            Action::NewTab
            | Action::CloseTab
            | Action::RenameTab
            | Action::NextTab
            | Action::PreviousTab
            | Action::MoveTabLeft
            | Action::MoveTabRight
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
            | Action::EqualisePanes
            | Action::DetachPane => ActionGroup::Panes,
            Action::Copy
            | Action::Paste
            | Action::Hints
            | Action::CreateTrigger
            | Action::CopyCommand
            | Action::CopyOutput => ActionGroup::Clipboard,
            Action::PreviousBlock
            | Action::ExportBlock
            | Action::NextBlock
            | Action::ToggleFold
            | Action::ToggleFoldAll
            | Action::ToggleBookmark
            | Action::ToggleStructuredView
            | Action::NameBookmark
            | Action::PreviousBookmark
            | Action::NextBookmark
            | Action::ListBookmarks => ActionGroup::Blocks,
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
            | Action::Changelog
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
/// the key is bound to an action. The order is the editor commands, then the
/// shortcuts, then the input, encoded by [`keyboard_protocol::encode`].
pub fn resolve_key(
    input: &KeyInput,
    rich: bool,
    mode: TermMode,
    modify_other_keys: u8,
    is_shortcut: bool,
) -> Delivery {
    if let Some(command) = input_editor::prompt_command(&input.key, input.mods, rich) {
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

/// Wraps pasted text according to the terminal mode.
pub fn paste_bytes(text: &str, mode: TermMode) -> Vec<u8> {
    if mode.contains(TermMode::BRACKETED_PASTE) {
        // Strip escape characters to prevent breaking out of the bracket.
        let sanitized: String = text.chars().filter(|&c| c != '\x1b').collect();
        format!("\x1b[200~{sanitized}\x1b[201~").into_bytes()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grouped_actions() -> Vec<Action> {
        Action::ALL
            .into_iter()
            .chain([Action::CommandPalette, Action::Snippets])
            .chain((1..=9).map(Action::GoToTab))
            .collect()
    }

    #[test]
    fn every_action_of_the_shortcuts_list_is_in_a_listed_group() {
        for action in grouped_actions() {
            assert!(ActionGroup::ALL.contains(&action.group()), "{action:?}");
        }
        assert_eq!(Action::GoToTab(3).group(), ActionGroup::Tabs);
        assert_eq!(Action::CommandPalette.group(), ActionGroup::Application);
        assert_eq!(Action::Snippets.group(), ActionGroup::Application);
        assert_eq!(Action::OpenSearch.group(), ActionGroup::Scroll);
        assert_eq!(
            Action::ResizePane(Direction::Up).group(),
            ActionGroup::Panes
        );
    }

    #[test]
    fn no_action_group_is_empty() {
        let actions = grouped_actions();
        for group in ActionGroup::ALL {
            assert!(
                actions.iter().any(|action| action.group() == group),
                "{group:?}"
            );
        }
    }
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    fn ch(s: &str) -> Key {
        Key::Character(s.into())
    }

    fn named(k: NamedKey) -> Key {
        Key::Named(k)
    }

    const NONE: ModifiersState = ModifiersState::empty();

    #[test]
    fn broadcast_action_has_its_stable_id() {
        assert_eq!(Action::ToggleBroadcastAll.id(), "toggle_broadcast_all");
        assert_eq!(
            Action::from_id("toggle_broadcast_all"),
            Some(Action::ToggleBroadcastAll)
        );
        assert!(Action::ALL.contains(&Action::ToggleBroadcastAll));
    }

    fn resolve(key: &Key, rich: bool, mode: TermMode, is_shortcut: bool) -> Delivery {
        resolve_key(
            &KeyInput::new(key.clone(), None, NONE),
            rich,
            mode,
            0,
            is_shortcut,
        )
    }

    /// The kitty "disambiguate escape codes" flag, as pushed by `CSI > 1 u`.
    const KITTY: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;

    #[test]
    fn a_shortcut_is_never_typed() {
        let key = named(NamedKey::ScrollLock);
        assert_eq!(
            resolve(&key, false, TermMode::empty(), true),
            Delivery::Shortcut
        );
    }

    #[test]
    fn an_editor_command_wins_over_a_shortcut_at_the_prompt() {
        let key = named(NamedKey::Home);
        let mods = ModifiersState::SHIFT;
        let input = KeyInput::new(key, None, mods);
        // Shift+Home is an editor command at the prompt, a shortcut elsewhere.
        assert!(matches!(
            resolve_key(&input, true, TermMode::empty(), 0, true),
            Delivery::Editor(_)
        ));
        assert_eq!(
            resolve_key(&input, false, TermMode::empty(), 0, true),
            Delivery::Shortcut
        );
    }

    #[test]
    fn the_same_key_gives_different_bytes_in_two_modes() {
        let up = named(NamedKey::ArrowUp);
        assert_eq!(
            resolve(&up, false, TermMode::empty(), false),
            Delivery::Input {
                replacing: None,
                bytes: Some(b"\x1b[A".to_vec())
            }
        );
        assert_eq!(
            resolve(&up, false, TermMode::APP_CURSOR, false),
            Delivery::Input {
                replacing: None,
                bytes: Some(b"\x1bOA".to_vec())
            }
        );
    }

    #[test]
    fn a_shortcut_is_still_captured_in_a_kitty_mode() {
        let key = named(NamedKey::ScrollLock);
        assert_eq!(resolve(&key, false, KITTY, true), Delivery::Shortcut);
        assert_eq!(
            resolve(&key, false, TermMode::REPORT_ALL_KEYS_AS_ESC, true),
            Delivery::Shortcut
        );
    }

    #[test]
    fn an_editor_command_is_still_run_in_a_kitty_mode() {
        let input = KeyInput::new(named(NamedKey::Home), None, ModifiersState::SHIFT);
        assert!(matches!(
            resolve_key(&input, true, KITTY, 0, false),
            Delivery::Editor(_)
        ));
    }

    #[test]
    fn each_pane_encodes_the_key_in_its_own_protocol() {
        // Broadcast resolves the key once per pane, with that pane's state.
        let input = KeyInput::new(ch("a"), Some("a"), ModifiersState::CONTROL);
        let bytes = |mode, modify_other_keys| match resolve_key(
            &input,
            false,
            mode,
            modify_other_keys,
            false,
        ) {
            Delivery::Input { bytes, .. } => bytes,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(bytes(TermMode::empty(), 0), Some(vec![0x01]));
        assert_eq!(bytes(KITTY, 0), Some(b"\x1b[97;5u".to_vec()));
        assert_eq!(bytes(TermMode::empty(), 2), Some(b"\x1b[27;5;97~".to_vec()));
    }

    #[test]
    fn typing_over_a_selection_is_only_offered_at_the_prompt() {
        let input = KeyInput::new(ch("a"), Some("a"), NONE);
        let typed = |rich| match resolve_key(&input, rich, TermMode::empty(), 0, false) {
            Delivery::Input { replacing, bytes } => (replacing, bytes),
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(typed(true), (Some(b"a".to_vec()), Some(b"a".to_vec())));
        assert_eq!(typed(false), (None, Some(b"a".to_vec())));
    }

    #[test]
    fn action_ids_are_unique_snake_case() {
        let mut ids: Vec<String> = Action::ALL
            .into_iter()
            .chain([Action::CommandPalette, Action::Snippets])
            .chain((1..=9).map(Action::GoToTab))
            .map(Action::id)
            .collect();
        assert!(
            ids.iter().all(|id| id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')),
            "{ids:?}"
        );
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
        assert_eq!(Action::FocusPane(Direction::Left).id(), "focus_pane_left");
        assert_eq!(Action::GoToTab(3).id(), "go_to_tab_3");
        assert_eq!(Action::FontSizeReset.id(), "font_size_reset");
        assert_eq!(Action::FontSizeResetAll.id(), "font_size_reset_all");
        assert_eq!(Action::OpenSettings.id(), "open_settings");
        assert_eq!(Action::from_id("open_settings"), Some(Action::OpenSettings));
        assert_eq!(Action::ToggleHelp.id(), "toggle_help");
        assert_eq!(Action::from_id("toggle_help"), Some(Action::ToggleHelp));
        assert!(Action::ALL.contains(&Action::ToggleHelp));
        assert_eq!(Action::CloseTab.id(), "close_tab");
        assert_eq!(Action::Quit.id(), "quit");
        assert_eq!(Action::QuitQuickTerminal.id(), "quit_quick_terminal");
        assert_eq!(Action::Restart.id(), "restart");
        assert_eq!(Action::from_id("restart"), Some(Action::Restart));
        assert_eq!(Action::from_id("close_tab"), Some(Action::CloseTab));
        assert_eq!(Action::from_id("quit"), Some(Action::Quit));
        assert!(Action::ALL.contains(&Action::OpenSettings));
        assert!(Action::ALL.contains(&Action::CloseTab));
        assert!(Action::ALL.contains(&Action::Quit));
    }

    #[test]
    fn from_id_is_the_inverse_of_id() {
        let actions = Action::ALL
            .into_iter()
            .chain([Action::CommandPalette, Action::Snippets])
            .chain((1..=12).map(Action::GoToTab));
        for action in actions {
            assert_eq!(Action::from_id(&action.id()), Some(action), "{action:?}");
        }
        for id in [
            "unknown_action",
            "",
            "Copy",
            "go_to_tab_0",
            "go_to_tab_+1",
            "go_to_tab_",
            "go_to_tab_256",
        ] {
            assert_eq!(Action::from_id(id), None, "{id}");
        }
    }

    #[test]
    fn the_palette_lists_every_action_but_itself_and_the_tab_numbers() {
        assert!(!Action::ALL.contains(&Action::CommandPalette));
        assert!(!Action::ALL.contains(&Action::Snippets));
        assert!(!Action::ALL.iter().any(|a| matches!(a, Action::GoToTab(_))));
        for (index, action) in Action::ALL.iter().enumerate() {
            assert!(!Action::ALL[..index].contains(action), "{action:?} twice");
        }
        // Each label is a distinct text.
        let mut labels: Vec<_> = Action::ALL
            .into_iter()
            .map(|a| crate::i18n::text(crate::i18n::Lang::EnUs, &a.label()))
            .collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), Action::ALL.len());
    }

    #[test]
    fn paste_is_bracketed_when_requested() {
        assert_eq!(
            paste_bytes("a\x1bb", TermMode::BRACKETED_PASTE),
            b"\x1b[200~ab\x1b[201~".to_vec()
        );
        assert_eq!(paste_bytes("a\nb", TermMode::empty()), b"a\rb".to_vec());
    }
}
