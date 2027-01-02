//! Context menu contents, keyboard state and geometry (pure, no GPU access). egui draws
//! it (`renderer::egui_layer::context_menu`), in points.

use crate::i18n::ActionMsg;
use crate::renderer::frame::redact::ScreenMask;
use alacritty_terminal::vte::ansi::Rgb;
use std::borrow::Cow;
use uuid::Uuid;
use winit::keyboard::{Key, NamedKey};

use super::command_palette;
use super::tab_bar::UiMetrics;
use crate::assistant::Action as Asked;
use crate::i18n::{self, AssistantMsg, Lang, Msg, UiText};
use crate::input::Action;
use crate::input::keybindings::{Binding, Keybindings, Launch};
use crate::mux::protocol::{OtherWindow, WindowId};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::renderer::frame;
use crate::terminal::layout::Rect;
use crate::theme::palette::Palette;
use crate::theme::tab_color::{NamedTabColor, TabColor, TabColorChoice};
use crate::timeline::BlockId;
use crate::timeline::block_actions::Part;
use crate::timeline::filter::FilterCopy;
use crate::timeline::rerun::Unavailable;
use crate::timeline::structured::Format;
use crate::timeline::structured::copy::{Extract, Scope, Spot, ViewMenu};
use crate::timeline::structured::export::Target;
use crate::workspace::groups::TabGroup;

const PADDING: f32 = 6.0;
const ROW_PADDING: f32 = 4.0;
const TEXT_PADDING: f32 = 12.0;
const SHORTCUT_GAP: f32 = 16.0;
const ARROW_GAP: f32 = 20.0;
const SEPARATOR_HEIGHT: f32 = 9.0;
/// Side of the color swatch of an entry, and the space after it.
const SWATCH_SIDE: f32 = 10.0;
const SWATCH_GAP: f32 = 8.0;

/// A command selected from the context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Action(Action),
    /// Opens a layout or a pane of a profile, or saves the window as a layout.
    Launch(Launch),
    CloseTab(usize),
    /// Opens the box renaming the tab of this index.
    RenameTab(usize),
    /// Gives the tab of this index a color, `None` for the default look.
    SetTabColor {
        tab: usize,
        color: Option<TabColor>,
    },
    /// Opens the box asking for a `#rrggbb` color of the tab of this index.
    CustomTabColor(usize),
    /// Gives the tab of this index an icon, `None` for the automatic one.
    SetTabIcon {
        tab: usize,
        icon: Option<TabIcon>,
    },
    /// Opens the box naming a new group for the tab of this index.
    NewTabGroup(usize),
    /// Moves the tab of this index into a group, shown with the color of the group.
    AddTabToGroup {
        tab: usize,
        group: Uuid,
        color: TabColor,
    },
    RemoveTabFromGroup(usize),
    /// Opens the box renaming a group of tabs.
    RenameGroup(Uuid),
    SetGroupColor {
        group: Uuid,
        color: TabColor,
    },
    /// Opens the box asking for a `#rrggbb` color of a group of tabs.
    CustomGroupColor(Uuid),
    SetGroupCollapsed {
        group: Uuid,
        collapsed: bool,
    },
    /// Dissolves a group, its tabs staying.
    Ungroup(Uuid),
    /// Moves the tab of this index to the window `to`, else to a window of its own.
    MoveTab {
        tab: usize,
        to: Option<WindowId>,
    },
    /// Adds the block to the selection, or removes it.
    BlockSelect(BlockId),
    /// Selects from the anchor of the block selection to this block.
    BlockSelectUntil(BlockId),
    BlockCopy(BlockTarget, Part),
    /// Copies the command and the output of the targets.
    BlockCopyWhole(BlockTarget),
    BlockFold(BlockTarget),
    /// Runs the command of this block again.
    BlockRerun(BlockId),
    /// Runs the command of this block on each file change.
    BlockWatch(BlockId),
    /// Stops the watch of the pane.
    StopWatch,
    /// Marks the blocks, or removes their bookmarks.
    BlockBookmark(BlockTarget),
    /// Names the bookmark of the clicked block.
    BlockNameBookmark(BlockId),
    /// Opens or closes the structured view of the block.
    BlockStructured(BlockId),
    /// Compares the two selected blocks.
    BlockCompare,
    /// Compares the block with the previous run of its command.
    BlockComparePrevious(BlockId),
    /// Marks the block to be compared with another one.
    BlockMarkForCompare(BlockId),
    /// Compares the block with the marked one.
    BlockCompareMarked(BlockId),
    /// Opens or closes the filter of the output of this block.
    BlockFilter(BlockId),
    /// Copies from the open filter of this block.
    FilterCopy(BlockId, FilterCopy),
    /// Copies from the structured view of the block.
    ViewCopy(BlockId, Extract),
    /// Opens the export window.
    BlockExport(BlockTarget),
    Theme(String),
    /// Asks the assistant about the clicked block, or the selection.
    Assistant(Asked, Option<BlockId>),
    /// An action on the targets chosen in hint mode.
    Hint(HintAction),
}

/// What the menu of the hint mode does with the chosen targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintAction {
    /// Checks or unchecks the labelled target, to act on several at once.
    Check,
    Copy,
    Open,
    Insert,
}

/// Blocks a block command of the menu acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockTarget {
    /// The selected blocks of the pane.
    Selection,
    /// The clicked block alone, outside the selection.
    One(BlockId),
}

/// Where a tab can move, asked when a menu or the palette opens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveTargets {
    /// To a window of its own.
    pub new_window: bool,
    /// To one of these windows.
    pub windows: Vec<OtherWindow>,
}

/// The colors of the tab whose menu is open, to mark and to preview the entries of its
/// color submenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabColors {
    /// The named colors in the theme of the window, in the order of [`NamedTabColor::ALL`].
    pub named: [Rgb; 6],
    /// The color the tab has.
    pub current: Option<TabColor>,
}

impl TabColors {
    /// The colors of a tab colored `current`, with the theme `palette`.
    pub fn new(palette: &Palette, current: Option<TabColor>) -> Self {
        Self {
            named: NamedTabColor::ALL.map(|named| TabColor::Named(named).resolve(palette)),
            current,
        }
    }

    /// The swatch of the entry running `command`: the color it gives, or the free color
    /// the tab or group has on the entry asking for one.
    fn swatch(&self, command: &Command) -> Option<Rgb> {
        match command {
            Command::SetTabColor {
                color: Some(color), ..
            }
            | Command::SetGroupColor { color, .. }
                if let TabColor::Named(named) = color =>
            {
                self.named_color(*named)
            }
            Command::AddTabToGroup { color, .. } => match color {
                TabColor::Named(named) => self.named_color(*named),
                TabColor::Custom(rgb) => Some(*rgb),
            },
            Command::CustomTabColor(_) | Command::CustomGroupColor(_) => match self.current {
                Some(TabColor::Custom(rgb)) => Some(rgb),
                _ => None,
            },
            _ => None,
        }
    }

    fn named_color(&self, named: NamedTabColor) -> Option<Rgb> {
        NamedTabColor::ALL
            .iter()
            .position(|&name| name == named)
            .map(|index| self.named[index])
    }

    /// Whether the entry running `command` stands for the color the tab has.
    fn marks(&self, command: &Command) -> bool {
        match command {
            Command::SetTabColor { color, .. } => *color == self.current,
            Command::SetGroupColor { color, .. } => Some(*color) == self.current,
            Command::CustomTabColor(_) | Command::CustomGroupColor(_) => {
                matches!(self.current, Some(TabColor::Custom(_)))
            }
            _ => false,
        }
    }
}

