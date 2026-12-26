//! Window and event handling.

mod application;
mod assistant_panel;
mod attach;
mod control;
mod geometry;
mod hotkey;
mod notices;
mod panes;
mod quick;
mod refresh;
mod restart;
mod terminal_events;
pub use self::application::{GridSize, Program, run, run_quick};

mod copy_paste;
mod effects;
mod egui;
mod export;
mod help_panel;
mod hints;
mod hover;
mod key_hints;
mod key_state;
mod keyboard;
mod layouts;
mod overlays;
mod pane_drag;
mod pointer;
mod redraw;
mod rules;
mod settings_tab;
mod ssh;
mod tips;
mod tmux;
mod tmux_actions;

use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::index::Point;
use alacritty_terminal::term::Config as TermConfig;
use winit::dpi::LogicalSize;
use winit::dpi::PhysicalPosition;
use winit::event_loop::EventLoopProxy;
use winit::keyboard::ModifiersState;
use winit::window::Window;

use crate::config::rules::Rule;
use crate::config::{HintsConfig, LinksConfig};
use crate::config::{
    NotPrivateDir, NotificationsConfig, OnClose, SnippetsConfig, SshConfig, ThemeConfig,
};
use crate::easter_eggs::{honeycomb::Honeycomb, konami::KonamiDetector, special_days::Decoration};
use crate::help::HelpPanel;
use crate::help::tips::Tips;
use crate::help::welcome::WelcomeGate;
use crate::i18n::Lang;
use crate::input::ime::{self, Composition};
use crate::input::keybindings::Keybindings;
use crate::perf;
use crate::platform::notifications::Badge;
use crate::platform::notifications::backend::Notifier;
use crate::platform::notifications::limit::Bucket;
use crate::platform::taskbar::Taskbar;
use crate::renderer::Renderer;
use crate::renderer::banner::{Banner, RestartBanner, SshUnsupported, UpdateBanner};
use crate::renderer::chrome;
use crate::renderer::chrome::command_palette::CommandPalette;
use crate::renderer::chrome::context_menu::ContextMenu;
use crate::renderer::chrome::dialog::{ConfirmClose, SshModeRequest};
use crate::renderer::chrome::name_box::NameBox;
use crate::renderer::chrome::tip::{TipHit, TipLayout};
use crate::renderer::chrome::tmux_card::TmuxCardLayout;
use crate::renderer::cursor_blink::CursorBlink;
use crate::renderer::egui_layer::EguiLayer;
use crate::renderer::frame_cache::FrameCache;
use crate::search::selection::ClickTracker;
use crate::settings::SettingsTab;
use crate::snippets::Snippet;
use crate::snippets::fill::SnippetFill;
use crate::terminal::appearance::Appearances;
use crate::terminal::links::{self, Link};
use crate::terminal::pane::Pane;
use crate::terminal::path_lookup::{BatchKey, FoundPath, PathKey, PathLookup};
use crate::terminal::{Host, PaneId, UserEvent};
use crate::theme::appearance::Appearance;
use crate::theme::palette::Palette;
use crate::timeline::BlockId;
use crate::timeline::structured::worker::StructuredWorker;
use crate::timeline::triggers::Triggers;
use crate::timeline::view::RowSource;
use crate::workspace::drop::DropTarget;
use crate::workspace::tmux::{Border, PaneSize};
use crate::workspace::tree::{Axis, NodePath};
use crate::workspace::{TabBarPosition, Workspace};

const DEFAULT_TITLE: &str = "Graphene Term";

/// How long startup waits for the system appearance, so the first window opens with
/// the right `light`/`dark` theme. Without answer, it opens with the dark one and
/// switches when the answer comes.
const APPEARANCE_STARTUP_WAIT: Duration = Duration::from_millis(200);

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
    /// A pane grabbed by its title bar: pending until the pointer moves past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`](chrome::pane_bar::PANE_DRAG_THRESHOLD), then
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
    /// A left press with `Ctrl` in the content of a pane, never reported to the
    /// application: a click toggles the pane in the broadcast set; a drag past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`](chrome::pane_bar::PANE_DRAG_THRESHOLD) outside
    /// the captured areas becomes a rectangular selection, and does nothing inside them.
    BroadcastClick {
        pane: PaneId,
        /// Where the content was pressed.
        press: PhysicalPosition<f64>,
        /// The press was in an area the application owns.
        captured: bool,
    },
}

/// Grid cell under the mouse: its pane, the grid shown there and the point in it.
type HoverCell = (PaneId, RowSource, Point);

/// The link under the mouse, in the grid shown by `source` in the pane `pane`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HoveredLink {
    pane: PaneId,
    source: RowSource,
    link: Link,
}

