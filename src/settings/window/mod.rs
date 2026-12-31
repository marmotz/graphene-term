//! The settings process (`graphene --settings`): no shell and no multiplexer, one
//! window holding the [`SettingsWindow`], with its own GPU, egui layer, configuration
//! watcher, appearance watcher, fonts and block history. There is at most one (see
//! [`control`]); a second one hands its request to it and ends.

mod control;
mod geometry;

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use cosmic_text::{FontSystem, fontdb};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use super::link::open::OpenRequest;
use super::link::protocol::{HelpMessage, ToTerminal};
use super::link::terminals::{self, TerminalEvent, Terminals};
use super::{HelpRequest, LoadErrors, Outcome, Replies, Reply, Requests, SettingsWindow};
use crate::app::{APPEARANCE_STARTUP_WAIT, with_theme};
use crate::config::{self, Config, watcher};
use crate::i18n::{self, ActionMsg, Lang, Msg, SettingsSection};
use crate::perf;
use crate::platform::keychain::SystemKeychain;
use crate::platform::opener;
use crate::renderer::egui_layer::{EguiLayer, Painted, rect_in_points, visuals};
use crate::renderer::egui_surface::EguiSurface;
use crate::state::history::history_dir;
use crate::state::history::writer::{self, History};
use crate::state::session::Placement;
use crate::terminal::layout::Rect;
use crate::theme::appearance::{self, Appearance, AppearanceState};
use crate::theme::palette::Palette;
use geometry::Geometry;

/// How long closing waits for the history to write and erase what it was asked.
const HISTORY_FLUSH: Duration = Duration::from_secs(5);

enum Event {
    /// Another process asked for the settings.
    Open(OpenRequest),
    ConfigChanged,
    Appearance(Appearance),
    History(writer::Event),
    /// A thread of the assistant section replied.
    Reply(Reply),
    /// News of a terminal.
    Terminal(TerminalEvent),
}

/// Asks the settings window to show `request`, from another process: the one running
/// takes it on its socket, else `spawn` starts `graphene` with the arguments given.
pub fn open(
    request: &OpenRequest,
    spawn: impl FnOnce(&[OsString]) -> io::Result<()>,
) -> io::Result<()> {
    open_in(&config::runtime_dir()?, request, spawn)
}

/// [`open`] with the runtime folder `runtime`.
fn open_in(
    runtime: &Path,
    request: &OpenRequest,
    spawn: impl FnOnce(&[OsString]) -> io::Result<()>,
) -> io::Result<()> {
    match control::send(&control::socket_path(runtime), request) {
        Ok(()) => Ok(()),
        // No process, or one which ends: the new one waits for its turn.
        Err(error) => {
            log::debug!("no settings process to ask: {error}");
            spawn(&["--settings".into(), request.line().trim_end().into()])
        }
    }
}

/// Runs the settings process until its window closes, or hands `request` to the one
/// already running.
pub fn run(mut request: OpenRequest) -> anyhow::Result<()> {
    // Read first: no thread may run while the environment is cleared.
    let token = take_activation_token();
    request.token = request.token.or(token);
    let dir = config::config_dir().context("neither XDG_CONFIG_HOME nor HOME is set")?;
    let runtime = config::runtime_dir()?;
    let Some(lock) = control::claim(&runtime, &request, control::STARTUP_WAIT)? else {
        return Ok(());
    };
    let listener = control::bind(&runtime)?;
    let event_loop = EventLoop::<Event>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    control::serve(listener, move |request| {
        proxy.send_event(Event::Open(request)).is_ok()
    })?;
    let proxy = event_loop.create_proxy();
    if let Err(error) = terminals::watch(&runtime, move |event| {
        proxy.send_event(Event::Terminal(event)).is_ok()
    }) {
        log::warn!("cannot look for the terminals: {error}");
    }
    let proxy = event_loop.create_proxy();
    watcher::spawn(dir.clone(), move || post(&proxy, Event::ConfigChanged));
    let mut host = Host::new(&event_loop, dir, runtime, lock, request);
    if let Some(first) = host.watch_appearance()
        && let Ok(appearance) = first.recv_timeout(APPEARANCE_STARTUP_WAIT)
    {
        host.set_appearance(appearance);
    }
    event_loop.run_app(&mut host)?;
    match host.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// The activation token this process was started with, removed from the environment so
/// that the programs it starts do not get it.
fn take_activation_token() -> Option<String> {
    let token = crate::mux::client::STARTUP_VARIABLES
        .into_iter()
        .find_map(|variable| std::env::var(variable).ok())
        .filter(|token| !token.is_empty());
    #[cfg(target_os = "linux")]
    winit::platform::startup_notify::reset_activation_token_env();
    token
}

/// Sends `event` to the event loop, which may be closing.
fn post(proxy: &EventLoopProxy<Event>, event: Event) {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "the event loop may already be closed during shutdown"
    )]
    let _ = proxy.send_event(event);
}

