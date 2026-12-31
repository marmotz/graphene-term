//! The settings: [`SettingsWindow`], drawn in the egui layer (`renderer::egui_layer`)
//! of the window hosting it: the first steps window of a terminal, or the window of
//! the settings process ([`run_window`]). Each change is
//! written to `config.toml` at once; the hot reload applies it to the terminal and
//! refreshes the view. What else goes back to the terminal goes through
//! [`TerminalLink`].

mod assistant;
mod keys;
mod link;
mod model;
mod search;
mod snippets;
mod trigger_editor;
mod view;
mod window;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cosmic_text::fontdb;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::Window;

use crate::config::edit::ConfigEdit;
use crate::config::edit::ai::AiOp;
use crate::config::edit::layouts::LayoutOp;
use crate::config::edit::profiles::ProfileOp;
use crate::config::edit::triggers::TriggerOp;
use crate::config::{self, Config, ConfigError};
use crate::i18n::{self, Lang, Msg, SettingsField as Field, SettingsMsg, SettingsSection};
use crate::input::Action;
use crate::input::keybindings::Shortcut;
use crate::input::platform::event_shortcut_key;
use crate::platform::keychain::SystemKeychain;
use crate::platform::opener;
use crate::renderer::egui_layer::EguiLayer;
use crate::state::history::writer::History;
use crate::theme;
use crate::theme::appearance::Appearance;
use crate::theme::edit::CreateError;
use crate::theme::import::ImportError;
use crate::theme::palette::Palette;

use crate::platform::keychain::header_account;
use assistant::AssistantOp;
pub use assistant::{Replies, Reply};
use keys::closes_settings;
use link::Outbound;
pub use link::listener::{Incoming as LinkIncoming, TerminalListener};
pub use link::open::OpenRequest;
#[cfg(test)]
pub use link::protocol::HelpMessage;
pub use link::protocol::{TerminalState, ToSettings, ToTerminal};
pub use link::{HelpRequest, Requests, TerminalLink};
use model::{Change, SettingsModel, ThemeOp};
pub use model::{LoadErrors, reference};
use snippets::SnippetOp;
pub use trigger_editor::{Preview, TriggerQuery};
use view::{Edits, HistoryOp, ImportRequest, Refusal, View};
pub use window::{open as open_window, run as run_window};

/// What the host does after an event of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Keep,
    /// The user left the settings, with `Escape` or the shortcut closing a tab.
    Leave,
}

pub struct SettingsWindow {
    /// The window the settings are drawn in.
    window: Arc<Window>,
    view: View,
    model: SettingsModel,
    /// The config directory, holding the `config.toml` and `keybindings.toml` edited.
    dir: PathBuf,
    lang: Lang,
    /// Modifiers held, for a captured shortcut.
    modifiers: ModifiersState,
    /// The colors shown in the terminal while a color of the active theme is picked.
    preview: LivePreview,
    /// Where the keychain and the test request of the assistant section reply.
    replies: Replies,
    /// The edits of the last pass of the egui frame, written once the frame has run.
    shown: Edits,
    /// Saving a provider turns the assistant on (the first steps window).
    enables_assistant: bool,
    /// Whether the snippets section was shown at the last frame.
    snippets_shown: bool,
    /// The thread recording the finished blocks.
    history: History,
    /// Whether the history section was shown at the last frame.
    history_shown: bool,
    /// What is yet to be sent to the terminal.
    outbound: Outbound,
}

