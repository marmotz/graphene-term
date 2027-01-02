//! User configuration: `config.toml` in the config directory, read key by key so that one
//! invalid value or unknown key never discards the rest of the file.

use std::collections::BTreeMap;
use std::path::Path;

use alacritty_terminal::term::{Config as TermConfig, Osc52};
use alacritty_terminal::vte::ansi::CursorStyle;
use toml::de::DeValue;

use crate::i18n::ConfigMsg;

mod ai;
pub mod edit;
mod error;
pub mod faces;
mod files;
pub mod layouts;
pub(crate) mod options;
mod paths;
pub mod profiles;
mod reader;
pub mod rules;
mod secrets;
mod ssh;
pub mod ssh_config;
mod triggers;
mod values;
pub mod watcher;
pub use self::ai::{
    AiAuth, AiConfig, AiModel, AiPreview, AiProvider, AiProviderType, LAST_USED, check_base_url,
    check_header, check_header_name, check_header_value, is_auth_header, is_local_host,
    is_provider_name, is_variable_name,
};
pub use self::error::{ConfigError, ConfigErrorKind, key_path};
pub use self::faces::{FaceChoice, FaceChoices, FaceStyle, FontFace, Slant};
pub(crate) use self::files::reload_from;
pub use self::files::{load, reload};
pub use self::paths::{
    NotPrivateDir, NotPrivateReason, config_dir, release_runtime_dir, runtime_dir,
    runtime_dir_refusal, state_dir,
};
pub(crate) use self::paths::{config_file, create_private_dir};
use self::reader::Reader;
pub(crate) use self::reader::{UnknownConfigKey, check_hint_pattern, parse_root};
pub use self::secrets::{
    SecretRegexError, SecretRule, SecretsConfig, builtin_secret_rule, builtin_secret_rules,
    check_secret_ignore, check_secret_regex, secret_rule_changes,
};
pub use self::ssh::write_ssh_host;
pub use self::ssh::{SshConfig, SshMode};
pub use self::triggers::TriggerConfig;
pub use self::values::HintPattern;
pub use self::values::HintsConfig;
pub use self::values::LinksConfig;
pub use self::values::WindowScope;
pub use self::values::{
    BlocksConfig, ClipboardConfig, CursorShape, EffectsConfig, FontConfig, FontFeatureList,
    HelpConfig, HistoryConfig, Language, MinimumContrast, NotificationsConfig, OnClose,
    PresentationConfig, ProgramWrite, QuickTerminalConfig, QuickTerminalEdge, QuickTerminalScreen,
    RateLimit, SnippetsConfig, StartupMode, TabPosition, ThemeConfig, UpdateInterval,
    UpdatesConfig, WindowConfig, WindowStartup,
};
pub use self::values::{BuiltinEffect, EffectSource};
use self::values::{CursorConfig, KeyboardConfig};
pub use self::values::{LayoutsConfig, ProfilesConfig};
pub use self::values::{OpenMode, OpenRule};
pub use crate::input::keybindings::ModeTables;

/// The fully commented default configuration, written on first launch.
pub const DEFAULT_CONFIG: &str = include_str!("../../config.default.toml");

/// Name of the configuration file inside the config directory.
pub const CONFIG_FILE: &str = "config.toml";

/// The keyboard shortcuts file template, written on first launch.
pub const DEFAULT_KEYBINDINGS: &str = include_str!("../../keybindings.default.toml");

/// Default and highest `[keyboard] sequence_timeout_ms`; 0 waits forever. The default
/// leaves time to read the list of next keys.
pub(crate) const DEFAULT_SEQUENCE_TIMEOUT_MS: u32 = 5000;
pub(crate) const MAX_SEQUENCE_TIMEOUT_MS: u32 = 60_000;
/// Default and highest `[keyboard] key_hints_delay_ms`; 0 shows the hints at once.
pub(crate) const DEFAULT_KEY_HINTS_DELAY_MS: u32 = 500;
pub(crate) const MAX_KEY_HINTS_DELAY_MS: u32 = 10_000;

/// Name of the keyboard shortcuts file inside the config directory.
pub const KEYBINDINGS_FILE: &str = "keybindings.toml";

/// Name of the triggers file inside the config directory, written by the settings only.
pub const TRIGGERS_FILE: &str = "triggers.toml";

/// Characters ending a word on double-click.
///
/// Alacritty's default list without `:`, so that a URL (`https://...`) or `host:port`
/// stays one word.
pub const SEMANTIC_ESCAPE_CHARS: &str = ",│`|\"' ()[]{}<>\t";

