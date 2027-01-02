//! The simple options of `config.toml`, each described once: its key, how it is edited,
//! its value and how it is read. The configuration reader and the settings window both
//! go through this table.

use toml::Spanned;
use toml::de::DeValue;

use super::reader::{Checked, Clamp, Reader, effect, non_empty, number, positive_size};
use super::{
    Config, CursorShape, EffectSource, FaceStyle, FontFace, FontFeatureList, Language,
    MAX_FONT_SIZE, MAX_KEY_HINTS_DELAY_MS, MAX_LETTER_SPACING, MAX_LINE_HEIGHT,
    MAX_PRESENTATION_TEXT_SIZE, MAX_QUICK_TERMINAL_ANIMATION_MS, MAX_QUICK_TERMINAL_SIZE,
    MAX_SCROLLBACK_LINES, MAX_SEQUENCE_TIMEOUT_MS, MIN_FONT_SIZE, MIN_LETTER_SPACING,
    MIN_LINE_HEIGHT, MIN_PRESENTATION_TEXT_SIZE, MIN_QUICK_TERMINAL_SIZE, MinimumContrast, OnClose,
    ProgramWrite, QuickTerminalEdge, QuickTerminalScreen, SshMode, StartupMode, TabPosition,
    UpdateInterval, WindowScope, WindowStartup,
};
use crate::i18n::{ChoiceMsg, SettingsField as Field, ValueError};
use crate::input::keybindings;

/// An option of the configuration.
pub(crate) struct OptionSpec {
    /// Its key in the file, table by table: `["scrollback", "lines"]`.
    pub(crate) path: &'static [&'static str],
    /// How it is edited.
    pub(crate) control: Control,
    /// Its value in a configuration.
    pub(crate) get: fn(&Config) -> Scalar,
    /// Reads its value from the file, with its validation and clamping.
    pub(super) read: ReadFn,
}

/// Stores the value of `key`, reported as `path`, in the configuration: the last
/// argument is the previous one, kept when the value is refused.
pub(super) type ReadFn =
    fn(&mut Reader<'_>, &Spanned<DeValue<'_>>, &[&str], &str, &mut Config, &Config);

/// How an option is edited.
#[derive(Clone, Copy)]
pub(crate) enum Control {
    Toggle,
    Number(NumberRange),
    Slider {
        min: f64,
        max: f64,
        step: f64,
    },
    Choice(Choices),
    Text,
    /// A keyboard shortcut.
    Shortcut,
}

/// The entries of a choice.
#[derive(Clone, Copy)]
pub(crate) enum Choices {
    /// Always the same: each value written to the file, with its label.
    Fixed(fn() -> Vec<(&'static str, ChoiceMsg)>),
    /// Depend on the machine or on other files: built by the settings window.
    Dynamic,
}

/// Accepted values of a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberRange {
    pub min: f64,
    pub max: Option<f64>,
    pub integer: bool,
}

/// The value of an option.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Scalar {
    Bool(bool),
    Integer(i64),
    Float(f64),
    Text(String),
}

