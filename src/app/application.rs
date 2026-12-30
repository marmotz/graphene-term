//! The application: its windows, their creation from the configuration, and the routing of the event loop to them.

use super::Overlay;
use super::SettingsRequest;
use super::assistant_panel::AssistantUi;
use super::banners::Banners;
use super::hints::HintState;
use super::hover::Hover;
use super::settings_link::SettingsLink;
use super::tmux::TmuxUi;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Instant, SystemTime};

use alacritty_terminal::event::Event as TermEvent;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{ImePurpose, Window, WindowAttributes, WindowId};

use crate::config::WindowStartup;
use crate::config::{
    self, Config, ConfigError, FontConfig, StartupMode, WindowConfig, profiles, watcher,
};
use crate::easter_eggs;
use crate::easter_eggs::konami::KonamiDetector;
use crate::easter_eggs::special_days;
use crate::help::HelpPanel;
use crate::help::onboarding::OnboardingGate;
use crate::help::tips::Tips;
use crate::i18n::{Lang, TerminalMsg};
use crate::input::ime::Composition;
use crate::input::keybindings::Keybindings;
use crate::input::mouse;
use crate::mux::control::ControlLaunch;
use crate::perf;
use crate::platform::keychain::SystemKeychain;
use crate::platform::notifications::limit::Bucket;
use crate::platform::notifications::{self, Badge};
use crate::quick_terminal::QuickCommand;
use crate::renderer::banner::{self, Banner, BannerLayout};
use crate::renderer::chrome::dialog::Target;
use crate::renderer::chrome::pane_bar;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::cursor_blink::CursorBlink;
use crate::renderer::frame_cache::FrameCache;
use crate::renderer::{FontOptions, Glyphs, Gpu, Renderer, UiFont};
use crate::search::selection::ClickTracker;
use crate::settings::{LoadErrors, SettingsWindow};
use crate::state::help::{self as help_state, HelpState};
use crate::state::history::history_dir;
use crate::state::history::writer::{self as history, History};
use crate::state::session::{SessionSaver, WindowKind, WindowSnapshot};
use crate::state::window_state::{self, WindowState};
use crate::terminal::appearance::Appearances;
use crate::terminal::layout::{CellSize, GridLayout, Rect};
use crate::terminal::pane::{Hold, Pane};
use crate::terminal::path_lookup::PathLookup;
use crate::terminal::{EventProxy, Host, Terminal, UserEvent};
use crate::theme;
use crate::theme::appearance::{self, Appearance, AppearanceState};
use crate::theme::palette::Palette;
use crate::timeline::structured::worker::StructuredWorker;
use crate::timeline::triggers::Triggers;
use crate::update;
use crate::update::checker::Checker;
use crate::update::installed;
use crate::workspace::Workspace;

use super::attach::{Attaching, LayoutSync, WindowGone, spawn_attached_window};
use super::layouts::{Opening, opening, restored_pane};
use super::panes::{PaneStart, launch_spec, with_program};
use super::quick::{QuickState, WindowMode};
use super::restart::{Plan, stops_programs};
use super::toast::ToastNotice;
use super::{APPEARANCE_STARTUP_WAIT, DEFAULT_TITLE, Session, control, hotkey, quick, redraw};

/// Window size asked on the command line, in cells of the first pane's grid. A
/// dimension left unset keeps the size from the configuration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GridSize {
    pub columns: Option<u16>,
    pub lines: Option<u16>,
}

/// A window asked from another one (`--new-window`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewWindow {
    /// Where its first shell starts (`--cwd`).
    pub cwd: Option<PathBuf>,
}

/// What [`run`] opens, as read from the command line.
#[derive(Debug, Default)]
pub struct LaunchOptions {
    pub program: Option<Program>,
    pub grid: GridSize,
    pub no_restore: bool,
    pub restore_session: Option<PathBuf>,
    pub attach: Option<u64>,
    pub layout: Option<String>,
    pub control: Option<ControlLaunch>,
    pub new_window: Option<NewWindow>,
    /// Size of the window of a dragged tab, which the cursor takes (`--follow-pointer`).
    pub follow_pointer: Option<(u32, u32)>,
}

/// The program run by the first pane instead of the shell (`-e`, `-E`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// The program then its arguments.
    pub argv: Vec<String>,
    /// `-E`: the pane stays open once the program ends, until a key is pressed.
    pub hold: bool,
}

impl GridSize {
    pub(super) fn is_set(self) -> bool {
        self.columns.is_some() || self.lines.is_some()
    }
}

/// Inner size of a window whose single pane shows `grid`, in physical pixels, for
/// cells of `cell` and `padding` around them, `chrome_height` being the height above
/// the grid (banner and pane bar). A dimension `grid` leaves unset keeps `current`.
pub(super) fn window_size_for_grid(
    grid: GridSize,
    current: PhysicalSize<u32>,
    cell: CellSize,
    padding: f32,
    chrome_height: f32,
) -> PhysicalSize<u32> {
    let (width, height) = GridLayout::rect_size(
        grid.columns.unwrap_or(1).into(),
        grid.lines.unwrap_or(1).into(),
        cell,
        padding,
    );
    PhysicalSize::new(
        if grid.columns.is_some() {
            width
        } else {
            current.width
        },
        if grid.lines.is_some() {
            height + chrome_height.ceil() as u32
        } else {
            current.height
        },
    )
}

/// Size and maximized state of the window of a launch: the ones of the window it
/// reopens (`restored`) whatever the startup mode, else [`initial_window`].
pub(super) fn launch_window(
    config: &WindowConfig,
    remembered: Option<WindowState>,
    restored: Option<WindowState>,
) -> (LogicalSize<u32>, bool) {
    match restored {
        Some(state) => (LogicalSize::new(state.width, state.height), state.maximized),
        None => initial_window(config, remembered),
    }
}

/// Size and maximized state of a new window, from `window.startup_mode`. `remembered`
/// is the last window closed, only read in `remember` mode.
pub(super) fn initial_window(
    config: &WindowConfig,
    remembered: Option<WindowState>,
) -> (LogicalSize<u32>, bool) {
    let configured = LogicalSize::new(config.width, config.height);
    match (config.startup_mode, remembered) {
        (StartupMode::Default, _) | (StartupMode::Remember, None) => (configured, false),
        (StartupMode::Maximized, _) => (configured, true),
        (StartupMode::Remember, Some(state)) => {
            (LogicalSize::new(state.width, state.height), state.maximized)
        }
    }
}

/// The grid font of the renderer for the configured `font`.
pub(super) fn font_options(font: &FontConfig) -> FontOptions {
    FontOptions {
        family: font.family.clone(),
        line_height: font.line_height,
        letter_spacing: font.letter_spacing,
        fallback: font.fallback.clone(),
        faces: font.faces.clone(),
        ligatures: font.ligatures,
        features: font.features.font_features(),
    }
}

/// Whether a reload from `old` to `new` changes the grid font, so it must be loaded
/// again (which drops the glyph caches).
pub(super) fn font_changed(old: &FontConfig, new: &FontConfig) -> bool {
    new.family != old.family
        || new.line_height != old.line_height
        || new.letter_spacing != old.letter_spacing
        || new.fallback != old.fallback
        || new.faces != old.faces
        || new.ligatures != old.ligatures
        || new.features != old.features
}