pub const DEFAULT_FONT_SIZE: f32 = 14.0;
pub const MIN_FONT_SIZE: f32 = 6.0;
pub const MAX_FONT_SIZE: f32 = 72.0;
/// `font.line_height`, a multiple of the font size.
pub const DEFAULT_LINE_HEIGHT: f32 = 1.3;
pub const MIN_LINE_HEIGHT: f32 = 1.0;
pub const MAX_LINE_HEIGHT: f32 = 2.0;
/// `font.letter_spacing`, in logical pixels.
pub const DEFAULT_LETTER_SPACING: f32 = 0.0;
pub const MIN_LETTER_SPACING: f32 = -2.0;
pub const MAX_LETTER_SPACING: f32 = 10.0;
/// Upper bound of `scrollback.lines`.
pub const MAX_SCROLLBACK_LINES: usize = 100_000;
/// Bounds of `quick_terminal.size`, in percent of the screen.
pub const MIN_QUICK_TERMINAL_SIZE: u32 = 10;
pub const MAX_QUICK_TERMINAL_SIZE: u32 = 100;
/// Upper bound of `quick_terminal.animation_ms`.
pub const MAX_QUICK_TERMINAL_ANIMATION_MS: u32 = 1000;
/// Bounds and default of `presentation.text_size`, in percent.
pub const MIN_PRESENTATION_TEXT_SIZE: u32 = 100;
pub const MAX_PRESENTATION_TEXT_SIZE: u32 = 300;
pub const DEFAULT_PRESENTATION_TEXT_SIZE: u32 = 150;

/// The tables of `keybindings.toml`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct KeyTables {
    pub(crate) keybindings: BTreeMap<String, String>,
    pub(crate) modes: ModeTables,
}

/// The user configuration. `Default` holds the built-in values, so a missing or empty
/// file behaves like no configuration at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub language: Language,
    pub font: FontConfig,
    pub window: WindowConfig,
    pub scrollback_lines: usize,
    /// `scrollback.standard_marks`: the OSC 133 marks of a shell without the
    /// integration cut command blocks.
    pub standard_marks: bool,
    /// `scrollback.subshell_integration`: a shell started from an integrated one keeps
    /// the integration.
    pub subshell_integration: bool,
    pub cursor: CursorConfig,
    pub keyboard: KeyboardConfig,
    pub word_separators: String,
    pub clipboard: ClipboardConfig,
    pub tab_position: TabPosition,
    /// `tabs.icons`: tabs show the icon of the program of their active pane.
    pub tab_icons: bool,
    pub theme: ThemeConfig,
    /// Valid `"keys" = "action"` pairs, applied on top of the default shortcuts by
    /// [`crate::input::keybindings::Keybindings`].
    pub keybindings: BTreeMap<String, String>,
    /// The `[modes.<name>]` tables of `keybindings.toml`: the entries of each mode.
    pub modes: ModeTables,
    pub updates: UpdatesConfig,
    pub notifications: NotificationsConfig,
    pub quick_terminal: QuickTerminalConfig,
    pub help: HelpConfig,
    pub presentation: PresentationConfig,
    pub blocks: BlocksConfig,
    pub history: HistoryConfig,
    pub snippets: SnippetsConfig,
    pub effects: EffectsConfig,
    pub ssh: SshConfig,
    pub profiles: ProfilesConfig,
    pub layouts: LayoutsConfig,
    pub links: LinksConfig,
    pub hints: HintsConfig,
    pub secrets: SecretsConfig,
    pub ai: AiConfig,
    /// The entries of `triggers.toml`, in the order of the file.
    pub triggers: Vec<TriggerConfig>,
}