/// The path lookup of the word under the pointer, and its answer once received.
struct PathHover {
    key: PathKey,
    found: Option<FoundPath>,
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
    /// The question before the layout of this name is replaced.
    ReplaceLayout(String),
    /// The form filling the parameters of a snippet.
    SnippetPopup(SnippetFill),
    /// A context menu.
    Menu(ContextMenu),
    /// The ASCII drawing of graphene.
    Art,
    /// The export window, drawn in the egui layer.
    Export(Box<export::ExportWindow>),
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

/// What the settings tab is asked to open on.
#[derive(Debug)]
enum SettingsRequest {
    Open,
    /// The trigger editor, on a new trigger looking for `pattern`.
    NewTrigger {
        pattern: String,
    },
}

struct Session {
    window: Arc<Window>,
    /// Hands the events of new panes' terminals to the event loop.
    proxy: EventLoopProxy<UserEvent>,
    /// Terminal settings new panes are spawned with.
    term_config: TermConfig,
    /// The compiled triggers, given to the timeline of each pane.
    triggers: Triggers,
    /// Where the panes run their programs: the multiplexing server, or this process.
    host: Host,
    renderer: Renderer,
    workspace: Workspace<Pane>,
    /// Mouse gesture in progress.
    drag: Option<Drag>,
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
    /// Grid cell `hovered_link` was looked up for; `None` off the cells.
    hovered_cell: Option<HoverCell>,
    /// Card under the pointer, which offers to mark its block.
    hovered_card: Option<(PaneId, BlockId)>,
    /// The assistant button under the pointer.
    hovered_assistant: Option<(PaneId, BlockId)>,
    /// Link under the mouse, Graphene's or not (see [`Session::active_link`]).
    hovered_link: Option<HoveredLink>,
    /// Lookup of the path under the pointer, kept during a press on it.
    path_hover: Option<PathHover>,
    /// The `path-lookup` thread of the window.
    lookup: PathLookup,
    /// The `structured` thread of the window.
    structured: StructuredWorker,
    /// Whether paths are detected, and the rules opening files.
    links: LinksConfig,
    /// The `[hints]` settings, taken by the next hint mode.
    hints: HintsConfig,
    /// Number of the last entry in the hint mode, which keys its path lookup.
    hint_entries: u64,
    /// What the hint mode waiting for its paths read from the screen.
    hint_lookup: Option<(BatchKey, hints::Detection)>,
    /// The pane and targets of the open action menu of the hint mode.
    hint_menu: Option<(PaneId, Vec<hints::Target>)>,
    /// When the help of the hint mode started to appear.
    hint_help_since: Option<Instant>,
    /// Whether that appearance still redraws.
    hint_help_fading: bool,
    /// Left press on a link, until its release.
    link_press: Option<LinkPress>,
    /// Clicks on the pane bars, per pane: a double click on a title toggles the zoom.
    pane_bar_clicks: ClickTracker<PaneId>,
    /// Clicks on the bookmark names: a double click opens the box naming it.
    bookmark_name_clicks: ClickTracker<(PaneId, BlockId)>,
    /// Clicks on the tabs, per index: a double click on a tab opens its rename box.
    tab_bar_clicks: ClickTracker<usize>,
    /// Fraction of a font size step left by the pixel deltas of `Ctrl`+wheel.
    font_wheel_accumulator: f64,
    /// Whether the link tooltip stays hidden: set by the wheel, cleared when the mouse
    /// moves.
    tooltip_hidden: bool,
    /// Pointer shape last applied to the window; `None` before the first update.
    pointer: Option<winit::window::CursorIcon>,
    /// Close button of a tab or a pane bar, or `+` button, under the mouse: drawn
    /// hovered.
    hovered_button: Option<chrome::ChromeButton>,
    /// The pointer is on the label of a structured view that warns of its size.
    slow_view_hovered: bool,
    /// Title last applied to the window.
    window_title: String,
    /// Configuration error banner; `None` once dismissed or without error.
    config_banner: Option<Banner>,
    /// The last `ssh` host without command blocks, shown by a banner until closed.
    ssh_unsupported: Option<SshUnsupported>,
    /// The version of the last tmux too old for its control mode, `None` inside when it is
    /// unreadable; shown by a banner until closed.
    tmux_too_old: Option<Option<String>>,
    /// The cards of the tmux control panes as drawn last, for the mouse.
    tmux_cards_drawn: Vec<TmuxCardLayout>,
    /// The control pane of the tmux tab under the mouse, whose tooltip shows.
    hovered_tmux_tab: Option<PaneId>,
    /// Whether the banner saying that the programs stop with the window shows: the
    /// panes run in this process, and the user did not close it.
    local_banner: bool,
    /// Runtime folder whose refusal made the panes run in this process, named by that
    /// banner.
    runtime_refusal: Option<NotPrivateDir>,
    /// Banner of a newer version installed while this process runs.
    restart_banner: RestartBanner,
    /// Update banner: the newer release reported by the check thread.
    update: UpdateBanner,
    /// Tag the user just chose to ignore, forwarded to the update check thread.
    ignored_tag: Option<String>,
    lang: Lang,
    /// Edge of the window the tab bar sits on.
    /// `profiles.default`: the profile of the panes opened without one.
    default_profile: Option<String>,
    /// `[[profiles.rules]]`.
    rules: Vec<Rule>,
    tab_position: TabBarPosition,
    /// Shortcuts of the application actions.
    keybindings: Keybindings,
    /// Sequence being typed or mode being active.
    keys: key_state::KeyState,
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
    /// Last inner size seen while the window was not maximized, in logical pixels:
    /// winit has no getter for the size a maximized window is restored to.
    restore_size: LogicalSize<u32>,
    /// Set by [`Action::OpenSettings`](crate::input::Action::OpenSettings), the settings
    /// tab of the bar and [`Action::CreateTrigger`](crate::input::Action::CreateTrigger): [`App`](application::App), which holds the configuration,
    /// opens the tab after the event.
    settings_requested: Option<SettingsRequest>,
    /// The section the settings tab shows once [`Self::settings_requested`] opened it:
    /// "Edit" of the help's cheat sheet asks for the shortcuts.
    settings_section: Option<crate::i18n::SettingsSection>,
    /// The settings tab, while it is the one shown; the active tab of the workspace is
    /// the terminal tab shown again once it is left.
    settings: Option<SettingsTab>,
    /// Where the user was in the settings tab when it was left last, for the next
    /// opening; never written to disk.
    settings_memory: crate::settings::ViewMemory,
    /// The egui layer the settings tab, the help panel and the export window are drawn
    /// in, while one of them is shown: no GPU resources are held for egui otherwise.
    egui: Option<EguiLayer>,
    /// The help panel, on the right of the window while it is open.
    help: HelpPanel,
    /// The assistant panel, beside the terminal while it is open.
    assistant: assistant_panel::AssistantUi,
    /// Whether the window opened the welcome page at its first appearance.
    welcome: WelcomeGate,
    /// The contextual tips: what triggers them, the one shown.
    tips: Tips,
    /// The bubble of the tip as drawn last, for the mouse.
    tip_drawn: Option<TipLayout>,
    /// What of the bubble is under the mouse, drawn hovered.
    tip_hovered: Option<TipHit>,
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
    /// Which notices raise a desktop notification.
    notifications: NotificationsConfig,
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
    /// Whether the input method is allowed in the terminal (`[keyboard] ime`); the
    /// settings tab hands it to egui while shown.
    ime_allowed: bool,
    /// Text being composed by the input method, and what it is typed into.
    ime: Composition<keyboard::ImeTarget>,
    /// Rectangle given to the input method last for its candidate window, `None` until
    /// one is given again.
    ime_area: Option<ime::CursorArea>,
    /// Keeps the layout of the window on the multiplexing server.
    layout_sync: attach::LayoutSync,
    /// `window.on_close`: what closing the window does to its running programs.
    on_close: OnClose,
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
mod tests {
    #[test]
    fn the_menu_theme_is_shown_then_restored() {
        use super::{MenuThemeStep, menu_theme_step};
        assert_eq!(menu_theme_step(None, None), MenuThemeStep::Keep);
        assert_eq!(
            menu_theme_step(None, Some("dark")),
            MenuThemeStep::Show("dark")
        );
        assert_eq!(
            menu_theme_step(Some("dark"), Some("dark")),
            MenuThemeStep::Keep
        );
        assert_eq!(
            menu_theme_step(Some("dark"), Some("light")),
            MenuThemeStep::Show("light")
        );
        assert_eq!(menu_theme_step(Some("dark"), None), MenuThemeStep::Restore);
    }

    use super::*;

    #[test]
    fn theme_menu_writes_the_matching_appearance_key_when_following_system() {
        let theme = ThemeConfig {
            name: "base".to_owned(),
            light: Some("day".to_owned()),
            dark: Some("night".to_owned()),
            unlocked: Vec::new(),
        };
        assert_eq!(theme.active_key(Appearance::Light), &["theme", "light"]);
        assert_eq!(theme.active_key(Appearance::Dark), &["theme", "dark"]);
    }

    #[test]
    fn theme_menu_writes_name_when_not_following_system_appearance() {
        for theme in [
            ThemeConfig {
                name: "base".to_owned(),
                light: None,
                dark: None,
                unlocked: Vec::new(),
            },
            ThemeConfig {
                name: "base".to_owned(),
                light: Some("day".to_owned()),
                dark: None,
                unlocked: Vec::new(),
            },
            ThemeConfig {
                name: "base".to_owned(),
                light: None,
                dark: Some("night".to_owned()),
                unlocked: Vec::new(),
            },
        ] {
            for appearance in [Appearance::Light, Appearance::Dark] {
                assert_eq!(theme.active_key(appearance), &["theme", "name"]);
            }
        }
    }
}