/// Whether the entry running `command` belongs to the color submenu, whose labels leave
/// room for a swatch.
fn is_tab_color(command: &Command) -> bool {
    matches!(
        command,
        Command::SetTabColor { .. }
            | Command::CustomTabColor(_)
            | Command::SetGroupColor { .. }
            | Command::CustomGroupColor(_)
            | Command::AddTabToGroup { .. }
    )
}

/// Whether the entry running `command` belongs to a submenu of the tab menu, whose
/// labels leave room for a swatch or an icon.
fn is_marked(command: &Command) -> bool {
    is_tab_color(command) || matches!(command, Command::SetTabIcon { .. })
}

/// The icon shown before the entry running `command`.
fn entry_icon(command: &Command) -> Option<TabIcon> {
    match command {
        Command::SetTabIcon { icon, .. } => *icon,
        _ => None,
    }
}

/// A selectable line, a submenu or a section divider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Entry {
        label: UiText,
        shortcut: Option<String>,
        /// Letter choosing the entry while its menu is open, case ignored; shown in the
        /// shortcut column instead of the shortcut.
        accelerator: Option<char>,
        enabled: bool,
        command: Command,
    },
    Submenu {
        label: UiText,
        entries: Vec<Item>,
    },
    /// A greyed out entry telling why it cannot be chosen while the pointer is on it.
    Unavailable {
        label: UiText,
        shortcut: Option<String>,
        reason: UiText,
    },
    Separator,
}

/// Masks the secrets the labels of `items` may hold: the names of tab groups, of other
/// windows and of profiles are the user's or a program's.
pub fn mask_labels(items: &mut [Item], mask: ScreenMask<'_>) {
    for item in items {
        let label = match item {
            Item::Entry { label, .. } | Item::Unavailable { label, .. } => label,
            Item::Submenu { label, entries } => {
                mask_labels(entries, mask);
                label
            }
            Item::Separator => continue,
        };
        if let Cow::Owned(masked) = mask.text(label) {
            *label = UiText::user(masked);
        }
    }
}

/// State for the blocks targeted by a pane-menu click on a finished block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockState {
    pub target: BlockTarget,
    /// The block Rerun runs again: the last of the targets.
    pub rerun_target: BlockId,
    /// Why it cannot be.
    pub rerun_unavailable: Option<Unavailable>,
    /// Why it cannot be run on each file change.
    pub watch_unavailable: Option<Unavailable>,
    pub command_copyable: bool,
    pub output_copyable: bool,
    pub folded: bool,
    /// Finished commands to export among the targets.
    pub exportable: usize,
    /// The targets are two finished commands, whose outputs can be compared.
    pub comparable: bool,
    /// The clicked block is a finished command, which can be marked for comparison.
    pub markable: bool,
    /// The clicked block has a previous run in the pane.
    pub previous_run: bool,
    /// The clicked block can be compared with the marked one. Filled by the window,
    /// which holds the mark.
    pub compare_marked: bool,
    /// The clicked block is finished; the running command only has the bookmark entry.
    pub finished: bool,
    /// A target can be marked or is.
    pub bookmarkable: bool,
    /// Every target that can be marked is.
    pub bookmarked: bool,
    /// The block under the click, whatever the target.
    pub clicked: BlockId,
    /// The block selection has an anchor a range can start from.
    pub extendable: bool,
    /// The clicked block can be marked, hence named.
    pub nameable: bool,
    /// The format found in the output of the clicked block, and whether its structured
    /// view is open.
    pub structured: Option<(Format, bool)>,
    /// The filter of the clicked block, `None` when its output cannot be filtered.
    pub filter: Option<FilterMenu>,
}

/// What the menu offers about the filter of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMenu {
    Closed,
    /// The filter shows in place of the output.
    Open {
        /// It shows at least one line, to copy.
        result: bool,
        /// The command of the block is known, to write its equivalent.
        command: bool,
    },
}

/// What the assistant can be asked from a pane menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssistantState {
    /// The block under the click.
    pub clicked: Option<BlockId>,
    /// The clicked block is a failed command.
    pub fix: bool,
}

/// Facts captured when a menu opens. Borrowed theme strings keep this context `Copy`.
#[derive(Debug, Clone, Copy)]
pub struct MenuContext<'a> {
    pub copyable: bool,
    /// The text selection gives a pattern for a new trigger.
    pub create_trigger: bool,
    pub last_pane: bool,
    pub single_pane_tab: bool,
    pub zoomed: bool,
    pub only_tab: bool,
    /// A watch is on in the pane.
    pub watching: bool,
    pub block: Option<BlockState>,
    /// The pane has selected blocks.
    pub blocks_selected: bool,
    /// What the assistant can be asked, `None` while it is off or has no target.
    pub assistant: Option<AssistantState>,
    /// The structured view under the click: its block and what can be copied there.
    pub view: Option<(BlockId, &'a ViewMenu)>,
    pub themes: &'a [String],
    /// Rows a theme menu holds before "More...": as many as the window height allows.
    pub theme_rows: usize,
    /// The window is the quick terminal, which the menu offers to quit.
    pub quick: bool,
}

fn entry(
    label: Msg,
    shortcut: Option<String>,
    enabled: bool,
    command: Command,
    lang: Lang,
) -> Item {
    Item::Entry {
        label: i18n::text(lang, &label),
        shortcut,
        accelerator: None,
        enabled,
        command,
    }
}

fn action(
    action: Action,
    label: Msg,
    enabled: bool,
    keybindings: &Keybindings,
    lang: Lang,
) -> Item {
    entry(
        label,
        keybindings.label(action),
        enabled,
        Command::Action(action),
        lang,
    )
}

fn themes(context: &MenuContext<'_>, lang: Lang) -> Item {
    Item::Submenu {
        label: i18n::text(lang, &Msg::Action(ActionMsg::Themes)),
        entries: theme_pages(context.themes, context.theme_rows, lang),
    }
}

/// The entries of `themes`, paged by `rows` (see [`pages`]).
fn theme_pages(themes: &[String], rows: usize, lang: Lang) -> Vec<Item> {
    let entries = themes
        .iter()
        .map(|theme| Item::Entry {
            label: UiText::user(theme.clone()),
            shortcut: None,
            accelerator: None,
            enabled: true,
            command: Command::Theme(theme.clone()),
        })
        .collect();
    pages(entries, rows, lang)
}

/// `entries`, `rows` per menu at most: when they do not all fit, the last row is a
/// "More..." submenu holding the next ones, and so on.
fn pages(mut entries: Vec<Item>, rows: usize, lang: Lang) -> Vec<Item> {
    let rows = rows.max(2);
    if entries.len() > rows {
        let rest = entries.split_off(rows - 1);
        entries.push(Item::Submenu {
            label: i18n::text(lang, &Msg::Action(ActionMsg::MoreThemes)),
            entries: pages(rest, rows, lang),
        });
    }
    entries
}

/// The non-empty `sections`, one separator between two of them.
fn sections(sections: Vec<Vec<Item>>) -> Vec<Item> {
    let mut items = Vec::new();
    for section in sections {
        if section.is_empty() {
            continue;
        }
        if !items.is_empty() {
            items.push(Item::Separator);
        }
        items.extend(section);
    }
    items
}