/// The process, its window once open.
struct Host {
    /// The config directory.
    dir: PathBuf,
    config: Config,
    /// The colors of the window: those of the theme, or of the color being picked.
    palette: Palette,
    load_errors: LoadErrors,
    appearance: AppearanceState,
    appearance_watched: bool,
    history: History,
    proxy: EventLoopProxy<Event>,
    /// What the window shows once open.
    request: Option<OpenRequest>,
    shown: Option<Shown>,
    /// The terminals the settings apply to.
    terminals: Terminals,
    /// The runtime folder, holding the socket.
    runtime: PathBuf,
    /// Held until the process ends.
    _lock: File,
    error: Option<anyhow::Error>,
}

/// The open window. The layer and the surface are dropped before the window.
struct Shown {
    layer: EguiLayer,
    surface: EguiSurface,
    settings: SettingsWindow,
    fonts: fontdb::Database,
    geometry: Geometry,
    window: Arc<Window>,
}

impl Host {
    fn new(
        event_loop: &EventLoop<Event>,
        dir: PathBuf,
        runtime: PathBuf,
        lock: File,
        request: OpenRequest,
    ) -> Self {
        let (config, errors) = config::load();
        let (config, palette, _, load_errors) = with_theme(config, errors, Appearance::default());
        let proxy = event_loop.create_proxy();
        let history = history_dir().map_or_else(History::inactive, |dir| {
            History::start(SystemKeychain, dir, &config.history, move |event| {
                post(&proxy, Event::History(event));
            })
        });
        Self {
            dir,
            config,
            palette,
            load_errors,
            appearance: AppearanceState::default(),
            appearance_watched: false,
            history,
            proxy: event_loop.create_proxy(),
            request: Some(request),
            shown: None,
            terminals: Terminals::default(),
            runtime,
            _lock: lock,
            error: None,
        }
    }

    fn lang(&self) -> Lang {
        self.config.language.resolve(Lang::detect)
    }

