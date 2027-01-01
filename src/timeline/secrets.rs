//! Secret detection and masking. A detected value becomes `[secret N]`, with the same
//! number for the same value. Pure. Detection cannot find everything: the interface must
//! not suggest it does.

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use regex::Regex;

use crate::config::{SecretCheck, SecretRule, builtin_secret_rules};

/// Shortest known value also masked where no pattern recognises it.
const REPEATED_MIN: usize = 6;

/// Groups that may hold the secret; `od` and `os` are a password quoted after the user name.
const GROUPS: [&str; 5] = ["v", "d", "s", "od", "os"];

/// The enabled rules, compiled. The secret is one of the [`GROUPS`], the whole match
/// without one.
#[derive(Clone)]
pub struct SecretPatterns(Arc<[(Regex, SecretCheck)]>);

impl SecretPatterns {
    /// The patterns of the enabled rules of `rules`.
    pub fn new(rules: &[SecretRule]) -> Self {
        Self(
            rules
                .iter()
                .filter(|rule| rule.enabled)
                .filter_map(|rule| match Regex::new(&rule.regex) {
                    Ok(regex) => Some((regex, rule.check)),
                    Err(error) => {
                        // The configuration rejects such a rule before this.
                        log::warn!("invalid secret rule {}: {error}", rule.name);
                        None
                    }
                })
                .collect(),
        )
    }
}

/// The patterns of the configuration last loaded, the built-in ones before.
static ACTIVE: LazyLock<RwLock<(Vec<SecretRule>, SecretPatterns)>> = LazyLock::new(|| {
    let rules = builtin_secret_rules().to_vec();
    let patterns = SecretPatterns::new(&rules);
    RwLock::new((rules, patterns))
});

/// Makes `rules` the ones of the maskers created from now on.
pub fn set_rules(rules: &[SecretRule]) {
    // A poisoned lock still holds a whole pair: it is only ever replaced at once.
    let mut active = ACTIVE.write().unwrap_or_else(PoisonError::into_inner);
    if active.0 != rules {
        *active = (rules.to_vec(), SecretPatterns::new(rules));
    }
}

fn active_patterns() -> SecretPatterns {
    ACTIVE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .1
        .clone()
}

/// Whether `value`, matched by a rule checking `check`, is a secret.
fn accepts(check: SecretCheck, value: &str) -> bool {
    // A reference to a variable or a placeholder is not a value.
    let literal = !value.starts_with(['$', '<', '{', '[', '*', '&', '=', '%']);
    match check {
        SecretCheck::Any => true,
        SecretCheck::Digit => value.bytes().any(|byte| byte.is_ascii_digit()),
        SecretCheck::LongLiteral => literal && value.len() >= 8,
        SecretCheck::Literal => literal,
        SecretCheck::Assigned => {
            literal
                && !value.bytes().all(|byte| byte.is_ascii_digit())
                && !["null", "none", "nil", "true", "false", "undefined"]
                    .iter()
                    .any(|word| value.eq_ignore_ascii_case(word))
        }
    }
}

/// A masked text.
#[derive(Debug, PartialEq, Eq)]
pub struct Masked {
    pub text: String,
    /// Numbers of the secrets found in the text, the restored ones included.
    pub found: BTreeSet<usize>,
}

/// The secrets met so far: the number of a value is its position, from 1.
///
/// Not `Debug`: the values must not reach the logs.
#[derive(Clone)]
pub struct Masker {
    patterns: SecretPatterns,
    values: Vec<String>,
}

impl Default for Masker {
    /// A masker with the rules in use, which it keeps for its lifetime.
    fn default() -> Self {
        Self::new(active_patterns())
    }
}

impl Masker {
    pub fn new(patterns: SecretPatterns) -> Self {
        Self {
            patterns,
            values: Vec::new(),
        }
    }

    /// The value numbered `number`.
    pub fn value(&self, number: usize) -> Option<&str> {
        self.values.get(number.checked_sub(1)?).map(String::as_str)
    }

    /// `text` with its secrets replaced, except those whose number is in `restored`.
    pub fn mask(&mut self, text: &str, restored: &BTreeSet<usize>) -> Masked {
        let mut masked = Masked {
            text: String::with_capacity(text.len()),
            found: BTreeSet::new(),
        };
        let mut copied = 0;
        for (span, number) in self.ranges(text) {
            masked.found.insert(number);
            if restored.contains(&number) {
                continue;
            }
            masked.text.push_str(&text[copied..span.start]);
            masked.text.push_str(&format!("[secret {number}]"));
            copied = span.end;
        }
        masked.text.push_str(&text[copied..]);
        masked
    }

    /// The secret parts of `text`, in order and apart, each with the number of its value,
    /// remembered for the texts masked next.
    pub fn ranges(&mut self, text: &str) -> Vec<(Range<usize>, usize)> {
        self.spans(text)
            .into_iter()
            .map(|span| {
                let number = self.register(&text[span.clone()]);
                (span, number)
            })
            .collect()
    }

    /// Secret parts of `text`, in order, the overlapping ones merged. Unlike
    /// [`Masker::ranges`], nothing is remembered.
    pub fn spans(&self, text: &str) -> Vec<Range<usize>> {
        let mut spans = Vec::new();
        for (regex, check) in self.patterns.0.iter() {
            for captures in regex.captures_iter(text) {
                let found = GROUPS
                    .iter()
                    .find_map(|name| captures.name(name))
                    .or_else(|| captures.get(0));
                if let Some(found) = found.filter(|found| accepts(*check, found.as_str())) {
                    spans.push(found.range());
                }
            }
        }
        for value in &self.values {
            if value.len() >= REPEATED_MIN {
                spans.extend(
                    text.match_indices(value.as_str())
                        .map(|(start, value)| start..start + value.len()),
                );
            }
        }
        spans.sort_by_key(|span| (span.start, span.end));
        let mut merged: Vec<Range<usize>> = Vec::with_capacity(spans.len());
        for span in spans {
            match merged.last_mut() {
                Some(last) if span.start < last.end => last.end = last.end.max(span.end),
                _ => merged.push(span),
            }
        }
        merged
    }

    /// Remembers `value` as a secret and gives its number, the one it already has if it
    /// is known.
    pub fn register(&mut self, value: &str) -> usize {
        match self.values.iter().position(|known| known == value) {
            Some(index) => index + 1,
            None => {
                self.values.push(value.to_owned());
                self.values.len()
            }
        }
    }
}

#[cfg(test)]
mod tests;
