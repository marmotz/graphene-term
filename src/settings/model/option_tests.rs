//! Pins what the configuration does with each simple option, one per setting: a refused
//! or out-of-range value, and the default written in the configuration reference.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{Field, key};
use crate::config::{Config, ConfigError, ConfigErrorKind};
use crate::help::guide::GuideLang;
use crate::i18n::Lang;

/// For each simple option: its key and a valid value which is not the default.
const PREVIOUS: &[(&str, &str)] = &[
    ("language", r#""fr""#),
    ("font.family", r#""Hack""#),
    ("font.size", "20.0"),
    ("font.line_height", "1.5"),
    ("font.letter_spacing", "2.0"),
    ("font.ligatures", "false"),
    ("font.features", r#""ss01""#),
    ("font.bold_family", r#""Hack""#),
    ("font.bold_style", r#""Black""#),
    ("font.italic_family", r#""Hack""#),
    ("font.italic_style", r#""Light Italic""#),
    ("font.bold_italic_family", r#""Hack""#),
    ("font.bold_italic_style", r#""Medium Oblique""#),
    ("window.startup_mode", r#""maximized""#),
    ("window.width", "800"),
    ("window.height", "500"),
    ("window.padding", "3.0"),
    ("window.background_opacity", "0.5"),
    ("window.progress", "false"),
    ("window.startup", r#""session""#),
    ("window.on_close", r#""keep""#),
    ("window.remote_control", "false"),
    ("layouts.default", r#""dev""#),
    ("scrollback.lines", "500"),
    ("cursor.shape", r#""beam""#),
    ("cursor.blinking", "true"),
    ("effects.cursor", r#""fade""#),
    ("effects.window", r#""crt""#),
    ("effects.window_scope", r#""window""#),
    ("effects.animated", "true"),
    ("effects.reduced_motion", "true"),
    ("keyboard.ime", "false"),
    ("keyboard.sequence_timeout_ms", "700"),
    ("keyboard.key_hints_delay_ms", "80"),
    ("selection.word_separators", r#"" ;""#),
    ("clipboard.program_write", r#""deny""#),
    ("clipboard.confirm_paste", "false"),
    ("links.file_paths", "false"),
    ("tabs.position", r#""left""#),
    ("tabs.icons", "false"),
    ("scrollback.standard_marks", "false"),
    ("scrollback.subshell_integration", "false"),
    ("theme.name", r#""gruvbox-dark""#),
    ("theme.light", r#""graphene-day""#),
    ("theme.dark", r#""dracula""#),
    ("theme.minimum_contrast", r#""strong""#),
    ("updates.check", "false"),
    ("updates.interval", r#""2d""#),
    ("updates.whats_new", "false"),
    ("notifications.program", "false"),
    ("notifications.command_finished", "false"),
    ("notifications.command_threshold", "42"),
    ("notifications.bell", "true"),
    ("notifications.rate_limit.burst_count", "7"),
    ("notifications.rate_limit.per_second", "4.0"),
    ("quick_terminal.enabled", "true"),
    ("quick_terminal.hotkey", r#""Ctrl+F12""#),
    ("quick_terminal.edge", r#""bottom""#),
    ("quick_terminal.size", "60"),
    ("quick_terminal.screen", r#""primary""#),
    ("quick_terminal.animation_ms", "300"),
    ("quick_terminal.hide_on_focus_loss", "false"),
    ("quick_terminal.autostart", "true"),
    ("history.enabled", "true"),
    ("history.max_size_mb", "100"),
    ("history.max_age_days", "7"),
    ("snippets.project", "false"),
    ("help.tips", "false"),
    ("presentation.text_size", "200"),
    ("presentation.show_keys", "false"),
    ("presentation.mute_notifications", "false"),
    ("presentation.mask_secrets", "false"),
    ("blocks.show_duration", "false"),
    ("blocks.show_exit_code", "false"),
    ("blocks.show_start_time", "false"),
    ("blocks.rerun_button", "false"),
    ("blocks.copy_command_button", "false"),
    ("blocks.copy_output_button", "false"),
    ("blocks.menu_button", "false"),
    ("blocks.failure_dashes", "false"),
    ("ssh.integration", r#""off""#),
    ("profiles.default", r#""work""#),
    ("ai.enabled", "true"),
    ("ai.provider", r#""@last-used""#),
];

/// What the option holds after a value it does not take as written.
#[derive(Clone, Copy)]
enum Held {
    /// The value it had before the reload.
    Previous,
    /// This value, whatever it had before.
    Value(&'static str),
}

use Held::{Previous, Value};

/// A key, a value written for it, what the option holds then and the message reported.
const REFUSED: &[(&str, &str, Held, &str)] = &[
    (
        "font.line_height",
        "3",
        Value(r#"2.0"#),
        "`font.line_height`: 3 is out of 1 to 2, using 2",
    ),
    (
        "font.line_height",
        "nan",
        Previous,
        "invalid value for `font.line_height`: not a number",
    ),
    (
        "font.letter_spacing",
        "-3",
        Value(r#"-2.0"#),
        "`font.letter_spacing`: -3 is out of -2 to 10, using -2",
    ),
    (
        "font.letter_spacing",
        "\"wide\"",
        Previous,
        "invalid value for `font.letter_spacing`: invalid type: string \"wide\", expected f32",
    ),
    (
        "language",
        r#""xx""#,
        Previous,
        "invalid value for `language`: unknown variant `xx`, expected one of `auto`, `en-US`, `en-GB`, `fr`, `fr-CA`, `es`, `de`, `it`",
    ),
    (
        "language",
        "3",
        Previous,
        "invalid value for `language`: invalid type: integer `3`, expected a string",
    ),
    (
        "font.family",
        "3",
        Previous,
        "invalid value for `font.family`: invalid type: integer `3`, expected a string",
    ),
    (
        "font.bold_family",
        "3",
        Previous,
        "invalid value for `font.bold_family`: invalid type: integer `3`, expected a string",
    ),
    (
        "font.bold_style",
        r#""Heavy""#,
        Previous,
        "invalid value for `font.bold_style`: unknown style \"Heavy\", expected a weight such as \"Regular\" or \"Bold\", followed or not by \"Italic\" or \"Oblique\"",
    ),
    (
        "font.italic_family",
        "3",
        Previous,
        "invalid value for `font.italic_family`: invalid type: integer `3`, expected a string",
    ),
    (
        "font.italic_style",
        r#""Heavy""#,
        Previous,
        "invalid value for `font.italic_style`: unknown style \"Heavy\", expected a weight such as \"Regular\" or \"Bold\", followed or not by \"Italic\" or \"Oblique\"",
    ),
    (
        "font.bold_italic_family",
        "3",
        Previous,
        "invalid value for `font.bold_italic_family`: invalid type: integer `3`, expected a string",
    ),
    (
        "font.bold_italic_style",
        r#""Heavy""#,
        Previous,
        "invalid value for `font.bold_italic_style`: unknown style \"Heavy\", expected a weight such as \"Regular\" or \"Bold\", followed or not by \"Italic\" or \"Oblique\"",
    ),
    (
        "font.size",
        "5",
        Value(r#"6.0"#),
        "`font.size`: 5 is out of 6 to 72, using 6",
    ),
    (
        "font.size",
        "100",
        Value(r#"72.0"#),
        "`font.size`: 100 is out of 6 to 72, using 72",
    ),
    (
        "font.size",
        "nan",
        Previous,
        "invalid value for `font.size`: not a number",
    ),
    (
        "font.size",
        "inf",
        Previous,
        "invalid value for `font.size`: not a number",
    ),
    (
        "font.size",
        r#""big""#,
        Previous,
        "invalid value for `font.size`: invalid type: string \"big\", expected f32",
    ),
    (
        "font.features",
        r#""toolong""#,
        Previous,
        "invalid value for `font.features`: invalid feature \"toolong\", expected \"tag\", \"+tag\", \"-tag\" or \"tag=N\" with a tag of 4 ASCII characters",
    ),
    (
        "font.features",
        "3",
        Previous,
        "invalid value for `font.features`: invalid type: integer `3`, expected a string",
    ),
    (
        "window.startup_mode",
        r#""nope""#,
        Previous,
        "invalid value for `window.startup_mode`: unknown variant `nope`, expected one of `default`, `maximized`, `remember`",
    ),
    (
        "window.startup_mode",
        "3",
        Previous,
        "invalid value for `window.startup_mode`: invalid type: integer `3`, expected a string",
    ),
    (
        "window.startup",
        r#""nope""#,
        Previous,
        "invalid value for `window.startup`: unknown variant `nope`, expected one of `session`, `layout`, `picker`, `fresh`",
    ),
    (
        "window.startup",
        "3",
        Previous,
        "invalid value for `window.startup`: invalid type: integer `3`, expected a string",
    ),
    (
        "window.on_close",
        r#""nope""#,
        Previous,
        "invalid value for `window.on_close`: unknown variant `nope`, expected one of `ask`, `keep`, `stop`",
    ),
    (
        "window.on_close",
        "3",
        Previous,
        "invalid value for `window.on_close`: invalid type: integer `3`, expected a string",
    ),
    (
        "cursor.shape",
        r#""nope""#,
        Previous,
        "invalid value for `cursor.shape`: unknown variant `nope`, expected one of `block`, `beam`, `underline`",
    ),
    (
        "cursor.shape",
        "3",
        Previous,
        "invalid value for `cursor.shape`: invalid type: integer `3`, expected a string",
    ),
    (
        "effects.window_scope",
        r#""nope""#,
        Previous,
        "invalid value for `effects.window_scope`: unknown variant `nope`, expected one of `terminal`, `interface`, `window`",
    ),
    (
        "effects.window_scope",
        "3",
        Previous,
        "invalid value for `effects.window_scope`: invalid type: integer `3`, expected a string",
    ),
    (
        "clipboard.program_write",
        r#""nope""#,
        Previous,
        "invalid value for `clipboard.program_write`: unknown variant `nope`, expected one of `allow`, `ask`, `deny`",
    ),
    (
        "clipboard.program_write",
        "3",
        Previous,
        "invalid value for `clipboard.program_write`: invalid type: integer `3`, expected a string",
    ),
    (
        "scrollback.standard_marks",
        r#""yes""#,
        Previous,
        "invalid value for `scrollback.standard_marks`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "scrollback.subshell_integration",
        r#""yes""#,
        Previous,
        "invalid value for `scrollback.subshell_integration`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "tabs.icons",
        r#""yes""#,
        Previous,
        "invalid value for `tabs.icons`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "tabs.position",
        r#""nope""#,
        Previous,
        "invalid value for `tabs.position`: unknown variant `nope`, expected one of `top`, `bottom`, `left`, `right`",
    ),
    (
        "tabs.position",
        "3",
        Previous,
        "invalid value for `tabs.position`: invalid type: integer `3`, expected a string",
    ),
    (
        "quick_terminal.edge",
        r#""nope""#,
        Previous,
        "invalid value for `quick_terminal.edge`: unknown variant `nope`, expected one of `top`, `bottom`, `left`, `right`",
    ),
    (
        "quick_terminal.edge",
        "3",
        Previous,
        "invalid value for `quick_terminal.edge`: invalid type: integer `3`, expected a string",
    ),
    (
        "window.width",
        "0",
        Previous,
        "invalid value for `window.width`: must be greater than 0",
    ),
    (
        "window.width",
        "-1",
        Previous,
        "invalid value for `window.width`: invalid value: integer `-1`, expected u32",
    ),
    (
        "window.width",
        "1.5",
        Previous,
        "invalid value for `window.width`: invalid type: floating point `1.5`, expected u32",
    ),
    (
        "window.width",
        r#""wide""#,
        Previous,
        "invalid value for `window.width`: invalid type: string \"wide\", expected u32",
    ),
    (
        "window.width",
        "4294967296",
        Previous,
        "invalid value for `window.width`: invalid value: integer `4294967296`, expected u32",
    ),
    (
        "window.height",
        "0",
        Previous,
        "invalid value for `window.height`: must be greater than 0",
    ),
    (
        "window.height",
        "-1",
        Previous,
        "invalid value for `window.height`: invalid value: integer `-1`, expected u32",
    ),
    (
        "window.height",
        "1.5",
        Previous,
        "invalid value for `window.height`: invalid type: floating point `1.5`, expected u32",
    ),
    (
        "window.height",
        r#""wide""#,
        Previous,
        "invalid value for `window.height`: invalid type: string \"wide\", expected u32",
    ),
    (
        "window.height",
        "4294967296",
        Previous,
        "invalid value for `window.height`: invalid value: integer `4294967296`, expected u32",
    ),
    (
        "window.padding",
        "-1",
        Previous,
        "invalid value for `window.padding`: must be a non-negative number",
    ),
    (
        "window.padding",
        "nan",
        Previous,
        "invalid value for `window.padding`: must be a non-negative number",
    ),
    (
        "window.padding",
        "inf",
        Previous,
        "invalid value for `window.padding`: must be a non-negative number",
    ),
    (
        "window.padding",
        r#""x""#,
        Previous,
        "invalid value for `window.padding`: invalid type: string \"x\", expected f32",
    ),
    (
        "window.background_opacity",
        "-0.5",
        Value(r#"0.0"#),
        "`window.background_opacity`: -0.5 is out of 0 to 1, using 0",
    ),
    (
        "window.background_opacity",
        "1.5",
        Value(r#"1.0"#),
        "`window.background_opacity`: 1.5 is out of 0 to 1, using 1",
    ),
    (
        "window.background_opacity",
        "nan",
        Previous,
        "invalid value for `window.background_opacity`: not a number",
    ),
    (
        "window.background_opacity",
        "inf",
        Previous,
        "invalid value for `window.background_opacity`: not a number",
    ),
    (
        "window.background_opacity",
        r#""x""#,
        Previous,
        "invalid value for `window.background_opacity`: invalid type: string \"x\", expected f32",
    ),
    (
        "scrollback.lines",
        "100001",
        Value(r#"100000"#),
        "`scrollback.lines`: 100,001 is above the maximum, using 100,000",
    ),
    (
        "scrollback.lines",
        "-1",
        Previous,
        "invalid value for `scrollback.lines`: invalid value: integer `-1`, expected usize",
    ),
    (
        "scrollback.lines",
        "1.5",
        Previous,
        "invalid value for `scrollback.lines`: invalid type: floating point `1.5`, expected usize",
    ),
    (
        "scrollback.lines",
        r#""x""#,
        Previous,
        "invalid value for `scrollback.lines`: invalid type: string \"x\", expected usize",
    ),
    (
        "keyboard.sequence_timeout_ms",
        "60001",
        Value(r#"60000"#),
        "`keyboard.sequence_timeout_ms`: 60,001 is above the maximum, using 60,000",
    ),
    (
        "keyboard.sequence_timeout_ms",
        "-1",
        Previous,
        "invalid value for `keyboard.sequence_timeout_ms`: invalid value: integer `-1`, expected u32",
    ),
    (
        "keyboard.sequence_timeout_ms",
        r#""x""#,
        Previous,
        "invalid value for `keyboard.sequence_timeout_ms`: invalid type: string \"x\", expected u32",
    ),
    (
        "keyboard.key_hints_delay_ms",
        "10001",
        Value(r#"10000"#),
        "`keyboard.key_hints_delay_ms`: 10,001 is above the maximum, using 10,000",
    ),
    (
        "keyboard.key_hints_delay_ms",
        "-1",
        Previous,
        "invalid value for `keyboard.key_hints_delay_ms`: invalid value: integer `-1`, expected u32",
    ),
    (
        "keyboard.key_hints_delay_ms",
        r#""x""#,
        Previous,
        "invalid value for `keyboard.key_hints_delay_ms`: invalid type: string \"x\", expected u32",
    ),
    (
        "quick_terminal.animation_ms",
        "1001",
        Value(r#"1000"#),
        "`quick_terminal.animation_ms`: 1,001 is above the maximum, using 1,000",
    ),
    (
        "quick_terminal.animation_ms",
        "-1",
        Previous,
        "invalid value for `quick_terminal.animation_ms`: invalid value: integer `-1`, expected u32",
    ),
    (
        "quick_terminal.animation_ms",
        r#""x""#,
        Previous,
        "invalid value for `quick_terminal.animation_ms`: invalid type: string \"x\", expected u32",
    ),
    (
        "selection.word_separators",
        "3",
        Previous,
        "invalid value for `selection.word_separators`: invalid type: integer `3`, expected a string",
    ),
    (
        "effects.cursor",
        r#""nope""#,
        Previous,
        "`effects.cursor`: invalid value \"nope\", expected one of \"off\", \"glide\", \"fade\" or a .wgsl path; using \"fade\"",
    ),
    (
        "effects.cursor",
        "3",
        Previous,
        "invalid value for `effects.cursor`: invalid type: integer `3`, expected a string",
    ),
    (
        "effects.window",
        r#""nope""#,
        Previous,
        "`effects.window`: invalid value \"nope\", expected one of \"off\", \"crt\" or a .wgsl path; using \"crt\"",
    ),
    (
        "effects.window",
        "3",
        Previous,
        "invalid value for `effects.window`: invalid type: integer `3`, expected a string",
    ),
    (
        "theme.name",
        r#""""#,
        Previous,
        "invalid value for `theme.name`: must not be empty",
    ),
    (
        "theme.name",
        "3",
        Previous,
        "invalid value for `theme.name`: invalid type: integer `3`, expected a string",
    ),
    (
        "theme.light",
        r#""""#,
        Previous,
        "invalid value for `theme.light`: must not be empty",
    ),
    (
        "theme.light",
        "3",
        Previous,
        "invalid value for `theme.light`: invalid type: integer `3`, expected a string",
    ),
    (
        "theme.dark",
        r#""""#,
        Previous,
        "invalid value for `theme.dark`: must not be empty",
    ),
    (
        "theme.dark",
        "3",
        Previous,
        "invalid value for `theme.dark`: invalid type: integer `3`, expected a string",
    ),
    (
        "theme.minimum_contrast",
        r#""extreme""#,
        Previous,
        "invalid value for `theme.minimum_contrast`: unknown variant `extreme`, expected one of `off`, `readable`, `strong`",
    ),
    (
        "updates.interval",
        r#""5h""#,
        Previous,
        "`updates.interval`: invalid value \"5h\", expected one of \"auto\", \"6h\", \"12h\", \"24h\", \"2d\", \"3d\", \"1w\"; using \"2d\"",
    ),
    (
        "updates.interval",
        "3",
        Previous,
        "invalid value for `updates.interval`: invalid type: integer `3`, expected a string",
    ),
    (
        "notifications.command_threshold",
        "0",
        Previous,
        "invalid value for `notifications.command_threshold`: must be at least 1",
    ),
    (
        "notifications.command_threshold",
        "-1",
        Previous,
        "invalid value for `notifications.command_threshold`: invalid value: integer `-1`, expected u64",
    ),
    (
        "notifications.command_threshold",
        "1.5",
        Previous,
        "invalid value for `notifications.command_threshold`: invalid type: floating point `1.5`, expected u64",
    ),
    (
        "notifications.command_threshold",
        r#""x""#,
        Previous,
        "invalid value for `notifications.command_threshold`: invalid type: string \"x\", expected u64",
    ),
    (
        "notifications.rate_limit.burst_count",
        "0",
        Previous,
        "invalid value for `notifications.rate_limit.burst_count`: must be at least 1",
    ),
    (
        "notifications.rate_limit.burst_count",
        "-1",
        Previous,
        "invalid value for `notifications.rate_limit.burst_count`: invalid value: integer `-1`, expected u32",
    ),
    (
        "notifications.rate_limit.burst_count",
        "1.5",
        Previous,
        "invalid value for `notifications.rate_limit.burst_count`: invalid type: floating point `1.5`, expected u32",
    ),
    (
        "notifications.rate_limit.burst_count",
        r#""x""#,
        Previous,
        "invalid value for `notifications.rate_limit.burst_count`: invalid type: string \"x\", expected u32",
    ),
    (
        "notifications.rate_limit.burst_count",
        "4294967296",
        Previous,
        "invalid value for `notifications.rate_limit.burst_count`: invalid value: integer `4294967296`, expected u32",
    ),
    (
        "notifications.rate_limit.per_second",
        "-1",
        Previous,
        "invalid value for `notifications.rate_limit.per_second`: must be a non-negative number",
    ),
    (
        "notifications.rate_limit.per_second",
        "nan",
        Previous,
        "invalid value for `notifications.rate_limit.per_second`: must be a non-negative number",
    ),
    (
        "notifications.rate_limit.per_second",
        "inf",
        Previous,
        "invalid value for `notifications.rate_limit.per_second`: must be a non-negative number",
    ),
    (
        "notifications.rate_limit.per_second",
        r#""x""#,
        Previous,
        "invalid value for `notifications.rate_limit.per_second`: invalid type: string \"x\", expected f32",
    ),
    (
        "quick_terminal.hotkey",
        r#""Hyper+X""#,
        Previous,
        "invalid value for `quick_terminal.hotkey`: unknown modifier \"Hyper\" in \"Hyper+X\"",
    ),
    (
        "quick_terminal.hotkey",
        r#""Ctrl+NoSuchKey""#,
        Previous,
        "invalid value for `quick_terminal.hotkey`: unknown key \"NoSuchKey\" in \"Ctrl+NoSuchKey\"",
    ),
    (
        "quick_terminal.hotkey",
        "3",
        Previous,
        "invalid value for `quick_terminal.hotkey`: invalid type: integer `3`, expected a string",
    ),
    (
        "presentation.text_size",
        "99",
        Value("100"),
        "`presentation.text_size`: 99 is out of 100 to 300, using 100",
    ),
    (
        "presentation.text_size",
        "301",
        Value("300"),
        "`presentation.text_size`: 301 is out of 100 to 300, using 300",
    ),
    (
        "presentation.text_size",
        "-1",
        Previous,
        "invalid value for `presentation.text_size`: invalid value: integer `-1`, expected u32",
    ),
    (
        "presentation.text_size",
        r#""x""#,
        Previous,
        "invalid value for `presentation.text_size`: invalid type: string \"x\", expected u32",
    ),
    (
        "presentation.show_keys",
        r#""yes""#,
        Previous,
        "invalid value for `presentation.show_keys`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "presentation.mute_notifications",
        r#""yes""#,
        Previous,
        "invalid value for `presentation.mute_notifications`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "presentation.mute_notifications",
        "1",
        Previous,
        "invalid value for `presentation.mute_notifications`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "presentation.mask_secrets",
        r#""yes""#,
        Previous,
        "invalid value for `presentation.mask_secrets`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "quick_terminal.size",
        "9",
        Value(r#"10"#),
        "`quick_terminal.size`: 9 is out of 10 to 100, using 10",
    ),
    (
        "quick_terminal.size",
        "101",
        Value(r#"100"#),
        "`quick_terminal.size`: 101 is out of 10 to 100, using 100",
    ),
    (
        "quick_terminal.size",
        "-1",
        Previous,
        "invalid value for `quick_terminal.size`: invalid value: integer `-1`, expected u32",
    ),
    (
        "quick_terminal.size",
        r#""x""#,
        Previous,
        "invalid value for `quick_terminal.size`: invalid type: string \"x\", expected u32",
    ),
    (
        "quick_terminal.screen",
        r#""""#,
        Previous,
        "invalid value for `quick_terminal.screen`: must not be empty, expected \"active\", \"primary\" or a screen name",
    ),
    (
        "quick_terminal.screen",
        "3",
        Previous,
        "invalid value for `quick_terminal.screen`: invalid type: integer `3`, expected a string",
    ),
    (
        "ssh.integration",
        r#""fast""#,
        Previous,
        "`ssh.integration`: invalid value \"fast\", expected one of \"cache\", \"ephemeral\", \"ask\", \"off\"; using \"off\"",
    ),
    (
        "ssh.integration",
        "3",
        Previous,
        "invalid value for `ssh.integration`: invalid type: integer `3`, expected a string",
    ),
    (
        "layouts.default",
        "3",
        Previous,
        "invalid value for `layouts.default`: invalid type: integer `3`, expected a string",
    ),
    (
        "profiles.default",
        "3",
        Previous,
        "invalid value for `profiles.default`: invalid type: integer `3`, expected a string",
    ),
    (
        "ai.provider",
        "3",
        Previous,
        "invalid value for `ai.provider`: invalid type: integer `3`, expected a string",
    ),
    (
        "font.ligatures",
        r#""yes""#,
        Previous,
        "invalid value for `font.ligatures`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "font.ligatures",
        "1",
        Previous,
        "invalid value for `font.ligatures`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "window.progress",
        r#""yes""#,
        Previous,
        "invalid value for `window.progress`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "window.progress",
        "1",
        Previous,
        "invalid value for `window.progress`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "window.remote_control",
        r#""yes""#,
        Previous,
        "invalid value for `window.remote_control`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "window.remote_control",
        "1",
        Previous,
        "invalid value for `window.remote_control`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "cursor.blinking",
        r#""yes""#,
        Previous,
        "invalid value for `cursor.blinking`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "cursor.blinking",
        "1",
        Previous,
        "invalid value for `cursor.blinking`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "effects.animated",
        r#""yes""#,
        Previous,
        "invalid value for `effects.animated`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "effects.animated",
        "1",
        Previous,
        "invalid value for `effects.animated`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "effects.reduced_motion",
        r#""yes""#,
        Previous,
        "invalid value for `effects.reduced_motion`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "effects.reduced_motion",
        "1",
        Previous,
        "invalid value for `effects.reduced_motion`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "keyboard.ime",
        r#""yes""#,
        Previous,
        "invalid value for `keyboard.ime`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "keyboard.ime",
        "1",
        Previous,
        "invalid value for `keyboard.ime`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "clipboard.confirm_paste",
        r#""yes""#,
        Previous,
        "invalid value for `clipboard.confirm_paste`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "clipboard.confirm_paste",
        "1",
        Previous,
        "invalid value for `clipboard.confirm_paste`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "links.file_paths",
        r#""yes""#,
        Previous,
        "invalid value for `links.file_paths`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "links.file_paths",
        "1",
        Previous,
        "invalid value for `links.file_paths`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "updates.check",
        r#""yes""#,
        Previous,
        "invalid value for `updates.check`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "updates.check",
        "1",
        Previous,
        "invalid value for `updates.check`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "updates.whats_new",
        r#""yes""#,
        Previous,
        "invalid value for `updates.whats_new`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "updates.whats_new",
        "1",
        Previous,
        "invalid value for `updates.whats_new`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "notifications.program",
        r#""yes""#,
        Previous,
        "invalid value for `notifications.program`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "notifications.program",
        "1",
        Previous,
        "invalid value for `notifications.program`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "notifications.command_finished",
        r#""yes""#,
        Previous,
        "invalid value for `notifications.command_finished`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "notifications.command_finished",
        "1",
        Previous,
        "invalid value for `notifications.command_finished`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "notifications.bell",
        r#""yes""#,
        Previous,
        "invalid value for `notifications.bell`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "notifications.bell",
        "1",
        Previous,
        "invalid value for `notifications.bell`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "quick_terminal.enabled",
        r#""yes""#,
        Previous,
        "invalid value for `quick_terminal.enabled`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "quick_terminal.enabled",
        "1",
        Previous,
        "invalid value for `quick_terminal.enabled`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "quick_terminal.hide_on_focus_loss",
        r#""yes""#,
        Previous,
        "invalid value for `quick_terminal.hide_on_focus_loss`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "quick_terminal.hide_on_focus_loss",
        "1",
        Previous,
        "invalid value for `quick_terminal.hide_on_focus_loss`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "quick_terminal.autostart",
        r#""yes""#,
        Previous,
        "invalid value for `quick_terminal.autostart`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "quick_terminal.autostart",
        "1",
        Previous,
        "invalid value for `quick_terminal.autostart`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "history.enabled",
        r#""yes""#,
        Previous,
        "invalid value for `history.enabled`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "history.enabled",
        "1",
        Previous,
        "invalid value for `history.enabled`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "history.max_size_mb",
        "0",
        Previous,
        "invalid value for `history.max_size_mb`: must be at least 1",
    ),
    (
        "history.max_size_mb",
        "-1",
        Previous,
        "invalid value for `history.max_size_mb`: invalid value: integer `-1`, expected u32",
    ),
    (
        "history.max_size_mb",
        r#""x""#,
        Previous,
        "invalid value for `history.max_size_mb`: invalid type: string \"x\", expected u32",
    ),
    (
        "history.max_age_days",
        "0",
        Previous,
        "invalid value for `history.max_age_days`: must be at least 1",
    ),
    (
        "history.max_age_days",
        "-1",
        Previous,
        "invalid value for `history.max_age_days`: invalid value: integer `-1`, expected u32",
    ),
    (
        "history.max_age_days",
        r#""x""#,
        Previous,
        "invalid value for `history.max_age_days`: invalid type: string \"x\", expected u32",
    ),
    (
        "snippets.project",
        r#""yes""#,
        Previous,
        "invalid value for `snippets.project`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "snippets.project",
        "1",
        Previous,
        "invalid value for `snippets.project`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "help.tips",
        r#""yes""#,
        Previous,
        "invalid value for `help.tips`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "help.tips",
        "1",
        Previous,
        "invalid value for `help.tips`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "blocks.show_duration",
        r#""yes""#,
        Previous,
        "invalid value for `blocks.show_duration`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "blocks.show_exit_code",
        "1",
        Previous,
        "invalid value for `blocks.show_exit_code`: invalid type: integer `1`, expected a boolean",
    ),
    (
        "blocks.show_start_time",
        r#""no""#,
        Previous,
        "invalid value for `blocks.show_start_time`: invalid type: string \"no\", expected a boolean",
    ),
    (
        "blocks.copy_command_button",
        r#""off""#,
        Previous,
        "invalid value for `blocks.copy_command_button`: invalid type: string \"off\", expected a boolean",
    ),
    (
        "blocks.copy_output_button",
        r#""off""#,
        Previous,
        "invalid value for `blocks.copy_output_button`: invalid type: string \"off\", expected a boolean",
    ),
    (
        "blocks.rerun_button",
        r#""off""#,
        Previous,
        "invalid value for `blocks.rerun_button`: invalid type: string \"off\", expected a boolean",
    ),
    (
        "blocks.menu_button",
        r#""off""#,
        Previous,
        "invalid value for `blocks.menu_button`: invalid type: string \"off\", expected a boolean",
    ),
    (
        "blocks.failure_dashes",
        r#""off""#,
        Previous,
        "invalid value for `blocks.failure_dashes`: invalid type: string \"off\", expected a boolean",
    ),
    (
        "ai.enabled",
        r#""yes""#,
        Previous,
        "invalid value for `ai.enabled`: invalid type: string \"yes\", expected a boolean",
    ),
    (
        "ai.enabled",
        "1",
        Previous,
        "invalid value for `ai.enabled`: invalid type: integer `1`, expected a boolean",
    ),
];

fn file() -> PathBuf {
    PathBuf::from("/home/user/.config/graphene/config.toml")
}

/// The default configuration with `key` set to the valid `value`.
fn with(key: &str, value: &str) -> Config {
    let text = format!("{key} = {value}\n");
    let (config, errors) = Config::parse(&text, &Config::default(), &file());
    assert_eq!(errors, Vec::<ConfigError>::new(), "{text}");
    config
}

/// Every option of [`PREVIOUS`] at once.
fn previous() -> Config {
    let text: String = PREVIOUS
        .iter()
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect();
    let (config, errors) = Config::parse(&text, &Config::default(), &file());
    assert_eq!(errors, Vec::<ConfigError>::new());
    config
}

/// `key = value` written under its table, and the line of the value.
fn written(key: &str, value: &str) -> (String, usize) {
    match key.rsplit_once('.') {
        Some((table, key)) => (format!("[{table}]\n{key} = {value}\n"), 2),
        None => (format!("{key} = {value}\n"), 1),
    }
}

fn setting_keys() -> Vec<String> {
    Field::ALL.into_iter().filter_map(key).collect()
}

#[test]
fn every_setting_has_a_previous_value_and_a_refused_one() {
    let mut keys = setting_keys();
    keys.sort();
    let mut previous: Vec<_> = PREVIOUS.iter().map(|(key, _)| (*key).to_owned()).collect();
    previous.sort();
    assert_eq!(previous, keys);
    for key in keys {
        assert!(
            REFUSED.iter().any(|(refused, ..)| *refused == key),
            "{key} has no refused value"
        );
    }
}

#[test]
fn each_previous_value_differs_from_the_default() {
    for (key, value) in PREVIOUS {
        assert_ne!(with(key, value), Config::default(), "{key} = {value}");
    }
}

#[test]
fn a_refused_value_is_reported_with_its_key_and_line() {
    let previous = previous();
    let previous_values: BTreeMap<_, _> = PREVIOUS.iter().copied().collect();
    for &(key, value, held, message) in REFUSED {
        let (text, line) = written(key, value);
        let (config, errors) = Config::parse(&text, &previous, &file());
        let held = match held {
            Previous => previous_values[key],
            Value(value) => value,
        };
        assert_eq!(config, with(key, held), "{text}");
        let reported: Vec<_> = errors
            .iter()
            .map(|error| {
                (
                    error.key.as_deref(),
                    error.line,
                    error.kind,
                    error.message(Lang::EnUs).to_string(),
                )
            })
            .collect();
        let wanted = vec![(
            Some(key),
            Some(line),
            ConfigErrorKind::InvalidValue,
            message.to_owned(),
        )];
        assert_eq!(reported, wanted, "{text}");
    }
}

/// The one refused value which is kept: the name of a provider with no table.
#[test]
fn an_unknown_default_provider_is_kept_and_reported() {
    let (config, errors) = Config::parse("[ai]\nprovider = \"nope\"\n", &previous(), &file());
    assert_eq!(config.ai.provider.as_deref(), Some("nope"));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].key.as_deref(), Some("ai.provider"));
    assert_eq!(errors[0].line, Some(2));
    assert_eq!(errors[0].kind, ConfigErrorKind::InvalidValue);
    assert_eq!(
        errors[0].message(Lang::EnUs).to_string(),
        "`ai.provider`: no provider named \"nope\""
    );
}

const CONFIGURATION: &str = "configuration.md";

/// The settings whose default the reference writes in words, not as a value: unset
/// (`theme.*`, `*.default`) or shown below the table (`selection.word_separators`).
const DEFAULT_IN_WORDS: [&str; 5] = [
    "layouts.default",
    "profiles.default",
    "selection.word_separators",
    "theme.dark",
    "theme.light",
];

/// The default column of every row of the configuration reference, by dotted key. A
/// table belongs to the section named in code by its heading; else it is the top of the
/// file.
fn documented_defaults(markdown: &str) -> BTreeMap<String, Vec<String>> {
    let mut defaults = BTreeMap::<String, Vec<String>>::new();
    let mut table = "";
    let mut fenced = false;
    for line in markdown.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            continue;
        }
        if line.starts_with('#') {
            table = line
                .split_once("`[")
                .and_then(|(_, rest)| rest.split_once("]`"))
                .map_or("", |(name, _)| name);
            continue;
        }
        let cells: Vec<_> = line.split('|').map(str::trim).collect();
        let ["", name, default, ..] = cells.as_slice() else {
            continue;
        };
        let Some(name) = name.strip_prefix('`').and_then(|n| n.strip_suffix('`')) else {
            continue;
        };
        let key = if table.is_empty() {
            name.to_owned()
        } else {
            format!("{table}.{name}")
        };
        defaults.entry(key).or_default().push((*default).to_owned());
    }
    defaults
}

#[test]
fn every_setting_is_documented_with_its_default_in_every_language() {
    for lang in GuideLang::ALL {
        let (_, markdown) = lang.page(CONFIGURATION).unwrap();
        let defaults = documented_defaults(markdown);
        for key in setting_keys() {
            let rows = defaults.get(&key).map_or(&[][..], Vec::as_slice);
            let [cell] = rows else {
                panic!("{lang:?} {key}: one row expected, found {rows:?}");
            };
            let value = cell.strip_prefix('`').and_then(|c| c.strip_suffix('`'));
            if DEFAULT_IN_WORDS.contains(&key.as_str()) {
                assert_eq!(value, None, "{lang:?} {key}: no longer an exception");
                continue;
            }
            let value = value.unwrap_or_else(|| panic!("{lang:?} {key}: {cell:?}"));
            assert_eq!(
                with(&key, value),
                Config::default(),
                "{lang:?} {key}: {value}"
            );
        }
    }
}

#[test]
fn the_unset_settings_of_the_reference_have_no_default() {
    let config = Config::default();
    assert_eq!(config.layouts.default, None);
    assert_eq!(config.profiles.default, None);
    assert_eq!(config.theme.light, None);
    assert_eq!(config.theme.dark, None);
}

#[test]
fn the_default_word_separators_of_the_reference_are_the_built_in_ones() {
    for lang in GuideLang::ALL {
        let (_, markdown) = lang.page(CONFIGURATION).unwrap();
        let lines: Vec<_> = markdown
            .lines()
            .filter(|line| line.starts_with("word_separators = "))
            .collect();
        let [line] = lines.as_slice() else {
            panic!("{lang:?}: {lines:?}");
        };
        let text = format!("[selection]\n{line}\n");
        let (config, errors) = Config::parse(&text, &Config::default(), &file());
        assert_eq!(errors, Vec::<ConfigError>::new(), "{lang:?}");
        assert_eq!(config, Config::default(), "{lang:?}");
    }
}