/// The name of `value` in the `values` of an enum, empty when it has none.
fn name_of<T: PartialEq + Copy>(values: &[(&'static str, T)], value: T) -> &'static str {
    values
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("", |(name, _)| name)
}

fn labelled<T: Copy + Into<ChoiceMsg>>(
    values: &[(&'static str, T)],
) -> Vec<(&'static str, ChoiceMsg)> {
    values
        .iter()
        .map(|&(name, value)| (name, value.into()))
        .collect()
}

fn named<T: PartialEq + Copy>(values: &[(&'static str, T)], value: T) -> Scalar {
    Scalar::Text(name_of(values, value).to_owned())
}

/// The option of the file at `path`.
pub(crate) fn find(path: &[&str]) -> Option<&'static OptionSpec> {
    Field::ALL
        .into_iter()
        .filter_map(spec)
        .find(|option| option.path == path)
}

/// A value of an optional name: empty when none is set.
fn optional(name: Option<&str>) -> Scalar {
    Scalar::Text(name.unwrap_or_default().to_owned())
}

/// A whole number from `min` to `max`.
const fn whole(min: u32, max: u32) -> Control {
    Control::Number(NumberRange {
        min: min as f64,
        max: Some(max as f64),
        integer: true,
    })
}

/// A duration in milliseconds, brought back to `max` when above.
fn at_most(ms: u32, max: u32) -> Checked<u32> {
    if ms <= max {
        Checked::Valid(ms)
    } else {
        let clamp = Clamp::AboveMaximum {
            value: f64::from(ms),
            max: f64::from(max),
        };
        Checked::Clamped(max, clamp)
    }
}

/// The option edited by `field`; `None` for the appearance toggle, which has no key of
/// its own.
pub(crate) fn spec(field: Field) -> Option<&'static OptionSpec> {
    Some(match field {
        Field::Language => &LANGUAGE,
        Field::FontFamily => &FONT_FAMILY,
        Field::FontSize => &FONT_SIZE,
        Field::FontLineHeight => &FONT_LINE_HEIGHT,
        Field::FontLetterSpacing => &FONT_LETTER_SPACING,
        Field::FontLigatures => &FONT_LIGATURES,
        Field::FontFeatures => &FONT_FEATURES,
        Field::FontBoldFamily => &FONT_BOLD_FAMILY,
        Field::FontBoldStyle => &FONT_BOLD_STYLE,
        Field::FontItalicFamily => &FONT_ITALIC_FAMILY,
        Field::FontItalicStyle => &FONT_ITALIC_STYLE,
        Field::FontBoldItalicFamily => &FONT_BOLD_ITALIC_FAMILY,
        Field::FontBoldItalicStyle => &FONT_BOLD_ITALIC_STYLE,
        Field::StartupMode => &STARTUP_MODE,
        Field::WindowWidth => &WINDOW_WIDTH,
        Field::WindowHeight => &WINDOW_HEIGHT,
        Field::Padding => &PADDING,
        Field::BackgroundOpacity => &BACKGROUND_OPACITY,
        Field::WindowProgress => &WINDOW_PROGRESS,
        Field::WindowStartup => &WINDOW_STARTUP,
        Field::OnClose => &ON_CLOSE,
        Field::RemoteControl => &REMOTE_CONTROL,
        Field::ScrollbackLines => &SCROLLBACK_LINES,
        Field::StandardMarks => &STANDARD_MARKS,
        Field::SubshellIntegration => &SUBSHELL_INTEGRATION,
        Field::CursorShape => &CURSOR_SHAPE,
        Field::CursorBlinking => &CURSOR_BLINKING,
        Field::DefaultLayout => &DEFAULT_LAYOUT,
        Field::EffectsCursor => &EFFECTS_CURSOR,
        Field::EffectsWindow => &EFFECTS_WINDOW,
        Field::EffectsWindowScope => &EFFECTS_WINDOW_SCOPE,
        Field::EffectsAnimated => &EFFECTS_ANIMATED,
        Field::EffectsReducedMotion => &EFFECTS_REDUCED_MOTION,
        Field::KeyboardIme => &KEYBOARD_IME,
        Field::KeyboardSequenceTimeout => &KEYBOARD_SEQUENCE_TIMEOUT,
        Field::KeyboardKeyHintsDelay => &KEYBOARD_KEY_HINTS_DELAY,
        Field::WordSeparators => &WORD_SEPARATORS,
        Field::ProgramWrite => &PROGRAM_WRITE,
        Field::ConfirmPaste => &CONFIRM_PASTE,
        Field::FilePaths => &FILE_PATHS,
        Field::TabPosition => &TAB_POSITION,
        Field::TabIcons => &TAB_ICONS,
        Field::ThemeName => &THEME_NAME,
        Field::ThemeLight => &THEME_LIGHT,
        Field::ThemeDark => &THEME_DARK,
        Field::ThemeMinimumContrast => &THEME_MINIMUM_CONTRAST,
        Field::UpdatesCheck => &UPDATES_CHECK,
        Field::UpdatesInterval => &UPDATES_INTERVAL,
        Field::UpdatesWhatsNew => &UPDATES_WHATS_NEW,
        Field::NotificationsProgram => &NOTIFICATIONS_PROGRAM,
        Field::NotificationsCommandFinished => &NOTIFICATIONS_COMMAND_FINISHED,
        Field::NotificationsCommandThreshold => &NOTIFICATIONS_COMMAND_THRESHOLD,
        Field::NotificationsBell => &NOTIFICATIONS_BELL,
        Field::NotificationsBurstCount => &NOTIFICATIONS_BURST_COUNT,
        Field::NotificationsPerSecond => &NOTIFICATIONS_PER_SECOND,
        Field::QuickTerminalEnabled => &QUICK_TERMINAL_ENABLED,
        Field::QuickTerminalHotkey => &QUICK_TERMINAL_HOTKEY,
        Field::QuickTerminalEdge => &QUICK_TERMINAL_EDGE,
        Field::QuickTerminalSize => &QUICK_TERMINAL_SIZE,
        Field::QuickTerminalScreen => &QUICK_TERMINAL_SCREEN,
        Field::QuickTerminalAnimation => &QUICK_TERMINAL_ANIMATION,
        Field::QuickTerminalHideOnFocusLoss => &QUICK_TERMINAL_HIDE_ON_FOCUS_LOSS,
        Field::QuickTerminalAutostart => &QUICK_TERMINAL_AUTOSTART,
        Field::HistoryEnabled => &HISTORY_ENABLED,
        Field::HistoryMaxSizeMb => &HISTORY_MAX_SIZE_MB,
        Field::HistoryMaxAgeDays => &HISTORY_MAX_AGE_DAYS,
        Field::SnippetsProject => &SNIPPETS_PROJECT,
        Field::HelpTips => &HELP_TIPS,
        Field::PresentationTextSize => &PRESENTATION_TEXT_SIZE,
        Field::PresentationShowKeys => &PRESENTATION_SHOW_KEYS,
        Field::PresentationMuteNotifications => &PRESENTATION_MUTE_NOTIFICATIONS,
        Field::PresentationMaskSecrets => &PRESENTATION_MASK_SECRETS,
        Field::BlocksShowDuration => &BLOCKS_SHOW_DURATION,
        Field::BlocksShowExitCode => &BLOCKS_SHOW_EXIT_CODE,
        Field::BlocksShowStartTime => &BLOCKS_SHOW_START_TIME,
        Field::BlocksRerunButton => &BLOCKS_RERUN_BUTTON,
        Field::BlocksCopyCommandButton => &BLOCKS_COPY_COMMAND_BUTTON,
        Field::BlocksCopyOutputButton => &BLOCKS_COPY_OUTPUT_BUTTON,
        Field::BlocksMenuButton => &BLOCKS_MENU_BUTTON,
        Field::BlocksFailureDashes => &BLOCKS_FAILURE_DASHES,
        Field::SshIntegration => &SSH_INTEGRATION,
        Field::DefaultProfile => &DEFAULT_PROFILE,
        Field::AiEnabled => &AI_ENABLED,
        Field::AiProvider => &AI_PROVIDER,
        Field::ThemeFollow => return None,
    })
}

const LANGUAGE: OptionSpec = OptionSpec {
    path: &["language"],
    control: Control::Choice(Choices::Fixed(|| labelled(&Language::VALUES))),
    get: |config| named(&Language::VALUES, config.language),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.language,
            &previous.language,
            Checked::Valid,
        );
    },
};

const FONT_FAMILY: OptionSpec = OptionSpec {
    path: &["font", "family"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| Scalar::Text(config.font.family.clone().unwrap_or_default()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.family,
            &previous.font.family,
            |family: String| Checked::Valid(Some(family).filter(|f| !f.is_empty())),
        );
    },
};

const FONT_SIZE: OptionSpec = OptionSpec {
    path: &["font", "size"],
    control: Control::Number(NumberRange {
        min: MIN_FONT_SIZE as f64,
        max: Some(MAX_FONT_SIZE as f64),
        integer: false,
    }),
    get: |config| Scalar::Float(f64::from(config.font.size)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.size,
            &previous.font.size,
            |size| within(size, MIN_FONT_SIZE, MAX_FONT_SIZE),
        );
    },
};

/// A number from `min` to `max`, brought back to the nearest bound when outside.
fn within(value: f32, min: f32, max: f32) -> Checked<f32> {
    if !value.is_finite() {
        Checked::Invalid(ValueError::NotANumber)
    } else if (min..=max).contains(&value) {
        Checked::Valid(value)
    } else {
        let clamped = value.clamp(min, max);
        let clamp = Clamp::out_of_range(number(value), number(min), number(max), number(clamped));
        Checked::Clamped(clamped, clamp)
    }
}

const FONT_LINE_HEIGHT: OptionSpec = OptionSpec {
    path: &["font", "line_height"],
    control: Control::Number(NumberRange {
        min: MIN_LINE_HEIGHT as f64,
        max: Some(MAX_LINE_HEIGHT as f64),
        integer: false,
    }),
    get: |config| Scalar::Float(number(config.font.line_height)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.line_height,
            &previous.font.line_height,
            |height| within(height, MIN_LINE_HEIGHT, MAX_LINE_HEIGHT),
        );
    },
};

const FONT_LETTER_SPACING: OptionSpec = OptionSpec {
    path: &["font", "letter_spacing"],
    control: Control::Number(NumberRange {
        min: MIN_LETTER_SPACING as f64,
        max: Some(MAX_LETTER_SPACING as f64),
        integer: false,
    }),
    get: |config| Scalar::Float(number(config.font.letter_spacing)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.letter_spacing,
            &previous.font.letter_spacing,
            |spacing| within(spacing, MIN_LETTER_SPACING, MAX_LETTER_SPACING),
        );
    },
};

