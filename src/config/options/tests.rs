use std::collections::HashSet;
use std::path::Path;

use super::{Control, OptionSpec, Scalar, find, spec};
use crate::config::{Config, ConfigErrorKind};
use crate::i18n::SettingsField as Field;

fn options() -> impl Iterator<Item = &'static OptionSpec> {
    Field::ALL.into_iter().filter_map(spec)
}

/// `value` written for the key of `option`.
fn written(option: &OptionSpec, value: &str) -> String {
    let (key, table) = option.path.split_last().expect("a key");
    if table.is_empty() {
        format!("{key} = {value}\n")
    } else {
        format!("[{}]\n{key} = {value}\n", table.join("."))
    }
}

#[test]
fn only_the_appearance_toggle_has_no_option() {
    let without: Vec<_> = Field::ALL
        .into_iter()
        .filter(|&field| spec(field).is_none())
        .collect();
    assert_eq!(without, [Field::ThemeFollow]);
}

#[test]
fn every_path_is_unique() {
    let mut paths = HashSet::new();
    for option in options() {
        assert!(paths.insert(option.path), "{:?} twice", option.path);
        assert!(find(option.path).is_some_and(|found| found.path == option.path));
    }
    assert!(!paths.is_empty());
}

#[test]
fn every_path_is_read_by_the_reader() {
    let default = Config::default();
    for option in options() {
        // A value of no option: reported under the key only if the key is read.
        let text = written(option, "[]");
        let (_, errors, unknown) =
            Config::parse_with_unknown_keys(&text, &default, Path::new("config.toml"));
        let path = option.path.join(".");
        assert!(unknown.is_empty(), "{path} is unknown");
        assert_eq!(errors.len(), 1, "{path}: {errors:?}");
        assert_eq!(errors[0].kind, ConfigErrorKind::InvalidValue, "{path}");
        assert_eq!(errors[0].key.as_deref(), Some(path.as_str()));
    }
}

#[test]
fn the_default_value_of_every_option_is_read_back() {
    let default = Config::default();
    for option in options() {
        let value = (option.get)(&default);
        let text = match &value {
            Scalar::Bool(value) => value.to_string(),
            Scalar::Integer(value) => value.to_string(),
            Scalar::Float(value) => format!("{value:?}"),
            Scalar::Text(value) => format!("{value:?}"),
        };
        let (config, errors) =
            Config::parse(&written(option, &text), &default, Path::new("config.toml"));
        assert!(errors.is_empty(), "{:?}: {errors:?}", option.path);
        assert_eq!((option.get)(&config), value, "{:?}", option.path);
    }
}

#[test]
fn the_control_of_every_option_takes_its_value() {
    let default = Config::default();
    for option in options() {
        let fits = matches!(
            (option.control, (option.get)(&default)),
            (Control::Toggle, Scalar::Bool(_))
                | (Control::Number(_), Scalar::Integer(_) | Scalar::Float(_))
                | (Control::Slider { .. }, Scalar::Float(_))
                | (
                    Control::Choice(_) | Control::Text | Control::Shortcut,
                    Scalar::Text(_)
                )
        );
        assert!(fits, "{:?}", option.path);
    }
}
