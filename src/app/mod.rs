//! Window and event handling.

mod application;
mod assistant_panel;
mod attach;
mod banners;
mod clipboard_policy;
pub(crate) mod compare;
mod control;
mod copy_mode;
mod geometry;
mod hotkey;
mod notices;
mod panes;
mod presentation;
mod private;
mod quick;
mod refresh;
mod restart;
mod settings_link;
mod terminal_events;
pub(crate) use self::application::with_theme;
pub use self::application::{GridSize, LaunchOptions, NewWindow, Program, run, run_quick};

mod copy_paste;
mod effects;
mod egui;
mod export;
mod history;
pub(crate) use history::Period;
mod file_drop;
mod help_panel;
mod hints;
mod hover;
mod key_hints;
mod key_state;
mod keyboard;
mod layouts;
mod moves;
mod onboarding;
mod overlays;
mod pane_drag;
mod pointer;
mod redraw;
mod rules;
mod ssh;
#[cfg(target_os = "linux")]
mod tab_drag;
mod tab_groups;
mod tips;
mod tmux;
mod tmux_actions;
mod toast;
mod watch;

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use alacritty_terminal::index::Point;
use alacritty_terminal::term::Config as TermConfig;
use uuid::Uuid;
use winit::dpi::PhysicalPosition;
use winit::event_loop::EventLoopProxy;
use winit::keyboard::ModifiersState;
use winit::window::Window;

use crate::config::LinksConfig;
use crate::config::rules::Rule;
use crate::config::{
    BlocksConfig, NotificationsConfig, OnClose, PresentationConfig, ProgramWrite, SnippetsConfig,
    SshConfig, ThemeConfig,
};
use crate::easter_eggs::{honeycomb::Honeycomb, konami::KonamiDetector, special_days::Decoration};
use crate::help::HelpPanel;
use crate::help::onboarding::OnboardingGate;
use crate::help::tips::Tips;
use crate::i18n::Lang;
use crate::input::ime::{self, Composition};
use crate::input::keybindings::Keybindings;
use crate::perf;
use crate::platform::notifications::Badge;
use crate::platform::notifications::backend::Notifier;
use crate::platform::notifications::limit::Bucket;
use crate::platform::taskbar::Taskbar;
use crate::renderer::Renderer;
use crate::renderer::chrome::command_palette::CommandPalette;
use crate::renderer::chrome::context_menu::ContextMenu;
use crate::renderer::chrome::dialog::{ConfirmClose, GuardRequest, RerunDirectory, SshModeRequest};
use crate::renderer::chrome::name_box::NameBox;
use crate::renderer::chrome::tip::{TipHit, TipLayout};
use crate::renderer::chrome::toast::ToastLayout;
use crate::renderer::chrome::watch_box::WatchBox;
use crate::renderer::cursor_blink::CursorBlink;
use crate::renderer::egui_layer::EguiLayer;
use crate::renderer::frame_cache::FrameCache;
use crate::search::selection::ClickTracker;
use crate::settings::OpenRequest;
use crate::snippets::Snippet;
use crate::snippets::fill::SnippetFill;
use crate::state::history::Record;
use crate::state::history::writer::History;
use crate::state::window_state::WindowState;
use crate::terminal::appearance::Appearances;
use crate::terminal::layout::Rect;
use crate::terminal::links::{self, Link};
use crate::terminal::pane::Pane;
use crate::terminal::path_lookup::PathLookup;
use crate::terminal::{Host, PaneId, UserEvent};
use crate::theme::appearance::Appearance;
use crate::theme::palette::Palette;
use crate::timeline::BlockId;
use crate::timeline::filter::worker::FilterWorker;
use crate::timeline::structured::worker::StructuredWorker;
use crate::timeline::triggers::Triggers;
use crate::timeline::view::RowSource;
use crate::workspace::closed::ClosedStack;
use crate::workspace::drop::DropTarget;
use crate::workspace::tmux::{Border, PaneSize};
use crate::workspace::tree::{Axis, NodePath};
use crate::workspace::{TabBarPosition, Workspace};

const DEFAULT_TITLE: &str = "Graphene Term";