const FONT_BOLD_FAMILY: OptionSpec = OptionSpec {
    path: &["font", "bold_family"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| optional(config.font.faces[FontFace::Bold].family.as_deref()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.faces[FontFace::Bold].family,
            &previous.font.faces[FontFace::Bold].family,
            |family: String| Checked::Valid(Some(family).filter(|f| !f.is_empty())),
        );
    },
};

const FONT_BOLD_STYLE: OptionSpec = OptionSpec {
    path: &["font", "bold_style"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| face_style(config.font.faces[FontFace::Bold].style),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.faces[FontFace::Bold].style,
            &previous.font.faces[FontFace::Bold].style,
            read_face_style,
        );
    },
};

const FONT_ITALIC_FAMILY: OptionSpec = OptionSpec {
    path: &["font", "italic_family"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| optional(config.font.faces[FontFace::Italic].family.as_deref()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.faces[FontFace::Italic].family,
            &previous.font.faces[FontFace::Italic].family,
            |family: String| Checked::Valid(Some(family).filter(|f| !f.is_empty())),
        );
    },
};

const FONT_ITALIC_STYLE: OptionSpec = OptionSpec {
    path: &["font", "italic_style"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| face_style(config.font.faces[FontFace::Italic].style),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.faces[FontFace::Italic].style,
            &previous.font.faces[FontFace::Italic].style,
            read_face_style,
        );
    },
};

const FONT_BOLD_ITALIC_FAMILY: OptionSpec = OptionSpec {
    path: &["font", "bold_italic_family"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| optional(config.font.faces[FontFace::BoldItalic].family.as_deref()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.faces[FontFace::BoldItalic].family,
            &previous.font.faces[FontFace::BoldItalic].family,
            |family: String| Checked::Valid(Some(family).filter(|f| !f.is_empty())),
        );
    },
};

const FONT_BOLD_ITALIC_STYLE: OptionSpec = OptionSpec {
    path: &["font", "bold_italic_style"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| face_style(config.font.faces[FontFace::BoldItalic].style),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.faces[FontFace::BoldItalic].style,
            &previous.font.faces[FontFace::BoldItalic].style,
            read_face_style,
        );
    },
};

/// A style of a face as written in the file, empty when unset.
fn face_style(style: Option<FaceStyle>) -> Scalar {
    Scalar::Text(style.map(|style| style.to_string()).unwrap_or_default())
}

/// A style of a face: empty is unset.
pub(super) fn read_face_style(text: String) -> Checked<Option<FaceStyle>> {
    if text.is_empty() {
        return Checked::Valid(None);
    }
    match FaceStyle::parse(&text) {
        Some(style) => Checked::Valid(Some(style)),
        None => Checked::Invalid(ValueError::FontStyle(text)),
    }
}

const FONT_LIGATURES: OptionSpec = OptionSpec {
    path: &["font", "ligatures"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.font.ligatures),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.ligatures,
            &previous.font.ligatures,
            Checked::Valid,
        );
    },
};