/// The earlier of two optional deadlines.
pub(super) fn earliest(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Longest wait for the history when the process ends.
const HISTORY_FLUSH: std::time::Duration = std::time::Duration::from_millis(500);

pub struct App {
    /// Size of the window of a dragged tab, which the cursor takes once shown.
    follow_pointer: Option<(u32, u32)>,
    /// Target of the Quit entry of the application menu, which holds it weakly.
    #[cfg(target_os = "macos")]
    quit_menu: Option<objc2::rc::Retained<crate::platform::app_menu::QuitTarget>>,
    pub(super) proxy: EventLoopProxy<UserEvent>,
    pub(super) config: Config,
    /// Palette of the configured theme.
    pub(super) palette: Palette,
    pub(super) session: Option<Session>,
    pub(super) update_checker: Checker,
    /// The thread recording the finished blocks.
    pub(super) history: History,
    /// The link to the settings process.
    pub(super) settings_link: SettingsLink,
    /// Tells when a newer version is installed; `None` without a path to the executable.
    installed: Option<installed::Monitor>,
    pub(super) error: Option<anyhow::Error>,
    /// Banner reporting the errors of the configuration and theme files.
    pub(super) config_banner: Option<Banner>,
    /// Errors of the last load of the configuration and theme files, shown by the
    /// settings tab.
    pub(super) load_errors: LoadErrors,
    /// System appearance, which picks the theme when following it.
    pub(super) appearance: AppearanceState,
    /// Whether the appearance thread runs: started once a configuration needs it.
    pub(super) appearance_watched: bool,
    /// Program given by `-e` or `-E`, run by the first pane instead of the shell; taken
    /// when that pane spawns.
    pub(super) first_program: Option<Program>,
    /// What the `graphene ctl` that started this window asked; taken when its pane
    /// spawns.
    pub(super) control: Option<ControlLaunch>,
    /// The directory the first shell starts in, over the one of its profile
    /// (`--cwd`).
    first_cwd: Option<PathBuf>,
    /// Size of the first window asked by `--columns` and `--lines`.
    pub(super) grid: GridSize,
    /// An ordinary window, or the quick terminal of `graphene --quick`.
    pub(super) mode: WindowMode,
    /// Exit code of the process once the event loop ends.
    pub(super) exit_code: i32,
    /// Global hotkey of the quick terminal process, created at its first registration.
    pub(super) hotkey: Option<crate::platform::hotkey::Hotkey>,
    /// Why the hotkey could not be registered, shown by the configuration banner.
    pub(super) hotkey_error: Option<ConfigError>,
    /// Whether the session supports the quick terminal (not Wayland), known once the
    /// event loop resumed.
    pub(super) quick_supported: bool,
    /// Saves the window to the session while it runs, when this launch takes part in it
    /// (see [`crate::state::session::participates`]).
    pub(super) session_saver: Option<SessionSaver>,
    /// What the window opens once it exists, instead of its single pane.
    pub(super) opening: Opening,
    /// The saved window this launch reopens, taken when the window is created.
    pub(super) restored: Option<WindowSnapshot>,
    /// The connection to the multiplexing server made before the window, to know which
    /// detached window it takes back; taken when the window is created.
    pub(super) host: Option<Host>,
    /// The detached window this launch takes back, taken when the window is created.
    pub(super) attaching: Option<Attaching>,
    /// The process to start once this one is done, to restart Graphene.
    restart: Option<Plan>,
    /// The changes since the last version run, to show in the first window that
    /// appears (see [`update::whats_new_due`]); taken when it does.
    whats_new: Option<update::Range>,
}

/// Whether the window is created transparent for a background `opacity`. Elsewhere
/// always: winit only honours it at creation on X11, and the opacity can change by hot
/// reload. On macOS only below 1.0, and updated on reload: a transparent window also
/// clears the background of the title bar.
pub(super) fn window_transparent(opacity: f32, macos: bool) -> bool {
    !macos || opacity < 1.0
}

/// Creates the GPU context of `window` while `work` runs, which overlaps the slowest
/// startup step with the others. On macOS in sequence: AppKit views, which the surface
/// is created on, belong to the main thread.
fn gpu_alongside<T>(
    window: Arc<Window>,
    display: winit::event_loop::OwnedDisplayHandle,
    work: impl FnOnce() -> T,
) -> (anyhow::Result<(Arc<Gpu>, wgpu::Surface<'static>)>, T) {
    if cfg!(target_os = "macos") {
        let value = work();
        return (pollster::block_on(Gpu::new(window, display)), value);
    }
    std::thread::scope(|scope| {
        let gpu = scope.spawn(|| pollster::block_on(Gpu::new(window, display)));
        let value = work();
        let gpu = gpu
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("GPU setup panicked")));
        (gpu, value)
    })
}

/// Whether the window opens maximized: a size asked on the command line wins, and the
/// quick terminal has its own place.
fn opens_maximized(maximized: bool, grid: GridSize, quick: bool) -> bool {
    maximized && !grid.is_set() && !quick
}

/// The attributes of every window, whatever its platform and mode.
fn base_window_attributes(
    title: &str,
    size: LogicalSize<u32>,
    maximized: bool,
    opacity: f32,
) -> WindowAttributes {
    Window::default_attributes()
        .with_title(title)
        .with_inner_size(size)
        .with_maximized(maximized)
        // Shown once the renderer is ready: until then, it would stay
        // empty, at its configured size before the window manager maximizes it.
        .with_visible(false)
        .with_transparent(window_transparent(opacity, cfg!(target_os = "macos")))
}

/// The size and state the window of a launch is created with.
#[derive(Debug, Clone, Copy)]
struct Frame {
    size: LogicalSize<u32>,
    maximized: bool,
    quick: bool,
}

/// What [`App::spawn_workspace`] returns.
type FirstWorkspace = (
    Glyphs,
    Workspace<Pane>,
    Host,
    Option<crate::mux::protocol::WindowId>,
);

/// What the earlier startup steps made, that the [`Session`] takes.
struct SessionParts {
    window: Arc<Window>,
    renderer: Renderer,
    workspace: Workspace<Pane>,
    host: Host,
    effects: super::effects::Effects,
    title: String,
    today: Option<special_days::Decoration>,
    frame: Frame,
}