impl SettingsWindow {
    /// Opens the settings in `window`, labelled in `lang`, showing `config` and
    /// the `errors` of its last load under the system `appearance`, with the monospaced
    /// families of `fonts`; changes are written to the files of `dir`.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        event_loop: &ActiveEventLoop,
        window: Arc<Window>,
        fonts: &fontdb::Database,
        lang: Lang,
        config: &Config,
        errors: &LoadErrors,
        appearance: Appearance,
        dir: PathBuf,
        replies: Replies,
        history: History,
    ) -> Self {
        let mut model = SettingsModel::new(config, errors, Some(dir.clone()), appearance);
        model.set_font_families(model::monospace_families(fonts));
        model.set_installed_families(model::installed_families(fonts));
        model.set_font_styles(
            model::monospace_styles(fonts),
            Some(fonts.family_name(&fontdb::Family::Monospace).to_owned()),
        );
        model.set_quick_supported(crate::quick_terminal::supported(
            is_wayland(event_loop),
            crate::quick_terminal::has_x_server(),
        ));
        model.set_snippet_env(snippets::Env {
            global: Some(dir.join(crate::snippets::discovery::GLOBAL_DIR)),
            home: std::env::var_os("HOME").map(PathBuf::from),
            ..snippets::Env::default()
        });
        model.set_screens(
            event_loop
                .available_monitors()
                .filter_map(|monitor| monitor.name())
                .collect(),
        );

        let mut settings = Self {
            window,
            view: View::opened(),
            model,
            dir,
            lang,
            modifiers: ModifiersState::empty(),
            preview: LivePreview::default(),
            replies,
            shown: Edits::default(),
            enables_assistant: false,
            snippets_shown: false,
            history,
            history_shown: false,
            outbound: Outbound::default(),
        };
        settings.apply(lang, config, errors, appearance);
        settings
    }

    /// Relabels the settings in `lang` and shows `config` and its `errors` under the system
    /// `appearance`, after a reload.
    pub fn apply(
        &mut self,
        lang: Lang,
        config: &Config,
        errors: &LoadErrors,
        appearance: Appearance,
    ) {
        self.model.refresh(config, errors, appearance);
        self.model.set_lang(lang);
        self.view.reset_inputs();
        self.model
            .set_theme_choices(theme::available(Some(&self.dir), &config.theme.unlocked));
        self.lang = lang;
        // The terminals reload the theme too: an imported one is sent again.
        if self.model.draft().is_some() {
            self.preview = LivePreview::default();
        }
        self.window.request_redraw();
    }

    /// Sends the terminal what it has to do since the last call. To call after each event
    /// and each frame, leaving the settings included.
    pub fn send(&mut self, link: &mut dyn TerminalLink) {
        let colors = self.take_preview();
        let query = self.view.take_trigger_query();
        self.outbound.hold_colors = self.model.draft().is_some();
        self.outbound.send(colors, query, link);
    }

    /// Shows what the pattern of the trigger editor finds, asked through
    /// [`TerminalLink::preview_triggers`].
    pub fn show_trigger_preview(&mut self, preview: Preview) {
        self.view.show_trigger_preview(preview);
        self.window.request_redraw();
    }

    /// The colors the terminal shows after the last event of the settings, when they changed:
    /// the active theme with the color being picked, or the imported theme, then the
    /// active theme as loaded once the picker closes and nothing is imported. The egui layer takes them too, so both follow the picker.
    fn take_preview(&mut self) -> Option<Palette> {
        let wanted = self.model.live_preview(self.view.picked());
        let palette = self
            .preview
            .update(wanted, || self.model.active_palette())?;
        self.window.request_redraw();
        Some(palette)
    }

    /// Handles an event of the window while the settings are shown, handing it to the egui
    /// `layer` unless the settings take it (a captured shortcut, `Escape`). The pointer
    /// events over the tab bar and the overlays are the window's, not the tab's.
    pub fn window_event(&mut self, event: &WindowEvent, layer: &mut EguiLayer) -> Outcome {
        match event {
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            // A captured shortcut is read from the winit event, to match it as the
            // terminal does; egui does not see the key press.
            WindowEvent::KeyboardInput { event: key, .. }
                if self.view.capturing() && key.state == ElementState::Pressed =>
            {
                // A held key must not fill a sequence with repeats.
                if key.repeat {
                    return Outcome::Keep;
                }
                let changes = self.view.captured_key(
                    &self.model,
                    &event_shortcut_key(key, self.modifiers),
                    key.physical_key,
                    self.modifiers,
                );
                if !changes.is_empty() {
                    self.write(&Edits {
                        changes,
                        ..Edits::default()
                    });
                }
                self.window.request_redraw();
                return Outcome::Keep;
            }
            // The shortcut closing a tab closes the settings.
            WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } if key.state == ElementState::Pressed && self.closes_on(key, layer) => {
                return Outcome::Leave;
            }
            // The search shortcut goes to the search field, whatever has the focus.
            WindowEvent::KeyboardInput { event: key, .. }
                if key.state == ElementState::Pressed
                    && self.model.action(
                        &event_shortcut_key(key, self.modifiers),
                        key.physical_key,
                        self.modifiers,
                    ) == Some(Action::OpenSearch) =>
            {
                self.view.focus_search();
                self.window.request_redraw();
                return Outcome::Keep;
            }
            // Escape alone leaves the settings, unless egui uses it (an open popup, a focused
            // field) or it dismisses a shortcut conflict or the search. The search field
            // has the focus when the settings open: while empty, it lets Escape through.
            WindowEvent::KeyboardInput { event: key, .. }
                if leaves_on_escape(&key.logical_key, key.state, self.modifiers)
                    && (!layer.uses_escape() || self.view.in_empty_search()) =>
            {
                if self.view.escape() {
                    self.window.request_redraw();
                    return Outcome::Keep;
                }
                return Outcome::Leave;
            }
            _ => {}
        }
        layer.on_window_event(event);
        Outcome::Keep
    }

    /// Whether the press of `key` closes the settings (see [`closes_settings`]).
    fn closes_on(&self, key: &KeyEvent, layer: &EguiLayer) -> bool {
        let shortcut_key = event_shortcut_key(key, self.modifiers);
        let action = self
            .model
            .action(&shortcut_key, key.physical_key, self.modifiers);
        let shortcut = Shortcut::from_event(&shortcut_key, key.physical_key, self.modifiers);
        closes_settings(action, shortcut, layer.text_edit_focused())
    }

    /// Writes the color of a picker still open, before the settings are left.
    pub fn leave(&mut self) {
        let mut edits = Edits::default();
        edits.profile_ops.extend(self.view.finish_profile_color());
        if let Some(op) = self.view.finish_picking() {
            edits.push_theme_op(&self.model, op);
        }
        if !edits.is_empty() {
            self.write(&edits);
        }
        // Leaving drops an imported theme not saved.
        self.model.cancel_draft();
        self.view.end_import();
        // egui may have asked for the input method of a text field.
        self.window.set_ime_allowed(false);
    }

    /// Writes the `edits` of a frame to the files, and shows the result before the
    /// reload reports it.
    fn write(&mut self, edits: &Edits) {
        let mut changes = edits.changes.clone();
        // The setting is only written once the history can record.
        if take_history_activation(&mut changes) {
            self.history.activate();
        }
        for op in &edits.history_ops {
            match op {
                HistoryOp::Retry => self.history.retry(),
                HistoryOp::EraseAll => self.history.erase_all(),
            }
        }
        let mut theme_ops = edits.theme_ops.clone();
        self.model.take_draft_colors(&mut theme_ops);
        if !changes.is_empty() || !theme_ops.is_empty() {
            let edited = self.model.edited_theme().to_owned();
            let picks = self.model.picks_theme(&changes, &theme_ops);
            let (next, result) = write_edits(&self.dir, &edited, &changes, &theme_ops);
            let (config, errors) = config::reload_from(&self.dir, self.model.config());
            self.model.written(config, errors);
            let unlocked = &self.model.config().theme.unlocked;
            let choices = theme::available(Some(&self.dir), unlocked);
            self.model.set_theme_choices(choices);
            if let Some(name) = next {
                self.model.edit_theme(&name);
            }
            match result {
                Ok(()) => self.outbound.theme_picked |= picks,
                Err(error) => {
                    log::warn!("{}", error.text(Lang::EnUs));
                    self.model.write_failed(&error);
                }
            }
        }
        self.write_snippet_ops(&edits.snippet_ops);
        self.write_profile_ops(&edits.profile_ops);
        self.write_layout_ops(&edits.layout_ops);
        self.write_trigger_ops(&edits.trigger_ops);
        remove_unknown_keys(&self.dir, &mut self.model, &edits.key_removals);
        self.run_assistant_ops(&edits.assistant_ops);
        if self.enables_assistant {
            self.enable_assistant(&edits.assistant_ops);
        }
        if let Some(name) = &edits.save_layout {
            self.outbound.save_layout = Some(name.clone());
        }
        if let Some(name) = &edits.edit_theme {
            self.model.edit_theme(name);
        }
        if let Some(request) = &edits.theme_import {
            self.theme_import(request);
        }
        if edits.open_themes_dir {
            match themes_dir(&self.dir) {
                Ok(dir) => opener::open(&dir),
                Err(error) => log::warn!("cannot create {}: {error}", theme::THEMES_DIR),
            }
        }
        self.window.request_redraw();
    }

    /// Does what the theme editor asks about a theme import.
    fn theme_import(&mut self, request: &ImportRequest) {
        match request {
            ImportRequest::Choose => {
                if let Err(error) = ask_theme_file(&self.window, self.lang, self.replies.clone()) {
                    log::warn!("cannot open the file dialog: {error}");
                    self.view.file_dialog_closed();
                    self.view.import_failed(&ImportError::Read(error));
                }
            }
            ImportRequest::Save { name, replace } => match self.model.save_draft(name, *replace) {
                Ok(()) => self.view.end_import(),
                Err(CreateError::Name(error)) => self.view.import_refused(Refusal::Name(error)),
                Err(CreateError::Taken(taken)) => self.view.import_refused(Refusal::Taken(taken)),
                Err(CreateError::Write(error)) => {
                    log::warn!("{}", error.text(Lang::EnUs));
                    self.model.write_failed(&error);
                }
            },
            ImportRequest::Cancel => {
                self.model.cancel_draft();
                self.view.end_import();
            }
        }
    }

    /// Imports the theme file chosen in the dialog, if any, and shows it unsaved.
    fn import_theme_file(&mut self, path: Option<PathBuf>) {
        self.view.file_dialog_closed();
        if let Some(path) = path {
            // The open picker belongs to the theme shown until now.
            if let Some(op) = self.view.finish_picking() {
                let mut edits = Edits::default();
                edits.push_theme_op(&self.model, op);
                self.write(&edits);
            }
            match self.model.import_theme(&path) {
                Ok(name) => self.view.start_import(name),
                Err(error) => {
                    log::warn!("cannot import {}: {error}", path.display());
                    self.view.import_failed(&error);
                }
            }
        }
        self.window.request_redraw();
    }

    /// Writes the changes of the snippets section, in order, up to the first that fails,
    /// then reads the snippet tree again.
    fn write_snippet_ops(&mut self, ops: &[SnippetOp]) {
        if ops.is_empty() {
            return;
        }
        for op in ops {
            if let Err(error) = op.write() {
                log::warn!("{}", error.text(Lang::EnUs));
                self.model.write_failed(&error);
                break;
            }
        }
        self.model.read_snippet_roots();
    }

    /// Writes the changes of the profiles section, in order, up to the first that fails,
    /// then reads the configuration and the profiles again.
    fn write_profile_ops(&mut self, ops: &[ProfileOp]) {
        if ops.is_empty() {
            return;
        }
        for op in ops {
            if let Err(error) = op.write(&self.dir) {
                log::warn!("{}", error.text(Lang::EnUs));
                self.model.write_failed(&error);
                return self.model.read_profiles();
            }
        }
        // Renames and rules also change `config.toml`.
        let (config, errors) = config::reload_from(&self.dir, self.model.config());
        self.model.written(config, errors);
    }

    /// Writes the changes of the layouts section, in order, up to the first that fails,
    /// then reads the configuration and the layouts again.
    fn write_layout_ops(&mut self, ops: &[LayoutOp]) {
        if ops.is_empty() {
            return;
        }
        for op in ops {
            if let Err(error) = op.write(&self.dir) {
                log::warn!("{}", error.text(Lang::EnUs));
                self.model.write_failed(&error);
                return self.model.read_layouts();
            }
        }
        // Renames also change `config.toml` and the shortcuts.
        let (config, errors) = config::reload_from(&self.dir, self.model.config());
        self.model.written(config, errors);
    }

    /// Writes the changes of the triggers section, in order, up to the first that fails,
    /// then reads the configuration again.
    fn write_trigger_ops(&mut self, ops: &[TriggerOp]) {
        if ops.is_empty() {
            return;
        }
        let failed = ops.iter().find_map(|op| op.write(&self.dir).err());
        let (config, errors) = config::reload_from(&self.dir, self.model.config());
        self.model.written(config, errors);
        if let Some(error) = failed {
            log::warn!("{}", error.text(Lang::EnUs));
            self.model.write_failed(&error);
        }
    }

    /// Does what the assistant section asks: the file at once, the keychain and the test
    /// request on their own threads.
    /// Turns the assistant on when one of `ops` saved a provider.
    fn enable_assistant(&mut self, ops: &[AssistantOp]) {
        let saved = ops.iter().any(|op| {
            matches!(op, AssistantOp::Save { name, .. }
                if self.model.config().ai.providers.contains_key(name))
        });
        if !saved || self.model.on(Field::AiEnabled) {
            return;
        }
        let changes = self.view.turn_on(&self.model, Field::AiEnabled);
        self.write(&Edits {
            changes,
            ..Edits::default()
        });
    }

    #[expect(clippy::too_many_lines, reason = "one arm per assistant operation")]
    fn run_assistant_ops(&mut self, ops: &[AssistantOp]) {
        for op in ops {
            match op {
                AssistantOp::Save {
                    name,
                    provider,
                    key,
                    headers,
                    forgotten,
                } => {
                    let write = AiOp::Set {
                        name: name.clone(),
                        provider: provider.clone(),
                    };
                    if self.write_ai(&write) {
                        self.view.provider_saved(name, provider);
                        let mut writes: Vec<_> = headers
                            .iter()
                            .map(|(header, value)| (header_account(name, header), value.clone()))
                            .collect();
                        writes.extend(key.clone().map(|key| (name.clone(), key)));
                        let deletes = forgotten
                            .iter()
                            .map(|header| header_account(name, header))
                            .collect();
                        let replies = Some(self.replies.clone());
                        assistant::change_keychain(
                            SystemKeychain,
                            name.clone(),
                            writes,
                            deletes,
                            replies,
                        );
                    }
                }
                AssistantOp::Remove {
                    name,
                    kind,
                    headers,
                } => {
                    if self.write_ai(&AiOp::Remove(name.clone())) && !kind.is_cli() {
                        let mut deletes: Vec<_> = headers
                            .iter()
                            .map(|header| header_account(name, header))
                            .collect();
                        deletes.push(name.clone());
                        assistant::change_keychain(
                            SystemKeychain,
                            name.clone(),
                            Vec::new(),
                            deletes,
                            None,
                        );
                    }
                }
                AssistantOp::RemoveKey(name) => {
                    let replies = Some(self.replies.clone());
                    let deletes = vec![name.clone()];
                    assistant::change_keychain(
                        SystemKeychain,
                        name.clone(),
                        Vec::new(),
                        deletes,
                        replies,
                    );
                }
                AssistantOp::Models {
                    id,
                    name,
                    provider,
                    key,
                    headers,
                } => {
                    let Some(cancel) = self.view.models_cancel(*id) else {
                        continue;
                    };
                    // The name of the model, which may not be typed yet, is not sent.
                    let mut provider = provider.clone();
                    provider.model.get_or_insert_default();
                    match assistant::typed_api(name, &provider, key.clone(), headers.clone()) {
                        Some(api) => {
                            assistant::load_models(api, *id, cancel, self.replies.clone());
                        }
                        // The button is only shown for an API.
                        None => log::warn!("the provider {name} has no list of models"),
                    }
                }
                AssistantOp::Test {
                    id,
                    name,
                    provider,
                    key,
                    headers,
                } => {
                    let Some(cancel) = self.view.test_cancel(*id) else {
                        continue;
                    };
                    match assistant::tested(name, provider, key.clone(), headers.clone()) {
                        Some(tested) => {
                            assistant::test(tested, *id, cancel, self.replies.clone());
                        }
                        // The button is disabled for a table lacking what its type needs.
                        None => log::warn!("the provider {name} cannot be tested"),
                    }
                }
            }
        }
    }

    /// Writes `op` to the file and reads it again; `false` when it cannot be written.
    fn write_ai(&mut self, op: &AiOp) -> bool {
        let result = op.write(&self.dir);
        let (config, errors) = config::reload_from(&self.dir, self.model.config());
        self.model.written(config, errors);
        match result {
            Ok(()) => true,
            Err(error) => {
                log::warn!("{}", error.text(Lang::EnUs));
                self.model.write_failed(&error);
                false
            }
        }
    }

    /// Takes what a thread of the settings replied: the assistant section's, or the file
    /// chosen for a theme import.
    pub fn take_reply(&mut self, reply: Reply) {
        match reply {
            Reply::ThemeFile(path) => self.import_theme_file(path),
            reply => self.view.assistant_reply(reply),
        }
        self.window.request_redraw();
    }

    /// Reads the layouts again: after the window was saved as one.
    pub fn layouts_saved(&mut self) {
        self.model.read_layouts();
        self.window.request_redraw();
    }

    /// Whether the section shown needs the directories of the panes, which the window
    /// gives with [`Self::set_snippet_dirs`]. The snippet tree is read again when the
    /// section opens, to show the files changed by hand since. Nothing is wanted while an
    /// input is pending, so that it stays in the folder it was started in.
    pub fn wants_snippet_dirs(&mut self) -> bool {
        let shown = self.view.section == SettingsSection::Snippets;
        if shown && !self.snippets_shown {
            self.model.read_snippet_roots();
        }
        self.snippets_shown = shown;
        self.view.follows_pane_dirs()
    }

    /// Gives the current directory of each pane of the window and of the active one, the
    /// projects of the snippets section are found from. The tree is read again when they
    /// changed.
    pub fn set_snippet_dirs(&mut self, mut pane_dirs: Vec<PathBuf>, active_dir: Option<PathBuf>) {
        // The panes come in no particular order.
        pane_dirs.sort();
        pane_dirs.dedup();
        let env = self.model.snippet_env();
        if env.pane_dirs == pane_dirs && env.active_dir == active_dir {
            return;
        }
        let env = snippets::Env {
            pane_dirs,
            active_dir,
            ..env.clone()
        };
        self.model.set_snippet_env(env);
    }

    /// Shows `section`, from its top unless shown already.
    pub fn show_section(&mut self, section: SettingsSection) {
        if let Some(op) = self.view.show_section(section) {
            let mut edits = Edits::default();
            edits.push_theme_op(&self.model, op);
            self.write(&edits);
        }
        self.window.request_redraw();
    }

    /// Shows the trigger editor on a new trigger looking for `pattern`.
    pub fn new_trigger(&mut self, pattern: String) {
        self.show_section(SettingsSection::Triggers);
        self.view.new_trigger(pattern);
        self.window.request_redraw();
    }

    /// Draws the settings in `ui`, the content area of a pass of the window's egui frame;
    /// [`Self::write_shown`] writes its changes once the frame has run.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let history = self.view.section == SettingsSection::History;
        if history && !self.history_shown {
            // Other windows write to the history too: read its size again.
            self.history.refresh();
        }
        self.history_shown = history;
        self.model.set_history(self.history.status());
        let pending = self.view.snippets_pending();
        self.shown = self.view.show(ui, self.lang, &self.model);
        // Another frame takes the directories left aside during the input.
        if pending && !self.view.snippets_pending() {
            self.window.request_redraw();
        }
    }

    /// Draws the `fields` of `section` alone, for the first steps window;
    /// [`Self::write_shown`] writes their changes once the frame has run.
    pub fn show_fields(&mut self, ui: &mut egui::Ui, section: SettingsSection, fields: &[Field]) {
        self.shown = self
            .view
            .show_fields(ui, self.lang, &self.model, section, fields);
    }

    /// Draws the providers of the assistant alone, for the first steps window;
    /// [`Self::write_shown`] does what they ask once the frame has run.
    pub fn show_providers(&mut self, ui: &mut egui::Ui, intro: impl FnOnce(&mut egui::Ui)) {
        // Outside the settings sections there is no switch: saving a provider turns the
        // assistant on.
        self.enables_assistant = true;
        self.shown = self.view.show_providers(ui, self.lang, &self.model, intro);
    }

    /// The configuration shown, with the changes written from the settings.
    pub fn config(&self) -> &Config {
        self.model.config()
    }

    /// Writes the changes made in the last pass of the egui frame; what it asks of the
    /// terminal is sent by [`Self::send`].
    pub fn write_shown(&mut self) {
        let mut edits = std::mem::take(&mut self.shown);
        self.outbound.help = HelpRequest {
            setting: edits.help.take(),
            changelog: std::mem::take(&mut edits.open_changelog),
            section: edits.guide.take(),
        };
        if !edits.is_empty() {
            self.write(&edits);
        }
    }
}

