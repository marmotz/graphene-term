use crate::input::keybindings::Shortcut;
use crate::input::platform::Platform;
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;

use super::*;
use crate::config::FaceStyle;
use crate::config::{ConfigError, ConfigErrorKind, UpdateInterval};
use crate::i18n::{ConfigMsg, SettingsMsg, ValueError};
use cosmic_text::fontdb;

fn file() -> PathBuf {
    PathBuf::from("/home/user/.config/graphene/config.toml")
}

/// `text` read as `config.toml` and `keybindings.toml` at once: both files share the
/// same TOML here, each reading only its own part.
fn parse_both(text: &str, previous: &Config) -> (Config, Vec<ConfigError>) {
    let (mut config, mut errors) = Config::parse(text, previous, &file());
    errors.retain(|error| error.kind != ConfigErrorKind::Moved);
    let (keybindings, keybinding_errors, _) = Config::parse_keybindings(text, previous, &file());
    config.keybindings = keybindings.keybindings;
    errors.extend(
        keybinding_errors
            .into_iter()
            .filter(|error| error.kind != ConfigErrorKind::UnknownKey),
    );
    errors.sort_by_key(|error| error.line);
    (config, errors)
}

/// The model of `text` parsed over the defaults.
fn model(text: &str) -> SettingsModel {
    let (config, errors) = parse_both(text, &Config::default());
    SettingsModel::new(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    )
    .with_platform(Platform::Linux)
}

fn set(path: &[&str], value: Value) -> Vec<Change> {
    vec![Change::Set(owned(path), value)]
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

#[test]
fn the_default_layout_can_be_chosen_ahead_of_the_layout_startup() {
    assert!(model("").field_enabled(Field::DefaultLayout));
    let m = model("[window]\nstartup = \"layout\"\n");
    assert!(m.field_enabled(Field::DefaultLayout));
    assert_eq!(m.choices(Field::DefaultLayout)[0].value, "");
    assert_eq!(
        m.edit(Field::DefaultLayout, Input::Choice("dev".to_owned())),
        Ok(set(&["layouts", "default"], Value::Text("dev".into())))
    );
}

#[test]
fn the_groups_of_a_section_are_its_fields_in_order() {
    for section in Section::ALL {
        let grouped: Vec<Field> = section_groups(section)
            .iter()
            .flat_map(|(_, fields)| fields.iter().copied())
            .collect();
        assert_eq!(grouped, section_fields(section), "{section:?}");
    }
}

#[test]
fn every_field_is_in_one_section_and_some_effects_also_with_what_they_change() {
    for field in Field::ALL {
        let sections: Vec<_> = Section::ALL
            .into_iter()
            .filter(|&section| section_fields(section).contains(&field))
            .collect();
        match field {
            Field::EffectsCursor => {
                assert_eq!(sections, [Section::Cursor, Section::Effects]);
            }
            Field::EffectsWindow | Field::EffectsWindowScope => {
                assert_eq!(sections, [Section::Effects, Section::Window]);
            }
            _ => assert_eq!(sections.len(), 1, "{field:?}"),
        }
    }
}

#[test]
fn every_key_of_a_field_is_read_by_the_configuration() {
    // A key the parser does not know would be reported as unknown.
    for field in Field::ALL {
        let Some(path) = path(field) else { continue };
        let m = model(&format!("{} = 1", config::key_path(path)));
        assert!(m.unknown_keys().is_empty(), "{field:?}");
    }
}

#[test]
fn every_key_of_a_field_is_documented_in_the_default_file() {
    let mut section = String::new();
    let mut documented = Vec::new();
    for line in config::DEFAULT_CONFIG.lines() {
        let line = line.trim_start_matches('#').trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.to_owned();
        } else if let Some((key, _)) = line.split_once(" = ") {
            documented.push(if section.is_empty() {
                key.to_owned()
            } else {
                format!("{section}.{key}")
            });
        }
    }
    for field in Field::ALL {
        let Some(path) = path(field) else { continue };
        let key = config::key_path(path);
        assert!(
            documented.contains(&key),
            "{key} is missing from config.default.toml"
        );
    }
}

#[test]
fn fields_show_the_configured_values() {
    let m = model(
        r#"
language = "fr"
[font]
family = "Fira Code"
size = 16.5
[window]
startup_mode = "maximized"
width = 1200
height = 700
padding = 4.0
background_opacity = 0.9
progress = false
on_close = "keep"
remote_control = false
[scrollback]
lines = 500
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
[updates]
check = false
interval = "1w"
whats_new = false
[notifications]
program = false
command_finished = false
command_threshold = 25
bell = true
[notifications.rate_limit]
burst_count = 1500
per_second = 0.2
"#,
    );
    let texts = [
        (Field::Language, "fr"),
        (Field::FontFamily, "Fira Code"),
        (Field::FontSize, "16.5"),
        (Field::StartupMode, "maximized"),
        (Field::OnClose, "keep"),
        (Field::WindowWidth, "1,200"),
        (Field::WindowHeight, "700"),
        (Field::Padding, "4"),
        (Field::ScrollbackLines, "500"),
        (Field::CursorShape, "beam"),
        (Field::WordSeparators, " ,"),
        (Field::TabPosition, "left"),
        (Field::ThemeName, "gruvbox-dark"),
        (Field::UpdatesInterval, "1w"),
        (Field::NotificationsCommandThreshold, "25"),
        (Field::NotificationsBurstCount, "1,500"),
        (Field::NotificationsPerSecond, "0.2"),
    ];
    for (field, expected) in texts {
        assert_eq!(m.text(field), expected, "{field:?}");
    }
    assert!((m.number(Field::BackgroundOpacity) - 0.9).abs() < 1e-6);
    assert!(m.on(Field::CursorBlinking));
    assert!(!m.on(Field::KeyboardIme));
    assert!(!m.on(Field::UpdatesCheck));
    assert!(!m.on(Field::UpdatesWhatsNew));
    assert!(!m.on(Field::WindowProgress));
    assert!(!m.on(Field::RemoteControl));
    assert!(!m.on(Field::ThemeFollow));
    assert!(!m.on(Field::NotificationsProgram));
    assert!(!m.on(Field::NotificationsCommandFinished));
    assert!(m.on(Field::NotificationsBell));
    assert!(m.locked().is_none());
}

#[test]
fn defaults_show_the_built_in_values() {
    let m = model("");
    assert_eq!(m.text(Field::FontFamily), "");
    assert_eq!(m.text(Field::FontSize), "14");
    assert_eq!(m.text(Field::Language), "auto");
    assert_eq!(m.text(Field::UpdatesInterval), "auto");
    assert!(m.on(Field::UpdatesCheck));
    assert!(m.on(Field::UpdatesWhatsNew));
    assert!(m.on(Field::WindowProgress));
    assert!(m.on(Field::RemoteControl));
    assert_eq!(m.text(Field::WindowStartup), "fresh");
    assert_eq!(m.text(Field::OnClose), "ask");
    assert!(m.on(Field::KeyboardIme));
    assert!(m.on(Field::NotificationsProgram));
    assert!(m.on(Field::NotificationsCommandFinished));
    assert_eq!(m.text(Field::NotificationsCommandThreshold), "10");
    assert!(!m.on(Field::NotificationsBell));
    assert_eq!(m.text(Field::NotificationsBurstCount), "5");
    assert_eq!(m.text(Field::NotificationsPerSecond), "1");
}

#[test]
fn the_ime_remote_control_tips_and_file_paths_switches_show_and_write_their_key() {
    assert_eq!(
        section_fields(Section::Keyboard),
        &[
            Field::KeyboardIme,
            Field::KeyboardSequenceTimeout,
            Field::KeyboardKeyHintsDelay
        ]
    );
    assert_eq!(
        section_groups(Section::Window).last(),
        Some(&(
            Some(SettingsGroup::RemoteControl),
            &[Field::RemoteControl][..]
        ))
    );
    assert_eq!(section_fields(Section::Help), &[Field::HelpTips]);
    assert_eq!(
        section_fields(Section::Presentation),
        &[
            Field::PresentationTextSize,
            Field::PresentationShowKeys,
            Field::PresentationMuteNotifications,
            Field::PresentationMaskSecrets
        ]
    );
    assert_eq!(
        path(Field::PresentationTextSize),
        Some(&["presentation", "text_size"][..])
    );

    // All on by default.
    for (field, table, key) in [
        (Field::KeyboardIme, "keyboard", "ime"),
        (Field::RemoteControl, "window", "remote_control"),
        (Field::HelpTips, "help", "tips"),
        (Field::PresentationShowKeys, "presentation", "show_keys"),
        (
            Field::PresentationMuteNotifications,
            "presentation",
            "mute_notifications",
        ),
        (
            Field::PresentationMaskSecrets,
            "presentation",
            "mask_secrets",
        ),
        (Field::FilePaths, "links", "file_paths"),
        (Field::TabIcons, "tabs", "icons"),
        (Field::StandardMarks, "scrollback", "standard_marks"),
        (
            Field::SubshellIntegration,
            "scrollback",
            "subshell_integration",
        ),
    ] {
        assert_eq!(widget(field), Widget::Toggle, "{field:?}");
        assert_eq!(path(field), Some(&[table, key][..]));
        let m = model("");
        assert!(m.on(field), "{field:?}");
        assert_eq!(
            m.edit(field, Input::Toggle(false)),
            Ok(set(&[table, key], Value::Bool(false)))
        );
        let off = model(&format!("[{table}]\n{key} = false\n"));
        assert!(!off.on(field), "{field:?}");
        assert_eq!(
            off.edit(field, Input::Toggle(true)),
            Ok(set(&[table, key], Value::Bool(true)))
        );
    }
}

#[test]
fn blocks_section_has_one_toggle_per_header_element_and_failure_mark() {
    assert_eq!(
        section_fields(Section::Blocks),
        &[
            Field::BlocksShowDuration,
            Field::BlocksShowExitCode,
            Field::BlocksShowStartTime,
            Field::BlocksRerunButton,
            Field::BlocksCopyCommandButton,
            Field::BlocksCopyOutputButton,
            Field::BlocksMenuButton,
            Field::BlocksFailureDashes,
        ]
    );
    for (field, key) in [
        (Field::BlocksShowDuration, "show_duration"),
        (Field::BlocksShowExitCode, "show_exit_code"),
        (Field::BlocksShowStartTime, "show_start_time"),
        (Field::BlocksRerunButton, "rerun_button"),
        (Field::BlocksCopyCommandButton, "copy_command_button"),
        (Field::BlocksCopyOutputButton, "copy_output_button"),
        (Field::BlocksMenuButton, "menu_button"),
        (Field::BlocksFailureDashes, "failure_dashes"),
    ] {
        assert_eq!(widget(field), Widget::Toggle);
        assert_eq!(path(field), Some(&["blocks", key][..]));
        assert!(model("").on(field));
        let off = model(&format!("[blocks]\n{key} = false\n"));
        assert!(!off.on(field));
        assert_eq!(
            off.edit(field, Input::Toggle(true)),
            Ok(set(&["blocks", key], Value::Bool(true)))
        );
    }
}