const FONT_FEATURES: OptionSpec = OptionSpec {
    path: &["font", "features"],
    control: Control::Text,
    get: |config| Scalar::Text(config.font.features.to_string()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.font.features,
            &previous.font.features,
            |features: String| match FontFeatureList::parse(&features) {
                Ok(features) => Checked::Valid(features),
                Err(reason) => Checked::Invalid(reason),
            },
        );
    },
};

const STARTUP_MODE: OptionSpec = OptionSpec {
    path: &["window", "startup_mode"],
    control: Control::Choice(Choices::Fixed(|| labelled(&StartupMode::VALUES))),
    get: |config| named(&StartupMode::VALUES, config.window.startup_mode),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.startup_mode,
            &previous.window.startup_mode,
            Checked::Valid,
        );
    },
};

/// A side of the window, in pixels.
const WINDOW_SIDE: Control = Control::Number(NumberRange {
    min: 1.0,
    max: Some(u32::MAX as f64),
    integer: true,
});

const WINDOW_WIDTH: OptionSpec = OptionSpec {
    path: &["window", "width"],
    control: WINDOW_SIDE,
    get: |config| Scalar::Integer(i64::from(config.window.width)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.width,
            &previous.window.width,
            positive_size,
        );
    },
};

const WINDOW_HEIGHT: OptionSpec = OptionSpec {
    path: &["window", "height"],
    control: WINDOW_SIDE,
    get: |config| Scalar::Integer(i64::from(config.window.height)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.height,
            &previous.window.height,
            positive_size,
        );
    },
};

const PADDING: OptionSpec = OptionSpec {
    path: &["window", "padding"],
    control: Control::Number(NumberRange {
        min: 0.0,
        max: None,
        integer: false,
    }),
    get: |config| Scalar::Float(f64::from(config.window.padding)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.padding,
            &previous.window.padding,
            |padding: f32| {
                if padding.is_finite() && padding >= 0.0 {
                    Checked::Valid(padding)
                } else {
                    Checked::Invalid(ValueError::NotNegative)
                }
            },
        );
    },
};

const BACKGROUND_OPACITY: OptionSpec = OptionSpec {
    path: &["window", "background_opacity"],
    control: Control::Slider {
        min: 0.0,
        max: 1.0,
        step: 0.01,
    },
    get: |config| Scalar::Float(f64::from(config.window.background_opacity)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.background_opacity,
            &previous.window.background_opacity,
            |opacity: f32| {
                if !opacity.is_finite() {
                    Checked::Invalid(ValueError::NotANumber)
                } else if (0.0..=1.0).contains(&opacity) {
                    Checked::Valid(opacity)
                } else {
                    let clamped = opacity.clamp(0.0, 1.0);
                    let clamp = Clamp::out_of_range(number(opacity), 0.0, 1.0, number(clamped));
                    Checked::Clamped(clamped, clamp)
                }
            },
        );
    },
};

const WINDOW_PROGRESS: OptionSpec = OptionSpec {
    path: &["window", "progress"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.window.progress),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.progress,
            &previous.window.progress,
            Checked::Valid,
        );
    },
};

const WINDOW_STARTUP: OptionSpec = OptionSpec {
    path: &["window", "startup"],
    control: Control::Choice(Choices::Fixed(|| labelled(&WindowStartup::VALUES))),
    get: |config| named(&WindowStartup::VALUES, config.window.startup),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.startup,
            &previous.window.startup,
            Checked::Valid,
        );
    },
};

const ON_CLOSE: OptionSpec = OptionSpec {
    path: &["window", "on_close"],
    control: Control::Choice(Choices::Fixed(|| labelled(&OnClose::VALUES))),
    get: |config| named(&OnClose::VALUES, config.window.on_close),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.on_close,
            &previous.window.on_close,
            Checked::Valid,
        );
    },
};

const REMOTE_CONTROL: OptionSpec = OptionSpec {
    path: &["window", "remote_control"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.window.remote_control),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.window.remote_control,
            &previous.window.remote_control,
            Checked::Valid,
        );
    },
};

const SCROLLBACK_LINES: OptionSpec = OptionSpec {
    path: &["scrollback", "lines"],
    control: Control::Number(NumberRange {
        min: 0.0,
        max: Some(MAX_SCROLLBACK_LINES as f64),
        integer: true,
    }),
    get: |config| Scalar::Integer(config.scrollback_lines as i64),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.scrollback_lines,
            &previous.scrollback_lines,
            |lines: usize| {
                if lines <= MAX_SCROLLBACK_LINES {
                    Checked::Valid(lines)
                } else {
                    let clamp = Clamp::AboveMaximum {
                        value: lines as f64,
                        max: MAX_SCROLLBACK_LINES as f64,
                    };
                    Checked::Clamped(MAX_SCROLLBACK_LINES, clamp)
                }
            },
        );
    },
};

const STANDARD_MARKS: OptionSpec = OptionSpec {
    path: &["scrollback", "standard_marks"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.standard_marks),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.standard_marks,
            &previous.standard_marks,
            Checked::Valid,
        );
    },
};

const SUBSHELL_INTEGRATION: OptionSpec = OptionSpec {
    path: &["scrollback", "subshell_integration"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.subshell_integration),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.subshell_integration,
            &previous.subshell_integration,
            Checked::Valid,
        );
    },
};

