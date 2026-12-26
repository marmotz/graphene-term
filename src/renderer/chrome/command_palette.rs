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
pub const MAX_RECENT: usize = 64;
/// Most rows shown at once; the others are reached by scrolling.
pub const VISIBLE_ROWS: usize = 12;

/// Widest box, in logical pixels.
pub(super) const MAX_WIDTH: f32 = 600.0;
/// Space kept between the box and the window edges, in logical pixels.
pub(super) const MARGIN: f32 = 16.0;
/// Top of the box, as a fraction of the window height.
pub(super) const TOP: f32 = 0.15;
/// Space between the box edges and its content, in logical pixels.
pub(super) const PADDING: f32 = 20.0;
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
        let label = i18n::text(lang, &Msg::RestoreLastSession);
        entry(StartupChoice::LastSession, label, None)
    });
    let tag = i18n::text(lang, &Msg::LayoutTag).to_string();
    let layouts = layouts.iter().enumerate().map(|(index, name)| {
        entry(
            StartupChoice::Layout(index),
            UiText::user(name.clone()),
            Some(tag.clone()),
        )
    });
    let empty = i18n::text(lang, &Msg::EmptyWindow);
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
        | Action::Quit
        | Action::Restart => true,
        Action::QuitQuickTerminal => context.quick,
        Action::ToggleAssistant => context.assistant,
        Action::AssistantExplain => context.assistant && pane.assistant_explain,
        Action::AssistantFix => context.assistant && pane.assistant_fix,
        Action::AssistantSuggest => context.assistant && context.pane.is_some(),
        Action::RenameTab => workspace.active_tab().is_some(),
        Action::GoToTab(number) => usize::from(number) <= workspace.tabs().len(),
        Action::SplitRight => workspace.can_split(Axis::Horizontal, geometry),
        Action::SplitDown => workspace.can_split(Axis::Vertical, geometry),
        Action::ClosePane => workspace.active_pane_id().is_some(),
        Action::NextTab | Action::PreviousTab => workspace.tabs().len() > 1,
        Action::MoveTabLeft => workspace.active_index() > 0,
        Action::MoveTabRight => workspace.active_index() + 1 < workspace.tabs().len(),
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
            description: Some(i18n::text(lang, &Msg::ActionDescription(action))),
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
                &Msg::TabEntry {
                    tab: index + 1,
                    title,
                },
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
                    &Msg::PaneEntry {
                        tab: index + 1,
                        pane: number + 1,
                        title,
                    },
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
            label: i18n::text(lang, &Msg::EnterMode(mode.title(lang).as_str().to_owned())),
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
                Origin::Global => i18n::text(lang, &Msg::SnippetGlobal),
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
            placeholder: Msg::PalettePlaceholder,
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
            Key::Named(NamedKey::ArrowUp) => self.move_selection(-1),
            Key::Named(NamedKey::ArrowDown) => self.move_selection(1),
            _ => {
                if self.query.key(key, text, mods) {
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
            i18n::text(lang, &Msg::PaletteHelp).into(),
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
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::i18n::Direction;
    use crate::input::keybindings::ModeTables;
    use crate::terminal::layout::CellSize;
    use crate::timeline::BlockId;
    use crate::timeline::testing::{Session, start};
    use crate::workspace::DIVIDER_THICKNESS;

    fn entry(label: &str, action: Action) -> Entry {
        Entry {
            command: Command::Action(action),
            label: UiText::user(label),
            shortcut: None,
            keywords: String::new(),
            description: None,
            topic: None,
        }
    }

    fn labels(palette: &CommandPalette) -> Vec<&str> {
        palette
            .matches()
            .iter()
            .map(|found| palette.entry(found).label.as_str())
            .collect()
    }

    fn typed(palette: &mut CommandPalette, text: &str) {
        for c in text.chars() {
            let s = c.to_string();
            assert_eq!(
                palette.key(
                    &Key::Character(s.as_str().into()),
                    Some(&s),
                    ModifiersState::empty(),
                ),
                None
            );
        }
    }

    fn named(palette: &mut CommandPalette, key: NamedKey) -> Option<Outcome> {
        palette.key(&Key::Named(key), None, ModifiersState::empty())
    }

    #[test]
    fn fuzzy_query_keeps_the_matching_entries_best_first() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                entry("Scroll to top", Action::ScrollToTop),
                entry("Paste", Action::Paste),
                entry("Split right", Action::SplitRight),
            ],
            Vec::new(),
        );
        typed(&mut palette, "sp");
        // A contiguous match at the start of a word wins; "Paste" has no `s` before
        // a `p`.
        assert_eq!(labels(&palette), ["Split right", "Scroll to top"]);
        assert_eq!(palette.matches()[0].indices, [0, 1]);
    }

    #[test]
    fn match_indices_are_char_indices() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![entry("Égaliser à droite", Action::Copy)],
            Vec::new(),
        );
        typed(&mut palette, "ad");
        let found = &palette.matches()[0];
        let chars: Vec<char> = palette.entry(found).label.chars().collect();
        let matched: String = found.indices.iter().map(|&i| chars[i]).collect();
        // Byte offsets would point inside `É` and `à`; `a` also matches `à`.
        assert_eq!(matched, "àd");
    }

    #[test]
    fn query_case_is_smart() {
        let entries = vec![
            entry("copy output", Action::CopyOutput),
            entry("Copy", Action::Copy),
        ];
        let mut palette = CommandPalette::new(Lang::EnUs, entries.clone(), Vec::new());
        typed(&mut palette, "copy");
        assert_eq!(palette.matches().len(), 2);
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        typed(&mut palette, "Copy");
        assert_eq!(labels(&palette), ["Copy"]);
    }

    #[test]
    fn recent_actions_come_first_on_an_empty_query() {
        let palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                entry("New tab", Action::NewTab),
                entry("Split right", Action::SplitRight),
                entry("Copy", Action::Copy),
                entry("Paste", Action::Paste),
            ],
            vec![
                "paste".to_owned(),
                "split_right".to_owned(),
                "gone".to_owned(),
            ],
        );
        assert_eq!(
            labels(&palette),
            ["Paste", "Split right", "New tab", "Copy"]
        );
    }

    #[test]
    fn recent_rank_breaks_equal_scores() {
        let entries = vec![
            entry("Next tab", Action::NextTab),
            entry("Next pane", Action::NextPane),
        ];
        let mut palette = CommandPalette::new(Lang::EnUs, entries.clone(), Vec::new());
        typed(&mut palette, "next");
        assert_eq!(labels(&palette), ["Next tab", "Next pane"]);
        let mut palette = CommandPalette::new(Lang::EnUs, entries, vec!["next_pane".to_owned()]);
        typed(&mut palette, "next");
        assert_eq!(labels(&palette), ["Next pane", "Next tab"]);
    }

    #[test]
    fn keys_edit_the_query_move_and_run() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                entry("New tab", Action::NewTab),
                entry("Next tab", Action::NextTab),
                entry("Copy", Action::Copy),
            ],
            Vec::new(),
        );
        typed(&mut palette, "tx");
        assert!(palette.matches().is_empty());
        // Enter without match does nothing.
        assert_eq!(named(&mut palette, NamedKey::Enter), None);
        assert_eq!(named(&mut palette, NamedKey::Backspace), None);
        assert_eq!(palette.query(), "t");
        assert_eq!(labels(&palette), ["New tab", "Next tab"]);
        // Control characters typed with Ctrl are not text.
        assert_eq!(
            palette.key(
                &Key::Character("p".into()),
                Some("\x10"),
                ModifiersState::empty()
            ),
            None
        );
        assert_eq!(palette.query(), "t");

        named(&mut palette, NamedKey::ArrowDown);
        assert_eq!(palette.selected(), 1);
        named(&mut palette, NamedKey::ArrowDown);
        assert_eq!(palette.selected(), 0, "wraps to the first");
        named(&mut palette, NamedKey::ArrowUp);
        assert_eq!(palette.selected(), 1, "wraps to the last");
        assert_eq!(
            named(&mut palette, NamedKey::Enter),
            Some(Outcome::Run(Command::Action(Action::NextTab)))
        );
        assert_eq!(named(&mut palette, NamedKey::Escape), Some(Outcome::Close));
        // Editing the query selects the best match again.
        typed(&mut palette, "a");
        assert_eq!(palette.selected(), 0);
        assert_eq!(
            palette.choose(1),
            Some(Outcome::Run(Command::Action(Action::NextTab)))
        );
        assert_eq!(palette.choose(5), None);
    }

    #[test]
    fn selection_scrolls_past_the_visible_rows() {
        let entries = Action::ALL
            .into_iter()
            .map(|action| entry(&action.id(), action))
            .collect();
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        for _ in 0..VISIBLE_ROWS {
            named(&mut palette, NamedKey::ArrowDown);
        }
        assert_eq!((palette.selected(), palette.scroll()), (VISIBLE_ROWS, 1));
        named(&mut palette, NamedKey::ArrowUp);
        named(&mut palette, NamedKey::ArrowUp);
        assert_eq!(palette.scroll(), 1);
        // Up from the first wraps to the last, at the bottom of the shown rows.
        let mut palette = CommandPalette::new(Lang::EnUs, palette.entries.clone(), Vec::new());
        named(&mut palette, NamedKey::ArrowUp);
        let last = Action::ALL.len() - 1;
        assert_eq!(
            (palette.selected(), palette.scroll()),
            (last, last + 1 - VISIBLE_ROWS)
        );
        // Scrolling keeps the selection on a shown row.
        palette.scroll_by(-100);
        assert_eq!(palette.scroll(), 0);
        assert_eq!(palette.selected(), VISIBLE_ROWS - 1);
        palette.scroll_by(3);
        assert_eq!(palette.scroll(), 3);
    }

    #[derive(Default)]
    struct Fake(Option<String>);

    impl TitleSource for Fake {
        fn osc_title(&self) -> Option<&str> {
            self.0.as_deref()
        }
        fn current_dir(&self) -> Option<PathBuf> {
            None
        }
        fn shell_name(&self) -> Option<String> {
            None
        }
    }

    fn geometry() -> Geometry {
        Geometry {
            area: Rect::from_size(800, 600),
            cell: CellSize {
                width: 10.0,
                height: 20.0,
            },
            divider: DIVIDER_THICKNESS,
            title_bar: 0.0,
        }
    }

    fn snippet(name: &str, description: &str, tags: &[&str], origin: Origin) -> Snippet {
        Snippet {
            name: name.into(),
            command: format!("run {name}"),
            description: description.into(),
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            author: None,
            url: None,
            mail: None,
            updated: None,
            params: Vec::new(),
            origin,
        }
    }

    fn sample_snippets() -> Vec<Snippet> {
        vec![
            snippet(
                "Deploy",
                "Ship the build to production",
                &["release", "ops"],
                Origin::Dir(PathBuf::from("/home/me/dev/api")),
            ),
            snippet("Disk usage", "", &[], Origin::Global),
        ]
    }

    #[test]
    fn snippet_entries_show_their_origin_and_search_their_description_and_tags() {
        let home = PathBuf::from("/home/me");
        let found = snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].command, Command::Snippet(0));
        assert_eq!(found[0].label, "Deploy");
        assert_eq!(found[0].shortcut.as_deref(), Some("~/dev/api"));
        assert_eq!(
            found[0].keywords,
            "Ship the build to production release ops"
        );
        assert_eq!(
            found[0].description.as_deref(),
            Some("Ship the build to production")
        );
        assert_eq!(found[1].shortcut.as_deref(), Some("global"));
        assert_eq!(found[1].description, None);
        assert_eq!(
            found[1].topic,
            Some(HelpTopic::Action(Action::Snippets)),
            "F1 opens the help of the snippets"
        );
        let outside = snippet_entries(&sample_snippets(), Lang::EnUs, None);
        assert_eq!(outside[0].shortcut.as_deref(), Some("/home/me/dev/api"));
    }

    #[test]
    fn bookmark_entries_are_named_or_show_their_command_and_status() {
        let block = |id, name: Option<&str>, command: &str, status| BookmarkedBlock {
            id: BlockId(id),
            name: name.map(str::to_owned),
            command: command.to_owned(),
            status,
        };
        let entries = bookmark_entries(
            PaneId(7),
            &[
                block(3, None, "top", Status::Running),
                block(2, Some("release"), "cargo build", Status::Failure(2)),
                block(1, None, "", Status::Success),
            ],
        );
        let shown: Vec<_> = entries
            .iter()
            .map(|e| (e.label.to_string(), e.shortcut.clone().unwrap()))
            .collect();
        assert_eq!(
            shown,
            [
                ("top".to_owned(), "…".to_owned()),
                ("release".to_owned(), "✗ 2".to_owned()),
                ("#1".to_owned(), "✓".to_owned()),
            ]
        );
        assert_eq!(entries[1].command, Command::Bookmark(PaneId(7), BlockId(2)));
        // A named block is found by its command too.
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        typed(&mut palette, "cargo");
        assert_eq!(labels(&palette), ["release"]);
    }

    #[test]
    fn the_home_directory_alone_is_written_as_a_tilde() {
        let home = Path::new("/home/me");
        assert_eq!(abbreviate(home, Some(home)), "~");
        assert_eq!(
            abbreviate(Path::new("/home/meow"), Some(home)),
            "/home/meow"
        );
    }

    #[test]
    fn the_search_reaches_the_description_and_the_tags_but_highlights_the_label_only() {
        let home = PathBuf::from("/home/me");
        let entries = snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home));
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        assert_eq!(labels(&palette), ["Deploy", "Disk usage"]);

        typed(&mut palette, "production");
        assert_eq!(labels(&palette), ["Deploy"]);
        assert!(palette.matches()[0].indices.is_empty(), "no label char");

        let mut palette = CommandPalette::new(
            Lang::EnUs,
            snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home)),
            Vec::new(),
        );
        typed(&mut palette, "ops");
        assert_eq!(labels(&palette), ["Deploy"]);

        let mut palette = CommandPalette::new(
            Lang::EnUs,
            snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home)),
            Vec::new(),
        );
        typed(&mut palette, "dep");
        assert_eq!(labels(&palette)[0], "Deploy");
        assert_eq!(palette.matches()[0].indices, [0, 1, 2]);
    }

    #[test]
    fn highlighting_stays_on_the_label_with_non_ascii_text() {
        let mut snippets = sample_snippets();
        snippets[0].name = "Déployer".into();
        let entries = snippet_entries(&snippets, Lang::EnUs, None);
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        typed(&mut palette, "ops");
        assert_eq!(labels(&palette), ["Déployer"]);
        assert!(palette.matches()[0].indices.is_empty());
        typed(&mut palette, "x");
        assert!(palette.matches().is_empty());
        let entries = snippet_entries(&snippets, Lang::EnUs, None);
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        typed(&mut palette, "dép");
        assert_eq!(palette.matches()[0].indices, [0, 1, 2]);
    }

    #[test]
    fn a_snippet_is_chosen_by_its_index_and_never_remembered() {
        let entries = snippet_entries(&sample_snippets(), Lang::EnUs, None);
        let mut palette = CommandPalette::new(Lang::EnUs, entries, vec!["snippets".into()]);
        assert_eq!(
            named(&mut palette, NamedKey::Enter),
            Some(Outcome::Run(Command::Snippet(0)))
        );
        typed(&mut palette, "disk");
        assert_eq!(palette.choose(0), Some(Outcome::Run(Command::Snippet(1))));
        assert_eq!(
            palette.recent_rank(palette.entry(&palette.matches()[0])),
            None
        );
    }

    #[test]
    fn the_snippets_come_after_the_actions_and_before_the_tabs() {
        let mut ws = Workspace::new();
        let first = ws.allocate_id();
        ws.new_tab(first, Fake(Some("~/dev".into())));
        let found = entries(
            &ws,
            geometry(),
            &context(),
            Lang::EnUs,
            &Keybindings::default(),
            &sample_snippets(),
            None,
        );
        let kinds: Vec<&str> = found
            .iter()
            .map(|e| match e.command {
                Command::Action(_) | Command::Launch(_) => "action",
                Command::Mode(_) => "mode",
                Command::Snippet(_) => "snippet",
                Command::Tab(_) | Command::Pane(_) => "tab",
                Command::Secret(_) => "secret",
                Command::Startup(_) => "startup",
                Command::Bookmark(..) => "bookmark",
            })
            .collect();
        let first_snippet = kinds.iter().position(|k| *k == "snippet").expect("listed");
        assert!(kinds[..first_snippet].iter().all(|k| *k == "action"));
        assert_eq!(&kinds[first_snippet..], ["snippet", "snippet", "tab"]);
        assert_eq!(
            found[first_snippet - 1].command,
            Command::Action(Action::Snippets),
            "the entry opening the snippets ends the actions"
        );
    }

    #[test]
    fn the_snippets_palette_lists_only_them_with_its_own_hint() {
        let entries = snippet_entries(&sample_snippets(), Lang::EnUs, None);
        let palette = CommandPalette::new(Lang::EnUs, entries, Vec::new())
            .with_placeholder(Msg::SnippetsPlaceholder);
        assert_eq!(labels(&palette), ["Deploy", "Disk usage"]);
        assert_eq!(palette.placeholder(), &Msg::SnippetsPlaceholder);
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 800),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert!(layout.placeholder);
        assert_eq!(layout.input_text, "Type a snippet");
        let all = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        assert_eq!(all.placeholder(), &Msg::PalettePlaceholder);
    }

    #[test]
    fn entries_list_actions_then_tabs_and_their_panes() {
        let mut ws = Workspace::new();
        let first = ws.allocate_id();
        ws.new_tab(first, Fake(Some("~/dev".into())));
        let second = ws.allocate_id();
        ws.new_tab(second, Fake(Some("htop".into())));
        let third = ws
            .split(Axis::Horizontal, geometry(), |_| {
                Some(Fake(Some("vim".into())))
            })
            .expect("split fits");

        let entries = entries(
            &ws,
            geometry(),
            &context(),
            Lang::EnUs,
            &Keybindings::default(),
            &[],
            None,
        );
        let actions = entries
            .iter()
            .filter(|e| matches!(e.command, Command::Action(_)))
            .count();
        assert_eq!(entries.len(), actions + 4);
        assert_eq!(entries[0].label, "New tab");
        assert_eq!(entries[0].shortcut.as_deref(), Some("Ctrl+Shift+T"));
        assert_eq!(
            entries[0].description.as_deref(),
            Some("Opens a tab after the last one, with a new shell.")
        );
        assert_eq!(
            entries[0].topic,
            Some(HelpTopic::Action(Action::NewTab)),
            "an action opens its own help"
        );
        assert!(
            entries[actions..]
                .iter()
                .all(|e| e.description.is_none() && e.topic.is_none()),
            "tabs and panes have neither"
        );
        let rest: Vec<(&str, Command, Option<&str>)> = entries[actions..]
            .iter()
            .map(|e| (e.label.as_str(), e.command.clone(), e.shortcut.as_deref()))
            .collect();
        assert_eq!(
            rest,
            [
                ("Tab 1: ~/dev", Command::Tab(0), Some("Alt+1")),
                // The tab title follows its active pane, the one split off.
                ("Tab 2: vim", Command::Tab(1), Some("Alt+2")),
                ("Tab 2 > pane 1: htop", Command::Pane(second), None),
                ("Tab 2 > pane 2: vim", Command::Pane(third), None),
            ]
        );
        // Pane entries are found by their program.
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        typed(&mut palette, "htop");
        assert_eq!(palette.choose(0), Some(Outcome::Run(Command::Pane(second))));
    }

    #[test]
    fn entries_offer_to_insert_a_snippet_after_the_actions_and_before_the_snippets() {
        let ws = Workspace::<Fake>::new();
        let snippets = sample_snippets();
        let entries = entries(
            &ws,
            geometry(),
            &context(),
            Lang::EnUs,
            &Keybindings::default(),
            &snippets,
            None,
        );
        let position = entries
            .iter()
            .position(|e| e.command == Command::Action(Action::Snippets))
            .expect("the palette offers to insert a snippet");
        assert_eq!(entries[position].label, "Insert a snippet");
        assert_eq!(
            entries[position].topic,
            Some(HelpTopic::Action(Action::Snippets))
        );
        assert!(
            entries[..position]
                .iter()
                .all(|e| matches!(e.command, Command::Action(_))),
            "only actions come before it"
        );
        assert_eq!(entries[position + 1].command, Command::Snippet(0));
    }

    /// A window with a pane allowing nothing, an empty clipboard and the default
    /// font size.
    fn context() -> Context {
        Context {
            pane: Some(PaneContext::default()),
            paste: false,
            font_size: 12.0,
            default_font_size: 12.0,
            any_pane_font_changed: false,
            quick: false,
            assistant: false,
        }
    }

    fn actions<P: TitleSource>(workspace: &Workspace<P>, context: &Context) -> Vec<Action> {
        entries(
            workspace,
            geometry(),
            context,
            Lang::EnUs,
            &Keybindings::default(),
            &[],
            None,
        )
        .into_iter()
        .filter_map(|e| match e.command {
            Command::Action(action) => Some(action),
            _ => None,
        })
        .collect()
    }

    fn single_pane() -> Workspace<Fake> {
        let mut ws = Workspace::new();
        let id = ws.allocate_id();
        ws.new_tab(id, Fake(None));
        ws
    }

    #[test]
    fn a_lone_pane_with_nothing_to_act_on_offers_only_what_it_can_do() {
        assert_eq!(
            actions(&single_pane(), &context()),
            [
                Action::NewTab,
                Action::CloseTab,
                Action::RenameTab,
                Action::ClosePane,
                Action::SplitRight,
                Action::SplitDown,
                Action::Hints,
                Action::FontSizeIncrease,
                Action::FontSizeDecrease,
                Action::OpenSettings,
                Action::ToggleHelp,
                Action::ShowShortcuts,
                Action::ShowWelcome,
                Action::Changelog,
                Action::Restart,
                Action::Quit,
                Action::Snippets,
            ]
        );
    }

    #[test]
    fn only_the_quick_terminal_offers_to_quit_it() {
        let quick = Context {
            quick: true,
            ..context()
        };
        let offered = actions(&single_pane(), &quick);
        // Next to the action that only hides it.
        assert!(offered.ends_with(&[Action::Quit, Action::QuitQuickTerminal, Action::Snippets]));
        assert!(!actions(&single_pane(), &context()).contains(&Action::QuitQuickTerminal));
    }

    #[test]
    fn the_restart_action_is_filterable_without_a_shortcut_and_remembered() {
        let all = entries(
            &single_pane(),
            geometry(),
            &context(),
            Lang::EnUs,
            &Keybindings::default(),
            &[],
            None,
        );
        let restart = all
            .iter()
            .find(|e| matches!(e.command, Command::Action(Action::Restart)))
            .expect("offered");
        assert_eq!(restart.label, "Restart Graphene");
        assert_eq!(restart.shortcut, None);
        assert!(restart.description.is_some());
        let mut palette = CommandPalette::new(Lang::EnUs, all.clone(), Vec::new());
        typed(&mut palette, "restart");
        assert_eq!(labels(&palette), ["Restart Graphene"]);
        assert_eq!(
            named(&mut palette, NamedKey::Enter),
            Some(Outcome::Run(Command::Action(Action::Restart)))
        );
        assert_eq!(remember(&[], Action::Restart), ["restart"]);
        let palette = CommandPalette::new(Lang::EnUs, all, vec!["restart".to_owned()]);
        assert_eq!(labels(&palette)[0], "Restart Graphene");
    }

    #[test]
    fn the_version_log_is_offered_in_every_window() {
        for quick in [false, true] {
            let context = Context { quick, ..context() };
            assert!(actions(&single_pane(), &context).contains(&Action::Changelog));
        }
    }

    #[test]
    fn restarting_is_offered_in_every_window() {
        for quick in [false, true] {
            let context = Context { quick, ..context() };
            assert!(actions(&single_pane(), &context).contains(&Action::Restart));
        }
    }

    #[test]
    fn rename_tab_needs_a_tab() {
        assert!(available(
            Action::RenameTab,
            &single_pane(),
            geometry(),
            &context()
        ));
        assert!(!available(
            Action::RenameTab,
            &Workspace::<Fake>::new(),
            geometry(),
            &context()
        ));
    }

    #[test]
    fn tab_and_pane_actions_follow_the_workspace() {
        let mut ws = single_pane();
        let id = ws.allocate_id();
        ws.new_tab(id, Fake(None));
        ws.split(Axis::Horizontal, geometry(), |_| Some(Fake(None)))
            .expect("split fits");
        let shown = actions(&ws, &context());
        for action in [
            Action::NextTab,
            Action::PreviousTab,
            Action::NextPane,
            Action::PreviousPane,
            Action::FocusPane(Direction::Left),
            Action::ResizePane(Direction::Left),
            Action::ToggleZoom,
            Action::ToggleBroadcastAll,
            Action::EqualisePanes,
            Action::DetachPane,
        ] {
            assert!(shown.contains(&action), "{action:?} is missing");
        }
        // The active pane is the right one of a side by side split.
        for action in [
            Action::FocusPane(Direction::Right),
            Action::FocusPane(Direction::Up),
            Action::ResizePane(Direction::Down),
        ] {
            assert!(!shown.contains(&action), "{action:?} is shown");
        }
        // The right edge is the window boundary, so resizing right uses the divider
        // on the pane's opposite side.
        assert!(shown.contains(&Action::ResizePane(Direction::Right)));
        // A zoomed pane cannot be resized.
        assert!(ws.toggle_zoom());
        assert!(!actions(&ws, &context()).contains(&Action::ResizePane(Direction::Left)));
    }

    #[test]
    fn split_is_left_out_when_the_pane_is_too_small() {
        let ws = single_pane();
        let narrow = Geometry {
            area: Rect::from_size(40, 600),
            ..geometry()
        };
        assert!(!available(Action::SplitRight, &ws, narrow, &context()));
        assert!(available(Action::SplitDown, &ws, narrow, &context()));
    }

    #[test]
    fn font_size_actions_stop_at_their_limits() {
        let ws = single_pane();
        let at = |font_size| Context {
            font_size,
            ..context()
        };
        let shown = actions(&ws, &at(MAX_FONT_SIZE));
        assert!(!shown.contains(&Action::FontSizeIncrease));
        assert!(shown.contains(&Action::FontSizeDecrease));
        assert!(shown.contains(&Action::FontSizeReset));
        let shown = actions(&ws, &at(MIN_FONT_SIZE));
        assert!(shown.contains(&Action::FontSizeIncrease));
        assert!(!shown.contains(&Action::FontSizeDecrease));
    }

    #[test]
    fn reset_all_font_sizes_is_shown_when_a_pane_was_resized() {
        let ws = single_pane();
        assert!(!actions(&ws, &context()).contains(&Action::FontSizeResetAll));
        let resized = Context {
            any_pane_font_changed: true,
            ..context()
        };
        assert!(actions(&ws, &resized).contains(&Action::FontSizeResetAll));
    }

    #[test]
    fn pane_and_clipboard_actions_follow_the_context() {
        let ws = single_pane();
        let everything = PaneContext {
            assistant_explain: true,
            assistant_fix: true,
            copy: true,
            copy_command: true,
            copy_output: true,
            export: true,
            previous_block: true,
            next_block: true,
            toggle_fold: true,
            toggle_fold_all: true,
            toggle_bookmark: true,
            structured_view: true,
            name_bookmark: true,
            previous_bookmark: true,
            next_bookmark: true,
            list_bookmarks: true,
            scroll_page_up: true,
            scroll_page_down: true,
            scroll_to_top: true,
            scroll_to_bottom: true,
            search: true,
            create_trigger: true,
        };
        let full = Context {
            pane: Some(everything),
            paste: true,
            assistant: true,
            ..context()
        };
        let shown = actions(&ws, &full);
        for action in Action::ALL {
            let expected = !matches!(
                action,
                Action::NextTab
                    | Action::PreviousTab
                    | Action::MoveTabLeft
                    | Action::MoveTabRight
                    | Action::NextPane
                    | Action::PreviousPane
                    | Action::FocusPane(_)
                    | Action::ResizePane(_)
                    | Action::ToggleZoom
                    | Action::ToggleBroadcastAll
                    | Action::EqualisePanes
                    | Action::DetachPane
                    | Action::FontSizeReset
                    | Action::FontSizeResetAll
                    | Action::QuitQuickTerminal
            );
            assert_eq!(shown.contains(&action), expected, "{action:?}");
        }
        // Without a pane, there is nothing to paste into.
        let off = Context {
            assistant: false,
            ..full
        };
        assert!(!available(Action::ToggleAssistant, &ws, geometry(), &off));
        let no_pane = Context { pane: None, ..full };
        assert!(!available(Action::Paste, &ws, geometry(), &no_pane));
    }

    #[test]
    fn creating_a_trigger_needs_a_text_selection() {
        let ws = single_pane();
        for create_trigger in [false, true] {
            let context = Context {
                pane: Some(PaneContext {
                    create_trigger,
                    ..PaneContext::default()
                }),
                ..context()
            };
            let shown = actions(&ws, &context).contains(&Action::CreateTrigger);
            assert_eq!(shown, create_trigger);
        }
    }

    #[test]
    fn pane_context_of_an_empty_session_allows_the_search_and_the_navigation() {
        let session = Session::new(1000);
        // A navigation selects the current block, the only one.
        let search = PaneContext {
            search: true,
            previous_block: true,
            next_block: true,
            ..PaneContext::default()
        };
        let context = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        );
        assert_eq!(context, search);
        let context = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            true,
        );
        assert_eq!(
            context,
            PaneContext {
                assistant_explain: true,
                copy: true,
                ..search
            }
        );
        // Once selected, it stays selected either way.
        let current = Some(session.timeline.current().id);
        let context = PaneContext::read(
            &session.timeline,
            &session.term,
            &current.map_or_else(BlockSelection::default, BlockSelection::single),
            false,
        );
        assert!(!context.previous_block && !context.next_block);
    }

    #[test]
    fn pane_context_has_no_search_on_the_alternate_screen() {
        let mut session = Session::new(1000);
        session.feed("\x1b[?1049h");
        let pane = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        );
        assert!(!pane.search);
        let full = Context {
            pane: Some(pane),
            ..context()
        };
        assert!(!available(
            Action::OpenSearch,
            &single_pane(),
            geometry(),
            &full
        ));
    }

    #[test]
    fn pane_context_follows_the_blocks_and_the_selected_one() {
        let mut session = Session::sized(20, 10, 1000);
        session.command("one", &["1"], 0);
        session.command("two", &["2"], 0);
        session.feed("$ ");
        let (timeline, term) = (&session.timeline, &session.term);
        let first = timeline.blocks()[0].id;
        let last = timeline.blocks()[1].id;

        let none = PaneContext::read(timeline, term, &BlockSelection::default(), false);
        assert!(!none.copy);
        assert!(none.copy_command && none.copy_output);
        assert!(none.toggle_fold && none.toggle_fold_all);
        // Without a selected block, a navigation selects the last one.
        assert!(none.previous_block && none.next_block);

        let on_last = PaneContext::read(timeline, term, &BlockSelection::single(last), false);
        assert!(on_last.copy);
        // The current block comes after the last finished one.
        assert!(on_last.previous_block && on_last.next_block);
        let on_first = PaneContext::read(timeline, term, &BlockSelection::single(first), false);
        assert!(!on_first.previous_block && on_first.next_block);
        let current = timeline.current().id;
        let on_current = PaneContext::read(timeline, term, &BlockSelection::single(current), false);
        assert!(on_current.previous_block && !on_current.next_block);
        // At the prompt, the current block has nothing to copy but folds.
        assert!(!on_current.copy_command && !on_current.copy_output);
        assert!(on_current.toggle_fold);
        assert!(!on_current.previous_bookmark && !on_current.next_bookmark);
    }

    #[test]
    fn pane_context_offers_the_bookmark_actions_that_have_an_effect() {
        let mut session = Session::sized(20, 10, 1000);
        session.command("one", &["1"], 0);
        session.command("two", &["2"], 0);
        session.feed("$ ");
        let (first, current) = (BlockId(0), session.timeline.current().id);
        let read = |session: &Session, selection: &BlockSelection| {
            PaneContext::read(&session.timeline, &session.term, selection, false)
        };
        let none = read(&session, &BlockSelection::default());
        assert!(none.name_bookmark);
        assert!(none.toggle_bookmark && !none.previous_bookmark && !none.next_bookmark);
        session.timeline.add_bookmark(first);
        let marked = read(&session, &BlockSelection::default());
        assert!(marked.previous_bookmark && !marked.next_bookmark);
        assert!(!none.list_bookmarks && marked.list_bookmarks);
        let on_first = read(&session, &BlockSelection::single(first));
        assert!(!on_first.previous_bookmark && !on_first.next_bookmark);
        // The prompt cannot be marked.
        assert!(!read(&session, &BlockSelection::single(current)).toggle_bookmark);
        assert!(!read(&session, &BlockSelection::single(current)).name_bookmark);
    }

    #[test]
    fn pane_context_copies_the_command_of_a_selected_running_block() {
        let mut session = Session::sized(20, 10, 1000);
        session.command("one", &["1"], 0);
        session.feed(&format!("$ make\r\n{}building\r\n", start("make")));
        let (timeline, term) = (&session.timeline, &session.term);
        let current = timeline.current().id;
        let running = PaneContext::read(timeline, term, &BlockSelection::single(current), false);
        assert!(running.copy_command && !running.copy_output);
        assert!(running.toggle_fold);
    }

    #[test]
    fn pane_context_scrolls_only_where_there_is_room() {
        let mut session = Session::sized(20, 5, 1000);
        for name in ["a", "b", "c", "d", "e", "f"] {
            session.command(name, &["1", "2", "3"], 0);
        }
        session.feed("$ ");
        let at_rest = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        );
        assert!(at_rest.scroll_page_up && at_rest.scroll_to_top);
        assert!(!at_rest.scroll_page_down && !at_rest.scroll_to_bottom);

        session.timeline.scroll = 2;
        let scrolled = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        );
        assert!(scrolled.scroll_page_up && scrolled.scroll_to_top);
        assert!(scrolled.scroll_page_down && scrolled.scroll_to_bottom);

        session.timeline.scroll = usize::MAX;
        let at_top = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        );
        assert!(!at_top.scroll_page_up && !at_top.scroll_to_top);
        assert!(at_top.scroll_page_down && at_top.scroll_to_bottom);
    }

    #[test]
    fn pane_context_reads_several_selected_blocks() {
        let mut session = Session::sized(20, 10, 1000);
        session.command("a", &[], 0);
        session.command("b", &["2"], 0);
        session.command("c", &[], 0);
        session.feed("$ ");
        let mut selection = BlockSelection::default();
        for id in [0, 1] {
            selection.press(&session.timeline, BlockId(id), false, true);
        }
        let context = PaneContext::read(&session.timeline, &session.term, &selection, false);
        // One of the two has an output; the navigation goes back to one block.
        assert!(context.copy && context.copy_command && context.copy_output);
        assert!(context.previous_block && context.next_block);
    }

    #[test]
    fn pane_context_pages_through_a_selected_block_cut_by_its_cap() {
        let mut session = Session::sized(20, 5, 1000);
        let output: Vec<String> = (0..20).map(|n| n.to_string()).collect();
        let output: Vec<&str> = output.iter().map(String::as_str).collect();
        session.command("long", &output, 0);
        session.feed("$ ");
        let id = session.timeline.blocks()[0].id;
        assert!(view::can_scroll(&session.timeline, &session.term, id, 5));

        let at_bottom = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::single(id),
            false,
        );
        assert!(at_bottom.scroll_page_up);
        assert!(!at_bottom.scroll_page_down);

        session
            .timeline
            .block_mut(id)
            .expect("finished block")
            .scroll = usize::MAX;
        // At the top of the output, a page up still moves the history.
        let top_of_output = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::single(id),
            false,
        );
        assert!(top_of_output.scroll_page_up);

        session.timeline.scroll = usize::MAX;
        let at_top = PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::single(id),
            false,
        );
        assert!(!at_top.scroll_page_up);
        assert!(at_top.scroll_page_down);
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("graphene-palette-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("temp dir");
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn recent_path_prefers_xdg_state_home() {
        let path = recent_path_from(Some("/state".into()), Some("/home/u".into()));
        assert_eq!(path, Some(PathBuf::from("/state/graphene/palette-recent")));
        #[cfg(target_os = "macos")]
        let fallback = PathBuf::from("/home/u/Library/Application Support/graphene/palette-recent");
        #[cfg(not(target_os = "macos"))]
        let fallback = PathBuf::from("/home/u/.local/state/graphene/palette-recent");
        let path = recent_path_from(Some("relative".into()), Some("/home/u".into()));
        assert_eq!(path, Some(fallback));
        assert_eq!(recent_path_from(None, None), None);
    }

    #[test]
    fn recent_file_round_trips_and_is_capped() {
        let dir = TempDir::new("round-trip");
        let file = dir.0.join("graphene").join(RECENT_FILE);
        assert!(load_recent(&file).is_empty(), "missing file");

        let mut recent = Vec::new();
        for action in Action::ALL.into_iter().chain(Action::ALL) {
            recent = remember(&recent, action);
        }
        // Each action once, the last run first.
        assert_eq!(recent.len(), Action::ALL.len());
        assert_eq!(recent[0], Action::ALL[Action::ALL.len() - 1].id());
        let many: Vec<String> = (0..80).map(|i| format!("action_{i}")).collect();
        save_recent(&file, &many).expect("saved");
        let loaded = load_recent(&file);
        assert_eq!(loaded.len(), MAX_RECENT);
        assert_eq!(loaded, many[..MAX_RECENT]);
        assert_eq!(remember(&loaded, Action::Copy).len(), MAX_RECENT);

        save_recent(&file, &recent).expect("saved");
        assert_eq!(load_recent(&file), recent);
    }

    #[test]
    fn unreadable_recent_file_is_an_empty_list() {
        let dir = TempDir::new("unreadable");
        // A directory cannot be read as a file.
        assert!(load_recent(&dir.0).is_empty());
        let file = dir.0.join(RECENT_FILE);
        std::fs::write(&file, [0xff, 0xfe, b'\n']).expect("written");
        assert!(load_recent(&file).is_empty());
    }

    const METRICS: UiMetrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };

    /// Line height of the smaller font of the description and the foot.
    const HINT_LINE: f32 = 16.0;

    /// Each char 10 pixels wide in the palette font, 8 in the smaller one.
    fn measure(font: UiFont, text: &str) -> f32 {
        let width = if font == UiFont::Palette { 10.0 } else { 8.0 };
        text.chars().count() as f32 * width
    }

    #[test]
    fn inserted_text_filters_like_typed_text() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                entry("New tab", Action::NewTab),
                entry("Copy", Action::Copy),
            ],
            Vec::new(),
        );
        palette.insert("cop");
        assert_eq!(palette.query(), "cop");
        assert_eq!(labels(&palette), ["Copy"]);
        palette.insert("\n");
        assert_eq!(palette.query(), "cop", "control characters are left out");
    }

    #[test]
    fn composition_is_shown_after_the_query_without_filtering() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                entry("New tab", Action::NewTab),
                entry("Copy", Action::Copy),
            ],
            Vec::new(),
        );
        palette.insert("c");
        let layout = |composition| {
            PaletteLayout::new(
                &palette,
                composition,
                Lang::EnUs,
                Rect::from_size(1000, 1000),
                METRICS,
                HINT_LINE,
                measure,
            )
        };
        let plain = layout(None);
        assert_eq!(plain.composition, None);
        assert_eq!(plain.ime_area(), plain.caret);

        let composing = layout(Some("ひら"));
        assert_eq!(composing.input_text, "cひら");
        assert!(!composing.placeholder);
        assert_eq!(
            composing.caret.x,
            composing.text_x + 30.0,
            "after the composition"
        );
        let line = composing.composition.expect("composition line");
        assert_eq!(line.x, composing.text_x + 10.0, "starts after the query");
        assert_eq!(line.width, 20.0);
        assert_eq!(
            line.y + line.height,
            composing.input_text_y + METRICS.line_height
        );
        assert_eq!(
            composing.ime_area(),
            Rect {
                x: line.x,
                ..composing.caret
            },
            "the candidate window stays at the composition start"
        );
        assert_eq!(
            composing.rows, plain.rows,
            "the composition does not filter"
        );
        assert_eq!(palette.query(), "c");

        let empty = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        let only = PaletteLayout::new(
            &empty,
            Some("か"),
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert!(!only.placeholder, "no hint under a composition");
        assert_eq!(only.input_text, "か");
        assert_eq!(only.composition.expect("line").x, only.text_x);
        let hint = PaletteLayout::new(
            &empty,
            Some(""),
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert!(hint.placeholder, "an empty composition is none");
        assert_eq!(hint.composition, None);
    }

    #[test]
    fn composition_past_the_field_is_cut_at_its_width() {
        let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        palette.insert(&"x".repeat(200));
        let layout = PaletteLayout::new(
            &palette,
            Some("あ"),
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        let end = layout.text_x + layout.text_width;
        assert!(layout.caret.x <= end.round());
        assert!(layout.caret.x > end - 10.0, "scrolled to the caret");
        assert!(layout.input_text.ends_with('あ'));
        assert!(layout.input_text.chars().count() < 201);
        let line = layout.composition.expect("line");
        assert!(line.x + line.width <= end.round());
    }

    #[test]
    fn layout_is_capped_in_width_and_placed_at_the_top() {
        let palette =
            CommandPalette::new(Lang::EnUs, vec![entry("Copy", Action::Copy)], Vec::new());
        let wide = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(2000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert_eq!(wide.rect.width, MAX_WIDTH);
        assert_eq!(wide.rect.x, 700.0);
        assert_eq!(wide.rect.y, 150.0);
        assert!(wide.placeholder);
        assert_eq!(wide.caret.x, wide.text_x);
        let narrow = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(300, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert_eq!(narrow.rect.width, 300.0 - 2.0 * MARGIN);
        assert_eq!(narrow.rect.x, MARGIN);
    }

    #[test]
    fn layout_shows_at_most_the_visible_rows_from_the_scroll() {
        let entries: Vec<Entry> = Action::ALL
            .into_iter()
            .map(|action| entry(&action.id(), action))
            .collect();
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        palette.scroll_by(2);
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert_eq!(layout.rows.len(), VISIBLE_ROWS);
        assert_eq!(layout.rows[0].index, 2);
        assert!(layout.rows[0].selected, "the selection follows the scroll");
        assert!(layout.rows.windows(2).all(|w| w[0].rect.y < w[1].rect.y));
        let last = layout.rows.last().unwrap().rect;
        assert!(last.y + last.height <= layout.rect.y + layout.rect.height);

        let row = layout.rows[3].rect;
        assert_eq!(
            layout.hit(row.x + 1.0, row.y + 1.0),
            Some(PaletteHit::Row(5))
        );
        assert_eq!(
            layout.hit(layout.input.x + 1.0, layout.input.y + 1.0),
            Some(PaletteHit::Field)
        );
        assert_eq!(layout.hit(0.0, 0.0), None);
    }

    #[test]
    fn layout_splits_labels_into_highlighted_runs_and_places_shortcuts() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![Entry {
                shortcut: Some("Ctrl+Shift+E".to_owned()),
                ..entry("Split right", Action::SplitRight)
            }],
            Vec::new(),
        );
        typed(&mut palette, "sr");
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert!(!layout.placeholder);
        assert_eq!(layout.input_text, "sr");
        assert_eq!(layout.caret.x, layout.text_x + 20.0);
        let row = &layout.rows[0];
        let runs: Vec<(&str, bool)> = row
            .runs
            .iter()
            .map(|run| (run.text.as_str(), run.highlighted))
            .collect();
        assert_eq!(
            runs,
            [("S", true), ("plit ", false), ("r", true), ("ight", false)]
        );
        let text_x = row.rect.x + TEXT_PADDING;
        assert_eq!(row.runs[0].x, text_x);
        assert_eq!(row.runs[2].x, text_x + 60.0);
        let (shortcut, x) = row.shortcut.clone().expect("shortcut");
        assert_eq!(shortcut, "Ctrl+Shift+E");
        assert_eq!(x, row.rect.x + row.rect.width - TEXT_PADDING - 120.0);
        assert!(row.runs.iter().all(|run| run.x + run.max_width <= x));
    }

    #[test]
    fn marker_follows_the_selected_row_and_scales() {
        let entries: Vec<Entry> = Action::ALL
            .into_iter()
            .map(|action| entry(&action.id(), action))
            .collect();
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        let lay = |palette: &CommandPalette, scale: f32| {
            PaletteLayout::new(
                palette,
                None,
                Lang::EnUs,
                Rect::from_size(1000, 1000),
                UiMetrics { scale, ..METRICS },
                HINT_LINE,
                measure,
            )
        };

        let layout = lay(&palette, 1.0);
        let row = layout.rows[0].rect;
        assert_eq!(
            layout.marker,
            Some(Rect {
                x: row.x,
                y: row.y,
                width: MARKER_WIDTH,
                height: row.height,
            })
        );
        assert!(
            layout.rows[0].runs[0].x >= row.x + MARKER_WIDTH,
            "the marker does not cover the label"
        );

        assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
        let layout = lay(&palette, 1.0);
        let marker = layout.marker.expect("marker");
        assert_eq!(marker.y, layout.rows[1].rect.y, "it follows the selection");

        palette.scroll_by(2);
        let layout = lay(&palette, 1.0);
        let selected = layout.rows.iter().find(|row| row.selected).expect("row");
        assert_eq!(layout.marker.expect("marker").y, selected.rect.y);

        assert_eq!(lay(&palette, 2.0).marker.expect("marker").width, 4.0);
        assert_eq!(lay(&palette, 1.5).marker.expect("marker").width, 3.0);
        assert_eq!(
            lay(&palette, 0.25).marker.expect("marker").width,
            1.0,
            "at least one pixel"
        );
    }

    #[test]
    fn marker_is_absent_without_a_match() {
        let mut palette =
            CommandPalette::new(Lang::EnUs, vec![entry("Copy", Action::Copy)], Vec::new());
        typed(&mut palette, "zzz");
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert!(layout.rows.is_empty());
        assert_eq!(layout.marker, None);
    }

    fn described(label: &str, action: Action, description: &str) -> Entry {
        Entry {
            description: Some(UiText::user(description)),
            topic: Some(HelpTopic::Action(action)),
            ..entry(label, action)
        }
    }

    #[test]
    fn f1_opens_the_help_of_the_selected_entry_or_of_the_palette() {
        let tab = Entry {
            command: Command::Tab(0),
            ..entry("Tab 1: ~", Action::Copy)
        };
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![described("Split right", Action::SplitRight, "Splits"), tab],
            Vec::new(),
        );
        assert_eq!(
            named(&mut palette, NamedKey::F1),
            Some(Outcome::Help(HelpTopic::Action(Action::SplitRight)))
        );
        assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
        assert_eq!(
            named(&mut palette, NamedKey::F1),
            Some(Outcome::Help(HelpTopic::Action(Action::CommandPalette))),
            "a tab has no help of its own"
        );
        typed(&mut palette, "zzz");
        assert_eq!(
            palette.help(),
            Outcome::Help(HelpTopic::Action(Action::CommandPalette)),
            "nor has no match"
        );
        assert_eq!(palette.query(), "zzz", "F1 does not edit the query");
    }

    #[test]
    fn only_the_selected_row_shows_its_description_on_a_line_under_its_label() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                Entry {
                    shortcut: Some("Ctrl+Shift+E".to_owned()),
                    ..described("Split right", Action::SplitRight, "Splits the pane")
                },
                described("Split down", Action::SplitDown, "Splits it below"),
                entry("Copy", Action::Copy),
            ],
            Vec::new(),
        );
        let lay = |palette: &CommandPalette| {
            PaletteLayout::new(
                palette,
                None,
                Lang::EnUs,
                Rect::from_size(1000, 1000),
                METRICS,
                HINT_LINE,
                measure,
            )
        };
        let plain = METRICS.line_height + 2.0 * ROW_PADDING;
        let layout = lay(&palette);
        let [first, second, third] = &layout.rows[..] else {
            panic!("three rows");
        };
        assert_eq!(first.rect.height, plain + HINT_LINE, "a line taller");
        let description = first.description.clone().expect("description");
        assert_eq!(description.text, "Splits the pane");
        assert_eq!(description.x, first.runs[0].x, "under the label");
        assert_eq!(description.y, first.text_y + METRICS.line_height);
        assert_eq!(
            description.y + HINT_LINE + ROW_PADDING,
            first.rect.y + first.rect.height,
            "the padding of the row under it"
        );
        assert_eq!(
            description.x + description.max_width,
            first.rect.x + first.rect.width - TEXT_PADDING,
            "it may run under the shortcut, up to the edge of the text"
        );
        assert_eq!(second.description, None, "not selected");
        assert_eq!(second.rect.height, plain);
        assert_eq!(second.rect.y, first.rect.y + first.rect.height);
        assert_eq!(third.rect.y, second.rect.y + plain);
        assert_eq!(layout.marker.expect("marker").height, first.rect.height);
        assert_eq!(
            layout.hit(second.rect.x + 1.0, second.rect.y + 1.0),
            Some(PaletteHit::Row(1)),
            "the mouse finds the rows under the taller one"
        );
        assert_eq!(
            layout.hit(first.rect.x + 1.0, description.y + 1.0),
            Some(PaletteHit::Row(0)),
            "the description belongs to its row"
        );

        assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
        let moved = lay(&palette);
        assert_eq!(moved.rows[0].description, None);
        assert_eq!(moved.rows[1].rect.height, plain + HINT_LINE);
        assert_eq!(
            moved.rect.height, layout.rect.height,
            "the box keeps its height"
        );

        assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
        let copy = lay(&palette);
        assert!(copy.rows.iter().all(|row| row.rect.height == plain));
        assert_eq!(
            copy.rect.height,
            layout.rect.height - HINT_LINE,
            "an entry without description keeps one line"
        );
    }

    #[test]
    fn a_scrolled_palette_keeps_its_rows_inside_the_box_above_the_foot() {
        let entries: Vec<Entry> = Action::ALL
            .into_iter()
            .map(|action| described(&action.id(), action, "What it does"))
            .collect();
        let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
        for _ in 0..VISIBLE_ROWS + 3 {
            assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
        }
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert_eq!(layout.rows.len(), VISIBLE_ROWS);
        let selected = layout.rows.iter().find(|row| row.selected).expect("shown");
        assert_eq!(selected.index, VISIBLE_ROWS + 3);
        assert!(selected.description.is_some());
        let last = layout.rows.last().expect("row").rect;
        assert!(last.y + last.height <= layout.footer.separator.y);
        assert!(
            layout
                .rows
                .windows(2)
                .all(|w| { w[0].rect.y + w[0].rect.height == w[1].rect.y })
        );
    }

    #[test]
    fn the_foot_shows_the_help_key_at_the_right_edge_of_the_text() {
        let palette = CommandPalette::new(
            Lang::EnUs,
            vec![described("Split right", Action::SplitRight, "Splits")],
            Vec::new(),
        );
        for (scale, window) in [(1.0, 1000), (2.0, 2000), (1.0, 300)] {
            let metrics = UiMetrics {
                scale,
                line_height: METRICS.line_height * scale,
            };
            let hint_line = HINT_LINE * scale;
            let layout = PaletteLayout::new(
                &palette,
                None,
                Lang::EnUs,
                Rect::from_size(window, 1000),
                metrics,
                hint_line,
                measure,
            );
            let footer = &layout.footer;
            let row = &layout.rows[0];
            let bottom = layout.rect.y + layout.rect.height;
            let separator = footer.separator;
            assert_eq!(
                (separator.x, separator.width),
                (layout.rect.x, layout.rect.width),
                "the line goes across the box"
            );
            assert_eq!(separator.y, row.rect.y + row.rect.height + PADDING * scale);
            assert_eq!(footer.hit.y, separator.y + separator.height);
            assert_eq!(
                footer.hit.y + footer.hit.height,
                bottom,
                "the foot ends the box"
            );
            assert_eq!(
                footer.hit.height,
                (hint_line + 2.0 * FOOTER_PADDING * scale).round()
            );
            assert_eq!(footer.label, "Help");
            assert_eq!(
                footer.label_x + 4.0 * 8.0,
                row.rect.x + row.rect.width - TEXT_PADDING * scale,
                "the label ends where the shortcuts end"
            );
            let key = footer.key;
            assert_eq!(footer.key_text, "F1");
            assert_eq!(footer.key_x, key.x + KEY_PADDING * scale);
            assert_eq!(key.width, 2.0 * 8.0 + 2.0 * KEY_PADDING * scale);
            assert_eq!(key.x + key.width + KEY_GAP * scale, footer.label_x);
            assert!(key.y > separator.y + separator.height, "under the line");
            assert!(key.y + key.height < bottom, "inside the box");
            assert_eq!(
                (key.y + key.height / 2.0).round(),
                (footer.text_y + hint_line / 2.0).round(),
                "centered on the text"
            );
            assert!(key.x > layout.rect.x, "inside the box");
            assert_eq!(layout.hit(key.x + 1.0, key.y + 1.0), Some(PaletteHit::Help));
            assert_eq!(
                layout.hit(footer.label_x + 1.0, footer.text_y + 1.0),
                Some(PaletteHit::Help)
            );
            assert_eq!(
                layout.hit(layout.rect.x + 1.0, footer.text_y + 1.0),
                Some(PaletteHit::Box),
                "left of the key is the box"
            );
        }
        let empty = CommandPalette::new(Lang::Fr, Vec::new(), Vec::new());
        let layout = PaletteLayout::new(
            &empty,
            None,
            Lang::Fr,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        );
        assert_eq!(layout.footer.label, "Aide", "in the language of the window");
        assert_eq!(
            layout.footer.separator.y,
            layout.input.y + layout.input.height + PADDING,
            "without rows, under the field"
        );
    }

    #[test]
    fn a_secret_keyword_puts_its_entry_first_and_selected() {
        let mut palette = CommandPalette::new(
            Lang::Fr,
            vec![
                entry("Copy", Action::Copy),
                entry("Quit Graphene", Action::Quit),
            ],
            Vec::new(),
        );
        typed(&mut palette, "Graphene");
        assert_eq!(labels(&palette), ["Graphene", "Quit Graphene"]);
        assert_eq!(palette.matches()[0].indices, Vec::<usize>::new());
        assert_eq!(palette.selected(), 0);
        assert_eq!(
            named(&mut palette, NamedKey::Enter),
            Some(Outcome::Run(Command::Secret(Secret::Graphene)))
        );

        let mut palette = CommandPalette::new(Lang::Fr, Vec::new(), Vec::new());
        typed(&mut palette, " 42 ");
        assert_eq!(
            labels(&palette),
            ["La grande question sur la vie, l'univers et le reste"]
        );
        assert_eq!(
            palette.choose(0),
            Some(Outcome::Run(Command::Secret(Secret::Answer)))
        );
    }

    #[test]
    fn secret_entries_are_hidden_from_other_queries() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![entry("Quit Graphene", Action::Quit)],
            Vec::new(),
        );
        assert_eq!(labels(&palette), ["Quit Graphene"]);
        typed(&mut palette, "graph");
        assert_eq!(labels(&palette), ["Quit Graphene"]);
        typed(&mut palette, "ene");
        assert_eq!(labels(&palette), ["Graphene", "Quit Graphene"]);
        named(&mut palette, NamedKey::Backspace);
        assert_eq!(labels(&palette), ["Quit Graphene"]);

        let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        typed(&mut palette, "4");
        assert!(palette.matches().is_empty());
        assert_eq!(palette.choose(0), None);
        typed(&mut palette, "2");
        assert_eq!(labels(&palette), ["The Answer to the Ultimate Question"]);
    }

    #[test]
    fn a_secret_entry_is_never_a_recent_action() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![entry("Copy", Action::Copy)],
            vec!["copy".to_owned()],
        );
        typed(&mut palette, "marmotz");
        let found = &palette.matches()[0];
        assert_eq!(
            palette.entry(found).command,
            Command::Secret(Secret::Author)
        );
        assert_eq!(palette.recent_rank(palette.entry(found)), None);
        assert_eq!(palette.recent(), ["copy"]);
    }

    #[test]
    fn the_startup_list_holds_the_session_the_layouts_and_the_empty_window() {
        let layouts = ["dev".to_owned(), "ops".to_owned()];
        let commands = |session| {
            startup_entries(Lang::EnUs, session, &layouts)
                .iter()
                .map(|entry| entry.command.clone())
                .collect::<Vec<_>>()
        };
        let all = [
            StartupChoice::LastSession,
            StartupChoice::Layout(0),
            StartupChoice::Layout(1),
            StartupChoice::EmptyWindow,
        ]
        .map(Command::Startup);
        assert_eq!(commands(true), all);
        assert_eq!(commands(false), all[1..]);
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            startup_entries(Lang::EnUs, false, &layouts),
            Vec::new(),
        );
        assert_eq!(
            palette.key(&Key::Named(NamedKey::Enter), None, ModifiersState::empty()),
            Some(Outcome::Run(Command::Startup(StartupChoice::Layout(0))))
        );
    }

    #[test]
    fn layouts_and_profiles_have_their_entries_and_shortcuts() {
        let keys = Keybindings::new(&std::collections::BTreeMap::from([(
            "Ctrl+Alt+W".to_owned(),
            "new_tab_profile:work".to_owned(),
        )]));
        let entries = launch_entries(
            Lang::EnUs,
            &keys,
            &["work".to_owned()],
            &["dev".to_owned()],
            |action| action != Action::SplitDown,
        );
        let found: Vec<(&str, Option<&str>)> = entries
            .iter()
            .map(|e| (e.label.as_str(), e.shortcut.as_deref()))
            .collect();
        assert_eq!(
            found,
            [
                ("Open layout: dev", None),
                ("New tab: work", Some("Ctrl+Alt+W")),
                ("Split right: work", None),
                ("Save as layout", None),
            ]
        );
    }

    #[test]
    fn modes_have_entries_with_their_first_sequence_and_are_remembered() {
        let shortcuts = BTreeMap::from([("Ctrl+A R".to_owned(), "switch_mode:resize".to_owned())]);
        let mut modes = ModeTables::new();
        modes
            .entry("git".to_owned())
            .or_default()
            .insert("S".to_owned(), "new_tab".to_owned());
        let keybindings = Keybindings::with_modes(&shortcuts, &modes);
        let entries = mode_entries(Lang::EnUs, &keybindings);
        let found = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.command == Command::Mode(name.to_owned()))
                .expect("listed")
        };
        assert_eq!(found("resize").label.as_str(), "Enter Resize mode");
        assert_eq!(found("resize").shortcut.as_deref(), Some("Ctrl+A R"));
        assert_eq!(found("git").label.as_str(), "Enter git mode");
        assert_eq!(found("git").shortcut, None);

        let recent = remember_mode(&["copy".to_owned()], "git");
        assert_eq!(recent, ["switch_mode:git", "copy"]);
        let mut palette = CommandPalette::new(Lang::EnUs, entries, recent);
        assert_eq!(labels(&palette)[0], "Enter git mode");
        typed(&mut palette, "resize");
        assert_eq!(labels(&palette), ["Enter Resize mode"]);
        assert_eq!(
            palette.choose(0),
            Some(Outcome::Run(Command::Mode("resize".to_owned())))
        );
    }

    #[test]
    fn a_recent_launch_comes_first() {
        let launch = Launch::OpenLayout("dev".into());
        let entries = launch_entries(
            Lang::EnUs,
            &Keybindings::default(),
            &[],
            &["abc".to_owned(), "dev".to_owned()],
            |_| true,
        );
        let recent = remember(&[], launch.clone());
        assert_eq!(recent, ["open_layout:dev"]);
        let palette = CommandPalette::new(Lang::EnUs, entries, recent);
        assert_eq!(
            palette.entry(&palette.matches()[0]).command,
            Command::Launch(launch)
        );
    }

    #[test]
    fn the_query_is_edited_at_the_caret_and_filters_again() {
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                entry("New tab", Action::NewTab),
                entry("Copy", Action::Copy),
            ],
            Vec::new(),
        );
        palette.insert("cpy");
        let key = |palette: &mut CommandPalette, key, mods| {
            assert_eq!(palette.key(&Key::Named(key), None, mods), None);
        };
        key(&mut palette, NamedKey::Home, ModifiersState::empty());
        key(&mut palette, NamedKey::ArrowRight, ModifiersState::empty());
        palette.insert("o");
        assert_eq!(palette.query(), "copy");
        assert_eq!(labels(&palette), ["Copy"]);
        key(&mut palette, NamedKey::End, ModifiersState::SHIFT);
        palette.edit(|query| query.insert("zzz"));
        assert_eq!(palette.query(), "cozzz");
        assert!(labels(&palette).is_empty());
    }

    #[test]
    fn a_click_in_the_query_gives_its_offset() {
        let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        let lay = |palette: &CommandPalette, composition| {
            PaletteLayout::new(
                palette,
                composition,
                Lang::EnUs,
                Rect::from_size(1000, 1000),
                METRICS,
                HINT_LINE,
                measure,
            )
        };
        let width = |text: &str| measure(UiFont::Palette, text);
        let empty = lay(&palette, None);
        assert_eq!(empty.caret_at(empty.input.x + 50.0, width), Some(0));

        palette.insert("hello");
        let layout = lay(&palette, None);
        assert_eq!(layout.caret_at(layout.text_x + width("he"), width), Some(2));
        assert_eq!(layout.caret_at(layout.input.x, width), Some(0));
        assert_eq!(layout.caret_at(layout.text_x + 1000.0, width), Some(5));
        assert_eq!(
            lay(&palette, Some("ひ")).caret_at(layout.text_x, width),
            None
        );
    }

    #[test]
    fn layout_places_caret_selection_and_composition_inside_the_query() {
        let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        palette.insert("abcd");
        for (key, mods) in [
            (NamedKey::ArrowLeft, ModifiersState::empty()),
            (NamedKey::ArrowLeft, ModifiersState::SHIFT),
            (NamedKey::ArrowLeft, ModifiersState::SHIFT),
        ] {
            palette.key(&Key::Named(key), None, mods);
        }
        let layout = |composition| {
            PaletteLayout::new(
                &palette,
                composition,
                Lang::EnUs,
                Rect::from_size(1000, 1000),
                METRICS,
                HINT_LINE,
                measure,
            )
        };
        let plain = layout(None);
        assert_eq!(plain.caret.x, plain.text_x + 10.0);
        let selection = plain.selection.expect("selection");
        assert_eq!(selection.x, plain.text_x + 10.0);
        assert_eq!(selection.width, 20.0);

        // The composition takes the place of the selection.
        let composing = layout(Some("ひ"));
        assert_eq!(composing.input_text, "aひd");
        assert_eq!(composing.selection, None);
        assert_eq!(composing.caret.x, composing.text_x + 20.0);
        let line = composing.composition.expect("line");
        assert_eq!((line.x, line.width), (composing.text_x + 10.0, 10.0));
    }

    #[test]
    fn the_assistant_actions_need_the_assistant_and_something_to_ask_about() {
        let ws = single_pane();
        let asked = [
            Action::AssistantExplain,
            Action::AssistantFix,
            Action::AssistantSuggest,
        ];
        let off = Context {
            pane: Some(PaneContext {
                assistant_explain: true,
                assistant_fix: true,
                ..PaneContext::default()
            }),
            assistant: false,
            ..context()
        };
        let empty = Context {
            pane: Some(PaneContext::default()),
            assistant: true,
            ..context()
        };
        for action in asked {
            assert!(!available(action, &ws, geometry(), &off));
        }
        assert!(!available(
            Action::AssistantExplain,
            &ws,
            geometry(),
            &empty
        ));
        assert!(!available(Action::AssistantFix, &ws, geometry(), &empty));
        assert!(available(Action::AssistantSuggest, &ws, geometry(), &empty));
    }
}