/// How long startup waits for the system appearance, so the first window opens with
/// the right `light`/`dark` theme. Without answer, it opens with the dark one and
/// switches when the answer comes.
pub(crate) const APPEARANCE_STARTUP_WAIT: Duration = Duration::from_millis(200);

/// A mouse gesture in progress, decided by the press: moves and the release go to it.
enum Drag {
    /// A text selection in the pane `pane`, auto-scrolled while the mouse is past its
    /// top or bottom edge.
    Selection {
        pane: PaneId,
        /// When the next auto-scroll step is due, `None` while auto-scroll is idle.
        auto_scroll_deadline: Option<Instant>,
    },
    /// A divider of the shown tab being moved.
    Divider { node_path: NodePath, axis: Axis },
    /// A border of the shown tmux tab being moved: tmux moves it, `asked` being the size it
    /// was last asked for.
    TmuxBorder {
        border: Border,
        asked: Option<PaneSize>,
    },
    /// Tab `index` of the bar being moved, grabbed `grab_offset` pixels right of its
    /// left edge.
    Tab { index: usize, grab_offset: f32 },
    /// The label of a group pressed at `press` along the bar, `grab_offset` pixels after
    /// its start: a click until the pointer moves past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`](crate::renderer::chrome::pane_bar::PANE_DRAG_THRESHOLD),
    /// then the group is dragged.
    Group {
        id: Uuid,
        grab_offset: f32,
        press: f32,
        started: bool,
    },
    /// A pane grabbed by its title bar: pending until the pointer moves past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`](crate::renderer::chrome::pane_bar::PANE_DRAG_THRESHOLD),
    /// then
    /// dragged onto a drop target.
    Pane {
        pane: PaneId,
        /// Where the title was pressed.
        press: PhysicalPosition<f64>,
        started: bool,
        /// The tab was zoomed when the drag started: restored on cancel.
        was_zoomed: bool,
        /// Tab of the bar under the pointer and since when, for the switch after
        /// [`drop::TAB_HOVER_DELAY`](crate::workspace::drop::TAB_HOVER_DELAY).
        tab_hover: Option<(usize, Instant)>,
        /// Where the pane would land if released now.
        target: Option<DropTarget>,
    },
    /// A left press on the header line of a block, outside its buttons: a click selects
    /// the block; a drag past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`](crate::renderer::chrome::pane_bar::PANE_DRAG_THRESHOLD)
    /// becomes a text selection.
    HeaderClick {
        pane: PaneId,
        block: BlockId,
        /// Where the header line was pressed.
        press: PhysicalPosition<f64>,
        /// Held at the press.
        modifiers: ModifiersState,
    },
    /// A left press with `Ctrl` in the content of a pane, never reported to the
    /// application: a click toggles the pane in the broadcast set; a drag past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`](crate::renderer::chrome::pane_bar::PANE_DRAG_THRESHOLD) outside
    /// the captured areas becomes a rectangular selection, and does nothing inside them.
    BroadcastClick {
        pane: PaneId,
        /// Where the content was pressed.
        press: PhysicalPosition<f64>,
        /// The press was in an area the application owns.
        captured: bool,
    },
}

/// A left press on a link, waiting for its release to decide whether it opens.
struct LinkPress {
    pane: PaneId,
    press: links::Press<(RowSource, Point)>,
    link: Link,
}

/// A box over the whole window that takes the keyboard and the mouse while it is open.
enum Overlay {
    /// A close waiting for confirmation.
    Confirm(ConfirmClose),
    /// The integration mode of an `ssh` host, asked to the user.
    SshMode(SshModeRequest),
    /// An action held until the user allows it.
    Guard(GuardRequest),
    /// The directory a block is to run in, asked to the user.
    RerunDirectory(RerunDirectory),
    /// The command palette, with the snippets its `Command::Snippet` entries index.
    Palette {
        palette: Box<CommandPalette>,
        /// The layouts of the list asking what to open at launch; `None` for the
        /// command palette.
        picker: Option<Vec<String>>,
        snippets: Vec<Snippet>,
    },
    /// The box renaming a tab, or naming the layout the window is saved as.
    Name(NameBox),
    /// The box asking what to watch to run a block on each change.
    Watch(Box<WatchBox>),
    /// The question before the layout of this name is replaced.
    ReplaceLayout(String),
    /// The form filling the parameters of a snippet.
    SnippetPopup(SnippetFill),
    /// A context menu.
    Menu(ContextMenu),
    /// The ASCII drawing of graphene.
    Art,
    /// The export window.
    Export(Box<export::ExportWindow>),
    /// The first steps window.
    Onboarding(Box<onboarding::Onboarding>),
    /// The history window.
    History(Box<history::HistoryWindow>),
}