impl App {
    pub(super) fn create_session(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> anyhow::Result<Session> {
        let restored = self.restored.take();
        let attach_only = self
            .attaching
            .as_ref()
            .is_some_and(|attaching| attaching.only);
        let mut frame = self.window_frame(restored.as_ref());
        let today = special_days::today();
        let title = special_days::titled(today.as_ref(), DEFAULT_TITLE);
        let attributes = self.window_attributes(event_loop, &title, &mut frame, restored.as_ref());
        let window = self.open_window(event_loop, attributes, frame)?;

        // The GPU context is created while the glyphs load and the shell starts: the
        // PTY reader thread then parses the shell output while the renderer is being
        // created, so the first frame shows it complete.
        let display = event_loop.owned_display_handle();
        let by_ctl = self.control.is_some();
        let (gpu, first_pane) = gpu_alongside(window.clone(), display.clone(), || {
            self.spawn_workspace(&window, restored.as_ref())
        });
        let (glyphs, workspace, host, attach): FirstWorkspace = first_pane?;
        let (gpu, surface) = gpu?;
        let mut renderer = Renderer::new(
            gpu,
            surface,
            window.clone(),
            display,
            glyphs,
            self.config.window.background_opacity,
        )?;
        let effects = self.load_effects(&mut renderer);

        // A window to attach is shown once it is: it may turn out to be gone.
        if !frame.quick && attach.is_none() {
            window.set_visible(true);
            perf::mark("window shown");
        }
        let mut session = self.build_session(SessionParts {
            window,
            renderer,
            workspace,
            host,
            effects,
            title,
            today,
            frame,
        });
        if restored.is_some() {
            // The restored panes were all given the size of a single pane.
            session.relayout();
        }
        // Replayed at their final size, the window having its final shape.
        if let Some(window) = attach {
            session.finish_attach(window, attach_only)?;
            if !frame.quick {
                session.window.set_visible(true);
                perf::mark("window shown");
            }
        }
        #[cfg(target_os = "linux")]
        if self.follow_pointer.is_some() {
            if let Err(error) = crate::platform::x11_window::follow_pointer(&session.window) {
                log::warn!("cannot hold the new window by the cursor: {error:#}");
            }
            session.watch_window_drag();
        }
        self.run_opening(&mut session, by_ctl)?;
        Ok(session)
    }

    /// The size and state of the window to create, from the startup mode, the saved
    /// window it reopens and the command line.
    fn window_frame(&self, restored: Option<&WindowSnapshot>) -> Frame {
        let remembered = match self.config.window.startup_mode {
            StartupMode::Remember => window_state::path().and_then(|file| WindowState::load(&file)),
            StartupMode::Default | StartupMode::Maximized => None,
        };
        let (size, maximized) = launch_window(
            &self.config.window,
            remembered,
            restored.map(|snapshot| snapshot.window),
        );
        let quick = matches!(self.mode, WindowMode::Quick(_));
        Frame {
            size,
            maximized: opens_maximized(maximized, self.grid, quick),
            quick,
        }
    }

    /// The attributes of the window to create. The quick terminal replaces the size of
    /// `frame` with the one of its placement.
    fn window_attributes(
        &self,
        event_loop: &ActiveEventLoop,
        title: &str,
        frame: &mut Frame,
        restored: Option<&WindowSnapshot>,
    ) -> WindowAttributes {
        let Frame {
            size,
            maximized,
            quick,
        } = *frame;
        let mut attributes = base_window_attributes(
            title,
            size,
            maximized,
            self.config.window.background_opacity,
        );
        // The quick terminal goes to its own place, from `[quick_terminal]`.
        if let Some((x, y)) = restored.filter(|_| !quick).and_then(|snapshot| {
            let monitors: Vec<String> = event_loop
                .available_monitors()
                .filter_map(|monitor| monitor.name())
                .collect();
            crate::state::session::restored_position(
                snapshot.placement.as_ref(),
                monitors.iter().map(String::as_str),
            )
        }) {
            attributes = attributes.with_position(PhysicalPosition::new(x, y));
        }
        if let Some((width, height)) = self.follow_pointer {
            attributes = attributes
                .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
                .with_maximized(false);
        }
        if quick {
            // Created at its place, hidden until a command shows it: the shell is
            // already running when it first appears.
            attributes = attributes
                .with_decorations(false)
                .with_window_level(winit::window::WindowLevel::AlwaysOnTop);
            // A dock window: window managers neither play their opening effect on it
            // nor keep it inside the screen, which would stop its slide. They do not
            // focus it either: the quick terminal takes the focus itself.
            #[cfg(target_os = "linux")]
            {
                use winit::platform::x11::{WindowAttributesExtX11, WindowType};
                attributes = attributes.with_x11_window_type(vec![WindowType::Dock]);
            }
            if let Some(placement) = quick::placement(event_loop, &self.config.quick_terminal) {
                frame.size = placement.logical;
                attributes = attributes
                    .with_inner_size(placement.size)
                    .with_position(placement.position);
            }
        }
        #[cfg(target_os = "linux")]
        {
            use crate::platform::app_id::APP_ID;
            use winit::platform::wayland::WindowAttributesExtWayland;
            // Sets the X11 class too. Qualified: the X11 trait has the same method.
            attributes = WindowAttributesExtWayland::with_name(attributes, APP_ID, APP_ID);
        }
        attributes
    }

    /// Creates the window and applies the settings winit only takes on a window.
    fn open_window(
        &self,
        event_loop: &ActiveEventLoop,
        attributes: WindowAttributes,
        frame: Frame,
    ) -> anyhow::Result<Arc<Window>> {
        let window = Arc::new(event_loop.create_window(attributes)?);
        // winit leaves the input method off: without it, no composition reaches the
        // window, and on macOS the dead keys do not combine.
        window.set_ime_allowed(self.config.keyboard.ime);
        window.set_ime_purpose(ImePurpose::Terminal);
        if frame.quick {
            quick::prepare_window(&window);
        }
        #[cfg(target_os = "linux")]
        if frame.maximized
            && let Err(error) = crate::platform::x11_window::preset_states(
                &window,
                &crate::platform::x11_window::MAXIMIZED,
            )
        {
            log::warn!("cannot open the window maximized: {error:#}");
        }
        perf::mark("window created");
        Ok(window)
    }

    /// Sets the effects of the theme and of `[effects]` on the renderer. Their errors
    /// join the configuration banner.
    fn load_effects(&mut self, renderer: &mut Renderer) -> super::effects::Effects {
        renderer.set_theme_effect(easter_eggs::window_effect(
            self.config.theme.active(self.appearance.effective()),
        ));

        let now = Instant::now();
        let mut effects = super::effects::Effects::new(now);
        let effect_errors = super::effects::load(
            &mut effects,
            &self.config.effects,
            config::config_dir().as_deref(),
            now,
            |slot, effect| super::effects::apply(renderer, &self.config.effects, slot, effect),
        );
        if !effect_errors.is_empty() {
            for error in effect_errors {
                if !self.load_errors.config.contains(&error) {
                    self.load_errors.config.push(error);
                }
            }
            self.config_banner = hotkey::config_banner(
                &self.load_errors,
                self.hotkey_error.as_ref(),
                self.config.language.resolve(Lang::detect),
            );
        }
        effects
    }

    /// Builds the [`Session`] around the window and its first panes.
    #[expect(
        clippy::too_many_lines,
        reason = "a single struct literal, one field after the other"
    )]
    fn build_session(&self, parts: SessionParts) -> Session {
        let SessionParts {
            window,
            renderer,
            workspace,
            host,
            effects,
            title,
            today,
            frame:
                Frame {
                    size,
                    maximized,
                    quick,
                },
        } = parts;
        let scale = window.scale_factor() as f32;
        let taskbar = crate::platform::taskbar::spawn(&window);
        #[cfg(target_os = "linux")]
        let wayland_drop =
            crate::platform::wayland_drop::WaylandDrop::spawn(&window, self.proxy.clone());
        let maximize_hold = maximized
            .then(|| redraw::MaximizeHold::new(size.to_physical(scale.into()), Instant::now()));

        let clipboard = arboard::Clipboard::new()
            .map_err(|e| log::warn!("clipboard unavailable: {e}"))
            .ok();
        let lang = self.config.language.resolve(Lang::detect);

        let mut session = Session {
            #[cfg(target_os = "linux")]
            wayland_drop,
            window,
            proxy: self.proxy.clone(),
            term_config: self.config.term_config(),
            triggers: Triggers::default().updated(&self.config.triggers, lang),
            banners: Banners {
                config: self.config_banner.clone(),
                local: host.is_local(),
                runtime_refusal: host.is_local().then(config::runtime_dir_refusal).flatten(),
                ..Banners::default()
            },
            host,
            renderer,
            workspace,
            drag: None,
            #[cfg(target_os = "linux")]
            window_drag: None,
            #[cfg(target_os = "linux")]
            published_tab_bar: None,
            overlay: None,
            palette: self.palette.clone(),
            appearances: Appearances::new(
                self.palette.clone(),
                config::config_dir(),
                std::env::var_os("HOME").map(PathBuf::from),
            ),
            menu_theme: None,
            theme: self.config.theme.clone(),
            appearance: self.appearance.effective(),
            theme_picked: false,
            clipboard,
            focused: true,
            focus_lost_at: None,
            watched: None,
            cursor_blink: CursorBlink::new(Instant::now()),
            effects,
            modifiers: ModifiersState::empty(),
            font_size: self.config.font.size,
            padding: self.config.window.padding,
            mouse_position: PhysicalPosition::default(),
            hover: Hover::default(),
            lookup: PathLookup::spawn(self.proxy.clone()),
            structured: StructuredWorker::spawn(self.proxy.clone()),
            links: self.config.links.clone(),
            hints: HintState::new(self.config.hints.clone()),
            link_press: None,
            pane_bar_clicks: ClickTracker::default(),
            tab_bar_clicks: ClickTracker::default(),
            bookmark_name_clicks: ClickTracker::default(),
            font_wheel_accumulator: 0.0,
            window_title: title,
            tmux: TmuxUi::default(),
            server_lost: false,
            lang,
            default_profile: self.config.profiles.default.clone(),
            rules: self.config.profiles.rules.clone(),
            tab_position: self.config.tab_position.into(),
            keybindings: Keybindings::for_window(&self.config),
            keys: Default::default(),
            copy_pane: None,
            sequence_timeout_ms: self.config.keyboard.sequence_timeout_ms,
            key_hints_delay_ms: self.config.keyboard.key_hints_delay_ms,
            snippets: self.config.snippets.clone(),
            first_frame: perf::FirstFrame::default(),
            redraw_stats: perf::RedrawStats::default(),
            redraw_at: None,
            maximize_hold,
            frames: FrameCache::default(),
            restore: WindowState {
                width: size.width,
                height: size.height,
                maximized,
            },
            history: self.history.clone(),
            settings_requested: None,
            settings_section: None,
            settings: None,
            settings_memory: Default::default(),
            egui: None,
            help: HelpPanel::default(),
            assistant: AssistantUi::new(self.config.ai.clone()),
            onboarding: OnboardingGate::default(),
            tips: Tips::new(
                self.config.help.tips,
                &help_state::path()
                    .map(|file| HelpState::load(&file).tips_seen)
                    .unwrap_or_default(),
            ),
            tip_drawn: None,
            tip_hovered: None,
            toasts: Default::default(),
            toasts_drawn: Vec::new(),
            toast_hovered: None,
            sized_by_grid: self.grid.is_set(),
            konami: KonamiDetector::default(),
            honeycomb: None,
            today,
            midnight: special_days::until_midnight().map(|left| Instant::now() + left),
            notifications: self.config.notifications.clone(),
            blocks: self.config.blocks,
            notifier: notifications::backend::spawn(
                self.proxy.clone(),
                crate::i18n::text(lang, &crate::i18n::Msg::Terminal(TerminalMsg::ShowPane)).into(),
            ),
            badge: Badge::default(),
            attention: Bucket::default(),
            progress_epoch: Instant::now(),
            taskbar,
            quick,
            quick_closed: false,
            closed: Default::default(),
            restoring: Vec::new(),
            ime_allowed: self.config.keyboard.ime,
            ime: Composition::default(),
            ime_area: None,
            field_ime_area: None,
            layout_sync: LayoutSync::default(),
            on_close: self.config.window.on_close,
            program_write: self.config.clipboard.program_write,
            confirm_paste: self.config.clipboard.confirm_paste,
            ssh: self.config.ssh.clone(),
            ssh_requests: Default::default(),
            keep_programs: false,
            restart: None,
            session_file: self
                .session_saver
                .as_ref()
                .map(|saver| saver.file().to_path_buf()),
        };
        let window = session.window.clone();
        // Created with the window: it draws the tab bar.
        session.egui = Some(Session::new_egui_layer(
            &window,
            &mut session.renderer,
            window.clone(),
            &session.palette,
        ));
        session
    }

    /// Restores or opens what the window shows instead of its single pane, `by_ctl`
    /// telling that `graphene ctl` waits for it.
    fn run_opening(&mut self, session: &mut Session, by_ctl: bool) -> anyhow::Result<()> {
        match std::mem::take(&mut self.opening) {
            Opening::Fresh => {}
            Opening::Layout(Some(name)) => {
                // Without its layout, the window is not the one `graphene ctl` waits for.
                if !session.open_layout(&name, true) && by_ctl {
                    session.host.close_window();
                    anyhow::bail!("the layout `{name}` cannot be opened");
                }
            }
            Opening::Layout(None) => session.show_no_default_layout(),
            Opening::Picker => session.open_startup_picker(),
        }
        Ok(())
    }

    /// Loads the glyphs of the first window, connects to the multiplexing server (unless
    /// the launch already did) and spawns the shells of its workspace there (in this
    /// process when the server cannot be reached): the panes of the detached window the
    /// launch takes back, whose server window is returned to attach once laid out; else
    /// the tabs of `restored` when given and at least one of their shells starts; else
    /// a single pane. [`WindowGone`] when the launch only opens for a detached window
    /// none of whose panes is left.
    #[expect(
        clippy::too_many_lines,
        reason = "sequential setup of the first workspace"
    )]
    fn spawn_workspace(
        &mut self,
        window: &Window,
        restored: Option<&WindowSnapshot>,
    ) -> anyhow::Result<(
        Glyphs,
        Workspace<Pane>,
        Host,
        Option<crate::mux::protocol::WindowId>,
    )> {
        let token = self.control.as_ref().map(|control| control.token);
        let host = self.host.take().unwrap_or_else(|| Host::connect(token));
        if let Some(connection) = host.connection() {
            let proxy = self.proxy.clone();
            connection.on_command(move |command| {
                if proxy.send_event(UserEvent::Control(command)).is_err() {
                    log::debug!("remote control: the window closes");
                }
            });
            let proxy = self.proxy.clone();
            connection.on_watching(move |watching| {
                if proxy.send_event(UserEvent::Watching(watching)).is_err() {
                    log::debug!("remote control: the window closes");
                }
            });
            let proxy = self.proxy.clone();
            connection.on_offered(move |window| {
                if proxy.send_event(UserEvent::Offered(window)).is_err() {
                    log::debug!("the window closes: the offered tab stays detached");
                }
            });
        }
        let scale = window.scale_factor() as f32;
        let mut glyphs = Glyphs::new(
            &font_options(&self.config.font),
            self.config.font.size * scale,
        );
        glyphs.set_ui_scale(scale);
        perf::mark("glyphs ready");

        let mut size = window.inner_size();
        // A single tab: no tab bar. A configuration error banner, or the one of programs
        // that stop with the window, is already shown; the update banner only comes
        // later, from the check thread.
        let banner_height = BannerLayout::stack_height(
            usize::from(self.config_banner.is_some()) + usize::from(host.is_local()),
            glyphs.cell_size(),
        );
        let ui = UiMetrics {
            line_height: glyphs.ui_line_height(UiFont::Chrome),
            scale,
        };
        if self.grid.is_set() {
            let target = window_size_for_grid(
                self.grid,
                size,
                glyphs.cell_size(),
                self.config.window.padding * scale,
                banner_height + pane_bar::height(ui),
            );
            // Applied later, with a `Resized` event, when the platform cannot resize at
            // once.
            size = window.request_inner_size(target).unwrap_or(target);
        }
        let (_, content) = pane_bar::split(
            banner::below_banner(Rect::from_size(size.width, size.height), banner_height),
            pane_bar::height(ui),
        );
        let layout = GridLayout::new(
            content,
            glyphs.cell_size(),
            self.config.window.padding * scale,
        );
        let attaching = self.attaching.take();
        let mut attach = None;
        let mut workspace = match (attaching, host.connection(), restored) {
            (Some(attaching), Some(connection), _) => {
                let workspace = self.attach_workspace(connection, &attaching, layout);
                if workspace.tabs().is_empty() && attaching.only {
                    return Err(WindowGone.into());
                } else if workspace.tabs().is_empty() {
                    // Every pane ended: a fresh shell in a window of its own.
                    connection.create_window(None)?;
                } else {
                    attach = Some(attaching.window);
                }
                workspace
            }
            (_, _, Some(snapshot)) => self.restore_workspace(&host, snapshot, layout),
            _ => Workspace::new(),
        };
        if workspace.tabs().is_empty() {
            let id = workspace.allocate_id();
            let program = self.first_program.take();
            let hold = program.as_ref().is_some_and(|program| program.hold);
            let start = self.control.take().map(|control| control.start);
            let (spec, profile) = launch_spec(
                config::config_dir().as_deref(),
                start
                    .as_ref()
                    .and_then(|start| start.launch.profile.as_deref()),
                self.config.profiles.default.as_deref(),
                None,
                std::env::var_os("HOME").map(PathBuf::from),
            );
            let (spec, title) = match start {
                Some(start) => (PaneStart::of(&start.launch).over(spec), start.title),
                None => (
                    PaneStart {
                        cwd: self.first_cwd.take().filter(|dir| dir.is_dir()),
                        ..PaneStart::default()
                    }
                    .over(with_program(spec, program.map(|program| program.argv))),
                    None,
                ),
            };
            let terminal = Terminal::spawn(
                &host,
                EventProxy::new(self.proxy.clone(), id),
                layout.window_size(),
                self.config.term_config(),
                spec,
            )?;
            let mut pane = Pane::new(id, terminal, layout, 0.0);
            pane.profile = profile;
            if hold {
                pane.hold = Hold::Armed;
            }
            workspace.new_tab(id, pane);
            if let Some(title) = title {
                workspace.rename_tab(workspace.active_index(), &title);
            }
        }
        workspace.set_progress_shown(self.config.window.progress);
        perf::mark("shell spawned");

        Ok((glyphs, workspace, host, attach))
    }

    /// The tabs of `snapshot`, each shell started in its saved directory (or its nearest
    /// parent still there) with `layout`, resized once the window lays them out. A shell
    /// that fails is logged and left out.
    fn restore_workspace(
        &self,
        host: &Host,
        snapshot: &WindowSnapshot,
        layout: GridLayout,
    ) -> Workspace<Pane> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let workspace = Workspace::restore(&snapshot.tabs, snapshot.active_tab, |id, saved| {
            restored_pane(
                host,
                EventProxy::new(self.proxy.clone(), id),
                layout,
                self.config.term_config(),
                home.clone(),
                id,
                saved,
            )
        });
        perf::mark("session restored");
        workspace
    }

    /// Reads the configuration and its theme again after a change on disk, and applies
    /// them to the open window.
    pub(super) fn reload_config(&mut self) {
        let (config, errors) = config::reload(&self.config);
        let (config, palette, _, load_errors) =
            with_theme(config, errors, self.appearance.effective());
        let old = std::mem::replace(&mut self.config, config);
        self.watch_appearance();
        self.history.configure(&self.config.history);
        self.palette = palette;
        self.load_errors = load_errors;
        self.register_hotkey();
        if hotkey::hidden_start_turned_on(&old.quick_terminal, &self.config.quick_terminal) {
            self.start_hidden_quick();
        }
        self.sync_autostart(Some(hotkey::effective_autostart(&old.quick_terminal)));
        // Before the banner: a user shader is read again and may fail.
        if let Some(session) = self.session.as_mut() {
            let errors = super::effects::load(
                &mut session.effects,
                &self.config.effects,
                config::config_dir().as_deref(),
                Instant::now(),
                |slot, effect| {
                    let renderer = &mut session.renderer;
                    super::effects::apply(renderer, &self.config.effects, slot, effect)
                },
            );
            self.load_errors.config.extend(errors);
        }
        let banner = hotkey::config_banner(
            &self.load_errors,
            self.hotkey_error.as_ref(),
            self.config.language.resolve(Lang::detect),
        );
        self.config_banner = banner.clone();
        let appearance = self.appearance.effective();
        if let Some(session) = self.session.as_mut() {
            for settings in session.settings_windows_mut() {
                settings.apply(
                    self.config.language.resolve(Lang::detect),
                    &self.config,
                    &self.load_errors,
                    appearance,
                );
            }
        }
        if let Some(session) = self.session.as_mut() {
            session.appearance = appearance;
            session.apply_config(&old, &self.config, &self.palette, banner);
            session.window.request_redraw();
            session
                .renderer
                .set_theme_effect(easter_eggs::window_effect(
                    self.config.theme.active(appearance),
                ));
            if old.updates != self.config.updates {
                self.update_checker.apply(&self.config.updates);
            }
        }
    }

    /// Starts the appearance thread when the configuration sets `light` and `dark` and it
    /// does not run yet. The returned receiver gets the first appearance read, so the
    /// first window can open with the right theme.
    pub(super) fn watch_appearance(&mut self) -> Option<mpsc::Receiver<Appearance>> {
        if self.appearance_watched || !self.config.theme.follows_appearance() {
            return None;
        }
        self.appearance_watched = true;
        let proxy = self.proxy.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        appearance::spawn(move |appearance| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "only the first value is waited for; a full or closed channel is fine"
            )]
            let _ = sender.try_send(appearance);
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = proxy.send_event(UserEvent::Appearance(appearance));
        });
        Some(receiver)
    }

    /// The banner of the version installed over this process, `None` to hide it.
    fn show_installed(&mut self, version: Option<semver::Version>) {
        if let Some(version) = &version {
            log::info!("Graphene {version} is installed, this process runs an older one");
        }
        if let Some(session) = self.session.as_mut() {
            session.banners.restart.set(version);
            // The banner may show or hide: the panes make room for it.
            session.relayout();
        }
    }

    /// A new system appearance: the theme is loaded again when it depends on it.
    pub(super) fn set_appearance(&mut self, appearance: Appearance) {
        if self.appearance.change(appearance) && self.config.theme.follows_appearance() {
            self.reload_config();
        }
    }

    /// Takes the theme picked in the menu or the settings since the last call: it
    /// replaces the high contrast theme, when one is shown.
    pub(super) fn take_theme_pick(&mut self) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if std::mem::take(&mut session.theme_picked) && self.appearance.pick_theme() {
            self.reload_config();
        }
    }

    /// Looks now whether a newer version was installed.
    pub(super) fn check_installed(&mut self) {
        if let Some(monitor) = self.installed.as_mut() {
            monitor.check(Instant::now());
        }
    }

    /// Writes the setting turning the history on once it can be, and shows where it
    /// stands in the settings tab.
    fn history_event(&mut self, event: history::Event) {
        if event == history::Event::Activated
            && let Some(dir) = config::config_dir()
            && let Err(error) = crate::settings::enable_history(&dir)
        {
            log::warn!("{}", error.text(Lang::EnUs));
        }
        if let Some(session) = self.session.as_mut() {
            session.history_event(event);
        }
    }

    /// Shows the settings tab of the window; it does nothing more when already shown.
    pub(super) fn open_settings(&mut self, event_loop: &ActiveEventLoop) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if session.settings.is_some() {
            return;
        }
        // Never both on screen.
        session.close_export();
        session.close_onboarding();
        session.close_history();
        let Some(dir) = config::config_dir() else {
            log::warn!("neither XDG_CONFIG_HOME nor HOME is set: no settings tab");
            return;
        };
        let memory = session.settings_memory.clone();
        let settings = self.settings_window(event_loop, dir, memory);
        if let (Some(settings), Some(session)) = (settings, self.session.as_mut()) {
            session.show_settings(settings);
        }
    }

    /// Gives the first steps window, once open, the settings drawing its fields.
    pub(super) fn equip_onboarding(&mut self, event_loop: &ActiveEventLoop) {
        let wanted = self.session.as_ref().is_some_and(|session| {
            matches!(&session.overlay, Some(Overlay::Onboarding(window)) if window.wants_settings())
        });
        let Some(dir) = config::config_dir().filter(|_| wanted) else {
            return;
        };
        let settings = self.settings_window(event_loop, dir, Default::default());
        if let (Some(settings), Some(session)) = (settings, self.session.as_mut())
            && let Some(Overlay::Onboarding(window)) = &mut session.overlay
        {
            window.set_settings(settings);
            session.window.request_redraw();
        }
    }

    /// The settings drawn in the window of the session, editing the files of `dir`.
    fn settings_window(
        &self,
        event_loop: &ActiveEventLoop,
        dir: PathBuf,
        memory: crate::settings::ViewMemory,
    ) -> Option<SettingsWindow> {
        let session = self.session.as_ref()?;
        let proxy = self.proxy.clone();
        let replies: crate::settings::Replies = std::sync::Arc::new(move |reply| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "it only fails once the application is closing"
            )]
            let _ = proxy.send_event(UserEvent::AssistantSettings(reply));
        });
        // The egui text is in the sans-serif family of this database, the font field
        // lists its monospaced ones.
        Some(SettingsWindow::open(
            event_loop,
            session.window.clone(),
            session.renderer.font_database(),
            self.config.language.resolve(Lang::detect),
            &self.config,
            &self.load_errors,
            self.appearance.effective(),
            dir,
            memory,
            replies,
            self.history.clone(),
        ))
    }

    /// Shows the settings tab when the last event asked for it.
    pub(super) fn open_requested_settings(&mut self, event_loop: &ActiveEventLoop) {
        let request = self
            .session
            .as_mut()
            .and_then(|session| session.settings_requested.take());
        let mut asked = request.is_some();
        if let Some(request) = request {
            self.open_settings(event_loop);
            if let SettingsRequest::NewTrigger { pattern } = request
                && let Some(settings) = self
                    .session
                    .as_mut()
                    .and_then(|session| session.settings.as_mut())
            {
                settings.new_trigger(pattern);
            }
        }
        if let Some(session) = self.session.as_mut()
            && let Some(section) = session.settings_section.take()
            && let Some(settings) = session.settings.as_mut()
        {
            settings.show_section(section);
            asked = true;
        }
        // Showing a section or a new trigger may ask something of the window.
        if let Some(session) = self.session.as_mut().filter(|_| asked) {
            session.follow_settings();
        }
    }

    pub(super) fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
        self.error = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.session.is_some() {
            return;
        }
        // winit installed its application menu before the first resume.
        #[cfg(target_os = "macos")]
        if self.quit_menu.is_none() {
            self.quit_menu = crate::platform::app_menu::take_over_quit(self.proxy.clone());
        }
        self.quick_supported = quick::quick_supported(event_loop);
        if self.quick_state().is_some() && !self.quick_supported {
            self.exit_code = crate::quick_terminal::control::WAYLAND_EXIT_CODE;
            return event_loop.exit();
        }
        match self.create_session(event_loop) {
            Ok(mut session) => {
                session.update_pointer();
                // The quick terminal appears when it is shown, hidden or not at launch.
                let visible = !session.quick;
                session.appear(visible);
                self.session = Some(session);
                if visible {
                    self.show_pending_whats_new();
                }
            }
            Err(error) if error.is::<WindowGone>() => {
                log::info!("no window to open: {error}");
                return event_loop.exit();
            }
            Err(error) => return self.fail(event_loop, error),
        }
        self.update_checker.apply(&self.config.updates);
        // The window is shown: a hidden quick terminal starts for the hotkey.
        self.start_hidden_quick();
        self.sync_autostart(None);
        if let Some(state) = self.quick_state() {
            let start_hidden = state.start_hidden;
            if let Err(error) = self.listen_quick() {
                return self.fail(event_loop, error);
            }
            if self.register_hotkey() {
                self.refresh_config_banner();
            }
            if !start_hidden {
                self.show_quick(event_loop);
            }
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // The last commands may still be on their way to the database.
        self.history.flush(HISTORY_FLUSH);
        // Its thread uses the display connection, which closes with the event loop.
        #[cfg(target_os = "linux")]
        if let Some(session) = self.session.as_mut() {
            session.wayland_drop = None;
        }
        // So does the clipboard of the egui layer.
        if let Some(session) = self.session.as_mut() {
            session.egui = None;
        }
        // The window closes: its programs stop, as they would in it, unless the user
        // kept them in the background. A crash never gets here, and leaves them running
        // in the server.
        let mut reopened = false;
        if let Some(session) = &self.session {
            if stops_programs(session.restart.as_ref(), session.keep_programs) {
                // Their programs go on in tmux.
                session.leave_tmux_sessions();
            }
            match &session.restart {
                Some(reopen) => {
                    reopened = session.hand_window_over(reopen);
                    self.restart = Some(Plan::new(&self.mode, reopen.clone()));
                }
                None if session.keep_programs => session.host.detach(),
                None => session.host.close_window(),
            }
        }
        if let Some(session) = &self.session
            && !session.sized_by_grid
            && self.mode == WindowMode::Normal
        {
            session.save_window_state();
        }
        if let Some(session) = &self.session
            && let Some(mut saver) = self.session_saver.take()
        {
            // A window still asking what to open leaves the last session as it was.
            if reopened || session.picker_open() {
                return saver.discard();
            }
            let closed_at = crate::state::session::unix_seconds(std::time::SystemTime::now());
            saver.finish(&session.window_snapshot(Some(closed_at)));
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if let Some(session) = self.session.as_ref() {
            session.sync_triggers();
            session.sync_history(&self.history);
            if session.sync_bars() {
                session.window.request_redraw();
            }
        }
        let deadline = self.session.as_mut().and_then(|session| {
            // The box which covered it may just have closed.
            session.offer_onboarding();
            let deadline = earliest(session.auto_scroll(now), session.animate(now));
            let deadline = earliest(deadline, session.blink(now));
            let deadline = earliest(deadline, session.stopwatch_tick(now));
            let deadline = earliest(deadline, session.fold_animate(now));
            let deadline = earliest(deadline, session.progress_tick(now));
            session.sync_taskbar();
            let deadline = earliest(deadline, session.notices_tick(now));
            let deadline = earliest(deadline, session.honeycomb_tick(now));
            let deadline = earliest(deadline, session.special_day_tick(now));
            let deadline = earliest(deadline, session.pane_drag_tick(now));
            let deadline = earliest(deadline, session.renderer.finish_presentation(now));
            let deadline = earliest(deadline, session.deferred_redraw(now));
            let deadline = earliest(deadline, session.effects_tick(now));
            let deadline = earliest(deadline, session.sync_layout(now));
            let deadline = earliest(deadline, session.tips_tick(now));
            let deadline = earliest(deadline, session.toast_tick(now));
            let deadline = earliest(deadline, session.select_all_tick(now));
            let deadline = earliest(deadline, session.rules_tick(now));
            let deadline = earliest(deadline, session.hint_tick(now));
            let deadline = earliest(deadline, session.keys_tick(now));
            let deadline = earliest(deadline, session.tmux_tick(now));
            #[cfg(target_os = "linux")]
            let deadline = earliest(deadline, session.window_drag_tick(now, event_loop));
            session.flush_panes();
            if !event_loop.exiting() {
                session.tell_changes(self.mode);
            }
            deadline
        });
        let deadline = earliest(deadline, self.quick_tick(event_loop, now));
        let deadline = earliest(
            deadline,
            self.installed.as_mut().map(|monitor| monitor.tick(now)),
        );
        let deadline = earliest(
            deadline,
            self.session
                .as_ref()
                .filter(|session| !session.picker_open())
                .zip(self.session_saver.as_mut())
                .map(|(session, saver)| saver.tick(now, || session.window_snapshot(None))),
        );
        let deadline = earliest(
            deadline,
            self.session
                .as_mut()
                .and_then(|session| session.egui.as_mut())
                .and_then(|layer| {
                    layer.wake(now);
                    layer.deadline()
                }),
        );
        self.equip_onboarding(event_loop);
        self.take_theme_pick();
        self.publish_state();
        event_loop.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::ConfigChanged => return self.reload_config(),
            UserEvent::Appearance(appearance) => return self.set_appearance(appearance),
            UserEvent::Quick(command) => return self.quick_command(event_loop, command),
            UserEvent::HotkeyFailed(id, error) => return self.hotkey_failed(id, error),
            UserEvent::Installed(version) => return self.show_installed(version),
            UserEvent::History(event) => return self.history_event(event),
            UserEvent::SettingsLink(incoming) => return self.follow_settings_link(incoming),
            UserEvent::Terminal(..)
            | UserEvent::Tmux(..)
            | UserEvent::Assistant(..)
            | UserEvent::AssistantLocality(..)
            | UserEvent::AssistantSettings(..)
            | UserEvent::Control(_)
            | UserEvent::Watching(_)
            | UserEvent::Offered(_)
            | UserEvent::PathFound { .. }
            | UserEvent::PathsFound { .. }
            | UserEvent::OpenFile { .. }
            | UserEvent::Structured(..)
            | UserEvent::StructuredLive(..)
            | UserEvent::StructuredCopy(_)
            | UserEvent::Update(_)
            | UserEvent::NotificationClicked(_)
            | UserEvent::FilesDropped { .. }
            | UserEvent::ExportPath { .. }
            | UserEvent::ShellNotStarted(_)
            | UserEvent::QuitRequested => {}
        }
        if let UserEvent::Control(command) = &event
            && let Some(command) = control::quick_command(&command.action)
        {
            self.quick_command(event_loop, command);
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        match event {
            UserEvent::Terminal(pane, event) => {
                if matches!(event, TermEvent::ChildExit(_) | TermEvent::Exit)
                    && session.follow_server(pane, event_loop, || {
                        self.installed
                            .as_mut()
                            .is_some_and(|monitor| monitor.newer_now(Instant::now()))
                    })
                {
                    return;
                }
                session.handle_terminal_event(pane, event, event_loop)
            }
            UserEvent::Tmux(pane, event) => session.handle_tmux_event(pane, &event),
            UserEvent::Assistant(pane, id, event) => session.assistant_event(pane, id, event),
            UserEvent::AssistantSettings(reply) => session.settings_reply(&reply),
            UserEvent::AssistantLocality(name, generation, locality) => {
                session.set_locality(name, generation, locality);
            }
            UserEvent::Control(command) => session.control(command, self.mode, event_loop),
            UserEvent::Watching(watching) => session.set_watched(watching, self.mode),
            UserEvent::Offered(window) => session.take_offered(window, &self.history),
            UserEvent::Update(release) => {
                session.banners.update.set(release);
                // The banner may show or hide: the panes make room for it.
                session.relayout();
            }
            UserEvent::NotificationClicked(pane) => session.notification_clicked(pane),
            // As the close button of the window: a running program asks first.
            UserEvent::QuitRequested => session.request_close(Target::Window, event_loop),
            UserEvent::FilesDropped { surface, paths } => session.drop_on_surface(surface, &paths),
            UserEvent::ExportPath { window, path } => session.export_path(window, path),
            UserEvent::ShellNotStarted(error) => {
                session.show_toast(ToastNotice::ShellNotStarted { error });
            }
            UserEvent::PathFound { key, found } => session.path_found(&key, found),
            UserEvent::PathsFound { key, found } => session.paths_found(key, &found),
            UserEvent::OpenFile { pane, plan } => session.open_planned(pane, plan),
            UserEvent::StructuredCopy(text) => {
                session.set_clipboard(Some(text));
            }
            UserEvent::Structured(pane, block, detection) => {
                if let Some(pane) = session.workspace.pane_mut(pane) {
                    pane.set_detection(block, detection);
                }
            }
            UserEvent::StructuredLive(pane, block, detection) => {
                if let Some(pane) = session.workspace.pane_mut(pane) {
                    pane.set_live_detection(block, detection);
                }
            }
            UserEvent::ConfigChanged
            | UserEvent::Appearance(_)
            | UserEvent::Quick(_)
            | UserEvent::HotkeyFailed(..)
            | UserEvent::Installed(_)
            | UserEvent::History(_)
            | UserEvent::SettingsLink(_) => {}
        }
        session.flush_panes();
        self.open_requested_settings(event_loop);
        self.reset_closed_quick(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // Before a frame of the first steps window just opened.
        self.equip_onboarding(event_loop);
        let session_window = self.session.as_ref().map(|session| session.window.id());
        match route(id, session_window) {
            Route::Session => {
                if let WindowEvent::Focused(focused) = event {
                    self.quick_focus_changed(focused);
                    if focused {
                        self.settings_link.focused(SystemTime::now());
                        self.check_installed();
                    }
                }
                if let WindowEvent::MouseInput {
                    state: winit::event::ElementState::Pressed,
                    ..
                } = event
                {
                    self.quick_clicked();
                }
                self.session_window_event(event_loop, event);
                self.open_requested_settings(event_loop);
                self.reset_closed_quick(event_loop);
            }
            Route::Unknown => {}
        }
    }
}

/// Window an event is delivered to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    /// The terminal window.
    Session,
    /// A window `App` does not know (already closed): the event is dropped.
    Unknown,
}

