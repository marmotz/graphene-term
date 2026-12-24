//! `triggers.toml`: the `[[trigger]]` entries, read one by one so that an invalid one never
//! discards the others.

use std::path::Path;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::error::{ConfigError, ConfigErrorKind};
use super::reader::Reader;
use crate::i18n::{ConfigMsg, TriggerError};
use crate::search::{self, Query};
use crate::timeline::triggers::{HighlightMode, TriggerColor, TriggerPreset};

/// An entry of `triggers.toml`, with the values of its built-in trigger filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerConfig {
    /// The built-in trigger of the entry, `None` for a trigger of the user.
    pub preset: Option<TriggerPreset>,
    /// Name of a user trigger; empty for a built-in one, whose name is translated.
    pub name: String,
    pub pattern: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub highlight: Option<HighlightMode>,
    pub color: TriggerColor,
    pub notify: bool,
    pub bookmark: bool,
    pub enabled: bool,
    /// Place of the entry among the `[[trigger]]` ones, the rejected ones included.
    pub index: usize,
}

const HIGHLIGHTS: [(&str, HighlightMode); 2] = [
    ("match", HighlightMode::Match),
    ("line", HighlightMode::Line),
];

const COLORS: [(&str, TriggerColor); 6] = [
    ("red", TriggerColor::Red),
    ("yellow", TriggerColor::Yellow),
    ("green", TriggerColor::Green),
    ("blue", TriggerColor::Blue),
    ("magenta", TriggerColor::Magenta),
    ("cyan", TriggerColor::Cyan),
];

impl HighlightMode {
    /// The name written in `triggers.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Match => "match",
            Self::Line => "line",
        }
    }
}

impl TriggerColor {
    /// The name written in `triggers.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Magenta => "magenta",
            Self::Cyan => "cyan",
        }
    }
}

/// The keys of one entry, as written.
#[derive(Default)]
struct Keys<'a, 'de> {
    preset: Option<&'a Spanned<DeValue<'de>>>,
    name: Option<&'a Spanned<DeValue<'de>>>,
    pattern: Option<&'a Spanned<DeValue<'de>>>,
    regex: Option<&'a Spanned<DeValue<'de>>>,
    case_sensitive: Option<&'a Spanned<DeValue<'de>>>,
    highlight: Option<&'a Spanned<DeValue<'de>>>,
    color: Option<&'a Spanned<DeValue<'de>>>,
    notify: Option<&'a Spanned<DeValue<'de>>>,
    bookmark: Option<&'a Spanned<DeValue<'de>>>,
    enabled: Option<&'a Spanned<DeValue<'de>>>,
}

/// Parses the file: an invalid entry is reported and left out. A TOML syntax error, or a
/// `trigger` that is not a list, keeps `previous`.
pub(super) fn parse(
    text: &str,
    previous: &[TriggerConfig],
    file: &Path,
) -> (Vec<TriggerConfig>, Vec<ConfigError>) {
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
            return (previous.to_vec(), reader.errors);
        }
    };
    let mut triggers = Vec::new();
    for (key, value) in root.iter() {
        let name = key.get_ref().as_ref();
        if name != "trigger" {
            reader.unknown_key(
                None,
                name,
                matches!(value.get_ref(), DeValue::Table(_)),
                Some(key.span()),
            );
            continue;
        }
        let DeValue::Array(array) = value.get_ref() else {
            reader.error(
                Some(value.span()),
                Some(name.to_owned()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::MustBeTable(name.to_owned()),
            );
            triggers = previous.to_vec();
            continue;
        };
        for (index, item) in array.iter().enumerate() {
            triggers.extend(entry(&mut reader, index, item));
        }
    }
    reader.errors.sort_by_key(|error| error.line);
    (triggers, reader.errors)
}