/// The entries about the application, closing the pane and tab menus.
fn common_tail(context: &MenuContext<'_>, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let mut items = vec![
        action(
            Action::TogglePresentationMode,
            Msg::Action(ActionMsg::TogglePresentationMode),
            true,
            keybindings,
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::OpenSettings),
            None,
            true,
            Command::Action(Action::OpenSettings),
            lang,
        ),
        themes(context, lang),
        entry(
            Msg::Action(ActionMsg::Quit),
            None,
            true,
            Command::Action(Action::Quit),
            lang,
        ),
    ];
    if context.quick {
        items.push(entry(
            Msg::Action(ActionMsg::QuitQuickTerminal),
            None,
            true,
            Command::Action(Action::QuitQuickTerminal),
            lang,
        ));
    }
    items
}

/// The copies of the structured view: of what was clicked, then of the whole output,
/// doubled when a sort or a filter narrows what shows.
fn view_entries(block: BlockId, view: &ViewMenu, lang: Lang) -> Vec<Item> {
    let copy = |label: Msg, enabled: bool, what: Extract| {
        entry(label, None, enabled, Command::ViewCopy(block, what), lang)
    };
    let mut items = match &view.spot {
        Spot::Node { path, container } => {
            let mut items = vec![copy(
                Msg::Action(ActionMsg::CopyValue),
                true,
                Extract::Value(path.clone()),
            )];
            if *container {
                items.push(copy(
                    Msg::Action(ActionMsg::CopySubtree),
                    true,
                    Extract::Subtree(path.clone()),
                ));
            }
            items.push(copy(
                Msg::Action(ActionMsg::CopyPath),
                true,
                Extract::Path(path.clone()),
            ));
            items
        }
        &Spot::Cell { row, column } => {
            let mut items = Vec::new();
            if let Some(column) = column {
                items.push(copy(
                    Msg::Action(ActionMsg::CopyValue),
                    true,
                    Extract::Cell { row, column },
                ));
            }
            items.push(copy(
                Msg::Action(ActionMsg::CopyRow),
                true,
                Extract::Line(row),
            ));
            items
        }
        Spot::Other => Vec::new(),
    };
    let export = |label: Msg, targets: &[Target], scope: Scope| {
        (!targets.is_empty()).then(|| Item::Submenu {
            label: i18n::text(lang, &label),
            entries: targets
                .iter()
                .map(|&target| Item::Entry {
                    label: UiText::user(target.name().to_owned()),
                    shortcut: None,
                    accelerator: None,
                    enabled: true,
                    command: Command::ViewCopy(block, Extract::Export(target, scope)),
                })
                .collect(),
        })
    };
    match &view.shown {
        None => {
            items.push(copy(
                Msg::Action(ActionMsg::CopyAll),
                true,
                Extract::Whole(Scope::All),
            ));
            items.extend(export(
                Msg::Action(ActionMsg::ExportData),
                &view.targets,
                Scope::All,
            ));
        }
        Some(shown) => {
            items.push(copy(
                Msg::Action(ActionMsg::CopyAllShown),
                !shown.is_empty(),
                Extract::Whole(Scope::Shown),
            ));
            items.push(copy(
                Msg::Action(ActionMsg::CopyAllData),
                true,
                Extract::Whole(Scope::All),
            ));
            items.extend(export(
                Msg::Action(ActionMsg::ExportShown),
                shown,
                Scope::Shown,
            ));
            items.extend(export(
                Msg::Action(ActionMsg::ExportAllData),
                &view.targets,
                Scope::All,
            ));
        }
    }
    items
}

/// Builds the menu of the button of a header bar: what acts on its block alone.
pub fn block_menu(context: &MenuContext<'_>, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let mut parts = vec![stop_watch_entries(context, keybindings, lang)];
    parts.extend(block_sections(context, keybindings, lang));
    sections(parts)
}

/// The entry exporting `count` blocks, which names how many when there are several.
pub fn export_label(count: usize) -> Msg {
    Msg::Action(if count > 1 {
        ActionMsg::ExportBlocks { count }
    } else {
        ActionMsg::ExportBlock
    })
}

/// The entry stopping the watch of the pane, when one is on.
fn stop_watch_entries(
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    if !context.watching {
        return Vec::new();
    }
    vec![entry(
        Msg::Action(ActionMsg::StopWatch),
        keybindings.label(Action::StopWatch),
        true,
        Command::StopWatch,
        lang,
    )]
}

/// The sections about what was clicked: the copies of a finished block, then the Block,
/// Data and Assistant submenus. Off a block, the entries about a selection remain.
fn block_sections(
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> [Vec<Item>; 2] {
    let submenu = |label: Msg, entries: Vec<Item>| {
        (!entries.is_empty()).then(|| Item::Submenu {
            label: i18n::text(lang, &label),
            entries,
        })
    };
    let copies = context
        .block
        .filter(|block| block.finished)
        .map_or_else(Vec::new, |block| copy_entries(block, lang));
    let mut menus = Vec::new();
    if let Some(block) = context.block {
        menus.extend(submenu(
            Msg::Action(ActionMsg::BlockSubmenu),
            block_entries(block, context, keybindings, lang),
        ));
    }
    if let Some((block, view)) = context.view {
        menus.extend(submenu(
            Msg::Action(ActionMsg::DataSubmenu),
            view_entries(block, view, lang),
        ));
    }
    menus.extend(submenu(
        Msg::Assistant(AssistantMsg::Title),
        assistant_entries(context, keybindings, lang),
    ));
    if context.block.is_none() {
        menus.extend(clear_selection_entry(context, keybindings, lang));
    }
    [copies, menus]
}

/// The copies of the command, of the output and of both, of the targets.
fn copy_entries(block: BlockState, lang: Lang) -> Vec<Item> {
    vec![
        entry(
            Msg::Action(ActionMsg::CopyCommand),
            None,
            block.command_copyable,
            Command::BlockCopy(block.target, Part::Command),
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::CopyOutput),
            None,
            block.output_copyable,
            Command::BlockCopy(block.target, Part::Output),
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::CopyBlock),
            None,
            block.command_copyable || block.output_copyable,
            Command::BlockCopyWhole(block.target),
            lang,
        ),
    ]
}

