//! The settings tab: the first tab of the terminal window, drawn in the window's egui
//! layer (`renderer::egui_layer`) over the content area. Each change is written to
//! `config.toml` at once; the hot reload applies it to the terminal and refreshes the
//! tab.

mod assistant;
mod model;
mod search;
mod snippets;
mod trigger_editor;
mod view;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cosmic_text::fontdb;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::Window;

use crate::config::edit::ConfigEdit;
use crate::config::edit::ai::AiOp;
use crate::config::edit::layouts::LayoutOp;
use crate::config::edit::profiles::ProfileOp;
use crate::config::edit::triggers::TriggerOp;
use crate::config::{self, Config, ConfigError};
use crate::i18n::{Lang, SettingsField, SettingsSection};
use crate::input::Action;
use crate::platform::keychain::SystemKeychain;
use crate::platform::opener;
use crate::renderer::egui_layer::EguiLayer;
use crate::theme;
use crate::theme::appearance::Appearance;
use crate::theme::palette::Palette;

use crate::platform::keychain::header_account;
use assistant::AssistantOp;
pub use assistant::{Replies, Reply};
use model::{Change, SettingsModel, ThemeOp};
pub use model::{LoadErrors, reference};
use snippets::SnippetOp;
pub use trigger_editor::PreviewSource;
pub use view::ViewMemory;
use view::{Edits, View};

/// What the window does after an event of the settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Keep,
    /// The user left the tab with `Escape`: the previous terminal tab is shown again.
    Leave,
}

pub struct SettingsTab {
    /// The terminal window the tab is drawn in.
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
    /// Whether the snippets section was shown at the last frame.
    snippets_shown: bool,
    /// The layout name the window has to be saved under.
    save_layout: Option<String>,
}

