//! The rules recognising secrets: the ones of `secrets.default.toml`, shipped with the
//! application, changed and completed by `[[secrets.rules]]`.

use std::sync::LazyLock;

use regex::Regex;

/// The built-in rules, in their own file so that an update brings the new ones.
pub const DEFAULT_SECRETS: &str = include_str!("../../secrets.default.toml");

/// Which matches of a rule are left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SecretCheck {
    #[default]
    Any,
    /// API keys with a short prefix, to leave kebab-case names alone.
    Digit,
    Literal,
    LongLiteral,
    Assigned,
}

impl SecretCheck {
    pub const VALUES: [(&'static str, SecretCheck); 5] = [
        ("any", Self::Any),
        ("digit", Self::Digit),
        ("literal", Self::Literal),
        ("long_literal", Self::LongLiteral),
        ("assigned", Self::Assigned),
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|&(_, check)| check)
    }

    pub fn name(self) -> &'static str {
        Self::VALUES
            .iter()
            .find(|(_, check)| *check == self)
            .map_or("any", |&(name, _)| name)
    }
}

/// One rule, as it applies: a built-in one with the changes of the user, or theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretRule {
    pub name: String,
    pub regex: String,
    pub check: SecretCheck,
    pub enabled: bool,
}

/// The `[secrets]` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretsConfig {
    /// The built-in rules, then the ones the user added.
    pub rules: Vec<SecretRule>,
}

impl Default for SecretsConfig {
    fn default() -> Self {
        Self {
            rules: builtin_secret_rules().to_vec(),
        }
    }
}

/// Whether `regex` can be the one of a rule: it compiles and never matches nothing.
pub fn check_secret_regex(regex: &str) -> Result<(), SecretRegexError> {
    match Regex::new(regex) {
        Ok(regex) if regex.is_match("") => Err(SecretRegexError::MatchesEmpty),
        Ok(_) => Ok(()),
        Err(_) => Err(SecretRegexError::Invalid),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretRegexError {
    Invalid,
    MatchesEmpty,
}

/// The built-in rule named `name`.
pub fn builtin_secret_rule(name: &str) -> Option<&'static SecretRule> {
    builtin_secret_rules().iter().find(|rule| rule.name == name)
}

/// The rules of [`DEFAULT_SECRETS`]; a test counts them.
pub fn builtin_secret_rules() -> &'static [SecretRule] {
    static RULES: LazyLock<Vec<SecretRule>> = LazyLock::new(|| {
        let document = match DEFAULT_SECRETS.parse::<toml_edit::DocumentMut>() {
            Ok(document) => document,
            Err(error) => {
                // Cannot happen with the file shipped: a test reads it.
                log::error!("invalid built-in secret rules: {error}");
                return Vec::new();
            }
        };
        let Some(tables) = document["secrets"]["rules"].as_array_of_tables() else {
            return Vec::new();
        };
        tables
            .iter()
            .filter_map(|table| {
                let text = |key| table.get(key).and_then(toml_edit::Item::as_str);
                Some(SecretRule {
                    name: text("name")?.to_owned(),
                    regex: text("regex")?.to_owned(),
                    check: match text("check") {
                        Some(name) => SecretCheck::from_name(name)?,
                        None => SecretCheck::Any,
                    },
                    enabled: true,
                })
            })
            .collect()
    });
    &RULES
}

/// What of `rules` the user's file has to hold: their rules, and the built-in ones they
/// changed or turned off.
pub fn secret_rule_changes(rules: &[SecretRule]) -> Vec<&SecretRule> {
    rules
        .iter()
        .filter(|rule| builtin_secret_rule(&rule.name) != Some(*rule))
        .collect()
}

#[cfg(test)]
mod tests;