/// The entries of the Block submenu.
fn block_entries(
    block: BlockState,
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    let (rerun, actions, comparisons) = if block.finished {
        let mut actions = copy_entries(block, lang);
        actions.push(entry(
            export_label(block.exportable),
            keybindings.label(Action::ExportBlock),
            block.exportable > 0,
            Command::BlockExport(block.target),
            lang,
        ));
        actions.push(entry(
            if block.folded {
                Msg::Action(ActionMsg::UnfoldBlock)
            } else {
                Msg::Action(ActionMsg::FoldBlock)
            },
            None,
            true,
            Command::BlockFold(block.target),
            lang,
        ));
        (
            rerun_entries(block, keybindings, lang),
            actions,
            compare_entries(block, keybindings, lang),
        )
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    sections(vec![
        rerun,
        actions,
        comparisons,
        output_entries(block, keybindings, lang),
        bookmark_entries(block, keybindings, lang),
        selection_entries(block, context, keybindings, lang),
    ])
}

/// The comparisons of the clicked block, and of the two selected ones.
fn compare_entries(block: BlockState, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let item = |label, action, enabled, command| {
        entry(
            Msg::Action(label),
            keybindings.label(action),
            enabled,
            command,
            lang,
        )
    };
    let mut entries = Vec::new();
    if block.comparable {
        entries.push(item(
            ActionMsg::CompareBlocks,
            Action::CompareBlocks,
            true,
            Command::BlockCompare,
        ));
    }
    entries.extend([
        item(
            ActionMsg::ComparePreviousRun,
            Action::ComparePrevious,
            block.previous_run,
            Command::BlockComparePrevious(block.clicked),
        ),
        item(
            ActionMsg::MarkForCompare,
            Action::MarkForCompare,
            block.markable,
            Command::BlockMarkForCompare(block.clicked),
        ),
        item(
            ActionMsg::CompareWithMarked,
            Action::CompareWithMarked,
            block.compare_marked,
            Command::BlockCompareMarked(block.clicked),
        ),
    ]);
    entries
}

/// Rerun and watch, greyed out with their reason when unavailable.
fn rerun_entries(block: BlockState, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let item = |label: ActionMsg,
                shortcut: Option<String>,
                unavailable: Option<Unavailable>,
                command: Command| {
        let label = Msg::Action(label);
        match unavailable {
            None => entry(label, shortcut, true, command, lang),
            Some(unavailable) => Item::Unavailable {
                label: i18n::text(lang, &label),
                shortcut,
                reason: i18n::text(lang, &unavailable.reason()),
            },
        }
    };
    vec![
        item(
            ActionMsg::RerunBlock,
            keybindings.label(Action::RerunBlock),
            block.rerun_unavailable,
            Command::BlockRerun(block.rerun_target),
        ),
        item(
            ActionMsg::WatchBlock,
            keybindings.label(Action::WatchBlock),
            block.watch_unavailable,
            Command::BlockWatch(block.rerun_target),
        ),
    ]
}

/// The structured view and the filter of the output of the clicked block.
fn output_entries(block: BlockState, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let mut items = Vec::new();
    if let Some((format, open)) = block.structured {
        items.push(entry(
            if open {
                Msg::Action(ActionMsg::ShowAsText)
            } else {
                Msg::Action(ActionMsg::ShowAsFormat {
                    format: frame::format_name(format, lang),
                })
            },
            keybindings.label(Action::ToggleStructuredView),
            true,
            Command::BlockStructured(block.clicked),
            lang,
        ));
    }
    if let Some(filter) = block.filter {
        if let FilterMenu::Open { result, command } = filter {
            let copy = |label, enabled, what| {
                entry(
                    Msg::Action(label),
                    None,
                    enabled,
                    Command::FilterCopy(block.clicked, what),
                    lang,
                )
            };
            items.push(copy(ActionMsg::CopyResult, result, FilterCopy::Result));
            items.push(copy(ActionMsg::CopyAsCommand, command, FilterCopy::Command));
        }
        items.push(entry(
            Msg::Action(if filter == FilterMenu::Closed {
                ActionMsg::FilterOutput
            } else {
                ActionMsg::ShowAsText
            }),
            keybindings.label(Action::ToggleFilter),
            true,
            Command::BlockFilter(block.clicked),
            lang,
        ));
    }
    items
}

fn bookmark_entries(block: BlockState, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    vec![
        entry(
            if block.bookmarked {
                Msg::Action(ActionMsg::RemoveBookmark)
            } else {
                Msg::Action(ActionMsg::BookmarkBlock)
            },
            keybindings.label(Action::ToggleBookmark),
            block.bookmarkable,
            Command::BlockBookmark(block.target),
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::NameBookmark),
            keybindings.label(Action::NameBookmark),
            block.nameable,
            Command::BlockNameBookmark(block.clicked),
            lang,
        ),
    ]
}

/// The entries which select blocks.
fn selection_entries(
    block: BlockState,
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    let mut items = vec![
        entry(
            Msg::Action(if block.target == BlockTarget::Selection {
                ActionMsg::DeselectBlock
            } else {
                ActionMsg::SelectBlock
            }),
            None,
            true,
            Command::BlockSelect(block.clicked),
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::SelectUpToHere),
            None,
            block.extendable,
            Command::BlockSelectUntil(block.clicked),
            lang,
        ),
    ];
    items.extend(clear_selection_entry(context, keybindings, lang));
    items
}

/// The entry dropping the block selection, when there is one.
fn clear_selection_entry(
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Option<Item> {
    context.blocks_selected.then(|| {
        action(
            Action::ClearBlockSelection,
            Msg::Action(ActionMsg::ClearBlockSelection),
            true,
            keybindings,
            lang,
        )
    })
}

/// What the assistant can be asked, empty while it cannot be.
fn assistant_entries(
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    let Some(assistant) = context.assistant else {
        return Vec::new();
    };
    let ask = |label: Msg, shortcut: Option<String>, asked: Asked| {
        entry(
            label,
            shortcut,
            true,
            Command::Assistant(asked, assistant.clicked),
            lang,
        )
    };
    let mut items = vec![ask(
        Msg::Assistant(AssistantMsg::Explain),
        keybindings.label(Action::AssistantExplain),
        Asked::Explain,
    )];
    if assistant.fix {
        items.push(ask(
            Msg::Assistant(AssistantMsg::Fix),
            keybindings.label(Action::AssistantFix),
            Asked::Fix,
        ));
    }
    items.push(ask(
        Msg::Assistant(AssistantMsg::AskAbout),
        None,
        Asked::Ask,
    ));
    items
}

/// Builds the menu for a pane, with block actions only for a finished block.
pub fn pane_menu(context: &MenuContext<'_>, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let clipboard = vec![
        action(
            Action::Copy,
            Msg::Action(ActionMsg::Copy),
            context.copyable,
            keybindings,
            lang,
        ),
        action(
            Action::Paste,
            Msg::Action(ActionMsg::Paste),
            true,
            keybindings,
            lang,
        ),
    ];
    let mut pane = vec![
        action(
            Action::SplitRight,
            Msg::Action(ActionMsg::SplitVertical),
            true,
            keybindings,
            lang,
        ),
        action(
            Action::SplitDown,
            Msg::Action(ActionMsg::SplitHorizontal),
            true,
            keybindings,
            lang,
        ),
        action(
            Action::ToggleZoom,
            if context.zoomed {
                Msg::Action(ActionMsg::UnzoomPane)
            } else {
                Msg::Action(ActionMsg::ZoomPane)
            },
            !context.single_pane_tab,
            keybindings,
            lang,
        ),
        action(
            Action::ClosePane,
            Msg::Action(ActionMsg::ClosePane),
            !context.last_pane,
            keybindings,
            lang,
        ),
    ];
    if context.create_trigger {
        pane.push(action(
            Action::CreateTrigger,
            Msg::Action(ActionMsg::CreateTrigger),
            true,
            keybindings,
            lang,
        ));
    }
    let [copies, menus] = block_sections(context, keybindings, lang);
    sections(vec![
        stop_watch_entries(context, keybindings, lang),
        clipboard,
        pane,
        copies,
        menus,
        common_tail(context, keybindings, lang),
    ])
}

/// The groups a tab menu offers.
#[derive(Debug, Clone, Copy, Default)]
pub struct GroupChoices<'a> {
    pub groups: &'a [TabGroup],
    /// The group of the clicked tab.
    pub current: Option<Uuid>,
}

