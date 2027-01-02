//! The names of the actions, and the entries of the menus and of the command palette.

use crate::renderer::chrome::tab_icon::TabIcon;
use crate::terminal::copy_mode::{CopyArrow, CopyMotion, CopySelect};
use crate::theme::tab_color::{NamedTabColor, TabColorChoice};
use fluent_bundle::FluentArgs;

use super::{Direction, action_group_key};
use crate::input::keybindings::Launch;
use crate::input::{Action, ActionGroup};

messages! {
    /// A text naming an action, or an entry of a menu or of the command palette.
    pub enum ActionMsg {
        ToggleAssistant => "toggle-assistant",
        // Terminal actions.
        Copy => "copy",
        Paste => "paste",
        ScrollPageUp => "scroll-page-up",
        ScrollPageDown => "scroll-page-down",
        ScrollLineUp => "scroll-line-up",
        ScrollLineDown => "scroll-line-down",
        MoveTabLeft => "move-tab-left",
        MoveTabRight => "move-tab-right",
        ScrollToTop => "scroll-to-top",
        ScrollToBottom => "scroll-to-bottom",
        FontSizeIncrease => "font-size-increase",
        FontSizeDecrease => "font-size-decrease",
        FontSizeReset => "font-size-reset",
        FontSizeResetAll => "font-size-reset-all",
        // Command blocks actions.
        PreviousBlock => "previous-block",
        NextBlock => "next-block",
        SelectAllBlocks => "select-all-blocks",
        ClearBlockSelection => "clear-block-selection",
        SelectBlock => "select-block",
        DeselectBlock => "deselect-block",
        SelectUpToHere => "select-up-to-here",
        CopyCommand => "copy-command",
        CopyOutput => "copy-output",
        CopyBlock => "copy-block",
        ToggleFold => "toggle-fold",
        ToggleFoldAll => "toggle-fold-all",
        /// The action opening the search bar of a pane.
        OpenSearch => "open-search",
        Hints => "hints",
        CopyMode => "copy-mode",
        CopyMove(motion: CopyMotion) => copy_move_id,
        CopySelect(kind: CopySelect) => copy_select_id,
        CopyExtend(arrow: CopyArrow) => copy_extend_id,
        HintOpen => "hint-open",
        HintCheck => "hint-check",
        HintInsert => "hint-insert",
        // Tabs and panes actions.
        NewTab => "new-tab",
        NewWindow => "new-window",
        ToggleFullscreen => "toggle-fullscreen",
        TogglePresentationMode => "toggle-presentation-mode",
        ReopenClosed => "reopen-closed",
        MoveTabToNewWindow => "move-tab-to-new-window",
        MoveTabToWindow => "move-tab-to-window",
        /// The submenu of the tab menu moving the tab.
        MoveTab => "move-tab",
        /// The submenu of the tab menu putting a tab out of any group in one.
        AddToTabGroup => "add-to-tab-group",
        /// The submenu of the tab menu moving a tab of a group to another one.
        MoveToTabGroup => "move-to-tab-group",
        /// The entry of that submenu moving the tab to a window of its own.
        MoveToNewWindow => "move-to-new-window",
        /// Another window the tab can move to: the title of its active tab, empty when
        /// unknown, and how many tabs it holds.
        MoveToOtherWindow { title: String, tabs: usize } => "move-to-other-window",
        /// Hint in the empty search field of the list of windows.
        MoveTabPlaceholder => "move-tab-placeholder",
        /// A window without a title, in the list of the windows.
        UntitledWindow => "untitled-window",
        CloseTab => "close-tab",
        ClosePane => "close-pane",
        NextTab => "next-tab",
        PreviousTab => "previous-tab",
        /// 1-based tab number.
        GoToTab { tab: usize } => "go-to-tab",
        SplitRight => "split-right",
        SplitDown => "split-down",
        FocusPane(direction: Direction) => focus_pane_id,
        ResizePane(direction: Direction) => resize_pane_id,
        NextPane => "next-pane",
        PreviousPane => "previous-pane",
        ToggleZoom => "toggle-zoom",
        ToggleBroadcastAll => "toggle-broadcast-all",
        TogglePanePrivate => "toggle-pane-private",
        OpenHistory => "open-history",
        ToggleTabPrivate => "toggle-tab-private",
        ZoomPane => "zoom-pane",
        UnzoomPane => "unzoom-pane",
        SplitVertical => "split-vertical",
        SplitHorizontal => "split-horizontal",
        Themes => "themes",
        /// Last row of a theme menu, opening the themes that do not fit in it.
        MoreThemes => "more-themes",
        FoldBlock => "fold-block",
        UnfoldBlock => "unfold-block",
        RerunBlock => "rerun-block",
        /// Name of the action and of the button reconnecting a dropped SSH connection.
        SshReconnect => "ssh-reconnect",
        WatchBlock => "watch-block",
        StopWatch => "stop-watch",
        /// The submenu of the pane menu acting on the clicked block.
        BlockSubmenu => "block-submenu",
        /// The submenu of the pane menu copying from a structured view.
        DataSubmenu => "data-submenu",
        ToggleBookmark => "toggle-bookmark",
        /// Name of the action switching the structured view.
        ToggleStructuredView => "toggle-structured-view",
        /// Menu entry opening the structured view, with the format name.
        ShowAsFormat { format: String } => "show-as-format",
        ShowAsText => "show-as-text",
        /// Name of the action opening or closing the filter of an output.
        ToggleFilter => "toggle-filter",
        /// Menu entry opening the filter of an output.
        FilterOutput => "filter-output",
        /// Entries of the menu of an open filter.
        CopyResult => "copy-result",
        CopyAsCommand => "copy-as-command",
        /// Entries of the menu of a structured view.
        CopyValue => "copy-value",
        CopyRow => "copy-row",
        CopySubtree => "copy-subtree",
        CopyPath => "copy-path",
        CopyAll => "copy-all",
        CopyAllShown => "copy-all-shown",
        CopyAllData => "copy-all-data",
        ExportData => "export-data",
        ExportShown => "export-data-shown",
        ExportAllData => "export-data-all",
        NameBookmark => "name-bookmark",
        PreviousBookmark => "previous-bookmark",
        NextBookmark => "next-bookmark",
        ListBookmarks => "list-bookmarks",
        CreateTrigger => "create-trigger",
        BookmarkBlock => "bookmark-block",
        RemoveBookmark => "remove-bookmark",
        CommandPalette => "command-palette",
        /// The action inserting a snippet.
        InsertSnippet => "insert-snippet",
        /// Hint of the search field of the palette showing only the snippets.
        SnippetsPlaceholder => "snippets-placeholder",
        /// Hint of the search field of the list of bookmarks.
        BookmarksPlaceholder => "bookmarks-placeholder",
        /// Hint of the search field of the list asking what to open at launch.
        StartupPlaceholder => "startup-placeholder",
        /// Entry of that list reopening the last session.
        RestoreLastSession => "restore-last-session",
        /// Entry of that list keeping the window with one pane.
        EmptyWindow => "empty-window",
        /// Right of a layout in that list.
        LayoutTag => "layout-tag",
        /// Reminder of the keys of the popup filling a snippet in place.
        SnippetPopupKeys => "snippet-popup-keys",
        /// Right of a snippet of the palette: it comes from the global folder.
        SnippetGlobal => "snippet-global",
        EqualisePanes => "equalise-panes",
        DetachPane => "detach-pane",
        /// The rename action, the tab menu entry and the heading of the rename box.
        RenameTab => "rename-tab",
        /// The palette entry coloring the active tab.
        TabColor(choice: TabColorChoice) => tab_color_id,
        /// The submenu of the tab menu coloring the tab.
        TabColorMenu => "tab-color-menu",
        /// An entry of that submenu.
        TabColorName(choice: TabColorChoice) => tab_color_name_id,
        /// Heading, help line and refusal of the box asking for a `#rrggbb` color.
        TabColorHeading => "tab-color-heading",
        TabColorHint => "tab-color-hint",
        TabColorInvalid => "tab-color-invalid",
        /// The palette entry and submenu entry making a new group, and the heading of
        /// its box.
        NewTabGroup => "new-tab-group",
        RemoveTabFromGroup => "remove-tab-from-group",
        /// The entry renaming a group and the heading of its box.
        RenameTabGroup => "rename-tab-group",
        CollapseTabGroup => "collapse-tab-group",
        ExpandTabGroup => "expand-tab-group",
        UngroupTabs => "ungroup-tabs",
        /// The palette entry coloring the group of the active tab, `None` a free color.
        TabGroupColor(color: Option<NamedTabColor>) => tab_group_color_id,
        /// The submenu of the tab menu choosing the group of the tab.
        TabGroupMenu => "tab-group-menu",
        /// Heading and help line of the box asking for a `#rrggbb` color of a group.
        TabGroupColorHeading => "tab-group-color-heading",
        TabGroupColorHint => "tab-group-color-hint",
        /// The palette entry giving the active tab an icon, `None` the automatic one.
        TabIcon(icon: Option<TabIcon>) => tab_icon_id,
        /// The submenu of the tab menu choosing the icon of the tab.
        TabIconMenu => "tab-icon-menu",
        /// An entry of that submenu.
        TabIconName(icon: Option<TabIcon>) => tab_icon_name_id,
        /// Heading of the box naming the layout the window is saved as.
        SaveAsLayout => "save-as-layout",
        /// Name of what opens a layout or a pane of a profile.
        Launch(launch: Launch) => launch_id,
        /// The default profile in the menu of the new tab button.
        DefaultProfileEntry { name: String } => "default-profile-entry",
        /// The settings action.
        OpenSettings => "open-settings",
        Quit => "quit",
        QuitQuickTerminal => "quit-quick-terminal",
        /// The restart action of the palette.
        RestartGraphene => "restart-graphene",
        /// The help action, opening or closing the help panel.
        ToggleHelp => "toggle-help",
        /// The action showing the cheat sheet of the shortcuts, and its title.
        ShowShortcuts => "show-shortcuts",
        /// The action opening the help panel on the welcome page.
        ShowWelcome => "show-welcome",
        ShowOnboarding => "show-onboarding",
        /// What an action does, under its name in the command palette.
        ActionDescription(action: Action) => action_description_id,
        /// Foot of the command palette, after the `F1` key: it opens the help.
        PaletteHelp => "palette-help",
        ModeResize => "mode-resize",
        ModePanes => "mode-panes",
        ModeTabs => "mode-tabs",
        ModeScroll => "mode-scroll",
        ModeCopy => "mode-copy",
        /// What a key switching to the mode of that title runs.
        SwitchToMode { name: String } => "switch-to-mode",
        /// The palette entry entering the mode of that title.
        EnterMode { name: String } => "enter-mode",
        ExitMode => "exit-mode",
        /// The action opening the export window, and its menu entry.
        ExportBlock => "export-block",
        /// The action comparing the outputs of two selected blocks.
        CompareBlocks => "compare-blocks",
        /// The actions comparing a block with its previous run or with the marked one.
        ComparePreviousRun => "compare-previous-run",
        MarkForCompare => "mark-for-compare",
        CompareWithMarked => "compare-with-marked",
        /// Menu and palette entry exporting several selected blocks.
        ExportBlocks { count: usize } => "export-blocks",
        /// Name of a group of actions in the shortcuts list.
        ActionGroup(group: ActionGroup) => action_group_id,
        /// Hint shown in the command palette's empty search field.
        PalettePlaceholder => "palette-placeholder",
        /// Titles of the groups of the command palette that are not groups of actions.
        PaletteRecent => "palette-recent",
        PaletteSnippets => "palette-snippets",
        PaletteLaunch => "palette-launch",
        PaletteModes => "palette-modes",
        PaletteBookmarks => "palette-bookmarks",
        PaletteHosts => "palette-hosts",
        /// Foot of the command palette, after the keys opening the selected SSH host.
        PaletteHostTab => "palette-host-tab",
        PaletteHostRight => "palette-host-right",
        PaletteHostDown => "palette-host-down",
        /// Command palette entry connecting to an SSH destination.
        ConnectHost { host: String } => "connect-host",
        // Secret command palette entries.
        SecretAnswer => "secret-answer",
        SecretAuthor => "secret-author",
        SecretGraphene => "secret-graphene",
        // Command palette entries for open tabs and panes (1-based numbers).
        TabEntry { tab: usize, title: String } => "tab-entry",
        PaneEntry { tab: usize, pane: usize, title: String } => "pane-entry",
        // Icon of the windows kept in the background.
        /// Entry of the menu of the icon, and action of its notification: opens Graphene,
        /// which takes the detached windows back.
        Reopen => "reopen",
    }
}

