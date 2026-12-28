//! The `{{name}}` parameters of a command (pure).
//!
//! A parameter is `{{name}}`, blanks allowed around the name, which matches
//! `[A-Za-z_][A-Za-z0-9_-]*`. Any other `{{` stays text, so there is no escape character
//! and the `${{ secrets.TOKEN }}` of a GitHub Actions file passes through unchanged.

use std::collections::BTreeMap;

/// A piece of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Segment<'a> {
    Text(&'a str),
    Param(&'a str),
}

/// Reads the parameter starting at the `{{` that opens `text`: its name and the length
/// of the whole `{{ name }}`.
fn parameter_at(text: &str) -> Option<(&str, usize)> {
    let inner = text.strip_prefix("{{")?;
    let after_blanks = inner.trim_start_matches([' ', '\t']);
    let mut chars = after_blanks.char_indices();
    let (_, first) = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    let end = chars
        .find(|&(_, c)| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .map_or(after_blanks.len(), |(index, _)| index);
    let name = &after_blanks[..end];
    let rest = after_blanks[end..].trim_start_matches([' ', '\t']);
    let after = rest.strip_prefix("}}")?;
    Some((name, text.len() - after.len()))
}

pub(super) fn segments(command: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let mut text_start = 0;
    let mut index = 0;
    while let Some(offset) = command[index..].find("{{") {
        let at = index + offset;
        if let Some((name, length)) = parameter_at(&command[at..]) {
            if at > text_start {
                out.push(Segment::Text(&command[text_start..at]));
            }
            out.push(Segment::Param(name));
            index = at + length;
            text_start = index;
        } else {
            // Not a parameter: the first brace is text, the next one may open one.
            index = at + 1;
        }
    }
    if text_start < command.len() {
        out.push(Segment::Text(&command[text_start..]));
    }
    out
}

/// Whether `name` is a valid parameter name.
pub fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The names of the parameters, in order of first appearance, each once.
pub fn names(command: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for segment in segments(command) {
        if let Segment::Param(name) = segment
            && !names.iter().any(|known| known == name)
        {
            names.push(name.to_owned());
        }
    }
    names
}

/// The command with each parameter replaced by its value; a parameter without a value
/// becomes empty.
pub fn fill(command: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(command.len());
    for segment in segments(command) {
        match segment {
            Segment::Text(text) => out.push_str(text),
            Segment::Param(name) => out.push_str(values.get(name).map_or("", String::as_str)),
        }
    }
    out
}

#[cfg(test)]
mod tests;