/// Builds a menu for a tab-bar click. The close command retains the clicked index.
pub fn tab_menu(
    index: usize,
    context: &MenuContext<'_>,
    moves: &MoveTargets,
    groups: &GroupChoices<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    let tabs = vec![
        action(
            Action::NewTab,
            Msg::Action(ActionMsg::NewTab),
            true,
            keybindings,
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::CloseTab),
            keybindings.label(Action::CloseTab),
            !context.only_tab,
            Command::CloseTab(index),
            lang,
        ),
    ];
    let look = vec![
        entry(
            Msg::Action(ActionMsg::RenameTab),
            keybindings.label(Action::RenameTab),
            true,
            Command::RenameTab(index),
            lang,
        ),
        color_menu(index, lang),
        icon_menu(index, context.theme_rows, lang),
    ];
    sections(vec![
        tabs,
        move_menu(index, moves, lang).into_iter().collect(),
        group_entries(index, groups, context.theme_rows, lang),
        look,
        common_tail(context, keybindings, lang),
    ])
}

/// The submenu coloring the tab `index`.
fn color_menu(index: usize, lang: Lang) -> Item {
    let set = |choice: TabColorChoice, color: Option<TabColor>| {
        entry(
            Msg::Action(ActionMsg::TabColorName(choice)),
            None,
            true,
            Command::SetTabColor { tab: index, color },
            lang,
        )
    };
    let mut entries: Vec<Item> = NamedTabColor::ALL
        .into_iter()
        .map(|named| set(TabColorChoice::Named(named), Some(TabColor::Named(named))))
        .collect();
    entries.extend([
        entry(
            Msg::Action(ActionMsg::TabColorName(TabColorChoice::Custom)),
            None,
            true,
            Command::CustomTabColor(index),
            lang,
        ),
        Item::Separator,
        set(TabColorChoice::Default, None),
    ]);
    Item::Submenu {
        label: i18n::text(lang, &Msg::Action(ActionMsg::TabColorMenu)),
        entries,
    }
}

/// The entries about the group of the tab `index`: off a group, the submenu adding it to
/// one, else leaving it and the submenu moving it to another, `rows` entries per menu at
/// most.
fn group_entries(index: usize, choices: &GroupChoices<'_>, rows: usize, lang: Lang) -> Vec<Item> {
    // First, so that it never ends up behind "More...".
    let new = entry(
        Msg::Action(ActionMsg::NewTabGroup),
        None,
        true,
        Command::NewTabGroup(index),
        lang,
    );
    let others = choices
        .groups
        .iter()
        .filter(|group| Some(group.id) != choices.current)
        .map(|group| Item::Entry {
            label: UiText::user(group.name.clone()),
            shortcut: None,
            accelerator: None,
            enabled: true,
            command: Command::AddTabToGroup {
                tab: index,
                group: group.id,
                color: group.color,
            },
        })
        .collect();
    let submenu = |label: ActionMsg| Item::Submenu {
        label: i18n::text(lang, &Msg::Action(label)),
        entries: pages(sections(vec![vec![new], others]), rows, lang),
    };
    if choices.current.is_none() {
        return vec![submenu(ActionMsg::AddToTabGroup)];
    }
    vec![
        entry(
            Msg::Action(ActionMsg::RemoveTabFromGroup),
            None,
            true,
            Command::RemoveTabFromGroup(index),
            lang,
        ),
        submenu(ActionMsg::MoveToTabGroup),
    ]
}

/// Builds the menu of the label of `group`; `collapsible` is false when collapsing it
/// would hide every tab.
pub fn group_menu(group: &TabGroup, collapsible: bool, lang: Lang) -> Vec<Item> {
    let id = group.id;
    let set = |named: NamedTabColor| {
        entry(
            Msg::Action(ActionMsg::TabColorName(TabColorChoice::Named(named))),
            None,
            true,
            Command::SetGroupColor {
                group: id,
                color: TabColor::Named(named),
            },
            lang,
        )
    };
    let mut colors: Vec<Item> = NamedTabColor::ALL.into_iter().map(set).collect();
    colors.push(entry(
        Msg::Action(ActionMsg::TabColorName(TabColorChoice::Custom)),
        None,
        true,
        Command::CustomGroupColor(id),
        lang,
    ));
    let (label, enabled) = if group.collapsed {
        (ActionMsg::ExpandTabGroup, true)
    } else {
        (ActionMsg::CollapseTabGroup, collapsible)
    };
    vec![
        entry(
            Msg::Action(ActionMsg::RenameTabGroup),
            None,
            true,
            Command::RenameGroup(id),
            lang,
        ),
        Item::Submenu {
            label: i18n::text(lang, &Msg::Action(ActionMsg::TabColorMenu)),
            entries: colors,
        },
        entry(
            Msg::Action(label),
            None,
            enabled,
            Command::SetGroupCollapsed {
                group: id,
                collapsed: !group.collapsed,
            },
            lang,
        ),
        entry(
            Msg::Action(ActionMsg::UngroupTabs),
            None,
            true,
            Command::Ungroup(id),
            lang,
        ),
    ]
}

/// The submenu choosing the icon of the tab `index`, `rows` entries per menu at most.
fn icon_menu(index: usize, rows: usize, lang: Lang) -> Item {
    let set = |icon: Option<TabIcon>| {
        entry(
            Msg::Action(ActionMsg::TabIconName(icon)),
            None,
            true,
            Command::SetTabIcon { tab: index, icon },
            lang,
        )
    };
    // First, so that it never ends up behind "More...".
    let mut entries = vec![set(None), Item::Separator];
    entries.extend(TabIcon::ALL.map(|icon| set(Some(icon))));
    Item::Submenu {
        label: i18n::text(lang, &Msg::Action(ActionMsg::TabIconMenu)),
        entries: pages(entries, rows, lang),
    }
}

/// The submenu moving the tab `index` to one of `moves`, `None` without any.
fn move_menu(index: usize, moves: &MoveTargets, lang: Lang) -> Option<Item> {
    let to = |label: UiText, to: Option<WindowId>| Item::Entry {
        label,
        shortcut: None,
        accelerator: None,
        enabled: true,
        command: Command::MoveTab { tab: index, to },
    };
    let mut entries = Vec::new();
    if moves.new_window {
        entries.push(to(
            i18n::text(lang, &Msg::Action(ActionMsg::MoveToNewWindow)),
            None,
        ));
    }
    if moves.new_window && !moves.windows.is_empty() {
        entries.push(Item::Separator);
    }
    entries.extend(moves.windows.iter().map(|window| {
        to(
            command_palette::window_label(lang, window),
            Some(window.window),
        )
    }));
    (!entries.is_empty()).then(|| Item::Submenu {
        label: i18n::text(lang, &Msg::Action(ActionMsg::MoveTab)),
        entries,
    })
}

/// Builds the menu of the button next to the `+` of the tab bar: a tab of each of the
/// `profiles`, the `default` one first and marked, then each of the `layouts`, then
/// saving the window as a layout.
pub fn new_tab_menu(
    profiles: &[String],
    default: Option<&str>,
    layouts: &[String],
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    let launch = |label: Msg, launch: Launch| {
        entry(
            label,
            keybindings.label(launch.clone()),
            true,
            Command::Launch(launch),
            lang,
        )
    };
    let named = |name: &String| {
        let item = Launch::NewTab(name.clone());
        let label = if default == Some(name.as_str()) {
            Msg::Action(ActionMsg::DefaultProfileEntry { name: name.clone() })
        } else {
            Binding::from(item.clone()).label()
        };
        launch(label, item)
    };
    let is_default = |name: &&String| default == Some(name.as_str());
    let profiles = profiles
        .iter()
        .filter(is_default)
        .chain(profiles.iter().filter(|name| !is_default(name)))
        .map(named)
        .collect::<Vec<_>>();
    let layouts = layouts
        .iter()
        .map(|name| {
            let item = Launch::OpenLayout(name.clone());
            launch(Binding::from(item.clone()).label(), item)
        })
        .collect::<Vec<_>>();
    let save = vec![launch(
        Msg::Action(ActionMsg::SaveAsLayout),
        Launch::SaveLayout,
    )];
    sections(vec![profiles, layouts, save])
}