/// Routes an event of window `id`; `session` is the terminal window.
pub(super) fn route(id: WindowId, session: Option<WindowId>) -> Route {
    if session == Some(id) {
        Route::Session
    } else {
        Route::Unknown
    }
}

/// What a key event of the window is to the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyRoute {
    Press,
    Release,
    /// A key winit makes up when the window gains or loses the focus, which the user
    /// did not type: ignored both ways.
    Synthetic,
}

pub(super) fn key_route(state: ElementState, is_synthetic: bool) -> KeyRoute {
    match (state, is_synthetic) {
        (_, true) => KeyRoute::Synthetic,
        (ElementState::Pressed, false) => KeyRoute::Press,
        (ElementState::Released, false) => KeyRoute::Release,
    }
}

impl App {
    /// Handles an event of the terminal window.
    pub(super) fn session_window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: WindowEvent,
    ) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if !session.egui_window_event(&event, event_loop) {
            session.flush_panes();
            return;
        }

        match event {
            WindowEvent::CloseRequested => session.request_close(Target::Window, event_loop),
            WindowEvent::Resized(size) => {
                session.restore.follow_resize(
                    size.to_logical(session.window.scale_factor()),
                    session.window.is_maximized(),
                    session.window.fullscreen().is_some(),
                );
                session.renderer.resize(size.width, size.height);
                session.relayout();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let font_size = session.font_size;
                session.apply_font_size(font_size);
            }
            WindowEvent::Focused(focused) => {
                if session.focused && !focused {
                    session.focus_lost_at = Some(SystemTime::now());
                }
                session.focused = focused;
                if !focused {
                    session.cancel_pane_drag();
                    session.close_hints();
                    session.clear_composition();
                    session.forget_sent_keys();
                    session.reset_keys();
                }
                if let Some(pane) = session.workspace.active_pane()
                    && let Some(bytes) = mouse::focus_report(focused, pane.mode())
                {
                    pane.terminal.write(bytes);
                }
                session.clear_watched();
                session.window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                session.modifiers = modifiers.state();
                // `Ctrl` (`Cmd` on macOS) makes a link active where the application captures the mouse.
                if session.hover.link.is_some() {
                    session.update_pointer();
                    session.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => match key_route(event.state, is_synthetic) {
                KeyRoute::Press => session.key_press(&event, event_loop),
                KeyRoute::Release => session.key_release(&event),
                KeyRoute::Synthetic => {}
            },
            WindowEvent::Ime(ime) => session.ime_event(ime),
            WindowEvent::MouseWheel { delta, .. } => session.mouse_wheel(delta),
            WindowEvent::CursorMoved { position, .. } => {
                session.cursor_moved(position, event_loop);
            }
            WindowEvent::CursorLeft { .. } => session.cursor_left(),
            WindowEvent::MouseInput { state, button, .. } => {
                session.mouse_input(state, button, event_loop);
                if let Some(tag) = session.banners.ignored_tag.take() {
                    self.update_checker.ignore(&tag);
                }
            }
            WindowEvent::RedrawRequested => session.redraw(event_loop),
            WindowEvent::DroppedFile(path) => session.drop_file(&path),
            _ => {}
        }
        session.follow_ime_target();
        session.flush_panes();
    }
}