#[test]
fn font_section_has_the_ligature_toggle_and_the_features_field() {
    assert_eq!(
        section_fields(Section::Font),
        &[
            Field::FontFamily,
            Field::FontSize,
            Field::FontLineHeight,
            Field::FontLetterSpacing,
            Field::FontLigatures,
            Field::FontFeatures,
            Field::FontBoldFamily,
            Field::FontBoldStyle,
            Field::FontItalicFamily,
            Field::FontItalicStyle,
            Field::FontBoldItalicFamily,
            Field::FontBoldItalicStyle,
        ]
    );
    assert_eq!(path(Field::FontLigatures), Some(&["font", "ligatures"][..]));
    assert_eq!(path(Field::FontFeatures), Some(&["font", "features"][..]));
    assert_eq!(widget(Field::FontLigatures), Widget::Toggle);
    assert_eq!(widget(Field::FontFeatures), Widget::Text);

    let defaults = model("");
    assert!(defaults.on(Field::FontLigatures));
    assert_eq!(defaults.text(Field::FontFeatures), "");
    assert_eq!(
        defaults.edit(Field::FontLigatures, Input::Toggle(false)),
        Ok(set(&["font", "ligatures"], Value::Bool(false)))
    );
    assert_eq!(
        defaults.edit(Field::FontLigatures, Input::Toggle(true)),
        Ok(Vec::new())
    );
    assert_eq!(
        defaults.edit(Field::FontFeatures, Input::Text("ss01 -calt".into())),
        Ok(set(&["font", "features"], text("ss01 -calt")))
    );
    assert_eq!(
        defaults.edit(Field::FontFeatures, Input::Text(String::new())),
        Ok(Vec::new())
    );

    // The features are shown in their canonical form.
    let m = model("[font]\nligatures = false\nfeatures = \"+ss01, calt=0 cv05=2\"");
    assert!(!m.on(Field::FontLigatures));
    assert_eq!(m.text(Field::FontFeatures), "ss01 -calt cv05=2");
}

#[test]
fn an_invalid_feature_is_an_error_of_the_features_field() {
    let m = model("[font]\nfeatures = \"ss01 toolong\"");
    let errors = m.field_errors(Field::FontFeatures);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("toolong"), "{errors:?}");
    assert!(m.field_errors(Field::FontLigatures).is_empty());
    assert!(m.section_errors(Section::Font).is_empty());
    assert!(m.other_errors().is_empty());
}

#[test]
fn notification_fields_write_their_key() {
    let m = model("");
    assert_eq!(
        m.edit(Field::NotificationsProgram, Input::Toggle(false)),
        Ok(set(&["notifications", "program"], Value::Bool(false)))
    );
    assert_eq!(
        m.edit(Field::NotificationsCommandFinished, Input::Toggle(false)),
        Ok(set(
            &["notifications", "command_finished"],
            Value::Bool(false)
        ))
    );
    assert_eq!(
        m.edit(Field::NotificationsBell, Input::Toggle(true)),
        Ok(set(&["notifications", "bell"], Value::Bool(true)))
    );
    assert_eq!(
        m.edit(
            Field::NotificationsCommandThreshold,
            Input::Text("30".into())
        ),
        Ok(set(
            &["notifications", "command_threshold"],
            Value::Integer(30)
        ))
    );
    assert_eq!(
        m.edit(
            Field::NotificationsCommandThreshold,
            Input::Text("10".into())
        ),
        Ok(Vec::new())
    );
    assert_eq!(
        m.edit(
            Field::NotificationsCommandThreshold,
            Input::Text("0".into())
        ),
        Err(InputError::AtLeast(1.0))
    );
    assert_eq!(
        m.edit(
            Field::NotificationsCommandThreshold,
            Input::Text("2.5".into())
        ),
        Err(InputError::NotAWholeNumber)
    );
    assert_eq!(
        section_fields(Section::Notifications),
        &[
            Field::NotificationsProgram,
            Field::NotificationsCommandFinished,
            Field::NotificationsCommandThreshold,
            Field::NotificationsBell,
            Field::NotificationsBurstCount,
            Field::NotificationsPerSecond,
        ]
    );
}

#[test]
fn notification_rate_limit_fields_write_their_nested_key() {
    let burst = |value| {
        set(
            &["notifications", "rate_limit", "burst_count"],
            Value::Integer(value),
        )
    };
    let rate = |value| {
        set(
            &["notifications", "rate_limit", "per_second"],
            Value::Float(value),
        )
    };
    let max = u32::MAX;
    let mut m = model("");
    let cases = [
        (Field::NotificationsBurstCount, "3", Ok(burst(3))),
        (Field::NotificationsBurstCount, "1", Ok(burst(1))),
        (Field::NotificationsBurstCount, "5", Ok(Vec::new())),
        (
            Field::NotificationsBurstCount,
            "0",
            Err(InputError::AtLeast(1.0)),
        ),
        (
            Field::NotificationsBurstCount,
            "2.5",
            Err(InputError::NotAWholeNumber),
        ),
        (
            Field::NotificationsBurstCount,
            "4294967295",
            Ok(burst(i64::from(max))),
        ),
        (
            Field::NotificationsBurstCount,
            "4294967296",
            Err(InputError::AtMost(f64::from(max))),
        ),
        (Field::NotificationsPerSecond, "0.2", Ok(rate(0.2))),
        (Field::NotificationsPerSecond, "0", Ok(rate(0.0))),
        (Field::NotificationsPerSecond, "1", Ok(Vec::new())),
        (
            Field::NotificationsPerSecond,
            "-1",
            Err(InputError::AtLeast(0.0)),
        ),
        (
            Field::NotificationsPerSecond,
            "inf",
            Err(InputError::NotANumber),
        ),
    ];
    for (field, typed, expected) in cases {
        assert_eq!(
            m.edit(field, Input::Text(typed.into())),
            expected,
            "{field:?} {typed}"
        );
    }
    m.set_lang(Lang::Fr);
    assert_eq!(
        m.edit(Field::NotificationsPerSecond, Input::Text("0,2".into())),
        Ok(rate(0.2))
    );
}

#[test]
fn notification_rate_limit_edits_are_read_back_from_the_file() {
    for before in ["", "[notifications]\nbell = true\n"] {
        let m = model(before);
        let mut changes = m
            .edit(Field::NotificationsBurstCount, Input::Text("3".into()))
            .unwrap();
        changes.extend(
            m.edit(Field::NotificationsPerSecond, Input::Text("0.2".into()))
                .unwrap(),
        );
        let (text, m) = apply(before, &changes);
        assert_eq!(m.text(Field::NotificationsBurstCount), "3", "{text}");
        assert_eq!(m.text(Field::NotificationsPerSecond), "0.2", "{text}");
        assert_eq!(m.on(Field::NotificationsBell), !before.is_empty());
        assert!(m.unknown_keys().is_empty(), "{text}");
    }
}

#[test]
fn notification_rate_limit_errors_go_under_their_field() {
    let m = model("[notifications.rate_limit]\nburst_count = 0\nper_second = -1\n");
    assert_eq!(m.field_errors(Field::NotificationsBurstCount).len(), 1);
    assert_eq!(m.field_errors(Field::NotificationsPerSecond).len(), 1);
    assert!(m.section_errors(Section::Notifications).is_empty());

    let m = model("[notifications]\nrate_limit = 3\n");
    assert_eq!(m.section_errors(Section::Notifications).len(), 1);
}

#[test]
fn quick_terminal_switch_shows_and_writes_its_key() {
    let m = model("");
    assert_eq!(
        section_fields(Section::QuickTerminal)[0],
        Field::QuickTerminalEnabled
    );
    assert_eq!(widget(Field::QuickTerminalEnabled), Widget::Toggle);
    assert!(!m.on(Field::QuickTerminalEnabled));
    assert_eq!(
        m.edit(Field::QuickTerminalEnabled, Input::Toggle(true)),
        Ok(set(&["quick_terminal", "enabled"], Value::Bool(true)))
    );
    assert!(model("[quick_terminal]\nenabled = true\n").on(Field::QuickTerminalEnabled));
}

#[test]
fn the_quick_terminal_switch_enables_its_other_fields() {
    let mut m = model("");
    assert!(m.field_enabled(Field::QuickTerminalEnabled));
    for &field in &section_fields(Section::QuickTerminal)[1..] {
        assert!(!m.field_enabled(field), "{field:?}");
    }
    assert!(m.field_enabled(Field::NotificationsBell));
    assert!(m.quick_terminal_disabled(Section::QuickTerminal));
    assert!(!m.quick_terminal_disabled(Section::Notifications));

    // Once written.
    let mut config = Config::default();
    config.quick_terminal.enabled = true;
    m.written(config, Vec::new());
    assert!(m.field_enabled(Field::QuickTerminalHotkey));

    let m = model("[quick_terminal]\nenabled = true\n");
    for &field in section_fields(Section::QuickTerminal) {
        assert!(m.field_enabled(field), "{field:?}");
    }
    assert!(!m.quick_terminal_disabled(Section::QuickTerminal));
}

#[test]
fn the_disabled_notice_gives_way_to_wayland_and_locked_files() {
    let mut m = model("");
    m.set_quick_supported(false);
    assert!(!m.quick_terminal_disabled(Section::QuickTerminal));
    let m = model("[quick_terminal\n");
    assert!(!m.quick_terminal_disabled(Section::QuickTerminal));
}

#[test]
fn quick_terminal_section_is_active_under_wayland_with_an_x_server() {
    let mut m = model("");
    m.set_quick_supported(crate::quick_terminal::supported(true, true));
    assert_eq!(m.unavailable(Section::QuickTerminal), None);
    m.set_quick_supported(crate::quick_terminal::supported(true, false));
    assert!(m.unavailable(Section::QuickTerminal).is_some());
}