/// Opens the system file dialog over `parent` to choose a theme file, and sends its
/// answer to `replies`. Must run on the main thread (macOS); the answer is waited for in
/// a thread. No file filter: Ghostty themes have no extension.
fn ask_theme_file(parent: &Window, lang: Lang, replies: Replies) -> std::io::Result<()> {
    let title = i18n::text(lang, &Msg::Settings(SettingsMsg::ImportTheme));
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(parent)
        .set_title(title.as_str())
        .pick_file();
    std::thread::Builder::new()
        .name("theme-dialog".to_owned())
        .spawn(move || {
            let path = pollster::block_on(dialog).map(|file| file.path().to_owned());
            replies(Reply::ThemeFile(path));
        })
        .map(drop)
}

/// Deletes the unknown keys of `removals` from their files, then reads the
/// configuration of `dir` again. A key that cannot be removed stays listed.
fn remove_unknown_keys(dir: &Path, model: &mut SettingsModel, removals: &[(PathBuf, String)]) {
    if removals.is_empty() {
        return;
    }
    let mut failed = None;
    for (file, key) in removals {
        // `false`, a key already gone, leaves a report as stale as a removal does.
        match config::edit::unknown::remove_unknown_key(file, key) {
            Ok(_) => model.forget_unknown_key(file, key),
            Err(error) => {
                log::warn!("{}", error.text(Lang::EnUs));
                failed = Some(error);
            }
        }
    }
    let (config, errors) = config::reload_from(dir, model.config());
    model.written(config, errors);
    if let Some(error) = failed {
        model.write_failed(&error);
    }
}