impl Overlay {
    /// Whether it is a modal box of egui, which takes the presses and the wheel: the
    /// context menu leaves them to the window.
    fn is_modal(&self) -> bool {
        !matches!(self, Self::Menu(_))
    }

    /// Whether it is a box egui drives: it takes the keyboard too.
    fn takes_keyboard(&self) -> bool {
        matches!(self, Self::Export(_) | Self::Onboarding(_))
    }
}

/// A theme of the context menu previewed in the terminal, and the colors to restore
/// when the menu closes without choosing it.
#[derive(Debug, Clone)]
struct MenuTheme {
    name: String,
    saved: Palette,
    /// Window effect of the theme before the preview.
    saved_effect: Option<crate::config::BuiltinEffect>,
}

/// What the terminal colors do for the theme the context menu points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuThemeStep<'a> {
    /// The colors shown are the right ones.
    Keep,
    /// Show this theme.
    Show(&'a str),
    /// Show the colors saved before the preview again.
    Restore,
}

/// The step from the theme previewed so far, `shown`, to the one the menu points at.
fn menu_theme_step<'a>(shown: Option<&str>, wanted: Option<&'a str>) -> MenuThemeStep<'a> {
    match (shown, wanted) {
        (shown, wanted) if shown == wanted => MenuThemeStep::Keep,
        (_, Some(name)) => MenuThemeStep::Show(name),
        (Some(_), None) => MenuThemeStep::Restore,
        (None, None) => MenuThemeStep::Keep,
    }
}

