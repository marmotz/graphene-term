//! The assistant panel of a session (`assistant::panel`): beside the terminal, with the
//! help panel or in its tab, showing the conversation of the active pane. A request runs
//! on a thread of its own (`assistant::worker`), its events coming back to the pane
//! that asked.

use std::collections::{HashMap, HashSet};
use std::thread;

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

use crate::assistant::panel::AssistantPanel;
use crate::assistant::panel::layout::{self, Side, Sides};
use crate::assistant::provider::{self, Event, Failure, Locality, Request};
use crate::assistant::{Action as Asked, Draft, RequestId, prompt, worker};
use crate::config::{AiConfig, AiPreview};
use crate::help::MIN_COLUMNS;
use crate::platform::opener;
use crate::state::assistant::{self as state, AssistantState};
use crate::terminal::layout::Rect;
use crate::terminal::{PaneId, UserEvent};
use crate::timeline::BlockId;

use super::Session;
use super::help_panel::{HelpKey, help_key};

/// What a session keeps for the assistant.
pub(super) struct AssistantUi {
    pub panel: AssistantPanel,
    config: AiConfig,
    /// The panel shown when the two share one area.
    pub front: Side,
    /// Where each provider asked about sends its content.
    localities: HashMap<String, Locality>,
    /// The providers being asked.
    probing: HashSet<String>,
    /// Raised when the providers change: an older answer is ignored.
    generation: u64,
    /// The panel gave the keyboard back: the terminal's input method is restored after
    /// the next frame, past what egui asks in it.
    restore_ime: bool,
    /// The provider the last request was sent to, in this window or a former one.
    last_provider: Option<String>,
}

impl AssistantUi {
    pub fn new(config: AiConfig) -> Self {
        Self {
            panel: AssistantPanel::default(),
            config,
            front: Side::Assistant,
            localities: HashMap::new(),
            probing: HashSet::new(),
            generation: 0,
            restore_ime: false,
            last_provider: state::path().and_then(|file| AssistantState::load(&file).last_provider),
        }
    }
}

/// Writes the provider used last, for the next launch.
fn remember(name: &str) {
    let Some(file) = state::path() else {
        return;
    };
    let written = AssistantState {
        last_provider: Some(name.to_owned()),
    };
    if let Err(error) = written.save(&file) {
        log::debug!("cannot remember the assistant provider: {error}");
    }
}

/// Whether an action goes to a provider without waiting for `Send`: only to a local
/// one, not asking for the preview, and when nothing is left to type.
fn sends_directly(locality: Locality, preview: AiPreview, action: Asked) -> bool {
    !locality.needs_preview(preview) && !action.needs_question()
}

impl Session {
    /// The window below the banner, split between the terminal and the side panels.
    pub(super) fn side_layout(&self) -> Sides {
        let area = self.below_banner();
        let assistant = (self.assistant.panel.is_open() && !self.settings_shown())
            .then(|| self.assistant.panel.width());
        let help = self.help.is_open().then(|| self.help.width());
        if assistant.is_none() && help.is_none() {
            return Sides {
                terminal: area,
                ..Sides::default()
            };
        }
        let scale = self.window.scale_factor() as f32;
        let mut chrome = 2.0 * self.padding * scale;
        if self.tab_position.is_vertical() {
            chrome += self.tab_bar_thickness();
        }
        let kept = |columns| f32::from(columns) * self.renderer.cell_size().width + chrome;
        layout::split(
            area,
            scale,
            kept(MIN_COLUMNS),
            kept(layout::BESIDE_COLUMNS),
            assistant,
            help,
            self.assistant.front,
        )
    }

    pub(super) fn assistant_enabled(&self) -> bool {
        self.assistant.config.enabled
    }

    /// Whether a side panel, or their tabs, is under the pixel `(x, y)`.
    pub(super) fn over_side(&self, x: f32, y: f32) -> bool {
        let sides = self.side_layout();
        [sides.assistant, sides.help, sides.tabs]
            .into_iter()
            .flatten()
            .any(|area: Rect| area.contains(x, y))
    }

    fn over_assistant(&self, x: f32, y: f32) -> bool {
        self.side_layout()
            .assistant
            .is_some_and(|area| area.contains(x, y))
    }

    /// Opens the panel, or closes it. Behind the help panel's tab, it comes to the
    /// front instead. Nothing while the assistant is off.
    pub(super) fn toggle_assistant(&mut self, event_loop: &ActiveEventLoop) {
        if self.assistant.panel.is_open() && self.side_layout().assistant.is_some() {
            self.close_assistant();
        } else {
            self.open_assistant(event_loop);
        }
    }

