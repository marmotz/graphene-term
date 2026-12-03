//! Window and event handling.

mod application;
mod attach;
mod geometry;
mod hotkey;
mod notices;
mod panes;
mod quick;
mod refresh;
mod terminal_events;
pub use self::application::*;
use self::attach::{Attaching, LayoutSync, spawn_attached_window};
use self::quick::{QuickState, WindowMode};

mod copy_paste;
mod hover;
mod keyboard;
mod overlays;
mod pane_drag;
mod pointer;
mod redraw;
mod settings_tab;

use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use alacritty_terminal::event::Event as TermEvent;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Config as TermConfig, TermMode};
#[cfg(target_os = "linux")]
use arboard::{GetExtLinux, LinuxClipboardKind, SetExtLinux};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{ImePurpose, Window, WindowId};

use crate::config::edit::ConfigEdit;
use crate::config::watcher;
use crate::config::{
    self, Config, ConfigError, FontConfig, MAX_FONT_SIZE, MIN_FONT_SIZE, NotPrivateDir,
    NotificationsConfig, OnClose, RateLimit, StartupMode, ThemeConfig, WindowConfig,
};
use crate::easter_eggs::secrets::{self, Secret};
use crate::easter_eggs::{
    self,
    art::ArtLayout,
    honeycomb::Honeycomb,
    konami::KonamiDetector,
    special_days::{self, Decoration},
};
use crate::i18n::{self, ConfigMsg, Exit, Lang, Msg};
use crate::input::ime::{self, Composition};
use crate::input::input_editor;
use crate::input::keybindings::Keybindings;
use crate::input::mouse;
use crate::input::{self, Action, Delivery};
use crate::perf;
use crate::platform::clipboard::{self, Content};
use crate::platform::notifications::backend::{Command as NotificationCommand, Notifier};
use crate::platform::notifications::limit::Bucket;
use crate::platform::notifications::{self, Badge, Notice};
use crate::platform::opener;
use crate::platform::taskbar::Taskbar;
use crate::renderer::banner::{
    self, Banner, BannerHit, BannerLayout, Shown, UpdateBanner, UpdateEffect,
};
use crate::renderer::chrome;
use crate::renderer::chrome::command_palette::{
    self, Command, CommandPalette, Outcome, PaletteHit, PaletteLayout,
};
use crate::renderer::chrome::context_menu::{
    self, BlockState, Command as MenuCommand, ContextMenu, MenuContext, MenuHit, MenuLayout,
};
use crate::renderer::chrome::dialog::{
    Answer, CloseRequest, ConfirmClose, DialogHit, DialogLayout, Target,
};
use crate::renderer::chrome::pane_bar::{self, PaneBarAction, PaneBarHit, PaneBarLayout};
use crate::renderer::chrome::rename_tab::{RenameOutcome, RenameTab, RenameTabLayout};
use crate::renderer::chrome::search_bar::{SearchBarHit, SearchBarLayout};
use crate::renderer::chrome::search_field::SearchField;
use crate::renderer::chrome::tab_bar::{self, TabBarHit, TabBarLayout, UiMetrics};
use crate::renderer::chrome::tooltip::TooltipLayout;
use crate::renderer::cursor_blink::CursorBlink;
use crate::renderer::frame::{Frame, FrameBanner, INACTIVE_PANE_DIM};
use crate::renderer::frame_cache::FrameCache;
use crate::renderer::graphics;
use crate::renderer::{self, FontOptions, Glyphs, Gpu, PaneFrame, Renderer, UiFont};
use crate::search;
use crate::search::pane_search::{self, BarKey};
use crate::search::selection::{self, ClickTracker};
use crate::settings::{self, LoadErrors, SettingsTab};
use crate::state::session::{Placement, SESSION_VERSION, SessionSaver, WindowKind, WindowSnapshot};
use crate::state::window_state::{self, WindowState};
use crate::terminal::layout::{CellSize, GridLayout, Hit, Rect};
use crate::terminal::links::{self, Link};
use crate::terminal::pane::{self, Hold, HoldStep, Pane};
use crate::terminal::progress::{self, Progress, ProgressColors, ProgressState, ProgressView};
use crate::terminal::{EventProxy, Host, PaneId, Terminal, UserEvent};
use crate::theme;
use crate::theme::appearance::{self, Appearance};
use crate::theme::palette::Palette;
use crate::timeline::block_actions::{Direction, Part};
use crate::timeline::view::RowSource;
use crate::update::checker::Checker;
use crate::workspace::drop::{self, DropTarget};
use crate::workspace::tree::{Axis, Geometry, Layout, NodePath};
use crate::workspace::{
    self, DIVIDER_THICKNESS, ProgressSource, RESIZE_STEP_CELLS, TabBarPosition, Workspace,
};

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
    /// Tab `index` of the bar being moved, grabbed `grab_offset` pixels right of its
    /// left edge.
    Tab { index: usize, grab_offset: f32 },
    /// A pane grabbed by its title bar: pending until the pointer moves past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`], then dragged onto a drop target.
    Pane {
        pane: PaneId,
        /// Where the title was pressed.
        press: PhysicalPosition<f64>,
        started: bool,
        /// The tab was zoomed when the drag started: restored on cancel.
        was_zoomed: bool,
        /// Tab of the bar under the pointer and since when, for the switch after
        /// [`drop::TAB_HOVER_DELAY`].
        tab_hover: Option<(usize, Instant)>,
        /// Where the pane would land if released now.
        target: Option<DropTarget>,
    },
    /// A left press with `Ctrl` in the content of a pane, never reported to the
    /// application: a click toggles the pane in the broadcast set; a drag past
    /// [`pane_bar::PANE_DRAG_THRESHOLD`] outside the captured areas becomes a rectangular
    /// selection, and does nothing inside them.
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
    /// The command palette.
    Palette(CommandPalette),
    /// The box renaming a tab.
    RenameTab(RenameTab),
    /// A context menu.
    Menu(ContextMenu),
    /// The ASCII drawing of graphene.
    Art,
}