    /// Starts the appearance thread when the theme follows the system and it does not
    /// run yet; the receiver gets the first appearance read.
    fn watch_appearance(&mut self) -> Option<mpsc::Receiver<Appearance>> {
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
            post(&proxy, Event::Appearance(appearance));
        });
        Some(receiver)
    }

    fn set_appearance(&mut self, appearance: Appearance) {
        if self.appearance.change(appearance) && self.config.theme.follows_appearance() {
            self.reload();
        }
    }

    /// Reads the configuration and its theme again, and shows them.
    fn reload(&mut self) {
        let (config, errors) = config::reload(&self.config);
        let (config, palette, _, load_errors) =
            with_theme(config, errors, self.appearance.effective());
        let old = std::mem::replace(&mut self.config, config);
        self.palette = palette;
        self.load_errors = load_errors;
        self.watch_appearance();
        self.history.configure(&self.config.history);
        let lang = self.lang();
        let appearance = self.appearance.effective();
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        if old.font.family != self.config.font.family {
            let family = self.config.font.family.as_deref();
            shown.layer.set_fonts(&shown.fonts, family);
        }
        shown.window.set_title(&title(lang));
        shown.layer.recolor(&self.palette);
        shown
            .settings
            .apply(lang, &self.config, &self.load_errors, appearance);
    }

    /// Creates the window and everything drawing it, shown on its first frame.
    fn open(&self, event_loop: &ActiveEventLoop, token: Option<&str>) -> anyhow::Result<Shown> {
        let geometry =
            geometry::path().map_or_else(Geometry::default, |file| Geometry::load(&file));
        let attributes = attributes(event_loop, &title(self.lang()), &geometry, token);
        let window = Arc::new(event_loop.create_window(attributes)?);
        perf::mark("settings window created");
        // The system fonts are scanned while the GPU starts, but on macOS, where the
        // surface belongs to the main thread.
        let fonts = (!cfg!(target_os = "macos")).then(|| std::thread::spawn(FontSystem::new));
        let display = event_loop.owned_display_handle();
        let (surface, renderer) = EguiSurface::new(window.clone(), display)?;
        perf::mark("settings GPU ready");
        let fonts = match fonts {
            Some(thread) => thread
                .join()
                .map_err(|_| anyhow::anyhow!("font scan panicked"))?,
            None => FontSystem::new(),
        };
        perf::mark("settings fonts ready");
        let db = fonts.db().clone();
        let layer = EguiLayer::new(
            &event_loop.owned_display_handle(),
            surface.gpu(),
            renderer,
            window.clone(),
            fonts,
            self.config.font.family.as_deref(),
            &self.palette,
        );
        let proxy = self.proxy.clone();
        let replies: Replies = Arc::new(move |reply| post(&proxy, Event::Reply(reply)));
        let settings = SettingsWindow::open(
            event_loop,
            window.clone(),
            &db,
            self.lang(),
            &self.config,
            &self.load_errors,
            self.appearance.effective(),
            self.dir.clone(),
            replies,
            self.history.clone(),
        );
        Ok(Shown {
            layer,
            surface,
            settings,
            fonts: db,
            geometry,
            window,
        })
    }

    /// Shows what `request` asks.
    fn show_request(&mut self, request: &OpenRequest) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let section = request.section.as_deref();
        if let Some(section) = section.and_then(SettingsSection::from_key) {
            shown.settings.show_section(section);
        }
        if let Some(pattern) = request.pattern.clone() {
            shown.settings.new_trigger(pattern);
        }
        self.follow_settings();
    }

    /// Does what the settings asked since the last call.
    fn follow_settings(&mut self) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let mut requests = Requests::default();
        shown.settings.send(&mut requests);
        if let Some(palette) = &requests.colors {
            self.palette = palette.clone();
            shown.layer.recolor(&self.palette);
        }
        let picked = requests.theme_picked;
        forward(&mut self.terminals, requests);
        // A picked theme replaces the high contrast one, here too.
        if picked && self.appearance.pick_theme() {
            self.reload();
        }
    }

    /// Runs the egui frame, writes what it changed and paints it.
    fn redraw(&mut self) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let size = shown.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        // The folders of the panes are those of the last focused terminal.
        if shown.settings.wants_snippet_dirs()
            && let Some((pane_dirs, active_dir)) = self.terminals.dirs()
        {
            shown.settings.set_snippet_dirs(pane_dirs, active_dir);
        }
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: size.width as f32,
            height: size.height as f32,
        };
        let whole = rect_in_points(area, shown.window.scale_factor() as f32);
        let background = visuals::color(self.palette.background);
        let settings = &mut shown.settings;
        let links = shown.layer.prepare(
            shown.surface.gpu(),
            area,
            true,
            |_| Painted {
                chrome: vec![egui::epaint::ClippedShape::new(
                    whole,
                    egui::Shape::rect_filled(whole, 0.0, background),
                )],
                ..Painted::default()
            },
            |ui| {
                ui.scope_builder(egui::UiBuilder::new().max_rect(whole), |ui| {
                    settings.show(ui);
                });
            },
        );
        settings.write_shown();
        if let Err(error) = shown.surface.draw(&mut shown.layer) {
            log::error!("cannot draw the settings: {error:#}");
        }
        for link in links {
            opener::open(&link);
        }
        self.follow_settings();
    }

    /// Brings the window to the front.
    fn raise(&self, token: Option<&str>) {
        let Some(shown) = &self.shown else {
            return;
        };
        shown.window.set_minimized(false);
        shown.window.focus_window();
        #[cfg(target_os = "linux")]
        if let Err(error) = activate(&shown.window, token) {
            log::warn!("cannot bring the settings to the front: {error:#}");
        }
        #[cfg(not(target_os = "linux"))]
        let _ = token;
    }

    /// Writes what is pending and closes the window. Does nothing the second time.
    fn shut_down(&mut self) {
        let Some(mut shown) = self.shown.take() else {
            return;
        };
        // First: a new request starts a new process rather than reaching this one.
        control::close(&self.runtime);
        shown.settings.leave();
        // The terminals get the theme's colors back.
        let mut requests = Requests::default();
        shown.settings.send(&mut requests);
        forward(&mut self.terminals, requests);
        if let Some(file) = geometry::path()
            && let Err(error) = shown.geometry.save(&file)
        {
            log::warn!("cannot write {}: {error}", file.display());
        }
        shown.window.set_visible(false);
        self.history.flush(HISTORY_FLUSH);
    }

    fn history_event(&mut self, event: writer::Event) {
        if event == writer::Event::Activated
            && let Err(error) = super::enable_history(&self.dir)
        {
            log::warn!("{}", error.text(Lang::EnUs));
        }
        if let Some(shown) = &self.shown {
            shown.window.request_redraw();
        }
    }
}

