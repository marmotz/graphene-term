//! Command palette (pure, no GPU access): its entries (every action and "Insert a
//! snippet", the snippets, then the open tabs and panes), the fuzzy search over them, the keys it reacts to, where its box, rows and
//! foot sit, and the file of recently run actions.
//!
//! The selected action shows what it does under its label; `F1` opens its section of
//! the user guide in the help panel.
//!
//! An entry is searched on its label and on its keywords (the description and the tags of
//! a snippet); only the label is highlighted.
//!
//! Entries are ordered by match score, then by how recently their action was run, then
//! in their default order; with an empty query, the recent actions come first.

use crate::i18n::ActionMsg;
use std::cmp::Reverse;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Term, TermMode};

use super::tab_bar::UiMetrics;
use crate::assistant::Action as Asked;
use crate::assistant::context as block_context;
use crate::config::{MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::easter_eggs::secrets::{self, Secret};
use crate::help::HelpTopic;
use crate::i18n::{self, Lang, Msg, UiText};
use crate::input::Action;
use crate::input::keybindings::{Binding, Keybindings, Launch, SWITCH_MODE_PREFIX};
use crate::input::line_edit::{self, LineEdit};
use crate::input::platform::Platform;
use crate::mux::protocol::{OtherWindow, WindowId};
use crate::renderer::UiFont;
use crate::snippets::{Origin, Snippet};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::timeline::block_actions::{self, Direction as BlockDirection, Part};
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::bookmarks::BookmarkedBlock;
use crate::timeline::export;
use crate::timeline::structured::Detection;
use crate::timeline::view::{self, ScrollTarget};
use crate::timeline::{BlockId, Status, Timeline};
use crate::workspace::tree::{Axis, Geometry};
use crate::workspace::{RESIZE_STEP_CELLS, TitleSource, Workspace};

/// Name of the recent actions file inside the state directory.
pub const RECENT_FILE: &str = "palette-recent";
/// Most actions the recent file keeps.
pub const MAX_RECENT: usize = 128;
/// Most rows shown at once; the others are reached by scrolling.
pub const VISIBLE_ROWS: usize = 12;

/// Widest box, in logical pixels.
pub(crate) const MAX_WIDTH: f32 = 600.0;
/// Space kept between the box and the window edges, in logical pixels.
pub(crate) const MARGIN: f32 = 16.0;
/// Top of the box, as a fraction of the window height.
pub(crate) const TOP: f32 = 0.15;
/// Space between the box edges and its content, in logical pixels.
pub(crate) const PADDING: f32 = 20.0;
/// Space above and below the text of a row, in logical pixels.
pub(super) const ROW_PADDING: f32 = 4.0;
/// Space left and right of the text of a row, in logical pixels.
pub(super) const TEXT_PADDING: f32 = 12.0;
/// Space between an entry label and its shortcut, in logical pixels.
const SHORTCUT_GAP: f32 = 16.0;
/// Width of the accent bar on the left edge of the selected row, in logical pixels: the
/// width of the active pane border.
const MARKER_WIDTH: f32 = 2.0;
/// Space above and below the text of the foot, in logical pixels.
pub(super) const FOOTER_PADDING: f32 = 6.0;
/// Space left and right of the text of a key cap, in logical pixels.
const KEY_PADDING: f32 = 5.0;
/// How far a key cap reaches above and below its text, in logical pixels.
const KEY_INSET: f32 = 2.0;
/// Space between a key cap and what the key does, in logical pixels.
const KEY_GAP: f32 = 6.0;
/// The key opening the help of the selected entry.
const HELP_KEY: &str = "F1";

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
    /// A finished block to export.
    pub export: bool,
    pub previous_block: bool,
    pub next_block: bool,
    pub toggle_fold: bool,
    pub toggle_fold_all: bool,
    pub toggle_bookmark: bool,
    /// The target block has a structured format.
    pub structured_view: bool,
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
            export: export::exportable(timeline, &targets),
            previous_block: moves(BlockDirection::Previous),
            next_block: moves(BlockDirection::Next),
            toggle_fold: !targets.is_empty(),
            toggle_fold_all: !timeline.blocks().is_empty(),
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
    /// The assistant is on.
    pub assistant: bool,
    /// The settings tab is shown, outside the terminal tabs.
    pub settings: bool,
    /// A closed tab or pane can be opened again.
    pub reopen: bool,
    /// The active tab can move to a window of its own.
    pub move_to_new_window: bool,
    /// The active tab can move to one of the other windows.
    pub move_to_window: bool,
}

