use std::path::PathBuf;

use alacritty_terminal::term;
use alacritty_terminal::vte::ansi::CursorShape as TermCursorShape;
use cosmic_text::FeatureTag;

use super::*;
use crate::config::HistoryConfig;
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
        minimum_contrast: MinimumContrast::Off,
    }
}

#[test]
fn light_and_dark_pick_the_theme_by_appearance() {
    let theme = theme(Some("graphene-day"), Some("graphene-night"));
    assert!(theme.follows_appearance());
    assert_eq!(theme.active(Appearance::LIGHT), "graphene-day");
    assert_eq!(theme.active(Appearance::DARK), "graphene-night");
}

#[test]
fn high_contrast_picks_the_built_in_contrast_theme_of_the_scheme() {
    let following = theme(Some("graphene-day"), Some("graphene-night"));
    let high = |appearance| Appearance {
        high_contrast: true,
        ..appearance
    };
    assert_eq!(
        following.active(high(Appearance::LIGHT)),
        "graphene-contrast-light"
    );
    assert_eq!(
        following.active(high(Appearance::DARK)),
        "graphene-contrast-dark"
    );
    // The key written by a picked theme stays that of the scheme.
    assert_eq!(
        following.active_key(high(Appearance::LIGHT)),
        &["theme", "light"]
    );
    for theme in [
        theme(None, None),
        theme(Some("graphene-day"), None),
        theme(None, Some("graphene-night")),
    ] {
        assert_eq!(theme.active(high(Appearance::DARK)), "gruvbox-dark");
    }
}

