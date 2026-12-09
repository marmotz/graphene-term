//! The help panel of a session (`help`): on the right of the window, below the banner,
//! drawn in the egui layer; the tab bar and the panes are laid out on its left, so that
//! opening, closing or resizing it resizes the panes like the window would.

use std::path::Path;

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

use crate::help::{self, DEFAULT_WIDTH, HelpTopic, MIN_COLUMNS, PanelRequests};
use crate::i18n::SettingsSection;
use crate::input::Action;
use crate::platform::opener;
use crate::renderer::banner::{self, BannerLayout};
use crate::renderer::egui_layer::EguiLayer;
use crate::state::help::{self as help_state, HelpState};
use crate::terminal::layout::Rect;
use crate::update;

use super::Session;

/// What a key press does while the help panel has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HelpKey {
    /// `Escape`, not taken by egui: closes the panel.
    Close,
    /// A shortcut of the window: runs its action.
    Shortcut(Action),
    /// Anything else: egui's (scrolling, copying).
    Egui,
}

/// What the key press `key` does while the help panel has the keyboard: `action` is the
/// shortcut it presses, `bare` whether no modifier is held, `egui_escape` whether egui
/// takes `Escape` itself (a menu is open).
pub(super) fn help_key(
    key: &Key,
    bare: bool,
    action: Option<Action>,
    egui_escape: bool,
) -> HelpKey {
    if *key == Key::Named(NamedKey::Escape) && bare && !egui_escape {
        return HelpKey::Close;
    }
    match action {
        Some(action) => HelpKey::Shortcut(action),
        None => HelpKey::Egui,
    }
}

impl Session {
    /// The window below the banner strip.
    pub(super) fn below_banner(&self) -> Rect {
        let size = self.window.inner_size();
        let height = match self.shown_banner() {
            Some(_) => BannerLayout::height(self.renderer.cell_size()),
            None => 0.0,
        };
        banner::below_banner(Rect::from_size(size.width, size.height), height)
    }

    /// Width of the help panel, in pixels: none while it is closed.
    fn help_width(&self) -> f32 {
        if !self.help.is_open() {
            return 0.0;
        }
        let scale = self.window.scale_factor() as f32;
        let window = self.below_banner().width;
        let mut reserved =
            f32::from(MIN_COLUMNS) * self.renderer.cell_size().width + 2.0 * self.padding * scale;
        if self.tab_position.is_vertical() {
            reserved += self.tab_bar_thickness();
        }
        help::panel_width(self.help.width(), scale, window, reserved)
    }

    /// The window below the banner and left of the help panel, and the help panel: an
    /// empty one while it is closed.
    pub(super) fn help_split(&self) -> (Rect, Rect) {
        help::beside_panel(self.below_banner(), self.help_width())
    }

    /// Where the help panel is laid out, while it is open.
    pub(super) fn help_area(&self) -> Option<Rect> {
        self.help.is_open().then(|| self.help_split().1)
    }

    /// Whether the help panel is open and under the pixel `(x, y)`.
    pub(super) fn over_help(&self, x: f32, y: f32) -> bool {
        self.help_area().is_some_and(|area| area.contains(x, y))
    }

    /// Opens the help panel, or closes it.
    pub(super) fn toggle_help(&mut self, event_loop: &ActiveEventLoop) {
        if self.help.is_open() {
            self.close_help();
        } else {
            self.open_help(event_loop);
        }
    }

    /// Opens the help panel on the cheat sheet of the shortcuts, or closes it when it
    /// shows it already.
    pub(super) fn toggle_shortcuts(&mut self, event_loop: &ActiveEventLoop) {
        if self.help.showing_shortcuts() {
            self.close_help();
            return;
        }
        self.open_help(event_loop);
        self.help.show_topic(&HelpTopic::Shortcuts);
        self.window.request_redraw();
    }

    /// Opens the help panel on the welcome page.
    pub(super) fn show_welcome(&mut self, event_loop: &ActiveEventLoop) {
        self.open_help(event_loop);
        self.help.show_topic(&HelpTopic::welcome());
        self.window.request_redraw();
    }

    /// Opens the help panel on the version log: the changes after an update (`Some`), or
    /// the whole history.
    pub(super) fn show_changelog(
        &mut self,
        event_loop: &ActiveEventLoop,
        since: Option<update::Range>,
    ) {
        self.open_help(event_loop);
        self.help
            .show_topic(&HelpTopic::WhatsNew(since.map(Box::new)));
        self.window.request_redraw();
    }

    /// Opens the welcome page when the window appears, `visible` or still hidden, for
    /// the first time: once for every window, unless `tips` are off (see
    /// [`help::welcome::WelcomeGate`]). Notes it seen in `help.json`.
    pub(super) fn appear(&mut self, event_loop: &ActiveEventLoop, visible: bool, tips: bool) {
        if visible {
            self.tips.appear(std::time::Instant::now());
        }
        let file = help_state::path();
        let seen = || {
            file.as_deref()
                .is_some_and(|file| HelpState::load(file).welcome_seen)
        };
        if !self.welcome.appear(visible, tips, seen) {
            return;
        }
        self.show_welcome(event_loop);
        let Some(file) = file else {
            return;
        };
        let state = HelpState {
            welcome_seen: true,
            ..HelpState::default()
        };
        if let Err(error) = state.save(&file) {
            log::warn!(
                "cannot note the welcome page seen in {}: {error}",
                file.display()
            );
        }
    }