/// Loads the configuration file and its theme. Errors are logged and reported by the
/// returned banner.
pub(super) fn load_config() -> (Config, Palette, Option<Banner>, LoadErrors) {
    let (config, errors) = config::load();
    with_theme(config, errors, Appearance::default())
}

/// Loads the theme of `config`; `errors`, those of the configuration file, and the
/// theme's are logged, reported by the returned banner and returned apart.
pub(crate) fn with_theme(
    config: Config,
    errors: Vec<ConfigError>,
    appearance: Appearance,
) -> (Config, Palette, Option<Banner>, LoadErrors) {
    let name = config.theme.active(appearance);
    let (palette, theme_errors) = theme::load(name, config::config_dir().as_deref());
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let profile_errors = config::config_dir().map_or_else(Vec::new, |dir| {
        profiles::check(&dir, config.profiles.default.as_deref(), home.as_deref())
    });
    let all: Vec<ConfigError> = errors
        .iter()
        .chain(&theme_errors)
        // A profile may use the theme of the window.
        .chain(
            profile_errors
                .iter()
                .filter(|error| !theme_errors.contains(error)),
        )
        .cloned()
        .collect();
    for error in &all {
        log::warn!("{}", error.text(Lang::EnUs));
    }
    let load_errors = LoadErrors {
        config: errors,
        theme: theme_errors,
        profiles: profile_errors,
    };
    let lang = config.language.resolve(Lang::detect);
    (
        config,
        palette,
        Banner::config_errors(&all, lang),
        load_errors,
    )
}

