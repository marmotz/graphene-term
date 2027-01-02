//! Command palette (pure, no GPU access): its entries (every action and "Insert a
//! snippet", the snippets, then the open tabs and panes), the fuzzy search over them, the keys it reacts to and the file of recently run
//! actions. `renderer::egui_layer::command_palette` draws it.
//!
//! The selected action shows what it does under its label; `F1` opens its section of
//! the user guide in the help panel.
//!
//! An entry is searched on its label and on its keywords (the description and the tags of
//! a snippet); only the label is highlighted.
//!
//! Entries are ordered by match score, then by how recently their action was run, then
//! in their default order; with an empty query, the recent actions come first. A palette
//! [`CommandPalette::grouped`] shows its empty query as titled groups instead: the recent
//! actions, then each [`PaletteGroup`].

use crate::i18n::ActionMsg;
use crate::terminal::pane::prompt_state;
use crate::theme::tab_color::TabColorChoice;
use crate::timeline::rerun;
use std::cell::Cell;
use std::cmp::Reverse;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Term, TermMode};

use crate::assistant::Action as Asked;
use crate::assistant::context as block_context;
use crate::config::{MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::easter_eggs::secrets::{self, Secret};
use crate::help::HelpTopic;
use crate::i18n::{self, Lang, Msg, UiText};
use crate::input::keybindings::{Binding, Keybindings, Launch, SWITCH_MODE_PREFIX};
use crate::input::line_edit::LineEdit;
use crate::input::platform::Platform;
use crate::input::{Action, ActionGroup};
use crate::mux::protocol::{OtherWindow, WindowId};
use crate::renderer::chrome::context_menu::export_label;
use crate::snippets::{Origin, Snippet};
use crate::terminal::PaneId;
use crate::timeline::block_actions::{self, Direction as BlockDirection, Part};
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::bookmarks::BookmarkedBlock;
use crate::timeline::compare::{comparable, markable, previous_run};
use crate::timeline::export;
use crate::timeline::structured::Detection;
use crate::timeline::view::{self, ScrollTarget};
use crate::timeline::{BlockId, Status, Timeline};
use crate::workspace::tree::{Axis, Geometry};
use crate::workspace::{RESIZE_STEP_CELLS, TitleSource, Workspace};

/// Name of the recent actions file inside the state directory.
pub const RECENT_FILE: &str = "palette-recent";
/// Most actions the recent file keeps.
pub const MAX_RECENT: usize = 256;
/// Most rows shown at once; the others are reached by scrolling.
pub const VISIBLE_ROWS: usize = 12;
/// Most entries of the recent group of a grouped palette.
pub const RECENT_SHOWN: usize = 5;

/// Widest box, in logical pixels.
pub(crate) const MAX_WIDTH: f32 = 600.0;
/// Space kept between the box and the window edges, in logical pixels.
pub(crate) const MARGIN: f32 = 16.0;
/// Top of the box, as a fraction of the window height.
pub(crate) const TOP: f32 = 0.15;
/// Space between the box edges and its content, in logical pixels.
pub(crate) const PADDING: f32 = 20.0;

/// The group of entries an entry belongs to, in display order. It gives the icon of
/// the row, and the titles of a grouped palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaletteGroup {
    /// The recently run actions, repeated above their own group. No entry belongs to
    /// it: it only heads them.
    Recent,
    /// The actions of a group; that of the tabs holds the open tabs and panes too.
    Actions(ActionGroup),
    Snippets,
    /// Layouts and profiles.
    Launch,
    /// The SSH hosts.
    Hosts,
    Modes,
    Bookmarks,
}

/// What an entry does when it is run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Action(Action),
    /// Opens a layout or a pane of a profile, or saves the window as a layout.
    Launch(Launch),
    /// Enters the mode of this name.
    Mode(String),
    /// Shows the tab of this index.
    Tab(usize),
    /// Shows the tab of this pane and focuses it.
    Pane(PaneId),
    /// Inserts the snippet of this index in the snippets the palette was opened with.
    Snippet(usize),
    /// A hidden entry, shown only when the query is its keyword.
    Secret(Secret),
    /// What the list shown at launch opens.
    Startup(StartupChoice),
    /// Selects this marked block of this pane and scrolls to it.
    Bookmark(PaneId, BlockId),
    /// Moves the active tab to this window.
    MoveTab(WindowId),
    /// Opens a shell and connects it to this SSH destination.
    Host(String, HostPlace),
}

/// Where the pane of an SSH host opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostPlace {
    NewTab,
    SplitRight,
    SplitDown,
}

/// The splits an SSH host can open in; a new tab takes the place of a refused one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostSplits {
    pub right: bool,
    pub down: bool,
}

impl HostSplits {
    /// Where `Enter` or a click with `mods` held opens a host: `Shift` splits to the
    /// right, `Alt` down.
    fn place(self, mods: ModifiersState) -> HostPlace {
        if mods.shift_key() && self.right {
            HostPlace::SplitRight
        } else if mods.alt_key() && self.down {
            HostPlace::SplitDown
        } else {
            HostPlace::NewTab
        }
    }
}

/// An entry of the list asking what to open at launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupChoice {
    LastSession,
    /// The layout of this index in the layouts the list was opened with.
    Layout(usize),
    EmptyWindow,
}

