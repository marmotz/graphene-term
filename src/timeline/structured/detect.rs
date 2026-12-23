//! Recognizes the format of an output. The first rule that succeeds wins.

use crate::timeline::structured::aligned;
use crate::timeline::structured::table;
use crate::timeline::structured::tree::{self, Node};
use crate::timeline::structured::{Data, Format};

/// Format and parsed content of `text`, the cleaned output of a command.
pub fn detect(text: &str) -> Option<(Format, Data)> {
    if text.trim_start().starts_with(['{', '['])
        && let Some(node) = tree::parse_json(text)
    {
        return Some((Format::Json, Data::Tree(node)));
    }
    // Every other format needs two lines.
    text.lines().filter(|line| !line.trim().is_empty()).nth(1)?;
    if let Some(node) = tree::parse_json_lines(text) {
        return Some((Format::JsonLines, Data::Tree(node)));
    }
    // Tab first: the cells of a TSV may hold commas.
    for (format, delimiter) in [(Format::Tsv, b'\t'), (Format::Csv, b',')] {
        if let Some(table) = table::parse_delimited(text, delimiter) {
            return Some((format, Data::Table(table)));
        }
    }
    // TOML before YAML: `key = value` lines are not structured YAML.
    if let Some(node) = tree::parse_toml(text)
        && matches!(&node, Node::Object(entries) if !entries.is_empty())
    {
        return Some((Format::Toml, Data::Tree(node)));
    }
    // A scalar root is refused: almost any text is a YAML scalar.
    if let Some(node @ (Node::Array(_) | Node::Object(_))) = tree::parse_yaml(text) {
        return Some((Format::Yaml, Data::Tree(node)));
    }
    aligned::parse(text).map(|table| (Format::Aligned, Data::Table(table)))
}

/// Format and parsed content of the output of a running command: only the formats read
/// line by line, a partial document cannot be parsed. With `known`, the format already
/// found, no other one is looked for.
pub fn detect_live(text: &str, known: Option<Format>) -> Option<(Format, Data)> {
    text.lines().filter(|line| !line.trim().is_empty()).nth(1)?;
    [Format::JsonLines, Format::Tsv, Format::Csv, Format::Aligned]
        .into_iter()
        .filter(|format| known.is_none_or(|known| known == *format))
        .find_map(|format| {
            let data = match format {
                Format::JsonLines => Data::Tree(tree::parse_json_lines(text)?),
                Format::Tsv => Data::Table(table::parse_delimited(text, b'\t')?),
                Format::Csv => Data::Table(table::parse_delimited(text, b',')?),
                Format::Aligned => Data::Table(aligned::parse(text)?),
                Format::Json | Format::Yaml | Format::Toml => return None,
            };
            Some((format, data))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_command_offers_only_the_line_by_line_formats() {
        let live = |text, known| detect_live(text, known).map(|(format, _)| format);
        for (text, expected) in [
            ("{\"a\": 1}\n{\"a\": 2}", Some(Format::JsonLines)),
            ("name,age\nada,36", Some(Format::Csv)),
            ("name\tage\nada\t36", Some(Format::Tsv)),
            ("NAME   SIZE\nsrc    4096", Some(Format::Aligned)),
            ("name: ada\nage: 36", None),
            ("title = \"x\"\n[owner]\nname = \"ada\"", None),
            ("{\n  \"a\": 1\n}", None),
            ("name,age", None),
        ] {
            assert_eq!(live(text, None), expected, "{text:?}");
        }
        assert_eq!(live("name,age\nada,36", Some(Format::Aligned)), None);
    }

    fn format(text: &str) -> Option<Format> {
        detect(text).map(|(format, _)| format)
    }

    #[test]
    fn each_format_is_recognized() {
        for (text, expected) in [
            ("{\"a\": 1}\n", Format::Json),
            ("  [\n  1,\n  2\n]\n", Format::Json),
            ("{\"a\": 1}\n{\"a\": 2}\n", Format::JsonLines),
            ("name,age\nada,36\n", Format::Csv),
            ("name\tnote\nada\ta, b\n", Format::Tsv),
            ("title = \"x\"\n[owner]\nname = \"ada\"\n", Format::Toml),
            ("name: ada\nage: 36\n", Format::Yaml),
            ("- one\n- two\n", Format::Yaml),
            ("NAME   SIZE\nsrc    4096\n", Format::Aligned),
        ] {
            assert_eq!(format(text), Some(expected), "{text:?}");
        }
    }

    #[test]
    fn the_parsed_data_comes_with_the_format() {
        let detected = detect("name,age\nada,36\n");
        assert!(matches!(
            detected,
            Some((Format::Csv, Data::Table(table))) if table.columns == ["name", "age"]
        ));
    }

    #[test]
    fn other_texts_are_refused() {
        for text in [
            "",
            "\n\n",
            "hello world\n",
            "The build finished without errors.\nRun the tests before you push.\n",
            // A single line `key: value`, a single line CSV.
            "error: not found\n",
            "a,b\n",
            // CSV with unequal fields.
            "one, two\nthree, four, five\n",
            // YAML scalar over two lines.
            "just some\nwrapped text\n",
            // Looks like JSON but is not.
            "[INFO] started\n[INFO] stopped\n",
            // Comments only: an empty TOML root.
            "# one\n# two\n",
            "total 8\ndrwxr-xr-x  2 user user 4096 Dec  1 10:00 src\n",
        ] {
            assert_eq!(format(text), None, "{text:?}");
        }
    }
}