/// What a key or a selected menu row asks of the open menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Run(Command),
    Close,
}

/// Depth of a menu: 0 for the main menu, 1 for one of its submenus, 2 for a submenu of
/// that one, and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuLevel(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    Entry { level: MenuLevel, index: usize },
    Separator { level: MenuLevel },
    Box,
    Outside,
}

/// An open submenu: the row of the menu above that opened it, and its selected row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SubmenuState {
    parent: usize,
    selected: Option<usize>,
}

/// Line height of the menu texts when the window does not give one, in points.
const LINE_HEIGHT: f32 = 18.0;

/// An open context menu and its current keyboard / hover selection.
#[derive(Debug, Clone)]
pub struct ContextMenu {
    pub anchor: (f32, f32),
    pub items: Vec<Item>,
    pub hovered: Option<usize>,
    /// The open submenus, outermost first.
    submenus: Vec<SubmenuState>,
    active_theme: Option<String>,
    tab_colors: Option<TabColors>,
    /// The manual icon of the tab whose menu is open.
    tab_icon: Option<Option<TabIcon>>,
    /// The level whose selection the pointer or the arrows moved last, so its theme is
    /// previewed: opening a submenu selects its first entry without previewing it.
    preview_level: Option<usize>,
    /// Line height of the texts of the rows, in points.
    line_height: f32,
    /// Where the menu was drawn last, in points, for the pointer to hit.
    layout: Option<MenuLayout>,
}

impl ContextMenu {
    pub fn new(anchor: (f32, f32), items: Vec<Item>) -> Self {
        Self {
            anchor,
            items,
            hovered: None,
            submenus: Vec::new(),
            active_theme: None,
            tab_colors: None,
            tab_icon: None,
            preview_level: None,
            line_height: LINE_HEIGHT,
            layout: None,
        }
    }

    /// Sets the colors the entries of the color submenu show.
    pub fn set_tab_colors(&mut self, colors: TabColors) {
        self.tab_colors = Some(colors);
    }

    /// Sets the manual icon of the tab, which its submenu marks.
    pub fn set_tab_icon(&mut self, icon: Option<TabIcon>) {
        self.tab_icon = Some(icon);
    }

    /// Sets the line height of the texts of the rows, in points.
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }

    /// Lays the menu out in `window`, in points, `measure` giving the width of a text,
    /// and keeps the layout for [`Self::hit_at`].
    pub fn lay_out(&mut self, window: Rect, measure: impl FnMut(&str) -> f32) -> &MenuLayout {
        let metrics = UiMetrics {
            line_height: self.line_height,
            scale: 1.0,
        };
        let layout = MenuLayout::new(self, window, metrics, measure);
        self.layout.insert(layout)
    }

    /// What lies under `(x, y)`, in points, in the menu as drawn last; a blank part of
    /// it before it is drawn.
    pub fn hit_at(&self, x: f32, y: f32) -> MenuHit {
        self.layout
            .as_ref()
            .map_or(MenuHit::Box, |layout| layout.hit(x, y))
    }

    pub fn with_active_theme(mut self, theme: impl Into<String>) -> Self {
        self.active_theme = Some(theme.into());
        self
    }

    /// The theme of the entry under the pointer or the arrows, previewed in the terminal
    /// until the menu closes.
    pub fn previewed_theme(&self) -> Option<&str> {
        let level = self.preview_level.filter(|&level| level <= self.depth())?;
        match self.level_items(level).get(self.selected(level)?)? {
            Item::Entry {
                command: Command::Theme(name),
                ..
            } => Some(name),
            _ => None,
        }
    }

    /// Number of open submenus.
    pub fn depth(&self) -> usize {
        self.submenus.len()
    }

    /// Handles navigation, submenu opening and selection, in the innermost open menu.
    /// `text` is what the key typed, matched against the accelerators of the entries.
    pub fn key(&mut self, key: &Key, text: Option<&str>) -> Option<Outcome> {
        match key {
            Key::Named(NamedKey::Escape) => {
                if self.close_submenu() {
                    return None;
                }
                return Some(Outcome::Close);
            }
            Key::Named(NamedKey::ArrowLeft) => {
                self.close_submenu();
            }
            Key::Named(NamedKey::ArrowRight) => self.open_selected_submenu(),
            Key::Named(NamedKey::ArrowUp) => self.move_selection(-1),
            Key::Named(NamedKey::ArrowDown) => self.move_selection(1),
            Key::Named(NamedKey::Enter) => {
                let level = self.depth();
                if let Some(index) = self.selected(level)
                    && matches!(
                        self.level_items(level).get(index),
                        Some(Item::Submenu { .. })
                    )
                {
                    self.open_submenu(index);
                    return None;
                }
                return self.choose_selected();
            }
            _ => return self.choose_accelerator(text?),
        }
        None
    }

    /// Chooses the enabled entry of the innermost menu whose accelerator is `text`.
    fn choose_accelerator(&self, text: &str) -> Option<Outcome> {
        let mut chars = text.chars();
        let (typed, None) = (chars.next()?, chars.next()) else {
            return None;
        };
        self.level_items(self.depth())
            .iter()
            .filter(|item| {
                matches!(item, Item::Entry { accelerator: Some(letter), .. }
                    if letter.to_lowercase().eq(typed.to_lowercase()))
            })
            .find_map(run)
    }

    /// Updates the hover state from a layout hit: selects the row, closes the submenus
    /// below its menu other than the one it opened, and opens its submenu.
    pub fn hover(&mut self, hit: MenuHit) {
        match hit {
            MenuHit::Entry {
                level: MenuLevel(level),
                index,
            } if level <= self.depth() => {
                let keeps_child = self
                    .submenus
                    .get(level)
                    .is_some_and(|state| state.parent == index);
                if !keeps_child {
                    self.submenus.truncate(level);
                }
                self.set_selected(level, Some(index));
                self.preview_level = Some(level);
                if !keeps_child
                    && matches!(
                        self.level_items(level).get(index),
                        Some(Item::Submenu { .. })
                    )
                {
                    self.open_submenu(index);
                }
            }
            MenuHit::Separator {
                level: MenuLevel(level),
            } if level <= self.depth() => {
                self.submenus.truncate(level);
                self.set_selected(level, None);
                self.preview_level = Some(level);
            }
            MenuHit::Outside => {
                self.hovered = None;
                self.submenus.clear();
                self.preview_level = None;
            }
            MenuHit::Entry { .. } | MenuHit::Separator { .. } | MenuHit::Box => {}
        }
    }

    /// Updates hover state from pointer coordinates, in points.
    pub fn hover_at(&mut self, x: f32, y: f32) {
        self.hover(self.hit_at(x, y));
    }

    /// Chooses the enabled row under a press; presses outside close without passing
    /// through, while disabled rows, submenu rows, separators and blank menu-box space do
    /// nothing.
    pub fn choose(&self, hit: MenuHit) -> Option<Outcome> {
        match hit {
            MenuHit::Entry {
                level: MenuLevel(level),
                index,
            } if level <= self.depth() => run(self.level_items(level).get(index)?),
            MenuHit::Outside => Some(Outcome::Close),
            MenuHit::Entry { .. } | MenuHit::Separator { .. } | MenuHit::Box => None,
        }
    }

    /// The items of the menu at `level`.
    fn level_items(&self, level: usize) -> &[Item] {
        let mut items: &[Item] = &self.items;
        for state in self.submenus.iter().take(level) {
            items = submenu_items(items, state.parent);
        }
        items
    }

    fn selected(&self, level: usize) -> Option<usize> {
        match level {
            0 => self.hovered,
            _ => self.submenus.get(level - 1)?.selected,
        }
    }

    fn set_selected(&mut self, level: usize, index: Option<usize>) {
        match level {
            0 => self.hovered = index,
            _ => {
                if let Some(state) = self.submenus.get_mut(level - 1) {
                    state.selected = index;
                }
            }
        }
    }

    /// Closes the innermost submenu; returns whether one was open.
    fn close_submenu(&mut self) -> bool {
        let closed = self.submenus.pop().is_some();
        if closed {
            self.preview_level = Some(self.depth());
        }
        closed
    }

    fn open_selected_submenu(&mut self) {
        let level = self.depth();
        if let Some(index) = self.selected(level)
            && matches!(
                self.level_items(level).get(index),
                Some(Item::Submenu { .. })
            )
        {
            self.open_submenu(index);
        }
    }

    /// Opens the submenu of row `parent` of the innermost menu, its first entry selected.
    fn open_submenu(&mut self, parent: usize) {
        let entries = submenu_items(self.level_items(self.depth()), parent);
        let selected = selectable(entries).first().copied();
        self.submenus.push(SubmenuState { parent, selected });
    }

    fn move_selection(&mut self, delta: isize) {
        let level = self.depth();
        let Some(index) = move_selectable(self.level_items(level), self.selected(level), delta)
        else {
            return;
        };
        self.set_selected(level, Some(index));
        self.preview_level = Some(level);
    }

    fn choose_selected(&self) -> Option<Outcome> {
        let level = self.depth();
        run(self.level_items(level).get(self.selected(level)?)?)
    }
}