pub fn run(options: LaunchOptions) -> anyhow::Result<()> {
    let LaunchOptions {
        program: first_program,
        grid,
        no_restore,
        restore_session,
        attach,
        layout,
        control,
        new_window,
        follow_pointer,
    } = options;
    installed::remember();
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    let ended = run_app(
        event_loop,
        WindowMode::Normal,
        first_program,
        grid,
        Restore {
            no_restore,
            handed_over: restore_session,
            attach: attach.map(crate::mux::protocol::WindowId),
            layout,
            control,
            new_window,
            follow_pointer,
        },
    )?;
    if let Some(plan) = ended.restart {
        plan.launch();
    }
    Ok(())
}

/// How the application ended.
#[derive(Debug, Default)]
struct Ended {
    /// Exit code of the process.
    code: i32,
    /// The process to start in place of this one.
    restart: Option<Plan>,
}

/// How a launch takes part in the session restoration.
#[derive(Debug, Default)]
struct Restore {
    /// `--no-restore`: out of the session.
    no_restore: bool,
    /// `--restore-session <file>`: the saved window this launch reopens.
    handed_over: Option<PathBuf>,
    /// `--attach <window>`: the only detached window this launch takes back, handed over
    /// by the launch that took back the most recent one, or by the process it replaces.
    attach: Option<crate::mux::protocol::WindowId>,
    /// `--layout <name>`: the layout the window opens. Nothing is taken back then.
    layout: Option<String>,
    /// `--control-token <id>`: what the `graphene ctl` that started this window asked.
    /// Nothing is taken back then.
    control: Option<ControlLaunch>,
    /// `--new-window`: a new window asked from another one. Nothing is taken back nor
    /// reopened then.
    new_window: Option<NewWindow>,
    /// `--follow-pointer`: the size of the window the cursor takes, see
    /// [`LaunchOptions::follow_pointer`].
    follow_pointer: Option<(u32, u32)>,
}