impl ApplicationHandler<Event> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_some() {
            return;
        }
        let request = self.request.take().unwrap_or_default();
        match self.open(event_loop, request.token.as_deref()) {
            Ok(shown) => {
                self.shown = Some(shown);
                self.show_request(&request);
                // Drawn before it shows, so that it never appears empty.
                self.redraw();
                if let Some(shown) = &self.shown {
                    shown.window.set_visible(true);
                    shown.window.request_redraw();
                    perf::mark("settings window shown");
                }
            }
            Err(error) => {
                self.error = Some(error);
                control::close(&self.runtime);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            // Before the window: shown once it opens.
            Event::Open(request) if self.shown.is_none() => self.request = Some(request),
            Event::Open(request) => {
                self.raise(request.token.as_deref());
                self.show_request(&request);
            }
            Event::ConfigChanged => self.reload(),
            Event::Appearance(appearance) => self.set_appearance(appearance),
            Event::History(event) => self.history_event(event),
            Event::Reply(reply) => {
                if let Some(shown) = self.shown.as_mut() {
                    shown.settings.take_reply(reply);
                }
            }
            Event::Terminal(event) => {
                if let Some(shown) = self.shown.as_mut() {
                    match &event {
                        TerminalEvent::Preview(pid, preview) if self.terminals.answers(*pid) => {
                            shown.settings.show_trigger_preview(preview.clone());
                        }
                        TerminalEvent::LayoutsSaved => shown.settings.layouts_saved(),
                        // The folders of the panes may have changed.
                        _ => shown.window.request_redraw(),
                    }
                }
                self.terminals.handle(event);
                if self.terminals.none_visible_left() {
                    self.shut_down();
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                self.shut_down();
                event_loop.exit();
                return;
            }
            WindowEvent::RedrawRequested => return self.redraw(),
            WindowEvent::Resized(size) => {
                shown.surface.resize(size.width, size.height);
                follow_window(&mut shown.geometry, &shown.window);
                shown.window.request_redraw();
            }
            WindowEvent::Moved(_) => follow_window(&mut shown.geometry, &shown.window),
            WindowEvent::Focused(focused) => self.terminals.settings_focus(focused),
            _ => {}
        }
        if shown.settings.window_event(&event, &mut shown.layer) == Outcome::Leave {
            self.shut_down();
            event_loop.exit();
            return;
        }
        self.follow_settings();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let deadline = self.shown.as_mut().and_then(|shown| {
            shown.layer.wake(Instant::now());
            shown.layer.deadline()
        });
        event_loop.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // Quitting from the macOS menu does not go through the window.
        self.shut_down();
    }
}