/// The entries of the list asking what to open at launch: the last session when there
/// is one, the `layouts`, then the empty window.
pub fn startup_entries(lang: Lang, session: bool, layouts: &[String]) -> Vec<Entry> {
    let entry = |choice, label, shortcut| Entry {
        command: Command::Startup(choice),
        group: PaletteGroup::Launch,
        label,
        shortcut,
        keywords: String::new(),
        description: None,
        topic: None,
    };
    let session = session.then(|| {
        let label = i18n::text(lang, &Msg::Action(ActionMsg::RestoreLastSession));
        entry(StartupChoice::LastSession, label, None)
    });
    let tag = i18n::text(lang, &Msg::Action(ActionMsg::LayoutTag)).to_string();
    let layouts = layouts.iter().enumerate().map(|(index, name)| {
        entry(
            StartupChoice::Layout(index),
            UiText::user(name.clone()),
            Some(tag.clone()),
        )
    });
    let empty = i18n::text(lang, &Msg::Action(ActionMsg::EmptyWindow));
    session
        .into_iter()
        .chain(layouts)
        .chain([entry(StartupChoice::EmptyWindow, empty, None)])
        .collect()
}

/// A line of the palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub command: Command,
    pub group: PaletteGroup,
    pub label: UiText,
    /// What is shown at the right edge: the shortcut of an action, the origin of a
    /// snippet.
    pub shortcut: Option<String>,
    /// Words the search matches besides the label, without highlighting them.
    pub keywords: String,
    /// What the entry does, shown under its label while it is selected.
    pub description: Option<UiText>,
    /// What `F1` opens the help panel on while the entry is selected.
    pub topic: Option<HelpTopic>,
}

/// What the active pane allows, read when the palette opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaneContext {
    /// A text selection or a selected block to copy.
    pub copy: bool,
    pub copy_command: bool,
    pub copy_output: bool,
    /// Two finished commands are selected.
    pub compare: bool,
    /// The target block has a previous run in the pane.
    pub compare_previous: bool,
    /// The target block is a finished command.
    pub mark_for_compare: bool,
    /// A finished block to export.
    /// Finished commands to export.
    pub export: usize,
    pub previous_block: bool,
    pub next_block: bool,
    /// A block is left to select.
    pub select_all_blocks: bool,
    /// Blocks are selected.
    pub clear_block_selection: bool,
    pub toggle_fold: bool,
    pub toggle_fold_all: bool,
    /// The target block has a command the shell can run now.
    pub rerun: bool,
    /// A dropped connection can be reconnected now.
    pub reconnect: bool,
    /// The target block can be run on each file change.
    pub watch_block: bool,
    /// A watch is on.
    pub stop_watch: bool,
    pub toggle_bookmark: bool,
    /// The target block has a structured format.
    pub structured_view: bool,
    /// The output of the targeted block can be filtered.
    pub filter: bool,
    pub name_bookmark: bool,
    pub previous_bookmark: bool,
    pub next_bookmark: bool,
    /// Some block is marked.
    pub list_bookmarks: bool,
    pub scroll_page_up: bool,
    pub scroll_page_down: bool,
    pub scroll_to_top: bool,
    pub scroll_to_bottom: bool,
    /// The history can be searched: no full-screen application is shown.
    pub search: bool,
    /// The text selection gives a pattern for a new trigger.
    pub create_trigger: bool,
    /// Something for the assistant to explain.
    pub assistant_explain: bool,
    /// A failed command for the assistant to fix.
    pub assistant_fix: bool,
}

impl PaneContext {
    /// What a pane showing `timeline` over `live` allows, `selection` being its block
    /// selection and `has_selection` whether it holds a text selection.
    pub fn read<L>(
        timeline: &Timeline,
        live: &Term<L>,
        selection: &BlockSelection,
        has_selection: bool,
    ) -> Self {
        let lines = live.screen_lines();
        let targets = block_actions::targets(timeline, selection);
        let part = |part| block_actions::joined_text(timeline, &targets, part);
        let focus = selection.focus(timeline);
        // A navigation at either end selects the focused block again, which changes
        // something only when it was not alone.
        let moves = |direction| {
            block_actions::neighbour(timeline, focus, direction)
                .is_some_and(|id| Some(id) != focus || selection.len() > 1)
        };
        let marks =
            |direction| block_actions::bookmarked_neighbour(timeline, focus, direction).is_some();
        let max_timeline = view::max_timeline_scroll(timeline, live, lines);
        let timeline_scroll = timeline.scroll.min(max_timeline);
        let (page_up, page_down) =
            match view::page_target(focus, |id| view::can_scroll(timeline, live, id, lines)) {
                ScrollTarget::Block(id) => {
                    let max = view::max_block_scroll(timeline, live, id, lines);
                    let scroll = if id == timeline.current().id {
                        timeline.current().scroll
                    } else {
                        timeline.block(id).map_or(0, |block| block.scroll)
                    };
                    // Past either end of its output moves the timeline.
                    (
                        scroll.min(max) < max || timeline_scroll < max_timeline,
                        scroll.min(max) > 0 || timeline_scroll > 0,
                    )
                }
                ScrollTarget::Timeline => (timeline_scroll < max_timeline, timeline_scroll > 0),
            };
        Self {
            assistant_explain: block_context::target(
                timeline,
                selection,
                has_selection,
                Asked::Explain,
                None,
            )
            .is_some(),
            assistant_fix: block_context::target(
                timeline,
                selection,
                has_selection,
                Asked::Fix,
                None,
            )
            .is_some(),
            copy: has_selection
                || block_actions::blocks_text(timeline, &selection.present(timeline)).is_some(),
            copy_command: part(Part::Command).is_some(),
            copy_output: part(Part::Output).is_some(),
            compare: comparable(timeline, &selection.present(timeline)),
            compare_previous: block_actions::focused_target(timeline, selection)
                .is_some_and(|id| previous_run(timeline, id).is_some()),
            mark_for_compare: block_actions::focused_target(timeline, selection)
                .is_some_and(|id| markable(timeline, id)),
            export: export::exportable_count(timeline, &targets),
            previous_block: moves(BlockDirection::Previous),
            next_block: moves(BlockDirection::Next),
            select_all_blocks: {
                let all = BlockSelection::all(timeline);
                !all.is_empty() && !all.same_blocks(selection)
            },
            clear_block_selection: !selection.present(timeline).is_empty(),
            toggle_fold: !targets.is_empty(),
            toggle_fold_all: !timeline.blocks().is_empty(),
            rerun: targets.last().is_some_and(|&id| {
                rerun::command(timeline, id, prompt_state(timeline, *live.mode())).is_ok()
            }),
            reconnect: rerun::reconnect(timeline, prompt_state(timeline, *live.mode())).is_ok(),
            watch_block: targets.last().is_some_and(|&id| {
                rerun::watchable(timeline, id, prompt_state(timeline, *live.mode())).is_ok()
            }),
            stop_watch: timeline.watch.is_some(),
            toggle_bookmark: targets
                .iter()
                .any(|id| timeline.is_bookmarkable(*id) || timeline.bookmark(*id).is_some()),
            name_bookmark: block_actions::focused_target(timeline, selection)
                .is_some_and(|id| timeline.is_bookmarkable(id)),
            structured_view: timeline
                .structured(
                    block_actions::focused_target(timeline, selection)
                        .unwrap_or(timeline.current().id),
                )
                .is_some_and(|structured| matches!(structured.detection, Detection::Found(..))),
            filter: timeline.filterable(
                block_actions::focused_target(timeline, selection).unwrap_or(timeline.current().id),
            ),
            previous_bookmark: marks(BlockDirection::Previous),
            next_bookmark: marks(BlockDirection::Next),
            list_bookmarks: !timeline.bookmarked_blocks().is_empty(),
            scroll_page_up: page_up,
            scroll_page_down: page_down,
            scroll_to_top: timeline_scroll < max_timeline,
            scroll_to_bottom: timeline_scroll > 0 || timeline.current().scroll > 0,
            search: !live.mode().contains(TermMode::ALT_SCREEN),
            // Only the pane knows the selected text.
            create_trigger: false,
        }
    }
}