impl Restore {
    /// The layout asked for, by `--layout` or by `graphene ctl`.
    fn requested_layout(&self) -> Option<String> {
        let by_ctl = self.control.as_ref().map(|control| &control.start);
        self.layout
            .clone()
            .or_else(|| by_ctl.and_then(|start| start.layout.clone()))
    }
}

/// Whether a launch takes back detached windows: an ordinary window, without `-e`
/// (which runs its own program), not started by `graphene ctl` (which waits for a new
/// one) or `--new-window` (which asks for a new one), nor a saved window handed over to
/// reopen. The quick terminal only takes back the one it is given (`--attach`).
fn takes_back_detached(mode: &WindowMode, program: bool, restore: &Restore) -> bool {
    let allowed = *mode == WindowMode::Normal || restore.attach.is_some();
    allowed
        && !program
        && restore.handed_over.is_none()
        && restore.layout.is_none()
        && restore.control.is_none()
        && restore.new_window.is_none()
}

/// What a launch does with the saved session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SavedSession {
    /// The window is neither saved nor reopened from it.
    Outside,
    /// The window is saved; it opens a saved one when `reopen`.
    Kept { reopen: bool },
}

/// What a launch does with the saved session, `startup` being `window.startup` and
/// `taken_back` whether it takes back a detached window. One that runs `-e` (`program`)
/// or that `graphene ctl` started opens what it was asked for, and nothing else.
fn saved_session(
    startup: WindowStartup,
    program: bool,
    grid: GridSize,
    restore: &Restore,
    taken_back: bool,
) -> SavedSession {
    let asked = program || restore.control.is_some();
    if crate::state::session::participates(asked, grid.is_set(), restore.no_restore) {
        SavedSession::Kept {
            reopen: startup == WindowStartup::Session
                && restore.layout.is_none()
                && restore.new_window.is_none()
                && !taken_back,
        }
    } else {
        SavedSession::Outside
    }
}

/// The exit code of a `--quick` process that must not run for `config`, before it takes
/// the lock: `DISABLED_EXIT_CODE` when the quick terminal is disabled. Checked before
/// Wayland, so that a disabled quick terminal never reports the platform.
fn quick_allowed(config: &Config) -> Option<i32> {
    (!config.quick_terminal.enabled).then_some(crate::quick_terminal::control::DISABLED_EXIT_CODE)
}

/// Runs the quick terminal process: see [`crate::run_quick`].
pub fn run_quick(
    hidden: bool,
    show: bool,
    restore_session: Option<PathBuf>,
    attach: Option<u64>,
) -> anyhow::Result<i32> {
    installed::remember();
    let (config, _) = config::load();
    if let Some(code) = quick_allowed(&config) {
        return Ok(code);
    }
    let dir = config::runtime_dir()?;
    let running = match (hidden, show) {
        (true, _) => None,
        (false, true) => Some(QuickCommand::Show),
        (false, false) => Some(QuickCommand::Toggle),
    };
    let Some(lock) = crate::quick_terminal::control::claim(&dir, running)? else {
        return Ok(0);
    };
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // Neither in the Dock nor in the application switcher.
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }
    // Under Wayland, the windows of this process go through XWayland, which can place
    // them against a screen edge. The environment is left alone: its shells stay on
    // Wayland. No effect in an X11 session.
    #[cfg(target_os = "linux")]
    if crate::quick_terminal::has_x_server() {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11();
    }
    let event_loop = builder.build()?;
    let mode = WindowMode::Quick(QuickState::new(hidden));
    let ended = run_app(
        event_loop,
        mode,
        None,
        GridSize::default(),
        Restore {
            no_restore: false,
            handed_over: restore_session,
            attach: attach.map(crate::mux::protocol::WindowId),
            layout: None,
            control: None,
            new_window: None,
            follow_pointer: None,
        },
    );
    // The process that takes the place of this one needs the lock.
    drop(lock);
    let ended = ended?;
    if let Some(plan) = ended.restart {
        plan.launch();
    }
    Ok(ended.code)
}

impl App {
    /// Opens the version log on the changes after an update in the window, once: the
    /// first window that appears shows them.
    pub(super) fn show_pending_whats_new(&mut self) {
        if self.session.is_none() {
            return;
        }
        let Some(since) = self.whats_new.take() else {
            return;
        };
        if let Some(session) = self.session.as_mut() {
            session.show_changelog(Some(since));
        }
    }

    /// Listens on the quick terminal socket, once the process knows it can run: a
    /// `--quick-toggle` that reaches the socket takes the window for started.
    fn listen_quick(&mut self) -> anyhow::Result<()> {
        let dir = config::runtime_dir()?;
        let listener = crate::quick_terminal::control::bind(&dir)?;
        let proxy = self.proxy.clone();
        crate::quick_terminal::control::serve(listener, move |command| {
            proxy.send_event(UserEvent::Quick(command)).is_ok()
        })?;
        Ok(())
    }
}

/// The configuration a launch starts with, and the changes it has to show.
struct LaunchConfig {
    config: Config,
    palette: Palette,
    config_banner: Option<Banner>,
    load_errors: LoadErrors,
    whats_new: Option<update::Range>,
}

/// Loads the configuration and records the version run.
fn load_launch_config() -> LaunchConfig {
    let (config, palette, config_banner, load_errors) = load_config();
    // Recorded before anything opens: a window closed without reading the changes
    // must not bring them back at the next launch.
    let whats_new = update::state::path().and_then(|file| {
        update::start_whats_new(&file, &update::current_version(), config.updates.whats_new)
    });
    if let Some(range) = &whats_new {
        log::debug!(
            "changes to show: {} versions after {}, up to {}",
            range.versions().len(),
            range.seen,
            range.current
        );
    }
    LaunchConfig {
        config,
        palette,
        config_banner,
        load_errors,
        whats_new,
    }
}

fn window_kind(mode: &WindowMode) -> WindowKind {
    match mode {
        WindowMode::Normal => WindowKind::Normal,
        WindowMode::Quick(_) => WindowKind::Quick,
    }
}