fn entry(
    reader: &mut Reader<'_>,
    index: usize,
    item: &Spanned<DeValue<'_>>,
) -> Option<TriggerConfig> {
    let path = format!("trigger[{index}]");
    let DeValue::Table(table) = item.get_ref() else {
        reader.error(
            Some(item.span()),
            Some(path.clone()),
            ConfigErrorKind::InvalidValue,
            ConfigMsg::MustBeTable(path),
        );
        return None;
    };
    let mut keys = Keys::default();
    for (key, value) in table.iter() {
        let slot = match key.get_ref().as_ref() {
            "preset" => &mut keys.preset,
            "name" => &mut keys.name,
            "pattern" => &mut keys.pattern,
            "regex" => &mut keys.regex,
            "case_sensitive" => &mut keys.case_sensitive,
            "highlight" => &mut keys.highlight,
            "color" => &mut keys.color,
            "notify" => &mut keys.notify,
            "bookmark" => &mut keys.bookmark,
            "enabled" => &mut keys.enabled,
            name => {
                let key_path = format!("{path}.{name}");
                reader.error(
                    Some(key.span()),
                    Some(key_path.clone()),
                    ConfigErrorKind::UnknownKey,
                    ConfigMsg::UnknownKey(key_path),
                );
                continue;
            }
        };
        *slot = Some(value);
    }

    let mut entry = match keys.preset {
        Some(value) => {
            let preset = read(reader, &path, "preset", value, |value| {
                let id = string(value)?;
                TriggerPreset::from_id(id)
                    .ok_or_else(|| unknown(id, TriggerPreset::ALL.map(TriggerPreset::id)))
            })?;
            for (key, value) in [
                ("name", keys.name),
                ("pattern", keys.pattern),
                ("regex", keys.regex),
                ("case_sensitive", keys.case_sensitive),
            ] {
                if let Some(value) = value {
                    report(reader, &path, key, value, TriggerError::NotOnPreset);
                }
            }
            let definition = preset.definition();
            TriggerConfig {
                preset: Some(preset),
                name: String::new(),
                pattern: definition.pattern.to_owned(),
                regex: true,
                case_sensitive: definition.case_sensitive,
                highlight: definition.highlight,
                color: definition.color,
                notify: definition.notify,
                bookmark: false,
                enabled: true,
                index,
            }
        }
        None => user_entry(reader, &path, index, item, &keys)?,
    };

    if let Some(value) = keys.highlight {
        entry.highlight = Some(read(reader, &path, "highlight", value, |value| {
            choice(value, &HIGHLIGHTS)
        })?);
    }
    if let Some(value) = keys.color {
        entry.color = read(reader, &path, "color", value, |value| {
            choice(value, &COLORS)
        })?;
    }
    for (key, value, target) in [
        ("notify", keys.notify, &mut entry.notify),
        ("bookmark", keys.bookmark, &mut entry.bookmark),
        ("enabled", keys.enabled, &mut entry.enabled),
    ] {
        if let Some(value) = value {
            *target = read(reader, &path, key, value, boolean)?;
        }
    }
    Some(entry)
}

/// The name and the pattern of a trigger of the user, without its actions.
fn user_entry(
    reader: &mut Reader<'_>,
    path: &str,
    index: usize,
    item: &Spanned<DeValue<'_>>,
    keys: &Keys<'_, '_>,
) -> Option<TriggerConfig> {
    let mut missing = |key: &str, value: Option<_>| {
        if value.is_none() {
            let key_path = path.to_owned();
            reader.error(
                Some(item.span()),
                Some(key_path.clone()),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::InvalidTrigger {
                    path: key_path,
                    reason: TriggerError::MissingKey(key.to_owned()),
                },
            );
        }
        value
    };
    let name = missing("name", keys.name)?;
    let pattern = missing("pattern", keys.pattern)?;
    let name = read(reader, path, "name", name, non_empty)?;
    let text = read(reader, path, "pattern", pattern, non_empty)?;
    let mut flag = |key, value: Option<_>| match value {
        Some(value) => read(reader, path, key, value, boolean),
        None => Some(false),
    };
    let regex = flag("regex", keys.regex)?;
    let case_sensitive = flag("case_sensitive", keys.case_sensitive)?;
    let query = Query {
        text: text.clone(),
        regex,
        case_sensitive,
        ..Query::default()
    };
    if search::regex(&query).is_err() {
        report(reader, path, "pattern", pattern, TriggerError::Regex);
        return None;
    }
    Some(TriggerConfig {
        preset: None,
        name,
        pattern: text,
        regex,
        case_sensitive,
        highlight: None,
        color: TriggerColor::Yellow,
        notify: false,
        bookmark: false,
        enabled: true,
        index,
    })
}