/// What the window allows besides its workspace, read when the palette opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Context {
    /// The active pane's context; `None` without a pane.
    pub pane: Option<PaneContext>,
    /// The clipboard holds text to paste.
    pub paste: bool,
    pub font_size: f32,
    pub default_font_size: f32,
    /// A pane, in any tab, is not at the configured font size.
    pub any_pane_font_changed: bool,
    /// The window is the quick terminal.
    pub quick: bool,
    /// Comparison tabs, after the tabs of the workspace.
    pub comparisons: usize,
    /// One of them covers the panes.
    pub comparing: bool,
    /// The block targeted in the active pane can be compared with the marked one.
    pub compare_with_marked: bool,
    /// The assistant is on.
    pub assistant: bool,
    /// A closed tab or pane can be opened again.
    pub reopen: bool,
    /// The active tab can move to a window of its own.
    pub move_to_new_window: bool,
    /// The active tab can move to one of the other windows.
    pub move_to_window: bool,
}

/// The label of the entry of `action`, which for an export counts the selected blocks.
fn action_label(action: Action, context: &Context) -> Msg {
    match action {
        Action::ExportBlock => export_label(context.pane.unwrap_or_default().export),
        _ => action.label(),
    }
}

/// Whether `action` would do something now, in `workspace` laid out in `geometry`.
#[expect(clippy::too_many_lines, reason = "one arm per action")]
pub fn available<P>(
    action: Action,
    workspace: &Workspace<P>,
    geometry: Geometry,
    context: &Context,
) -> bool {
    let several_panes = workspace.active_tab().is_some_and(|tab| !tab.is_single());
    let pane = context.pane.unwrap_or_default();
    if context.comparing && !action.acts_while_comparing() {
        return false;
    }
    match action {
        Action::NewTab
        | Action::CloseTab
        | Action::OpenSettings
        | Action::ToggleHelp
        | Action::ShowShortcuts
        | Action::ShowWelcome
        | Action::ShowOnboarding
        | Action::Changelog
        | Action::CommandPalette
        | Action::Snippets
        | Action::NewWindow
        | Action::ToggleFullscreen
        | Action::TogglePresentationMode
        | Action::Quit
        | Action::Restart
        // The window itself says why there is nothing to show.
        | Action::OpenHistory => true,
        Action::QuitQuickTerminal => context.quick,
        Action::ReopenClosed => context.reopen,
        Action::MoveTabToNewWindow => context.move_to_new_window,
        Action::MoveTabToWindow => context.move_to_window,
        Action::ToggleAssistant => context.assistant,
        Action::AssistantExplain => context.assistant && pane.assistant_explain,
        Action::AssistantFix => context.assistant && pane.assistant_fix,
        Action::AssistantSuggest => context.assistant && context.pane.is_some(),
        Action::RenameTab => workspace.active_tab().is_some(),
        Action::TabColor(TabColorChoice::Default) => workspace
            .active_tab()
            .is_some_and(|tab| tab.color.is_some()),
        Action::TabColor(_) => workspace.active_tab().is_some(),
        Action::TabIcon(None) => workspace
            .active_tab()
            .is_some_and(|tab| tab.icon.is_some()),
        Action::TabIcon(Some(_)) => workspace.active_tab().is_some(),
        Action::NewTabGroup => workspace.active_tab().is_some(),
        Action::RemoveTabFromGroup
        | Action::RenameTabGroup
        | Action::UngroupTabs
        | Action::TabGroupColor(_) => workspace.active_tab().is_some_and(|tab| tab.group.is_some()),
        // Refused when every tab would be hidden.
        Action::CollapseTabGroup => workspace
            .active_tab()
            .and_then(|tab| tab.group)
            .is_some_and(|group| workspace.can_collapse(group)),
        Action::GoToTab(number) => {
            usize::from(number) <= workspace.tabs().len() + context.comparisons
        }
        Action::SplitRight => workspace.can_split(Axis::Horizontal, geometry),
        Action::SplitDown => workspace.can_split(Axis::Vertical, geometry),
        Action::ClosePane => workspace.active_pane_id().is_some(),
        Action::NextTab | Action::PreviousTab => {
            workspace.tabs().len() + context.comparisons > 1
        }
        // At the edge of the bar, a grouped tab still leaves its group.
        Action::MoveTabLeft => {
            workspace.active_index() > 0
                || workspace.active_tab().is_some_and(|tab| tab.group.is_some())
        }
        Action::MoveTabRight => {
            workspace.active_index() + 1 < workspace.tabs().len()
                || workspace.active_tab().is_some_and(|tab| tab.group.is_some())
        }
        Action::NextPane => workspace.next_pane().is_some(),
        Action::PreviousPane => workspace.previous_pane().is_some(),
        Action::FocusPane(direction) => workspace.neighbour(direction, geometry).is_some(),
        Action::ResizePane(direction) => {
            workspace.can_resize_active(direction, RESIZE_STEP_CELLS, geometry)
        }
        Action::ToggleZoom
        | Action::ToggleBroadcastAll
        | Action::EqualisePanes
        | Action::DetachPane => several_panes,
        Action::TogglePanePrivate | Action::ToggleTabPrivate => {
            workspace.active_pane_id().is_some()
        }
        Action::FontSizeIncrease => context.font_size < MAX_FONT_SIZE,
        Action::FontSizeDecrease => context.font_size > MIN_FONT_SIZE,
        Action::FontSizeReset => {
            context.font_size
                != context
                    .default_font_size
                    .clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
        }
        Action::FontSizeResetAll => context.any_pane_font_changed,
        Action::Paste => context.paste && context.pane.is_some(),
        Action::Copy => pane.copy,
        Action::CopyCommand => pane.copy_command,
        Action::CopyOutput => pane.copy_output,
        Action::ExportBlock => pane.export > 0,
        Action::CompareBlocks => pane.compare,
        Action::ComparePrevious => pane.compare_previous,
        Action::MarkForCompare => pane.mark_for_compare,
        Action::CompareWithMarked => context.compare_with_marked,
        Action::PreviousBlock => pane.previous_block,
        Action::NextBlock => pane.next_block,
        Action::SelectAllBlocks => pane.select_all_blocks,
        Action::ClearBlockSelection => pane.clear_block_selection,
        Action::ToggleFold => pane.toggle_fold,
        Action::ToggleFoldAll => pane.toggle_fold_all,
        Action::RerunBlock => pane.rerun,
        Action::SshReconnect => pane.reconnect,
        Action::WatchBlock => pane.watch_block,
        Action::StopWatch => pane.stop_watch,
        Action::ToggleBookmark => pane.toggle_bookmark,
        Action::ToggleStructuredView => pane.structured_view,
        Action::ToggleFilter => pane.filter,
        Action::NameBookmark => pane.name_bookmark,
        Action::PreviousBookmark => pane.previous_bookmark,
        Action::NextBookmark => pane.next_bookmark,
        Action::ListBookmarks => pane.list_bookmarks,
        Action::ScrollPageUp | Action::ScrollLineUp => pane.scroll_page_up,
        Action::ScrollPageDown | Action::ScrollLineDown => pane.scroll_page_down,
        Action::ScrollToTop => pane.scroll_to_top,
        Action::ScrollToBottom => pane.scroll_to_bottom,
        Action::OpenSearch => pane.search,
        Action::Hints => context.pane.is_some(),
        Action::CopyMode => context.pane.is_some(),
        // Keys of the mode only: they do nothing from the palette.
        Action::CopyMove(_) | Action::CopySelect(_) | Action::CopyExtend(_) => false,
        Action::CreateTrigger => pane.create_trigger,
    }
}