    /// Opens the panel, or brings it to the front, with the keyboard.
    pub(super) fn open_assistant(&mut self, event_loop: &ActiveEventLoop) {
        if !self.assistant.config.enabled || self.settings_shown() {
            return;
        }
        self.ensure_egui(event_loop);
        self.assistant.panel.open();
        self.assistant.front = Side::Assistant;
        self.assistant.restore_ime = false;
        self.help.focused = false;
        self.clear_composition();
        self.window.set_ime_allowed(false);
        self.probe_provider();
        self.relayout();
        self.update_pointer();
    }

    pub(super) fn close_assistant(&mut self) {
        if !self.assistant.panel.is_open() {
            return;
        }
        self.unfocus_assistant();
        self.assistant.panel.close();
        self.drop_unused_egui();
        self.relayout();
        self.update_hover(false);
        self.update_pointer();
    }

    /// Gives the keyboard back to the active pane.
    pub(super) fn unfocus_assistant(&mut self) {
        if !self.assistant.panel.focused {
            return;
        }
        self.assistant.panel.focused = false;
        self.assistant.restore_ime = true;
        if let Some(layer) = self.egui.as_ref() {
            layer.surrender_focus();
        }
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
        self.window.request_redraw();
    }

    /// What a key press does while the panel has the keyboard, or `None` when it does
    /// not have it. `HelpKey::Close` gives the keyboard back.
    pub(super) fn assistant_key(&self, event: &WindowEvent) -> Option<HelpKey> {
        let WindowEvent::KeyboardInput {
            event: key,
            is_synthetic: false,
            ..
        } = event
        else {
            return None;
        };
        if key.state != ElementState::Pressed
            || !self.assistant.panel.focused
            || self.overlay.is_some()
        {
            return None;
        }
        let action = self
            .keybindings
            .action(&key.logical_key, key.physical_key, self.modifiers);
        // `Escape` leaves the question field too: only an open menu keeps it.
        let menu = self
            .egui
            .as_ref()
            .is_some_and(|layer| egui::Popup::is_any_open(layer.ctx()));
        Some(help_key(
            &key.logical_key,
            self.modifiers.is_empty(),
            action,
            menu,
        ))
    }

    /// Gives the keyboard to the panel when a press falls in it, and takes it back
    /// when a press falls elsewhere.
    pub(super) fn assistant_press(&mut self, event: &WindowEvent) {
        if let WindowEvent::MouseInput {
            state: ElementState::Pressed,
            ..
        } = event
            && self.overlay.is_none()
            && self.assistant.panel.is_open()
        {
            let (x, y) = self.mouse_pixel();
            if self.over_assistant(x, y) {
                self.assistant.panel.focused = true;
                self.assistant.restore_ime = false;
            } else {
                self.unfocus_assistant();
            }
        }
    }

    /// Name of the provider of the active pane: the one picked in the panel, else the
    /// default one.
    pub(super) fn assistant_provider(&self) -> Option<String> {
        let picked = self
            .workspace
            .active_pane()
            .and_then(|pane| pane.assistant.provider.as_ref())
            .filter(|name| self.assistant.config.providers.contains_key(*name));
        picked.cloned().or_else(|| {
            let last = self.assistant.last_provider.as_deref();
            let (name, _) = self.assistant.config.default_provider(last)?;
            Some(name.to_owned())
        })
    }

    /// The names of the providers configured.
    pub(super) fn assistant_providers(&self) -> Vec<String> {
        self.assistant.config.providers.keys().cloned().collect()
    }

    /// What the panel shows of the provider `name`: where it sends its content when
    /// known, whether it always previews, and what it adds by itself.
    pub(super) fn assistant_view(
        &self,
        name: Option<&str>,
    ) -> (Option<Locality>, bool, &'static [provider::Addition]) {
        let Some((name, config)) =
            name.and_then(|name| Some((name, self.assistant.config.providers.get(name)?)))
        else {
            return (None, false, &[]);
        };
        (
            self.assistant.localities.get(name).copied(),
            config.preview == AiPreview::Always,
            provider::additions(config.kind),
        )
    }

