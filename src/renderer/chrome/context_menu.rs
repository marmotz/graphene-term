//! Context menu contents, keyboard state and geometry (pure, no GPU access).

use winit::keyboard::{Key, NamedKey};

use super::tab_bar::UiMetrics;
use crate::assistant::Action as Asked;
use crate::i18n::{self, Lang, Msg, UiText};
use crate::input::Action;
use crate::input::keybindings::{Binding, Keybindings, Launch};
use crate::renderer::frame;
use crate::terminal::layout::Rect;
use crate::timeline::BlockId;
use crate::timeline::block_actions::Part;
use crate::timeline::structured::Format;
use crate::timeline::structured::copy::{Extract, Scope, Spot, ViewMenu};
use crate::timeline::structured::export::Target;

const PADDING: f32 = 6.0;
const ROW_PADDING: f32 = 4.0;
const TEXT_PADDING: f32 = 12.0;
const SHORTCUT_GAP: f32 = 16.0;
const ARROW_GAP: f32 = 20.0;
const SEPARATOR_HEIGHT: f32 = 9.0;

/// A command selected from the context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Action(Action),
    /// Opens a layout or a pane of a profile, or saves the window as a layout.
    Launch(Launch),
    CloseTab(usize),
    /// Opens the box renaming the tab of this index.
    RenameTab(usize),
    BlockCopy(BlockTarget, Part),
    BlockFold(BlockTarget),
    /// Marks the blocks, or removes their bookmarks.
    BlockBookmark(BlockTarget),
    /// Names the bookmark of the clicked block.
    BlockNameBookmark(BlockId),
    /// Opens or closes the structured view of the block.
    BlockStructured(BlockId),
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
    Separator,
}

/// State for the blocks targeted by a pane-menu click on a finished block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockState {
    pub target: BlockTarget,
    pub command_copyable: bool,
    pub output_copyable: bool,
    pub folded: bool,
    /// A finished command to export.
    pub exportable: bool,
    /// The clicked block is finished; the running command only has the bookmark entry.
    pub finished: bool,
    /// A target can be marked or is.
    pub bookmarkable: bool,
    /// Every target that can be marked is.
    pub bookmarked: bool,
    /// The block under the click, whatever the target.
    pub clicked: BlockId,
    /// The clicked block can be marked, hence named.
    pub nameable: bool,
    /// The format found in the output of the clicked block, and whether its structured
    /// view is open.
    pub structured: Option<(Format, bool)>,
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
    pub block: Option<BlockState>,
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
        label: i18n::text(lang, &Msg::Themes),
        entries: theme_pages(context.themes, context.theme_rows, lang),
    }
}

/// The entries of `themes`, `rows` per menu at most: when they do not all fit, the last
/// row is a "More..." submenu holding the next ones, and so on.
fn theme_pages(themes: &[String], rows: usize, lang: Lang) -> Vec<Item> {
    let entry = |theme: &String| Item::Entry {
        label: UiText::user(theme.clone()),
        shortcut: None,
        accelerator: None,
        enabled: true,
        command: Command::Theme(theme.clone()),
    };
    let rows = rows.max(2);
    if themes.len() <= rows {
        return themes.iter().map(entry).collect();
    }
    let (page, rest) = themes.split_at(rows - 1);
    let mut items = page.iter().map(entry).collect::<Vec<_>>();
    items.push(Item::Submenu {
        label: i18n::text(lang, &Msg::MoreThemes),
        entries: theme_pages(rest, rows, lang),
    });
    items
}