/// Whether `action` would do something now, in `workspace` laid out in `geometry`.
pub fn available<P>(
    action: Action,
    workspace: &Workspace<P>,
    geometry: Geometry,
    context: &Context,
) -> bool {
    let several_panes = workspace.active_tab().is_some_and(|tab| !tab.is_single());
    let pane = context.pane.unwrap_or_default();
    match action {
        Action::NewTab
        | Action::CloseTab
        | Action::OpenSettings
        | Action::ToggleHelp
        | Action::ShowShortcuts
        | Action::ShowWelcome
        | Action::Changelog
        | Action::CommandPalette
        | Action::Snippets
        | Action::NewWindow
        | Action::ToggleFullscreen
        | Action::Quit
        | Action::Restart => true,
        Action::QuitQuickTerminal => context.quick,
        Action::ReopenClosed => context.reopen,
        // The settings tab does not move.
        Action::MoveTabToNewWindow => context.move_to_new_window && !context.settings,
        Action::MoveTabToWindow => context.move_to_window && !context.settings,
        Action::ToggleAssistant => context.assistant,
        Action::AssistantExplain => context.assistant && pane.assistant_explain,
        Action::AssistantFix => context.assistant && pane.assistant_fix,
        Action::AssistantSuggest => context.assistant && context.pane.is_some(),
        Action::RenameTab => workspace.active_tab().is_some(),
        Action::GoToTab(number) => usize::from(number) <= workspace.tabs().len(),
        Action::SplitRight => workspace.can_split(Axis::Horizontal, geometry),
        Action::SplitDown => workspace.can_split(Axis::Vertical, geometry),
        Action::ClosePane => workspace.active_pane_id().is_some(),
        // From the settings tab, any terminal tab is another one.
        Action::NextTab | Action::PreviousTab => {
            workspace.tabs().len() > usize::from(!context.settings)
        }
        // The settings tab does not move.
        Action::MoveTabLeft => !context.settings && workspace.active_index() > 0,
        Action::MoveTabRight => {
            !context.settings && workspace.active_index() + 1 < workspace.tabs().len()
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
        Action::ExportBlock => pane.export,
        Action::PreviousBlock => pane.previous_block,
        Action::NextBlock => pane.next_block,
        Action::ToggleFold => pane.toggle_fold,
        Action::ToggleFoldAll => pane.toggle_fold_all,
        Action::ToggleBookmark => pane.toggle_bookmark,
        Action::ToggleStructuredView => pane.structured_view,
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
            label: i18n::text(lang, &action.label()),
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
            keywords: String::new(),
            description: None,
            topic: None,
        })
        .collect()
}