fn tab_color_id<'a>(choice: &TabColorChoice, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("color", choice.name());
    "tab-color"
}

fn tab_color_name_id<'a>(choice: &TabColorChoice, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("color", choice.name());
    "tab-color-name"
}

fn tab_group_color_id<'a>(
    color: &Option<NamedTabColor>,
    args: &mut FluentArgs<'a>,
) -> &'static str {
    args.set("color", color.map_or("custom", NamedTabColor::name));
    "tab-group-color"
}

fn tab_icon_id<'a>(icon: &Option<TabIcon>, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("icon", icon.map_or("automatic", TabIcon::name));
    "tab-icon"
}

fn tab_icon_name_id<'a>(icon: &Option<TabIcon>, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("icon", icon.map_or("automatic", TabIcon::name));
    "tab-icon-name"
}

fn focus_pane_id<'a>(direction: &Direction, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("direction", direction_key(*direction));
    "focus-pane"
}

fn resize_pane_id<'a>(direction: &Direction, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("direction", direction_key(*direction));
    "resize-pane"
}

fn launch_id<'a>(launch: &'a Launch, args: &mut FluentArgs<'a>) -> &'static str {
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

fn action_group_id<'a>(group: &ActionGroup, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("group", action_group_key(*group));
    "action-group"
}