/// The entries of the palette in their default order: every [`Action::ALL`] that is
/// [`available`] and "Insert a snippet", then the `snippets` (see [`snippet_entries`]),
/// then each tab of `workspace`, followed by its panes when it holds several. Shortcuts
/// are read from `keybindings`.
pub fn entries<P: TitleSource>(
    workspace: &Workspace<P>,
    geometry: Geometry,
    context: &Context,
    lang: Lang,
    keybindings: &Keybindings,
    snippets: &[Snippet],
    home: Option<&Path>,
) -> Vec<Entry> {
    // The "Insert a snippet" action is not in `Action::ALL` (it has no place among the
    // groups of the settings): the palette adds it after the actions, before the snippets.
    let mut entries: Vec<Entry> = Action::ALL
        .into_iter()
        .chain([Action::Snippets])
        .filter(|&action| available(action, workspace, geometry, context))
        .map(|action| Entry {
            command: Command::Action(action),
            group: PaletteGroup::Actions(action.group()),
            label: i18n::text(lang, &action_label(action, context)),
            shortcut: keybindings.label(action),
            keywords: String::new(),
            description: Some(i18n::text(
                lang,
                &Msg::Action(ActionMsg::ActionDescription(action)),
            )),
            topic: Some(HelpTopic::Action(action)),
        })
        .collect();
    entries.extend(snippet_entries(snippets, lang, home));
    for (index, tab) in workspace.tabs().iter().enumerate() {
        let title = workspace.tab_title(index).unwrap_or_default();
        let shortcut = u8::try_from(index + 1)
            .ok()
            .and_then(|number| keybindings.label(Action::GoToTab(number)));
        entries.push(Entry {
            command: Command::Tab(index),
            group: PaletteGroup::Actions(ActionGroup::Tabs),
            label: i18n::text(
                lang,
                &Msg::Action(ActionMsg::TabEntry {
                    tab: index + 1,
                    title,
                }),
            ),
            shortcut,
            keywords: String::new(),
            description: None,
            topic: None,
        });
        if tab.is_single() {
            continue;
        }
        for (number, id) in tab.tree.leaves().into_iter().enumerate() {
            let title = workspace.pane_title(id).unwrap_or_default();
            entries.push(Entry {
                command: Command::Pane(id),
                group: PaletteGroup::Actions(ActionGroup::Tabs),
                label: i18n::text(
                    lang,
                    &Msg::Action(ActionMsg::PaneEntry {
                        tab: index + 1,
                        pane: number + 1,
                        title,
                    }),
                ),
                shortcut: None,
                keywords: String::new(),
                description: None,
                topic: None,
            });
        }
    }
    entries
}