/// The entry entering each mode, those shipped with Graphene first, with the first
/// sequence bound to it.
pub fn mode_entries(lang: Lang, keybindings: &Keybindings) -> Vec<Entry> {
    keybindings
        .modes()
        .map(|(id, mode)| Entry {
            command: Command::Mode(mode.name.clone()),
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
fn abbreviate(dir: &Path, home: Option<&Path>) -> String {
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

/// An entry matching the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Index of the entry in the palette's entries, or [`SECRET_ENTRY`].
    pub entry: usize,
    /// Characters of the label matching the query, by char index, ascending.
    pub indices: Vec<usize>,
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
    /// Hint of the search field while it is empty.
    placeholder: Msg,
    /// Ids of the recently run actions, most recent first.
    recent: Vec<String>,
    query: LineEdit,
    matches: Vec<Match>,
    /// Index of the selected match.
    selected: usize,
    /// Index of the first shown match.
    scroll: usize,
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
            placeholder: Msg::Action(ActionMsg::PalettePlaceholder),
            recent,
            query: LineEdit::default(),
            matches: Vec::new(),
            selected: 0,
            scroll: 0,
            matcher: Matcher::new(Config::DEFAULT),
        };
        palette.refilter();
        palette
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

    pub fn query(&self) -> &str {
        self.query.text()
    }

    /// The entries matching the query, best first.
    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn entry(&self, found: &Match) -> &Entry {
        match (found.entry, &self.secret) {
            (SECRET_ENTRY, Some(secret)) => secret,
            (index, _) => &self.entries[index],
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
        self.scroll
    }

    /// Handles a key: `Up` / `Down` move the selection, `Enter` runs the selected entry,
    /// `F1` opens its help, `Escape` closes, and the other keys edit the query (see
    /// [`LineEdit::key`]). `None` while the palette stays open.
    pub fn key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Option<Outcome> {
        match key {
            Key::Named(NamedKey::Escape) => return Some(Outcome::Close),
            Key::Named(NamedKey::Enter) => return self.choose(self.selected),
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

    /// Runs the match `index`; `None` when there is no such match.
    pub fn choose(&self, index: usize) -> Option<Outcome> {
        let found = self.matches.get(index)?;
        Some(Outcome::Run(self.entry(found).command.clone()))
    }

    /// Scrolls the rows by `rows`, keeping the selection on a shown row.
    pub fn scroll_by(&mut self, rows: isize) {
        let last = self.matches.len().saturating_sub(VISIBLE_ROWS);
        self.scroll = self.scroll.saturating_add_signed(rows).min(last);
        let shown_last = (self.scroll + VISIBLE_ROWS).min(self.matches.len());
        self.selected = self
            .selected
            .clamp(self.scroll, shown_last.saturating_sub(1).max(self.scroll));
    }

    /// Moves the selection by `delta` rows, wrapping around, and scrolls it into view.
    fn move_selection(&mut self, delta: isize) {
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        let count = count as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(count) as usize;
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + VISIBLE_ROWS {
            self.scroll = self.selected + 1 - VISIBLE_ROWS;
        }
    }

    /// Rank of `entry` in the recent actions, `None` when it is not one.
    fn recent_rank(&self, entry: &Entry) -> Option<usize> {
        let id = match &entry.command {
            Command::Action(action) => Binding::from(*action).id(),
            Command::Launch(launch) => launch.id(),
            Command::Mode(name) => mode_recent_id(name),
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
            };
            scored.push(((Reverse(score), rank, index), found));
        }
        scored.sort_by_key(|(key, _)| *key);
        self.secret = secrets::find(self.query.text()).map(|secret| Entry {
            command: Command::Secret(secret),
            label: i18n::text(self.lang, &secret.label()),
            shortcut: None,
            keywords: String::new(),
            description: None,
            topic: None,
        });
        let secret = self.secret.as_ref().map(|_| Match {
            entry: SECRET_ENTRY,
            indices: Vec::new(),
        });
        self.matches = secret
            .into_iter()
            .chain(scored.into_iter().map(|(_, found)| found))
            .collect();
        self.selected = 0;
        self.scroll = 0;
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

fn remember_id(recent: &[String], id: String) -> Vec<String> {
    std::iter::once(id.clone())
        .chain(recent.iter().filter(|recent| **recent != id).cloned())
        .take(MAX_RECENT)
        .collect()
}

/// A piece of an entry label, drawn highlighted when it matches the query.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub x: f32,
    /// Width the piece is truncated to: the room left for the label.
    pub max_width: f32,
    pub highlighted: bool,
}

/// A shown row of the palette.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub rect: Rect,
    /// Index of the match it shows.
    pub index: usize,
    pub selected: bool,
    /// Top of its text.
    pub text_y: f32,
    pub runs: Vec<Run>,
    /// The shortcut and the left edge of its text.
    pub shortcut: Option<(String, f32)>,
    /// The line under the label of the selected row: what its entry does.
    pub description: Option<RowDescription>,
}

/// What the entry of the selected row does, on a line under its label, in the smaller
/// font of the interface ([`UiFont::Chrome`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RowDescription {
    pub text: String,
    /// Top-left corner of the text.
    pub x: f32,
    pub y: f32,
    /// Width the text is truncated to: the width of the row.
    pub max_width: f32,
}

/// The foot of the palette, under a line across the box: the `F1` key in its cap and
/// what it does, at the right edge, in the smaller font of the interface
/// ([`UiFont::Chrome`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteFooter {
    /// The line between the rows and the foot.
    pub separator: Rect,
    /// The cap of the key.
    pub key: Rect,
    pub key_text: &'static str,
    /// Left edge of the key text.
    pub key_x: f32,
    /// What the key does.
    pub label: String,
    /// Left edge of the label.
    pub label_x: f32,
    /// Top of the key text and of the label.
    pub text_y: f32,
    /// The key and its label: a click there opens the help.
    pub hit: Rect,
}

/// The palette placed in a window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteLayout {
    pub rect: Rect,
    /// The search field.
    pub input: Rect,
    /// Text of the search field: the query with the composition of the input method
    /// at its caret, from the first shown character, or a hint while both are
    /// empty.
    pub input_text: String,
    pub placeholder: bool,
    /// Byte offset in the query of the first shown character.
    pub text_start: usize,
    /// Left edge and top of the search field text.
    pub text_x: f32,
    pub input_text_y: f32,
    /// Width the search field text is truncated to.
    pub text_width: f32,
    /// The text cursor, after the composition while there is one.
    pub caret: Rect,
    /// Highlight behind the selected part of the query.
    pub selection: Option<Rect>,
    /// The line under the composition of the input method, while there is one.
    pub composition: Option<Rect>,
    pub rows: Vec<Row>,
    /// The accent bar on the left edge of the selected row, when it is shown.
    pub marker: Option<Rect>,
    pub footer: PaletteFooter,
}

/// What the mouse is over in the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteHit {
    /// The row of the match of this index.
    Row(usize),
    /// The `F1` key of the foot and its label.
    Help,
    /// The field of the query.
    Field,
    Box,
}