#[test]
fn quick_terminal_fields_show_and_write_their_key() {
    let m = model(
        "[quick_terminal]\nhotkey = \"Ctrl+F12\"\nedge = \"left\"\nsize = 60\nscreen = \"HDMI-1\"\nanimation_ms = 0\nhide_on_focus_loss = false\nautostart = true\n",
    );
    assert_eq!(m.text(Field::QuickTerminalHotkey), "Ctrl+F12");
    assert_eq!(m.text(Field::QuickTerminalEdge), "left");
    assert_eq!(m.text(Field::QuickTerminalSize), "60");
    assert_eq!(m.text(Field::QuickTerminalScreen), "HDMI-1");
    assert_eq!(m.text(Field::QuickTerminalAnimation), "0");
    assert!(!m.on(Field::QuickTerminalHideOnFocusLoss));
    assert!(m.on(Field::QuickTerminalAutostart));
    let values: Vec<_> = m
        .choices(Field::QuickTerminalEdge)
        .into_iter()
        .map(|choice| choice.value)
        .collect();
    assert_eq!(values, ["top", "bottom", "left", "right"]);

    let m = model("");
    assert_eq!(m.text(Field::QuickTerminalScreen), "active");
    assert_eq!(
        m.edit(Field::QuickTerminalHotkey, Input::Text("Ctrl+`".into())),
        Ok(set(&["quick_terminal", "hotkey"], text("Ctrl+`")))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalEdge, Input::Choice("bottom".into())),
        Ok(set(&["quick_terminal", "edge"], text("bottom")))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalScreen, Input::Choice("primary".into())),
        Ok(set(&["quick_terminal", "screen"], text("primary")))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalHideOnFocusLoss, Input::Toggle(false)),
        Ok(set(
            &["quick_terminal", "hide_on_focus_loss"],
            Value::Bool(false)
        ))
    );
    assert!(!m.on(Field::QuickTerminalAutostart));
    assert_eq!(
        m.edit(Field::QuickTerminalAutostart, Input::Toggle(true)),
        Ok(set(&["quick_terminal", "autostart"], Value::Bool(true)))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalSize, Input::Text("100".into())),
        Ok(set(&["quick_terminal", "size"], Value::Integer(100)))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalSize, Input::Text("9".into())),
        Err(InputError::AtLeast(10.0))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalSize, Input::Text("101".into())),
        Err(InputError::AtMost(100.0))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalAnimation, Input::Text("0".into())),
        Ok(set(&["quick_terminal", "animation_ms"], Value::Integer(0)))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalAnimation, Input::Text("1001".into())),
        Err(InputError::AtMost(1000.0))
    );
}

#[test]
fn sequence_delays_are_bounded_numbers() {
    let m = model("");
    assert_eq!(m.text(Field::KeyboardSequenceTimeout), "5,000");
    assert_eq!(m.text(Field::KeyboardKeyHintsDelay), "500");
    assert_eq!(
        m.edit(Field::KeyboardSequenceTimeout, Input::Text("0".into())),
        Ok(set(&["keyboard", "sequence_timeout_ms"], Value::Integer(0)))
    );
    assert_eq!(
        m.edit(Field::KeyboardSequenceTimeout, Input::Text("60001".into())),
        Err(InputError::AtMost(60000.0))
    );
    assert_eq!(
        m.edit(Field::KeyboardKeyHintsDelay, Input::Text("10001".into())),
        Err(InputError::AtMost(10000.0))
    );
}

#[test]
fn quick_terminal_hotkey_is_a_shortcut_field_that_can_be_cleared() {
    assert_eq!(widget(Field::QuickTerminalHotkey), Widget::Shortcut);
    let m = model("[quick_terminal]\nhotkey = \"Ctrl+F12\"\n");
    assert_eq!(
        m.edit(Field::QuickTerminalHotkey, Input::Text(String::new())),
        Ok(set(&["quick_terminal", "hotkey"], text("")))
    );
    assert_eq!(
        m.edit(Field::QuickTerminalHotkey, Input::Text("Ctrl+F12".into())),
        Ok(Vec::new())
    );
}

#[test]
fn invalid_quick_terminal_hotkey_is_shown_under_its_field() {
    let m = model("[quick_terminal]\nhotkey = \"Hyper+X\"\n");
    assert_eq!(m.field_errors(Field::QuickTerminalHotkey).len(), 1);
    assert!(m.section_errors(Section::QuickTerminal).is_empty());
}

#[test]
fn quick_terminal_section_is_unavailable_only_without_support() {
    let mut m = model("");
    for section in Section::ALL {
        assert_eq!(m.unavailable(section), None, "{section:?}");
    }
    m.set_quick_supported(false);
    assert_eq!(
        m.unavailable(Section::QuickTerminal),
        Some(Msg::Settings(
            SettingsMsg::QuickTerminalUnavailableOnWayland
        ))
    );
    for section in Section::ALL
        .into_iter()
        .filter(|&s| s != Section::QuickTerminal)
    {
        assert_eq!(m.unavailable(section), None, "{section:?}");
    }
    assert!(m.locked().is_none());
    assert_eq!(
        section_fields(Section::QuickTerminal).last(),
        Some(&Field::QuickTerminalAutostart)
    );
}

#[test]
fn choice_toggle_and_text_edits_write_their_key() {
    let m = model("");
    assert_eq!(
        m.edit(Field::CursorShape, Input::Choice("beam".into())),
        Ok(set(&["cursor", "shape"], text("beam")))
    );
    assert_eq!(
        m.edit(Field::Language, Input::Choice("fr".into())),
        Ok(set(&["language"], text("fr")))
    );
    assert_eq!(
        m.edit(Field::FontFamily, Input::Choice("Fira Code".into())),
        Ok(set(&["font", "family"], text("Fira Code")))
    );
    assert_eq!(
        m.edit(Field::CursorBlinking, Input::Toggle(true)),
        Ok(set(&["cursor", "blinking"], Value::Bool(true)))
    );
    assert_eq!(
        m.edit(Field::KeyboardIme, Input::Toggle(false)),
        Ok(set(&["keyboard", "ime"], Value::Bool(false)))
    );
    assert_eq!(
        m.edit(Field::UpdatesCheck, Input::Toggle(false)),
        Ok(set(&["updates", "check"], Value::Bool(false)))
    );
    assert_eq!(
        m.edit(Field::UpdatesWhatsNew, Input::Toggle(false)),
        Ok(set(&["updates", "whats_new"], Value::Bool(false)))
    );
    assert_eq!(
        m.edit(Field::WindowProgress, Input::Toggle(false)),
        Ok(set(&["window", "progress"], Value::Bool(false)))
    );
    assert_eq!(
        m.edit(Field::WindowStartup, Input::Choice("session".into())),
        Ok(set(&["window", "startup"], text("session")))
    );
    assert_eq!(
        m.edit(Field::WordSeparators, Input::Text(" ;".into())),
        Ok(set(&["selection", "word_separators"], text(" ;")))
    );
    assert_eq!(
        m.edit(Field::ProgramWrite, Input::Choice("deny".into())),
        Ok(set(&["clipboard", "program_write"], text("deny")))
    );
    assert_eq!(
        m.edit(Field::ConfirmPaste, Input::Toggle(false)),
        Ok(set(&["clipboard", "confirm_paste"], Value::Bool(false)))
    );
    assert_eq!(
        m.edit(Field::ThemeName, Input::Choice("gruvbox-dark".into())),
        Ok(set(&["theme", "name"], text("gruvbox-dark")))
    );
    assert_eq!(
        m.edit(Field::UpdatesInterval, Input::Choice("6h".into())),
        Ok(set(&["updates", "interval"], text("6h")))
    );
}

#[test]
fn number_edits_write_their_key() {
    let m = model("");
    assert_eq!(
        m.edit(Field::FontSize, Input::Text(" 16 ".into())),
        Ok(set(&["font", "size"], Value::Float(16.0)))
    );
    assert_eq!(
        m.edit(Field::WindowWidth, Input::Text("1280".into())),
        Ok(set(&["window", "width"], Value::Integer(1280)))
    );
    assert_eq!(
        m.edit(Field::Padding, Input::Text("0".into())),
        Ok(set(&["window", "padding"], Value::Float(0.0)))
    );
    assert_eq!(
        m.edit(Field::ScrollbackLines, Input::Text("100000".into())),
        Ok(set(&["scrollback", "lines"], Value::Integer(100_000)))
    );
}

#[test]
fn slider_edits_are_rounded_to_their_step() {
    let m = model("");
    assert_eq!(
        m.edit(Field::BackgroundOpacity, Input::Number(0.854_321)),
        Ok(set(&["window", "background_opacity"], Value::Float(0.85)))
    );
    assert_eq!(
        m.edit(Field::BackgroundOpacity, Input::Number(1.2)),
        Ok(Vec::new()),
        "clamped to 1.0, the current value"
    );
}

#[test]
fn unchanged_values_write_nothing() {
    let m = model("[font]\nsize = 16.0");
    assert_eq!(
        m.edit(Field::FontSize, Input::Text("16".into())),
        Ok(vec![])
    );
    assert_eq!(
        m.edit(Field::CursorShape, Input::Choice("block".into())),
        Ok(vec![])
    );
    assert_eq!(
        m.edit(Field::CursorBlinking, Input::Toggle(false)),
        Ok(vec![])
    );
    assert_eq!(
        m.edit(Field::BackgroundOpacity, Input::Number(1.0)),
        Ok(vec![])
    );
}

#[test]
fn numbers_out_of_range_are_rejected() {
    let m = model("");
    let cases = [
        (Field::FontSize, "5.5", InputError::AtLeast(6.0)),
        (Field::FontSize, "73", InputError::AtMost(72.0)),
        (Field::FontSize, "big", InputError::NotANumber),
        (Field::FontSize, "NaN", InputError::NotANumber),
        (Field::FontSize, "", InputError::NotANumber),
        (Field::WindowWidth, "0", InputError::AtLeast(1.0)),
        (Field::WindowHeight, "600.5", InputError::NotAWholeNumber),
        (
            Field::WindowWidth,
            "5000000000",
            InputError::AtMost(f64::from(u32::MAX)),
        ),
        (Field::Padding, "-1", InputError::AtLeast(0.0)),
        (
            Field::ScrollbackLines,
            "100001",
            InputError::AtMost(100000.0),
        ),
    ];
    for (field, input, error) in cases {
        assert_eq!(
            m.edit(field, Input::Text(input.into())),
            Err(error),
            "{field:?} {input}"
        );
    }
}

#[test]
fn number_fields_are_written_and_typed_in_the_language_of_the_model() {
    let mut m = model("[font]\nsize = 16.5\n[window]\nwidth = 1280");
    m.set_lang(Lang::Fr);
    assert_eq!(m.text(Field::FontSize), "16,5");
    assert_eq!(m.text(Field::WindowWidth), "1\u{202f}280");
    // The decimal separator of the language or a point; the file keeps the point.
    for typed in ["13,5", "13.5"] {
        assert_eq!(
            m.edit(Field::FontSize, Input::Text(typed.into())),
            Ok(set(&["font", "size"], Value::Float(13.5))),
            "{typed}"
        );
    }
    // The shown value reads back unchanged.
    assert_eq!(
        m.edit(Field::WindowWidth, Input::Text(m.text(Field::WindowWidth))),
        Ok(vec![])
    );
    assert_eq!(
        m.edit(Field::WindowWidth, Input::Text("1 920".into())),
        Ok(set(&["window", "width"], Value::Integer(1920)))
    );
}

#[test]
fn errors_go_under_their_field() {
    let m =
        model("[font]\nsize = 100.0\n[window]\nwidth = 0\n[keybindings]\n\"Ctrl+X\" = \"nope\"");
    assert_eq!(m.field_errors(Field::FontSize).len(), 1);
    assert!(m.field_errors(Field::FontSize)[0].contains("font.size"));
    assert_eq!(m.field_errors(Field::WindowWidth).len(), 1);
    assert!(m.field_errors(Field::WindowHeight).is_empty());
    // A keybinding has no field: its error is shown in its section.
    assert_eq!(m.section_errors(Section::Keyboard).len(), 1);
    assert!(m.section_errors(Section::Font).is_empty());
    assert!(m.other_errors().is_empty());
    assert!(m.unknown_keys().is_empty());
}

