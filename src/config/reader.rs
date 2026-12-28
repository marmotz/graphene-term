//! Reading of the configuration tables into a [], reporting invalid and unknown keys.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use alacritty_terminal::term::search::RegexSearch;
use serde::de::DeserializeOwned;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use super::error::{ConfigError, ConfigErrorKind, key_path};
use super::rules::Rule;
use super::values::{
    EffectSource, FontFeatureList, HintPattern, OpenMode, OpenRule, QuickTerminalScreen, RateLimit,
    UpdateInterval,
};
use super::{
    Config, MAX_FONT_SIZE, MAX_KEY_HINTS_DELAY_MS, MAX_QUICK_TERMINAL_ANIMATION_MS,
    MAX_QUICK_TERMINAL_SIZE, MAX_SCROLLBACK_LINES, MAX_SEQUENCE_TIMEOUT_MS, MIN_FONT_SIZE,
    MIN_QUICK_TERMINAL_SIZE, SshMode,
};
use crate::i18n::{ConfigMsg, HintPatternError, OpenRuleError, ValueError};
use crate::input::keybindings;
use crate::input::keybindings::ModeTables;

/// The root table of a TOML text, else where the syntax error is and what it says: the
/// caller reports it and picks what to keep instead.
pub(crate) fn parse_root(text: &str) -> Result<DeTable<'_>, (Option<Range<usize>>, ConfigMsg)> {
    DeTable::parse(text)
        .map(Spanned::into_inner)
        .map_err(|error| {
            let detail = ConfigMsg::Syntax(error.message().trim_end().to_owned());
            (error.span(), detail)
        })
}

pub(super) struct Reader<'a> {
    pub(super) text: &'a str,
    pub(super) file: &'a Path,
    pub(super) errors: Vec<ConfigError>,
    pub(super) unknown_keys: Vec<UnknownConfigKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownConfigKey {
    pub section: Option<String>,
    pub key: String,
    pub path: String,
    pub whole_section: bool,
}