/// The entries opening a layout or a pane of a profile, then the one saving the window
/// as a layout. The splits `allows` refuses are left out.
pub fn launch_entries(
    lang: Lang,
    keybindings: &Keybindings,
    profiles: &[String],
    layouts: &[String],
    allows: impl Fn(Action) -> bool,
) -> Vec<Entry> {
    Launch::all(profiles, layouts)
        .into_iter()
        .filter(|launch| match launch {
            Launch::SplitRight(_) => allows(Action::SplitRight),
            Launch::SplitDown(_) => allows(Action::SplitDown),
            Launch::OpenLayout(_) | Launch::NewTab(_) | Launch::SaveLayout => true,
        })
        .map(|launch| Entry {
            label: i18n::text(lang, &Binding::from(launch.clone()).label()),
            shortcut: keybindings.label(launch.clone()),
            command: Command::Launch(launch),
            group: PaletteGroup::Launch,
            keywords: String::new(),
            description: None,
            topic: None,
        })
        .collect()
}

/// The entry connecting to each of the SSH `hosts`, in their order, also found by `ssh`.
pub fn host_entries(lang: Lang, hosts: Vec<String>) -> Vec<Entry> {
    hosts
        .into_iter()
        .map(|host| host_entry(lang, host))
        .collect()
}

fn host_entry(lang: Lang, host: String) -> Entry {
    Entry {
        label: i18n::text(
            lang,
            &Msg::Action(ActionMsg::ConnectHost { host: host.clone() }),
        ),
        command: Command::Host(host, HostPlace::NewTab),
        group: PaletteGroup::Hosts,
        shortcut: None,
        keywords: "ssh".to_owned(),
        description: None,
        topic: None,
    }
}

/// The destination typed in a query `ssh <destination>`: a single word `ssh` cannot
/// read as an option, made of the characters of host names, users, ports, addresses
/// and `ssh://` URLs.
fn typed_destination(query: &str) -> Option<&str> {
    let destination = query.strip_prefix("ssh ")?.trim();
    let valid = !destination.is_empty()
        && !destination.starts_with('-')
        && destination
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.@:%+/[]-".contains(c));
    valid.then_some(destination)
}

/// The entry entering each mode, those shipped with Graphene first, with the first
/// sequence bound to it.
pub fn mode_entries(lang: Lang, keybindings: &Keybindings) -> Vec<Entry> {
    keybindings
        .modes()
        .map(|(id, mode)| Entry {
            command: Command::Mode(mode.name.clone()),
            group: PaletteGroup::Modes,
            label: i18n::text(
                lang,
                &Msg::Action(ActionMsg::EnterMode {
                    name: mode.title(lang).as_str().to_owned(),
                }),
            ),
            shortcut: keybindings.mode_label(id),
            keywords: String::new(),
            description: None,
            topic: None,
        })
        .collect()
}

/// The id of the mode `name` in the recent file, as `keybindings.toml` writes it.
fn mode_recent_id(name: &str) -> String {
    format!("{SWITCH_MODE_PREFIX}{name}")
}

/// The id of the SSH host `host` in the recent file.
fn host_recent_id(host: &str) -> String {
    format!("ssh_host:{host}")
}

/// The entry of each of `snippets`, in their order: the name as label, the description
/// and the tags as keywords, the origin at the right edge (`global`, or the folder of its
/// level with `home` shortened to `~`). `Command::Snippet` holds the index in `snippets`.
pub fn snippet_entries(snippets: &[Snippet], lang: Lang, home: Option<&Path>) -> Vec<Entry> {
    snippets
        .iter()
        .enumerate()
        .map(|(index, snippet)| {
            let origin = match &snippet.origin {
                Origin::Global => i18n::text(lang, &Msg::Action(ActionMsg::SnippetGlobal)),
                Origin::Dir(dir) => UiText::user(abbreviate(dir, home)),
            };
            let mut keywords = snippet.description.clone();
            for tag in &snippet.tags {
                if !keywords.is_empty() {
                    keywords.push(' ');
                }
                keywords.push_str(tag);
            }
            Entry {
                command: Command::Snippet(index),
                group: PaletteGroup::Snippets,
                label: UiText::user(snippet.name.clone()),
                shortcut: Some(origin.into_string()),
                keywords,
                description: (!snippet.description.is_empty())
                    .then(|| UiText::user(snippet.description.clone())),
                topic: Some(HelpTopic::Action(Action::Snippets)),
            }
        })
        .collect()
}