/// A theme of the context menu previewed in the terminal, and the colors to restore
/// when the menu closes without choosing it.
#[derive(Debug, Clone)]
struct MenuTheme {
    name: String,
    saved: Palette,
    /// Whether the panes had scanlines before the preview.
    saved_scanlines: bool,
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
    window: Arc<Window>,
    /// Hands the events of new panes' terminals to the event loop.
    proxy: EventLoopProxy<UserEvent>,
    /// Terminal settings new panes are spawned with.
    term_config: TermConfig,
    /// Where the panes run their programs: the multiplexing server, or this process.
    host: Host,
    renderer: Renderer,
    workspace: Workspace<Pane>,
    /// Mouse gesture in progress.
    drag: Option<Drag>,
    /// Box open over the window, taking the keyboard and the mouse.
    overlay: Option<Overlay>,
    palette: Palette,
    /// The theme of the context menu previewed in the terminal.
    menu_theme: Option<MenuTheme>,
    /// Theme settings and system appearance used by the menu.
    theme: ThemeConfig,
    appearance: Appearance,
    clipboard: Option<arboard::Clipboard>,
    focused: bool,
    /// Blink phase of the active pane's cursor.
    cursor_blink: CursorBlink,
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
    /// Link under the mouse, Graphene's or not (see [`Session::active_link`]).
    hovered_link: Option<HoveredLink>,
    /// Left press on a link, until its release.
    link_press: Option<LinkPress>,
    /// Clicks on the pane bars, per pane: a double click on a title toggles the zoom.
    pane_bar_clicks: ClickTracker<PaneId>,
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
    /// Title last applied to the window.
    window_title: String,
    /// Configuration error banner; `None` once dismissed or without error.
    config_banner: Option<Banner>,
    /// Whether the banner saying that the programs stop with the window shows: the
    /// panes run in this process, and the user did not close it.
    local_banner: bool,
    /// Runtime folder whose refusal made the panes run in this process, named by that
    /// banner.
    runtime_refusal: Option<NotPrivateDir>,
    /// Update banner: the newer release reported by the check thread.
    update: UpdateBanner,
    /// Tag the user just chose to ignore, forwarded to the update check thread.
    ignored_tag: Option<String>,
    lang: Lang,
    /// Edge of the window the tab bar sits on.
    tab_position: TabBarPosition,
    /// Shortcuts of the application actions.
    keybindings: Keybindings,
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
    /// Set by [`Action::OpenSettings`] and the settings tab of the bar: [`App`], which
    /// holds the configuration, opens the tab after the event.
    settings_requested: bool,
    /// The settings tab, while it is the one shown; the active tab of the workspace is
    /// the terminal tab shown again once it is left.
    settings: Option<SettingsTab>,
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
    /// Origin of the indeterminate progress animation (see [`ProgressView::new`]).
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
    /// The window closes with its programs left running on the server: it detaches
    /// instead of closing them.
    keep_programs: bool,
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