/// The command of an enabled entry.
fn run(item: &Item) -> Option<Outcome> {
    match item {
        Item::Entry {
            enabled: true,
            command,
            ..
        } => Some(Outcome::Run(command.clone())),
        _ => None,
    }
}

fn submenu_items(items: &[Item], parent: usize) -> &[Item] {
    match items.get(parent) {
        Some(Item::Submenu { entries, .. }) => entries,
        _ => &[],
    }
}

fn selectable(items: &[Item]) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            Item::Entry { enabled: true, .. } => Some(index),
            Item::Submenu { entries, .. }
                if entries
                    .iter()
                    .any(|entry| matches!(entry, Item::Entry { enabled: true, .. })) =>
            {
                Some(index)
            }
            _ => None,
        })
        .collect()
}

fn move_selectable(items: &[Item], selected: Option<usize>, delta: isize) -> Option<usize> {
    let options = selectable(items);
    if options.is_empty() {
        return None;
    }
    let position = selected
        .and_then(|current| options.iter().position(|&index| index == current))
        .unwrap_or(if delta < 0 { 0 } else { options.len() - 1 });
    let next = (position as isize + delta).rem_euclid(options.len() as isize) as usize;
    Some(options[next])
}

/// What the shortcut column of an entry shows: its accelerator, or else its shortcut.
fn hint(shortcut: Option<&String>, accelerator: Option<char>) -> Option<String> {
    match accelerator {
        Some(letter) => Some(letter.to_uppercase().collect()),
        None => shortcut.cloned(),
    }
}

/// A visible item row ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuRow {
    pub rect: Rect,
    pub index: usize,
    pub label: Option<UiText>,
    pub text_x: f32,
    pub max_width: f32,
    pub shortcut: Option<(String, f32)>,
    pub separator: bool,
    pub enabled: bool,
    pub hovered: bool,
    /// The entry of the active theme, or of the color the tab has.
    pub current: bool,
    /// The color shown before the label, and where.
    pub swatch: Option<(Rgb, Rect)>,
    /// The tab icon shown before the label, and where.
    pub icon: Option<(TabIcon, Rect)>,
    pub submenu_arrow: bool,
    /// Why a greyed out entry cannot be chosen.
    pub reason: Option<UiText>,
}

/// An open submenu placed next to the row that opened it.
#[derive(Debug, Clone, PartialEq)]
pub struct SubmenuLayout {
    pub rect: Rect,
    pub rows: Vec<MenuRow>,
}

/// A context menu placed in the window, with its open submenus, outermost first.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuLayout {
    pub rect: Rect,
    pub rows: Vec<MenuRow>,
    pub submenus: Vec<SubmenuLayout>,
}

/// Height of a menu row, in pixels.
fn row_height(metrics: UiMetrics) -> f32 {
    (metrics.line_height.max(1.0) + 2.0 * ROW_PADDING * metrics.scale)
        .round()
        .max(1.0)
}

/// How many rows a menu `height` pixels tall holds: the size of a page of themes. At
/// least 2, a theme and "More...".
pub fn rows_fitting(height: f32, metrics: UiMetrics) -> usize {
    let pad = PADDING * metrics.scale;
    (((height - 2.0 * pad).max(0.0) / row_height(metrics)).floor() as usize).max(2)
}

impl MenuLayout {
    /// Places the menu at its anchor, flipping and clamping it inside `window`, then each
    /// open submenu beside the row that opened it.
    pub fn new(
        menu: &ContextMenu,
        window: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let scale = metrics.scale;
        let pad = PADDING * scale;
        let row_height = row_height(metrics);
        // Rounded up: a fraction of a pixel less would cut the longest label.
        let width = menu_width(&menu.items, &mut measure, scale)
            .min(window.width)
            .ceil();
        let height = (menu_height(&menu.items, row_height, scale) + 2.0 * pad)
            .min(window.height)
            .round();
        let mut x = menu.anchor.0;
        let mut y = menu.anchor.1;
        if x + width > window.x + window.width {
            x = menu.anchor.0 - width;
        }
        if y + height > window.y + window.height {
            y = menu.anchor.1 - height;
        }
        x = x.clamp(window.x, (window.x + window.width - width).max(window.x));
        y = y.clamp(window.y, (window.y + window.height - height).max(window.y));
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        let marks = Marks {
            active_theme: menu.active_theme.as_deref(),
            tab_colors: menu.tab_colors,
            tab_icon: menu.tab_icon,
        };
        let rows = layout_rows(
            &menu.items,
            rect,
            pad,
            row_height,
            scale,
            &mut measure,
            menu.hovered,
            marks,
        );
        let mut submenus: Vec<SubmenuLayout> = Vec::new();
        for (level, state) in menu.submenus.iter().enumerate() {
            let entries = submenu_items(menu.level_items(level), state.parent);
            let (parent_rect, parent_rows) = match submenus.last() {
                Some(parent) => (parent.rect, &parent.rows),
                None => (rect, &rows),
            };
            let Some(parent_row) = parent_rows.iter().find(|row| row.index == state.parent) else {
                break;
            };
            let parent_y = parent_row.rect.y;
            let sub_width = menu_width(entries, &mut measure, scale)
                .min(window.width)
                .ceil();
            let sub_height =
                (menu_height(entries, row_height, scale) + 2.0 * pad).min(window.height);
            let mut sub_x = parent_rect.x + parent_rect.width;
            if sub_x + sub_width > window.x + window.width {
                sub_x = parent_rect.x - sub_width;
            }
            sub_x = sub_x.clamp(
                window.x,
                (window.x + window.width - sub_width).max(window.x),
            );
            let sub_y = (parent_y - pad).clamp(
                window.y,
                (window.y + window.height - sub_height).max(window.y),
            );
            let sub_rect = Rect {
                x: sub_x,
                y: sub_y,
                width: sub_width,
                height: sub_height,
            };
            let mut sub_rows = layout_rows(
                entries,
                sub_rect,
                pad,
                row_height,
                scale,
                &mut measure,
                state.selected,
                marks,
            );
            // Rows past a window smaller than the page they were built for are not drawn.
            let bottom = sub_rect.y + sub_rect.height - pad + 0.5;
            sub_rows.retain(|row| row.rect.y + row.rect.height <= bottom);
            submenus.push(SubmenuLayout {
                rect: sub_rect,
                rows: sub_rows,
            });
        }
        Self {
            rect,
            rows,
            submenus,
        }
    }