/// What another window is called in the menu and the list of the moves.
pub fn window_label(lang: Lang, window: &OtherWindow) -> UiText {
    let title = if window.title.is_empty() {
        i18n::text(lang, &Msg::Action(ActionMsg::UntitledWindow)).into_string()
    } else {
        window.title.clone()
    };
    i18n::text(
        lang,
        &Msg::Action(ActionMsg::MoveToOtherWindow {
            title,
            tabs: window.tabs,
        }),
    )
}

/// The entries of the list of the `windows` the active tab can move to.
pub fn window_entries(windows: &[OtherWindow], lang: Lang) -> Vec<Entry> {
    windows
        .iter()
        .map(|window| Entry {
            command: Command::MoveTab(window.window),
            group: PaletteGroup::Actions(ActionGroup::Tabs),
            label: window_label(lang, window),
            shortcut: None,
            keywords: String::new(),
            description: None,
            topic: Some(HelpTopic::Action(Action::MoveTabToWindow)),
        })
        .collect()
}

/// The entries of the list of bookmarks of pane `pane`: the name of each block, else its
/// command, with its status at the right edge. A named block shows its command while
/// selected, and is found by it.
pub fn bookmark_entries(pane: PaneId, blocks: &[BookmarkedBlock]) -> Vec<Entry> {
    blocks
        .iter()
        .map(|block| {
            let command = block.command.clone();
            let (label, description) = match &block.name {
                Some(name) => (
                    name.clone(),
                    (!command.is_empty()).then(|| UiText::user(command.clone())),
                ),
                None if command.is_empty() => (format!("#{}", block.id.0), None),
                None => (command.clone(), None),
            };
            let status = match block.status {
                Status::Success => Some("✓".to_owned()),
                Status::Failure(code) => Some(format!("✗ {code}")),
                Status::Cancelled => Some("✗".to_owned()),
                Status::Running => Some("…".to_owned()),
                Status::Unknown | Status::Empty => None,
            };
            Entry {
                command: Command::Bookmark(pane, block.id),
                group: PaletteGroup::Bookmarks,
                label: UiText::user(label),
                shortcut: status,
                keywords: command,
                description,
                topic: Some(HelpTopic::Action(Action::ListBookmarks)),
            }
        })
        .collect()
}

/// `dir` with the `home` directory at its start written `~`.
pub(crate) fn abbreviate(dir: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| dir.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => dir.display().to_string(),
    }
}

/// Between the label of an entry and its keywords in the text the query is matched on.
const KEYWORDS_SEPARATOR: char = '\u{1f}';

/// [`Match::entry`] of the secret entry, which is not in the palette's entries.
const SECRET_ENTRY: usize = usize::MAX;

/// [`Match::entry`] of the entry of the typed SSH destination, which is not in the
/// palette's entries either.
const TYPED_ENTRY: usize = usize::MAX - 1;

/// An entry matching the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Index of the entry in the palette's entries, or [`SECRET_ENTRY`] or
    /// [`TYPED_ENTRY`].
    pub entry: usize,
    /// Characters of the label matching the query, by char index, ascending.
    pub indices: Vec<usize>,
    /// The group listing the entry under its title; `None` in a flat list.
    pub section: Option<PaletteGroup>,
}

/// What a key or a click asks of the open palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Close the palette and run this command.
    Run(Command),
    /// Close the palette and open the help panel on this topic.
    Help(HelpTopic),
    /// Close the palette.
    Close,
}

/// The open palette: its query, the entries matching it, the selected one and the
/// first shown row.
pub struct CommandPalette {
    lang: Lang,
    entries: Vec<Entry>,
    /// The secret entry revealed by the query, listed first.
    secret: Option<Entry>,
    /// The entry connecting to the destination the query types, listed first.
    typed: Option<Entry>,
    /// The splits the SSH hosts can open in; `None` in a list without hosts.
    host_splits: Option<HostSplits>,
    /// Hint of the search field while it is empty.
    placeholder: Msg,
    /// Ids of the recently run actions, most recent first.
    recent: Vec<String>,
    query: LineEdit,
    /// Whether the empty query shows titled groups.
    grouped: bool,
    matches: Vec<Match>,
    /// Index of the selected match.
    selected: usize,
    /// Index of the first shown match.
    scroll: Cell<usize>,
    /// Rows the last frame drawn had room for.
    rows: Cell<usize>,
    matcher: Matcher,
}

impl CommandPalette {
    /// A palette in `lang` over `entries`, the actions of `recent` (ids, most recent
    /// first) listed first while the query is empty.
    pub fn new(lang: Lang, entries: Vec<Entry>, recent: Vec<String>) -> Self {
        let mut palette = Self {
            lang,
            entries,
            secret: None,
            typed: None,
            host_splits: None,
            placeholder: Msg::Action(ActionMsg::PalettePlaceholder),
            recent,
            query: LineEdit::default(),
            grouped: false,
            matches: Vec::new(),
            selected: 0,
            scroll: Cell::new(0),
            rows: Cell::new(VISIBLE_ROWS),
            matcher: Matcher::new(Config::DEFAULT),
        };
        palette.refilter();
        palette
    }

    /// This palette showing its empty query as titled groups: at most [`RECENT_SHOWN`]
    /// recent actions, then every entry under its group.
    pub fn grouped(mut self) -> Self {
        self.grouped = true;
        self.refilter();
        self
    }