impl SettingsTab {
    /// Opens the tab in the terminal `window`, labelled in `lang`, showing `config` and
    /// the `errors` of its last load under the system `appearance`, with the monospaced
    /// families of `fonts`; changes are written to the files of `dir`. The view comes
    /// back where `memory` was taken from.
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
        memory: ViewMemory,
        preview: Option<PreviewSource>,
        replies: Replies,
    ) -> Self {
        let mut model = SettingsModel::new(config, errors, Some(dir.clone()), appearance);
        model.set_font_families(model::monospace_families(fonts));
        model.set_wayland(is_wayland(event_loop));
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
            view: View::restore(memory).with_preview(preview),
            model,
            dir,
            lang,
            modifiers: ModifiersState::empty(),
            preview: LivePreview::default(),
            replies,
            shown: Edits::default(),
            snippets_shown: false,
            save_layout: None,
        };
        settings.apply(lang, config, errors, appearance);
        settings
    }

    /// Relabels the tab in `lang` and shows `config` and its `errors` under the system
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
        self.window.request_redraw();
    }

    /// The colors the terminal shows after the last event of the tab, when they changed:
    /// the active theme with the color being picked, then the active theme as loaded
    /// once the picker closes. The egui layer takes them too, so both follow the picker.
    /// Read after each event, leaving the tab included.
    pub fn take_preview(&mut self) -> Option<Palette> {
        let wanted = self.model.live_preview(self.view.picked());
        let palette = self
            .preview
            .update(wanted, || self.model.active_palette())?;
        self.window.request_redraw();
        Some(palette)
    }

    /// Whether a shortcut is being captured: every key press goes to it.
    pub fn capturing(&self) -> bool {
        self.view.capturing()
    }

    /// Handles an event of the window while the tab is shown, handing it to the egui
    /// `layer` unless the tab takes it (a captured shortcut, `Escape`). The pointer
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
                    &key.logical_key,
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
            // The search shortcut goes to the search field, whatever has the focus.
            WindowEvent::KeyboardInput { event: key, .. }
                if key.state == ElementState::Pressed
                    && self
                        .model
                        .action(&key.logical_key, key.physical_key, self.modifiers)
                        == Some(Action::OpenSearch) =>
            {
                self.view.focus_search();
                self.window.request_redraw();
                return Outcome::Keep;
            }
            // Escape alone leaves the tab, unless egui uses it (an open popup, a focused
            // field) or it dismisses a shortcut conflict or the search. The search field
            // has the focus when the tab opens: while empty, it lets Escape through.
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

    /// Writes the color of a picker still open, before the tab is left.
    pub fn leave(&mut self) {
        let mut edits = Edits::default();
        edits.profile_ops.extend(self.view.finish_profile_color());
        if let Some(op) = self.view.finish_picking() {
            edits.push_theme_op(&self.model, op);
        }
        if !edits.is_empty() {
            self.write(&edits);
        }
        // egui may have asked for the input method of a text field.
        self.window.set_ime_allowed(false);
    }

    /// Writes the `edits` of a frame to the files, and shows the result before the
    /// reload reports it.
    fn write(&mut self, edits: &Edits) {
        if !edits.changes.is_empty() || !edits.theme_ops.is_empty() {
            let edited = self.model.edited_theme().to_owned();
            let (next, result) = write_edits(&self.dir, &edited, &edits.changes, &edits.theme_ops);
            let (config, errors) = config::reload_from(&self.dir, self.model.config());
            self.model.written(config, errors);
            let unlocked = &self.model.config().theme.unlocked;
            let choices = theme::available(Some(&self.dir), unlocked);
            self.model.set_theme_choices(choices);
            if let Some(name) = next {
                self.model.edit_theme(&name);
            }
            if let Err(error) = result {
                log::warn!("{}", error.text(Lang::EnUs));
                self.model.write_failed(&error);
            }
        }
        self.write_snippet_ops(&edits.snippet_ops);
        self.write_profile_ops(&edits.profile_ops);
        self.write_layout_ops(&edits.layout_ops);
        self.write_trigger_ops(&edits.trigger_ops);
        self.run_assistant_ops(&edits.assistant_ops);
        if let Some(name) = &edits.save_layout {
            self.save_layout = Some(name.clone());
        }
        if let Some(name) = &edits.edit_theme {
            self.model.edit_theme(name);
        }
        if edits.open_themes_dir {
            match themes_dir(&self.dir) {
                Ok(dir) => opener::open(&dir),
                Err(error) => log::warn!("cannot create {}: {error}", theme::THEMES_DIR),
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

    /// Shows what a thread of the assistant section replied.
    pub fn assistant_reply(&mut self, reply: Reply) {
        self.view.assistant_reply(reply);
        self.window.request_redraw();
    }

    /// The name the window is to be saved under, as asked by the layouts section.
    pub fn take_layout_capture(&mut self) -> Option<String> {
        self.save_layout.take()
    }

    /// Reads the layouts again: after the window was saved as one.
    pub fn layouts_saved(&mut self) {
        self.model.read_layouts();
        self.window.request_redraw();
    }

    /// Whether the section shown needs the directories of the panes, which the window
    /// gives with [`Self::set_snippet_dirs`]. The snippet tree is read again when the
    /// section opens, to show the files changed by hand since.
    pub fn wants_snippet_dirs(&mut self) -> bool {
        let wanted = self.view.section == SettingsSection::Snippets;
        if wanted && !self.snippets_shown {
            self.model.read_snippet_roots();
        }
        self.snippets_shown = wanted;
        wanted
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

    /// Where the user is, given back to [`Self::open`] the next time.
    pub fn memory(&self) -> ViewMemory {
        self.view.memory()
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

    /// Draws the tab in `ui`, the content area of a pass of the window's egui frame;
    /// [`Self::write_shown`] writes its changes once the frame has run.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.shown = self.view.show(ui, self.lang, &self.model);
    }

    /// Writes the changes made in the last pass of the egui frame. Gives back what the
    /// tab asks of the help panel.
    pub fn write_shown(&mut self) -> HelpRequest {
        let mut edits = std::mem::take(&mut self.shown);
        let request = HelpRequest {
            setting: edits.help.take(),
            changelog: std::mem::take(&mut edits.open_changelog),
            section: edits.guide.take(),
        };
        if !edits.is_empty() {
            self.write(&edits);
        }
        request
    }
}

/// What a frame of the settings tab asks of the help panel.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HelpRequest {
    /// The setting whose help to show.
    pub setting: Option<SettingsField>,
    /// Whether to show the version log, the whole history.
    pub changelog: bool,
    /// The section of the guide to show: its page and its anchor.
    pub section: Option<(&'static str, &'static str)>,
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

/// Whether the process runs under Wayland, where the quick terminal is unavailable and a
/// window cannot bring itself to the front.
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
mod tests {
    use super::*;
    use crate::config;
    use model::Value;

    #[test]
    fn the_themes_folder_is_created_before_it_is_opened() {
        let config_dir = std::env::temp_dir().join(format!(
            "graphene-settings-themes-dir-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&config_dir);
        std::fs::create_dir_all(&config_dir).unwrap();

        let dir = themes_dir(&config_dir).unwrap();
        assert_eq!(dir, config_dir.join(theme::THEMES_DIR));
        assert!(dir.is_dir());
        // An existing folder is kept.
        assert_eq!(themes_dir(&config_dir).unwrap(), dir);
        let _ = std::fs::remove_dir_all(&config_dir);
    }

    #[test]
    fn changes_are_written_in_one_write_keeping_the_file() {
        let dir =
            std::env::temp_dir().join(format!("graphene-settings-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(config::CONFIG_FILE);
        std::fs::write(
            &file,
            "# mine\n[theme]\nname = \"gruvbox-dark\"\nlight = \"x\"\n",
        )
        .unwrap();
        let path = |segments: &[&str]| segments.iter().map(|s| (*s).to_owned()).collect();
        write_changes(
            &dir,
            &[
                Change::Set(path(&["font", "size"]), Value::Float(16.0)),
                Change::Remove(path(&["theme", "light"])),
            ],
        )
        .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# mine\n"), "{text}");
        assert!(!text.contains("light"), "{text}");
        let (config, errors) = Config::parse(&text, &Config::default(), &file);
        assert_eq!(errors, vec![]);
        assert_eq!(config.font.size, 16.0);
        assert_eq!(config.theme.name, "gruvbox-dark");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn font_ligatures_and_features_are_written_to_the_file() {
        let dir = std::env::temp_dir().join(format!(
            "graphene-settings-font-features-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(config::CONFIG_FILE);
        let path = |segments: &[&str]| segments.iter().map(|s| (*s).to_owned()).collect();
        write_changes(
            &dir,
            &[
                Change::Set(path(&["font", "ligatures"]), Value::Bool(false)),
                Change::Set(
                    path(&["font", "features"]),
                    Value::Text("ss01 -calt".into()),
                ),
            ],
        )
        .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let (config, errors) = Config::parse(&text, &Config::default(), &file);
        assert_eq!(errors, vec![]);
        assert!(!config.font.ligatures);
        assert_eq!(config.font.features.to_string(), "ss01 -calt");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unlocking_the_hidden_theme_writes_a_config_that_loads_it() {
        let dir =
            std::env::temp_dir().join(format!("graphene-settings-unlock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(config::CONFIG_FILE);
        std::fs::write(&file, "[theme]\nname = \"gruvbox-dark\"\n").unwrap();
        let (config, _) = Config::parse(
            &std::fs::read_to_string(&file).unwrap(),
            &Config::default(),
            &file,
        );
        let model = SettingsModel::new(
            &config,
            &model::LoadErrors::default(),
            None,
            crate::theme::appearance::Appearance::Dark,
        );
        write_changes(&dir, &model.unlock_hidden_theme()).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let (config, errors) = Config::parse(&text, &Config::default(), &file);
        assert_eq!(errors, vec![]);
        assert_eq!(config.theme.name, crate::easter_eggs::HIDDEN_THEME);
        assert_eq!(
            config.theme.unlocked,
            vec![crate::easter_eggs::HIDDEN_THEME]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn escape_alone_pressed_leaves_the_tab() {
        let escape = Key::Named(NamedKey::Escape);
        let none = ModifiersState::empty();
        assert!(leaves_on_escape(&escape, ElementState::Pressed, none));
        assert!(!leaves_on_escape(&escape, ElementState::Released, none));
        assert!(!leaves_on_escape(
            &escape,
            ElementState::Pressed,
            ModifiersState::SHIFT
        ));
        assert!(!leaves_on_escape(
            &Key::Named(NamedKey::Enter),
            ElementState::Pressed,
            none
        ));
    }

    #[test]
    fn a_change_that_fails_is_an_error() {
        let dir =
            std::env::temp_dir().join(format!("graphene-settings-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(config::CONFIG_FILE);
        std::fs::write(&file, "font = 3\n").unwrap();
        let error = write_changes(
            &dir,
            &[Change::Set(
                vec!["font".into(), "size".into()],
                Value::Float(16.0),
            )],
        )
        .unwrap_err();
        assert_eq!(error.key.as_deref(), Some("font"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "font = 3\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn temporary_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn path(segments: &[&str]) -> Vec<String> {
        segments.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn shortcuts_go_to_keybindings_toml_and_the_rest_to_config_toml() {
        let dir = temporary_dir("split");
        std::fs::write(
            dir.join(config::CONFIG_FILE),
            "# mine\n[font]\nsize = 12.0\n",
        )
        .unwrap();
        std::fs::write(
            dir.join(config::KEYBINDINGS_FILE),
            "# keys\n[keybindings]\n\"Ctrl+Alt+Y\" = \"new_tab\"\n",
        )
        .unwrap();
        write_changes(
            &dir,
            &[
                Change::Set(path(&["font", "size"]), Value::Float(16.0)),
                Change::Set(
                    path(&["keybindings", "Ctrl+Alt+T"]),
                    Value::Text("new_tab".into()),
                ),
                Change::Remove(path(&["keybindings", "Ctrl+Alt+Y"])),
            ],
        )
        .unwrap();

        let config_text = std::fs::read_to_string(dir.join(config::CONFIG_FILE)).unwrap();
        assert!(config_text.starts_with("# mine\n"), "{config_text}");
        assert!(!config_text.contains("keybindings"), "{config_text}");
        assert!(config_text.contains("size = 16.0"), "{config_text}");
        let keys_text = std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap();
        assert!(keys_text.starts_with("# keys\n"), "{keys_text}");
        assert!(
            keys_text.contains("\"Ctrl+Alt+T\" = \"new_tab\""),
            "{keys_text}"
        );
        assert!(!keys_text.contains("Ctrl+Alt+Y"), "{keys_text}");
        assert!(!keys_text.contains("size"), "{keys_text}");

        let (config, errors) = config::reload_from(&dir, &Config::default());
        assert_eq!(errors, vec![]);
        assert_eq!(config.font.size, 16.0);
        assert_eq!(
            config.keybindings.get("Ctrl+Alt+T").map(String::as_str),
            Some("new_tab")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_shortcut_change_leaves_config_toml_alone() {
        let dir = temporary_dir("only-shortcuts");
        std::fs::write(dir.join(config::CONFIG_FILE), "font = 3\n").unwrap();
        write_changes(
            &dir,
            &[Change::Set(
                path(&["keybindings", "Ctrl+Alt+T"]),
                Value::Text("new_tab".into()),
            )],
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(config::CONFIG_FILE)).unwrap(),
            "font = 3\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_shortcuts_file_starts_from_its_template() {
        let dir = temporary_dir("missing-keybindings");
        write_changes(
            &dir,
            &[Change::Set(
                path(&["keybindings", "Ctrl+Alt+Y"]),
                Value::Text("new_tab".into()),
            )],
        )
        .unwrap();
        let text = std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap();
        let template = config::edit::default_keybindings_text();
        let header = template.split("\n[keybindings]\n").next().unwrap();
        assert!(text.starts_with(header), "{text}");
        assert!(text.contains("\n# \"Ctrl+Shift+C\" = \"copy\"\n"), "{text}");
        assert!(text.contains("\"Ctrl+Alt+Y\" = \"new_tab\""), "{text}");
        assert!(!dir.join(config::CONFIG_FILE).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn modes_are_added_renamed_and_removed_keeping_the_comments() {
        let dir = temporary_dir("modes");
        let file = dir.join(config::KEYBINDINGS_FILE);
        let read = || std::fs::read_to_string(&file).unwrap();
        let template = config::edit::default_keybindings_text();
        std::fs::write(&file, &template).unwrap();
        let comments = |text: &str| {
            text.lines()
                .filter(|line| line.starts_with('#'))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };

        write_changes(&dir, &[Change::AddTable(path(&["modes", "git"]))]).unwrap();
        let text = read();
        assert!(text.contains("\n[modes.git]\n"), "{text}");
        assert!(!text.contains("\n[modes]\n"), "{text}");
        assert_eq!(comments(&text), comments(&template));

        let set = |key: &[&str], value: &str| Change::Set(path(key), Value::Text(value.into()));
        write_changes(
            &dir,
            &[
                set(&["keybindings", "F7"], "switch_mode:git"),
                set(&["keybindings", "F8"], "switch_mode:gitx"),
                Change::AddTable(path(&["modes", "gitx"])),
                set(&["modes", "gitx", "G"], "switch_mode:git, exit"),
                set(&["modes", "git", "C"], "copy"),
                Change::RenameMode {
                    from: "git".into(),
                    to: "vcs".into(),
                },
            ],
        )
        .unwrap();
        let (config, errors) = config::reload_from(&dir, &Config::default());
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(config.modes["vcs"]["C"], "copy");
        assert!(!config.modes.contains_key("git"));
        assert_eq!(config.modes["gitx"]["G"], "switch_mode:vcs, exit");
        assert_eq!(config.keybindings["F7"], "switch_mode:vcs");
        assert_eq!(config.keybindings["F8"], "switch_mode:gitx");

        // The last key removed keeps the mode; removing the mode keeps the comments.
        write_changes(&dir, &[Change::Remove(path(&["modes", "vcs", "C"]))]).unwrap();
        assert!(read().contains("[modes.vcs]"), "{}", read());
        write_changes(
            &dir,
            &[
                Change::Remove(path(&["modes", "vcs"])),
                Change::Remove(path(&["modes", "gitx"])),
            ],
        )
        .unwrap();
        let text = read();
        assert!(!text.contains("\n[modes"), "{text}");
        assert_eq!(comments(&text), comments(&template));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_keybindings_table_stays_after_the_last_shortcut_is_removed() {
        let dir = temporary_dir("last-shortcut");
        write_changes(
            &dir,
            &[Change::Set(
                path(&["keybindings", "Ctrl+Alt+Y"]),
                Value::Text("new_tab".into()),
            )],
        )
        .unwrap();
        write_changes(
            &dir,
            &[Change::Remove(path(&["keybindings", "Ctrl+Alt+Y"]))],
        )
        .unwrap();
        let text = std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap();
        assert!(text.contains("\n[keybindings]\n"), "{text}");
        assert!(!text.contains("Ctrl+Alt+Y\" ="), "{text}");
        let (_, errors) = config::reload_from(&dir, &Config::default());
        assert!(
            errors
                .iter()
                .all(|e| e.kind != crate::config::ConfigErrorKind::Syntax),
            "{errors:?}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn theme_name(name: &str) -> Change {
        Change::Set(path(&["theme", "name"]), Value::Text(name.into()))
    }

    #[test]
    fn a_copy_is_written_before_the_configuration_points_to_it() {
        let dir = temporary_dir("theme-duplicate");
        std::fs::write(dir.join(config::CONFIG_FILE), "# mine\n").unwrap();
        let (next, result) = write_edits(
            &dir,
            theme::DEFAULT_THEME,
            &[],
            &[(vec![theme_name("copy")], ThemeOp::Duplicate("copy".into()))],
        );
        result.unwrap();
        assert_eq!(next.as_deref(), Some("copy"));
        assert!(dir.join("themes/copy.toml").is_file());
        let (config, errors) = config::reload_from(&dir, &Config::default());
        assert_eq!(errors, vec![]);
        assert_eq!(config.theme.name, "copy");
        assert_eq!(
            theme::load("copy", Some(&dir)).0,
            theme::load(theme::DEFAULT_THEME, None).0
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn theme_operations_follow_a_rename() {
        let dir = temporary_dir("theme-rename");
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::write(dir.join("themes/mine.toml"), "# kept\n[colors]\n").unwrap();
        let green = alacritty_terminal::vte::ansi::Rgb { r: 0, g: 255, b: 0 };
        let (next, result) = write_edits(
            &dir,
            "mine",
            &[],
            &[
                (vec![theme_name("ours")], ThemeOp::Rename("ours".into())),
                (
                    vec![],
                    ThemeOp::SetColor(theme::ColorKey::Cursor, Some(green)),
                ),
            ],
        );
        result.unwrap();
        assert_eq!(next.as_deref(), Some("ours"));
        assert!(!dir.join("themes/mine.toml").exists());
        let text = std::fs::read_to_string(dir.join("themes/ours.toml")).unwrap();
        assert!(text.starts_with("# kept\n"), "{text}");
        assert!(text.contains("cursor = \"#00ff00\""), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_theme_file_that_cannot_be_written_leaves_the_configuration_alone() {
        let dir = temporary_dir("theme-fail");
        std::fs::write(dir.join(config::CONFIG_FILE), "# mine\n").unwrap();
        // A built-in theme has no file to delete.
        let (next, result) = write_edits(
            &dir,
            theme::DEFAULT_THEME,
            &[],
            &[(vec![theme_name("gruvbox-dark")], ThemeOp::Delete)],
        );
        assert!(result.is_err());
        assert_eq!(next, None);
        assert_eq!(
            std::fs::read_to_string(dir.join(config::CONFIG_FILE)).unwrap(),
            "# mine\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_invalid_shortcuts_file_is_left_untouched() {
        let dir = temporary_dir("invalid-keybindings");
        std::fs::write(dir.join(config::KEYBINDINGS_FILE), "[keybindings\n").unwrap();
        let error = write_changes(
            &dir,
            &[Change::Set(
                path(&["keybindings", "Ctrl+Alt+T"]),
                Value::Text("new_tab".into()),
            )],
        )
        .unwrap_err();
        assert_eq!(error.kind, crate::config::ConfigErrorKind::Syntax);
        assert_eq!(
            std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap(),
            "[keybindings\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn palette_with_cursor(cursor: alacritty_terminal::vte::ansi::Rgb) -> Palette {
        let mut palette = theme::default_palette().clone();
        palette.cursor = cursor;
        palette
    }

    #[test]
    fn the_preview_is_sent_while_it_changes_then_ends_on_the_active_theme() {
        use alacritty_terminal::vte::ansi::Rgb;
        let green = palette_with_cursor(Rgb { r: 0, g: 255, b: 0 });
        let blue = palette_with_cursor(Rgb { r: 0, g: 0, b: 255 });
        let active = || palette_with_cursor(Rgb { r: 1, g: 2, b: 3 });
        let mut preview = LivePreview::default();
        assert_eq!(preview.update(None, active), None);
        assert_eq!(
            preview.update(Some(green.clone()), active),
            Some(green.clone())
        );
        // An event that does not change the color sends nothing.
        assert_eq!(preview.update(Some(green.clone()), active), None);
        assert_eq!(preview.update(Some(blue.clone()), active), Some(blue));
        // The picker closed: the active theme as loaded, once.
        assert_eq!(preview.update(None, active), Some(active()));
        assert_eq!(preview.update(None, active), None);
    }

    #[test]
    fn a_trigger_change_is_written_and_read_back() {
        let dir = temporary_dir("triggers");
        std::fs::write(dir.join(config::TRIGGERS_FILE), "# mine\n").unwrap();
        TriggerOp::EnablePreset(crate::timeline::triggers::TriggerPreset::Password)
            .write(&dir)
            .unwrap();
        let (config, errors) = config::reload_from(&dir, &Config::default());
        assert_eq!(errors, vec![]);
        assert_eq!(config.triggers.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
