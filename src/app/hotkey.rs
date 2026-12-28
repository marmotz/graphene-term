//! The global hotkey of the quick terminal process, the hidden start of that process
//! by an ordinary window when a hotkey is configured, and its session autostart entry.

use std::path::PathBuf;
use std::sync::Arc;

use crate::config::{self, ConfigError, QuickTerminalConfig};
use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::platform::hotkey::{Hotkey, HotkeyError};
use crate::quick_terminal::{QuickCommand, autostart, control};
use crate::renderer::banner::Banner;
use crate::settings::LoadErrors;
use crate::terminal::UserEvent;

use super::application::App;
use super::quick::WindowMode;

/// Whether an ordinary window starts the quick terminal hidden for `quick`: the quick
/// terminal is enabled, has a hotkey, and is `supported` by the session.
pub(super) fn wants_hidden_quick(quick: &QuickTerminalConfig, supported: bool) -> bool {
    supported && quick.enabled && !quick.hotkey.is_empty()
}

/// Whether a reload from `old` to `new` asks for the hidden start again: enabling the
/// quick terminal with a hotkey set, or setting the hotkey of an enabled one.
pub(super) fn hidden_start_turned_on(old: &QuickTerminalConfig, new: &QuickTerminalConfig) -> bool {
    !wants_hidden_quick(old, true) && wants_hidden_quick(new, true)
}

/// The effective autostart setting of `quick`: the entry exists only for an enabled
/// quick terminal.
pub(super) fn effective_autostart(quick: &QuickTerminalConfig) -> bool {
    quick.enabled && quick.autostart
}

/// Whether the session autostart entry is synchronised with the setting `current`, the
/// quick terminal being `supported` by the session: at start (`previous` is `None`) to
/// catch up with outside changes, then on a reload only when the setting changed.
pub(super) fn wants_autostart_sync(previous: Option<bool>, current: bool, supported: bool) -> bool {
    supported && previous != Some(current)
}

/// The configuration error the banner shows for `error`.
pub(super) fn hotkey_config_error(error: &HotkeyError) -> ConfigError {
    ConfigError {
        file: config::config_file().unwrap_or_else(|| PathBuf::from("config.toml")),
        line: None,
        key: Some("quick_terminal.hotkey".to_owned()),
        kind: config::ConfigErrorKind::InvalidValue,
        detail: Box::new(error.detail()),
    }
}

/// The configuration banner: the errors of the files, then the hotkey's.
pub(super) fn config_banner(
    load: &LoadErrors,
    hotkey: Option<&ConfigError>,
    lang: Lang,
) -> Option<Banner> {
    let all: Vec<ConfigError> = load
        .config
        .iter()
        .chain(&load.theme)
        .chain(&load.profiles)
        .chain(hotkey)
        .cloned()
        .collect();
    Banner::config_errors(&all, lang)
}

impl App {
    /// Registers the configured hotkey in the quick terminal process, and returns
    /// whether its error changed. A failure is logged and kept for the configuration
    /// banner; the process goes on without a hotkey.
    pub(super) fn register_hotkey(&mut self) -> bool {
        if self.quick_state().is_none() {
            return false;
        }
        let proxy = self.proxy.clone();
        let lang = self.config.language.resolve(Lang::detect);
        let hotkey = self.hotkey.get_or_insert_with(|| {
            let failures = proxy.clone();
            let on_press = Arc::new(move || {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "the event loop may already be closed during shutdown"
                )]
                let _ = proxy.send_event(UserEvent::Quick(QuickCommand::Toggle));
            });
            let on_failure = Arc::new(move |generation, error| {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "the event loop may already be closed during shutdown"
                )]
                let _ = failures.send_event(UserEvent::HotkeyFailed(generation, error));
            });
            let description = Msg::Terminal(TerminalMsg::GlobalShortcutDescription);
            Hotkey::new(
                on_press,
                on_failure,
                i18n::text(lang, &description).to_string(),
            )
        });
        let error = match hotkey.set(&self.config.quick_terminal.hotkey) {
            Ok(()) => None,
            Err(error) => {
                log::warn!("{error}");
                Some(hotkey_config_error(&error))
            }
        };
        let changed = error != self.hotkey_error;
        self.hotkey_error = error;
        changed
    }

    /// Reports the failure of the hotkey that came after its registration, the answer
    /// of the desktop under Wayland.
    pub(super) fn hotkey_failed(&mut self, generation: u64, error: HotkeyError) {
        let applies = self
            .hotkey
            .as_mut()
            .is_some_and(|hotkey| hotkey.failed(generation, error));
        if applies && self.register_hotkey() {
            self.refresh_config_banner();
        }
    }

    /// Shows the configuration banner of the current errors, the hotkey's included: the
    /// hidden quick terminal shows it at its next appearance.
    pub(super) fn refresh_config_banner(&mut self) {
        let banner = config_banner(
            &self.load_errors,
            self.hotkey_error.as_ref(),
            self.config.language.resolve(Lang::detect),
        );
        self.config_banner = banner.clone();
        if let Some(session) = self.session.as_mut() {
            session.banners.config = banner;
            session.relayout();
        }
    }

    /// From an ordinary window, starts the quick terminal hidden when it is enabled, a
    /// hotkey is configured and none listens, so that the hotkey works before any
    /// `--quick-toggle`. The single instance lock makes simultaneous starts harmless. A
    /// dev build leaves the hotkey to the quick terminal of an installed release.
    pub(super) fn start_hidden_quick(&self) {
        if self.mode != WindowMode::Normal
            || !wants_hidden_quick(&self.config.quick_terminal, self.quick_supported)
        {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("quick-terminal-start".into())
            .spawn(|| {
                let started = config::runtime_dir().and_then(|dir| {
                    control::start_hidden(&dir, config::release_runtime_dir().as_deref())
                });
                if let Err(error) = started {
                    log::warn!("cannot start the quick terminal: {error}");
                }
            });
        if let Err(error) = spawned {
            log::warn!("cannot start the quick terminal: {error}");
        }
    }

    /// Makes the session autostart entry follow the effective setting
    /// ([`effective_autostart`]), `previous` being its effective value before a reload
    /// (`None` at start). Nothing is created or removed where the quick
    /// terminal is unsupported; a failure is logged.
    pub(super) fn sync_autostart(&self, previous: Option<bool>) {
        let enabled = effective_autostart(&self.config.quick_terminal);
        if !wants_autostart_sync(previous, enabled, self.quick_supported) {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("quick-terminal-autostart".into())
            .spawn(move || {
                if let Err(error) = autostart::sync(enabled) {
                    log::warn!("cannot update the session autostart entry: {error}");
                }
            });
        if let Err(error) = spawned {
            log::warn!("cannot update the session autostart entry: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
