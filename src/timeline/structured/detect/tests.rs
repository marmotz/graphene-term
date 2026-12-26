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