fn report(
    reader: &mut Reader<'_>,
    path: &str,
    key: &str,
    value: &Spanned<DeValue<'_>>,
    reason: TriggerError,
) {
    let path = format!("{path}.{key}");
    reader.error(
        Some(value.span()),
        Some(path.clone()),
        ConfigErrorKind::InvalidValue,
        ConfigMsg::InvalidTrigger { path, reason },
    );
}

/// The value of `key` as `check` reads it, its refusal reported.
fn read<T>(
    reader: &mut Reader<'_>,
    path: &str,
    key: &str,
    value: &Spanned<DeValue<'_>>,
    check: impl FnOnce(&DeValue<'_>) -> Result<T, TriggerError>,
) -> Option<T> {
    check(value.get_ref())
        .map_err(|reason| report(reader, path, key, value, reason))
        .ok()
}

fn string<'a>(value: &'a DeValue<'_>) -> Result<&'a str, TriggerError> {
    match value {
        DeValue::String(text) => Ok(text),
        _ => Err(TriggerError::NotText),
    }
}

fn non_empty(value: &DeValue<'_>) -> Result<String, TriggerError> {
    match string(value)? {
        "" => Err(TriggerError::NotText),
        text => Ok(text.to_owned()),
    }
}

fn boolean(value: &DeValue<'_>) -> Result<bool, TriggerError> {
    match value {
        DeValue::Boolean(value) => Ok(*value),
        _ => Err(TriggerError::NotBoolean),
    }
}

fn choice<T: Copy>(value: &DeValue<'_>, values: &[(&str, T)]) -> Result<T, TriggerError> {
    let name = string(value)?;
    values
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, value)| *value)
        .ok_or_else(|| unknown(name, values.iter().map(|(known, _)| *known)))
}