const CURSOR_SHAPE: OptionSpec = OptionSpec {
    path: &["cursor", "shape"],
    control: Control::Choice(Choices::Fixed(|| labelled(&CursorShape::VALUES))),
    get: |config| named(&CursorShape::VALUES, config.cursor.shape),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.cursor.shape,
            &previous.cursor.shape,
            Checked::Valid,
        );
    },
};

const CURSOR_BLINKING: OptionSpec = OptionSpec {
    path: &["cursor", "blinking"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.cursor.blinking),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.cursor.blinking,
            &previous.cursor.blinking,
            Checked::Valid,
        );
    },
};

const DEFAULT_LAYOUT: OptionSpec = OptionSpec {
    path: &["layouts", "default"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| optional(config.layouts.default.as_deref()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.layouts.default,
            &previous.layouts.default,
            |name: String| Checked::Valid(Some(name).filter(|name| !name.is_empty())),
        );
    },
};

const EFFECTS_CURSOR: OptionSpec = OptionSpec {
    path: &["effects", "cursor"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| Scalar::Text(config.effects.cursor.name(&EffectSource::CURSOR_VALUES)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.effects.cursor,
            &previous.effects.cursor,
            |name: String| effect(name, &EffectSource::CURSOR_VALUES, &previous.effects.cursor),
        );
    },
};

const EFFECTS_WINDOW: OptionSpec = OptionSpec {
    path: &["effects", "window"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| Scalar::Text(config.effects.window.name(&EffectSource::WINDOW_VALUES)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.effects.window,
            &previous.effects.window,
            |name: String| effect(name, &EffectSource::WINDOW_VALUES, &previous.effects.window),
        );
    },
};

const EFFECTS_WINDOW_SCOPE: OptionSpec = OptionSpec {
    path: &["effects", "window_scope"],
    control: Control::Choice(Choices::Fixed(|| labelled(&WindowScope::VALUES))),
    get: |config| named(&WindowScope::VALUES, config.effects.window_scope),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.effects.window_scope,
            &previous.effects.window_scope,
            Checked::Valid,
        );
    },
};

const EFFECTS_ANIMATED: OptionSpec = OptionSpec {
    path: &["effects", "animated"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.effects.animated),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.effects.animated,
            &previous.effects.animated,
            Checked::Valid,
        );
    },
};

const EFFECTS_REDUCED_MOTION: OptionSpec = OptionSpec {
    path: &["effects", "reduced_motion"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.effects.reduced_motion),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.effects.reduced_motion,
            &previous.effects.reduced_motion,
            Checked::Valid,
        );
    },
};

const KEYBOARD_IME: OptionSpec = OptionSpec {
    path: &["keyboard", "ime"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.keyboard.ime),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.keyboard.ime,
            &previous.keyboard.ime,
            Checked::Valid,
        );
    },
};

const KEYBOARD_SEQUENCE_TIMEOUT: OptionSpec = OptionSpec {
    path: &["keyboard", "sequence_timeout_ms"],
    control: whole(0, MAX_SEQUENCE_TIMEOUT_MS),
    get: |config| Scalar::Integer(i64::from(config.keyboard.sequence_timeout_ms)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.keyboard.sequence_timeout_ms,
            &previous.keyboard.sequence_timeout_ms,
            |ms: u32| at_most(ms, MAX_SEQUENCE_TIMEOUT_MS),
        );
    },
};

const KEYBOARD_KEY_HINTS_DELAY: OptionSpec = OptionSpec {
    path: &["keyboard", "key_hints_delay_ms"],
    control: whole(0, MAX_KEY_HINTS_DELAY_MS),
    get: |config| Scalar::Integer(i64::from(config.keyboard.key_hints_delay_ms)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.keyboard.key_hints_delay_ms,
            &previous.keyboard.key_hints_delay_ms,
            |ms: u32| at_most(ms, MAX_KEY_HINTS_DELAY_MS),
        );
    },
};

const WORD_SEPARATORS: OptionSpec = OptionSpec {
    path: &["selection", "word_separators"],
    control: Control::Text,
    get: |config| Scalar::Text(config.word_separators.clone()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.word_separators,
            &previous.word_separators,
            Checked::Valid,
        );
    },
};

const PROGRAM_WRITE: OptionSpec = OptionSpec {
    path: &["clipboard", "program_write"],
    control: Control::Choice(Choices::Fixed(|| labelled(&ProgramWrite::VALUES))),
    get: |config| named(&ProgramWrite::VALUES, config.clipboard.program_write),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.clipboard.program_write,
            &previous.clipboard.program_write,
            Checked::Valid,
        );
    },
};

const CONFIRM_PASTE: OptionSpec = OptionSpec {
    path: &["clipboard", "confirm_paste"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.clipboard.confirm_paste),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.clipboard.confirm_paste,
            &previous.clipboard.confirm_paste,
            Checked::Valid,
        );
    },
};

const FILE_PATHS: OptionSpec = OptionSpec {
    path: &["links", "file_paths"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.links.file_paths),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.links.file_paths,
            &previous.links.file_paths,
            Checked::Valid,
        );
    },
};

const TAB_POSITION: OptionSpec = OptionSpec {
    path: &["tabs", "position"],
    control: Control::Choice(Choices::Fixed(|| labelled(&TabPosition::VALUES))),
    get: |config| named(&TabPosition::VALUES, config.tab_position),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.tab_position,
            &previous.tab_position,
            Checked::Valid,
        );
    },
};

const TAB_ICONS: OptionSpec = OptionSpec {
    path: &["tabs", "icons"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.tab_icons),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.tab_icons,
            &previous.tab_icons,
            Checked::Valid,
        );
    },
};

const THEME_NAME: OptionSpec = OptionSpec {
    path: &["theme", "name"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| Scalar::Text(config.theme.name.clone()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.theme.name,
            &previous.theme.name,
            non_empty,
        );
    },
};