    /// Opens the help panel on the page seen last, at the width remembered in
    /// `help.json`, and creates the egui layer it is drawn in when needed.
    pub(super) fn open_help(&mut self, event_loop: &ActiveEventLoop) {
        if self.help.is_open() {
            return;
        }
        if self.egui.is_none() {
            // The database cosmic-text builds: the egui text is in its sans-serif family.
            let system = cosmic_text::FontSystem::new();
            self.egui = Some(EguiLayer::new(
                event_loop,
                self.renderer.gpu(),
                self.renderer.format(),
                self.window.clone(),
                system.db(),
                &self.palette,
            ));
        }
        self.open_help_panel();
    }

    /// Opens the help panel at the width remembered in `help.json`, in the egui layer
    /// of the window, already there.
    fn open_help_panel(&mut self) {
        let state = help_state::path()
            .map(|file| HelpState::load(&file))
            .unwrap_or_default();
        self.help.set_shade(state.panel_shade);
        self.help.open(state.panel_width.unwrap_or(DEFAULT_WIDTH));
        self.relayout();
        self.update_pointer();
    }

    /// Shows `topic` in the help panel, opened beside the egui view that asked for it:
    /// the egui layer is there.
    pub(super) fn show_help_topic(&mut self, topic: &HelpTopic) {
        if !self.help.is_open() {
            self.open_help_panel();
        }
        self.help.show_topic(topic);
        self.window.request_redraw();
    }

    /// Closes the help panel: the panes take its place, and the keyboard back. The egui
    /// layer goes with it unless the settings tab is shown.
    pub(super) fn close_help(&mut self) {
        if !self.help.is_open() {
            return;
        }
        self.help.close();
        if !self.settings_shown() {
            self.egui = None;
        }
        self.relayout();
        self.update_hover(false);
        self.update_pointer();
    }

    /// What a key press does while the help panel has the keyboard, or `None` when it
    /// does not have it.
    pub(super) fn help_key(&self, event: &WindowEvent) -> Option<HelpKey> {
        let WindowEvent::KeyboardInput {
            event: key,
            is_synthetic: false,
            ..
        } = event
        else {
            return None;
        };
        if key.state != ElementState::Pressed || !self.help.focused || self.overlay.is_some() {
            return None;
        }
        let action = self
            .keybindings
            .action(&key.logical_key, key.physical_key, self.modifiers);
        let egui_escape = self.egui.as_ref().is_some_and(EguiLayer::uses_escape);
        Some(help_key(
            &key.logical_key,
            self.modifiers.is_empty(),
            action,
            egui_escape,
        ))
    }

    /// Gives the keyboard to the help panel when a press falls in it, and takes it
    /// back when a press falls elsewhere.
    pub(super) fn help_press(&mut self, event: &WindowEvent) {
        if let WindowEvent::MouseInput {
            state: ElementState::Pressed,
            ..
        } = event
            && self.overlay.is_none()
        {
            let (x, y) = self.mouse_pixel();
            self.help.focused = self.over_help(x, y);
        }
    }

    /// Opens the links clicked in the last egui frame: a page of the guide in the
    /// panel, any other address in the browser.
    pub(super) fn open_links(&mut self, links: Vec<String>) {
        if !links.is_empty() {
            // The page followed shows in the next frame.
            self.window.request_redraw();
        }
        for link in links {
            let browser = if self.help.is_open() {
                self.help.follow(self.lang, &link)
            } else {
                Some(link)
            };
            if let Some(url) = browser {
                opener::open(&url);
            }
        }
    }

    /// Carries out what the help panel asked in the last egui frame: closing, or a new
    /// width, remembered in `help.json` once the grip is released, or a new shade,
    /// remembered.
    pub(super) fn after_help_frame(&mut self) {
        let PanelRequests {
            close,
            width,
            resized,
            shade,
            edit_shortcuts,
        } = self.help.take_requests();
        if edit_shortcuts {
            // The window opens the settings tab once the event is handled.
            self.settings_requested = true;
            self.settings_section = Some(SettingsSection::KeyboardShortcuts);
        }
        if let Some(shade) = shade
            && let Some(file) = help_state::path()
        {
            save(
                &file,
                &HelpState {
                    panel_shade: Some(shade),
                    ..HelpState::default()
                },
            );
        }
        if close {
            self.close_help();
            return;
        }
        if width.is_some() {
            self.relayout();
        }
        if resized {
            // The width shown, not the one dragged past the bounds of the window.
            let scale = self.window.scale_factor() as f32;
            let shown = self.help_width() / scale;
            self.help.set_width(shown);
            if let Some(file) = help_state::path() {
                save(
                    &file,
                    &HelpState {
                        panel_width: Some(shown),
                        ..HelpState::default()
                    },
                );
            }
        }
    }
}

/// Remembers what `state` holds in the help state `file`, the rest of it kept.
fn save(file: &Path, state: &HelpState) {
    if let Err(error) = state.save(file) {
        log::warn!("cannot save {}: {error}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESCAPE: Key = Key::Named(NamedKey::Escape);

    #[test]
    fn escape_closes_the_panel_unless_egui_takes_it_or_a_modifier_is_held() {
        assert_eq!(help_key(&ESCAPE, true, None, false), HelpKey::Close);
        assert_eq!(help_key(&ESCAPE, true, None, true), HelpKey::Egui);
        assert_eq!(help_key(&ESCAPE, false, None, false), HelpKey::Egui);
    }

    #[test]
    fn the_shortcuts_of_the_window_still_run_from_the_panel() {
        assert_eq!(
            help_key(
                &Key::Named(NamedKey::F1),
                false,
                Some(Action::ToggleHelp),
                false
            ),
            HelpKey::Shortcut(Action::ToggleHelp)
        );
        assert_eq!(
            help_key(&Key::Character("c".into()), false, None, false),
            HelpKey::Egui
        );
    }
}