impl Reader<'_> {
    /// Reports `key` of `section`, a known section name whose dots separate nested tables
    /// (`a.b`).
    pub(super) fn unknown_key(
        &mut self,
        section: Option<&str>,
        key: &str,
        whole_section: bool,
        span: Option<Range<usize>>,
    ) {
        let segments: Vec<&str> = section
            .into_iter()
            .flat_map(|section| section.split('.'))
            .chain([key])
            .collect();
        let error_key = key_path(&segments);
        self.report_unknown_key(section, key, whole_section, span, error_key);
    }

    /// Like [`Self::unknown_key`], for a key of the entry `index` of the array `section`:
    /// the key of the error tells which entry holds it (`profiles.rules[1].name`).
    pub(super) fn unknown_entry_key(
        &mut self,
        section: &str,
        index: usize,
        key: &str,
        whole_section: bool,
        span: Option<Range<usize>>,
    ) {
        let error_key = format!("{section}[{index}].{}", key_path(&[key]));
        self.report_unknown_key(Some(section), key, whole_section, span, error_key);
    }

    fn report_unknown_key(
        &mut self,
        section: Option<&str>,
        key: &str,
        whole_section: bool,
        span: Option<Range<usize>>,
        error_key: String,
    ) {
        let path = section.map_or_else(|| key.to_owned(), |section| format!("{section}.{key}"));
        self.unknown_keys.push(UnknownConfigKey {
            section: section.map(str::to_owned),
            key: key.to_owned(),
            path: path.clone(),
            whole_section,
        });
        self.error(
            span,
            Some(error_key),
            ConfigErrorKind::UnknownKey,
            ConfigMsg::UnknownKey(path),
        );
    }

    pub(super) fn error(
        &mut self,
        span: Option<Range<usize>>,
        key: Option<String>,
        kind: ConfigErrorKind,
        detail: ConfigMsg,
    ) {
        let line = span.map(|span| {
            let end = span.start.min(self.text.len());
            self.text.as_bytes()[..end]
                .iter()
                .filter(|&&b| b == b'\n')
                .count()
                + 1
        });
        self.errors.push(ConfigError {
            file: self.file.to_path_buf(),
            line,
            key,
            kind,
            detail: Box::new(detail),
        });
    }

    /// Deserializes `value` as `T`, validates it, then stores it in `target`; on error
    /// `target` gets `previous`.
    pub(super) fn set<T: DeserializeOwned, U: Clone>(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        key: &[&str],
        path: &str,
        target: &mut U,
        previous: &U,
        check: impl FnOnce(T) -> Checked<U>,
    ) {
        let checked = match T::deserialize(ValueDeserializer::from(value.clone())) {
            Ok(raw) => check(raw),
            Err(error) => {
                Checked::Invalid(ValueError::Detail(error.message().trim_end().to_owned()))
            }
        };
        match checked {
            Checked::Valid(v) => *target = v,
            Checked::Clamped(v, clamp) => {
                self.error(
                    Some(value.span()),
                    Some(key_path(key)),
                    ConfigErrorKind::InvalidValue,
                    clamp.at(path),
                );
                *target = v;
            }
            Checked::Invalid(reason) => {
                self.error(
                    Some(value.span()),
                    Some(key_path(key)),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::InvalidValue {
                        path: path.to_owned(),
                        reason,
                    },
                );
                *target = previous.clone();
            }
        }
    }

    // One line per key, as a table: rustfmt would spread each over several.
    #[rustfmt::skip]
    #[expect(clippy::too_many_lines, reason = "one arm per configuration key")]
    pub(super) fn read_section_key(
        &mut self,
        section: &str,
        key: &Spanned<std::borrow::Cow<'_, str>>,
        value: &Spanned<DeValue<'_>>,
        config: &mut Config,
        previous: &Config,
    ) {
        let name = key.get_ref().as_ref();
        let path = format!("{section}.{name}");
        let path = path.as_str();
        let segments = [section, name];
        let key_segments = segments.as_slice();
        match (section, name) {
            ("font", "family") => self.set(value, key_segments, path, &mut config.font.family, &previous.font.family, |family: String| {
                Checked::Valid(Some(family).filter(|f| !f.is_empty()))
            }),
            ("font", "size") => self.set(value, key_segments, path, &mut config.font.size, &previous.font.size, |size: f32| {
                if !size.is_finite() {
                    Checked::Invalid(ValueError::NotANumber)
                } else if (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&size) {
                    Checked::Valid(size)
                } else {
                    let clamped = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
                    Checked::Clamped(clamped, Clamp::out_of_range(number(size), number(MIN_FONT_SIZE), number(MAX_FONT_SIZE), number(clamped)))
                }
            }),
            ("font", "ligatures") => self.set(value, key_segments, path, &mut config.font.ligatures, &previous.font.ligatures, Checked::Valid),
            ("font", "features") => self.set(value, key_segments, path, &mut config.font.features, &previous.font.features, |features: String| {
                match FontFeatureList::parse(&features) {
                    Ok(features) => Checked::Valid(features),
                    Err(reason) => Checked::Invalid(reason),
                }
            }),
            ("window", "startup_mode") => self.set(value, key_segments, path, &mut config.window.startup_mode, &previous.window.startup_mode, Checked::Valid),
            ("window", "on_close") => self.set(value, key_segments, path, &mut config.window.on_close, &previous.window.on_close, Checked::Valid),
            ("window", "remote_control") => self.set(value, key_segments, path, &mut config.window.remote_control, &previous.window.remote_control, Checked::Valid),
            ("window", "width") => self.set(value, key_segments, path, &mut config.window.width, &previous.window.width, positive_size),
            ("window", "height") => self.set(value, key_segments, path, &mut config.window.height, &previous.window.height, positive_size),
            ("window", "padding") => self.set(value, key_segments, path, &mut config.window.padding, &previous.window.padding, |padding: f32| {
                if padding.is_finite() && padding >= 0.0 {
                    Checked::Valid(padding)
                } else {
                    Checked::Invalid(ValueError::NotNegative)
                }
            }),
            ("window", "progress") => self.set(value, key_segments, path, &mut config.window.progress, &previous.window.progress, Checked::Valid),
            ("window", "startup") => self.set(value, key_segments, path, &mut config.window.startup, &previous.window.startup, Checked::Valid),
            ("window", "background_opacity") => self.set(value, key_segments, path, &mut config.window.background_opacity, &previous.window.background_opacity, |opacity: f32| {
                if !opacity.is_finite() {
                    Checked::Invalid(ValueError::NotANumber)
                } else if (0.0..=1.0).contains(&opacity) {
                    Checked::Valid(opacity)
                } else {
                    let clamped = opacity.clamp(0.0, 1.0);
                    Checked::Clamped(clamped, Clamp::out_of_range(number(opacity), 0.0, 1.0, number(clamped)))
                }
            }),
            ("scrollback", "lines") => self.set(value, key_segments, path, &mut config.scrollback_lines, &previous.scrollback_lines, |lines: usize| {
                if lines <= MAX_SCROLLBACK_LINES {
                    Checked::Valid(lines)
                } else {
                    Checked::Clamped(MAX_SCROLLBACK_LINES, Clamp::AboveMaximum { value: lines as f64, max: MAX_SCROLLBACK_LINES as f64 })
                }
            }),
            ("cursor", "shape") => self.set(value, key_segments, path, &mut config.cursor.shape, &previous.cursor.shape, Checked::Valid),
            ("cursor", "blinking") => self.set(value, key_segments, path, &mut config.cursor.blinking, &previous.cursor.blinking, Checked::Valid),
            ("help", "tips") => self.set(value, key_segments, path, &mut config.help.tips, &previous.help.tips, Checked::Valid),
            ("snippets", "project") => self.set(value, key_segments, path, &mut config.snippets.project, &previous.snippets.project, Checked::Valid),
            ("snippets", "folders") => self.set(value, key_segments, path, &mut config.snippets.folders, &previous.snippets.folders, |folders: Vec<std::path::PathBuf>| {
                Checked::Valid(folders.into_iter().filter(|folder| !folder.as_os_str().is_empty()).collect())
            }),
            ("effects", "cursor") => self.set(value, key_segments, path, &mut config.effects.cursor, &previous.effects.cursor, |name: String| effect(name, &EffectSource::CURSOR_VALUES)),
            ("effects", "window") => self.set(value, key_segments, path, &mut config.effects.window, &previous.effects.window, |name: String| effect(name, &EffectSource::WINDOW_VALUES)),
            ("effects", "window_scope") => self.set(value, key_segments, path, &mut config.effects.window_scope, &previous.effects.window_scope, Checked::Valid),
            ("effects", "animated") => self.set(value, key_segments, path, &mut config.effects.animated, &previous.effects.animated, Checked::Valid),
            ("effects", "reduced_motion") => self.set(value, key_segments, path, &mut config.effects.reduced_motion, &previous.effects.reduced_motion, Checked::Valid),
            ("ssh", "integration") => self.set(value, key_segments, path, &mut config.ssh.integration, &previous.ssh.integration, |name: String| {
                match SshMode::parse(&name) {
                    Some(mode) => Checked::Valid(mode),
                    None => Checked::Clamped(SshMode::default(), Clamp::UnknownSshMode { value: name, expected: SshMode::expected(), used: SshMode::default().name() }),
                }
            }),
            ("ssh", "hosts") => self.read_ssh_hosts(value, &mut config.ssh.hosts, &previous.ssh.hosts),
            ("keyboard", "ime") => self.set(value, key_segments, path, &mut config.keyboard.ime, &previous.keyboard.ime, Checked::Valid),
            ("keyboard", "sequence_timeout_ms") => self.set(value, key_segments, path, &mut config.keyboard.sequence_timeout_ms, &previous.keyboard.sequence_timeout_ms, |ms: u32| {
                if ms <= MAX_SEQUENCE_TIMEOUT_MS {
                    Checked::Valid(ms)
                } else {
                    Checked::Clamped(MAX_SEQUENCE_TIMEOUT_MS, Clamp::AboveMaximum { value: f64::from(ms), max: f64::from(MAX_SEQUENCE_TIMEOUT_MS) })
                }
            }),
            ("keyboard", "key_hints_delay_ms") => self.set(value, key_segments, path, &mut config.keyboard.key_hints_delay_ms, &previous.keyboard.key_hints_delay_ms, |ms: u32| {
                if ms <= MAX_KEY_HINTS_DELAY_MS {
                    Checked::Valid(ms)
                } else {
                    Checked::Clamped(MAX_KEY_HINTS_DELAY_MS, Clamp::AboveMaximum { value: f64::from(ms), max: f64::from(MAX_KEY_HINTS_DELAY_MS) })
                }
            }),
            ("selection", "word_separators") => self.set(value, key_segments, path, &mut config.word_separators, &previous.word_separators, Checked::Valid),
            ("clipboard", "program_write") => self.set(value, key_segments, path, &mut config.clipboard.program_write, &previous.clipboard.program_write, Checked::Valid),
            ("clipboard", "confirm_paste") => self.set(value, key_segments, path, &mut config.clipboard.confirm_paste, &previous.clipboard.confirm_paste, Checked::Valid),
            ("profiles", "default") => self.set(value, key_segments, path, &mut config.profiles.default, &previous.profiles.default, |name: String| {
                Checked::Valid(Some(name).filter(|name| !name.is_empty()))
            }),
            ("profiles", "rules") => self.read_rules(value, &mut config.profiles.rules, &previous.profiles.rules),
            ("layouts", "default") => self.set(value, key_segments, path, &mut config.layouts.default, &previous.layouts.default, |name: String| {
                Checked::Valid(Some(name).filter(|name| !name.is_empty()))
            }),
            ("links", "file_paths") => self.set(value, key_segments, path, &mut config.links.file_paths, &previous.links.file_paths, Checked::Valid),
            ("links", "open") => self.read_open_rules(value, &mut config.links.open, &previous.links.open),
            ("hints", "patterns") => self.read_hint_patterns(value, &mut config.hints.patterns, &previous.hints.patterns),
            ("ai", "enabled") => self.set(value, key_segments, path, &mut config.ai.enabled, &previous.ai.enabled, Checked::Valid),
            ("ai", "provider") => self.set(value, key_segments, path, &mut config.ai.provider, &previous.ai.provider, |name: String| {
                Checked::Valid(Some(name).filter(|name| !name.is_empty()))
            }),
            ("ai", "providers") => self.read_ai_providers(value, &mut config.ai.providers, &previous.ai.providers),
            ("tabs", "position") => self.set(value, key_segments, path, &mut config.tab_position, &previous.tab_position, Checked::Valid),
            ("theme", "name") => self.set(value, key_segments, path, &mut config.theme.name, &previous.theme.name, non_empty),
            ("theme", "light") => self.set(value, key_segments, path, &mut config.theme.light, &previous.theme.light, |name: String| non_empty(name).map(Some)),
            ("theme", "dark") => self.set(value, key_segments, path, &mut config.theme.dark, &previous.theme.dark, |name: String| non_empty(name).map(Some)),
            // Unknown names are dropped without an error, to reveal nothing.
            ("theme", "unlocked") => self.set(value, key_segments, path, &mut config.theme.unlocked, &previous.theme.unlocked, |names: Vec<String>| {
                Checked::Valid(names.into_iter().filter(|name| crate::theme::is_hidden(name)).collect())
            }),
            ("updates", "check") => self.set(value, key_segments, path, &mut config.updates.check, &previous.updates.check, Checked::Valid),
            ("updates", "whats_new") => self.set(value, key_segments, path, &mut config.updates.whats_new, &previous.updates.whats_new, Checked::Valid),
            ("updates", "interval") => self.set(value, key_segments, path, &mut config.updates.interval, &previous.updates.interval, |interval: String| {
                match UpdateInterval::parse(&interval) {
                    Some(interval) => Checked::Valid(interval),
                    None => {
                        let names: Vec<_> = UpdateInterval::VALUES.iter().map(|(name, _)| format!("\"{name}\"")).collect();
                        Checked::Clamped(UpdateInterval::Auto, Clamp::UnknownInterval { value: interval, expected: names.join(", ") })
                    }
                }
            }),
            ("notifications", "program") => self.set(value, key_segments, path, &mut config.notifications.program, &previous.notifications.program, Checked::Valid),
            ("notifications", "command_finished") => self.set(value, key_segments, path, &mut config.notifications.command_finished, &previous.notifications.command_finished, Checked::Valid),
            ("notifications", "command_threshold") => self.set(value, key_segments, path, &mut config.notifications.command_threshold, &previous.notifications.command_threshold, |seconds: u64| {
                if seconds >= 1 {
                    Checked::Valid(seconds)
                } else {
                    Checked::Invalid(ValueError::AtLeast(1.0))
                }
            }),
            ("notifications", "bell") => self.set(value, key_segments, path, &mut config.notifications.bell, &previous.notifications.bell, Checked::Valid),
            ("notifications", "rate_limit") => self.read_rate_limit(value, &mut config.notifications.rate_limit, &previous.notifications.rate_limit),
            ("quick_terminal", "enabled") => self.set(value, key_segments, path, &mut config.quick_terminal.enabled, &previous.quick_terminal.enabled, Checked::Valid),
            ("quick_terminal", "hotkey") => self.set(value, key_segments, path, &mut config.quick_terminal.hotkey, &previous.quick_terminal.hotkey, |hotkey: String| {
                if hotkey.is_empty() {
                    return Checked::Valid(hotkey);
                }
                match keybindings::Shortcut::parse(&hotkey) {
                    Ok(_) => Checked::Valid(hotkey),
                    Err(reason) => Checked::Invalid(reason),
                }
            }),
            ("quick_terminal", "edge") => self.set(value, key_segments, path, &mut config.quick_terminal.edge, &previous.quick_terminal.edge, Checked::Valid),
            ("quick_terminal", "size") => self.set(value, key_segments, path, &mut config.quick_terminal.size, &previous.quick_terminal.size, |size: u32| {
                if (MIN_QUICK_TERMINAL_SIZE..=MAX_QUICK_TERMINAL_SIZE).contains(&size) {
                    Checked::Valid(size)
                } else {
                    let clamped = size.clamp(MIN_QUICK_TERMINAL_SIZE, MAX_QUICK_TERMINAL_SIZE);
                    Checked::Clamped(clamped, Clamp::out_of_range(f64::from(size), f64::from(MIN_QUICK_TERMINAL_SIZE), f64::from(MAX_QUICK_TERMINAL_SIZE), f64::from(clamped)))
                }
            }),
            ("quick_terminal", "screen") => self.set(value, key_segments, path, &mut config.quick_terminal.screen, &previous.quick_terminal.screen, |screen: String| {
                match QuickTerminalScreen::parse(&screen) {
                    Ok(screen) => Checked::Valid(screen),
                    Err(reason) => Checked::Invalid(reason),
                }
            }),
            ("quick_terminal", "animation_ms") => self.set(value, key_segments, path, &mut config.quick_terminal.animation_ms, &previous.quick_terminal.animation_ms, |ms: u32| {
                if ms <= MAX_QUICK_TERMINAL_ANIMATION_MS {
                    Checked::Valid(ms)
                } else {
                    Checked::Clamped(MAX_QUICK_TERMINAL_ANIMATION_MS, Clamp::AboveMaximum { value: f64::from(ms), max: f64::from(MAX_QUICK_TERMINAL_ANIMATION_MS) })
                }
            }),
            ("quick_terminal", "hide_on_focus_loss") => self.set(value, key_segments, path, &mut config.quick_terminal.hide_on_focus_loss, &previous.quick_terminal.hide_on_focus_loss, Checked::Valid),
            ("quick_terminal", "autostart") => self.set(value, key_segments, path, &mut config.quick_terminal.autostart, &previous.quick_terminal.autostart, Checked::Valid),
            ("keybindings", keys) => {
                let previous_action = previous.keybindings.get(keys).cloned();
                let mut action = previous_action.clone();
                self.set(value, key_segments, path, &mut action, &previous_action, |action: String| {
                    match keybindings::parse_binding(keys, &action) {
                        Ok(_) => Checked::Valid(Some(action)),
                        Err(reason) => Checked::Invalid(reason),
                    }
                });
                if let Some(action) = action {
                    config.keybindings.insert(keys.to_owned(), action);
                }
            }
            _ => self.unknown_key(
                Some(section),
                name,
                matches!(value.get_ref(), DeValue::Table(_)),
                Some(key.span()),
            ),
        }
    }

    /// Reads the `[modes.<name>]` tables. A table with an invalid name is kept for
    /// [`Self::check_key_tables`] to refuse it.
    pub(super) fn read_modes(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        modes: &mut ModeTables,
        previous: &ModeTables,
    ) {
        let DeValue::Table(tables) = value.get_ref() else {
            self.error(
                Some(value.span()),
                Some("modes".to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTable("modes".to_owned()),
            );
            return;
        };
        for (name, table) in tables.iter() {
            let name = name.get_ref().as_ref();
            let DeValue::Table(entries) = table.get_ref() else {
                let path = key_path(&["modes", name]);
                self.error(
                    Some(table.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::MustBeTable(path),
                );
                continue;
            };
            let mut mode = BTreeMap::new();
            for (keys, value) in entries.iter() {
                let keys = keys.get_ref().as_ref();
                let previous_value = previous.get(name).and_then(|mode| mode.get(keys)).cloned();
                let mut entry = previous_value.clone();
                let segments = ["modes", name, keys];
                self.set(
                    value,
                    &segments,
                    &key_path(&segments),
                    &mut entry,
                    &previous_value,
                    |value: String| match keybindings::parse_mode_binding(keys, &value) {
                        Ok(_) => Checked::Valid(Some(value)),
                        Err(reason) => Checked::Invalid(reason),
                    },
                );
                if let Some(entry) = entry {
                    mode.insert(keys.to_owned(), entry);
                }
            }
            modes.insert(name.to_owned(), mode);
        }
    }

    /// Reports and drops the entries that do not fit the others: a sequence that starts
    /// like a shortcut, an unknown mode.
    pub(super) fn check_key_tables(&mut self, root: &DeTable<'_>, config: &mut Config) {
        let (_, rejected) = keybindings::Keybindings::build(&config.keybindings, &config.modes);
        for keybindings::Rejected { path, reason } in rejected {
            let segments: Vec<&str> = path.iter().map(String::as_str).collect();
            let mut table = Some(root);
            let mut span = None;
            for segment in &segments {
                let entry = table.and_then(|table| {
                    table
                        .iter()
                        .find(|(key, _)| key.get_ref().as_ref() == *segment)
                });
                span = entry.map(|(key, _)| key.span());
                table = match entry.map(|(_, value)| value.get_ref()) {
                    Some(DeValue::Table(table)) => Some(table),
                    _ => None,
                };
            }
            match segments.as_slice() {
                ["keybindings", keys] => {
                    config.keybindings.remove(*keys);
                }
                ["modes", name] => {
                    config.modes.remove(*name);
                }
                ["modes", name, keys] => {
                    if let Some(mode) = config.modes.get_mut(*name) {
                        mode.remove(*keys);
                    }
                }
                _ => {}
            }
            let path = key_path(&segments);
            self.error(
                span,
                Some(path.clone()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::InvalidValue { path, reason },
            );
        }
    }

    /// Reads `[[profiles.rules]]`. A rule without its two keys is dropped; one whose
    /// condition does not parse is kept, and never applies. Anything but an array keeps
    /// `previous`.
    fn read_rules(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        rules: &mut Vec<Rule>,
        previous: &[Rule],
    ) {
        const PATH: &str = "profiles.rules";
        let DeValue::Array(array) = value.get_ref() else {
            self.error(
                Some(value.span()),
                Some(PATH.to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTableList(PATH.to_owned()),
            );
            rules.clear();
            rules.extend_from_slice(previous);
            return;
        };
        for (index, item) in array.iter().enumerate() {
            let path = format!("{PATH}[{index}]");
            let DeValue::Table(table) = item.get_ref() else {
                self.error(
                    Some(item.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::MustBeTable(path),
                );
                continue;
            };
            let mut profile = None;
            let mut when = None;
            for (key, value) in table.iter() {
                let name = key.get_ref().as_ref();
                let target = match name {
                    "profile" => &mut profile,
                    "when" => &mut when,
                    _ => {
                        self.unknown_entry_key(PATH, index, name, false, Some(key.span()));
                        continue;
                    }
                };
                match value.get_ref() {
                    DeValue::String(text) => *target = Some((text.to_string(), value.span())),
                    _ => {
                        let path = format!("{path}.{name}");
                        self.error(
                            Some(value.span()),
                            Some(path.clone()),
                            ConfigErrorKind::InvalidValue,
                            ConfigMsg::InvalidValue {
                                path,
                                reason: ValueError::NotString,
                            },
                        );
                    }
                }
            }
            let (Some((profile, _)), Some((when, span))) = (&profile, &when) else {
                let key = if profile.is_none() { "profile" } else { "when" };
                self.error(
                    Some(item.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::RuleMissingKey {
                        path,
                        key: key.to_owned(),
                    },
                );
                continue;
            };
            let rule = Rule::new(profile.clone(), when.clone());
            if let Err(error) = &rule.expr {
                let path = format!("{path}.when");
                self.error(
                    Some(span.clone()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::InvalidRule {
                        path,
                        column: error.column,
                        reason: error.reason.clone(),
                    },
                );
            }
            rules.push(rule);
        }
    }

    /// Reads `links.open`, written as inline tables or as `[[links.open]]`: an invalid
    /// rule is reported and ignored. Anything but an array keeps `previous`.
    fn read_open_rules(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        rules: &mut Vec<OpenRule>,
        previous: &[OpenRule],
    ) {
        const PATH: &str = "links.open";
        let DeValue::Array(array) = value.get_ref() else {
            self.error(
                Some(value.span()),
                Some(PATH.to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTableList(PATH.to_owned()),
            );
            rules.clear();
            rules.extend_from_slice(previous);
            return;
        };
        for (index, item) in array.iter().enumerate() {
            let path = format!("{PATH}[{index}]");
            let DeValue::Table(table) = item.get_ref() else {
                self.error(
                    Some(item.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::MustBeTable(path),
                );
                continue;
            };
            let mut extensions = None;
            let mut command = None;
            let mut mode = None;
            for (key, value) in table.iter() {
                match key.get_ref().as_ref() {
                    "extensions" => extensions = Some(value),
                    "command" => command = Some(value),
                    "mode" => mode = Some(value),
                    // Not listed in `unknown_keys`: `--prune-config` cannot edit an array.
                    name => {
                        let key_path = format!("{path}.{}", key_path(&[name]));
                        self.error(
                            Some(key.span()),
                            Some(key_path.clone()),
                            ConfigErrorKind::UnknownKey,
                            ConfigMsg::UnknownKey(key_path),
                        );
                    }
                }
            }
            let (Some(extensions), Some(command)) = (extensions, command) else {
                let key = if extensions.is_none() {
                    "extensions"
                } else {
                    "command"
                };
                self.error(
                    Some(item.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::RuleMissingKey {
                        path,
                        key: key.to_owned(),
                    },
                );
                continue;
            };
            match open_rule(extensions, command, mode) {
                Ok(rule) => rules.push(rule),
                Err((name, value, reason)) => {
                    let path = format!("{path}.{name}");
                    self.error(
                        Some(value.span()),
                        Some(path.clone()),
                        ConfigErrorKind::InvalidValue,
                        ConfigMsg::InvalidOpenRule { path, reason },
                    );
                }
            }
        }
    }

    /// Reads `hints.patterns`, written as inline tables or as `[[hints.patterns]]`: an
    /// invalid pattern is reported and ignored. Anything but an array keeps `previous`.
    fn read_hint_patterns(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        patterns: &mut Vec<HintPattern>,
        previous: &[HintPattern],
    ) {
        const PATH: &str = "hints.patterns";
        let DeValue::Array(array) = value.get_ref() else {
            self.error(
                Some(value.span()),
                Some(PATH.to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTableList(PATH.to_owned()),
            );
            patterns.clear();
            patterns.extend_from_slice(previous);
            return;
        };
        for (index, item) in array.iter().enumerate() {
            let path = format!("{PATH}[{index}]");
            let DeValue::Table(table) = item.get_ref() else {
                self.error(
                    Some(item.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::MustBeTable(path),
                );
                continue;
            };
            let mut name = None;
            let mut regex = None;
            for (key, value) in table.iter() {
                match key.get_ref().as_ref() {
                    "name" => name = Some(value),
                    "regex" => regex = Some(value),
                    // Not listed in `unknown_keys`: `--prune-config` cannot edit an array.
                    other => {
                        let key_path = format!("{path}.{}", key_path(&[other]));
                        self.error(
                            Some(key.span()),
                            Some(key_path.clone()),
                            ConfigErrorKind::UnknownKey,
                            ConfigMsg::UnknownKey(key_path),
                        );
                    }
                }
            }
            let (Some(name), Some(regex)) = (name, regex) else {
                let key = if name.is_none() { "name" } else { "regex" };
                self.error(
                    Some(item.span()),
                    Some(path.clone()),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::InvalidHintPattern {
                        path,
                        reason: HintPatternError::MissingKey(key.to_owned()),
                    },
                );
                continue;
            };
            match hint_pattern(name, regex) {
                Ok(pattern) => patterns.push(pattern),
                Err((key, value, reason)) => {
                    let path = format!("{path}.{key}");
                    self.error(
                        Some(value.span()),
                        Some(path.clone()),
                        ConfigErrorKind::InvalidValue,
                        ConfigMsg::InvalidHintPattern { path, reason },
                    );
                }
            }
        }
    }

    /// Reads `[ssh.hosts]`: an unknown mode drops the entry, so the host takes
    /// `ssh.integration`. Anything but a table keeps `previous`.
    fn read_ssh_hosts(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        hosts: &mut BTreeMap<String, SshMode>,
        previous: &BTreeMap<String, SshMode>,
    ) {
        const SECTION: &str = "ssh.hosts";
        let DeValue::Table(table) = value.get_ref() else {
            self.error(
                Some(value.span()),
                Some(SECTION.to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTable(SECTION.to_owned()),
            );
            hosts.clone_from(previous);
            return;
        };
        for (key, value) in table.iter() {
            let host = key.get_ref().as_ref();
            let segments = ["ssh", "hosts", host];
            let path = key_path(&segments);
            let mut mode = None;
            self.set(
                value,
                &segments,
                &path,
                &mut mode,
                &None,
                |name: String| match SshMode::parse(&name) {
                    Some(mode) => Checked::Valid(Some(mode)),
                    None => Checked::Clamped(
                        None,
                        Clamp::UnknownSshHostMode {
                            value: name,
                            expected: SshMode::expected(),
                        },
                    ),
                },
            );
            if let Some(mode) = mode {
                hosts.insert(host.to_owned(), mode);
            }
        }
    }

    /// Reads `[notifications.rate_limit]` key by key. Anything but a table keeps
    /// `previous`.
    fn read_rate_limit(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        limit: &mut RateLimit,
        previous: &RateLimit,
    ) {
        const SECTION: &str = "notifications.rate_limit";
        let DeValue::Table(table) = value.get_ref() else {
            self.error(
                Some(value.span()),
                Some(SECTION.to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTable(SECTION.to_owned()),
            );
            *limit = *previous;
            return;
        };
        for (key, value) in table.iter() {
            let name = key.get_ref().as_ref();
            let segments = ["notifications", "rate_limit", name];
            let path = format!("{SECTION}.{name}");
            match name {
                "per_second" => self.set(
                    value,
                    &segments,
                    &path,
                    &mut limit.per_second,
                    &previous.per_second,
                    |rate: f32| {
                        if rate.is_finite() && rate >= 0.0 {
                            Checked::Valid(rate)
                        } else {
                            Checked::Invalid(ValueError::NotNegative)
                        }
                    },
                ),
                "burst_count" => self.set(
                    value,
                    &segments,
                    &path,
                    &mut limit.burst_count,
                    &previous.burst_count,
                    |count: u32| {
                        if count >= 1 {
                            Checked::Valid(count)
                        } else {
                            Checked::Invalid(ValueError::AtLeast(1.0))
                        }
                    },
                ),
                _ => self.unknown_key(
                    Some(SECTION),
                    name,
                    matches!(value.get_ref(), DeValue::Table(_)),
                    Some(key.span()),
                ),
            }
        }
    }
}

/// The key at fault, its value and why the rule is rejected.
type RejectedRule<'a, 'de> = (&'static str, &'a Spanned<DeValue<'de>>, OpenRuleError);

fn open_rule<'a, 'de>(
    extensions: &'a Spanned<DeValue<'de>>,
    command: &'a Spanned<DeValue<'de>>,
    mode: Option<&'a Spanned<DeValue<'de>>>,
) -> Result<OpenRule, RejectedRule<'a, 'de>> {
    let invalid = || ("extensions", extensions, OpenRuleError::Extensions);
    let DeValue::Array(items) = extensions.get_ref() else {
        return Err(invalid());
    };
    let extensions_list = items
        .iter()
        .map(|item| match item.get_ref() {
            DeValue::String(text) => {
                let extension = text.strip_prefix('.').unwrap_or(text);
                (!extension.is_empty()).then(|| extension.to_owned())
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .filter(|list| !list.is_empty())
        .ok_or_else(invalid)?;
    let command_text = match command.get_ref() {
        DeValue::String(text) if !text.trim().is_empty() => text.to_string(),
        _ => return Err(("command", command, OpenRuleError::Command)),
    };
    if shlex::split(&command_text).is_none() {
        return Err(("command", command, OpenRuleError::UnclosedQuote));
    }
    let mode = match mode {
        None => OpenMode::default(),
        Some(value) => {
            let name = match value.get_ref() {
                DeValue::String(text) => Some(text.as_ref()),
                _ => None,
            };
            name.and_then(OpenMode::parse).ok_or_else(|| {
                let reason = OpenRuleError::Mode {
                    value: name.unwrap_or_default().to_owned(),
                    expected: OpenMode::expected(),
                };
                ("mode", value, reason)
            })?
        }
    };
    Ok(OpenRule {
        extensions: extensions_list,
        command: command_text,
        mode,
    })
}

/// The pattern of `name` and `regex`, or why it cannot be one: an empty name, a regex
/// the search refuses or one that matches an empty text.
pub(crate) fn check_hint_pattern(name: &str, regex: &str) -> Result<HintPattern, HintPatternError> {
    if name.trim().is_empty() {
        return Err(HintPatternError::Name);
    }
    if RegexSearch::new(regex).is_err() {
        return Err(HintPatternError::Regex);
    }
    let shortest = regex_syntax::parse(regex)
        .map_err(|_| HintPatternError::Regex)?
        .properties()
        .minimum_len();
    if shortest == Some(0) {
        return Err(HintPatternError::MatchesEmpty);
    }
    Ok(HintPattern {
        name: name.to_owned(),
        regex: regex.to_owned(),
    })
}

/// The key at fault, its value and why the pattern is rejected.
type RejectedPattern<'a, 'de> = (&'static str, &'a Spanned<DeValue<'de>>, HintPatternError);

fn hint_pattern<'a, 'de>(
    name: &'a Spanned<DeValue<'de>>,
    regex: &'a Spanned<DeValue<'de>>,
) -> Result<HintPattern, RejectedPattern<'a, 'de>> {
    let name_text = match name.get_ref() {
        DeValue::String(text) if !text.trim().is_empty() => text.as_ref(),
        _ => return Err(("name", name, HintPatternError::Name)),
    };
    let DeValue::String(text) = regex.get_ref() else {
        return Err(("regex", regex, HintPatternError::Regex));
    };
    check_hint_pattern(name_text, text).map_err(|reason| ("regex", regex, reason))
}

/// Result of validating a value read from the file.
pub(super) enum Checked<T> {
    Valid(T),
    /// Out of range: brought back into range, with an error.
    Clamped(T, Clamp),
    /// Rejected: the previous value stays, with an error.
    Invalid(ValueError),
}

/// How a value was brought back into range ([`Checked::Clamped`]).
pub(super) enum Clamp {
    OutOfRange {
        value: f64,
        min: f64,
        max: f64,
        used: f64,
    },
    AboveMaximum {
        value: f64,
        max: f64,
    },
    UnknownInterval {
        value: String,
        expected: String,
    },
    UnknownEffect {
        value: String,
        expected: String,
    },
    UnknownSshMode {
        value: String,
        expected: String,
        used: &'static str,
    },
    UnknownSshHostMode {
        value: String,
        expected: String,
    },
}

impl Clamp {
    fn out_of_range(value: f64, min: f64, max: f64, used: f64) -> Self {
        Self::OutOfRange {
            value,
            min,
            max,
            used,
        }
    }

    /// The error of the key `path`.
    fn at(self, path: &str) -> ConfigMsg {
        let path = path.to_owned();
        match self {
            Self::OutOfRange {
                value,
                min,
                max,
                used,
            } => ConfigMsg::OutOfRange {
                path,
                value,
                min,
                max,
                used,
            },
            Self::AboveMaximum { value, max } => ConfigMsg::AboveMaximum { path, value, max },
            Self::UnknownInterval { value, expected } => ConfigMsg::UnknownInterval {
                path,
                value,
                expected,
            },
            Self::UnknownEffect { value, expected } => ConfigMsg::UnknownEffect {
                path,
                value,
                expected,
            },
            Self::UnknownSshMode {
                value,
                expected,
                used,
            } => ConfigMsg::UnknownSshMode {
                path,
                value,
                expected,
                used: used.to_owned(),
            },
            Self::UnknownSshHostMode { value, expected } => ConfigMsg::UnknownSshHostMode {
                path,
                value,
                expected,
            },
        }
    }
}

/// `value` with the digits it is written with: `0.9_f32` is `0.9`, not the
/// `0.8999999761581421` of its exact `f64`.
fn number(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

impl<T> Checked<T> {
    pub(super) fn map<U>(self, f: impl FnOnce(T) -> U) -> Checked<U> {
        match self {
            Checked::Valid(v) => Checked::Valid(f(v)),
            Checked::Clamped(v, clamp) => Checked::Clamped(f(v), clamp),
            Checked::Invalid(reason) => Checked::Invalid(reason),
        }
    }
}

/// An effect slot: an unknown name turns it off.
fn effect(value: String, values: &[(&str, EffectSource)]) -> Checked<EffectSource> {
    match EffectSource::parse(&value, values) {
        Some(effect) => Checked::Valid(effect),
        None => {
            let names: Vec<_> = values
                .iter()
                .map(|(name, _)| format!("\"{name}\""))
                .collect();
            Checked::Clamped(
                EffectSource::Off,
                Clamp::UnknownEffect {
                    value,
                    expected: names.join(", "),
                },
            )
        }
    }
}

pub(super) fn positive_size(size: u32) -> Checked<u32> {
    if size > 0 {
        Checked::Valid(size)
    } else {
        Checked::Invalid(ValueError::GreaterThanZero)
    }
}

pub(super) fn non_empty(name: String) -> Checked<String> {
    if name.is_empty() {
        Checked::Invalid(ValueError::NotEmpty)
    } else {
        Checked::Valid(name)
    }
}

#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod tests;