const THEME_LIGHT: OptionSpec = OptionSpec {
    path: &["theme", "light"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| {
        Scalar::Text(
            config
                .theme
                .light
                .as_ref()
                .unwrap_or(&config.theme.name)
                .clone(),
        )
    },
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.theme.light,
            &previous.theme.light,
            |name: String| non_empty(name).map(Some),
        );
    },
};

const THEME_DARK: OptionSpec = OptionSpec {
    path: &["theme", "dark"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| {
        Scalar::Text(
            config
                .theme
                .dark
                .as_ref()
                .unwrap_or(&config.theme.name)
                .clone(),
        )
    },
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.theme.dark,
            &previous.theme.dark,
            |name: String| non_empty(name).map(Some),
        );
    },
};

const THEME_MINIMUM_CONTRAST: OptionSpec = OptionSpec {
    path: &["theme", "minimum_contrast"],
    control: Control::Choice(Choices::Fixed(|| labelled(&MinimumContrast::VALUES))),
    get: |config| named(&MinimumContrast::VALUES, config.theme.minimum_contrast),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.theme.minimum_contrast,
            &previous.theme.minimum_contrast,
            Checked::Valid,
        );
    },
};

const UPDATES_CHECK: OptionSpec = OptionSpec {
    path: &["updates", "check"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.updates.check),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.updates.check,
            &previous.updates.check,
            Checked::Valid,
        );
    },
};

const UPDATES_INTERVAL: OptionSpec = OptionSpec {
    path: &["updates", "interval"],
    control: Control::Choice(Choices::Fixed(|| labelled(&UpdateInterval::VALUES))),
    get: |config| named(&UpdateInterval::VALUES, config.updates.interval),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.updates.interval,
            &previous.updates.interval,
            |interval: String| match UpdateInterval::parse(&interval) {
                Some(interval) => Checked::Valid(interval),
                None => {
                    let names: Vec<_> = UpdateInterval::VALUES
                        .iter()
                        .map(|(name, _)| format!("\"{name}\""))
                        .collect();
                    let clamp = Clamp::UnknownInterval {
                        value: interval,
                        expected: names.join(", "),
                        used: name_of(&UpdateInterval::VALUES, previous.updates.interval),
                    };
                    Checked::Clamped(previous.updates.interval, clamp)
                }
            },
        );
    },
};

const UPDATES_WHATS_NEW: OptionSpec = OptionSpec {
    path: &["updates", "whats_new"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.updates.whats_new),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.updates.whats_new,
            &previous.updates.whats_new,
            Checked::Valid,
        );
    },
};

const NOTIFICATIONS_PROGRAM: OptionSpec = OptionSpec {
    path: &["notifications", "program"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.notifications.program),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.notifications.program,
            &previous.notifications.program,
            Checked::Valid,
        );
    },
};

const NOTIFICATIONS_COMMAND_FINISHED: OptionSpec = OptionSpec {
    path: &["notifications", "command_finished"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.notifications.command_finished),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.notifications.command_finished,
            &previous.notifications.command_finished,
            Checked::Valid,
        );
    },
};

const NOTIFICATIONS_COMMAND_THRESHOLD: OptionSpec = OptionSpec {
    path: &["notifications", "command_threshold"],
    control: whole(1, u32::MAX),
    get: |config| {
        Scalar::Integer(i64::try_from(config.notifications.command_threshold).unwrap_or(i64::MAX))
    },
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.notifications.command_threshold,
            &previous.notifications.command_threshold,
            |seconds: u64| {
                if seconds >= 1 {
                    Checked::Valid(seconds)
                } else {
                    Checked::Invalid(ValueError::AtLeast(1.0))
                }
            },
        );
    },
};

const NOTIFICATIONS_BELL: OptionSpec = OptionSpec {
    path: &["notifications", "bell"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.notifications.bell),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.notifications.bell,
            &previous.notifications.bell,
            Checked::Valid,
        );
    },
};

const NOTIFICATIONS_BURST_COUNT: OptionSpec = OptionSpec {
    path: &["notifications", "rate_limit", "burst_count"],
    control: whole(1, u32::MAX),
    get: |config| Scalar::Integer(i64::from(config.notifications.rate_limit.burst_count)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.notifications.rate_limit.burst_count,
            &previous.notifications.rate_limit.burst_count,
            |count: u32| {
                if count >= 1 {
                    Checked::Valid(count)
                } else {
                    Checked::Invalid(ValueError::AtLeast(1.0))
                }
            },
        );
    },
};

const NOTIFICATIONS_PER_SECOND: OptionSpec = OptionSpec {
    path: &["notifications", "rate_limit", "per_second"],
    control: Control::Number(NumberRange {
        min: 0.0,
        max: None,
        integer: false,
    }),
    get: |config| Scalar::Float(f64::from(config.notifications.rate_limit.per_second)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.notifications.rate_limit.per_second,
            &previous.notifications.rate_limit.per_second,
            |rate: f32| {
                if rate.is_finite() && rate >= 0.0 {
                    Checked::Valid(rate)
                } else {
                    Checked::Invalid(ValueError::NotNegative)
                }
            },
        );
    },
};

const QUICK_TERMINAL_ENABLED: OptionSpec = OptionSpec {
    path: &["quick_terminal", "enabled"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.quick_terminal.enabled),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.enabled,
            &previous.quick_terminal.enabled,
            Checked::Valid,
        );
    },
};