fn common_tail(context: &MenuContext<'_>, lang: Lang) -> Vec<Item> {
    let mut items = vec![
        Item::Separator,
        entry(
            Msg::OpenSettings,
            None,
            true,
            Command::Action(Action::OpenSettings),
            lang,
        ),
        themes(context, lang),
        entry(Msg::Quit, None, true, Command::Action(Action::Quit), lang),
    ];
    if context.quick {
        items.push(entry(
            Msg::QuitQuickTerminal,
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
            let mut items = vec![copy(Msg::CopyValue, true, Extract::Value(path.clone()))];
            if *container {
                items.push(copy(Msg::CopySubtree, true, Extract::Subtree(path.clone())));
            }
            items.push(copy(Msg::CopyPath, true, Extract::Path(path.clone())));
            items
        }
        &Spot::Cell { row, column } => {
            let mut items = Vec::new();
            if let Some(column) = column {
                items.push(copy(Msg::CopyValue, true, Extract::Cell { row, column }));
            }
            items.push(copy(Msg::CopyRow, true, Extract::Line(row)));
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
            items.push(copy(Msg::CopyAll, true, Extract::Whole(Scope::All)));
            items.extend(export(Msg::ExportData, &view.targets, Scope::All));
        }
        Some(shown) => {
            items.push(copy(
                Msg::CopyAllShown,
                !shown.is_empty(),
                Extract::Whole(Scope::Shown),
            ));
            items.push(copy(Msg::CopyAllData, true, Extract::Whole(Scope::All)));
            items.extend(export(Msg::ExportShown, shown, Scope::Shown));
            items.extend(export(Msg::ExportAllData, &view.targets, Scope::All));
        }
    }
    items.push(Item::Separator);
    items
}

/// Builds the menu for a pane, with block actions only for a finished block.
pub fn pane_menu(context: &MenuContext<'_>, keybindings: &Keybindings, lang: Lang) -> Vec<Item> {
    let mut items = Vec::new();
    if let Some((block, view)) = context.view {
        items.extend(view_entries(block, view, lang));
    }
    if let Some(block) = context.block {
        if block.finished {
            items.extend([
                entry(
                    Msg::CopyCommand,
                    None,
                    block.command_copyable,
                    Command::BlockCopy(block.target, Part::Command),
                    lang,
                ),
                entry(
                    Msg::CopyOutput,
                    None,
                    block.output_copyable,
                    Command::BlockCopy(block.target, Part::Output),
                    lang,
                ),
                entry(
                    Msg::ExportBlock,
                    keybindings.label(Action::ExportBlock),
                    block.exportable,
                    Command::BlockExport(block.target),
                    lang,
                ),
            ]);
            items.push(entry(
                if block.folded {
                    Msg::UnfoldBlock
                } else {
                    Msg::FoldBlock
                },
                None,
                true,
                Command::BlockFold(block.target),
                lang,
            ));
        }
        if let Some((format, open)) = block.structured {
            items.push(entry(
                if open {
                    Msg::ShowAsText
                } else {
                    Msg::ShowAsFormat(frame::format_name(format, lang))
                },
                keybindings.label(Action::ToggleStructuredView),
                true,
                Command::BlockStructured(block.clicked),
                lang,
            ));
        }
        items.push(entry(
            if block.bookmarked {
                Msg::RemoveBookmark
            } else {
                Msg::BookmarkBlock
            },
            keybindings.label(Action::ToggleBookmark),
            block.bookmarkable,
            Command::BlockBookmark(block.target),
            lang,
        ));
        items.push(entry(
            Msg::NameBookmark,
            keybindings.label(Action::NameBookmark),
            block.nameable,
            Command::BlockNameBookmark(block.clicked),
            lang,
        ));
        items.push(Item::Separator);
    }
    if let Some(assistant) = context.assistant {
        let ask = |label: Msg, shortcut: Option<String>, asked: Asked| {
            entry(
                label,
                shortcut,
                true,
                Command::Assistant(asked, assistant.clicked),
                lang,
            )
        };
        items.push(ask(
            Msg::AssistantExplain,
            keybindings.label(Action::AssistantExplain),
            Asked::Explain,
        ));
        if assistant.fix {
            items.push(ask(
                Msg::AssistantFix,
                keybindings.label(Action::AssistantFix),
                Asked::Fix,
            ));
        }
        items.push(ask(Msg::AssistantAskAbout, None, Asked::Ask));
        items.push(Item::Separator);
    }
    items.extend([action(
        Action::Copy,
        Msg::Copy,
        context.copyable,
        keybindings,
        lang,
    )]);
    if context.create_trigger {
        items.push(action(
            Action::CreateTrigger,
            Msg::CreateTrigger,
            true,
            keybindings,
            lang,
        ));
    }
    items.extend([
        action(Action::Paste, Msg::Paste, true, keybindings, lang),
        Item::Separator,
        action(
            Action::SplitRight,
            Msg::SplitVertical,
            true,
            keybindings,
            lang,
        ),
        action(
            Action::SplitDown,
            Msg::SplitHorizontal,
            true,
            keybindings,
            lang,
        ),
        action(
            Action::ClosePane,
            Msg::ClosePane,
            !context.last_pane,
            keybindings,
            lang,
        ),
        action(
            Action::ToggleZoom,
            if context.zoomed {
                Msg::UnzoomPane
            } else {
                Msg::ZoomPane
            },
            !context.single_pane_tab,
            keybindings,
            lang,
        ),
        Item::Separator,
        action(Action::NewTab, Msg::NewTab, true, keybindings, lang),
        action(
            Action::CloseTab,
            Msg::CloseTab,
            !context.only_tab,
            keybindings,
            lang,
        ),
    ]);
    items.extend(common_tail(context, lang));
    items
}

/// Builds a menu for a tab-bar click. The close command retains the clicked index.
pub fn tab_menu(
    index: usize,
    context: &MenuContext<'_>,
    keybindings: &Keybindings,
    lang: Lang,
) -> Vec<Item> {
    let mut items = vec![
        action(Action::NewTab, Msg::NewTab, true, keybindings, lang),
        entry(
            Msg::CloseTab,
            keybindings.label(Action::CloseTab),
            !context.only_tab,
            Command::CloseTab(index),
            lang,
        ),
        entry(
            Msg::RenameTab,
            keybindings.label(Action::RenameTab),
            true,
            Command::RenameTab(index),
            lang,
        ),
    ];
    items.extend(common_tail(context, lang));
    items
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
            Msg::DefaultProfileEntry(name.clone())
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
    let save = vec![launch(Msg::SaveAsLayout, Launch::SaveLayout)];
    let mut items = Vec::new();
    for section in [profiles, layouts, save] {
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

/// An open context menu and its current keyboard / hover selection.
#[derive(Debug, Clone)]
pub struct ContextMenu {
    pub anchor: (f32, f32),
    pub items: Vec<Item>,
    pub hovered: Option<usize>,
    /// The open submenus, outermost first.
    submenus: Vec<SubmenuState>,
    active_theme: Option<String>,
    /// The level whose selection the pointer or the arrows moved last, so its theme is
    /// previewed: opening a submenu selects its first entry without previewing it.
    preview_level: Option<usize>,
}

impl ContextMenu {
    pub fn new(anchor: (f32, f32), items: Vec<Item>) -> Self {
        Self {
            anchor,
            items,
            hovered: None,
            submenus: Vec::new(),
            active_theme: None,
            preview_level: None,
        }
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

    /// Updates hover state from pointer coordinates and the current layout.
    pub fn hover_at(&mut self, layout: &MenuLayout, x: f32, y: f32) {
        self.hover(layout.hit(x, y));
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
    pub text_y: f32,
    pub max_width: f32,
    pub shortcut: Option<(String, f32)>,
    pub separator: bool,
    pub enabled: bool,
    pub hovered: bool,
    pub active_theme: bool,
    pub submenu_arrow: bool,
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
        let active_theme = menu.active_theme.as_deref();
        let rows = layout_rows(
            &menu.items,
            rect,
            pad,
            row_height,
            scale,
            &mut measure,
            menu.hovered,
            active_theme,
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
                active_theme,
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
                    + hint(shortcut.as_ref(), *accelerator)
                        .map_or(0.0, |s| SHORTCUT_GAP * scale + measure(&s))
            }
            Item::Submenu { label, .. } => measure(label) + ARROW_GAP * scale,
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

#[allow(clippy::too_many_arguments)]
fn layout_rows(
    items: &[Item],
    rect: Rect,
    pad: f32,
    row_height: f32,
    scale: f32,
    measure: &mut impl FnMut(&str) -> f32,
    selected: Option<usize>,
    active_theme: Option<&str>,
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
                Item::Separator => (None, None, false, false),
            };
            let text_x = rect.x + TEXT_PADDING * scale;
            let text_y = y
                + (height - row_height.min(height)) / 2.0
                + ((row_height - (row_height - 2.0 * ROW_PADDING * scale).max(1.0)) / 2.0);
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
                text_y,
                max_width,
                shortcut: shortcut_position,
                separator: matches!(item, Item::Separator),
                enabled,
                hovered,
                active_theme: match item {
                    Item::Entry {
                        command: Command::Theme(name),
                        ..
                    } => active_theme == Some(name.as_str()),
                    _ => false,
                },
                submenu_arrow: arrow,
            };
            y += height;
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn context() -> MenuContext<'static> {
        MenuContext {
            copyable: true,
            create_trigger: false,
            last_pane: false,
            single_pane_tab: false,
            zoomed: false,
            only_tab: false,
            block: None,
            assistant: None,
            view: None,
            themes: Box::leak(vec!["Dark".into(), "Light".into()].into_boxed_slice()),
            theme_rows: 30,
            quick: false,
        }
    }

    #[test]
    fn only_the_menus_of_the_quick_terminal_offer_to_quit_it() {
        let menus = |quick| {
            let context = MenuContext { quick, ..context() };
            let keybindings = Keybindings::default();
            [
                pane_menu(&context, &keybindings, Lang::EnUs),
                tab_menu(0, &context, &keybindings, Lang::EnUs),
            ]
        };
        let last = |items: &[Item]| match items.last() {
            Some(Item::Entry { command, .. }) => Some(command.clone()),
            _ => None,
        };
        for items in menus(true) {
            assert_eq!(
                last(&items),
                Some(Command::Action(Action::QuitQuickTerminal))
            );
        }
        for items in menus(false) {
            assert_eq!(last(&items), Some(Command::Action(Action::Quit)));
        }
    }

    fn entry_at<'a>(items: &'a [Item], label: &str) -> &'a Item {
        items
            .iter()
            .find(|item| match item {
                Item::Entry { label: found, .. } | Item::Submenu { label: found, .. } => {
                    found == label
                }
                Item::Separator => false,
            })
            .expect("menu item")
    }

    fn width(text: &str) -> f32 {
        text.chars().count() as f32 * 8.0
    }

    const METRICS: UiMetrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };

    #[test]
    fn no_label_is_cut_when_texts_measure_fractions_of_pixels() {
        let measure = |text: &str| text.chars().count() as f32 * 7.3;
        let entry = |label: &str| Item::Entry {
            label: UiText::user(label),
            shortcut: Some("Space".to_owned()),
            accelerator: None,
            enabled: true,
            command: Command::Hint(HintAction::Check),
        };
        for label in [
            "a",
            "Check / uncheck",
            "Cocher / décocher",
            "Markieren / aufheben",
        ] {
            let menu = ContextMenu::new((0.0, 0.0), vec![entry(label)]);
            let window = Rect::from_size(800, 600);
            let layout = MenuLayout::new(&menu, window, METRICS, measure);
            assert!(layout.rows[0].max_width >= measure(label), "{label}");
        }
    }

    #[test]
    fn the_block_menu_marks_and_the_running_command_has_nothing_else() {
        let keys = Keybindings::default();
        let mut ctx = context();
        ctx.block = Some(BlockState {
            target: BlockTarget::One(BlockId(9)),
            command_copyable: true,
            output_copyable: false,
            folded: false,
            exportable: false,
            finished: false,
            bookmarkable: true,
            bookmarked: false,
            clicked: BlockId(9),
            nameable: true,
            structured: None,
        });
        let running = pane_menu(&ctx, &keys, Lang::EnUs);
        assert!(matches!(
            entry_at(&running, "Bookmark block"),
            Item::Entry {
                command: Command::BlockBookmark(BlockTarget::One(BlockId(9))),
                enabled: true,
                ..
            }
        ));
        assert!(matches!(
            entry_at(&running, "Name the bookmark"),
            Item::Entry {
                command: Command::BlockNameBookmark(BlockId(9)),
                enabled: true,
                ..
            }
        ));
        assert!(matches!(running[2], Item::Separator));
        if let Some(block) = &mut ctx.block {
            block.bookmarked = true;
        }
        let marked = pane_menu(&ctx, &keys, Lang::EnUs);
        assert!(matches!(
            entry_at(&marked, "Remove bookmark"),
            Item::Entry { enabled: true, .. }
        ));
    }

    fn labels(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .take_while(|item| **item != Item::Separator)
            .filter_map(|item| match item {
                Item::Entry { label, .. } | Item::Submenu { label, .. } => Some(label.to_string()),
                Item::Separator => None,
            })
            .collect()
    }

    fn view_items(menu: &ViewMenu) -> Vec<Item> {
        let ctx = MenuContext {
            view: Some((BlockId(9), menu)),
            ..context()
        };
        pane_menu(&ctx, &Keybindings::default(), Lang::EnUs)
    }

    #[test]
    fn a_view_menu_offers_what_the_clicked_zone_holds() {
        let mut menu = ViewMenu {
            spot: Spot::Node {
                path: vec![],
                container: true,
            },
            targets: vec![Target::Json, Target::Yaml],
            shown: None,
        };
        assert_eq!(
            labels(&view_items(&menu)),
            [
                "Copy value",
                "Copy subtree",
                "Copy path",
                "Copy all",
                "Export data"
            ]
        );
        menu.spot = Spot::Node {
            path: vec![],
            container: false,
        };
        assert_eq!(
            labels(&view_items(&menu)),
            ["Copy value", "Copy path", "Copy all", "Export data"]
        );
        menu.spot = Spot::Cell {
            row: 1,
            column: Some(0),
        };
        assert_eq!(
            labels(&view_items(&menu)),
            ["Copy value", "Copy row", "Copy all", "Export data"]
        );
        menu.spot = Spot::Cell {
            row: 1,
            column: None,
        };
        assert_eq!(
            labels(&view_items(&menu)),
            ["Copy row", "Copy all", "Export data"]
        );
        menu.spot = Spot::Other;
        let items = view_items(&menu);
        assert_eq!(labels(&items), ["Copy all", "Export data"]);
        let Some(Item::Submenu { entries, .. }) = items.get(1) else {
            panic!("the export submenu");
        };
        assert!(matches!(
            entry_at(entries, "YAML"),
            Item::Entry {
                command: Command::ViewCopy(BlockId(9), Extract::Export(Target::Yaml, Scope::All)),
                ..
            }
        ));
    }

    #[test]
    fn a_narrowed_view_menu_doubles_the_whole_output_entries() {
        let mut menu = ViewMenu {
            spot: Spot::Other,
            targets: vec![Target::Json],
            shown: Some(vec![Target::Json]),
        };
        let items = view_items(&menu);
        assert_eq!(
            labels(&items),
            [
                "Copy all: as shown",
                "Copy all: everything",
                "Export: as shown",
                "Export: everything"
            ]
        );
        // The filter keeps nothing: nothing shown to copy.
        menu.shown = Some(Vec::new());
        let items = view_items(&menu);
        assert_eq!(
            labels(&items),
            [
                "Copy all: as shown",
                "Copy all: everything",
                "Export: everything"
            ]
        );
        assert!(matches!(
            entry_at(&items, "Copy all: as shown"),
            Item::Entry { enabled: false, .. }
        ));
    }

    #[test]
    fn the_block_menu_switches_the_structured_view_of_a_detected_output() {
        let keys = Keybindings::default();
        let mut ctx = context();
        let mut block = BlockState {
            target: BlockTarget::One(BlockId(9)),
            command_copyable: true,
            output_copyable: true,
            folded: false,
            exportable: true,
            finished: true,
            bookmarkable: true,
            bookmarked: false,
            clicked: BlockId(9),
            nameable: true,
            structured: Some((Format::Json, false)),
        };
        for (structured, label) in [
            (Some((Format::Json, false)), "Show as JSON"),
            (Some((Format::Aligned, false)), "Show as Table"),
            (Some((Format::Json, true)), "Show the text"),
        ] {
            block.structured = structured;
            ctx.block = Some(block);
            let items = pane_menu(&ctx, &keys, Lang::EnUs);
            assert!(matches!(
                entry_at(&items, label),
                Item::Entry {
                    command: Command::BlockStructured(BlockId(9)),
                    enabled: true,
                    shortcut: Some(_),
                    ..
                }
            ));
        }
        block.structured = None;
        ctx.block = Some(block);
        assert!(
            !pane_menu(&ctx, &keys, Lang::EnUs)
                .iter()
                .any(|item| matches!(
                    item,
                    Item::Entry {
                        command: Command::BlockStructured(_),
                        ..
                    }
                ))
        );
    }

    #[test]
    fn pane_menu_has_context_sensitive_block_zoom_and_close_entries() {
        let keys = Keybindings::default();
        let mut ctx = context();
        let normal = pane_menu(&ctx, &keys, Lang::EnUs);
        assert!(!normal.iter().any(|item| matches!(
            item,
            Item::Entry {
                command: Command::BlockCopy(..),
                ..
            }
        )));
        assert!(matches!(
            entry_at(&normal, "Zoom the pane"),
            Item::Entry { enabled: true, .. }
        ));

        ctx.block = Some(BlockState {
            target: BlockTarget::One(BlockId(9)),
            command_copyable: false,
            output_copyable: true,
            folded: true,
            exportable: true,
            finished: true,
            bookmarkable: true,
            bookmarked: false,
            clicked: BlockId(9),
            nameable: true,
            structured: None,
        });
        ctx.last_pane = true;
        ctx.single_pane_tab = true;
        ctx.zoomed = true;
        ctx.only_tab = true;
        let items = pane_menu(&ctx, &keys, Lang::EnUs);
        assert!(matches!(
            entry_at(&items, "Copy block command"),
            Item::Entry { enabled: false, .. }
        ));
        assert!(matches!(
            entry_at(&items, "Copy block output"),
            Item::Entry { enabled: true, .. }
        ));
        assert!(matches!(
            entry_at(&items, "Unfold block"),
            Item::Entry { enabled: true, .. }
        ));
        assert!(matches!(
            entry_at(&items, "Close pane"),
            Item::Entry { enabled: false, .. }
        ));
        assert!(matches!(
            entry_at(&items, "Unzoom the pane"),
            Item::Entry { enabled: false, .. }
        ));
        assert!(matches!(
            entry_at(&items, "Close the tab"),
            Item::Entry { enabled: false, .. }
        ));
        assert!(matches!(
            entry_at(&items, "Paste"),
            Item::Entry { enabled: true, .. }
        ));
    }

    #[test]
    fn tab_menu_keeps_clicked_index_and_respects_only_tab() {
        let mut ctx = context();
        ctx.only_tab = true;
        let items = tab_menu(4, &ctx, &Keybindings::default(), Lang::EnUs);
        assert!(matches!(
            entry_at(&items, "Close the tab"),
            Item::Entry {
                enabled: false,
                command: Command::CloseTab(4),
                ..
            }
        ));
        assert!(matches!(
            entry_at(&items, "Rename the tab"),
            Item::Entry {
                enabled: true,
                shortcut: None,
                command: Command::RenameTab(4),
                ..
            }
        ));
    }

    #[test]
    fn create_a_trigger_follows_copy_only_with_a_selection() {
        let keys = Keybindings::default();
        let without = pane_menu(&context(), &keys, Lang::EnUs);
        assert!(!labels(&without).contains(&"Create a trigger".to_owned()));
        let selected = MenuContext {
            create_trigger: true,
            ..context()
        };
        let with = pane_menu(&selected, &keys, Lang::EnUs);
        let all = labels(&with);
        let copy = all.iter().position(|label| label == "Copy").unwrap();
        assert_eq!(all[copy + 1], "Create a trigger");
        assert!(matches!(
            entry_at(&with, "Create a trigger"),
            Item::Entry {
                enabled: true,
                command: Command::Action(Action::CreateTrigger),
                ..
            }
        ));
    }

    #[test]
    fn shortcut_labels_follow_rebinding() {
        let keys = Keybindings::new(&BTreeMap::from([("Ctrl+Shift+C".into(), "copy".into())]));
        let items = pane_menu(&context(), &keys, Lang::EnUs);
        assert!(matches!(entry_at(&items, "Copy"), Item::Entry {
            shortcut: Some(shortcut),
            ..
        } if shortcut == "Ctrl+Shift+C"));
    }

    #[test]
    fn keyboard_navigation_skips_disabled_entries_and_separators() {
        let items = vec![
            Item::Entry {
                label: UiText::user("disabled"),
                shortcut: None,
                accelerator: None,
                enabled: false,
                command: Command::Action(Action::Copy),
            },
            Item::Separator,
            Item::Entry {
                label: UiText::user("enabled"),
                shortcut: None,
                accelerator: None,
                enabled: true,
                command: Command::Action(Action::Paste),
            },
        ];
        let mut menu = ContextMenu::new((0.0, 0.0), items);
        assert_eq!(menu.key(&Key::Named(NamedKey::ArrowDown), None), None);
        assert_eq!(
            menu.key(&Key::Named(NamedKey::Enter), None),
            Some(Outcome::Run(Command::Action(Action::Paste)))
        );
    }

    #[test]
    fn keyboard_opens_and_closes_submenus_without_entering_them_on_navigation() {
        let mut menu = ContextMenu::new(
            (0.0, 0.0),
            vec![
                Item::Entry {
                    label: UiText::user("Copy"),
                    shortcut: None,
                    accelerator: None,
                    enabled: true,
                    command: Command::Action(Action::Copy),
                },
                Item::Submenu {
                    label: UiText::user("Themes"),
                    entries: vec![Item::Entry {
                        label: UiText::user("Night"),
                        shortcut: None,
                        accelerator: None,
                        enabled: true,
                        command: Command::Theme("Night".into()),
                    }],
                },
            ],
        );
        assert_eq!(menu.key(&Key::Named(NamedKey::ArrowDown), None), None);
        assert_eq!(menu.hovered, Some(0));
        assert_eq!(menu.depth(), 0);
        assert_eq!(menu.key(&Key::Named(NamedKey::ArrowDown), None), None);
        assert_eq!(menu.hovered, Some(1));
        assert_eq!(menu.depth(), 0);
        assert_eq!(menu.key(&Key::Named(NamedKey::ArrowRight), None), None);
        assert_eq!(menu.depth(), 1);
        assert_eq!(
            menu.key(&Key::Named(NamedKey::Escape), None),
            None,
            "first Escape closes only the submenu"
        );
        assert_eq!(menu.depth(), 0);
        assert_eq!(
            menu.key(&Key::Named(NamedKey::Escape), None),
            Some(Outcome::Close)
        );
    }

    #[test]
    fn menu_flips_and_clamps_at_window_edges_and_hit_tests() {
        let menu = ContextMenu::new(
            (98.0, 98.0),
            vec![Item::Entry {
                label: UiText::user("Copy"),
                shortcut: None,
                accelerator: None,
                enabled: true,
                command: Command::Action(Action::Copy),
            }],
        );
        let layout = MenuLayout::new(&menu, Rect::from_size(100, 100), METRICS, width);
        assert!(layout.rect.x + layout.rect.width <= 100.0);
        assert!(layout.rect.y + layout.rect.height <= 100.0);
        assert!(layout.rect.x < menu.anchor.0, "menu flips left");
        assert!(layout.rect.y < menu.anchor.1, "menu flips up");
        let row = &layout.rows[0];
        assert_eq!(
            layout.hit(row.rect.x + 1.0, row.rect.y + 1.0),
            MenuHit::Entry {
                level: MenuLevel(0),
                index: 0
            }
        );
        assert_eq!(layout.hit(-1.0, -1.0), MenuHit::Outside);
    }

    fn themes_named(count: usize) -> Vec<String> {
        (0..count)
            .map(|number| format!("theme-{number:03}"))
            .collect()
    }

    /// The theme names of a page, then the page under its "More..." row.
    fn page(items: &[Item]) -> (Vec<&str>, Option<&[Item]>) {
        let mut names = Vec::new();
        let mut more = None;
        for item in items {
            match item {
                Item::Entry {
                    command: Command::Theme(name),
                    ..
                } => names.push(name.as_str()),
                Item::Submenu { label, entries } => {
                    assert_eq!(label, "More...");
                    more = Some(entries.as_slice());
                }
                _ => panic!("unexpected row {item:?}"),
            }
        }
        (names, more)
    }

    #[test]
    fn themes_that_fit_are_listed_without_more() {
        let themes = themes_named(5);
        let items = theme_pages(&themes, 5, Lang::EnUs);
        let (names, more) = page(&items);
        assert_eq!(names.len(), 5);
        assert!(more.is_none());
    }

    #[test]
    fn themes_that_do_not_fit_continue_under_more() {
        let themes = themes_named(100);
        let items = theme_pages(&themes, 30, Lang::EnUs);
        let mut all = Vec::new();
        let mut pages = Vec::new();
        let mut current = Some(items.as_slice());
        while let Some(items) = current {
            assert!(items.len() <= 30, "a page holds 30 rows at most");
            let (names, more) = page(items);
            pages.push(names.len());
            all.extend(names);
            current = more;
        }
        // 29 themes and "More..." per full page, the rest on the last one.
        assert_eq!(pages, [29, 29, 29, 13]);
        let expected = themes.iter().map(String::as_str).collect::<Vec<_>>();
        assert_eq!(all, expected);
        assert_eq!(
            theme_pages(&themes, 30, Lang::Fr)
                .last()
                .and_then(|item| match item {
                    Item::Submenu { label, .. } => Some(label.as_str()),
                    _ => None,
                }),
            Some("Plus...")
        );
    }

    #[test]
    fn a_page_holds_as_many_rows_as_the_window_height() {
        // Rows of 20 + 2 * 4 = 28 px inside 6 px of padding.
        assert_eq!(rows_fitting(2.0 * 6.0 + 28.0 * 10.0, METRICS), 10);
        assert_eq!(rows_fitting(2.0 * 6.0 + 28.0 * 10.0 - 1.0, METRICS), 9);
        // Never fewer than a theme and "More...".
        assert_eq!(rows_fitting(10.0, METRICS), 2);
    }

    fn paged_menu(count: usize, rows: usize) -> ContextMenu {
        let themes = themes_named(count);
        ContextMenu::new(
            (10.0, 10.0),
            vec![Item::Submenu {
                label: UiText::user("Themes"),
                entries: theme_pages(&themes, rows, Lang::EnUs),
            }],
        )
    }

    fn rows_rect(rows: &[MenuRow], index: usize) -> Rect {
        rows.iter().find(|row| row.index == index).unwrap().rect
    }

    #[test]
    fn more_opens_the_next_themes_beside_it() {
        let window = Rect::from_size(800, 2 * 6 + 28 * 10);
        let mut menu = paged_menu(25, rows_fitting(window.height, METRICS));
        menu.hover(MenuHit::Entry {
            level: MenuLevel(0),
            index: 0,
        });
        let layout = MenuLayout::new(&menu, window, METRICS, width);
        assert_eq!(layout.submenus.len(), 1);
        let first = &layout.submenus[0];
        assert_eq!(first.rows.len(), 10);
        assert!(first.rect.y + first.rect.height <= window.height);

        // Pointing at "More..." (the 10th row) opens the next page beside it.
        let more = rows_rect(&first.rows, 9);
        menu.hover_at(&layout, more.x + 1.0, more.y + 1.0);
        assert_eq!(menu.depth(), 2);
        assert_eq!(menu.previewed_theme(), None);
        let layout = MenuLayout::new(&menu, window, METRICS, width);
        assert_eq!(layout.submenus.len(), 2);
        let second = &layout.submenus[1];
        assert!(second.rect.x >= first.rect.x + first.rect.width);

        // Its rows hit level 2; the pointer moving onto one previews and chooses it.
        let row = rows_rect(&second.rows, 0);
        let hit = layout.hit(row.x + 1.0, row.y + 1.0);
        assert_eq!(
            hit,
            MenuHit::Entry {
                level: MenuLevel(2),
                index: 0
            }
        );
        menu.hover(hit);
        assert_eq!(menu.depth(), 2, "the page stays open under the pointer");
        assert_eq!(menu.previewed_theme(), Some("theme-009"));
        assert_eq!(
            menu.choose(hit),
            Some(Outcome::Run(Command::Theme("theme-009".into())))
        );

        // Back on a theme of the first page: the next page closes.
        menu.hover(MenuHit::Entry {
            level: MenuLevel(1),
            index: 2,
        });
        assert_eq!(menu.depth(), 1);
        assert_eq!(menu.previewed_theme(), Some("theme-002"));
    }

    #[test]
    fn the_arrows_reach_the_next_themes() {
        let mut menu = paged_menu(5, 3);
        menu.key(&Key::Named(NamedKey::ArrowDown), None);
        menu.key(&Key::Named(NamedKey::ArrowRight), None);
        assert_eq!(menu.depth(), 1);
        // theme-000, theme-001, More...
        menu.key(&Key::Named(NamedKey::ArrowUp), None);
        assert_eq!(menu.previewed_theme(), None);
        assert_eq!(menu.key(&Key::Named(NamedKey::Enter), None), None);
        assert_eq!(menu.depth(), 2);
        menu.key(&Key::Named(NamedKey::ArrowDown), None);
        assert_eq!(menu.previewed_theme(), Some("theme-003"));
        assert_eq!(
            menu.key(&Key::Named(NamedKey::Enter), None),
            Some(Outcome::Run(Command::Theme("theme-003".into())))
        );
        // Escape closes one menu at a time.
        assert_eq!(menu.key(&Key::Named(NamedKey::Escape), None), None);
        assert_eq!(menu.depth(), 1);
        assert_eq!(menu.key(&Key::Named(NamedKey::ArrowLeft), None), None);
        assert_eq!(menu.depth(), 0);
        assert_eq!(
            menu.key(&Key::Named(NamedKey::Escape), None),
            Some(Outcome::Close)
        );
    }

    #[test]
    fn a_submenu_opens_left_when_needed() {
        let mut menu = paged_menu(3, 10);
        menu.anchor = (145.0, 20.0);
        menu.hover(MenuHit::Entry {
            level: MenuLevel(0),
            index: 0,
        });
        let layout = MenuLayout::new(&menu, Rect::from_size(150, 200), METRICS, width);
        assert!(layout.submenus[0].rect.x < layout.rect.x);
    }

    fn theme_menu() -> ContextMenu {
        let theme = |name: &str| Item::Entry {
            label: UiText::user(name),
            shortcut: None,
            accelerator: None,
            enabled: true,
            command: Command::Theme(name.into()),
        };
        ContextMenu::new(
            (0.0, 0.0),
            vec![
                entry(
                    Msg::Quit,
                    None,
                    true,
                    Command::Action(Action::Quit),
                    Lang::EnUs,
                ),
                Item::Submenu {
                    label: UiText::user("Themes"),
                    entries: vec![theme("Dark"), theme("Light")],
                },
            ],
        )
    }

    const THEMES_ROW: MenuHit = MenuHit::Entry {
        level: MenuLevel(0),
        index: 1,
    };

    fn theme_row(index: usize) -> MenuHit {
        MenuHit::Entry {
            level: MenuLevel(1),
            index,
        }
    }

    #[test]
    fn the_theme_under_the_pointer_is_previewed() {
        let mut menu = theme_menu();
        // Opening the submenu selects its first theme without previewing it.
        menu.hover(THEMES_ROW);
        assert_eq!(menu.depth(), 1);
        assert_eq!(menu.previewed_theme(), None);

        menu.hover(theme_row(1));
        assert_eq!(menu.previewed_theme(), Some("Light"));
        menu.hover(theme_row(0));
        assert_eq!(menu.previewed_theme(), Some("Dark"));
        // Blank space of the submenu keeps the last theme.
        menu.hover(MenuHit::Box);
        assert_eq!(menu.previewed_theme(), Some("Dark"));

        // Back on the main menu, or outside it: no preview.
        menu.hover(THEMES_ROW);
        assert_eq!(menu.previewed_theme(), None);
        menu.hover(theme_row(1));
        menu.hover(MenuHit::Entry {
            level: MenuLevel(0),
            index: 0,
        });
        assert_eq!(menu.previewed_theme(), None);
        menu.hover(theme_row(1));
        menu.hover(MenuHit::Outside);
        assert_eq!(menu.previewed_theme(), None);
    }

    #[test]
    fn the_theme_reached_with_the_arrows_is_previewed() {
        let mut menu = theme_menu();
        menu.key(&Key::Named(NamedKey::ArrowDown), None);
        menu.key(&Key::Named(NamedKey::ArrowDown), None);
        menu.key(&Key::Named(NamedKey::ArrowRight), None);
        assert_eq!(menu.depth(), 1);
        assert_eq!(menu.previewed_theme(), None);
        menu.key(&Key::Named(NamedKey::ArrowDown), None);
        assert_eq!(menu.previewed_theme(), Some("Light"));
        // Escape closes the submenu and ends the preview.
        menu.key(&Key::Named(NamedKey::Escape), None);
        assert_eq!(menu.previewed_theme(), None);
    }

    #[test]
    fn active_theme_is_marked_and_hits_can_be_chosen() {
        let mut menu = ContextMenu::new(
            (0.0, 0.0),
            vec![Item::Submenu {
                label: UiText::user("Themes"),
                entries: vec![Item::Entry {
                    label: UiText::user("Dark"),
                    shortcut: None,
                    accelerator: None,
                    enabled: true,
                    command: Command::Theme("Dark".into()),
                }],
            }],
        )
        .with_active_theme("Dark");
        menu.hover(MenuHit::Entry {
            level: MenuLevel(0),
            index: 0,
        });
        assert_eq!(menu.depth(), 1);
        let layout = MenuLayout::new(&menu, Rect::from_size(400, 200), METRICS, width);
        let submenu = &layout.submenus[0];
        assert!(submenu.rows[0].active_theme);
        assert_eq!(
            menu.choose(MenuHit::Entry {
                level: MenuLevel(1),
                index: 0,
            }),
            Some(Outcome::Run(Command::Theme("Dark".into())))
        );
    }

    #[test]
    fn the_new_tab_menu_lists_profiles_then_layouts_then_saving() {
        let profiles = ["home".to_owned(), "work".to_owned()];
        let layouts = ["dev".to_owned()];
        let keys = Keybindings::default();
        let commands = |items: Vec<Item>| {
            items
                .into_iter()
                .map(|item| match item {
                    Item::Entry { command, .. } => Some(command),
                    Item::Separator | Item::Submenu { .. } => None,
                })
                .collect::<Vec<_>>()
        };
        let launch = |launch| Some(Command::Launch(launch));
        let items = new_tab_menu(&profiles, Some("work"), &layouts, &keys, Lang::EnUs);
        assert!(matches!(
            &items[0],
            Item::Entry { label, .. } if label.contains("(default)")
        ));
        assert_eq!(
            commands(items),
            [
                launch(Launch::NewTab("work".into())),
                launch(Launch::NewTab("home".into())),
                None,
                launch(Launch::OpenLayout("dev".into())),
                None,
                launch(Launch::SaveLayout),
            ]
        );
        // Without any file, only saving is offered.
        let items = new_tab_menu(&[], None, &[], &keys, Lang::EnUs);
        assert_eq!(commands(items), [launch(Launch::SaveLayout)]);
    }

    fn accelerated(label: &str, accelerator: Option<char>, enabled: bool, action: Action) -> Item {
        Item::Entry {
            label: UiText::user(label),
            shortcut: None,
            accelerator,
            enabled,
            command: Command::Action(action),
        }
    }

    fn typed(menu: &mut ContextMenu, text: &str) -> Option<Outcome> {
        menu.key(&Key::Character(text.into()), Some(text))
    }

    #[test]
    fn an_accelerator_chooses_its_entry_whatever_the_case() {
        let mut menu = ContextMenu::new(
            (0.0, 0.0),
            vec![
                accelerated("Copy", Some('c'), true, Action::Copy),
                accelerated("Paste", Some('P'), true, Action::Paste),
            ],
        );
        let run = |action| Some(Outcome::Run(Command::Action(action)));
        assert_eq!(typed(&mut menu, "c"), run(Action::Copy));
        assert_eq!(typed(&mut menu, "C"), run(Action::Copy));
        assert_eq!(typed(&mut menu, "p"), run(Action::Paste));
        assert_eq!(typed(&mut menu, "x"), None);
        assert_eq!(typed(&mut menu, "cp"), None);
        assert_eq!(menu.key(&Key::Named(NamedKey::Shift), None), None);
    }

    #[test]
    fn an_accelerator_ignores_disabled_entries_and_menus_without_accelerators() {
        let mut menu = ContextMenu::new(
            (0.0, 0.0),
            vec![accelerated("Copy", Some('c'), false, Action::Copy)],
        );
        assert_eq!(typed(&mut menu, "c"), None);
        let mut menu = ContextMenu::new(
            (0.0, 0.0),
            pane_menu(&context(), &Keybindings::default(), Lang::EnUs),
        );
        assert_eq!(typed(&mut menu, "c"), None);
        assert_eq!(menu.hovered, None);
    }

    #[test]
    fn an_accelerator_acts_in_the_innermost_open_menu() {
        let mut menu = ContextMenu::new(
            (0.0, 0.0),
            vec![
                Item::Submenu {
                    label: UiText::user("more"),
                    entries: vec![accelerated("Paste", Some('v'), true, Action::Paste)],
                },
                accelerated("Copy", Some('c'), true, Action::Copy),
            ],
        );
        menu.hover(MenuHit::Entry {
            level: MenuLevel(0),
            index: 0,
        });
        assert_eq!(typed(&mut menu, "c"), None);
        assert_eq!(
            typed(&mut menu, "v"),
            Some(Outcome::Run(Command::Action(Action::Paste)))
        );
    }

    #[test]
    fn the_accelerator_is_drawn_in_the_shortcut_column() {
        let menu = ContextMenu::new(
            (0.0, 0.0),
            vec![
                accelerated("Copy the targets", Some('c'), true, Action::Copy),
                accelerated("Paste", None, true, Action::Paste),
            ],
        );
        let layout = MenuLayout::new(&menu, Rect::from_size(800, 600), METRICS, width);
        let (letter, x) = layout.rows[0].shortcut.clone().expect("accelerator");
        assert_eq!(letter, "C");
        assert!(x >= layout.rows[0].text_x + width("Copy the targets") + SHORTCUT_GAP);
        assert!(x + width(&letter) <= layout.rect.x + layout.rect.width);
        assert_eq!(layout.rows[1].shortcut, None);
    }

    #[test]
    fn the_assistant_entries_only_show_with_a_target() {
        let labels = |assistant| {
            let context = MenuContext {
                assistant,
                ..context()
            };
            pane_menu(&context, &Keybindings::default(), Lang::EnUs)
                .into_iter()
                .filter_map(|item| match item {
                    Item::Entry {
                        command: Command::Assistant(action, clicked),
                        ..
                    } => Some((action, clicked)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let clicked = Some(BlockId(3));
        assert_eq!(labels(None), []);
        assert_eq!(
            labels(Some(AssistantState {
                clicked,
                fix: false
            })),
            [(Asked::Explain, clicked), (Asked::Ask, clicked)]
        );
        assert_eq!(
            labels(Some(AssistantState { clicked, fix: true })),
            [
                (Asked::Explain, clicked),
                (Asked::Fix, clicked),
                (Asked::Ask, clicked)
            ]
        );
    }
}