    /// What lies under `(x, y)`: the innermost menu wins where menus overlap.
    pub fn hit(&self, x: f32, y: f32) -> MenuHit {
        let menus = std::iter::once((self.rect, &self.rows))
            .chain(
                self.submenus
                    .iter()
                    .map(|submenu| (submenu.rect, &submenu.rows)),
            )
            .enumerate()
            .collect::<Vec<_>>();
        for (level, (rect, rows)) in menus.into_iter().rev() {
            if !rect.contains(x, y) {
                continue;
            }
            let level = MenuLevel(level);
            return match rows.iter().find(|row| row.rect.contains(x, y)) {
                Some(row) if row.separator => MenuHit::Separator { level },
                Some(row) => MenuHit::Entry {
                    level,
                    index: row.index,
                },
                None => MenuHit::Box,
            };
        }
        MenuHit::Outside
    }
}

fn menu_width(items: &[Item], measure: &mut impl FnMut(&str) -> f32, scale: f32) -> f32 {
    let content = items
        .iter()
        .map(|item| match item {
            Item::Entry {
                label,
                shortcut,
                accelerator,
                ..
            } => {
                measure(label)
                    + swatch_room(items, scale)
                    + hint(shortcut.as_ref(), *accelerator)
                        .map_or(0.0, |s| SHORTCUT_GAP * scale + measure(&s))
            }
            Item::Submenu { label, .. } => measure(label) + ARROW_GAP * scale,
            Item::Unavailable {
                label, shortcut, ..
            } => {
                measure(label)
                    + swatch_room(items, scale)
                    + shortcut
                        .as_ref()
                        .map_or(0.0, |s| SHORTCUT_GAP * scale + measure(s))
            }
            Item::Separator => 0.0,
        })
        .fold(0.0, f32::max);
    content + 2.0 * TEXT_PADDING * scale
}

fn menu_height(items: &[Item], row_height: f32, scale: f32) -> f32 {
    items
        .iter()
        .map(|item| match item {
            Item::Separator => SEPARATOR_HEIGHT * scale,
            _ => row_height,
        })
        .sum()
}

/// Width the swatches and icons take before the labels of `items`: none without such
/// an entry.
fn swatch_room(items: &[Item], scale: f32) -> f32 {
    let colored = items
        .iter()
        .any(|item| matches!(item, Item::Entry { command, .. } if is_marked(command)));
    if colored {
        (SWATCH_SIDE + SWATCH_GAP) * scale
    } else {
        0.0
    }
}

/// What tells the current entry of a menu apart.
#[derive(Debug, Clone, Copy)]
struct Marks<'a> {
    active_theme: Option<&'a str>,
    tab_colors: Option<TabColors>,
    tab_icon: Option<Option<TabIcon>>,
}

impl Marks<'_> {
    fn current(self, item: &Item) -> bool {
        match item {
            Item::Entry {
                command: Command::Theme(name),
                ..
            } => self.active_theme == Some(name.as_str()),
            Item::Entry {
                command: Command::SetTabIcon { icon, .. },
                ..
            } => self.tab_icon == Some(*icon),
            Item::Entry { command, .. } => {
                self.tab_colors.is_some_and(|colors| colors.marks(command))
            }
            _ => false,
        }
    }

    fn swatch(self, item: &Item) -> Option<Rgb> {
        match item {
            Item::Entry { command, .. } => self.tab_colors?.swatch(command),
            _ => None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_rows(
    items: &[Item],
    rect: Rect,
    pad: f32,
    row_height: f32,
    scale: f32,
    measure: &mut impl FnMut(&str) -> f32,
    selected: Option<usize>,
    marks: Marks<'_>,
) -> Vec<MenuRow> {
    let mut y = rect.y + pad;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let hovered = selected == Some(index);
            let height = if matches!(item, Item::Separator) {
                SEPARATOR_HEIGHT * scale
            } else {
                row_height
            };
            let row_rect = Rect {
                x: rect.x + 1.0,
                y,
                width: (rect.width - 2.0).max(0.0),
                height,
            };
            let (label, shortcut, enabled, arrow) = match item {
                Item::Entry {
                    label,
                    shortcut,
                    accelerator,
                    enabled,
                    ..
                } => (
                    Some(label.clone()),
                    hint(shortcut.as_ref(), *accelerator),
                    *enabled,
                    false,
                ),
                Item::Submenu { label, .. } => (Some(label.clone()), None, true, true),
                Item::Unavailable {
                    label, shortcut, ..
                } => (Some(label.clone()), shortcut.clone(), false, false),
                Item::Separator => (None, None, false, false),
            };
            let left = rect.x + TEXT_PADDING * scale;
            let text_x = left + swatch_room(items, scale);
            let side = SWATCH_SIDE * scale;
            let swatch = marks.swatch(item).map(|color| {
                let square = Rect {
                    x: left,
                    y: y + (height - side) / 2.0,
                    width: side,
                    height: side,
                };
                (color, square)
            });
            let icon = match item {
                Item::Entry { command, .. } => entry_icon(command),
                _ => None,
            }
            .map(|icon| {
                let square = Rect {
                    x: left,
                    y: y + (height - side) / 2.0,
                    width: side,
                    height: side,
                };
                (icon, square)
            });
            let shortcut_position = shortcut.as_ref().map(|text| {
                (
                    text.clone(),
                    (rect.x + rect.width - TEXT_PADDING * scale - measure(text)).max(text_x),
                )
            });
            let max_width = shortcut_position.as_ref().map_or(
                rect.x + rect.width - TEXT_PADDING * scale - text_x,
                |(_, x)| (x - SHORTCUT_GAP * scale - text_x).max(0.0),
            );
            let row = MenuRow {
                rect: row_rect,
                index,
                label,
                text_x,
                max_width,
                shortcut: shortcut_position,
                separator: matches!(item, Item::Separator),
                enabled,
                hovered,
                current: marks.current(item),
                swatch,
                icon,
                submenu_arrow: arrow,
                reason: match item {
                    Item::Unavailable { reason, .. } => Some(reason.clone()),
                    _ => None,
                },
            };
            y += height;
            row
        })
        .collect()
}

#[cfg(test)]
mod tests;