#[test]
fn without_both_light_and_dark_the_name_is_used() {
    for theme in [
        theme(None, None),
        theme(Some("graphene-day"), None),
        theme(None, Some("graphene-night")),
    ] {
        assert!(!theme.follows_appearance());
        assert_eq!(theme.active(Appearance::LIGHT), "gruvbox-dark");
        assert_eq!(theme.active(Appearance::DARK), "gruvbox-dark");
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
    let (config, errors) = parse("[[hints.patterns]]\nname = \"x\"\nregex = \"a\"\ncolor = 1\n");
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
#[expect(clippy::too_many_lines, reason = "one assertion per configuration key")]
fn every_key_is_read() {
    let text = r#"
language = "fr"

[font]
family = "JetBrains Mono"
size = 11.5
line_height = 1.5
letter_spacing = -1
fallback = ["Symbols", "Noto Color Emoji"]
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
[clipboard]
program_write = "ask"
confirm_paste = false

[tabs]
position = "left"

[theme]
name = "gruvbox-dark"
light = "graphene-day"
dark = "graphene-night"
minimum_contrast = "strong"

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

[blocks]
show_duration = false
show_exit_code = false
show_start_time = false
copy_command_button = false
copy_output_button = false
menu_button = false
failure_dashes = false
failure_symbol = false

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
                line_height: 1.5,
                letter_spacing: -1.0,
                fallback: vec!["Symbols".to_owned(), "Noto Color Emoji".to_owned()],
                faces: FaceChoices::default(),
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
            clipboard: ClipboardConfig {
                program_write: ProgramWrite::Ask,
                confirm_paste: false,
            },
            tab_position: TabPosition::Left,
            theme: ThemeConfig {
                name: "gruvbox-dark".to_owned(),
                light: Some("graphene-day".to_owned()),
                dark: Some("graphene-night".to_owned()),
                unlocked: Vec::new(),
                minimum_contrast: MinimumContrast::Strong,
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
            blocks: BlocksConfig {
                show_duration: false,
                show_exit_code: false,
                show_start_time: false,
                copy_command_button: false,
                copy_output_button: false,
                menu_button: false,
                failure_dashes: false,
                failure_symbol: false,
            },
            history: HistoryConfig {
                enabled: false,
                max_size_mb: 500,
                max_age_days: 90,
                hosts: Vec::new(),
                exclude_commands: Vec::new(),
                exclude_directories: Vec::new(),
            },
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
fn an_unknown_effect_is_an_error_and_keeps_the_previous_one() {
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
        let kept = match key {
            "cursor" => &previous.effects.cursor,
            _ => &previous.effects.window,
        };
        assert_eq!(&slot, kept, "{value}");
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
    let (config, errors) = Config::parse("[quick_terminal]\nhotkey = \"\"\n", &previous, &file());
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
    let (config, errors) = Config::parse("[font]\nfeatures = \"zero bad\"\n", &previous, &file());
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
fn minimum_contrast_is_read() {
    for (name, level) in MinimumContrast::VALUES {
        let text = format!("[theme]\nminimum_contrast = \"{name}\"\n");
        let (config, errors) = parse(&text);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(config.theme.minimum_contrast, level);
    }
    assert_eq!(
        Config::default().theme.minimum_contrast,
        MinimumContrast::Off
    );
}

#[test]
fn unknown_minimum_contrast_keeps_the_previous_value() {
    let mut previous = Config::default();
    previous.theme.minimum_contrast = MinimumContrast::Strong;
    let text = "[theme]\nminimum_contrast = \"extreme\"\n";
    let (config, errors) = Config::parse(text, &previous, &file());
    assert_eq!(config.theme.minimum_contrast, MinimumContrast::Strong);
    assert_eq!(errors.len(), 1, "{errors:?}");
}

#[test]
fn minimum_contrast_levels_name_their_ratio() {
    assert_eq!(MinimumContrast::Off.ratio(), None);
    assert_eq!(MinimumContrast::Readable.ratio(), Some(4.5));
    assert_eq!(MinimumContrast::Strong.ratio(), Some(7.0));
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
fn multi_line_pastes_are_confirmed_by_default() {
    assert!(Config::default().clipboard.confirm_paste);
    let (config, errors) = parse("[clipboard]\nconfirm_paste = false\n");
    assert_eq!(errors, Vec::new());
    assert!(!config.clipboard.confirm_paste);
    let (config, errors) = parse("[clipboard]\nconfirm_paste = \"no\"\n");
    assert_eq!(errors.len(), 1);
    assert!(config.clipboard.confirm_paste);
}

#[test]
fn programs_may_write_the_clipboard_by_default() {
    assert_eq!(
        Config::default().clipboard.program_write,
        ProgramWrite::Allow
    );
    for (name, value) in ProgramWrite::VALUES {
        let (config, errors) = parse(&format!("[clipboard]\nprogram_write = \"{name}\"\n"));
        assert_eq!(errors, Vec::new());
        assert_eq!(config.clipboard.program_write, value);
    }
    let (config, errors) = parse("[clipboard]\nprogram_write = \"never\"\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(config.clipboard.program_write, ProgramWrite::Allow);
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
fn line_height_and_letter_spacing_are_clamped_and_reported() {
    let (config, errors) = parse("[font]\nline_height = 3\nletter_spacing = -5\n");
    assert_eq!(config.font.line_height, MAX_LINE_HEIGHT);
    assert_eq!(config.font.letter_spacing, MIN_LETTER_SPACING);
    let messages: Vec<_> = errors.iter().map(|e| e.message(Lang::EnUs)).collect();
    assert_eq!(
        messages,
        [
            "`font.line_height`: 3 is out of 1 to 2, using 2",
            "`font.letter_spacing`: -5 is out of -2 to 10, using -2",
        ]
    );
    let (config, _) = parse("[font]\nline_height = 0.5\nletter_spacing = 40\n");
    assert_eq!(config.font.line_height, MIN_LINE_HEIGHT);
    assert_eq!(config.font.letter_spacing, MAX_LETTER_SPACING);
}

#[test]
fn the_fallback_list_keeps_its_order_without_blanks_nor_repetitions() {
    let (config, errors) = parse("[font]\nfallback = [\" B \", \"\", \"A\", \"B\"]\n");
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(config.font.fallback, ["B", "A"]);
    let (config, errors) = parse("[font]\nfallback = \"A\"\n");
    assert!(config.font.fallback.is_empty());
    assert_eq!(
        keys(&errors),
        [(Some("font.fallback"), ConfigErrorKind::InvalidValue)]
    );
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
    let (keybindings, errors, _) = Config::parse_keybindings(text, &previous, &keybindings_path());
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
fn invalid_update_interval_keeps_the_previous_one() {
    let mut previous = Config::default();
    previous.updates.interval = UpdateInterval::Week1;
    let (config, errors) = Config::parse("[updates]\ninterval = \"5h\"\n", &previous, &file());
    assert_eq!(config.updates.interval, UpdateInterval::Week1);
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
    let text = "[keybindings]\n\"Copy X\" = \"copy\"\n\"F7\" = \"switch_mode:nope\"\n[modes.git]\n\"A B\" = \"copy\"\n";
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

#[test]
fn a_value_instead_of_a_list_of_tables_says_what_to_write() {
    for (text, path) in [
        ("[profiles]\nrules = 1\n", "profiles.rules"),
        ("[links]\nopen = 1\n", "links.open"),
        ("[hints.patterns]\nname = \"x\"\n", "hints.patterns"),
    ] {
        let (_, errors) = parse(text);
        assert_eq!(errors.len(), 1, "{text}");
        assert_eq!(errors[0].key.as_deref(), Some(path));
        assert_eq!(
            errors[0].message(Lang::EnUs),
            format!("`{path}` must be a list of tables: write `[[{path}]]`")
        );
    }
}

#[test]
fn the_history_lists_are_read_trimmed_without_blank_entries() {
    let (config, errors) = parse(
        "[history]\nhosts = [\"me@box\", \"\"]\nexclude_commands = [\" ssh * \"]\n\
         exclude_directories = [\"~/private\", \"  \"]\n",
    );

    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(config.history.hosts, ["me@box"]);
    assert_eq!(config.history.exclude_commands, ["ssh *"]);
    assert_eq!(config.history.exclude_directories, ["~/private"]);
}

#[test]
fn a_history_list_which_is_not_a_list_is_reported() {
    let (config, errors) = parse("[history]\nhosts = \"me@box\"\n");

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(config.history.hosts.is_empty());
}

#[test]
fn bold_and_italic_faces_are_read_key_by_key() {
    let (config, errors) = parse(
        "[font]\nbold_family = \"Hack\"\nitalic_style = \"light italic\"\nbold_italic_family = \"\"\nbold_style = \"\"\n",
    );
    assert!(errors.is_empty(), "{errors:?}");
    let faces = &config.font.faces;
    assert_eq!(faces[FontFace::Bold].family.as_deref(), Some("Hack"));
    assert_eq!(faces[FontFace::Bold].style, None);
    assert_eq!(faces[FontFace::Italic].family, None);
    assert_eq!(
        faces[FontFace::Italic].style,
        FaceStyle::parse("Light Italic")
    );
    assert_eq!(faces[FontFace::BoldItalic], FaceChoice::default());
}