fn action_description_id<'a>(action: &Action, args: &mut FluentArgs<'a>) -> &'static str {
    args.set("action", action.id().replace('_', "-"));
    "action-description"
}

fn copy_select_id<'a>(kind: &CopySelect, _: &mut FluentArgs<'a>) -> &'static str {
    match kind {
        CopySelect::Chars => "copy-select",
        CopySelect::Lines => "copy-select-lines",
        CopySelect::Block => "copy-select-block",
    }
}

fn copy_extend_id<'a>(arrow: &CopyArrow, _: &mut FluentArgs<'a>) -> &'static str {
    match arrow {
        CopyArrow::Left => "copy-extend-left",
        CopyArrow::Right => "copy-extend-right",
        CopyArrow::Up => "copy-extend-up",
        CopyArrow::Down => "copy-extend-down",
    }
}

fn copy_move_id<'a>(motion: &CopyMotion, _: &mut FluentArgs<'a>) -> &'static str {
    match motion {
        CopyMotion::Left => "copy-left",
        CopyMotion::Right => "copy-right",
        CopyMotion::Up => "copy-up",
        CopyMotion::Down => "copy-down",
        CopyMotion::WordNext => "copy-word-next",
        CopyMotion::WordPrevious => "copy-word-previous",
        CopyMotion::WordEnd => "copy-word-end",
        CopyMotion::LineStart => "copy-line-start",
        CopyMotion::LineEnd => "copy-line-end",
        CopyMotion::FirstNonBlank => "copy-first-non-blank",
        CopyMotion::PageUp => "copy-page-up",
        CopyMotion::PageDown => "copy-page-down",
        CopyMotion::BlockStart => "copy-block-start",
        CopyMotion::BlockEnd => "copy-block-end",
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

#[cfg(test)]
pub(super) mod tests;