struct Session {
    /// Receives the dropped files under Wayland. First, so that it stops before the window
    /// and the display connection close.
    #[cfg(target_os = "linux")]
    wayland_drop: Option<crate::platform::wayland_drop::WaylandDrop>,
    window: Arc<Window>,
    /// Hands the events of new panes' terminals to the event loop.
    proxy: EventLoopProxy<UserEvent>,
    /// The block history of the process.
    history: History,
    /// Terminal settings new panes are spawned with.
    term_config: TermConfig,
    /// The compiled triggers, given to the timeline of each pane.
    triggers: Triggers,
    /// Where the panes run their programs: the multiplexing server, or this process.
    host: Host,
    renderer: Renderer,
    workspace: Workspace<Pane>,
    /// The tabs and panes closed in this window, to open again.
    closed: ClosedStack,
    /// The reopened panes waiting for their previous output from the block history.
    restoring: Vec<(PaneId, Receiver<Vec<Record>>)>,
    /// Mouse gesture in progress.
    drag: Option<Drag>,
    /// The drag of this window by the window manager, its tab dropped where it ends.
    #[cfg(target_os = "linux")]
    window_drag: Option<crate::platform::x11_window::DropWatch>,
    #[cfg(target_os = "linux")]
    published_tab_bar: Option<tab_drag::PublishedTabBar>,
    /// Box open over the window, taking the keyboard and the mouse.
    overlay: Option<Overlay>,
    palette: Palette,
    /// Colors of the panes opened with a profile, over `palette`.
    appearances: Appearances,
    /// The theme of the context menu previewed in the terminal.
    menu_theme: Option<MenuTheme>,
    /// Theme settings and system appearance used by the menu.
    theme: ThemeConfig,
    appearance: Appearance,
    /// A theme was written from the menu while following the system appearance.
    theme_picked: bool,
    clipboard: Option<arboard::Clipboard>,
    focused: bool,
    /// When the window last lost the focus.
    focus_lost_at: Option<std::time::SystemTime>,
    /// The tabs, panes and focus last told to `graphene ctl watch`, `None` while nobody
    /// watches.
    watched: Option<crate::mux::control::events::Shape>,
    /// Blink phase of the active pane's cursor.
    cursor_blink: CursorBlink,
    /// Effect painted on the active pane's cursor.
    effects: effects::Effects,
    modifiers: ModifiersState,
    /// Configured font size, in logical points; each pane is drawn at its own offset
    /// from it (see [`Pane::font_offset`]).
    font_size: f32,
    /// Minimum padding around the grid, in logical pixels.
    padding: f32,
    /// Last known cursor position, in physical pixels.
    mouse_position: PhysicalPosition<f64>,
    /// What the pointer is on, and the shape it takes.
    hover: hover::Hover,
    /// The `path-lookup` thread of the window.
    lookup: PathLookup,
    /// The `structured` thread of the window.
    structured: StructuredWorker,
    filter: FilterWorker,
    /// Whether paths are detected, and the rules opening files.
    links: LinksConfig,
    /// The settings and the progress of the hint mode.
    hints: hints::HintState,
    /// Left press on a link, until its release.
    link_press: Option<LinkPress>,
    /// Clicks on the pane bars, per pane: a double click on a title toggles the zoom.
    pane_bar_clicks: ClickTracker<PaneId>,
    /// Clicks on the bookmark names: a double click opens the box naming it.
    bookmark_name_clicks: ClickTracker<(PaneId, BlockId)>,
    /// Clicks on the tabs, per index: a double click on a tab opens its rename box.
    tab_bar_clicks: ClickTracker<usize>,
    /// Clicks on the group labels: a double click renames the group.
    group_clicks: ClickTracker<Uuid>,
    /// The group the last click on a label collapsed or expanded, and the pane shown
    /// before: put back when that click starts a double click.
    group_toggled: Option<(Uuid, PaneId)>,
    /// Fraction of a font size step left by the pixel deltas of `Ctrl`+wheel.
    font_wheel_accumulator: f64,
    /// Title last applied to the window.
    window_title: String,
    /// The banners at the top of the window.
    banners: banners::Banners,
    /// The tmux tabs and cards of the window.
    tmux: tmux::TmuxUi,
    lang: Lang,
    /// Edge of the window the tab bar sits on.
    /// `profiles.default`: the profile of the panes opened without one.
    default_profile: Option<String>,
    /// `[[profiles.rules]]`.
    rules: Vec<Rule>,
    tab_position: TabBarPosition,
    /// Whether tabs show the icon of the program of their active pane.
    tab_icons: bool,
    /// Shortcuts of the application actions.
    keybindings: Keybindings,
    /// Sequence being typed or mode being active.
    keys: key_state::KeyState,
    /// The pane in copy mode, while the mode is active.
    copy_pane: Option<PaneId>,
    /// `[keyboard] key_hints_delay_ms`.
    key_hints_delay_ms: u32,
    /// `[keyboard] sequence_timeout_ms`.
    sequence_timeout_ms: u32,
    /// Where the snippets are looked for.
    snippets: SnippetsConfig,
    /// Logs the first frame drawn after the shell's first output (`graphene::perf`).
    first_frame: perf::FirstFrame,
    redraw_stats: perf::RedrawStats,
    /// Redraw put off until the renderer takes a new frame.
    redraw_at: Option<Instant>,
    /// First frame held back until the window is maximized, see [`redraw::MaximizeHold`].
    maximize_hold: Option<redraw::MaximizeHold>,
    /// Frame of each shown pane drawn last, reused while the pane is unchanged.
    frames: FrameCache<PaneId, redraw::FrameKey>,
    /// The size and maximized state to save: those of the window outside full screen.
    restore: WindowState,
    /// Set by [`Action::OpenSettings`](crate::input::Action::OpenSettings), the settings
    /// button of the bar and [`Action::CreateTrigger`](crate::input::Action::CreateTrigger):
    /// [`App`](application::App) asks the settings window after the event.
    settings_requested: Option<OpenRequest>,
    /// The egui layer the help panel and the export window are drawn
    /// in, while one of them is shown: no GPU resources are held for egui otherwise.
    egui: Option<EguiLayer>,
    /// The comparison tabs, after those of the workspace.
    compares: compare::Compares,
    /// The help panel, on the right of the window while it is open.
    help: HelpPanel,
    /// The assistant panel, beside the terminal while it is open.
    assistant: assistant_panel::AssistantUi,
    /// Whether the window opened the first steps window yet.
    onboarding: OnboardingGate,
    /// The contextual tips: what triggers them, the one shown.
    tips: Tips,
    /// The bubble of the tip as drawn last, for the mouse.
    tip_drawn: Option<TipLayout>,
    /// What of the bubble is under the mouse, drawn hovered.
    tip_hovered: Option<TipHit>,
    /// The short notice in the corner of the panes.
    toasts: toast::ToastStack,
    /// The toasts as drawn last, for the mouse.
    toasts_drawn: Vec<ToastLayout>,
    /// The toast the mouse is over, drawn hovered.
    toast_hovered: Option<u64>,
    /// Whether the window was sized by `--columns` or `--lines`: its size is then not
    /// saved to `window.json`.
    sized_by_grid: bool,
    /// Follows the keys typed at the prompt towards the Konami code.
    konami: KonamiDetector,
    /// The honeycomb shown over the active pane once the Konami code is typed.
    honeycomb: Option<Honeycomb>,
    /// Decoration of the window title for the special day today, `None` on an
    /// ordinary day.
    today: Option<Decoration>,
    /// Next local midnight, when `today` is computed again; `None` if the local time is
    /// unknown.
    midnight: Option<Instant>,
    /// The presentation mode, `None` while it is off. It lies over the window: no size,
    /// zoom or setting is changed, and it is not saved.
    presentation: Option<presentation::Presentation>,
    /// `[presentation]`.
    presentation_config: PresentationConfig,
    /// Which notices raise a desktop notification.
    notifications: NotificationsConfig,
    /// What the header bars of the blocks show, given to the timeline of each pane.
    /// `scrollback.standard_marks`, given to the timeline of each pane.
    standard_marks: bool,
    blocks: BlocksConfig,
    /// Hands the notifications and the badge to the desktop.
    notifier: Notifier,
    /// Unseen notices shown on the window's icon.
    badge: Badge,
    /// Attention requests of the window already made.
    attention: Bucket,
    /// Origin of the indeterminate progress animation (see
    /// [`ProgressView::new`](crate::terminal::progress::ProgressView::new)).
    progress_epoch: Instant,
    /// Shows the progress of the active tab on the window's icon.
    taskbar: Taskbar,
    /// The window is the quick terminal: closing it hides it instead of exiting.
    quick: bool,
    /// Set when the quick terminal's last pane or window was closed: `App` hides it and
    /// starts it over after the event.
    quick_closed: bool,
    /// Whether the input method is allowed in the terminal (`[keyboard] ime`).
    ime_allowed: bool,
    /// Text being composed by the input method, and what it is typed into.
    ime: Composition<keyboard::ImeTarget>,
    /// Rectangle given to the input method last for its candidate window, `None` until
    /// one is given again.
    ime_area: Option<ime::CursorArea>,
    /// Where the text field of the open egui overlay, else of the focused search bar,
    /// asks for the candidate window of the input method, in window pixels, as last
    /// drawn.
    field_ime_area: Option<Rect>,
    /// Keeps the layout of the window on the multiplexing server.
    layout_sync: attach::LayoutSync,
    /// `window.on_close`: what closing the window does to its running programs.
    on_close: OnClose,
    /// `clipboard.program_write`: what a program which copies text may do.
    program_write: ProgramWrite,
    /// `clipboard.confirm_paste`: asks before a paste which may run lines at once.
    confirm_paste: bool,
    /// `[ssh]`: the integration mode of each host.
    ssh: SshConfig,
    /// The `ssh` commands waiting for the mode dialog.
    ssh_requests: ssh::ModeRequests,
    /// The window closes with its programs left running on the server: it detaches
    /// instead of closing them.
    keep_programs: bool,
    /// The window closes for another process to reopen it, and how (see
    /// [`Session::restart`]).
    /// The snapshot file of this window in the session folder, when it is saved.
    session_file: Option<std::path::PathBuf>,
    restart: Option<restart::Reopen>,
    /// The multiplexing server closed the connection, and the window does not restart
    /// for it: its panes end (see [`Session::follow_server`]).
    server_lost: bool,
}

impl Session {}

#[cfg(test)]
mod tests;
