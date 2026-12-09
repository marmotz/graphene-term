//! The `{{name}}` parameters of a command (pure).
//!
//! A parameter is `{{name}}`, blanks allowed around the name, which matches
//! `[A-Za-z_][A-Za-z0-9_-]*`. Any other `{{` stays text, so there is no escape character
//! and the `${{ secrets.TOKEN }}` of a GitHub Actions file passes through unchanged.

use std::collections::BTreeMap;

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// A piece of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Segment<'a> {
    Text(&'a str),
    Param(&'a str),
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
fn segments(command: &str) -> Vec<Segment<'_>> {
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

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
/// Whether `name` is a valid parameter name.
pub fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the palette, the next task")
)]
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
mod tests {
    use super::*;

    fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn names_come_in_order_of_first_appearance() {
        assert_eq!(names("a {{b}} {{a}} {{b}} {{c}}"), ["b", "a", "c"]);
    }

    #[test]
    fn blanks_around_the_name_are_allowed() {
        assert_eq!(names("{{ n }} {{\tm}} {{k  }}"), ["n", "m", "k"]);
    }

    #[test]
    fn is_name_follows_the_identifier_syntax() {
        assert!(is_name("a-b_9"));
        assert!(!is_name("") && !is_name("9a") && !is_name("a b"));
    }

    #[test]
    fn names_follow_the_identifier_syntax() {
        assert_eq!(names("{{_a-b9}}"), ["_a-b9"]);
        assert!(names("{{9a}} {{-a}} {{}} {{ }} {{a b}} {{a.b}} {{é}}").is_empty());
    }

    #[test]
    fn other_double_braces_stay_text() {
        let command = "echo ${{ secrets.TOKEN }} {{ unclosed {{";
        assert!(names(command).is_empty());
        assert_eq!(fill(command, &values(&[])), command);
    }

    #[test]
    fn a_parameter_follows_an_extra_brace() {
        assert_eq!(names("{{{x}}}"), ["x"]);
        assert_eq!(fill("{{{x}}}", &values(&[("x", "1")])), "{1}");
    }

    #[test]
    fn fill_replaces_every_occurrence() {
        let filled = fill(
            "a {{x}} b {{ x }} {{y}}",
            &values(&[("x", "1"), ("y", "2")]),
        );
        assert_eq!(filled, "a 1 b 1 2");
    }

    #[test]
    fn a_missing_value_becomes_empty() {
        assert_eq!(fill("a{{x}}b", &values(&[])), "ab");
    }

    #[test]
    fn a_value_is_not_read_again_as_a_parameter() {
        assert_eq!(
            fill("{{x}}", &values(&[("x", "{{y}}"), ("y", "no")])),
            "{{y}}"
        );
    }

    #[test]
    fn multi_line_and_non_ascii_text_is_kept() {
        assert_eq!(fill("é\n{{x}}\nü", &values(&[("x", "-")])), "é\n-\nü");
    }

    #[test]
    fn a_command_without_parameters_is_unchanged() {
        assert!(names("ls -la").is_empty());
        assert_eq!(fill("ls -la", &values(&[])), "ls -la");
    }
}