#[test]
fn both_keyboard_tables_belong_to_the_keyboard_section() {
    assert_eq!(section_of_key("keyboard.ime"), Some(Section::Keyboard));
    assert_eq!(
        section_of_key("keybindings.Ctrl+X"),
        Some(Section::Keyboard)
    );
}

#[test]
fn a_section_that_is_not_a_table_is_a_section_error() {
    let m = model("font = 3");
    assert_eq!(m.section_errors(Section::Font), ["`font` must be a table"]);
    assert!(m.field_errors(Field::FontSize).is_empty());
}

#[test]
fn unknown_keys_are_listed_with_their_line() {
    let m = model("\nfoo = 1\n[font]\nweight = 3");
    let listed: Vec<_> = m
        .unknown_keys()
        .iter()
        .map(|unknown| (m.file_name(unknown.file), unknown.key, unknown.line))
        .collect();
    let name = || "config.toml".to_owned();
    assert_eq!(
        listed,
        [(name(), "foo", Some(2)), (name(), "font.weight", Some(4))]
    );
    assert!(m.field_errors(Field::FontFamily).is_empty());
    assert!(m.section_errors(Section::Font).is_empty());
}

fn unknown_error(file: &str, key: &str) -> ConfigError {
    ConfigError {
        file: PathBuf::from(file),
        line: Some(3),
        key: Some(key.into()),
        kind: ConfigErrorKind::UnknownKey,
        detail: Box::new(ConfigMsg::UnknownKey(key.into())),
    }
}

#[test]
fn unknown_keys_of_themes_and_profiles_are_listed_once_and_forgotten() {
    let theme = unknown_error("/c/themes/mine.toml", "colors.glow");
    let profile = unknown_error("/c/profiles/mine.toml", "shel");
    let mut m = SettingsModel::new(
        &Config::default(),
        &LoadErrors {
            config: Vec::new(),
            theme: vec![theme.clone()],
            // A profile using the theme reports its key again.
            profiles: vec![profile.clone(), theme.clone()],
        },
        Some(PathBuf::from("/c")),
        Appearance::DARK,
    );
    let names: Vec<_> = m
        .unknown_keys()
        .iter()
        .map(|unknown| (m.file_name(unknown.file), unknown.key))
        .collect();
    assert_eq!(
        names,
        [
            ("themes/mine.toml".to_owned(), "colors.glow"),
            ("profiles/mine.toml".to_owned(), "shel"),
        ]
    );
    // Listed once only: not repeated with the errors of their section.
    assert!(m.theme_errors().is_empty());
    assert!(m.profile_errors().is_empty());

    m.forget_unknown_key(&theme.file, "colors.glow");
    assert_eq!(m.unknown_keys().len(), 1);
    // The same key of another file stays.
    m.forget_unknown_key(&theme.file, "shel");
    assert_eq!(m.unknown_keys().len(), 1);
    m.forget_unknown_key(&profile.file, "shel");
    assert!(m.unknown_keys().is_empty());
}

#[test]
fn theme_errors_are_kept_apart() {
    let theme_error = ConfigError {
        file: PathBuf::from("/c/themes/mine.toml"),
        line: Some(3),
        key: Some("colors.foreground".into()),
        kind: ConfigErrorKind::InvalidValue,
        detail: Box::new(ConfigMsg::InvalidValue {
            path: "colors.foreground".into(),
            reason: ValueError::NotAColor("red".into()),
        }),
    };
    let m = SettingsModel::new(
        &Config::default(),
        &LoadErrors {
            config: Vec::new(),
            theme: vec![theme_error],
            ..Default::default()
        },
        None,
        Appearance::DARK,
    );
    assert_eq!(
        m.theme_errors(),
        ["mine.toml:3: invalid value for `colors.foreground`: `red` is not a \"#rrggbb\" color"]
    );
    assert!(m.other_errors().is_empty());
    assert!(m.section_errors(Section::Theme).is_empty());
}

#[test]
fn a_syntax_error_locks_until_a_valid_reload() {
    let mut m = model("[font]\nsize = 16.0");
    let previous = m.config().clone();
    let (config, errors) = Config::parse("[font\n", &previous, &file());
    m.refresh(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        Appearance::DARK,
    );
    let locked = m.locked().expect("locked by the syntax error");
    assert_eq!(locked.kind, ConfigErrorKind::Syntax);
    assert_eq!(locked.line, Some(1));
    // The previous values stay shown.
    assert_eq!(m.text(Field::FontSize), "16");

    let (config, errors) = Config::parse("[font]\nsize = 18.0", &previous, &file());
    m.refresh(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        Appearance::DARK,
    );
    assert!(m.locked().is_none());
    assert_eq!(m.text(Field::FontSize), "18");
}