impl Default for Config {
    #[expect(clippy::too_many_lines, reason = "one table of the defaults")]
    fn default() -> Self {
        Self {
            language: Language::Auto,
            font: FontConfig {
                family: None,
                size: DEFAULT_FONT_SIZE,
                line_height: DEFAULT_LINE_HEIGHT,
                letter_spacing: DEFAULT_LETTER_SPACING,
                fallback: Vec::new(),
                faces: FaceChoices::default(),
                ligatures: true,
                features: FontFeatureList::default(),
            },
            window: WindowConfig {
                startup_mode: StartupMode::Default,
                width: 960,
                height: 600,
                padding: 8.0,
                background_opacity: 1.0,
                progress: true,
                startup: WindowStartup::Fresh,
                on_close: OnClose::Ask,
                remote_control: true,
            },
            scrollback_lines: 10_000,
            standard_marks: true,
            subshell_integration: true,
            cursor: CursorConfig {
                shape: CursorShape::Block,
                blinking: false,
            },
            keyboard: KeyboardConfig {
                ime: true,
                sequence_timeout_ms: DEFAULT_SEQUENCE_TIMEOUT_MS,
                key_hints_delay_ms: DEFAULT_KEY_HINTS_DELAY_MS,
            },
            word_separators: SEMANTIC_ESCAPE_CHARS.to_owned(),
            clipboard: ClipboardConfig {
                program_write: ProgramWrite::Allow,
                confirm_paste: true,
            },
            tab_position: TabPosition::Top,
            tab_icons: true,
            theme: ThemeConfig {
                name: "graphene-night".to_owned(),
                light: None,
                dark: None,
                unlocked: Vec::new(),
                minimum_contrast: MinimumContrast::Off,
            },
            keybindings: BTreeMap::new(),
            modes: ModeTables::new(),
            updates: UpdatesConfig {
                check: true,
                interval: UpdateInterval::Auto,
                whats_new: true,
            },
            notifications: NotificationsConfig {
                program: true,
                command_finished: true,
                command_threshold: 10,
                bell: false,
                rate_limit: RateLimit {
                    per_second: 1.0,
                    burst_count: 5,
                },
            },
            quick_terminal: QuickTerminalConfig {
                enabled: false,
                hotkey: String::new(),
                edge: QuickTerminalEdge::Top,
                size: 40,
                screen: QuickTerminalScreen::Active,
                animation_ms: 150,
                hide_on_focus_loss: true,
                autostart: false,
            },
            help: HelpConfig { tips: true },
            presentation: PresentationConfig::default(),
            blocks: BlocksConfig {
                show_duration: true,
                show_exit_code: true,
                show_start_time: true,
                rerun_button: true,
                copy_command_button: true,
                copy_output_button: true,
                menu_button: true,
                failure_dashes: true,
            },
            history: HistoryConfig::default(),
            snippets: SnippetsConfig {
                project: true,
                folders: Vec::new(),
            },
            effects: EffectsConfig::default(),
            ssh: SshConfig::default(),
            profiles: ProfilesConfig::default(),
            layouts: LayoutsConfig::default(),
            links: LinksConfig::default(),
            hints: HintsConfig::default(),
            secrets: SecretsConfig::default(),
            ai: AiConfig::default(),
            triggers: Vec::new(),
        }
    }
}

impl Config {
    /// Parses a configuration file. A missing key takes its default value, an invalid
    /// value keeps the one of `previous`, an unknown key is ignored; each problem is
    /// reported as an error. A TOML syntax error returns `previous` unchanged.
    pub fn parse(text: &str, previous: &Config, file: &Path) -> (Config, Vec<ConfigError>) {
        let (config, errors, _) = Self::parse_with_unknown_keys(text, previous, file);
        (config, errors)
    }

    /// Parses a file and returns the unknown keys as structured paths for explicit
    /// cleanup. Value validation errors do not classify a recognized key as unknown.
    pub(crate) fn parse_with_unknown_keys(
        text: &str,
        previous: &Config,
        file: &Path,
    ) -> (Config, Vec<ConfigError>, Vec<UnknownConfigKey>) {
        let mut reader = Reader {
            text,
            file,
            errors: Vec::new(),
            unknown_keys: Vec::new(),
        };
        let root = match parse_root(text) {
            Ok(root) => root,
            Err((span, detail)) => {
                reader.error(span, None, ConfigErrorKind::Syntax, *detail);
                return (previous.clone(), reader.errors, reader.unknown_keys);
            }
        };

        let mut config = Config::default();
        for (key, value) in root.iter() {
            let name = key.get_ref().as_ref();
            if let Some(option) = options::find(&[name]) {
                (option.read)(&mut reader, value, &[name], name, &mut config, previous);
                continue;
            }
            match name {
                "keybindings" => reader.error(
                    Some(key.span()),
                    Some(key_path(&[name])),
                    ConfigErrorKind::Moved,
                    ConfigMsg::KeybindingsMoved(KEYBINDINGS_FILE.to_owned()),
                ),
                "font" | "window" | "scrollback" | "cursor" | "keyboard" | "selection" | "tabs"
                | "clipboard" | "theme" | "updates" | "notifications" | "quick_terminal"
                | "help" | "snippets" | "effects" | "ssh" | "profiles" | "layouts" | "links"
                | "hints" | "ai" | "blocks" | "history" | "secrets" | "presentation" => {
                    let DeValue::Table(table) = value.get_ref() else {
                        reader.error(
                            Some(value.span()),
                            Some(key_path(&[name])),
                            ConfigErrorKind::InvalidValue,
                            ConfigMsg::MustBeTable(name.to_owned()),
                        );
                        continue;
                    };
                    for (sub_key, sub_value) in table.iter() {
                        reader.read_section_key(name, sub_key, sub_value, &mut config, previous);
                    }
                    if name == "ai" {
                        reader.check_ai_provider(table);
                    }
                }
                _ => reader.unknown_key(
                    None,
                    name,
                    matches!(value.get_ref(), DeValue::Table(_)),
                    Some(key.span()),
                ),
            }
        }
        // Keys are visited in alphabetical order: report errors in file order.
        reader.errors.sort_by_key(|error| error.line);
        (config, reader.errors, reader.unknown_keys)
    }

