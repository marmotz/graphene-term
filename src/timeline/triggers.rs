//! Triggers: patterns looked for in the output of commands, and what a match does. The
//! compiled set, built from the entries of `triggers.toml`.

pub mod highlights;
pub mod presets;
mod scan;

use alacritty_terminal::term::search::RegexSearch;
use alacritty_terminal::vte::ansi::NamedColor;

pub use self::presets::TriggerPreset;
use crate::config::TriggerConfig;
use crate::i18n::Lang;
use crate::search::{self, Query};

/// What a highlighting trigger colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightMode {
    /// The cells of the match.
    Match,
    /// The whole logical line of the match.
    Line,
}

/// Color of a highlight, one of the ANSI colors of the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerColor {
    Red,
    Yellow,
    Green,
    Blue,
    Magenta,
    Cyan,
}

impl TriggerColor {
    /// The color of the theme it stands for.
    pub fn named(self) -> NamedColor {
        match self {
            Self::Red => NamedColor::Red,
            Self::Yellow => NamedColor::Yellow,
            Self::Green => NamedColor::Green,
            Self::Blue => NamedColor::Blue,
            Self::Magenta => NamedColor::Magenta,
            Self::Cyan => NamedColor::Cyan,
        }
    }
}

/// What stays the same for a trigger across reloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TriggerId {
    Preset(TriggerPreset),
    /// Place of the entry in `triggers.toml`.
    User(usize),
}

/// An enabled trigger, ready to search.
#[derive(Clone)]
pub struct Trigger {
    pub id: TriggerId,
    pub name: String,
    pub search: RegexSearch,
    pub highlight: Option<HighlightMode>,
    pub color: TriggerColor,
    pub notify: bool,
    pub bookmark: bool,
}

/// The enabled triggers, in the order of the file.
#[derive(Clone, Default)]
pub struct Triggers {
    list: Vec<Trigger>,
    /// What `list` was compiled from, with the names shown.
    source: Vec<(String, TriggerConfig)>,
    generation: u64,
}

impl Triggers {
    /// The set of the enabled entries of `configs`, the built-in ones named in `lang`.
    /// Its generation is that of `self`, plus one when the set differs.
    pub fn updated(&self, configs: &[TriggerConfig], lang: Lang) -> Triggers {
        let source: Vec<_> = configs
            .iter()
            .filter(|config| config.enabled)
            .map(|config| {
                let name = config
                    .preset
                    .map_or_else(|| config.name.clone(), |preset| preset.name(lang));
                (name, config.clone())
            })
            .collect();
        if source == self.source {
            return self.clone();
        }
        let list = source
            .iter()
            .filter_map(|(name, config)| compile(name, config))
            .collect();
        Triggers {
            list,
            source,
            generation: self.generation + 1,
        }
    }

    /// Changes each time the set does.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn list(&self) -> &[Trigger] {
        &self.list
    }
}

/// Every built-in trigger, for the benchmarks.
pub fn all_presets() -> Triggers {
    let text: String = TriggerPreset::ALL
        .iter()
        .map(|preset| format!("[[trigger]]\npreset = \"{}\"\n", preset.id()))
        .collect();
    let (configs, _) = crate::config::parse_triggers(&text);
    Triggers::default().updated(&configs, Lang::EnUs)
}

/// `None` for a pattern that does not compile: the reader of the file already rejects it.
fn compile(name: &str, config: &TriggerConfig) -> Option<Trigger> {
    let query = Query {
        text: config.pattern.clone(),
        regex: config.regex,
        case_sensitive: config.case_sensitive,
        ..Query::default()
    };
    let Ok(Some(search)) = search::regex(&query) else {
        log::warn!("trigger {name}: invalid pattern");
        return None;
    };
    Some(Trigger {
        id: config
            .preset
            .map_or(TriggerId::User(config.index), TriggerId::Preset),
        name: name.to_owned(),
        search,
        highlight: config.highlight,
        color: config.color,
        notify: config.notify,
        bookmark: config.bookmark,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configs(text: &str) -> Vec<TriggerConfig> {
        let (configs, errors) = crate::config::parse_triggers(text);
        assert_eq!(errors, Vec::new());
        configs
    }

    #[test]
    fn only_enabled_entries_are_compiled_with_stable_ids_and_names() {
        let configs = configs(concat!(
            "[[trigger]]\nname = \"a\"\npattern = \"x\"\nenabled = false\n",
            "[[trigger]]\npreset = \"password\"\n",
            "[[trigger]]\nname = \"b\"\npattern = \"y\"\n",
        ));
        let triggers = Triggers::default().updated(&configs, Lang::Fr);
        let ids: Vec<_> = triggers.list().iter().map(|trigger| trigger.id).collect();
        assert_eq!(
            ids,
            [
                TriggerId::Preset(TriggerPreset::Password),
                TriggerId::User(2)
            ]
        );
        assert_eq!(triggers.list()[0].name, "Demande de mot de passe");
        assert_eq!(triggers.list()[1].name, "b");
        assert!(triggers.list()[0].notify);
    }

    #[test]
    fn the_generation_only_changes_with_the_set() {
        let one = configs("[[trigger]]\nname = \"a\"\npattern = \"x\"\n");
        let empty = Triggers::default().updated(&[], Lang::EnUs);
        assert_eq!(empty.generation(), 0);
        let first = empty.updated(&one, Lang::EnUs);
        assert_eq!(first.generation(), 1);
        assert_eq!(first.updated(&one, Lang::Fr).generation(), 1);
        assert_eq!(first.updated(&[], Lang::EnUs).generation(), 2);
        // A translated name is part of the set.
        let preset = configs("[[trigger]]\npreset = \"errors\"\n");
        let english = empty.updated(&preset, Lang::EnUs);
        assert_eq!(english.updated(&preset, Lang::Fr).generation(), 2);
    }
}