impl PaletteLayout {
    /// Lays `palette` out in a `window`: centered, at most [`MAX_WIDTH`] wide, its top
    /// at [`TOP`] of the height, at most [`VISIBLE_ROWS`] rows, the selected one a line
    /// of `hint_line` pixels taller when it has a description, then the foot; texts are
    /// measured by `measure` in pixels, in their font. `composition`, the text being
    /// composed by the input method, is shown at the caret of the query, over its
    /// selection, without filtering it.
    #[expect(
        clippy::too_many_lines,
        reason = "geometry of every part of the component"
    )]
    pub fn new(
        palette: &CommandPalette,
        composition: Option<&str>,
        lang: Lang,
        window: Rect,
        metrics: UiMetrics,
        hint_line: f32,
        mut measure: impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let scale = metrics.scale;
        let line = metrics.line_height;
        let (padding, row_padding, text_padding) =
            (PADDING * scale, ROW_PADDING * scale, TEXT_PADDING * scale);
        let width = (MAX_WIDTH * scale)
            .min(window.width - 2.0 * MARGIN * scale)
            .max(0.0)
            .round();
        let row_height = (line + 2.0 * row_padding).round();
        let x = (window.x + (window.width - width) / 2.0).round();
        let y = (window.y + window.height * TOP).round();
        let inner_width = (width - 2.0 * padding).max(0.0);

        let input = Rect {
            x: x + padding,
            y: y + padding,
            width: inner_width,
            height: row_height,
        };
        let text_x = input.x + text_padding;
        let text_width = (input.width - 2.0 * text_padding).max(0.0);
        let input_text_y = input.y + row_padding;
        let composition = composition.filter(|text| !text.is_empty());
        let query = &palette.query;
        // A composition takes the place of the selection, as its commit will.
        let (typed, from, to, selected) = match composition {
            Some(composition) => {
                let replaced = query.selection().unwrap_or(query.caret()..query.caret());
                let mut typed = palette.query().to_owned();
                typed.replace_range(replaced.clone(), composition);
                let end = replaced.start + composition.len();
                (typed, replaced.start, end, None)
            }
            None => (
                palette.query().to_owned(),
                query.caret(),
                query.caret(),
                query.selection(),
            ),
        };
        let placeholder = typed.is_empty();
        let mut measure_field = |text: &str| measure(UiFont::Palette, text);
        let view = line_edit::view(&typed, to, selected, text_width, &mut measure_field);
        let thickness = scale.round().max(1.0);
        let caret = Rect {
            x: (text_x + view.caret).round(),
            y: input_text_y,
            width: thickness,
            height: line,
        };
        let selection = view.selection.map(|(from, to)| {
            let x = (text_x + from).round();
            Rect {
                x,
                y: input_text_y,
                width: (text_x + to).round() - x,
                height: line,
            }
        });
        let composition = composition.map(|_| {
            let before = &typed[view.start..from.max(view.start)];
            let offset = if before.is_empty() {
                0.0
            } else {
                measure_field(before).min(text_width)
            };
            let start = (text_x + offset).round();
            Rect {
                x: start,
                y: (input_text_y + line - thickness).round(),
                width: (text_x + view.caret).round() - start,
                height: thickness,
            }
        });
        let text_start = view.start;
        let input_text = if placeholder {
            i18n::text(lang, palette.placeholder()).into()
        } else {
            typed[view.start..].to_owned()
        };

        let shown = palette
            .matches()
            .len()
            .saturating_sub(palette.scroll())
            .min(VISIBLE_ROWS);
        let rows_top = input.y + input.height + padding;
        let description_height = hint_line.round();
        let mut rows: Vec<Row> = Vec::with_capacity(shown);
        let mut rows_bottom = rows_top;
        for offset in 0..shown {
            let index = palette.scroll() + offset;
            let described = index == palette.selected()
                && palette
                    .entry(&palette.matches()[index])
                    .description
                    .is_some();
            let rect = Rect {
                x: input.x,
                y: rows_bottom,
                width: inner_width,
                height: row_height + if described { description_height } else { 0.0 },
            };
            rows_bottom += rect.height;
            rows.push(Self::row(
                palette,
                index,
                rect,
                (line, row_padding, text_padding, SHORTCUT_GAP * scale),
                &mut measure,
            ));
        }
        let marker = rows.iter().find(|row| row.selected).map(|row| Rect {
            x: row.rect.x,
            y: row.rect.y,
            width: (MARKER_WIDTH * scale).round().max(1.0),
            height: row.rect.height,
        });
        let top_height = if shown == 0 {
            input.height + 2.0 * padding
        } else {
            input.height + 3.0 * padding + (rows_bottom - rows_top)
        };
        let footer = Self::footer(
            Rect {
                x,
                y: y + top_height,
                width,
                height: 0.0,
            },
            input.x + inner_width - text_padding,
            (scale, thickness, hint_line),
            i18n::text(lang, &Msg::Action(ActionMsg::PaletteHelp)).into(),
            &mut measure,
        );
        let height = footer.hit.y + footer.hit.height - y;

        Self {
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            input,
            input_text,
            placeholder,
            text_start,
            text_x,
            input_text_y,
            text_width,
            caret,
            selection,
            composition,
            rows,
            marker,
            footer,
        }
    }

    /// The foot under `top`, a line across the box at its top edge: the `F1` key and
    /// `label`, ending at `right`.
    fn footer(
        top: Rect,
        right: f32,
        (scale, thickness, hint_line): (f32, f32, f32),
        label: String,
        measure: &mut impl FnMut(UiFont, &str) -> f32,
    ) -> PaletteFooter {
        let separator = Rect {
            height: thickness,
            ..top
        };
        let footer_top = separator.y + thickness;
        let footer_height = (hint_line + 2.0 * FOOTER_PADDING * scale).round();
        let text_y = footer_top + ((footer_height - hint_line) / 2.0).round();
        let label_x = (right - measure(UiFont::Chrome, &label)).round();
        let key_padding = (KEY_PADDING * scale).round();
        let inset = (KEY_INSET * scale).round();
        let key_width = (measure(UiFont::Chrome, HELP_KEY) + 2.0 * key_padding).round();
        let key = Rect {
            x: label_x - (KEY_GAP * scale).round() - key_width,
            y: text_y - inset,
            width: key_width,
            height: hint_line.round() + 2.0 * inset,
        };
        PaletteFooter {
            separator,
            key,
            key_text: HELP_KEY,
            key_x: key.x + key_padding,
            label,
            label_x,
            text_y,
            hit: Rect {
                x: key.x,
                y: footer_top,
                width: right - key.x,
                height: footer_height,
            },
        }
    }

    /// The row of match `index` in `rect`: its label split in matching and other
    /// pieces, its shortcut at the right edge, and when it is selected the description of
    /// its entry on a line under them.
    fn row(
        palette: &CommandPalette,
        index: usize,
        rect: Rect,
        (line, row_padding, text_padding, gap): (f32, f32, f32, f32),
        measure: &mut impl FnMut(UiFont, &str) -> f32,
    ) -> Row {
        let found = &palette.matches()[index];
        let entry = palette.entry(found);
        let text_x = rect.x + text_padding;
        let right = rect.x + rect.width - text_padding;
        let shortcut = entry.shortcut.as_ref().map(|shortcut| {
            let x = (right - measure(UiFont::Palette, shortcut)).round();
            (shortcut.clone(), x)
        });
        let label_right = shortcut.as_ref().map_or(right, |(_, x)| x - gap);
        // Pieces of consecutive characters that match, or not: (first char, text).
        let mut pieces: Vec<(usize, String, bool)> = Vec::new();
        for (i, c) in entry.label.chars().enumerate() {
            let matching = found.indices.binary_search(&i).is_ok();
            match pieces.last_mut() {
                Some((_, text, highlighted)) if *highlighted == matching => text.push(c),
                _ => pieces.push((i, c.to_string(), matching)),
            }
        }
        let runs = pieces
            .into_iter()
            .filter_map(|(start, text, highlighted)| {
                let prefix: String = entry.label.chars().take(start).collect();
                let x = (text_x + measure(UiFont::Palette, &prefix)).round();
                let max_width = label_right - x;
                (max_width > 0.0).then_some(Run {
                    text,
                    x,
                    max_width,
                    highlighted,
                })
            })
            .collect();
        let selected = index == palette.selected();
        let text_y = rect.y + row_padding;
        let description = entry
            .description
            .as_ref()
            .filter(|_| selected)
            .map(|description| RowDescription {
                text: description.as_str().to_owned(),
                x: text_x,
                y: text_y + line,
                max_width: right - text_x,
            });
        Row {
            rect,
            index,
            selected,
            text_y,
            runs,
            shortcut,
            description,
        }
    }

    /// Where the input method places its candidate window: the start of the
    /// composition while there is one, so the window stays put while typing, else the
    /// text cursor.
    pub fn ime_area(&self) -> Rect {
        match self.composition {
            Some(line) => Rect {
                x: line.x,
                ..self.caret
            },
            None => self.caret,
        }
    }

    /// The byte offset in the query that a click at the pixel `x` of the field points
    /// to, texts measured by `measure`. `None` while a text is composed: what is shown
    /// is not the query.
    pub fn caret_at(&self, x: f32, measure: impl FnMut(&str) -> f32) -> Option<usize> {
        if self.composition.is_some() {
            return None;
        }
        if self.placeholder {
            return Some(0);
        }
        let shown = line_edit::offset_at(&self.input_text, x - self.text_x, measure);
        Some(self.text_start + shown)
    }

    /// What is under the pixel (`x`, `y`): the field, a row, the help key of the foot, the rest
    /// of the box, or `None` outside of it.
    pub fn hit(&self, x: f32, y: f32) -> Option<PaletteHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        if self.footer.hit.contains(x, y) {
            return Some(PaletteHit::Help);
        }
        if self.input.contains(x, y) {
            return Some(PaletteHit::Field);
        }
        let row = self.rows.iter().find(|row| row.rect.contains(x, y));
        Some(row.map_or(PaletteHit::Box, |row| PaletteHit::Row(row.index)))
    }
}

#[cfg(test)]
mod tests;