/// The colors last sent to the terminal window as a preview.
#[derive(Debug, Default)]
struct LivePreview {
    shown: Option<Palette>,
}

impl LivePreview {
    /// Takes the `wanted` preview of this event; returns the colors to show when they
    /// changed. When the preview ends, the terminal gets the `active` theme's colors
    /// once: the written color, or the file's when the write failed.
    fn update(
        &mut self,
        wanted: Option<Palette>,
        active: impl FnOnce() -> Palette,
    ) -> Option<Palette> {
        match wanted {
            Some(palette) if self.shown.as_ref() == Some(&palette) => None,
            Some(palette) => {
                self.shown = Some(palette.clone());
                Some(palette)
            }
            None => self.shown.take().map(|_| active()),
        }
    }
}

/// Whether a key event is a press of `Escape` with no modifier held.
fn leaves_on_escape(key: &Key, state: ElementState, mods: ModifiersState) -> bool {
    state == ElementState::Pressed && mods.is_empty() && *key == Key::Named(NamedKey::Escape)
}

/// The change turning the history on.
fn history_activation() -> Change {
    let path = ["history", "enabled"].map(str::to_owned).to_vec();
    Change::Set(path, model::Value::Bool(true))
}

/// Removes from `changes` the one turning the history on, which waits until the history
/// can record; `true` when it was there.
fn take_history_activation(changes: &mut Vec<Change>) -> bool {
    let activation = history_activation();
    let before = changes.len();
    changes.retain(|change| *change != activation);
    changes.len() < before
}