fn unknown<'a>(value: &str, expected: impl IntoIterator<Item = &'a str>) -> TriggerError {
    TriggerError::Unknown {
        value: value.to_owned(),
        expected: expected.into_iter().collect::<Vec<_>>().join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(text: &str) -> (Vec<TriggerConfig>, Vec<ConfigError>) {
        parse(text, &[], Path::new("triggers.toml"))
    }

    fn reasons(errors: &[ConfigError]) -> Vec<(Option<usize>, ConfigMsg)> {
        errors
            .iter()
            .map(|error| (error.line, (*error.detail).clone()))
            .collect()
    }

    fn invalid(path: &str, reason: TriggerError) -> ConfigMsg {
        ConfigMsg::InvalidTrigger {
            path: path.to_owned(),
            reason,
        }
    }

    #[test]
    fn a_complete_entry_is_read() {
        let (triggers, errors) = read_text(concat!(
            "[[trigger]]\n",
            "name = \"Deployed\"\n",
            "pattern = 'deployed to (\\w+)'\n",
            "regex = true\n",
            "case_sensitive = true\n",
            "highlight = \"match\"\n",
            "color = \"green\"\n",
            "notify = true\n",
            "bookmark = true\n",
            "enabled = false\n",
        ));
        assert_eq!(errors, Vec::new());
        assert_eq!(
            triggers,
            [TriggerConfig {
                preset: None,
                name: "Deployed".to_owned(),
                pattern: "deployed to (\\w+)".to_owned(),
                regex: true,
                case_sensitive: true,
                highlight: Some(HighlightMode::Match),
                color: TriggerColor::Green,
                notify: true,
                bookmark: true,
                enabled: false,
                index: 0,
            }]
        );
    }

    #[test]
    fn missing_keys_take_their_defaults() {
        let (triggers, errors) = read_text("[[trigger]]\nname = \"a\"\npattern = \"(\"\n");
        assert_eq!(errors, Vec::new());
        let trigger = &triggers[0];
        assert!(!trigger.regex && !trigger.case_sensitive && !trigger.notify);
        assert!(!trigger.bookmark && trigger.enabled);
        assert_eq!(trigger.highlight, None);
        assert_eq!(trigger.color, TriggerColor::Yellow);
    }

    #[test]
    fn a_preset_takes_its_values_and_may_replace_its_actions() {
        let (triggers, errors) = read_text(concat!(
            "[[trigger]]\npreset = \"errors\"\n",
            "[[trigger]]\npreset = \"password\"\nnotify = false\nhighlight = \"match\"\n",
            "color = \"cyan\"\nbookmark = true\n",
        ));
        assert_eq!(errors, Vec::new());
        assert_eq!(triggers[0].preset, Some(TriggerPreset::Errors));
        assert_eq!(triggers[0].highlight, Some(HighlightMode::Line));
        assert_eq!(triggers[0].color, TriggerColor::Red);
        assert!(triggers[0].regex && triggers[0].enabled);
        assert_eq!(
            triggers[0].pattern,
            TriggerPreset::Errors.definition().pattern
        );
        assert!(!triggers[1].notify && triggers[1].bookmark);
        assert_eq!(triggers[1].highlight, Some(HighlightMode::Match));
        assert_eq!(triggers[1].color, TriggerColor::Cyan);
    }

    #[test]
    fn a_preset_ignores_the_keys_of_its_pattern() {
        let (triggers, errors) = read_text(
            "[[trigger]]\npreset = \"errors\"\nname = \"x\"\npattern = \"y\"\nregex = false\n",
        );
        assert_eq!(
            reasons(&errors),
            [
                (
                    Some(3),
                    invalid("trigger[0].name", TriggerError::NotOnPreset)
                ),
                (
                    Some(4),
                    invalid("trigger[0].pattern", TriggerError::NotOnPreset)
                ),
                (
                    Some(5),
                    invalid("trigger[0].regex", TriggerError::NotOnPreset)
                ),
            ]
        );
        assert_eq!(triggers[0].name, "");
        assert!(triggers[0].regex);
    }

    #[test]
    fn an_invalid_entry_is_reported_and_the_others_are_kept() {
        let (triggers, errors) = read_text(concat!(
            "[[trigger]]\nname = \"a\"\npattern = \"(\"\nregex = true\n",
            "[[trigger]]\npreset = \"nope\"\n",
            "[[trigger]]\npattern = \"x\"\n",
            "[[trigger]]\nname = \"b\"\npattern = \"\"\n",
            "[[trigger]]\nname = \"c\"\npattern = \"x\"\ncolor = \"pink\"\n",
            "[[trigger]]\nname = \"d\"\npattern = \"x\"\nnotify = 1\n",
            "[[trigger]]\nname = \"e\"\npattern = \"x\"\nshout = true\n",
        ));
        let names: Vec<_> = triggers
            .iter()
            .map(|t| (t.index, t.name.as_str()))
            .collect();
        assert_eq!(names, [(6, "e")]);
        assert_eq!(
            reasons(&errors),
            [
                (Some(3), invalid("trigger[0].pattern", TriggerError::Regex)),
                (
                    Some(6),
                    invalid(
                        "trigger[1].preset",
                        TriggerError::Unknown {
                            value: "nope".to_owned(),
                            expected: "errors, warnings, build-finished, password".to_owned(),
                        }
                    )
                ),
                (
                    Some(7),
                    invalid("trigger[2]", TriggerError::MissingKey("name".to_owned()))
                ),
                (
                    Some(11),
                    invalid("trigger[3].pattern", TriggerError::NotText)
                ),
                (
                    Some(15),
                    invalid(
                        "trigger[4].color",
                        TriggerError::Unknown {
                            value: "pink".to_owned(),
                            expected: "red, yellow, green, blue, magenta, cyan".to_owned(),
                        }
                    )
                ),
                (
                    Some(19),
                    invalid("trigger[5].notify", TriggerError::NotBoolean)
                ),
                (
                    Some(23),
                    ConfigMsg::UnknownKey("trigger[6].shout".to_owned())
                ),
            ]
        );
    }

    #[test]
    fn a_syntax_error_keeps_the_previous_triggers() {
        let (previous, _) = read_text("[[trigger]]\npreset = \"errors\"\n");
        let (triggers, errors) = parse("[[trigger]\n", &previous, Path::new("triggers.toml"));
        assert_eq!(triggers, previous);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, ConfigErrorKind::Syntax);

        let (triggers, errors) = parse("trigger = 1\n", &previous, Path::new("triggers.toml"));
        assert_eq!(triggers, previous);
        assert_eq!(errors.len(), 1);
    }
}
