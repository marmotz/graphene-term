//! The assistant panel of a session (`assistant::panel`): beside the terminal, with the
//! help panel or in its tab, showing the conversation of the active pane. A request runs
//! on a thread of its own (`assistant::worker`), its events coming back to the pane
//! that asked.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::thread;

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

use crate::assistant::chat::Choice;
use crate::assistant::image::{Image, ImageError};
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
    /// Where each provider and model asked about sends its content.
    localities: HashMap<Choice, Locality>,
    /// Those being asked.
    probing: HashSet<Choice>,
    /// Raised when the providers change: an older answer is ignored.
    generation: u64,
    /// The panel gave the keyboard back: the terminal's input method is restored after
    /// the next frame, past what egui asks in it.
    restore_ime: bool,
    /// Who the last request was sent to, in this window or a former one.
    last: Option<Choice>,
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
            last: state::path().and_then(|file| {
                let state = AssistantState::load(&file);
                Some(Choice {
                    provider: state.last_provider?,
                    model: state.last_model,
                })
            }),
        }
    }
}

/// Who a pane asks: what was `picked` in it while it is still configured, else the
/// default provider, with the model used `last` when the default is the last one used.
fn choice_of(config: &AiConfig, picked: Option<&Choice>, last: Option<&Choice>) -> Option<Choice> {
    let picked = picked.filter(|picked| config.providers.contains_key(&picked.provider));
    let (name, provider) = match picked {
        Some(picked) => config
            .providers
            .get_key_value(&picked.provider)
            .map(|(name, provider)| (name.as_str(), provider))?,
        None => config.default_provider(last.map(|last| last.provider.as_str()))?,
    };
    let remembered =
        last.filter(|last| config.follows_last_used() && last.provider.as_str() == name);
    let model = picked.or(remembered).and_then(|from| from.model.as_deref());
    Some(Choice {
        provider: name.to_owned(),
        model: provider.offered(model).map(str::to_owned),
    })
}