    /// Parses `keybindings.toml`: returns the `[keybindings]` and `[modes.*]` entries, the
    /// errors and the unknown keys. An invalid binding keeps the action of `previous`; an
    /// entry that conflicts with another one is dropped; a TOML syntax error keeps the
    /// previous tables.
    pub(crate) fn parse_keybindings(
        text: &str,
        previous: &Config,
        file: &Path,
    ) -> (KeyTables, Vec<ConfigError>, Vec<UnknownConfigKey>) {
        let mut reader = Reader {
            text,
            file,
            errors: Vec::new(),
            unknown_keys: Vec::new(),
        };
        let root = match parse_root(text) {
            Ok(root) => root,
            Err((span, detail)) => {
                reader.error(span, None, ConfigErrorKind::Syntax, *detail);
                return (
                    KeyTables {
                        keybindings: previous.keybindings.clone(),
                        modes: previous.modes.clone(),
                    },
                    reader.errors,
                    reader.unknown_keys,
                );
            }
        };

        let mut config = Config::default();
        for (key, value) in root.iter() {
            let name = key.get_ref().as_ref();
            if name == "modes" {
                reader.read_modes(value, &mut config.modes, &previous.modes);
                continue;
            }
            if name != "keybindings" {
                reader.unknown_key(
                    None,
                    name,
                    matches!(value.get_ref(), DeValue::Table(_)),
                    Some(key.span()),
                );
                continue;
            }
            let DeValue::Table(table) = value.get_ref() else {
                reader.error(
                    Some(value.span()),
                    Some(key_path(&[name])),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::MustBeTable(name.to_owned()),
                );
                continue;
            };
            for (sub_key, sub_value) in table.iter() {
                reader.read_section_key(name, sub_key, sub_value, &mut config, previous);
            }
        }
        reader.check_key_tables(&root, &mut config);
        // Keys are visited in alphabetical order: report errors in file order.
        reader.errors.sort_by_key(|error| error.line);
        (
            KeyTables {
                keybindings: config.keybindings,
                modes: config.modes,
            },
            reader.errors,
            reader.unknown_keys,
        )
    }

    /// The part of the configuration handled by `alacritty_terminal`.
    pub fn term_config(&self) -> TermConfig {
        TermConfig {
            scrolling_history: self.scrollback_lines,
            semantic_escape_chars: self.word_separators.clone(),
            default_cursor_style: CursorStyle {
                shape: self.cursor.shape.into(),
                blinking: self.cursor.blinking,
            },
            // Programs may set the clipboard, never read it: any output (a file shown,
            // a remote host) could otherwise exfiltrate it.
            osc52: Osc52::OnlyCopy,
            // The kitty keyboard protocol: `alacritty_terminal` keeps the mode stack,
            // answers `CSI ? u` and swaps it with the alternate screen; the keys are
            // encoded by `keyboard_protocol`.
            kitty_keyboard: true,
            ..Default::default()
        }
    }
}

/// Reads the text of a `triggers.toml`, for the benchmarks and the tests of the other
/// modules.
pub(crate) fn parse_triggers(text: &str) -> (Vec<TriggerConfig>, Vec<ConfigError>) {
    triggers::parse(text, &[], Path::new(TRIGGERS_FILE))
}

#[cfg(test)]
mod tests;