/// The connection to the multiplexing server and the detached window a launch takes
/// back, both `None` when it takes none back. `None` as a whole when the launch only
/// opened for a detached window that is gone.
fn connect_to_detached(
    mode: &WindowMode,
    program: bool,
    restore: &Restore,
    window_config: &WindowConfig,
) -> Option<(Option<Host>, Option<Attaching>)> {
    if !takes_back_detached(mode, program, restore) {
        return Some((None, None));
    }
    let connected = Host::connect_attaching(restore.attach, |window| {
        if let Err(error) = spawn_attached_window(window, None) {
            log::warn!("cannot reopen the detached window {}: {error}", window.0);
        }
    });
    let Some((host, detached)) = connected else {
        log::info!("no window to open: {WindowGone}");
        return None;
    };
    let state = initial_window(window_config, None).0;
    let state = WindowState {
        width: state.width,
        height: state.height,
        maximized: false,
    };
    Some((
        Some(host),
        detached.map(|window| Attaching::new(window, state, restore.attach.is_some())),
    ))
}

/// What the saved session makes of the window of a launch.
struct LaunchSession {
    opening: Opening,
    saver: Option<SessionSaver>,
    /// The saved window to reopen.
    restored: Option<WindowSnapshot>,
    host: Option<Host>,
    attaching: Option<Attaching>,
    /// The directory `--cwd` gives to the first shell.
    first_cwd: Option<PathBuf>,
}

/// Joins the saved session and picks what the window opens.
fn join_session(
    config: &Config,
    kind: WindowKind,
    program: bool,
    grid: GridSize,
    restore: &Restore,
    (host, attaching): (Option<Host>, Option<Attaching>),
) -> LaunchSession {
    // What the window opens was asked by the command that started it.
    let asked = program || restore.control.is_some();
    let taken_back = attaching.is_some() || restore.attach.is_some();
    let saved = saved_session(config.window.startup, program, grid, restore, taken_back);
    let opening = opening(
        config,
        restore.requested_layout(),
        kind,
        asked || restore.no_restore || restore.new_window.is_some(),
        taken_back || restore.handed_over.is_some(),
    );
    let session_saver = match saved {
        SavedSession::Outside => None,
        SavedSession::Kept { reopen } => {
            start_session(kind, restore.handed_over.as_deref(), reopen)
        }
    };
    let (session_saver, restored) = match session_saver {
        Some((saver, restored)) => (Some(saver), restored),
        // A restart reopens its window even outside the session.
        None => (
            None,
            restore
                .handed_over
                .as_deref()
                .filter(|_| saved != SavedSession::Outside)
                .zip(crate::state::session::sessions_dir())
                .and_then(|(file, dir)| crate::state::session::take(&dir, file)),
        ),
    };
    // The window taken back opens as it was: size, place and tabs.
    let restored = match &attaching {
        Some(attaching) => Some(attaching.layout.window.clone()),
        None => restored,
    };
    LaunchSession {
        opening,
        saver: session_saver,
        restored,
        host,
        attaching,
        first_cwd: restore.new_window.as_ref().and_then(|new| new.cwd.clone()),
    }
}

/// Sends [`UserEvent::ConfigChanged`] when the configuration folder changes.
fn watch_config(event_loop: &EventLoop<UserEvent>) {
    if let Some(dir) = config::config_dir() {
        let proxy = event_loop.create_proxy();
        watcher::spawn(dir, move || {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = proxy.send_event(UserEvent::ConfigChanged);
        });
    }
}

/// The application before its window, with what the earlier steps of the launch found.
fn build_app(
    event_loop: &EventLoop<UserEvent>,
    mode: WindowMode,
    first_program: Option<Program>,
    grid: GridSize,
    control: Option<ControlLaunch>,
    launch: LaunchConfig,
    session: LaunchSession,
) -> App {
    let LaunchConfig {
        config,
        palette,
        config_banner,
        load_errors,
        whats_new,
    } = launch;
    let update_proxy = event_loop.create_proxy();
    let history_proxy = event_loop.create_proxy();
    let history = history_dir().map_or_else(History::inactive, |dir| {
        History::start(SystemKeychain, dir, &config.history, move |event| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = history_proxy.send_event(UserEvent::History(event));
        })
    });
    let installed_proxy = event_loop.create_proxy();
    App {
        installed: installed::Monitor::new(Instant::now(), move |version| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = installed_proxy.send_event(UserEvent::Installed(version));
        }),
        update_checker: Checker::new(move |release| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = update_proxy.send_event(UserEvent::Update(release));
        }),
        history,
        settings_link: SettingsLink::default(),
        proxy: event_loop.create_proxy(),
        config,
        palette,
        session: None,
        error: None,
        config_banner,
        load_errors,
        appearance: AppearanceState::default(),
        appearance_watched: false,
        first_program,
        control,
        follow_pointer: None,
        grid,
        mode,
        exit_code: 0,
        hotkey: None,
        hotkey_error: None,
        #[cfg(target_os = "macos")]
        quit_menu: None,
        quick_supported: false,
        session_saver: session.saver,
        opening: session.opening,
        restored: session.restored,
        host: session.host,
        attaching: session.attaching,
        first_cwd: session.first_cwd,
        restart: None,
        whats_new,
    }
}

/// Runs `event_loop` with the application in `mode`, and returns how it ended, the window
/// and its connection closed.
/// `restore` tells how the window takes part in the session.
fn run_app(
    event_loop: EventLoop<UserEvent>,
    mode: WindowMode,
    first_program: Option<Program>,
    grid: GridSize,
    restore: Restore,
) -> anyhow::Result<Ended> {
    let launch = load_launch_config();
    let kind = window_kind(&mode);
    let program = first_program.is_some();
    // Before the session: a launch that takes back a detached window restores no
    // saved one, the programs that still run being worth more than fresh shells.
    let Some(detached) = connect_to_detached(&mode, program, &restore, &launch.config.window)
    else {
        return Ok(Ended::default());
    };
    let session = join_session(&launch.config, kind, program, grid, &restore, detached);
    watch_config(&event_loop);
    let mut app = build_app(
        &event_loop,
        mode,
        first_program,
        grid,
        restore.control,
        launch,
        session,
    );
    app.follow_pointer = restore.follow_pointer;
    app.listen_settings();
    if let Some(first) = app.watch_appearance()
        && let Ok(appearance) = first.recv_timeout(APPEARANCE_STARTUP_WAIT)
    {
        app.set_appearance(appearance);
    }
    event_loop.run_app(&mut app)?;
    match app.error {
        Some(error) => Err(error),
        None => Ok(Ended {
            code: app.exit_code,
            restart: app.restart.take(),
        }),
    }
}

/// A saver for a new instance of `kind` in the session folder, with the saved window it
/// reopens: `handed_over` when given (see [`crate::state::session::adopt`]), else, when
/// `restore`, the one of `kind` it picks, starting a process for each other window to
/// reopen (see [`crate::state::session::start`]; never for the quick terminal); else none, the
/// saved windows being left alone. `None`, logged, when the folder cannot be found or
/// the instance cannot be claimed.
fn start_session(
    kind: WindowKind,
    handed_over: Option<&std::path::Path>,
    restore: bool,
) -> Option<(SessionSaver, Option<WindowSnapshot>)> {
    let Some(dir) = crate::state::session::sessions_dir() else {
        log::warn!("neither XDG_STATE_HOME nor HOME is set: the session is not saved");
        return None;
    };
    let started = match handed_over {
        Some(file) => crate::state::session::adopt(&dir, file),
        None if restore => crate::state::session::start(&dir, kind, spawn_restored_window),
        None => {
            crate::state::session::start_unrestored(&dir, kind).map(|instance| (instance, None))
        }
    };
    match started {
        Ok((instance, restored)) => Some((SessionSaver::new(instance, Instant::now()), restored)),
        Err(error) => {
            log::warn!("cannot save the session in {}: {error}", dir.display());
            None
        }
    }
}

/// Starts `graphene --restore-session <file>`, the window that reopens `file`, in a
/// session of its own and without waiting for it.
pub(super) fn spawn_restored_window(file: &std::path::Path) -> std::io::Result<()> {
    spawn_window(&["--restore-session".into(), file.into()])
}

/// Starts `graphene --new-window`, another window whose first shell starts in `cwd`.
pub(super) fn spawn_new_window(cwd: Option<&std::path::Path>) -> std::io::Result<()> {
    spawn_window(&new_window_args(cwd))
}

/// The arguments of [`spawn_new_window`]. A directory whose name is not UTF-8 cannot
/// be read back from the command line: it is left out, logged.
fn new_window_args(cwd: Option<&std::path::Path>) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = vec!["--new-window".into()];
    match cwd.map(|dir| dir.to_str().ok_or(dir)) {
        Some(Ok(dir)) => args.extend(["--cwd".into(), dir.into()]),
        Some(Err(dir)) => log::warn!(
            "the new window cannot start in {}: its name is not UTF-8",
            dir.display()
        ),
        None => {}
    }
    args
}

/// Starts `graphene <args>`, another window, in a session of its own and without
/// waiting for it. A thread reaps it when it exits.
pub(super) fn spawn_window(args: &[std::ffi::OsString]) -> std::io::Result<()> {
    let mut child = crate::mux::client::Launcher::current()?.open_window(args)?;
    // The window runs already: a thread that cannot start only leaves it unreaped.
    if let Err(error) = std::thread::Builder::new()
        .name("window-reaper".to_owned())
        .spawn(move || {
            if let Err(error) = child.wait() {
                log::debug!("cannot wait for a launched window: {error}");
            }
        })
    {
        log::warn!("cannot wait for a launched window: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