/// Writes `history.enabled = true` to the `config.toml` of `dir`: the history can record.
pub fn enable_history(dir: &Path) -> Result<(), ConfigError> {
    write_changes(dir, &[history_activation()])
}

/// Applies `changes` to the files of `dir`: the shortcuts to `keybindings.toml`, the rest
/// to `config.toml`, one write per file touched.
fn write_changes(dir: &Path, changes: &[Change]) -> Result<(), ConfigError> {
    let (shortcuts, others): (Vec<&Change>, Vec<&Change>) =
        changes.iter().partition(|change| is_shortcut(change));
    if !others.is_empty() {
        write_file(
            &dir.join(config::CONFIG_FILE),
            config::edit::default_file_text,
            &others,
        )?;
    }
    if !shortcuts.is_empty() {
        write_file(
            &dir.join(config::KEYBINDINGS_FILE),
            config::edit::default_keybindings_text,
            &shortcuts,
        )?;
    }
    Ok(())
}

/// Writes the configuration `changes`, then each theme operation on the theme `edited`
/// followed by its configuration changes: a theme file that cannot be written leaves the
/// configuration alone. Stops at the first error. Returns the theme a copy or a rename
/// made, to show it in the editor, with the result.
/// The user themes folder of `config_dir`, created when missing so it can be opened.
fn themes_dir(config_dir: &Path) -> std::io::Result<PathBuf> {
    let dir = config_dir.join(theme::THEMES_DIR);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn write_edits(
    dir: &Path,
    edited: &str,
    changes: &[Change],
    theme_ops: &[(Vec<Change>, ThemeOp)],
) -> (Option<String>, Result<(), ConfigError>) {
    let mut next = None;
    let result = (|| {
        if !changes.is_empty() {
            write_changes(dir, changes)?;
        }
        let mut edited = edited.to_owned();
        for (changes, op) in theme_ops {
            write_theme_op(dir, &edited, op)?;
            if let ThemeOp::Duplicate(name) | ThemeOp::Rename(name) = op {
                edited.clone_from(name);
                next = Some(name.clone());
            }
            if !changes.is_empty() {
                write_changes(dir, changes)?;
            }
        }
        Ok(())
    })();
    (next, result)
}

/// Applies `op` to the user theme `name` of `dir`.
fn write_theme_op(dir: &Path, name: &str, op: &ThemeOp) -> Result<(), ConfigError> {
    match op {
        ThemeOp::SetColor(key, color) => theme::edit::set_color(dir, name, *key, *color),
        ThemeOp::Duplicate(to) => theme::edit::duplicate(dir, name, to),
        ThemeOp::Rename(to) => theme::edit::rename(dir, name, to),
        ThemeOp::Delete => theme::edit::delete(dir, name),
    }
}

/// Whether `change` edits a shortcut, which lives in `keybindings.toml`.
fn is_shortcut(change: &Change) -> bool {
    match change {
        Change::Set(path, _) | Change::Remove(path) | Change::AddTable(path) => path
            .first()
            .is_some_and(|key| key == "keybindings" || key == "modes"),
        Change::RenameMode { .. } => true,
    }
}

/// Applies `changes` to `file` in one write; a missing file starts from `default_text`.
fn write_file(
    file: &Path,
    default_text: fn() -> String,
    changes: &[&Change],
) -> Result<(), ConfigError> {
    config::edit::write(file, default_text, |edit: &mut ConfigEdit| {
        for change in changes {
            match change {
                Change::Set(path, value) => {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    edit.set(&path, value.clone())?;
                }
                Change::Remove(path) => {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    edit.remove(&path);
                }
                Change::AddTable(path) => {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    edit.add_table(&path)?;
                }
                Change::RenameMode { from, to } => edit.rename_mode(from, to),
            }
        }
        Ok(())
    })
}

/// Whether the windows of the process are Wayland ones, which cannot bring themselves to
/// the front nor be placed on the screen. The quick terminal process uses XWayland
/// instead, when there is one.
pub(crate) fn is_wayland(event_loop: &ActiveEventLoop) -> bool {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        event_loop.is_wayland()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = event_loop;
        false
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
