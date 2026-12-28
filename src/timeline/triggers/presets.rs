//! The built-in triggers: their patterns come from Graphene, so that they follow its
//! versions; `triggers.toml` only turns them on and may change their actions.

use super::{HighlightMode, TriggerColor};
use crate::config::TriggerConfig;
use crate::i18n::{self, Lang, Msg, SettingsMsg};

/// A built-in trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TriggerPreset {
    Errors,
    Warnings,
    BuildFinished,
    Password,
}

/// What a built-in trigger looks for and does, unless its entry says otherwise. All the
/// patterns are regular expressions.
pub struct Definition {
    pub pattern: &'static str,
    pub case_sensitive: bool,
    pub highlight: Option<HighlightMode>,
    pub color: TriggerColor,
    pub notify: bool,
}

// `\b` is the ASCII one: the regex search has no Unicode word boundary. Each pattern keeps
// an alternative not anchored by `^`: with anchored ones only, the search of a grid
// stops at the first line that does not match.
const ERRORS: &str = concat!(
    r"(?-u:\b)(error|ERROR|Error)(\[[A-Za-z0-9_]+\])?:",
    r"|(?-u:\b)panicked at(?-u:\b)",
    r"|^Traceback \(most recent call last\)",
    r"|^\s*FAIL(ED)?(?-u:\b)",
    r"|^npm (error|ERR!)",
    r"|^make(\[[0-9]+\])?: \*\*\*",
);
const WARNINGS: &str = concat!(
    r"(?-u:\b)(warning|WARNING|Warning|WARN)(\[[A-Za-z0-9_]+\])?:",
    r"|^npm (warn|WARN)(?-u:\b)",
);
const BUILD_FINISHED: &str = concat!(
    r"^test result:",
    r"|^Tests?:\s+[0-9]+",
    r"|(?-u:\b)BUILD (SUCCESSFUL|FAILED)(?-u:\b)",
    r"|^\s*Finished .* target\(s\) in",
    r"|^=+ .*(passed|failed|error).* in [0-9.]+s",
    r"|^ℹ tests [0-9]+",
);
const PASSWORD: &str = r"(password|passphrase|mot de passe)[^:]*:\s*$";

impl TriggerPreset {
    /// Every built-in trigger, in the order they are listed.
    pub const ALL: [TriggerPreset; 4] = [
        Self::Errors,
        Self::Warnings,
        Self::BuildFinished,
        Self::Password,
    ];

    /// The name written in `triggers.toml`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Errors => "errors",
            Self::Warnings => "warnings",
            Self::BuildFinished => "build-finished",
            Self::Password => "password",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.id() == id)
    }

    /// The trigger as `triggers.toml` turns it on, without any change.
    pub fn config(self) -> TriggerConfig {
        let definition = self.definition();
        TriggerConfig {
            preset: Some(self),
            name: String::new(),
            pattern: definition.pattern.to_owned(),
            regex: true,
            case_sensitive: definition.case_sensitive,
            highlight: definition.highlight,
            color: definition.color,
            notify: definition.notify,
            bookmark: false,
            enabled: true,
            index: 0,
        }
    }

    /// The name shown, in `lang`.
    pub fn name(self, lang: Lang) -> String {
        i18n::text(lang, &Msg::Settings(SettingsMsg::TriggerPreset(self))).to_string()
    }

    pub fn definition(self) -> Definition {
        let (pattern, case_sensitive, highlight, color, notify) = match self {
            Self::Errors => (
                ERRORS,
                true,
                Some(HighlightMode::Line),
                TriggerColor::Red,
                false,
            ),
            Self::Warnings => (
                WARNINGS,
                true,
                Some(HighlightMode::Line),
                TriggerColor::Yellow,
                false,
            ),
            Self::BuildFinished => (BUILD_FINISHED, true, None, TriggerColor::Yellow, true),
            Self::Password => (PASSWORD, false, None, TriggerColor::Yellow, true),
        };
        Definition {
            pattern,
            case_sensitive,
            highlight,
            color,
            notify,
        }
    }
}

#[cfg(test)]
mod tests;
