//! User configuration: `config.toml` in the config directory, read key by key so that one
//! invalid value or unknown key never discards the rest of the file.

use std::collections::BTreeMap;
use std::path::Path;

use alacritty_terminal::term::{Config as TermConfig, Osc52};
use alacritty_terminal::vte::ansi::CursorStyle;
use toml::de::{DeTable, DeValue};

use crate::i18n::ConfigMsg;

mod ai;
pub mod edit;
mod error;
mod files;
pub mod layouts;
mod paths;
pub mod profiles;
mod reader;
pub mod rules;
mod ssh;
mod triggers;
mod values;
pub mod watcher;
pub use self::ai::{
    AiAuth, AiConfig, AiModel, AiPreview, AiProvider, AiProviderType, LAST_USED, check_base_url,
    check_header, check_header_name, check_header_value, is_auth_header, is_local_host,
    is_provider_name, is_variable_name,
};
pub use self::error::{ConfigError, ConfigErrorKind, key_path};
pub(crate) use self::files::reload_from;
pub use self::files::{load, reload};
pub(crate) use self::paths::config_file;
pub use self::paths::{
    NotPrivateDir, NotPrivateReason, config_dir, release_runtime_dir, runtime_dir,
    runtime_dir_refusal, state_dir,
};
use self::reader::{Checked, Reader};
pub(crate) use self::reader::{UnknownConfigKey, check_hint_pattern};
pub use self::ssh::write_ssh_host;
pub use self::ssh::{SshConfig, SshMode};
pub use self::triggers::TriggerConfig;
pub use self::values::HintPattern;
pub use self::values::HintsConfig;
pub use self::values::LinksConfig;
pub use self::values::WindowScope;
pub use self::values::{BuiltinEffect, EffectSource};
use self::values::{CursorConfig, KeyboardConfig};
pub use self::values::{
    CursorShape, EffectsConfig, FontConfig, FontFeatureList, HelpConfig, Language,
    NotificationsConfig, OnClose, QuickTerminalConfig, QuickTerminalEdge, QuickTerminalScreen,
    RateLimit, SnippetsConfig, StartupMode, TabPosition, ThemeConfig, UpdateInterval,
    UpdatesConfig, WindowConfig, WindowStartup,
};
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
/// Upper bound of `scrollback.lines`.
pub const MAX_SCROLLBACK_LINES: usize = 100_000;
/// Bounds of `quick_terminal.size`, in percent of the screen.
pub const MIN_QUICK_TERMINAL_SIZE: u32 = 10;
pub const MAX_QUICK_TERMINAL_SIZE: u32 = 100;
/// Upper bound of `quick_terminal.animation_ms`.
pub const MAX_QUICK_TERMINAL_ANIMATION_MS: u32 = 1000;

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
    pub cursor: CursorConfig,
    pub keyboard: KeyboardConfig,
    pub word_separators: String,
    pub tab_position: TabPosition,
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
    pub snippets: SnippetsConfig,
    pub effects: EffectsConfig,
    pub ssh: SshConfig,
    pub profiles: ProfilesConfig,
    pub layouts: LayoutsConfig,
    pub links: LinksConfig,
    pub hints: HintsConfig,
    pub ai: AiConfig,
    /// The entries of `triggers.toml`, in the order of the file.
    pub triggers: Vec<TriggerConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            font: FontConfig {
                family: None,
                size: DEFAULT_FONT_SIZE,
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
            tab_position: TabPosition::Top,
            theme: ThemeConfig {
                name: "graphene-night".to_owned(),
                light: None,
                dark: None,
                unlocked: Vec::new(),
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
        let root = match DeTable::parse(text) {
            Ok(root) => root.into_inner(),
            Err(error) => {
                reader.error(
                    error.span(),
                    None,
                    ConfigErrorKind::Syntax,
                    ConfigMsg::Syntax(error.message().trim_end().to_owned()),
                );
                return (previous.clone(), reader.errors, reader.unknown_keys);
            }
        };

        let mut config = Config::default();
        for (key, value) in root.iter() {
            let name = key.get_ref().as_ref();
            match name {
                "language" => reader.set(
                    value,
                    &[name],
                    name,
                    &mut config.language,
                    &previous.language,
                    Checked::Valid,
                ),
                "keybindings" => reader.error(
                    Some(key.span()),
                    Some(key_path(&[name])),
                    ConfigErrorKind::Moved,
                    ConfigMsg::KeybindingsMoved(KEYBINDINGS_FILE.to_owned()),
                ),
                "font" | "window" | "scrollback" | "cursor" | "keyboard" | "selection" | "tabs"
                | "theme" | "updates" | "notifications" | "quick_terminal" | "help"
                | "snippets" | "effects" | "ssh" | "profiles" | "layouts" | "links" | "hints"
                | "ai" => {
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
        let root = match DeTable::parse(text) {
            Ok(root) => root.into_inner(),
            Err(error) => {
                reader.error(
                    error.span(),
                    None,
                    ConfigErrorKind::Syntax,
                    ConfigMsg::Syntax(error.message().trim_end().to_owned()),
                );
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
mod tests {
    use std::path::PathBuf;

    use alacritty_terminal::term;
    use alacritty_terminal::vte::ansi::CursorShape as TermCursorShape;
    use cosmic_text::FeatureTag;

    use super::*;
    use crate::i18n::{Lang, UiText, ValueError};
    use crate::theme::appearance::Appearance;

    fn file() -> PathBuf {
        PathBuf::from("/home/user/.config/graphene/config.toml")
    }

    #[test]
    fn auto_language_is_the_detected_one() {
        assert_eq!(Language::Auto.resolve(|| Lang::Fr), Lang::Fr);
        assert_eq!(Language::Auto.resolve(|| Lang::EnUs), Lang::EnUs);
    }

    #[test]
    fn forced_language_ignores_the_locale() {
        let detect = || panic!("the locale is not read for a forced language");
        assert_eq!(Language::EnUs.resolve(detect), Lang::EnUs);
        assert_eq!(Language::EnGb.resolve(detect), Lang::EnGb);
        assert_eq!(Language::Fr.resolve(detect), Lang::Fr);
        assert_eq!(Language::FrCa.resolve(detect), Lang::FrCa);
        assert_eq!(Language::Es.resolve(detect), Lang::Es);
        assert_eq!(Language::De.resolve(detect), Lang::De);
        assert_eq!(Language::It.resolve(detect), Lang::It);
    }

    #[test]
    fn language_values_are_bcp47_tags_with_en_as_an_alias_and_case_ignored() {
        let names: Vec<_> = Language::VALUES.map(|(name, _)| name).to_vec();
        assert_eq!(
            names,
            ["auto", "en-US", "en-GB", "fr", "fr-CA", "es", "de", "it"]
        );
        for (name, language) in [
            ("en", Language::EnUs),
            ("EN", Language::EnUs),
            ("en-us", Language::EnUs),
            ("EN-gb", Language::EnGb),
            ("FR", Language::Fr),
            ("fr-ca", Language::FrCa),
            ("es", Language::Es),
            ("DE", Language::De),
            ("It", Language::It),
            ("Auto", Language::Auto),
        ] {
            let (config, errors) = parse(&format!("language = \"{name}\""));
            assert_eq!((config.language, errors), (language, vec![]), "{name}");
        }
    }

    #[test]
    fn an_unknown_language_is_an_error_listing_the_accepted_values() {
        let (config, errors) = parse("language = \"fr_CA\"");
        assert_eq!(config.language, Language::Auto);
        assert_eq!(errors.len(), 1);
        let message = &errors[0].message(Lang::EnUs);
        assert!(message.contains("`fr_CA`"), "{message}");
        assert!(
            message.contains("`en-US`, `en-GB`, `fr`, `fr-CA`, `es`, `de`, `it`"),
            "{message}"
        );
    }

    fn parse(text: &str) -> (Config, Vec<ConfigError>) {
        Config::parse(text, &Config::default(), &file())
    }

    fn keybindings_path() -> PathBuf {
        PathBuf::from("/home/user/.config/graphene/keybindings.toml")
    }

    fn parse_keybindings(
        text: &str,
    ) -> (
        BTreeMap<String, String>,
        Vec<ConfigError>,
        Vec<UnknownConfigKey>,
    ) {
        let (tables, errors, unknown) =
            Config::parse_keybindings(text, &Config::default(), &keybindings_path());
        (tables.keybindings, errors, unknown)
    }

    fn theme(light: Option<&str>, dark: Option<&str>) -> ThemeConfig {
        ThemeConfig {
            name: "gruvbox-dark".to_owned(),
            light: light.map(str::to_owned),
            dark: dark.map(str::to_owned),
            unlocked: Vec::new(),
        }
    }

    #[test]
    fn light_and_dark_pick_the_theme_by_appearance() {
        let theme = theme(Some("graphene-day"), Some("graphene-night"));
        assert!(theme.follows_appearance());
        assert_eq!(theme.active(Appearance::Light), "graphene-day");
        assert_eq!(theme.active(Appearance::Dark), "graphene-night");
    }

    #[test]
    fn without_both_light_and_dark_the_name_is_used() {
        for theme in [
            theme(None, None),
            theme(Some("graphene-day"), None),
            theme(None, Some("graphene-night")),
        ] {
            assert!(!theme.follows_appearance());
            assert_eq!(theme.active(Appearance::Light), "gruvbox-dark");
            assert_eq!(theme.active(Appearance::Dark), "gruvbox-dark");
        }
    }

    /// `config.default.toml` with every commented setting enabled: lines starting with
    /// `# ` are settings, lines starting with `##` are documentation.
    fn uncommented_default() -> String {
        DEFAULT_CONFIG
            .lines()
            .map(|line| line.strip_prefix("# ").unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn choice_values_are_the_accepted_names() {
        for (name, language) in Language::VALUES {
            let (config, errors) = parse(&format!("language = \"{name}\""));
            assert_eq!((config.language, errors), (language, vec![]), "{name}");
        }
        for (name, mode) in StartupMode::VALUES {
            let (config, errors) = parse(&format!("[window]\nstartup_mode = \"{name}\""));
            assert_eq!(
                (config.window.startup_mode, errors),
                (mode, vec![]),
                "{name}"
            );
        }
        for (name, shape) in CursorShape::VALUES {
            let (config, errors) = parse(&format!("[cursor]\nshape = \"{name}\""));
            assert_eq!((config.cursor.shape, errors), (shape, vec![]), "{name}");
        }
        for (name, position) in TabPosition::VALUES {
            let (config, errors) = parse(&format!("[tabs]\nposition = \"{name}\""));
            assert_eq!((config.tab_position, errors), (position, vec![]), "{name}");
        }
    }

    #[test]
    fn escape_chars_are_alacritty_defaults_without_colon() {
        assert_eq!(
            SEMANTIC_ESCAPE_CHARS,
            term::SEMANTIC_ESCAPE_CHARS.replace(':', "")
        );
    }

    #[test]
    fn empty_file_is_the_default() {
        assert_eq!(parse(""), (Config::default(), Vec::new()));
    }

    #[test]
    fn commented_default_file_is_the_default() {
        assert_eq!(parse(DEFAULT_CONFIG), (Config::default(), Vec::new()));
    }

    #[test]
    fn default_file_shows_where_to_configure_ssh_host_overrides() {
        assert!(DEFAULT_CONFIG.lines().any(|line| line == "# [ssh.hosts]"));
    }

    #[test]
    fn uncommented_default_file_is_the_default() {
        let text = uncommented_default();
        assert!(
            text.contains("\n[font]\n"),
            "settings must be commented with `# `"
        );
        assert_eq!(parse(&text), (Config::default(), Vec::new()));
    }

    fn rule(extensions: &[&str], command: &str, mode: OpenMode) -> OpenRule {
        OpenRule {
            extensions: extensions.iter().map(|&e| e.to_owned()).collect(),
            command: command.to_owned(),
            mode,
        }
    }

    fn hint_pattern(name: &str, regex: &str) -> HintPattern {
        HintPattern {
            name: name.to_owned(),
            regex: regex.to_owned(),
        }
    }

    #[test]
    fn hints_defaults() {
        assert_eq!(
            Config::default().hints,
            HintsConfig {
                patterns: Vec::new(),
            }
        );
    }

    #[test]
    fn reads_hints_as_inline_tables_and_as_table_arrays() {
        let expected = [
            hint_pattern("ticket", "[A-Z]+-[0-9]+"),
            hint_pattern("sha", "sha256:[0-9a-f]+"),
        ];
        for text in [
            r#"[hints]
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
  { name = "sha", regex = "sha256:[0-9a-f]+" },
]
"#,
            r#"[hints]
[[hints.patterns]]
name = "ticket"
regex = "[A-Z]+-[0-9]+"
[[hints.patterns]]
name = "sha"
regex = "sha256:[0-9a-f]+"
"#,
        ] {
            let (config, errors) = parse(text);
            assert_eq!(errors, []);
            assert_eq!(config.hints.patterns, expected);
        }
    }

    #[test]
    fn an_invalid_hint_pattern_is_reported_and_ignored() {
        for (item, key) in [
            (r#"{ name = "", regex = "a" }"#, "hints.patterns[0].name"),
            (r#"{ name = 1, regex = "a" }"#, "hints.patterns[0].name"),
            (r#"{ name = "x", regex = "(" }"#, "hints.patterns[0].regex"),
            (r#"{ name = "x", regex = "a*" }"#, "hints.patterns[0].regex"),
            (r#"{ name = "x", regex = "" }"#, "hints.patterns[0].regex"),
            (r#"{ name = "x", regex = 1 }"#, "hints.patterns[0].regex"),
            (r#"{ regex = "a" }"#, "hints.patterns[0]"),
            (r#"{ name = "x" }"#, "hints.patterns[0]"),
            ("1", "hints.patterns[0]"),
        ] {
            let text = format!(
                "[hints]\npatterns = [\n  {item},\n  {{ name = \"ok\", regex = \"b+\" }},\n]\n"
            );
            let (config, errors) = parse(&text);
            assert_eq!(config.hints.patterns, [hint_pattern("ok", "b+")], "{item}");
            assert_eq!(errors.len(), 1, "{item}");
            assert_eq!(errors[0].key.as_deref(), Some(key), "{item}");
            assert_eq!(errors[0].line, Some(3), "{item}");
        }
    }

    #[test]
    fn an_unknown_key_of_a_hint_pattern_keeps_the_pattern() {
        let (config, errors) =
            parse("[[hints.patterns]]\nname = \"x\"\nregex = \"a\"\ncolor = 1\n");
        assert_eq!(config.hints.patterns, [hint_pattern("x", "a")]);
        assert_eq!(errors[0].key.as_deref(), Some("hints.patterns[0].color"));
    }

    #[test]
    fn hint_patterns_that_are_not_an_array_keep_the_previous_ones() {
        let mut previous = Config::default();
        previous.hints.patterns = vec![hint_pattern("x", "a")];
        let (config, errors) = Config::parse(
            "[hints]\npatterns = 1\n",
            &previous,
            Path::new("config.toml"),
        );
        assert_eq!(config.hints, previous.hints);
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn links_defaults() {
        assert_eq!(
            Config::default().links,
            LinksConfig {
                file_paths: true,
                open: Vec::new()
            }
        );
    }

    #[test]
    fn open_rules_are_read_in_both_forms() {
        let expected = [
            rule(&["png", "jpg"], "gimp {file}", OpenMode::External),
            rule(&["md"], "nvim +{line} {file}", OpenMode::Auto),
        ];
        let inline = r#"
[links]
open = [
  { extensions = [".png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
"#;
        let tables = r#"
[[links.open]]
extensions = [".png", "jpg"]
command = "gimp {file}"
mode = "external"

[[links.open]]
extensions = ["md"]
command = "nvim +{line} {file}"
"#;
        for text in [inline, tables] {
            let (config, errors) = parse(text);
            assert_eq!(errors, Vec::new());
            assert_eq!(config.links.open, expected);
        }
    }

    #[test]
    fn an_invalid_open_rule_is_reported_with_its_line_and_ignored() {
        for (item, key) in [
            (
                r#"{ extensions = [], command = "a" }"#,
                "links.open[0].extensions",
            ),
            (
                r#"{ extensions = ["."], command = "a" }"#,
                "links.open[0].extensions",
            ),
            (
                r#"{ extensions = "md", command = "a" }"#,
                "links.open[0].extensions",
            ),
            (
                r#"{ extensions = [1], command = "a" }"#,
                "links.open[0].extensions",
            ),
            (
                r#"{ extensions = ["md"], command = " " }"#,
                "links.open[0].command",
            ),
            (
                r#"{ extensions = ["md"], command = 1 }"#,
                "links.open[0].command",
            ),
            (
                r#"{ extensions = ["md"], command = "a 'b" }"#,
                "links.open[0].command",
            ),
            (
                r#"{ extensions = ["md"], command = "a", mode = "tab" }"#,
                "links.open[0].mode",
            ),
            (
                r#"{ extensions = ["md"], command = "a", mode = 1 }"#,
                "links.open[0].mode",
            ),
            (r#"{ command = "a" }"#, "links.open[0]"),
            (r#"{ extensions = ["md"] }"#, "links.open[0]"),
            ("1", "links.open[0]"),
        ] {
            let text = format!(
                "[links]\nopen = [\n  {item},\n  {{ extensions = [\"rs\"], command = \"vim\" }},\n]\n"
            );
            let (config, errors) = parse(&text);
            assert_eq!(errors.len(), 1, "{item}: {errors:?}");
            assert_eq!(errors[0].line, Some(3), "{item}");
            assert_eq!(errors[0].key.as_deref(), Some(key), "{item}");
            assert_eq!(config.links.open, [rule(&["rs"], "vim", OpenMode::Auto)]);
        }
    }

    #[test]
    fn an_unknown_key_of_an_open_rule_keeps_the_rule() {
        let text = "[[links.open]]\nextensions = [\"rs\"]\ncommand = \"vim\"\nwhen = 1\n";
        let (config, errors, unknown) =
            Config::parse_with_unknown_keys(text, &Config::default(), Path::new("config.toml"));
        assert_eq!(config.links.open.len(), 1);
        assert_eq!(errors[0].kind, ConfigErrorKind::UnknownKey);
        assert_eq!(errors[0].line, Some(4));
        assert!(unknown.is_empty());
    }

    #[test]
    fn open_that_is_not_a_list_keeps_the_previous_rules() {
        let mut previous = Config::default();
        previous.links.open = vec![rule(&["rs"], "vim", OpenMode::Pane)];
        let (config, errors) =
            Config::parse("[links]\nopen = 1\n", &previous, Path::new("config.toml"));
        assert_eq!(errors.len(), 1);
        assert_eq!(config.links, previous.links);
    }

    #[test]
    fn theme_unlocked_keeps_hidden_themes_and_drops_unknown_names_silently() {
        let (config, errors) = parse("[theme]\nunlocked = [\"phosphor-crt\", \"nonexistent\"]\n");
        assert_eq!(errors, Vec::new());
        assert_eq!(config.theme.unlocked, ["phosphor-crt"]);
    }

    #[test]
    fn theme_unlocked_is_not_documented_in_the_default_file() {
        assert!(!DEFAULT_CONFIG.contains("unlocked"));
    }

    #[test]
    fn every_key_is_read() {
        let text = r#"
language = "fr"

[font]
family = "JetBrains Mono"
size = 11.5
ligatures = false
features = "ss01 -calt cv05=2"

[window]
startup_mode = "remember"
width = 1200
height = 800
padding = 4
background_opacity = 0.8
progress = false
startup = "layout"
on_close = "keep"
remote_control = false

[scrollback]
lines = 5000

[cursor]
shape = "beam"
blinking = true

[keyboard]
ime = false

[selection]
word_separators = " ,"

[tabs]
position = "left"

[theme]
name = "gruvbox-dark"
light = "graphene-day"
dark = "graphene-night"

[updates]
check = false
interval = "2d"
whats_new = false

[notifications]
program = false
command_finished = false
command_threshold = 30
bell = true

[notifications.rate_limit]
per_second = 0.2
burst_count = 3

[quick_terminal]
enabled = true
hotkey = "Ctrl+`"
edge = "left"
size = 60
screen = "HDMI-1"
animation_ms = 0
hide_on_focus_loss = false
autostart = true

[help]
tips = false

[snippets]
project = false
folders = ["~/snippets", "/opt/team"]

[effects]
cursor = "glide"
window = "shaders/vhs.wgsl"
window_scope = "interface"
animated = true
reduced_motion = true

[ssh]
integration = "ask"

[ssh.hosts]
"deploy@prod" = "ephemeral"

[hints]
patterns = [{ name = "ticket", regex = "[A-Z]+-[0-9]+" }]

[layouts]
default = "dev"

[links]
file_paths = false
open = [{ extensions = ["md"], command = "nvim {file}", mode = "pane" }]

[profiles]
default = "work"

[ai]
enabled = true
provider = "claude"
[ai.providers.claude]
type = "claude-code"

[[profiles.rules]]
profile = "danger"
when = 'user == "root"'
"#;
        let (config, errors) = parse(text);
        assert_eq!(errors, Vec::new());
        assert_eq!(
            config,
            Config {
                language: Language::Fr,
                font: FontConfig {
                    family: Some("JetBrains Mono".to_owned()),
                    size: 11.5,
                    ligatures: false,
                    features: FontFeatureList(vec![
                        (FeatureTag::new(b"ss01"), 1),
                        (FeatureTag::new(b"calt"), 0),
                        (FeatureTag::new(b"cv05"), 2),
                    ]),
                },
                window: WindowConfig {
                    startup_mode: StartupMode::Remember,
                    width: 1200,
                    height: 800,
                    padding: 4.0,
                    background_opacity: 0.8,
                    progress: false,
                    startup: WindowStartup::Layout,
                    on_close: OnClose::Keep,
                    remote_control: false,
                },
                scrollback_lines: 5000,
                cursor: CursorConfig {
                    shape: CursorShape::Beam,
                    blinking: true,
                },
                keyboard: KeyboardConfig {
                    ime: false,
                    ..Config::default().keyboard
                },
                word_separators: " ,".to_owned(),
                tab_position: TabPosition::Left,
                theme: ThemeConfig {
                    name: "gruvbox-dark".to_owned(),
                    light: Some("graphene-day".to_owned()),
                    dark: Some("graphene-night".to_owned()),
                    unlocked: Vec::new(),
                },
                keybindings: BTreeMap::new(),
                modes: ModeTables::new(),
                updates: UpdatesConfig {
                    check: false,
                    interval: UpdateInterval::Days2,
                    whats_new: false,
                },
                notifications: NotificationsConfig {
                    program: false,
                    command_finished: false,
                    command_threshold: 30,
                    bell: true,
                    rate_limit: RateLimit {
                        per_second: 0.2,
                        burst_count: 3,
                    },
                },
                quick_terminal: QuickTerminalConfig {
                    enabled: true,
                    hotkey: "Ctrl+`".to_owned(),
                    edge: QuickTerminalEdge::Left,
                    size: 60,
                    screen: QuickTerminalScreen::Named("HDMI-1".to_owned()),
                    animation_ms: 0,
                    hide_on_focus_loss: false,
                    autostart: true,
                },
                ai: AiConfig {
                    enabled: true,
                    provider: Some("claude".to_owned()),
                    providers: BTreeMap::from([(
                        "claude".to_owned(),
                        AiProvider {
                            kind: ai::AiProviderType::ClaudeCode,
                            model: None,
                            base_url: None,
                            api_key_env: None,
                            auth: None,
                            headers: BTreeMap::new(),
                            secret_headers: Default::default(),
                            command: None,
                            preview: AiPreview::Auto,
                            models: Vec::new(),
                        },
                    )]),
                },
                help: HelpConfig { tips: false },
                snippets: SnippetsConfig {
                    project: false,
                    folders: vec![PathBuf::from("~/snippets"), PathBuf::from("/opt/team")],
                },
                effects: EffectsConfig {
                    cursor: EffectSource::Builtin(BuiltinEffect::Glide),
                    window: EffectSource::File(PathBuf::from("shaders/vhs.wgsl")),
                    window_scope: WindowScope::Interface,
                    animated: true,
                    reduced_motion: true,
                },
                links: LinksConfig {
                    file_paths: false,
                    open: vec![OpenRule {
                        extensions: vec!["md".to_owned()],
                        command: "nvim {file}".to_owned(),
                        mode: OpenMode::Pane,
                    }],
                },
                profiles: ProfilesConfig {
                    default: Some("work".to_owned()),
                    rules: vec![rules::Rule::new(
                        "danger".to_owned(),
                        "user == \"root\"".to_owned(),
                    )],
                },
                triggers: Vec::new(),
                layouts: LayoutsConfig {
                    default: Some("dev".to_owned()),
                },
                ssh: SshConfig {
                    integration: SshMode::Ask,
                    hosts: BTreeMap::from([("deploy@prod".to_owned(), SshMode::Ephemeral)]),
                },
                hints: HintsConfig {
                    patterns: vec![hint_pattern("ticket", "[A-Z]+-[0-9]+")],
                },
            }
        );
    }

    #[test]
    fn effects_are_off_by_default() {
        let effects = Config::default().effects;
        assert_eq!(effects.cursor, EffectSource::Off);
        assert_eq!(effects.window, EffectSource::Off);
        assert_eq!(effects.window_scope, WindowScope::Terminal);
        assert!(!effects.animated);
        assert!(!effects.reduced_motion);
    }

    #[test]
    fn effect_names_and_shader_paths_are_read() {
        for (name, effect) in EffectSource::CURSOR_VALUES {
            let (config, errors) = parse(&format!("[effects]\ncursor = \"{name}\""));
            assert_eq!((config.effects.cursor, errors), (effect, vec![]), "{name}");
        }
        for (name, effect) in EffectSource::WINDOW_VALUES {
            let (config, errors) = parse(&format!("[effects]\nwindow = \"{name}\""));
            assert_eq!((config.effects.window, errors), (effect, vec![]), "{name}");
        }
        for (name, scope) in WindowScope::VALUES {
            let (config, errors) = parse(&format!("[effects]\nwindow_scope = \"{name}\""));
            assert_eq!(
                (config.effects.window_scope, errors),
                (scope, vec![]),
                "{name}"
            );
        }
        let (config, errors) = parse("[effects]\ncursor = \"~/fx/glow.wgsl\"");
        assert!(errors.is_empty());
        assert_eq!(
            config.effects.cursor,
            EffectSource::File(PathBuf::from("~/fx/glow.wgsl"))
        );
    }

    #[test]
    fn an_unknown_effect_is_an_error_and_turns_the_slot_off() {
        let mut previous = Config::default();
        previous.effects.cursor = EffectSource::Builtin(BuiltinEffect::Glide);
        previous.effects.window = EffectSource::Builtin(BuiltinEffect::Crt);
        // An effect of the other slot, a wrong extension and a bare extension are unknown.
        for (key, value, expected) in [
            ("cursor", "crt", "\"fade\""),
            ("cursor", "glow.glsl", "\"glide\""),
            ("window", "glide", "\"crt\""),
            ("window", ".wgsl", "\"crt\""),
        ] {
            let text = format!("[effects]\n{key} = \"{value}\"");
            let (config, errors) = Config::parse(&text, &previous, &file());
            let slot = match key {
                "cursor" => config.effects.cursor,
                _ => config.effects.window,
            };
            assert_eq!(slot, EffectSource::Off, "{value}");
            assert_eq!(errors.len(), 1, "{value}");
            assert_eq!(errors[0].key, Some(format!("effects.{key}")));
            let message = errors[0].message(Lang::EnUs);
            assert!(message.contains(value), "{message}");
            assert!(message.contains(expected), "{message}");
        }
    }

    #[test]
    fn invalid_effects_values_keep_the_previous_ones() {
        let mut previous = Config::default();
        previous.effects.cursor = EffectSource::Builtin(BuiltinEffect::Fade);
        previous.effects.window_scope = WindowScope::Window;
        previous.effects.animated = true;
        let (config, errors) = Config::parse(
            "[effects]\ncursor = 3\nwindow_scope = \"screen\"\nanimated = \"yes\"\n",
            &previous,
            &file(),
        );
        assert_eq!(config.effects, previous.effects);
        assert_eq!(errors.len(), 3);
    }

    #[test]
    fn snippets_defaults() {
        let snippets = Config::default().snippets;
        assert!(snippets.project);
        assert!(snippets.folders.is_empty());
    }

    #[test]
    fn empty_snippet_folders_are_dropped() {
        let (config, errors) = parse("[snippets]\nfolders = [\"\", \"/a\"]\n");
        assert!(errors.is_empty());
        assert_eq!(config.snippets.folders, [PathBuf::from("/a")]);
    }

    #[test]
    fn invalid_snippet_folders_keep_the_previous_value() {
        let mut previous = Config::default();
        previous.snippets.folders = vec![PathBuf::from("/a")];
        let (config, errors) = Config::parse("[snippets]\nfolders = 3\n", &previous, &file());
        assert_eq!(config.snippets.folders, [PathBuf::from("/a")]);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].key.as_deref(), Some("snippets.folders"));
    }

    #[test]
    fn quick_terminal_defaults() {
        let quick = Config::default().quick_terminal;
        assert!(!quick.enabled);
        assert_eq!(quick.hotkey, "");
        assert_eq!(quick.edge, QuickTerminalEdge::Top);
        assert_eq!(quick.size, 40);
        assert_eq!(quick.screen, QuickTerminalScreen::Active);
        assert_eq!(quick.animation_ms, 150);
        assert!(quick.hide_on_focus_loss);
        assert!(!quick.autostart);
    }

    #[test]
    fn quick_terminal_enabled_is_read() {
        let (config, errors) = parse("[quick_terminal]\nenabled = true\n");
        assert!(errors.is_empty());
        assert!(config.quick_terminal.enabled);
    }

    #[test]
    fn invalid_quick_terminal_enabled_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.quick_terminal.enabled = true;
        let (config, errors) =
            Config::parse("[quick_terminal]\nenabled = \"yes\"\n", &previous, &file());
        assert!(config.quick_terminal.enabled);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].key.as_deref(), Some("quick_terminal.enabled"));
    }

    #[test]
    fn quick_terminal_autostart_is_read() {
        let (config, errors) = parse("[quick_terminal]\nautostart = true\n");
        assert!(errors.is_empty());
        assert!(config.quick_terminal.autostart);
    }

    #[test]
    fn invalid_quick_terminal_autostart_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.quick_terminal.autostart = true;
        let (config, errors) = Config::parse(
            "[quick_terminal]\nautostart = \"yes\"\n",
            &previous,
            &file(),
        );
        assert!(config.quick_terminal.autostart);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].key.as_deref(), Some("quick_terminal.autostart"));
    }

    #[test]
    fn quick_terminal_edges_and_screens_are_read() {
        for (name, edge) in QuickTerminalEdge::VALUES {
            let (config, errors) = parse(&format!("[quick_terminal]\nedge = \"{name}\""));
            assert_eq!(
                (config.quick_terminal.edge, errors),
                (edge, vec![]),
                "{name}"
            );
        }
        for (name, screen) in [
            ("active", QuickTerminalScreen::Active),
            ("primary", QuickTerminalScreen::Primary),
            ("DP-2", QuickTerminalScreen::Named("DP-2".to_owned())),
        ] {
            let (config, errors) = parse(&format!("[quick_terminal]\nscreen = \"{name}\""));
            assert_eq!(
                (config.quick_terminal.screen.clone(), errors),
                (screen, vec![]),
                "{name}"
            );
            assert_eq!(config.quick_terminal.screen.to_string(), name);
        }
    }

    #[test]
    fn quick_terminal_size_is_clamped_to_its_bounds() {
        for (value, expected) in [(10, 10), (100, 100), (5, 10), (0, 10), (150, 100)] {
            let (config, errors) = parse(&format!("[quick_terminal]\nsize = {value}\n"));
            assert_eq!(config.quick_terminal.size, expected, "{value}");
            let clamped = value != expected;
            assert_eq!(errors.len(), usize::from(clamped), "{value}");
            if clamped {
                assert_eq!(errors[0].kind, ConfigErrorKind::InvalidValue);
                assert_eq!(errors[0].key.as_deref(), Some("quick_terminal.size"));
            }
        }
    }

    #[test]
    fn quick_terminal_animation_is_capped() {
        let (config, errors) = parse("[quick_terminal]\nanimation_ms = 1000\n");
        assert_eq!((config.quick_terminal.animation_ms, errors), (1000, vec![]));
        let (config, errors) = parse("[quick_terminal]\nanimation_ms = 5000\n");
        assert_eq!(config.quick_terminal.animation_ms, 1000);
        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].key.as_deref(),
            Some("quick_terminal.animation_ms")
        );
    }

    #[test]
    fn invalid_quick_terminal_values_keep_the_previous_ones() {
        let mut previous = Config::default();
        previous.quick_terminal.edge = QuickTerminalEdge::Bottom;
        previous.quick_terminal.screen = QuickTerminalScreen::Primary;
        previous.quick_terminal.hotkey = "Ctrl+F12".to_owned();
        previous.quick_terminal.animation_ms = 300;
        for (key, value) in [
            ("edge", "\"middle\""),
            ("screen", "\"\""),
            ("screen", "3"),
            ("hotkey", "\"Hyper+X\""),
            ("hotkey", "\"Ctrl+NoSuchKey\""),
            ("animation_ms", "-1"),
        ] {
            let text = format!("[quick_terminal]\n{key} = {value}\n");
            let (config, errors) = Config::parse(&text, &previous, &file());
            let (quick, before) = (&config.quick_terminal, &previous.quick_terminal);
            let kept = match key {
                "edge" => quick.edge == before.edge,
                "screen" => quick.screen == before.screen,
                "hotkey" => quick.hotkey == before.hotkey,
                _ => quick.animation_ms == before.animation_ms,
            };
            assert!(kept, "{key} = {value}: {quick:?}");
            assert_eq!(errors.len(), 1, "{key} = {value}");
            assert_eq!(
                errors[0].kind,
                ConfigErrorKind::InvalidValue,
                "{key} = {value}"
            );
            let path = format!("quick_terminal.{key}");
            assert_eq!(
                errors[0].key.as_deref(),
                Some(path.as_str()),
                "{key} = {value}"
            );
        }
    }

    #[test]
    fn empty_quick_terminal_hotkey_is_accepted() {
        let mut previous = Config::default();
        previous.quick_terminal.hotkey = "Ctrl+F12".to_owned();
        let (config, errors) =
            Config::parse("[quick_terminal]\nhotkey = \"\"\n", &previous, &file());
        assert_eq!(
            (config.quick_terminal.hotkey.as_str(), errors),
            ("", vec![])
        );
    }

    #[test]
    fn invalid_command_threshold_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.notifications.command_threshold = 42;
        for value in ["0", "-5", "1.5", "\"ten\""] {
            let text = format!("[notifications]\ncommand_threshold = {value}\n");
            let (config, errors) = Config::parse(&text, &previous, &file());
            assert_eq!(config.notifications.command_threshold, 42, "{value}");
            assert_eq!(errors.len(), 1, "{value}");
            assert_eq!(errors[0].kind, ConfigErrorKind::InvalidValue, "{value}");
            assert_eq!(
                errors[0].key.as_deref(),
                Some("notifications.command_threshold"),
                "{value}"
            );
        }
    }

    #[test]
    fn command_threshold_of_one_second_is_accepted() {
        let (config, errors) = parse("[notifications]\ncommand_threshold = 1\n");
        assert_eq!(errors, Vec::new());
        assert_eq!(config.notifications.command_threshold, 1);
    }

    #[test]
    fn notifications_must_be_a_table() {
        let (config, errors) = parse("notifications = true\n");
        assert_eq!(config.notifications, Config::default().notifications);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, ConfigErrorKind::InvalidValue);
    }

    #[test]
    fn rate_limit_accepts_a_whole_rate_and_no_limit() {
        for (value, per_second) in [("2", 2.0), ("0", 0.0), ("0.25", 0.25)] {
            let (config, errors) = parse(&format!(
                "[notifications]\nrate_limit.per_second = {value}\n"
            ));
            assert_eq!(errors, Vec::new(), "{value}");
            let limit = config.notifications.rate_limit;
            assert_eq!((limit.per_second, limit.burst_count), (per_second, 5));
        }
    }

    #[test]
    fn invalid_rate_limit_values_keep_the_previous_ones() {
        let mut previous = Config::default();
        previous.notifications.rate_limit = RateLimit {
            per_second: 4.0,
            burst_count: 7,
        };
        for (key, value) in [
            ("per_second", "-1"),
            ("per_second", "nan"),
            ("per_second", "inf"),
            ("per_second", "\"fast\""),
            ("burst_count", "0"),
            ("burst_count", "-1"),
            ("burst_count", "1.5"),
        ] {
            // The other key is valid, and still read.
            let (other, expected) = if key == "per_second" {
                ("burst_count", (4.0, 2))
            } else {
                ("per_second", (2.0, 7))
            };
            let text = format!("[notifications.rate_limit]\n{key} = {value}\n{other} = 2\n");
            let (config, errors) = Config::parse(&text, &previous, &file());
            let limit = config.notifications.rate_limit;
            assert_eq!((limit.per_second, limit.burst_count), expected, "{text}");
            let path = format!("notifications.rate_limit.{key}");
            assert_eq!(
                keys(&errors),
                vec![(Some(path.as_str()), ConfigErrorKind::InvalidValue)],
                "{text}"
            );
            assert_eq!(errors[0].line, Some(2), "{text}");
        }
    }

    #[test]
    fn rate_limit_must_be_a_table() {
        let mut previous = Config::default();
        previous.notifications.rate_limit.burst_count = 7;
        let text = "[notifications]\nrate_limit = 3\nbell = true\n";
        let (config, errors) = Config::parse(text, &previous, &file());
        assert_eq!(config.notifications.rate_limit.burst_count, 7);
        assert!(config.notifications.bell);
        assert_eq!(
            keys(&errors),
            vec![(
                Some("notifications.rate_limit"),
                ConfigErrorKind::InvalidValue
            )]
        );
    }

    #[test]
    fn unknown_rate_limit_key_is_reported_with_its_path() {
        let (config, errors) = parse("[notifications.rate_limit]\nburst_count = 2\nx = 1\n");
        assert_eq!(config.notifications.rate_limit.burst_count, 2);
        assert_eq!(
            keys(&errors),
            vec![(
                Some("notifications.rate_limit.x"),
                ConfigErrorKind::UnknownKey
            )]
        );
    }

    #[test]
    fn empty_font_family_is_the_system_font() {
        let (config, errors) = parse("[font]\nfamily = \"\"\n");
        assert!(errors.is_empty());
        assert_eq!(config.font.family, None);
    }

    fn features(text: &str) -> Vec<(String, u32)> {
        FontFeatureList::parse(text)
            .unwrap()
            .0
            .into_iter()
            .map(|(tag, value)| (String::from_utf8_lossy(tag.as_bytes()).into_owned(), value))
            .collect()
    }

    #[test]
    fn font_features_accept_every_syntax_and_separator() {
        assert_eq!(
            features("ss01 +zero,-calt  cv05=2,,"),
            [
                ("ss01".to_owned(), 1),
                ("zero".to_owned(), 1),
                ("calt".to_owned(), 0),
                ("cv05".to_owned(), 2),
            ]
        );
        assert_eq!(features(""), []);
        assert_eq!(features(" , "), []);
    }

    #[test]
    fn last_occurrence_of_a_font_feature_wins() {
        assert_eq!(
            features("calt ss01 -calt"),
            [("ss01".to_owned(), 1), ("calt".to_owned(), 0)]
        );
    }

    #[test]
    fn invalid_font_feature_is_named_in_the_error() {
        for item in ["ss1", "ss012", "+ss01=2", "cv05=x", "cv05=-1", "zéro", "-"] {
            let error = FontFeatureList::parse(&format!("ss01 {item}")).unwrap_err();
            assert_eq!(error, ValueError::InvalidFeature(item.to_owned()), "{item}");
        }
    }

    #[test]
    fn font_features_display_parses_back_to_the_same_list() {
        let list = FontFeatureList::parse("+ss01, -calt cv05=2 zero=1").unwrap();
        assert_eq!(list.to_string(), "ss01 -calt cv05=2 zero");
        assert_eq!(FontFeatureList::parse(&list.to_string()), Ok(list));
    }

    #[test]
    fn font_features_convert_to_cosmic_text_features() {
        let list = FontFeatureList::parse("ss01 -calt").unwrap();
        let features = list.font_features().features;
        assert_eq!(features.len(), 2);
        assert_eq!(
            (features[0].tag, features[0].value),
            (FeatureTag::new(b"ss01"), 1)
        );
        assert_eq!(
            (features[1].tag, features[1].value),
            (FeatureTag::new(b"calt"), 0)
        );
    }

    #[test]
    fn invalid_font_features_keep_the_previous_value() {
        let mut previous = Config::default();
        previous.font.features = FontFeatureList::parse("ss01").unwrap();
        let (config, errors) =
            Config::parse("[font]\nfeatures = \"zero bad\"\n", &previous, &file());
        assert_eq!(config.font.features, previous.font.features);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, ConfigErrorKind::InvalidValue);
        assert_eq!(errors[0].key.as_deref(), Some("font.features"));
        assert!(
            errors[0].message(Lang::EnUs).contains("\"bad\""),
            "{}",
            errors[0].message(Lang::EnUs)
        );
    }

    #[test]
    fn invalid_ligatures_keep_the_previous_value() {
        let mut previous = Config::default();
        previous.font.ligatures = false;
        let (config, errors) = Config::parse("[font]\nligatures = \"no\"\n", &previous, &file());
        assert!(!config.font.ligatures);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].key.as_deref(), Some("font.ligatures"));
    }

    #[test]
    fn window_progress_defaults_to_true() {
        let (config, errors) = parse("");
        assert!(errors.is_empty());
        assert!(config.window.progress);
        let (config, errors) = parse("[window]\nprogress = false\n");
        assert!(errors.is_empty());
        assert!(!config.window.progress);
    }

    #[test]
    fn window_startup_defaults_to_fresh_and_reads_every_mode() {
        let (config, errors) = parse("");
        assert!(errors.is_empty());
        assert_eq!(config.window.startup, WindowStartup::Fresh);
        assert_eq!(config.layouts.default, None);
        for (name, mode) in WindowStartup::VALUES {
            let (config, errors) = parse(&format!("[window]\nstartup = \"{name}\"\n"));
            assert!(errors.is_empty(), "{name}");
            assert_eq!(config.window.startup, mode);
        }
    }

    #[test]
    fn invalid_window_startup_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.window.startup = WindowStartup::Session;
        let (config, errors) = Config::parse("[window]\nstartup = \"never\"\n", &previous, &file());
        assert_eq!(config.window.startup, WindowStartup::Session);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].key.as_deref(), Some("window.startup"));
    }

    #[test]
    fn invalid_window_progress_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.window.progress = false;
        let (config, errors) = Config::parse("[window]\nprogress = 1\n", &previous, &file());
        assert!(!config.window.progress);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].key.as_deref(), Some("window.progress"));
    }

    #[test]
    fn missing_key_takes_the_default_not_the_previous_value() {
        let mut previous = Config::default();
        previous.font.size = 20.0;
        let (config, errors) = Config::parse("[window]\npadding = 2\n", &previous, &file());
        assert!(errors.is_empty());
        assert_eq!(config.font.size, DEFAULT_FONT_SIZE);
        assert_eq!(config.window.padding, 2.0);
    }

    #[test]
    fn unknown_keys_are_reported_with_their_line() {
        let (config, errors) = parse("colour = 1\n\n[font]\nsise = 12\nsize = 12\n[nope]\n");
        assert_eq!(config.font.size, 12.0);
        let messages: Vec<_> = errors.iter().map(|e| e.message(Lang::EnUs)).collect();
        let lines: Vec<_> = errors
            .iter()
            .zip(&messages)
            .map(|(e, message)| (e.line, message.as_str()))
            .collect();
        assert_eq!(
            lines,
            vec![
                (Some(1), "unknown key `colour`"),
                (Some(4), "unknown key `font.sise`"),
                (Some(6), "unknown key `nope`"),
            ]
        );
    }

    #[test]
    fn startup_mode_is_read() {
        for (name, mode) in [
            ("default", StartupMode::Default),
            ("maximized", StartupMode::Maximized),
            ("remember", StartupMode::Remember),
        ] {
            let text = format!("[window]\nstartup_mode = \"{name}\"\n");
            let (config, errors) = parse(&text);
            assert!(errors.is_empty());
            assert_eq!(config.window.startup_mode, mode);
        }
    }

    #[test]
    fn on_close_is_read() {
        for (name, choice) in OnClose::VALUES {
            let text = format!("[window]\non_close = \"{name}\"\n");
            let (config, errors) = parse(&text);
            assert!(errors.is_empty(), "{errors:?}");
            assert_eq!(config.window.on_close, choice);
        }
        assert_eq!(Config::default().window.on_close, OnClose::Ask);
    }

    #[test]
    fn unknown_on_close_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.window.on_close = OnClose::Stop;
        let text = "[window]\non_close = \"never\"\n";
        let (config, errors) = Config::parse(text, &previous, &file());
        assert_eq!(config.window.on_close, OnClose::Stop);
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn unknown_startup_mode_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.window.startup_mode = StartupMode::Maximized;
        let text = "[window]\nstartup_mode = \"fullscreen\"\n";
        let (config, errors) = Config::parse(text, &previous, &file());
        assert_eq!(config.window.startup_mode, StartupMode::Maximized);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, Some(2));
        assert!(
            errors[0]
                .message(Lang::EnUs)
                .starts_with("invalid value for `window.startup_mode`")
        );
    }

    #[test]
    fn invalid_value_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.cursor.shape = CursorShape::Underline;
        previous.window.width = 700;
        let text = "[window]\nwidth = -3\nheight = 500\n\n[cursor]\nshape = \"triangle\"\n";
        let (config, errors) = Config::parse(text, &previous, &file());
        assert_eq!(config.window.width, 700);
        assert_eq!(config.window.height, 500);
        assert_eq!(config.cursor.shape, CursorShape::Underline);
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].line, Some(2));
        assert!(
            errors[0]
                .message(Lang::EnUs)
                .starts_with("invalid value for `window.width`")
        );
        assert_eq!(errors[1].line, Some(6));
        assert!(
            errors[1]
                .message(Lang::EnUs)
                .starts_with("invalid value for `cursor.shape`")
        );
        assert_eq!(errors[1].file, file());
    }

    #[test]
    fn wrong_type_is_an_invalid_value() {
        let (config, errors) =
            parse("[cursor]\nblinking = \"yes\"\n[selection]\nword_separators = 3\n");
        assert_eq!(config, Config::default());
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn keyboard_ime_is_on_by_default() {
        assert!(Config::default().keyboard.ime);
        let (config, errors) = parse("[keyboard]\n");
        assert_eq!(errors, Vec::new());
        assert!(config.keyboard.ime);
    }

    #[test]
    fn keyboard_ime_is_read() {
        let (config, errors) = parse("[keyboard]\nime = false\n");
        assert_eq!(errors, Vec::new());
        assert!(!config.keyboard.ime);
    }

    #[test]
    fn keyboard_ime_that_is_not_a_bool_is_an_error() {
        let (config, errors) = parse("[keyboard]\nime = \"no\"\n");
        assert!(config.keyboard.ime);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, Some(2));
        assert!(
            errors[0]
                .message(Lang::EnUs)
                .starts_with("invalid value for `keyboard.ime`")
        );
    }

    #[test]
    fn help_tips_are_on_by_default() {
        assert!(Config::default().help.tips);
        let (config, errors) = parse("[help]\n");
        assert_eq!(errors, Vec::new());
        assert!(config.help.tips);
    }

    #[test]
    fn help_tips_are_read() {
        let (config, errors) = parse("[help]\ntips = false\n");
        assert_eq!(errors, Vec::new());
        assert!(!config.help.tips);
    }

    #[test]
    fn help_tips_that_are_not_a_bool_keep_the_previous_value() {
        let mut previous = Config::default();
        previous.help.tips = false;
        let (config, errors) = Config::parse("[help]\ntips = \"no\"\n", &previous, &file());
        assert!(!config.help.tips);
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0]
                .message(Lang::EnUs)
                .starts_with("invalid value for `help.tips`")
        );
    }

    #[test]
    fn section_that_is_not_a_table_is_an_error() {
        let (config, errors) = parse("font = 12\n");
        assert_eq!(config, Config::default());
        assert_eq!(errors[0].line, Some(1));
        assert_eq!(errors[0].message(Lang::EnUs), "`font` must be a table");
    }

    fn keys(errors: &[ConfigError]) -> Vec<(Option<&str>, ConfigErrorKind)> {
        errors
            .iter()
            .map(|error| (error.key.as_deref(), error.kind))
            .collect()
    }

    #[test]
    fn invalid_value_error_carries_its_key_path() {
        let (_, errors) = parse("[window]\nwidth = 0\n");
        assert_eq!(
            keys(&errors),
            vec![(Some("window.width"), ConfigErrorKind::InvalidValue)]
        );
    }

    #[test]
    fn clamped_value_error_carries_its_key_path() {
        let (_, errors) = parse("[font]\nsize = 200\n");
        assert_eq!(
            keys(&errors),
            vec![(Some("font.size"), ConfigErrorKind::InvalidValue)]
        );
    }

    #[test]
    fn unknown_keys_carry_their_key_path() {
        let (_, errors) = parse("colour = 1\n[font]\nsise = 12\n[nope]\n");
        assert_eq!(
            keys(&errors),
            vec![
                (Some("colour"), ConfigErrorKind::UnknownKey),
                (Some("font.sise"), ConfigErrorKind::UnknownKey),
                (Some("nope"), ConfigErrorKind::UnknownKey),
            ]
        );
    }

    #[test]
    fn unknown_key_of_a_nested_section_carries_an_unquoted_path() {
        let mut reader = Reader {
            text: "",
            file: &file(),
            errors: Vec::new(),
            unknown_keys: Vec::new(),
        };
        reader.unknown_key(Some("a.b"), "key", false, None);
        assert_eq!(
            keys(&reader.errors),
            vec![(Some("a.b.key"), ConfigErrorKind::UnknownKey)]
        );
        assert_eq!(reader.unknown_keys[0].section.as_deref(), Some("a.b"));
        assert_eq!(reader.unknown_keys[0].path, "a.b.key");
    }

    #[test]
    fn keybinding_error_carries_a_quoted_key_path() {
        let (_, errors, _) = parse_keybindings("[keybindings]\n\"Ctrl+Q\" = \"not_an_action\"\n");
        assert_eq!(
            keys(&errors),
            vec![(
                Some("keybindings.\"Ctrl+Q\""),
                ConfigErrorKind::InvalidValue
            )]
        );
        // The banner text keeps the unquoted path.
        assert_eq!(
            errors[0].text(Lang::EnUs),
            "keybindings.toml:2: invalid value for `keybindings.Ctrl+Q`: unknown action \"not_an_action\""
        );
    }

    #[test]
    fn section_that_is_not_a_table_carries_its_key_path() {
        let (_, errors) = parse("font = 1\n");
        assert_eq!(
            keys(&errors),
            vec![(Some("font"), ConfigErrorKind::InvalidValue)]
        );
    }

    #[test]
    fn syntax_error_has_no_key_path() {
        let (_, errors) = parse("[font]\nsize = 12\nfamily = \n");
        assert_eq!(keys(&errors), vec![(None, ConfigErrorKind::Syntax)]);
    }

    #[test]
    fn read_error_has_no_key_path() {
        let error = ConfigError::read(file(), ConfigMsg::CannotRead("denied".into()));
        assert_eq!(
            (error.key.as_deref(), error.kind),
            (None, ConfigErrorKind::Read)
        );
        assert_eq!(
            error.text(Lang::EnUs),
            "config.toml: cannot read the file: denied"
        );
    }

    #[test]
    fn key_path_quotes_segments_that_are_not_bare_keys() {
        assert_eq!(key_path(&["font", "size"]), "font.size");
        assert_eq!(
            key_path(&["keybindings", "Ctrl+X"]),
            "keybindings.\"Ctrl+X\""
        );
        assert_eq!(key_path(&["a", "b c", ""]), "a.\"b c\".\"\"");
        assert_eq!(key_path(&["k", "q\"u\\o"]), "k.\"q\\\"u\\\\o\"");
    }

    #[test]
    fn syntax_error_keeps_the_whole_previous_config() {
        let mut previous = Config::default();
        previous.font.size = 18.0;
        let (config, errors) = Config::parse("[font]\nsize = 12\nfamily = \n", &previous, &file());
        assert_eq!(config, previous);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, Some(3));
    }

    #[test]
    fn font_size_is_clamped() {
        let (config, errors) = parse("[font]\nsize = 200\n");
        assert_eq!(config.font.size, MAX_FONT_SIZE);
        assert_eq!(errors.len(), 1);
        let (config, _) = parse("[font]\nsize = 1\n");
        assert_eq!(config.font.size, MIN_FONT_SIZE);
    }

    #[test]
    fn background_opacity_is_clamped() {
        let (config, errors) = parse("[window]\nbackground_opacity = 1.5\n");
        assert_eq!(config.window.background_opacity, 1.0);
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0]
                .message(Lang::EnUs)
                .contains("1.5 is out of 0 to 1, using 1")
        );
        let (config, errors) = parse("[window]\nbackground_opacity = -0.5\n");
        assert_eq!(config.window.background_opacity, 0.0);
        assert_eq!(errors.len(), 1);
        let (config, errors) = parse("[window]\nbackground_opacity = 0\n");
        assert_eq!(config.window.background_opacity, 0.0);
        assert!(errors.is_empty());
    }

    #[test]
    fn errors_are_written_in_the_language_asked_with_its_numbers() {
        let (_, errors) =
            parse("[scrollback]\nlines = 250000\n[window]\nbackground_opacity = 0.9\nwidth = 0\n");
        let texts = |lang| errors.iter().map(|e| e.text(lang)).collect::<Vec<_>>();
        assert_eq!(
            texts(Lang::EnUs),
            [
                "config.toml:2: `scrollback.lines`: 250,000 is above the maximum, using 100,000",
                "config.toml:5: invalid value for `window.width`: must be greater than 0",
            ]
        );
        assert_eq!(
            texts(Lang::Fr),
            [
                "config.toml:2: `scrollback.lines` : 250\u{202f}000 dépasse le maximum, 100\u{202f}000 est utilisé",
                "config.toml:5: valeur invalide pour `window.width` : doit être supérieur à 0",
            ]
        );
        // A value of the file keeps the digits it is written with.
        let (_, errors) = parse("[font]\nsize = 0.9\n");
        assert_eq!(
            errors[0].message(Lang::EnUs),
            "`font.size`: 0.9 is out of 6 to 72, using 6"
        );
    }

    #[test]
    fn non_finite_background_opacity_keeps_the_previous_value() {
        let mut previous = Config::default();
        previous.window.background_opacity = 0.7;
        for value in ["nan", "inf"] {
            let text = format!("[window]\nbackground_opacity = {value}\n");
            let (config, errors) = Config::parse(&text, &previous, &file());
            assert_eq!(config.window.background_opacity, 0.7);
            assert_eq!(errors.len(), 1);
            assert!(
                errors[0].message(Lang::EnUs).contains("not a number"),
                "{}",
                errors[0].message(Lang::EnUs)
            );
        }
    }

    #[test]
    fn scrollback_is_capped() {
        let (config, errors) = parse("[scrollback]\nlines = 1000000\n");
        assert_eq!(config.scrollback_lines, MAX_SCROLLBACK_LINES);
        assert_eq!(errors.len(), 1);
        let (config, errors) = parse("[scrollback]\nlines = 0\n");
        assert_eq!(config.scrollback_lines, 0);
        assert!(errors.is_empty());
    }

    #[test]
    fn sizes_must_not_be_negative() {
        let (config, errors) = parse("[window]\npadding = -1\nheight = 0\n");
        assert_eq!(config.window, Config::default().window);
        assert_eq!(errors.len(), 2);
    }

    pub(super) fn previous_with_shortcut() -> Config {
        let mut previous = Config::default();
        previous
            .keybindings
            .insert("Ctrl+Q".to_owned(), "copy".to_owned());
        previous
    }

    #[test]
    fn invalid_keybinding_keeps_the_previous_action() {
        let previous = previous_with_shortcut();
        let text = "[keybindings]\n\"Ctrl+Q\" = 1\n\"Ctrl+W\" = true\n";
        let (keybindings, errors, _) =
            Config::parse_keybindings(text, &previous, &keybindings_path());
        let keybindings = keybindings.keybindings;
        assert_eq!(keybindings, previous.keybindings);
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn unknown_keybinding_keys_or_actions_are_reported() {
        let previous = previous_with_shortcut();
        let text = "[keybindings]\n\"Ctrl+Q\" = \"not_an_action\"\n\"Ctrl+PgUp\" = \"copy\"\n\"Ctrl+Alt+T\" = \"new_tab\"\n";
        let (keybindings, errors, unknown) =
            Config::parse_keybindings(text, &previous, &keybindings_path());
        let keybindings = keybindings.keybindings;
        assert_eq!(
            keybindings,
            BTreeMap::from([
                ("Ctrl+Q".to_owned(), "copy".to_owned()),
                ("Ctrl+Alt+T".to_owned(), "new_tab".to_owned()),
            ])
        );
        assert!(unknown.is_empty());
        let messages: Vec<UiText> = errors.iter().map(|e| e.text(Lang::EnUs)).collect();
        assert_eq!(
            messages,
            [
                "keybindings.toml:2: invalid value for `keybindings.Ctrl+Q`: unknown action \"not_an_action\"",
                "keybindings.toml:3: invalid value for `keybindings.Ctrl+PgUp`: unknown key \"PgUp\" in \"Ctrl+PgUp\"",
            ]
        );
    }

    #[test]
    fn keybindings_file_syntax_error_keeps_the_previous_shortcuts() {
        let previous = previous_with_shortcut();
        let (keybindings, errors, _) =
            Config::parse_keybindings("[keybindings\n", &previous, &keybindings_path());
        let keybindings = keybindings.keybindings;
        assert_eq!(keybindings, previous.keybindings);
        assert_eq!(keys(&errors), vec![(None, ConfigErrorKind::Syntax)]);
        assert_eq!(errors[0].file, keybindings_path());
    }

    #[test]
    fn keybindings_file_only_knows_the_keybindings_table() {
        let text = "language = \"fr\"\n[font]\nsize = 12\n[keybindings]\n\"F7\" = \"copy\"\n";
        let (keybindings, errors, unknown) = parse_keybindings(text);
        assert_eq!(
            keybindings,
            BTreeMap::from([("F7".to_owned(), "copy".to_owned())])
        );
        let paths: Vec<_> = unknown.iter().map(|key| key.path.as_str()).collect();
        assert_eq!(paths, ["font", "language"]);
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().all(|e| e.kind == ConfigErrorKind::UnknownKey));
    }

    #[test]
    fn keybindings_section_of_config_file_is_moved_not_read() {
        let (config, errors, unknown) = Config::parse_with_unknown_keys(
            "[keybindings]\n\"F7\" = \"copy\"\n[font]\nsize = 12\n",
            &Config::default(),
            &file(),
        );
        assert!(config.keybindings.is_empty());
        assert_eq!(config.font.size, 12.0);
        assert!(unknown.is_empty(), "prune-config must keep the shortcuts");
        assert_eq!(
            keys(&errors),
            vec![(Some("keybindings"), ConfigErrorKind::Moved)]
        );
        assert_eq!(errors[0].line, Some(1));
        assert_eq!(
            errors[0].text(Lang::EnUs),
            "config.toml:1: keyboard shortcuts moved to keybindings.toml"
        );
    }

    #[test]
    fn error_display_shows_file_name_and_line() {
        let (_, errors) = parse("\n[font]\nsise = 1\n");
        assert_eq!(
            errors[0].text(Lang::EnUs),
            "config.toml:3: unknown key `font.sise`"
        );
    }

    #[test]
    fn term_config_carries_the_terminal_settings() {
        let (config, _) = parse(
            "[scrollback]\nlines = 42\n[cursor]\nshape = \"underline\"\nblinking = true\n[selection]\nword_separators = \" \"\n",
        );
        let term = config.term_config();
        assert_eq!(term.scrolling_history, 42);
        assert_eq!(term.semantic_escape_chars, " ");
        assert_eq!(term.default_cursor_style.shape, TermCursorShape::Underline);
        assert!(term.default_cursor_style.blinking);
        assert_eq!(term.osc52, Osc52::OnlyCopy);
        assert!(term.kitty_keyboard);
    }

    #[test]
    fn every_update_interval_is_accepted() {
        for (name, interval) in UpdateInterval::VALUES {
            let (config, errors) = parse(&format!("[updates]\ninterval = \"{name}\"\n"));
            assert!(errors.is_empty(), "{name}: {errors:?}");
            assert_eq!(config.updates.interval, interval);
        }
    }

    #[test]
    fn whats_new_is_on_by_default_and_read_from_the_file() {
        assert!(Config::default().updates.whats_new);
        let (config, errors) = parse("[updates]\nwhats_new = false\n");
        assert!(errors.is_empty(), "{errors:?}");
        assert!(!config.updates.whats_new);
        let (config, errors) = parse("[updates]\ncheck = false\n");
        assert!(errors.is_empty(), "{errors:?}");
        assert!(config.updates.whats_new, "independent of `updates.check`");
    }

    #[test]
    fn invalid_update_interval_falls_back_to_auto() {
        let mut previous = Config::default();
        previous.updates.interval = UpdateInterval::Week1;
        let (config, errors) = Config::parse("[updates]\ninterval = \"5h\"\n", &previous, &file());
        assert_eq!(config.updates.interval, UpdateInterval::Auto);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, Some(2));
        assert!(
            errors[0]
                .message(Lang::EnUs)
                .starts_with("`updates.interval`: invalid value \"5h\""),
            "{}",
            errors[0].message(Lang::EnUs)
        );
    }

    #[test]
    fn keybindings_file_reads_the_mode_tables() {
        let text = "[keybindings]\n\"Ctrl+A G\" = \"switch_mode:git\"\n[modes.git]\n\"S\" = \"split_down, exit\"\n";
        let (tables, errors, unknown) =
            Config::parse_keybindings(text, &Config::default(), &keybindings_path());
        assert_eq!((errors, unknown.len()), (vec![], 0));
        assert_eq!(tables.keybindings.len(), 1);
        assert_eq!(
            tables.modes["git"],
            BTreeMap::from([("S".to_owned(), "split_down, exit".to_owned())])
        );
    }

    #[test]
    fn a_refused_entry_is_dropped_and_located() {
        let text = "[keybindings]\n\"Ctrl+Shift+T X\" = \"copy\"\n\"F7\" = \"switch_mode:nope\"\n[modes.git]\n\"A B\" = \"copy\"\n";
        let (tables, errors, _) =
            Config::parse_keybindings(text, &Config::default(), &keybindings_path());
        assert!(tables.keybindings.is_empty());
        assert!(tables.modes["git"].is_empty());
        let lines: Vec<_> = errors.iter().map(|error| error.line).collect();
        assert_eq!(lines, [Some(2), Some(3), Some(5)]);
    }

    #[test]
    fn keyboard_sequence_delays_are_read_and_capped() {
        let (config, errors) = parse("");
        assert!(errors.is_empty());
        assert_eq!(config.keyboard.sequence_timeout_ms, 5000);
        assert_eq!(config.keyboard.key_hints_delay_ms, 500);
        let (config, errors) =
            parse("[keyboard]\nsequence_timeout_ms = 0\nkey_hints_delay_ms = 20000\n");
        assert_eq!(errors.len(), 1);
        assert_eq!(config.keyboard.sequence_timeout_ms, 0);
        assert_eq!(config.keyboard.key_hints_delay_ms, MAX_KEY_HINTS_DELAY_MS);
    }

    #[test]
    fn the_quick_terminal_hotkey_refuses_a_sequence() {
        let (config, errors) = parse("[quick_terminal]\nhotkey = \"Ctrl+A V\"\n");
        assert_eq!(errors.len(), 1);
        assert_eq!(config.quick_terminal.hotkey, "");
    }
}