    /// This palette offering SSH hosts: a query `ssh <destination>` connects to it, and
    /// the hosts open in the `splits`.
    pub fn with_hosts(mut self, splits: HostSplits) -> Self {
        self.host_splits = Some(splits);
        self.refilter();
        self
    }

    /// The splits of the selected entry when it is an SSH host, for the foot.
    pub fn host_hint(&self) -> Option<HostSplits> {
        let found = self.matches.get(self.selected)?;
        matches!(self.entry(found).command, Command::Host(..)).then(|| self.splits())
    }

    fn splits(&self) -> HostSplits {
        self.host_splits.unwrap_or_default()
    }

    /// This palette with `placeholder` as the hint of its search field.
    pub fn with_placeholder(mut self, placeholder: Msg) -> Self {
        self.placeholder = placeholder;
        self
    }

    /// Hint of the search field while it is empty.
    pub fn placeholder(&self) -> &Msg {
        &self.placeholder
    }

    #[cfg(test)]
    pub fn query(&self) -> &str {
        self.query.text()
    }

    /// The search field, for the view drawing it.
    pub fn field(&self) -> &LineEdit {
        &self.query
    }

    /// The entries matching the query, best first.
    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn entry(&self, found: &Match) -> &Entry {
        match (found.entry, &self.secret, &self.typed) {
            (SECRET_ENTRY, Some(secret), _) => secret,
            (TYPED_ENTRY, _, Some(typed)) => typed,
            (index, ..) => &self.entries[index],
        }
    }

    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    /// Index of the selected match.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Index of the first shown match.
    pub fn scroll(&self) -> usize {
        self.scroll.get()
    }

    /// Handles a key: `Up` / `Down` move the selection, `Enter` runs the selected entry,
    /// `F1` opens its help, `Escape` closes, and the other keys edit the query (see
    /// [`LineEdit::key`]). `None` while the palette stays open.
    pub fn key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Option<Outcome> {
        match key {
            Key::Named(NamedKey::Escape) => return Some(Outcome::Close),
            Key::Named(NamedKey::Enter) => return self.choose(self.selected, mods),
            Key::Named(NamedKey::F1) => return Some(self.help()),
            // With `Cmd` (macOS), they go to an end of the query.
            Key::Named(NamedKey::ArrowUp) if !mods.super_key() => self.move_selection(-1),
            Key::Named(NamedKey::ArrowDown) if !mods.super_key() => self.move_selection(1),
            _ => {
                if self.query.key(key, text, mods, Platform::current()) {
                    self.refilter();
                }
            }
        }
        None
    }

    /// Inserts `text` in the query (text committed by the input method) and filters
    /// again.
    pub fn insert(&mut self, text: &str) {
        self.edit(|query| query.insert(text));
    }