const QUICK_TERMINAL_HOTKEY: OptionSpec = OptionSpec {
    path: &["quick_terminal", "hotkey"],
    control: Control::Shortcut,
    get: |config| Scalar::Text(config.quick_terminal.hotkey.clone()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.hotkey,
            &previous.quick_terminal.hotkey,
            |hotkey: String| {
                if hotkey.is_empty() {
                    return Checked::Valid(hotkey);
                }
                match keybindings::Shortcut::parse(&hotkey) {
                    Ok(_) => Checked::Valid(hotkey),
                    Err(reason) => Checked::Invalid(reason),
                }
            },
        );
    },
};

const QUICK_TERMINAL_EDGE: OptionSpec = OptionSpec {
    path: &["quick_terminal", "edge"],
    control: Control::Choice(Choices::Fixed(|| labelled(&QuickTerminalEdge::VALUES))),
    get: |config| named(&QuickTerminalEdge::VALUES, config.quick_terminal.edge),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.edge,
            &previous.quick_terminal.edge,
            Checked::Valid,
        );
    },
};

const QUICK_TERMINAL_SIZE: OptionSpec = OptionSpec {
    path: &["quick_terminal", "size"],
    control: whole(MIN_QUICK_TERMINAL_SIZE, MAX_QUICK_TERMINAL_SIZE),
    get: |config| Scalar::Integer(i64::from(config.quick_terminal.size)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.size,
            &previous.quick_terminal.size,
            |size: u32| {
                if (MIN_QUICK_TERMINAL_SIZE..=MAX_QUICK_TERMINAL_SIZE).contains(&size) {
                    Checked::Valid(size)
                } else {
                    let clamped = size.clamp(MIN_QUICK_TERMINAL_SIZE, MAX_QUICK_TERMINAL_SIZE);
                    let clamp = Clamp::out_of_range(
                        f64::from(size),
                        f64::from(MIN_QUICK_TERMINAL_SIZE),
                        f64::from(MAX_QUICK_TERMINAL_SIZE),
                        f64::from(clamped),
                    );
                    Checked::Clamped(clamped, clamp)
                }
            },
        );
    },
};

const QUICK_TERMINAL_SCREEN: OptionSpec = OptionSpec {
    path: &["quick_terminal", "screen"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| Scalar::Text(config.quick_terminal.screen.to_string()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.screen,
            &previous.quick_terminal.screen,
            |screen: String| match QuickTerminalScreen::parse(&screen) {
                Ok(screen) => Checked::Valid(screen),
                Err(reason) => Checked::Invalid(reason),
            },
        );
    },
};

const QUICK_TERMINAL_ANIMATION: OptionSpec = OptionSpec {
    path: &["quick_terminal", "animation_ms"],
    control: whole(0, MAX_QUICK_TERMINAL_ANIMATION_MS),
    get: |config| Scalar::Integer(i64::from(config.quick_terminal.animation_ms)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.animation_ms,
            &previous.quick_terminal.animation_ms,
            |ms: u32| at_most(ms, MAX_QUICK_TERMINAL_ANIMATION_MS),
        );
    },
};

const QUICK_TERMINAL_HIDE_ON_FOCUS_LOSS: OptionSpec = OptionSpec {
    path: &["quick_terminal", "hide_on_focus_loss"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.quick_terminal.hide_on_focus_loss),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.hide_on_focus_loss,
            &previous.quick_terminal.hide_on_focus_loss,
            Checked::Valid,
        );
    },
};

const QUICK_TERMINAL_AUTOSTART: OptionSpec = OptionSpec {
    path: &["quick_terminal", "autostart"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.quick_terminal.autostart),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.quick_terminal.autostart,
            &previous.quick_terminal.autostart,
            Checked::Valid,
        );
    },
};

const HISTORY_ENABLED: OptionSpec = OptionSpec {
    path: &["history", "enabled"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.history.enabled),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.history.enabled,
            &previous.history.enabled,
            Checked::Valid,
        );
    },
};

const HISTORY_MAX_SIZE_MB: OptionSpec = OptionSpec {
    path: &["history", "max_size_mb"],
    control: whole(1, u32::MAX),
    get: |config| Scalar::Integer(i64::from(config.history.max_size_mb)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.history.max_size_mb,
            &previous.history.max_size_mb,
            |amount: u32| {
                if amount >= 1 {
                    Checked::Valid(amount)
                } else {
                    Checked::Invalid(ValueError::AtLeast(1.0))
                }
            },
        );
    },
};

const HISTORY_MAX_AGE_DAYS: OptionSpec = OptionSpec {
    path: &["history", "max_age_days"],
    control: whole(1, u32::MAX),
    get: |config| Scalar::Integer(i64::from(config.history.max_age_days)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.history.max_age_days,
            &previous.history.max_age_days,
            |amount: u32| {
                if amount >= 1 {
                    Checked::Valid(amount)
                } else {
                    Checked::Invalid(ValueError::AtLeast(1.0))
                }
            },
        );
    },
};

const SNIPPETS_PROJECT: OptionSpec = OptionSpec {
    path: &["snippets", "project"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.snippets.project),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.snippets.project,
            &previous.snippets.project,
            Checked::Valid,
        );
    },
};