/// Sends the terminals what the settings asked: the colors and the picked theme to all
/// of them, the rest to the last focused one.
fn forward(terminals: &mut Terminals, requests: Requests) {
    if let Some(name) = requests.save_layout {
        terminals.send(&ToTerminal::SaveLayout { name });
    }
    if requests.help != HelpRequest::default() {
        terminals.send(&ToTerminal::OpenHelp(HelpMessage::from(&requests.help)));
    }
    if let Some(query) = requests.trigger_query {
        terminals.preview_triggers(query);
    }
    if let Some(palette) = requests.colors {
        let palette = Box::new(palette);
        let held = requests.hold_colors;
        terminals.broadcast(&ToTerminal::Colors { palette, held });
    }
    if requests.theme_picked {
        terminals.broadcast(&ToTerminal::ThemePicked);
    }
}

/// What [`Window::focus_window`] does not do on Linux: window managers ignore an X11
/// application bringing itself to the front, and Wayland wants the `token` of the
/// process which asked.
#[cfg(target_os = "linux")]
fn activate(window: &Window, token: Option<&str>) -> anyhow::Result<()> {
    use crate::platform::{wayland_activation, x11_window};
    if !x11_window::activate(window)?
        && let Some(token) = token
    {
        wayland_activation::activate(window, token)?;
    }
    Ok(())
}

/// Keeps the size and place of `window` to save them.
fn follow_window(geometry: &mut Geometry, window: &Window) {
    let placement = window.outer_position().ok().map(|position| Placement {
        x: position.x,
        y: position.y,
        monitor: window.current_monitor().and_then(|monitor| monitor.name()),
    });
    geometry.follow(
        window.inner_size().to_logical(window.scale_factor()),
        placement,
        window.is_maximized(),
        window.fullscreen().is_some(),
    );
}

/// The title of the window in `lang`.
fn title(lang: Lang) -> String {
    let settings = i18n::text(lang, &Msg::Action(ActionMsg::OpenSettings));
    format!("{} - Graphene Term", settings.as_str())
}

/// The window of `geometry`, hidden until its first frame is drawn.
fn attributes(
    event_loop: &ActiveEventLoop,
    title: &str,
    geometry: &Geometry,
    token: Option<&str>,
) -> winit::window::WindowAttributes {
    let state = geometry.state;
    let mut attributes = Window::default_attributes()
        .with_title(title)
        .with_inner_size(LogicalSize::new(state.width, state.height))
        .with_min_inner_size(geometry::MIN_SIZE)
        .with_maximized(state.maximized)
        .with_visible(false);
    let monitors: Vec<String> = event_loop
        .available_monitors()
        .filter_map(|monitor| monitor.name())
        .collect();
    if let Some((x, y)) = geometry.position(monitors.iter().map(String::as_str)) {
        attributes = attributes.with_position(PhysicalPosition::new(x, y));
    }
    #[cfg(target_os = "linux")]
    {
        use crate::platform::app_id::APP_ID;
        use winit::platform::startup_notify::WindowAttributesExtStartupNotify;
        use winit::platform::wayland::WindowAttributesExtWayland;
        use winit::window::ActivationToken;
        // Sets the X11 class too. Qualified: the X11 trait has the same method.
        attributes = WindowAttributesExtWayland::with_name(attributes, APP_ID, APP_ID);
        if let Some(token) = token {
            attributes =
                attributes.with_activation_token(ActivationToken::from_raw(token.to_owned()));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = token;
    attributes
}

#[cfg(test)]
mod tests;
