//! The simple options of `config.toml`, each described once: its key, how it is edited,
//! its value and how it is read. The configuration reader and the settings window both
//! go through this table.

use toml::Spanned;
use toml::de::DeValue;

use super::reader::{Checked, Clamp, Reader, number, positive_size};
use super::{
    Config, CursorShape, FontFeatureList, Language, MAX_FONT_SIZE, MAX_SCROLLBACK_LINES,
    MIN_FONT_SIZE, OnClose, StartupMode, WindowStartup,
};
use crate::i18n::{ChoiceMsg, SettingsField as Field, ValueError};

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
    Slider { min: f64, max: f64, step: f64 },
    Choice(Choices),
    Text,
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
pub(crate) fn name_of<T: PartialEq + Copy>(values: &[(&'static str, T)], value: T) -> &'static str {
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

/// The option edited by `field`; `None` for a field the table does not describe.
pub(crate) fn spec(field: Field) -> Option<&'static OptionSpec> {
    Some(match field {
        Field::Language => &LANGUAGE,
        Field::FontFamily => &FONT_FAMILY,
        Field::FontSize => &FONT_SIZE,
        Field::FontLigatures => &FONT_LIGATURES,
        Field::FontFeatures => &FONT_FEATURES,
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
        Field::CursorShape => &CURSOR_SHAPE,
        Field::CursorBlinking => &CURSOR_BLINKING,
        _ => return None,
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
            |size: f32| {
                if !size.is_finite() {
                    Checked::Invalid(ValueError::NotANumber)
                } else if (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&size) {
                    Checked::Valid(size)
                } else {
                    let clamped = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
                    let clamp = Clamp::out_of_range(
                        number(size),
                        number(MIN_FONT_SIZE),
                        number(MAX_FONT_SIZE),
                        number(clamped),
                    );
                    Checked::Clamped(clamped, clamp)
                }
            },
        );
    },
};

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

#[cfg(test)]
mod tests;