const PRESENTATION_TEXT_SIZE: OptionSpec = OptionSpec {
    path: &["presentation", "text_size"],
    control: whole(MIN_PRESENTATION_TEXT_SIZE, MAX_PRESENTATION_TEXT_SIZE),
    get: |config| Scalar::Integer(i64::from(config.presentation.text_size)),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.presentation.text_size,
            &previous.presentation.text_size,
            |size: u32| {
                if (MIN_PRESENTATION_TEXT_SIZE..=MAX_PRESENTATION_TEXT_SIZE).contains(&size) {
                    Checked::Valid(size)
                } else {
                    let clamped =
                        size.clamp(MIN_PRESENTATION_TEXT_SIZE, MAX_PRESENTATION_TEXT_SIZE);
                    let clamp = Clamp::out_of_range(
                        f64::from(size),
                        f64::from(MIN_PRESENTATION_TEXT_SIZE),
                        f64::from(MAX_PRESENTATION_TEXT_SIZE),
                        f64::from(clamped),
                    );
                    Checked::Clamped(clamped, clamp)
                }
            },
        );
    },
};

const PRESENTATION_SHOW_KEYS: OptionSpec = OptionSpec {
    path: &["presentation", "show_keys"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.presentation.show_keys),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.presentation.show_keys,
            &previous.presentation.show_keys,
            Checked::Valid,
        );
    },
};

const PRESENTATION_MUTE_NOTIFICATIONS: OptionSpec = OptionSpec {
    path: &["presentation", "mute_notifications"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.presentation.mute_notifications),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.presentation.mute_notifications,
            &previous.presentation.mute_notifications,
            Checked::Valid,
        );
    },
};

const PRESENTATION_MASK_SECRETS: OptionSpec = OptionSpec {
    path: &["presentation", "mask_secrets"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.presentation.mask_secrets),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.presentation.mask_secrets,
            &previous.presentation.mask_secrets,
            Checked::Valid,
        );
    },
};

const HELP_TIPS: OptionSpec = OptionSpec {
    path: &["help", "tips"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.help.tips),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.help.tips,
            &previous.help.tips,
            Checked::Valid,
        );
    },
};

const BLOCKS_SHOW_DURATION: OptionSpec = OptionSpec {
    path: &["blocks", "show_duration"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.show_duration),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.show_duration,
            &previous.blocks.show_duration,
            Checked::Valid,
        );
    },
};

const BLOCKS_SHOW_EXIT_CODE: OptionSpec = OptionSpec {
    path: &["blocks", "show_exit_code"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.show_exit_code),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.show_exit_code,
            &previous.blocks.show_exit_code,
            Checked::Valid,
        );
    },
};

const BLOCKS_SHOW_START_TIME: OptionSpec = OptionSpec {
    path: &["blocks", "show_start_time"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.show_start_time),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.show_start_time,
            &previous.blocks.show_start_time,
            Checked::Valid,
        );
    },
};

const BLOCKS_COPY_COMMAND_BUTTON: OptionSpec = OptionSpec {
    path: &["blocks", "copy_command_button"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.copy_command_button),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.copy_command_button,
            &previous.blocks.copy_command_button,
            Checked::Valid,
        );
    },
};

const BLOCKS_RERUN_BUTTON: OptionSpec = OptionSpec {
    path: &["blocks", "rerun_button"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.rerun_button),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.rerun_button,
            &previous.blocks.rerun_button,
            Checked::Valid,
        );
    },
};

const BLOCKS_COPY_OUTPUT_BUTTON: OptionSpec = OptionSpec {
    path: &["blocks", "copy_output_button"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.copy_output_button),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.copy_output_button,
            &previous.blocks.copy_output_button,
            Checked::Valid,
        );
    },
};

const BLOCKS_MENU_BUTTON: OptionSpec = OptionSpec {
    path: &["blocks", "menu_button"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.menu_button),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.menu_button,
            &previous.blocks.menu_button,
            Checked::Valid,
        );
    },
};

const BLOCKS_FAILURE_DASHES: OptionSpec = OptionSpec {
    path: &["blocks", "failure_dashes"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.blocks.failure_dashes),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.blocks.failure_dashes,
            &previous.blocks.failure_dashes,
            Checked::Valid,
        );
    },
};

const SSH_INTEGRATION: OptionSpec = OptionSpec {
    path: &["ssh", "integration"],
    control: Control::Choice(Choices::Fixed(|| labelled(&SshMode::VALUES))),
    get: |config| Scalar::Text(config.ssh.integration.name().to_owned()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.ssh.integration,
            &previous.ssh.integration,
            |name: String| match SshMode::parse(&name) {
                Some(mode) => Checked::Valid(mode),
                None => {
                    let clamp = Clamp::UnknownSshMode {
                        value: name,
                        expected: SshMode::expected(),
                        used: previous.ssh.integration.name(),
                    };
                    Checked::Clamped(previous.ssh.integration, clamp)
                }
            },
        );
    },
};

const DEFAULT_PROFILE: OptionSpec = OptionSpec {
    path: &["profiles", "default"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| optional(config.profiles.default.as_deref()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.profiles.default,
            &previous.profiles.default,
            |name: String| Checked::Valid(Some(name).filter(|name| !name.is_empty())),
        );
    },
};

const AI_ENABLED: OptionSpec = OptionSpec {
    path: &["ai", "enabled"],
    control: Control::Toggle,
    get: |config| Scalar::Bool(config.ai.enabled),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.ai.enabled,
            &previous.ai.enabled,
            Checked::Valid,
        );
    },
};

const AI_PROVIDER: OptionSpec = OptionSpec {
    path: &["ai", "provider"],
    control: Control::Choice(Choices::Dynamic),
    get: |config| optional(config.ai.provider.as_deref()),
    read: |reader, value, key, path, config, previous| {
        reader.set(
            value,
            key,
            path,
            &mut config.ai.provider,
            &previous.ai.provider,
            |name: String| Checked::Valid(Some(name).filter(|name| !name.is_empty())),
        );
    },
};

#[cfg(test)]
mod tests;