#[test]
fn each_file_locks_only_its_own_settings() {
    let keybindings_error = ConfigError::read(
        PathBuf::from("/home/user/.config/graphene/keybindings.toml"),
        ConfigMsg::CannotRead("denied".into()),
    );
    let m = SettingsModel::new(
        &Config::default(),
        &LoadErrors {
            config: vec![keybindings_error],
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    );
    assert!(m.shortcuts_locked().is_some());
    assert!(m.locked().is_none());

    let m = SettingsModel::new(
        &Config::default(),
        &LoadErrors {
            config: vec![ConfigError::read(
                file(),
                ConfigMsg::CannotRead("denied".into()),
            )],
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    );
    assert!(m.shortcuts_locked().is_none());
    assert!(m.locked().is_some());
}

#[test]
fn following_the_appearance_writes_or_removes_light_and_dark() {
    let m = model("[theme]\nname = \"gruvbox-dark\"");
    assert!(m.visible(Field::ThemeName));
    assert!(!m.visible(Field::ThemeLight));
    assert_eq!(
        m.edit(Field::ThemeFollow, Input::Toggle(true)),
        Ok(vec![
            Change::Set(owned(&["theme", "light"]), text("gruvbox-dark")),
            Change::Set(owned(&["theme", "dark"]), text("gruvbox-dark")),
        ])
    );
    assert_eq!(m.edit(Field::ThemeFollow, Input::Toggle(false)), Ok(vec![]));

    let m = model("[theme]\nlight = \"graphene-day\"\ndark = \"graphene-night\"");
    assert!(m.on(Field::ThemeFollow));
    assert!(!m.visible(Field::ThemeName));
    assert!(m.visible(Field::ThemeDark));
    assert_eq!(m.text(Field::ThemeLight), "graphene-day");
    assert_eq!(
        m.edit(Field::ThemeFollow, Input::Toggle(false)),
        Ok(vec![
            Change::Remove(owned(&["theme", "light"])),
            Change::Remove(owned(&["theme", "dark"])),
        ])
    );
    assert_eq!(m.edit(Field::ThemeFollow, Input::Toggle(true)), Ok(vec![]));
    assert_eq!(
        m.edit(Field::ThemeLight, Input::Choice("gruvbox-light".into())),
        Ok(set(&["theme", "light"], text("gruvbox-light")))
    );
}

#[test]
fn half_set_appearance_themes_are_completed_or_removed() {
    let m = model("[theme]\nname = \"gruvbox-dark\"\nlight = \"graphene-day\"");
    assert!(!m.on(Field::ThemeFollow));
    assert_eq!(
        m.edit(Field::ThemeFollow, Input::Toggle(true)),
        Ok(vec![
            Change::Set(owned(&["theme", "light"]), text("graphene-day")),
            Change::Set(owned(&["theme", "dark"]), text("gruvbox-dark")),
        ])
    );
    assert_eq!(
        m.edit(Field::ThemeFollow, Input::Toggle(false)),
        Ok(vec![
            Change::Remove(owned(&["theme", "light"])),
            Change::Remove(owned(&["theme", "dark"])),
        ])
    );
}

#[test]
fn minimum_contrast_offers_three_levels_under_the_theme() {
    let m = model("");
    assert!(m.visible(Field::ThemeMinimumContrast));
    assert_eq!(widget(Field::ThemeMinimumContrast), Widget::Choice);
    assert_eq!(m.text(Field::ThemeMinimumContrast), "off");
    let values: Vec<String> = m
        .choices(Field::ThemeMinimumContrast)
        .into_iter()
        .map(|choice| choice.value)
        .collect();
    assert_eq!(values, ["off", "readable", "strong"]);
    assert_eq!(
        m.edit(Field::ThemeMinimumContrast, Input::Choice("strong".into())),
        Ok(set(&["theme", "minimum_contrast"], text("strong")))
    );
}

#[test]
fn quick_terminal_screen_offers_the_connected_screens() {
    assert_eq!(widget(Field::QuickTerminalScreen), Widget::Choice);
    let mut m = model("[quick_terminal]\nscreen = \"HDMI-1\"\n");
    m.set_screens(vec![
        "DP-2".into(),
        "active".into(),
        "DP-2".into(),
        String::new(),
        "eDP-1".into(),
    ]);
    let choices = m.choices(Field::QuickTerminalScreen);
    let values: Vec<_> = choices.iter().map(|choice| choice.value.as_str()).collect();
    assert_eq!(values, ["active", "primary", "DP-2", "eDP-1", "HDMI-1"]);
    assert_eq!(
        choices[0].label,
        Some(Msg::Settings(SettingsMsg::ActiveScreen))
    );
    assert_eq!(
        choices[1].label,
        Some(Msg::Settings(SettingsMsg::PrimaryScreen))
    );
    assert_eq!(choices[2].label, None);
    assert_eq!(
        m.edit(Field::QuickTerminalScreen, Input::Choice("DP-2".into())),
        Ok(set(&["quick_terminal", "screen"], text("DP-2")))
    );
}

#[test]
fn the_effects_are_read_and_written() {
    let m = model(
        "[effects]\ncursor = \"glide\"\nwindow = \"shaders/glow.wgsl\"\n\
             window_scope = \"interface\"\nanimated = true\n",
    );
    assert_eq!(m.selected(Field::EffectsCursor), "glide");
    assert_eq!(m.selected(Field::EffectsWindow), FILE_CHOICE);
    assert_eq!(m.text(Field::EffectsWindow), "shaders/glow.wgsl");
    assert_eq!(m.text(Field::EffectsWindowScope), "interface");
    assert!(m.on(Field::EffectsAnimated));
    assert!(!m.on(Field::EffectsReducedMotion));
    assert_eq!(
        m.edit(Field::EffectsCursor, Input::Choice("fade".into())),
        Ok(set(&["effects", "cursor"], text("fade")))
    );
    assert_eq!(
        m.edit(Field::EffectsWindow, Input::Choice("crt".into())),
        Ok(set(&["effects", "window"], text("crt")))
    );
    assert_eq!(
        m.edit(Field::EffectsWindowScope, Input::Choice("window".into())),
        Ok(set(&["effects", "window_scope"], text("window")))
    );
    assert_eq!(
        m.edit(Field::EffectsReducedMotion, Input::Toggle(true)),
        Ok(set(&["effects", "reduced_motion"], Value::Bool(true)))
    );
    assert_eq!(
        m.edit(Field::EffectsAnimated, Input::Toggle(false)),
        Ok(set(&["effects", "animated"], Value::Bool(false)))
    );
}

#[test]
fn a_user_shader_is_written_from_its_typed_path() {
    let m = model("");
    let typed = |text: &str| m.edit(Field::EffectsCursor, Input::Text(text.into()));
    let pick = Input::Choice(FILE_CHOICE.into());
    assert_eq!(m.edit(Field::EffectsCursor, pick), Ok(Vec::new()));
    assert_eq!(
        typed(" ~/glow.wgsl "),
        Ok(set(&["effects", "cursor"], text("~/glow.wgsl")))
    );
    assert_eq!(typed(""), Ok(Vec::new()));
    assert_eq!(typed("glide"), Err(InputError::NotAShaderFile));
    assert_eq!(typed("glow.glsl"), Err(InputError::NotAShaderFile));
}

#[test]
fn the_effect_lists_offer_the_built_in_effects_and_a_file() {
    let m = model("");
    let values = |field| -> Vec<String> {
        m.choices(field)
            .into_iter()
            .map(|choice| choice.value)
            .collect()
    };
    assert_eq!(
        values(Field::EffectsCursor),
        ["off", "glide", "fade", "file"]
    );
    assert_eq!(values(Field::EffectsWindow), ["off", "crt", "file"]);
    assert_eq!(
        values(Field::EffectsWindowScope),
        ["terminal", "interface", "window"]
    );
}

#[test]
fn the_effect_area_needs_a_window_effect() {
    assert!(!model("").field_enabled(Field::EffectsWindowScope));
    let m = model("[effects]\nwindow = \"crt\"\n");
    assert!(m.field_enabled(Field::EffectsWindowScope));
}

#[test]
fn choices_keep_the_current_value() {
    let mut m = model("[theme]\nname = \"gone\"\n[font]\nfamily = \"Missing Mono\"");
    m.set_font_families(vec!["Fira Code".into()]);
    let values = |field| -> Vec<String> {
        m.choices(field)
            .into_iter()
            .map(|choice| choice.value)
            .collect()
    };
    assert_eq!(values(Field::FontFamily), ["", "Fira Code", "Missing Mono"]);
    assert_eq!(
        m.choices(Field::FontFamily)[0].label,
        Some(Msg::Settings(SettingsMsg::SystemMonospace))
    );
    assert_eq!(
        values(Field::ThemeName).last().map(String::as_str),
        Some("gone")
    );
    assert_eq!(values(Field::CursorShape), ["block", "beam", "underline"]);
    assert_eq!(values(Field::OnClose), ["ask", "keep", "stop"]);
    assert_eq!(values(Field::ProgramWrite), ["allow", "ask", "deny"]);
    assert_eq!(
        values(Field::Language),
        ["auto", "en-US", "en-GB", "fr", "fr-CA", "es", "de", "it"]
    );
    assert_eq!(
        values(Field::UpdatesInterval).len(),
        UpdateInterval::VALUES.len()
    );
}

#[test]
fn enum_choices_write_their_value_and_show_a_translated_label() {
    let m = model("[cursor]\nshape = \"beam\"\n");
    let choices = m.choices(Field::CursorShape);
    let shown = |lang| -> Vec<UiText> {
        choices
            .iter()
            .map(|choice| i18n::text(lang, choice.label.as_ref().expect("label")))
            .collect()
    };
    assert_eq!(shown(Lang::EnUs), ["Block", "Beam", "Underline"]);
    assert_eq!(shown(Lang::Fr), ["Bloc", "Barre", "Soulignement"]);
    // The value written to the file does not change.
    assert_eq!(m.text(Field::CursorShape), "beam");
    assert_eq!(
        m.edit(Field::CursorShape, Input::Choice("underline".into())),
        Ok(set(&["cursor", "shape"], text("underline")))
    );
    for field in [
        Field::Language,
        Field::StartupMode,
        Field::OnClose,
        Field::TabPosition,
        Field::UpdatesInterval,
        Field::QuickTerminalEdge,
    ] {
        assert!(
            m.choices(field).iter().all(|choice| choice.label.is_some()),
            "{field:?}"
        );
    }
    let languages: Vec<_> = m
        .choices(Field::Language)
        .iter()
        .map(|choice| i18n::text(Lang::Fr, choice.label.as_ref().expect("label")))
        .collect();
    assert_eq!(
        languages,
        [
            "Langue du système",
            "English (US)",
            "English (UK)",
            "Français",
            "Français (Canada)",
            "Español",
            "Deutsch",
            "Italiano"
        ]
    );
}

#[test]
fn written_configuration_replaces_the_values_and_clears_the_write_error() {
    let mut m = model("");
    m.write_failed(&ConfigError {
        file: file(),
        line: None,
        key: None,
        kind: ConfigErrorKind::Write,
        detail: Box::new(ConfigMsg::CannotWrite("denied".into())),
    });
    assert_eq!(
        m.write_error().as_deref(),
        Some("config.toml: cannot write the file: denied")
    );
    m.set_lang(Lang::Fr);
    assert_eq!(
        m.write_error().as_deref(),
        Some("config.toml: impossible d'écrire le fichier : denied")
    );
    let (config, errors) = Config::parse("[font]\nsize = 20.0", m.config(), &file());
    m.written(config, errors);
    assert_eq!(m.text(Field::FontSize), "20");
    assert_eq!(m.write_error(), None);
}

fn shortcut(label: &str) -> Shortcut {
    Shortcut::parse(label).unwrap()
}

fn binding(keys: &str) -> Vec<String> {
    keybinding(keys)
}

/// The file `text` once `changes` are applied, and its model.
fn apply(text: &str, changes: &[Change]) -> (String, SettingsModel) {
    let mut edit = crate::config::edit::ConfigEdit::parse(text, &file()).unwrap();
    for change in changes {
        match change {
            Change::Set(path, value) => {
                let path: Vec<&str> = path.iter().map(String::as_str).collect();
                edit.set(&path, value.clone()).unwrap();
            }
            Change::Remove(path) => {
                let path: Vec<&str> = path.iter().map(String::as_str).collect();
                edit.remove(&path);
            }
            Change::AddTable(path) => {
                let path: Vec<&str> = path.iter().map(String::as_str).collect();
                edit.add_table(&path).unwrap();
            }
            Change::RenameMode { from, to } => edit.rename_mode(from, to),
        }
    }
    let text = edit.to_string();
    let m = model(&text);
    assert_eq!(m.errors.config, vec![], "{text}");
    (text, m)
}

fn labels(m: &SettingsModel, action: Action) -> Vec<String> {
    m.shortcut_rows()
        .into_iter()
        .find(|(a, _)| *a == action)
        .map(|(_, shortcuts)| {
            shortcuts
                .into_iter()
                .map(|s| s.label_on(Platform::current()))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_open_rules_are_written_as_inline_tables_and_read_back() {
    let rules = vec![
        OpenRule {
            extensions: vec!["png".into(), "jpg".into()],
            command: "gimp \"{file}\"".into(),
            mode: OpenMode::External,
        },
        OpenRule {
            extensions: vec!["md".into()],
            command: "nvim +{line} {file}".into(),
            mode: OpenMode::Auto,
        },
    ];
    for before in [
        "",
        "[links]\nfile_paths = false\nopen = []\n",
        "[[links.open]]\nextensions = [\"rs\"]\ncommand = \"hx\"\n\n[font]\nsize = 12\n",
        "[links]\nfile_paths = false\n\n[[links.open]]\nextensions = [\"rs\"]\ncommand = \"hx\"\n",
    ] {
        let change = model(before).set_open_rules(&rules).unwrap();
        let (text, m) = apply(before, &[change]);
        assert_eq!(m.open_rules(), rules, "{text}");
        assert_eq!(text.matches("extensions").count(), 2, "{text}");
        assert_eq!(text.matches("mode").count(), 1, "{text}");
        assert!(m.set_open_rules(&rules).is_none());

        let change = m.set_open_rules(&[]).unwrap();
        let (text, m) = apply(&text, &[change]);
        assert!(m.open_rules().is_empty(), "{text}");
    }
}

#[test]
fn hint_patterns_are_written_as_inline_tables_and_read_back() {
    let patterns = vec![HintPattern {
        name: "ticket".to_owned(),
        regex: "[A-Z]+-\\d+".to_owned(),
    }];
    let change = model("").set_hint_patterns(&patterns).unwrap();
    let Change::Set(path, value) = change else {
        panic!("{change:?}");
    };
    let mut document = toml_edit::DocumentMut::new();
    document["hints"] = toml_edit::table();
    document["hints"][path[1].as_str()] = toml_edit::Item::Value(value.into());
    let text = document.to_string();
    assert!(
        text.contains("patterns = [\n  { name = \"ticket\""),
        "{text}"
    );
    let m = model(&text);
    assert_eq!(m.hint_patterns(), patterns, "{text}");
    assert!(m.set_hint_patterns(&patterns).is_none());
}

#[test]
fn invalid_hint_patterns_and_open_rules_are_reported_in_their_section() {
    let m = model("[hints]\npatterns = [{ name = \"a\", regex = \"[\" }]\n");
    assert_eq!(m.section_errors(Section::Hints).len(), 1);
    assert!(m.hint_patterns().is_empty());

    let m = model("[links]\nopen = [{ extensions = [\"md\"], command = \"\" }]\n");
    assert_eq!(m.section_errors(Section::Links).len(), 1);
    assert!(m.open_rules().is_empty());
}

#[test]
fn a_typed_open_rule_says_what_it_lacks() {
    let parse = |extensions, command| parse_open_rule(extensions, command, OpenMode::Auto);
    assert_eq!(
        parse(" , ", "vim"),
        Err(Msg::Settings(SettingsMsg::OpenRuleNeedsExtensions))
    );
    assert_eq!(
        parse(".", "vim"),
        Err(Msg::Settings(SettingsMsg::OpenRuleNeedsExtensions))
    );
    assert_eq!(
        parse("md", "  "),
        Err(Msg::Settings(SettingsMsg::OpenRuleNeedsCommand))
    );
    assert_eq!(
        parse("md", "vim 'a"),
        Err(Msg::Settings(SettingsMsg::OpenRuleOpenQuote))
    );
    let rule = parse(".md txt,rs", " vim ").unwrap();
    assert_eq!(rule.extensions, ["md", "txt", "rs"]);
    assert_eq!(rule.command, "vim");
}

#[test]
fn shortcut_rows_show_the_defaults_with_the_file_applied() {
    let m = model("");
    let rows = m.shortcut_rows();
    let actions: Vec<Action> = rows.iter().map(|(action, _)| *action).collect();
    assert_eq!(&actions[..Action::ALL.len()], &Action::ALL);
    assert!(actions.contains(&Action::CommandPalette));
    assert!(actions.contains(&Action::GoToTab(9)));
    assert!(!actions.contains(&Action::GoToTab(10)));
    assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Copy"]);
    assert!(labels(&m, Action::EqualisePanes).is_empty());
    assert_eq!(labels(&m, Action::GoToTab(1)), ["Alt+1"]);

    let m = model(
        "[keybindings]\n\"Ctrl+Alt+C\" = \"copy\"\n\"Copy\" = \"none\"\n\"Alt+0\" = \"go_to_tab_10\"\n",
    );
    assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Ctrl+Alt+C"]);
    assert_eq!(labels(&m, Action::GoToTab(10)), ["Alt+0"]);
    assert_eq!(m.bound(shortcut("Copy")), None);
}

#[test]
fn removing_a_default_shortcut_writes_none() {
    let m = model("");
    let changes = m.remove_shortcut(Action::Copy, shortcut("Ctrl+Shift+C"));
    assert_eq!(changes, set(&["keybindings", "Ctrl+Shift+C"], text("none")));
    let (_, m) = apply("", &changes);
    assert_eq!(labels(&m, Action::Copy), ["Copy"]);
    assert_eq!(m.bound(shortcut("Ctrl+Shift+C")), None);
}

#[test]
fn removing_a_configured_shortcut_deletes_its_entry() {
    let file = "# mine\n[keybindings]\n\"Ctrl+Alt+T\" = \"new_tab\"\n\"F7\" = \"copy\"\n";
    let m = model(file);
    let changes = m.remove_shortcut(Action::NewTab, shortcut("Ctrl+Alt+T"));
    assert_eq!(changes, vec![Change::Remove(binding("Ctrl+Alt+T"))]);
    let (text, m) = apply(file, &changes);
    assert!(text.starts_with("# mine\n"), "{text}");
    assert_eq!(labels(&m, Action::NewTab), ["Ctrl+Shift+T"]);
    assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Copy", "F7"]);
    // A shortcut not bound to the action changes nothing.
    assert_eq!(m.remove_shortcut(Action::Paste, shortcut("F7")), vec![]);
}

#[test]
fn removing_an_entry_written_another_way_removes_every_spelling() {
    let file = "[keybindings]\n\"ctrl+shift+c\" = \"copy\"\n\"ctrl+alt+x\" = \"paste\"\n";
    let m = model(file);
    // The default `Ctrl+Shift+C`, also configured in lowercase.
    let changes = m.remove_shortcut(Action::Copy, shortcut("Ctrl+Shift+C"));
    let (text, m) = apply(file, &changes);
    assert!(!text.contains("ctrl+shift+c"), "{text}");
    assert_eq!(labels(&m, Action::Copy), ["Copy"]);
    let changes = m.remove_shortcut(Action::Paste, shortcut("Ctrl+Alt+X"));
    assert_eq!(changes, vec![Change::Remove(binding("ctrl+alt+x"))]);
}

#[test]
fn adding_a_shortcut_writes_its_label_and_action() {
    let m = model("");
    let changes = m.add_shortcut(Action::EqualisePanes, shortcut("Ctrl+Alt+E"));
    assert_eq!(
        changes,
        Ok(set(&["keybindings", "Ctrl+Alt+E"], text("equalise_panes")))
    );
    let (_, m) = apply("", &changes.unwrap());
    assert_eq!(labels(&m, Action::EqualisePanes), ["Ctrl+Alt+E"]);
    // Already bound to the action: nothing to write.
    assert_eq!(
        m.add_shortcut(Action::EqualisePanes, shortcut("Ctrl+Alt+E")),
        Ok(vec![])
    );
}

#[test]
fn restoring_a_removed_default_deletes_its_none_entry() {
    let file = "[keybindings]\n\"Ctrl+Shift+C\" = \"none\"\n";
    let m = model(file);
    let changes = m
        .add_shortcut(Action::Copy, shortcut("Ctrl+Shift+C"))
        .unwrap();
    assert_eq!(changes, vec![Change::Remove(binding("Ctrl+Shift+C"))]);
    let (_, m) = apply(file, &changes);
    assert_eq!(labels(&m, Action::Copy), ["Ctrl+Shift+C", "Copy"]);
}

#[test]
fn a_shortcut_bound_to_another_action_is_a_conflict_until_replaced() {
    let m = model("");
    let taken = shortcut("Ctrl+Shift+T");
    assert_eq!(
        m.add_shortcut(Action::NextTab, taken),
        Err(ShortcutConflict::Binding(Action::NewTab.into()))
    );
    let changes = m.replace_shortcut(Action::NextTab, taken);
    assert_eq!(
        changes,
        set(&["keybindings", "Ctrl+Shift+T"], text("next_tab"))
    );
    let (_, m) = apply("", &changes);
    assert_eq!(m.bound(taken), Some(Action::NextTab.into()));
    assert!(labels(&m, Action::NewTab).is_empty());
    assert_eq!(
        labels(&m, Action::NextTab),
        ["Ctrl+PageDown", "Ctrl+Shift+T"]
    );
}

#[test]
fn shortcuts_follow_a_written_configuration() {
    let mut m = model("");
    let (config, errors) = parse_both(
        "[keybindings]\n\"F7\" = \"detach_pane\"\n",
        &Config::default(),
    );
    m.written(config, errors);
    assert_eq!(labels(&m, Action::DetachPane), ["F7"]);
    m.refresh(&Config::default(), &LoadErrors::default(), Appearance::DARK);
    assert!(labels(&m, Action::DetachPane).is_empty());
}

/// A config directory of its own, holding the user themes `names` (each a copy of
/// `graphene-day` with another background).
fn theme_dir(test: &str, names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-settings-model-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(theme::THEMES_DIR)).unwrap();
    for name in names {
        std::fs::write(
            theme::user_file(&dir, name).unwrap(),
            "[colors]\nbackground = \"#123456\"\n",
        )
        .unwrap();
    }
    dir
}

/// The model of `text` with the user themes of `dir`, under `appearance`.
fn theme_model(text: &str, dir: &Path, appearance: Appearance) -> SettingsModel {
    let (config, errors) = parse_both(text, &Config::default());
    SettingsModel::new(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        Some(dir.to_path_buf()),
        appearance,
    )
}

const FOLLOWING: &str = "[theme]\nname = \"mine\"\nlight = \"mine\"\ndark = \"other\"\n";

#[test]
fn the_editor_shows_the_active_theme() {
    let dir = theme_dir("active", &["mine", "other"]);
    let m = theme_model(FOLLOWING, &dir, Appearance::DARK);
    assert_eq!(m.active_theme(), "other");
    assert_eq!(m.edited_theme(), "other");
    assert!(!m.edited_is_built_in());
    assert_eq!(
        m.edited_palette().background,
        Rgb {
            r: 0x12,
            g: 0x34,
            b: 0x56
        }
    );

    let m = theme_model("", &dir, Appearance::LIGHT);
    assert_eq!(m.edited_theme(), theme::DEFAULT_THEME);
    assert!(m.edited_is_built_in());
    assert_eq!(m.edited_palette(), theme::default_palette());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_edited_theme_is_independent_of_the_active_theme() {
    let dir = theme_dir("independent", &["mine"]);
    let mut m = theme_model("", &dir, Appearance::DARK);
    m.edit_theme("mine");
    assert_eq!(m.edited_theme(), "mine");
    assert_eq!(m.active_theme(), theme::DEFAULT_THEME);
    assert!(!m.edited_is_built_in());

    // A reload keeps it and reads its colors again.
    std::fs::write(
        theme::user_file(&dir, "mine").unwrap(),
        "[colors]\nbackground = \"#654321\"\n",
    )
    .unwrap();
    m.refresh(&Config::default(), &LoadErrors::default(), Appearance::DARK);
    assert_eq!(m.edited_theme(), "mine");
    assert_eq!(
        m.edited_palette().background,
        Rgb {
            r: 0x65,
            g: 0x43,
            b: 0x21
        }
    );

    m.edit_theme("graphene-day");
    assert!(m.edited_is_built_in());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_removed_edited_theme_falls_back_to_the_active_theme() {
    let dir = theme_dir("fallback", &["mine", "other"]);
    let mut m = theme_model("[theme]\nname = \"other\"\n", &dir, Appearance::DARK);
    m.edit_theme("mine");
    std::fs::remove_file(theme::user_file(&dir, "mine").unwrap()).unwrap();
    let config = m.config().clone();
    m.written(config, Vec::new());
    assert_eq!(m.edited_theme(), "other");
    assert!(!m.edited_is_built_in());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn set_color_changes_no_configuration() {
    let dir = theme_dir("set-color", &["mine"]);
    let m = theme_model("", &dir, Appearance::DARK);
    let op = ThemeOp::SetColor(ColorKey::SelectionForeground, None);
    assert_eq!(m.theme_op(op.clone()), Ok((Vec::new(), op)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicating_points_the_active_key_to_the_copy() {
    let dir = theme_dir("duplicate", &["mine", "other"]);
    let copy = ThemeOp::Duplicate("copy".to_owned());

    let m = theme_model("", &dir, Appearance::DARK);
    assert_eq!(
        m.theme_op(copy.clone()),
        Ok((set(&["theme", "name"], text("copy")), copy.clone()))
    );
    for (appearance, key) in [(Appearance::LIGHT, "light"), (Appearance::DARK, "dark")] {
        let m = theme_model(FOLLOWING, &dir, appearance);
        assert_eq!(
            m.theme_op(copy.clone()),
            Ok((set(&["theme", key], text("copy")), copy.clone()))
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renaming_moves_every_key_naming_the_edited_theme() {
    let dir = theme_dir("rename", &["mine", "other"]);
    let mut m = theme_model(FOLLOWING, &dir, Appearance::DARK);
    m.edit_theme("mine");
    let op = ThemeOp::Rename("renamed".to_owned());
    let (changes, returned) = m.theme_op(op.clone()).unwrap();
    assert_eq!(returned, op);
    assert_eq!(
        changes,
        [
            Change::Set(owned(&["theme", "name"]), text("renamed")),
            Change::Set(owned(&["theme", "light"]), text("renamed")),
        ]
    );

    // A theme no key names changes no configuration.
    let mut m = theme_model("", &dir, Appearance::DARK);
    m.edit_theme("other");
    assert_eq!(m.theme_op(op.clone()), Ok((Vec::new(), op)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn deleting_sets_the_keys_naming_the_edited_theme_back_to_the_default() {
    let dir = theme_dir("delete", &["mine", "other"]);
    let m = theme_model(FOLLOWING, &dir, Appearance::DARK);
    assert_eq!(m.edited_theme(), "other");
    assert_eq!(
        m.theme_op(ThemeOp::Delete),
        Ok((
            set(&["theme", "dark"], text(theme::DEFAULT_THEME)),
            ThemeOp::Delete
        ))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_a_choice_for_the_current_appearance_picks_the_theme() {
    let dir = theme_dir("picks", &["mine", "other"]);
    let m = theme_model(FOLLOWING, &dir, Appearance::DARK);
    let dark = set(&["theme", "dark"], text("mine"));
    assert!(m.picks_theme(&dark, &[]));
    assert!(m.picks_theme(&m.unlock_hidden_theme(), &[]));
    assert!(!m.picks_theme(&set(&["theme", "light"], text("other")), &[]));
    assert!(!m.picks_theme(&set(&["theme", "minimum_contrast"], text("strong")), &[]));
    let copy = m.theme_op(ThemeOp::Duplicate("copy".to_owned())).unwrap();
    assert!(m.picks_theme(&[], &[copy]));
    // Renaming and deleting keep the choice made.
    let rename = m.theme_op(ThemeOp::Rename("new".to_owned())).unwrap();
    let delete = m.theme_op(ThemeOp::Delete).unwrap();
    assert!(!m.picks_theme(&[], &[rename, delete]));

    // Not following the system, or turning it on, picks nothing.
    let m = theme_model("", &dir, Appearance::DARK);
    assert!(!m.picks_theme(&set(&["theme", "name"], text("mine")), &[]));
    let follow = m.edit(Field::ThemeFollow, Input::Toggle(true)).unwrap();
    assert!(!m.picks_theme(&follow, &[]));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn new_names_must_be_valid_and_free() {
    let dir = theme_dir("names", &["mine"]);
    let mut m = theme_model("", &dir, Appearance::DARK);
    m.edit_theme("mine");
    for op in [ThemeOp::Duplicate, ThemeOp::Rename] {
        for (name, error) in [
            ("", NameError::Empty),
            ("a/b", NameError::Invalid),
            (".hidden", NameError::Invalid),
            ("mine", NameError::Taken),
            ("graphene-day", NameError::Taken),
        ] {
            assert_eq!(m.theme_op(op(name.to_owned())), Err(error), "{name:?}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

const GREEN: Rgb = Rgb {
    r: 0,
    g: 0xff,
    b: 0,
};

#[test]
fn the_picked_color_of_the_active_theme_is_previewed() {
    let dir = theme_dir("preview", &["mine"]);
    let m = theme_model("[theme]\nname = \"mine\"\n", &dir, Appearance::DARK);
    assert_eq!(m.live_preview(None), None);
    let preview = m
        .live_preview(Some((ColorKey::Cursor, GREEN)))
        .expect("the edited theme is active");
    let mut expected = m.edited_palette().clone();
    expected.cursor = GREEN;
    assert_eq!(preview, expected);

    // Once written, the reload loads the same colors.
    crate::theme::edit::set_color(&dir, "mine", ColorKey::Cursor, Some(GREEN)).unwrap();
    assert_eq!(m.active_palette(), preview);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_theme_that_is_not_active_is_not_previewed() {
    let dir = theme_dir("no-preview", &["mine", "other"]);
    let mut m = theme_model("[theme]\nname = \"other\"\n", &dir, Appearance::DARK);
    m.edit_theme("mine");
    assert_eq!(m.live_preview(Some((ColorKey::Cursor, GREEN))), None);
    assert_eq!(m.active_palette(), theme::load("other", Some(&dir)).0);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn the_snippets_section_has_the_project_switch_and_reads_the_added_folders() {
    assert_eq!(section_fields(Section::Snippets), &[Field::SnippetsProject]);
    assert_eq!(widget(Field::SnippetsProject), Widget::Toggle);
    assert_eq!(
        reference(Field::SnippetsProject),
        (&["snippets"][..], "project")
    );
    let mut m = model("");
    assert!(m.on(Field::SnippetsProject));
    assert_eq!(
        m.edit(Field::SnippetsProject, Input::Toggle(false))
            .unwrap(),
        vec![Change::Set(
            vec!["snippets".into(), "project".into()],
            Value::Bool(false)
        )]
    );

    let dir = std::env::temp_dir().join(format!("graphene-model-snippets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("extra")).unwrap();
    std::fs::write(dir.join("extra/a.toml"), "command = \"a\"\n").unwrap();
    m.set_snippet_env(snippets::Env {
        global: Some(dir.join("global")),
        home: Some(dir.clone()),
        pane_dirs: Vec::new(),
        active_dir: Some(dir.join("extra")),
    });
    // The global root, not there yet, then the current folder while nothing is added.
    assert_eq!(m.snippet_roots().len(), 2);
    assert!(m.snippet_roots()[1].current);

    // The change adds the folder as typed; after the reload the root is read.
    let Ok(Some(change)) = m.add_snippet_folder("~/extra") else {
        panic!("the folder exists");
    };
    let (text, _) = apply("", &[change]);
    let (config, _) = parse_both(&text, &Config::default());
    m.written(config, Vec::new());
    assert_eq!(m.snippet_roots().len(), 2);
    assert_eq!(
        m.snippet_roots()[1].configured,
        Some(PathBuf::from("~/extra"))
    );
    assert_eq!(m.snippet_roots()[1].tree.files.len(), 1);
    // A folder of snippets is not offered another one inside.
    assert!(!m.snippet_roots()[1].current);
    assert_eq!(
        m.remove_snippet_folder(std::path::Path::new("~/extra")),
        Change::Set(
            vec!["snippets".into(), "folders".into()],
            Value::List(Vec::new())
        )
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_ssh_mode_and_hosts_write_their_keys() {
    let model = model("[ssh.hosts]\n\"deploy@prod.example.com\" = \"off\"\n");
    assert_eq!(model.text(Field::SshIntegration), "cache");
    assert_eq!(
        model.edit(Field::SshIntegration, Input::Choice("ask".to_owned())),
        Ok(set(&["ssh", "integration"], text("ask")))
    );
    assert_eq!(
        model.ssh_hosts().collect::<Vec<_>>(),
        [("deploy@prod.example.com", SshMode::Off)]
    );
    let host = "deploy@prod.example.com";
    assert_eq!(model.set_ssh_host(host, SshMode::Off), []);
    assert_eq!(
        model.set_ssh_host(host, SshMode::Ephemeral),
        set(&["ssh", "hosts", host], text("ephemeral"))
    );
    assert_eq!(
        model.remove_ssh_host(host),
        Change::Remove(owned(&["ssh", "hosts", host]))
    );
}

#[test]
fn a_new_ssh_host_is_trimmed_without_spaces_and_not_listed_yet() {
    let model = model("[ssh.hosts]\n\"prod\" = \"off\"\n");
    assert_eq!(model.new_ssh_host("  me@other "), Some("me@other"));
    for refused in ["", "   ", "two words", "prod"] {
        assert_eq!(model.new_ssh_host(refused), None, "{refused:?}");
    }
}

#[test]
fn the_default_profile_is_picked_among_the_profile_files() {
    let dir = std::env::temp_dir().join(format!("graphene-model-profiles-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/work.toml"), "").unwrap();
    let m = SettingsModel::new(
        &Config::default(),
        &LoadErrors::default(),
        Some(dir.clone()),
        Appearance::default(),
    );
    assert_eq!(m.text(Field::DefaultProfile), "");
    let choices: Vec<String> = m
        .choices(Field::DefaultProfile)
        .into_iter()
        .map(|choice| choice.value)
        .collect();
    assert_eq!(choices, ["", "work"]);
    assert_eq!(
        m.edit(Field::DefaultProfile, Input::Choice("work".to_owned()))
            .unwrap(),
        vec![Change::Set(
            vec!["profiles".into(), "default".into()],
            Value::Text("work".to_owned())
        )]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn profiles_and_rules_are_read_from_the_files_and_names_are_checked() {
    let dir = std::env::temp_dir().join(format!(
        "graphene-model-profile-files-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/work.toml"), "cwd = \"~/work\"\n").unwrap();
    std::fs::write(
            dir.join("config.toml"),
            "[[profiles.rules]]\nprofile = \"work\"\nwhen = \"dir ~\"\n\n[[profiles.rules]]\nprofile = \"gone\"\n",
        )
        .unwrap();
    let mut m = SettingsModel::new(
        &Config::default(),
        &LoadErrors::default(),
        Some(dir.clone()),
        Appearance::default(),
    );
    assert_eq!(m.profile_names(), ["work"]);
    // Paths stay as written.
    assert_eq!(
        m.profile("work").and_then(|profile| profile.cwd.clone()),
        Some(PathBuf::from("~/work"))
    );
    let rules: Vec<(&str, &str)> = m
        .rules()
        .iter()
        .map(|rule| (rule.profile.as_str(), rule.when.as_str()))
        .collect();
    // Faulty rules are shown too, to be fixed or removed.
    assert_eq!(rules, [("work", "dir ~"), ("gone", "")]);

    assert_eq!(m.new_profile_name(" prod "), Ok("prod".to_owned()));
    assert_eq!(m.new_profile_name("  "), Err(NameError::Empty));
    assert_eq!(m.new_profile_name("a/b"), Err(NameError::Invalid));
    assert_eq!(m.new_profile_name("work"), Err(NameError::Taken));

    std::fs::write(dir.join("profiles/prod.toml"), "").unwrap();
    m.written(Config::default(), Vec::new());
    assert_eq!(m.profile_names(), ["prod", "work"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_launch_is_bound_and_unbound_like_an_action() {
    let launch = Launch::NewTab("work".into());
    let taken = shortcut("F9");
    let m = model("");
    let changes = m.add_shortcut(launch.clone(), taken).unwrap();
    assert_eq!(
        changes,
        set(&["keybindings", "F9"], text("new_tab_profile:work"))
    );
    let m = model("[keybindings]\n\"F9\" = \"new_tab_profile:work\"\n");
    assert!(
        m.launch_rows()
            .contains(&(launch.clone(), vec![taken.into()]))
    );
    assert_eq!(
        m.add_shortcut(Action::Copy, taken),
        Err(ShortcutConflict::Binding(launch.clone().into()))
    );
    assert_eq!(
        m.remove_shortcut(launch, taken),
        vec![Change::Remove(keybinding("F9"))]
    );
}

#[test]
fn a_key_event_gives_the_action_of_the_configured_shortcuts() {
    let ctrl_shift = ModifiersState::CONTROL | ModifiersState::SHIFT;
    let action = |model: &SettingsModel, key: &str, code, mods| {
        model.action(&Key::Character(key.into()), PhysicalKey::Code(code), mods)
    };
    let config = Config::default();
    let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
        .with_platform(Platform::Linux);
    let search = Some(Action::OpenSearch);
    assert_eq!(action(&model, "F", KeyCode::KeyF, ctrl_shift), search);
    let config = Config {
        keybindings: BTreeMap::from([("Ctrl+Alt+Y".to_owned(), "open_search".to_owned())]),
        ..Config::default()
    };
    let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
        .with_platform(Platform::Linux);
    let ctrl_alt = ModifiersState::CONTROL | ModifiersState::ALT;
    assert_eq!(action(&model, "y", KeyCode::KeyY, ctrl_alt), search);
}

#[test]
fn the_assistant_fields_write_their_keys_and_list_the_providers() {
    let model =
        model("[ai.providers.b]\ntype = \"codex\"\n[ai.providers.a]\ntype = \"claude-code\"\n");
    assert_eq!(widget(Field::AiEnabled), Widget::Toggle);
    assert!(!model.on(Field::AiEnabled));
    assert_eq!(
        model.edit(Field::AiEnabled, Input::Toggle(true)),
        Ok(set(&["ai", "enabled"], Value::Bool(true)))
    );
    let choices: Vec<String> = model
        .choices(Field::AiProvider)
        .into_iter()
        .map(|choice| choice.value)
        .collect();
    assert_eq!(choices, ["", "@last-used", "a", "b"]);
    assert_eq!(
        model.edit(Field::AiProvider, Input::Choice("@last-used".to_owned())),
        Ok(set(&["ai", "provider"], text("@last-used")))
    );
    assert_eq!(
        model.edit(Field::AiProvider, Input::Choice("b".to_owned())),
        Ok(set(&["ai", "provider"], text("b")))
    );
    assert_eq!(model.entry_names(Section::Assistant), ["a", "b"]);
    let texts = model.box_texts(Section::Assistant);
    assert!(texts.contains(&Msg::Settings(SettingsMsg::AiSettings(AiText::Command))));
    assert!(!texts.contains(&Msg::Settings(SettingsMsg::AiSettings(AiText::Key))));
}

#[test]
fn the_clipboard_settings_have_their_own_box_in_the_selection_section() {
    assert_eq!(
        section_groups(Section::Selection).last(),
        Some(&(
            Some(SettingsGroup::Clipboard),
            &[Field::ProgramWrite, Field::ConfirmPaste][..]
        ))
    );
    assert_eq!(model("").text(Field::ProgramWrite), "allow");
    assert_eq!(
        model("[clipboard]\nprogram_write = \"ask\"\n").text(Field::ProgramWrite),
        "ask"
    );
    assert_eq!(model("").value(Field::ConfirmPaste), Value::Bool(true));
    assert_eq!(
        model("[clipboard]\nconfirm_paste = false\n").value(Field::ConfirmPaste),
        Value::Bool(false)
    );
}

#[test]
fn a_mac_model_writes_cmd_and_compares_with_the_mac_defaults() {
    let m = model("").with_platform(Platform::Mac);
    let changes = m.remove_shortcut(Action::NewTab, shortcut("Cmd+T"));
    assert_eq!(changes, set(&["keybindings", "Cmd+T"], text("none")));
    let changes = m.replace_shortcut(Action::NewTab, shortcut("Super+F7"));
    assert_eq!(changes, set(&["keybindings", "Cmd+F7"], text("new_tab")));
}

#[test]
fn line_height_and_letter_spacing_show_and_write_their_key() {
    let m = model("");
    assert_eq!(m.text(Field::FontLineHeight), "1.3");
    assert_eq!(m.text(Field::FontLetterSpacing), "0");
    assert_eq!(
        m.edit(Field::FontLineHeight, Input::Text("1.5".into())),
        Ok(set(&["font", "line_height"], Value::Float(1.5)))
    );
    assert_eq!(
        m.edit(Field::FontLetterSpacing, Input::Text("-1".into())),
        Ok(set(&["font", "letter_spacing"], Value::Float(-1.0)))
    );
    assert_eq!(
        m.edit(Field::FontLetterSpacing, Input::Text("11".into())),
        Err(InputError::AtMost(10.0))
    );
}

#[test]
fn the_fallback_list_is_written_whole_and_removed_when_empty() {
    let list = ["Symbols".to_owned(), "Emoji".to_owned()];
    let model = model("");
    assert_eq!(model.set_fallback(&[]), None);
    assert_eq!(
        model.set_fallback(&list),
        Some(Change::Set(
            owned(&["font", "fallback"]),
            Value::List(list.to_vec())
        ))
    );
    let model = self::model("[font]\nfallback = [\"Symbols\", \"Emoji\"]\n");
    assert_eq!(model.set_fallback(&list), None);
    assert_eq!(
        model.set_fallback(&[]),
        Some(Change::Remove(owned(&["font", "fallback"])))
    );
}

#[test]
fn the_styles_offered_are_those_of_the_family_of_the_face() {
    let mut m = model("[font]\nfamily = \"Main\"\nitalic_family = \"Other\"\n");
    m.set_font_families(vec!["Main".into(), "Other".into()]);
    let styles = |names: &[&str]| {
        names
            .iter()
            .map(|name| FaceStyle::parse(name).expect("a style"))
            .collect::<Vec<_>>()
    };
    m.set_font_styles(
        [
            ("Main".to_owned(), styles(&["Regular", "Bold"])),
            ("Other".to_owned(), styles(&["Light Italic"])),
            ("System".to_owned(), styles(&["Thin"])),
        ]
        .into(),
        Some("System".into()),
    );
    let values = |m: &SettingsModel, field| {
        m.choices(field)
            .into_iter()
            .map(|choice| choice.value)
            .collect::<Vec<_>>()
    };
    assert_eq!(values(&m, Field::FontBoldFamily), ["", "Main", "Other"]);
    assert_eq!(values(&m, Field::FontBoldStyle), ["", "Regular", "Bold"]);
    assert_eq!(values(&m, Field::FontItalicStyle), ["", "Light Italic"]);
    assert_eq!(
        m.choices(Field::FontBoldStyle)[0].label,
        Some(Msg::Settings(SettingsMsg::DefaultStyle {
            style: "Bold".into()
        }))
    );
    assert_eq!(
        m.edit(Field::FontBoldStyle, Input::Choice("Bold".into())),
        Ok(set(&["font", "bold_style"], text("Bold")))
    );
    // Without a family of its own nor a terminal font, those of the system one.
    let mut system = model("");
    system.set_font_styles(
        [("System".to_owned(), styles(&["Thin"]))].into(),
        Some("System".into()),
    );
    assert_eq!(values(&system, Field::FontBoldStyle), ["", "Thin"]);
}

#[test]
fn the_styles_of_the_fonts_are_read_from_their_faces() {
    let mut db = fontdb::Database::new();
    db.load_font_file(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/JetBrainsMono-Regular.ttf"
    ))
    .expect("test font is vendored");
    let styles = monospace_styles(&db);
    assert_eq!(
        styles.get("JetBrains Mono"),
        Some(&vec![FaceStyle::parse("Regular").unwrap()])
    );
}

/// A value of `field` which is not its default, as written in the file.
fn other_values(field: Field) -> Vec<toml_edit::Value> {
    let default = model("").default_value(field);
    let texts = [
        "Other",
        "Ctrl+Alt+Z",
        "Bold Italic",
        "last-used",
        "glow",
        "graphene-day",
        "/tmp/effect.wgsl",
        "primary",
    ];
    match widget(field) {
        Widget::Toggle => vec![(default != Value::Bool(true)).into()],
        Widget::Number(range) => {
            let bounds = [range.min, range.max.unwrap_or(range.min + 7.0)];
            bounds
                .into_iter()
                .map(|bound| {
                    if range.integer {
                        (bound as i64).into()
                    } else {
                        bound.into()
                    }
                })
                .collect()
        }
        Widget::Slider { min, max, .. } => vec![min.into(), max.into()],
        Widget::Choice | Widget::Text | Widget::Shortcut => {
            let fixed = options::spec(field).and_then(|option| match option.control {
                Control::Choice(Choices::Fixed(values)) => Some(values()),
                _ => None,
            });
            let names = fixed.map_or_else(Vec::new, |values| {
                values.into_iter().map(|(name, _)| name).collect()
            });
            names.into_iter().chain(texts).map(Into::into).collect()
        }
    }
}

/// `value` written at the key `path`.
fn with_key(path: &[&str], value: &toml_edit::Value) -> String {
    format!("{} = {value}\n", path.join("."))
}

#[test]
fn nothing_is_modified_without_a_key() {
    let model = model("");
    for field in Field::ALL {
        assert!(!model.is_modified(field), "{field:?}");
        assert_eq!(model.reset(field), vec![], "{field:?}");
    }
}

#[test]
fn a_field_is_modified_when_its_value_differs_from_the_default_and_reset_removes_its_key() {
    for field in Field::ALL {
        let appearance = matches!(field, Field::ThemeLight | Field::ThemeDark);
        let Some(path) = path(field).filter(|_| !appearance) else {
            continue;
        };
        let modified = other_values(field)
            .iter()
            .map(|value| model(&with_key(path, value)))
            .find(|model| model.is_modified(field));
        let modified = modified.unwrap_or_else(|| panic!("no other value for {field:?}"));
        assert_eq!(modified.reset(field), vec![Change::Remove(owned(path))]);
        // The key written with the default value is not marked.
        let default = match modified.default_value(field) {
            Value::Bool(on) => on.into(),
            Value::Integer(n) => n.into(),
            Value::Float(n) => n.into(),
            Value::Text(text) if !text.is_empty() => text.into(),
            _ => continue,
        };
        let written = model(&with_key(path, &default));
        assert!(!written.is_modified(field), "{field:?}: {default}");
    }
}

#[test]
fn the_appearance_toggle_carries_the_mark_of_the_light_and_dark_themes() {
    let removal = vec![
        Change::Remove(owned(&["theme", "light"])),
        Change::Remove(owned(&["theme", "dark"])),
    ];
    for toml in [
        "theme.light = \"graphene-day\"\ntheme.dark = \"graphene-night\"\n",
        "theme.light = \"graphene-day\"\n",
        "theme.dark = \"graphene-night\"\n",
    ] {
        let model = model(toml);
        assert!(model.is_modified(Field::ThemeFollow), "{toml}");
        assert!(!model.is_modified(Field::ThemeLight), "{toml}");
        assert!(!model.is_modified(Field::ThemeDark), "{toml}");
        assert_eq!(model.reset(Field::ThemeFollow), removal, "{toml}");
        assert_eq!(model.reset(Field::ThemeLight), vec![], "{toml}");
    }
}

#[test]
fn the_modified_fields_of_a_section_include_the_hidden_ones() {
    let model = model(concat!(
        "theme.light = \"graphene-day\"\n",
        "theme.dark = \"graphene-night\"\n",
        "theme.name = \"gruvbox-dark\"\n",
        "font.size = 20\n",
    ));
    assert!(!model.visible(Field::ThemeName));
    assert_eq!(
        model.modified_fields(Section::Theme),
        vec![Field::ThemeFollow, Field::ThemeName]
    );
    assert_eq!(model.modified_fields(Section::Font), vec![Field::FontSize]);
    assert_eq!(model.modified_fields(Section::Window), vec![]);
}