    /// Edits the query with `edit`, which tells whether it changed, and filters again
    /// when it did.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        if edit(&mut self.query) {
            self.refilter();
        }
    }

    /// Opens the help of the selected entry; for a tab, a pane, or without a match, the
    /// help of the palette itself.
    pub fn help(&self) -> Outcome {
        let topic = self
            .matches
            .get(self.selected)
            .and_then(|found| self.entry(found).topic.clone());
        Outcome::Help(topic.unwrap_or(HelpTopic::Action(Action::CommandPalette)))
    }

    /// Runs the match `index`, `mods` telling where an SSH host opens; `None` when there
    /// is no such match.
    pub fn choose(&self, index: usize, mods: ModifiersState) -> Option<Outcome> {
        let found = self.matches.get(index)?;
        let command = match &self.entry(found).command {
            Command::Host(host, _) => Command::Host(host.clone(), self.splits().place(mods)),
            command => command.clone(),
        };
        Some(Outcome::Run(command))
    }

    /// Records what the view drew: `rows` rows from the match `first`. A small window
    /// has room for fewer than [`VISIBLE_ROWS`], which the keys and the wheel follow.
    pub fn set_shown(&self, first: usize, rows: usize) {
        self.scroll.set(first);
        self.rows.set(rows.clamp(1, VISIBLE_ROWS));
    }

    /// Scrolls the rows by `rows`, keeping the selection on a shown row.
    pub fn scroll_by(&mut self, rows: isize) {
        let visible = self.rows.get();
        let last = self.matches.len().saturating_sub(visible);
        let scroll = self.scroll().saturating_add_signed(rows).min(last);
        self.scroll.set(scroll);
        let shown_last = (scroll + visible).min(self.matches.len());
        self.selected = self
            .selected
            .clamp(scroll, shown_last.saturating_sub(1).max(scroll));
    }

    /// Moves the selection by `delta` rows, wrapping around, and scrolls it into view.
    fn move_selection(&mut self, delta: isize) {
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        let count = count as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(count) as usize;
        if self.selected < self.scroll() {
            self.scroll.set(self.selected);
        } else if self.selected >= self.scroll() + self.rows.get() {
            self.scroll.set(self.selected + 1 - self.rows.get());
        }
    }

    /// Rank of `entry` in the recent actions, `None` when it is not one.
    fn recent_rank(&self, entry: &Entry) -> Option<usize> {
        let id = match &entry.command {
            Command::Action(action) => Binding::from(*action).id(),
            Command::Launch(launch) => launch.id(),
            Command::Mode(name) => mode_recent_id(name),
            Command::Host(host, _) => host_recent_id(host),
            _ => return None,
        };
        self.recent.iter().position(|recent| *recent == id)
    }

    /// Matches the query against every entry and selects the best one. The secret
    /// whose keyword is the query, if any, comes first, unhighlighted.
    fn refilter(&mut self) {
        let pattern = Pattern::new(
            self.query.text(),
            CaseMatching::Smart,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let mut scored = Vec::new();
        let mut chars = Vec::new();
        let mut text = String::new();
        for (index, entry) in self.entries.iter().enumerate() {
            // The label, then the keywords after a separator no query holds. Built from
            // the chars so the indices are char indices.
            let haystack = if entry.keywords.is_empty() && entry.label.is_ascii() {
                Utf32Str::Ascii(entry.label.as_bytes())
            } else {
                text.clear();
                text.push_str(&entry.label);
                if !entry.keywords.is_empty() {
                    text.push(KEYWORDS_SEPARATOR);
                    text.push_str(&entry.keywords);
                }
                chars.clear();
                chars.extend(text.chars());
                Utf32Str::Unicode(&chars)
            };
            let label_chars = entry.label.chars().count();
            let mut indices = Vec::new();
            let Some(score) = pattern.indices(haystack, &mut self.matcher, &mut indices) else {
                continue;
            };
            indices.sort_unstable();
            indices.dedup();
            // Only the label is highlighted.
            indices.retain(|&i| (i as usize) < label_chars);
            let rank = self.recent_rank(entry).unwrap_or(usize::MAX);
            let found = Match {
                entry: index,
                indices: indices.into_iter().map(|i| i as usize).collect(),
                section: None,
            };
            scored.push(((Reverse(score), rank, index), found));
        }
        scored.sort_by_key(|(key, _)| *key);
        self.typed = self
            .host_splits
            .and(typed_destination(self.query.text()))
            .map(|destination| host_entry(self.lang, destination.to_owned()));
        if let Some(typed) = &self.typed {
            // A listed host typed in full is the same entry.
            scored.retain(|(_, found)| self.entries[found.entry].command != typed.command);
        }
        let typed = self.typed.as_ref().map(|_| Match {
            entry: TYPED_ENTRY,
            indices: Vec::new(),
            section: None,
        });
        self.secret = secrets::find(self.query.text()).map(|secret| Entry {
            command: Command::Secret(secret),
            group: PaletteGroup::Actions(ActionGroup::Application),
            label: i18n::text(self.lang, &secret.label()),
            shortcut: None,
            keywords: String::new(),
            description: None,
            topic: None,
        });
        let secret = self.secret.as_ref().map(|_| Match {
            entry: SECRET_ENTRY,
            indices: Vec::new(),
            section: None,
        });
        self.matches = if self.grouped && self.query.text().is_empty() {
            self.sections(scored.into_iter().map(|(_, found)| found).collect())
        } else {
            secret
                .into_iter()
                .chain(typed)
                .chain(scored.into_iter().map(|(_, found)| found))
                .collect()
        };
        self.selected = 0;
        self.scroll.set(0);
    }

    /// The `matches` of the empty query, the recent ones first, listed by group: the
    /// recent group, then each entry under its own, in its default order.
    fn sections(&self, mut matches: Vec<Match>) -> Vec<Match> {
        let recent: Vec<Match> = matches
            .iter()
            .filter(|found| self.recent_rank(&self.entries[found.entry]).is_some())
            .take(RECENT_SHOWN)
            .map(|found| Match {
                section: Some(PaletteGroup::Recent),
                ..found.clone()
            })
            .collect();
        for found in &mut matches {
            found.section = Some(self.entries[found.entry].group);
        }
        matches.sort_by_key(|found| (found.section, found.entry));
        recent.into_iter().chain(matches).collect()
    }
}

/// `$XDG_STATE_HOME/graphene/palette-recent`, else the platform's application state folder.
pub fn recent_path() -> Option<PathBuf> {
    recent_path_from(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
}

fn recent_path_from(xdg_state_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    // The XDG spec ignores an empty or relative `XDG_STATE_HOME`.
    let xdg = xdg_state_home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let base = xdg.or_else(|| home.filter(|home| !home.is_empty()).map(default_state_base))?;
    Some(base.join("graphene").join(RECENT_FILE))
}

fn default_state_base(home: OsString) -> PathBuf {
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(home)
        .join("Library")
        .join("Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = PathBuf::from(home).join(".local").join("state");
    base
}

/// The action ids of the recent file, most recent first, at most [`MAX_RECENT`]. A
/// missing or unreadable file gives an empty list; only the latter is logged.
pub fn load_recent(file: &Path) -> Vec<String> {
    match std::fs::read_to_string(file) {
        Ok(text) => text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(MAX_RECENT)
            .map(str::to_owned)
            .collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            log::warn!("cannot read {}: {error}", file.display());
            Vec::new()
        }
    }
}

/// Writes `recent` to the recent file, one id per line, at most [`MAX_RECENT`].
pub fn save_recent(file: &Path, recent: &[String]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = String::new();
    for id in recent.iter().take(MAX_RECENT) {
        text.push_str(id);
        text.push('\n');
    }
    std::fs::write(file, text)
}

/// `recent` with `binding` moved, or added, to the front, at most [`MAX_RECENT`] long.
pub fn remember(recent: &[String], binding: impl Into<Binding>) -> Vec<String> {
    remember_id(recent, binding.into().id())
}

/// [`remember`] for the mode `name`.
pub fn remember_mode(recent: &[String], name: &str) -> Vec<String> {
    remember_id(recent, mode_recent_id(name))
}

/// [`remember`] for the SSH destination `host`.
pub fn remember_host(recent: &[String], host: &str) -> Vec<String> {
    remember_id(recent, host_recent_id(host))
}

fn remember_id(recent: &[String], id: String) -> Vec<String> {
    std::iter::once(id.clone())
        .chain(recent.iter().filter(|recent| **recent != id).cloned())
        .take(MAX_RECENT)
        .collect()
}

#[cfg(test)]
mod tests;