    /// Finds where the provider of the active pane sends its content, when not known.
    /// An API is asked on a thread of its own.
    pub(super) fn probe_provider(&mut self) {
        let Some(name) = self.assistant_provider() else {
            return;
        };
        if self.assistant.localities.contains_key(&name) || self.assistant.probing.contains(&name) {
            return;
        }
        let Some(config) = self.assistant.config.providers.get(&name) else {
            return;
        };
        let created = if config.kind.is_cli() {
            None
        } else {
            provider::create(&name, config)
        };
        let Some(created) = created else {
            // A command always sends elsewhere; a provider that cannot be created is
            // treated the same way.
            self.assistant.localities.insert(name, Locality::Remote);
            return;
        };
        self.assistant.probing.insert(name.clone());
        let proxy = self.proxy.clone();
        let generation = self.assistant.generation;
        let asked = name.clone();
        let spawned = thread::Builder::new()
            .name("assistant-locality".to_owned())
            .spawn(move || {
                let locality = created.locality();
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "it only fails once the application is closing"
                )]
                let _ = proxy.send_event(UserEvent::AssistantLocality(asked, generation, locality));
            });
        if let Err(error) = spawned {
            log::warn!("cannot ask where the assistant provider is: {error}");
            self.assistant.probing.remove(&name);
        }
    }

    /// The provider `name` answered where it is: a draft waiting for a local one is
    /// sent.
    pub(super) fn set_locality(&mut self, name: String, generation: u64, locality: Locality) {
        if generation != self.assistant.generation {
            return;
        }
        self.assistant.probing.remove(&name);
        let preview = self
            .assistant
            .config
            .providers
            .get(&name)
            .map_or_else(AiPreview::default, |provider| provider.preview);
        self.assistant.localities.insert(name.clone(), locality);
        let waiting: Vec<PaneId> = self
            .workspace
            .panes()
            .filter(|(_, pane)| pane.assistant.pending)
            .map(|(id, _)| id)
            .collect();
        for id in waiting {
            let Some(pane) = self.workspace.pane_mut(id) else {
                continue;
            };
            pane.assistant.pending = false;
            let direct = pane
                .assistant
                .conversation
                .draft()
                .is_some_and(|draft| sends_directly(locality, preview, draft.action));
            if direct {
                self.send_assistant(id, &name);
            }
        }
        self.window.request_redraw();
    }

    /// Opens the panel on `draft` for the active pane. An action to a local provider
    /// leaves at once.
    pub(super) fn ask_assistant(&mut self, event_loop: &ActiveEventLoop, draft: Draft) {
        self.open_assistant(event_loop);
        if !self.assistant.panel.is_open() {
            return;
        }
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let action = draft.action;
        let name = self.assistant_provider();
        let (locality, always, _) = self.assistant_view(name.as_deref());
        let preview = if always {
            AiPreview::Always
        } else {
            AiPreview::Auto
        };
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        pane.assistant.conversation.set_draft(Some(draft));
        pane.assistant.pending = locality.is_none();
        if let (Some(name), Some(locality)) = (name, locality)
            && sends_directly(locality, preview, action)
        {
            self.send_assistant(id, &name);
        }
    }

    /// Asks `action` about the active pane: about the `clicked` block, or about its
    /// selection or last command. Nothing while the assistant is off or without
    /// anything to ask about.
    pub(super) fn ask_about(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: Asked,
        clicked: Option<BlockId>,
    ) {
        if !self.assistant_enabled() {
            return;
        }
        // Read before the panel opens: it narrows the panes.
        let context = self
            .workspace
            .active_pane()
            .and_then(|pane| pane.assistant_context(action, clicked));
        if let Some(context) = context {
            self.ask_assistant(event_loop, Draft::new(action, Some(context)));
        }
    }

    /// Sends the draft of the pane `pane` to the provider `name`.
    fn send_assistant(&mut self, pane: PaneId, name: &str) {
        let Some(config) = self.assistant.config.providers.get(name) else {
            return;
        };
        let Some(chat) = self
            .workspace
            .pane_mut(pane)
            .map(|pane| &mut pane.assistant)
        else {
            return;
        };
        let Some(sending) = chat.start(name) else {
            return;
        };
        if self.assistant.config.follows_last_used() {
            // The conversation keeps its provider when another pane uses another one.
            chat.provider.get_or_insert_with(|| name.to_owned());
        }
        if self.assistant.last_provider.as_deref() != Some(name) {
            self.assistant.last_provider = Some(name.to_owned());
            remember(name);
        }
        let request = Request {
            system: prompt::system(prompt::language_name(self.lang)),
            messages: sending.messages,
            session: sending.session,
        };
        let id = sending.id;
        let spawned = provider::create(name, config).map(|provider| {
            worker::spawn(
                provider,
                request,
                sending.cancel,
                worker::to_ui(self.proxy.clone(), pane, id),
            )
        });
        match spawned {
            Some(Ok(())) => {}
            Some(Err(error)) => {
                log::warn!("cannot start the assistant request: {error}");
                chat.fail(id, Failure::Interrupted);
            }
            None => chat.fail(id, Failure::Unsupported),
        }
        self.window.request_redraw();
    }

    /// An event of the request `id` of `pane`.
    pub(super) fn assistant_event(&mut self, pane: PaneId, id: RequestId, event: Event) {
        if let Some(pane) = self.workspace.pane_mut(pane) {
            if let Event::Failed(failure) = &event {
                log::warn!("the assistant request failed: {failure}");
            }
            pane.assistant.receive(id, event);
            self.window.request_redraw();
        }
    }

    /// Carries out what the panel asked in the last egui frame.
    pub(super) fn after_assistant_frame(&mut self) {
        if std::mem::take(&mut self.assistant.restore_ime) && !self.settings_shown() {
            self.window.set_ime_allowed(self.ime_allowed);
        }
        let requests = self.assistant.panel.take_requests();
        if requests.close {
            self.close_assistant();
            return;
        }
        let active = self.workspace.active_pane_id();
        if let Some(name) = requests.provider
            && let Some(pane) = active.and_then(|id| self.workspace.pane_mut(id))
        {
            pane.assistant.provider = Some(name);
            pane.assistant.pending = false;
            self.probe_provider();
            self.window.request_redraw();
        }
        if requests.cancel
            && let Some(pane) = active.and_then(|id| self.workspace.pane_mut(id))
        {
            pane.assistant.cancel();
            self.window.request_redraw();
        }
        if requests.send
            && let Some(id) = active
            && let Some(name) = self.assistant_provider()
        {
            self.send_assistant(id, &name);
        }
        if let Some(command) = requests.insert
            && let Some(pane) = active.and_then(|id| self.workspace.pane_mut(id))
        {
            // The shell may have left its prompt since the frame.
            match pane.insert_command(&command) {
                Ok(()) => {
                    self.reset_blink();
                    self.unfocus_assistant();
                }
                Err(refusal) => log::warn!("the command was not inserted: {refusal:?}"),
            }
            self.window.request_redraw();
        }
        if let Some(command) = requests.run
            && let Some(pane) = active.and_then(|id| self.workspace.pane_mut(id))
        {
            match pane.execute_command(&command) {
                Ok(()) => {
                    self.reset_blink();
                    self.unfocus_assistant();
                }
                Err(refusal) => log::warn!("the command was not run: {refusal:?}"),
            }
            self.window.request_redraw();
        }
        if let Some(command) = requests.copy {
            self.set_clipboard(Some(command));
        }
        if let Some(address) = requests.link {
            opener::open(&address);
        }
        if requests.width {
            self.relayout();
        }
        if requests.resized
            && let Some(area) = self.side_layout().assistant
        {
            // The width shown, not the one dragged past the bounds of the window.
            let scale = self.window.scale_factor() as f32;
            self.assistant.panel.set_width(area.width / scale);
        }
    }

    /// Brings the panel `side` to the front of the shared area.
    pub(super) fn show_side(&mut self, side: Side) {
        if self.assistant.front == side {
            return;
        }
        self.assistant.front = side;
        match side {
            Side::Assistant => {
                self.help.focused = false;
                if self.assistant.panel.is_open() {
                    self.assistant.panel.focus();
                }
            }
            Side::Help => self.unfocus_assistant(),
        }
        self.relayout();
    }

    /// Takes a new `[ai]` section. Turned off, the assistant closes and every request
    /// is cancelled.
    pub(super) fn apply_assistant_config(&mut self, config: &AiConfig) {
        if self.assistant.config == *config {
            return;
        }
        self.assistant.config = config.clone();
        self.assistant.generation += 1;
        self.assistant.localities.clear();
        self.assistant.probing.clear();
        if !config.enabled {
            for (_, pane) in self.workspace.panes_mut() {
                pane.assistant.cancel();
            }
            self.close_assistant();
        } else if self.assistant.panel.is_open() {
            self.probe_provider();
        }
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_action_to_a_local_provider_leaves_at_once() {
        for action in [Asked::Explain, Asked::Fix] {
            assert!(sends_directly(Locality::Local, AiPreview::Auto, action));
            assert!(!sends_directly(Locality::Remote, AiPreview::Auto, action));
            assert!(!sends_directly(Locality::Local, AiPreview::Always, action));
        }
        for action in [Asked::Suggest, Asked::Ask] {
            assert!(!sends_directly(Locality::Local, AiPreview::Auto, action));
        }
    }
}