/// Writes who was used last, for the next launch.
fn remember(choice: &Choice) {
    let Some(file) = state::path() else {
        return;
    };
    let written = AssistantState {
        last_provider: Some(choice.provider.clone()),
        last_model: choice.model.clone(),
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

    /// Who the active pane asks.
    pub(super) fn assistant_choice(&self) -> Option<Choice> {
        let picked = self
            .workspace
            .active_pane()
            .and_then(|pane| pane.assistant.picked.as_ref());
        choice_of(&self.assistant.config, picked, self.assistant.last.as_ref())
    }

    /// The names of the providers configured.
    pub(super) fn assistant_providers(&self) -> Vec<String> {
        self.assistant.config.providers.keys().cloned().collect()
    }

    /// The models `choice`'s provider can be asked, and its default one.
    pub(super) fn assistant_models(
        &self,
        choice: Option<&Choice>,
    ) -> (Vec<Option<String>>, Option<String>) {
        choice
            .and_then(|choice| self.assistant.config.providers.get(&choice.provider))
            .map_or_else(Default::default, |provider| {
                (provider.choices(), provider.model.clone())
            })
    }

    /// What the panel shows of `choice`: where its content goes when known, whether it
    /// always previews, and what the provider adds by itself.
    pub(super) fn assistant_view(
        &self,
        choice: Option<&Choice>,
    ) -> (Option<Locality>, bool, &'static [provider::Addition]) {
        let Some((choice, config)) = choice.and_then(|choice| {
            Some((
                choice,
                self.assistant.config.providers.get(&choice.provider)?,
            ))
        }) else {
            return (None, false, &[]);
        };
        (
            self.assistant.localities.get(choice).copied(),
            config.preview == AiPreview::Always,
            provider::additions(config.kind),
        )
    }

    /// Finds where the content of the active pane goes, when not known. An API is asked
    /// on a thread of its own.
    pub(super) fn probe_provider(&mut self) {
        let Some(choice) = self.assistant_choice() else {
            return;
        };
        if self.assistant.localities.contains_key(&choice)
            || self.assistant.probing.contains(&choice)
        {
            return;
        }
        let Some(config) = self.assistant.config.providers.get(&choice.provider) else {
            return;
        };
        let created = if config.kind.is_cli() {
            None
        } else {
            provider::create(
                &choice.provider,
                &config.with_model(choice.model.as_deref()),
            )
        };
        let Some(created) = created else {
            // A command always sends elsewhere; a provider that cannot be created is
            // treated the same way.
            self.assistant.localities.insert(choice, Locality::Remote);
            return;
        };
        self.assistant.probing.insert(choice.clone());
        let proxy = self.proxy.clone();
        let generation = self.assistant.generation;
        let asked = choice.clone();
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
            self.assistant.probing.remove(&choice);
        }
    }

    /// Where `choice` sends its content is known: a draft waiting for a local one is
    /// sent.
    pub(super) fn set_locality(&mut self, choice: Choice, generation: u64, locality: Locality) {
        if generation != self.assistant.generation {
            return;
        }
        self.assistant.probing.remove(&choice);
        let preview = self
            .assistant
            .config
            .providers
            .get(&choice.provider)
            .map_or_else(AiPreview::default, |provider| provider.preview);
        self.assistant.localities.insert(choice.clone(), locality);
        let waiting: Vec<PaneId> = self
            .workspace
            .panes()
            .filter(|(_, pane)| {
                pane.assistant.pending
                    && choice_of(
                        &self.assistant.config,
                        pane.assistant.picked.as_ref(),
                        self.assistant.last.as_ref(),
                    )
                    .as_ref()
                        == Some(&choice)
            })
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
                .is_some_and(|draft| sends_directly(locality, preview, draft.action))
                && !pane.assistant.conversation.holds_images();
            if direct {
                self.send_assistant(id, &choice);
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
        let choice = self.assistant_choice();
        let (locality, always, _) = self.assistant_view(choice.as_ref());
        let preview = if always {
            AiPreview::Always
        } else {
            AiPreview::Auto
        };
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        pane.assistant.conversation.replace_draft(draft);
        let images = pane.assistant.conversation.holds_images();
        pane.assistant.pending = locality.is_none();
        // Images are always looked at before they leave.
        if let (Some(choice), Some(locality)) = (choice, locality)
            && !images
            && sends_directly(locality, preview, action)
        {
            self.send_assistant(id, &choice);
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

    /// Sends the draft of the pane `pane` to `choice`.
    fn send_assistant(&mut self, pane: PaneId, choice: &Choice) {
        let name = choice.provider.as_str();
        let Some(config) = self
            .assistant
            .config
            .providers
            .get(name)
            .map(|config| config.with_model(choice.model.as_deref()))
        else {
            return;
        };
        let reads = self.reads_images(choice);
        let Some(chat) = self
            .workspace
            .pane_mut(pane)
            .map(|pane| &mut pane.assistant)
        else {
            return;
        };
        if !reads && chat.conversation.holds_images() {
            // The panel says why.
            chat.pending = false;
            return;
        }
        let Some(sending) = chat.start(choice) else {
            return;
        };
        if self.assistant.config.follows_last_used() {
            // The conversation keeps its choice when another pane uses another one.
            chat.picked.get_or_insert_with(|| choice.clone());
        }
        if self.assistant.last.as_ref() != Some(choice) {
            self.assistant.last = Some(choice.clone());
            remember(choice);
        }
        let request = Request {
            system: prompt::system(prompt::language_name(self.lang)),
            messages: sending.messages,
            session: sending.session,
        };
        let id = sending.id;
        let spawned = provider::create(name, &config).map(|provider| {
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

    /// Pastes the text of the clipboard in the question field, or attaches its image.
    pub(super) fn paste_in_assistant(&mut self) {
        let Some(clipboard) = self.clipboard.as_mut() else {
            return;
        };
        let event = match clipboard.get_text() {
            Ok(text) if !text.is_empty() => egui::Event::Paste(text),
            text => match clipboard.get_image() {
                Ok(image) => egui::Event::PasteImage(std::sync::Arc::new(
                    egui::ColorImage::from_rgba_unmultiplied(
                        [image.width, image.height],
                        &image.bytes,
                    ),
                )),
                Err(error) => {
                    log::debug!("no image to paste: {error}");
                    if let Err(error) = text {
                        log::warn!("cannot read the clipboard: {error}");
                    }
                    return;
                }
            },
        };
        self.egui_push(event);
    }

    /// Attaches a file dropped on the window while the assistant is shown. Its
    /// position is not known: no system gives it during a drag.
    pub(super) fn drop_on_assistant(&mut self, path: &Path) {
        if self.side_layout().assistant.is_none() || self.overlay.is_some() {
            return;
        }
        let choice = self.assistant_choice();
        let reads = choice.is_some_and(|choice| self.reads_images(&choice));
        // A file the model cannot receive is not even read.
        let image = if reads {
            Image::from_file(path)
        } else {
            Err(ImageError::NotAccepted)
        };
        if let Some(pane) = self
            .workspace
            .active_pane_id()
            .and_then(|id| self.workspace.pane_mut(id))
        {
            self.assistant
                .panel
                .attach(&mut pane.assistant, image, reads);
            self.window.request_redraw();
        }
    }

    /// Whether the model of `choice` accepts images.
    pub(super) fn reads_images(&self, choice: &Choice) -> bool {
        self.assistant
            .config
            .providers
            .get(&choice.provider)
            .is_some_and(|provider| provider.reads_images(choice.model.as_deref()))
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
        if let Some(choice) = requests.choice
            && let Some(pane) = active.and_then(|id| self.workspace.pane_mut(id))
        {
            pane.assistant.picked = Some(choice);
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
            && let Some(choice) = self.assistant_choice()
        {
            self.send_assistant(id, &choice);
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
    use std::path::Path;

    use super::*;
    use crate::config::Config;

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

    #[test]
    fn a_pane_asks_what_it_picked_else_the_default_with_its_last_model() {
        let toml = "[ai]\nprovider = \"@last-used\"\n\
                    [ai.providers.a]\ntype = \"codex\"\nmodels = [{ name = \"x\" }]\n\
                    [ai.providers.b]\ntype = \"codex\"\nmodels = [{ name = \"y\" }]\n";
        let config = |text: &str| {
            let previous = Config::default();
            let (config, errors) = Config::parse(text, &previous, Path::new("config.toml"));
            assert_eq!(errors, vec![]);
            config.ai
        };
        let of = |provider: &str, model: &str| Choice {
            model: Some(model.to_owned()),
            ..Choice::of(provider)
        };
        let ai = config(toml);
        let last = of("b", "y");
        assert_eq!(choice_of(&ai, None, Some(&last)), Some(last.clone()));
        // The default model picked in a pane stays, whatever was used last.
        let picked = Choice::of("b");
        assert_eq!(
            choice_of(&ai, Some(&picked), Some(&last)),
            Some(picked.clone())
        );
        // What is no longer configured falls back.
        assert_eq!(
            choice_of(&ai, Some(&of("a", "gone")), Some(&last)),
            Some(Choice::of("a"))
        );
        assert_eq!(
            choice_of(&ai, Some(&of("gone", "x")), Some(&last)),
            Some(last.clone())
        );
        let fixed = config(&toml.replace("@last-used", "b"));
        assert_eq!(choice_of(&fixed, None, Some(&last)), Some(Choice::of("b")));
    }
}
