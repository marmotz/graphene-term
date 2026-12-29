use super::*;

fn number(text: &str) -> SemVer {
    SemVer::parse(text).unwrap()
}

fn version(number: &str) -> Version {
    Version {
        version: number.to_owned(),
        date: "2026-01-01".to_owned(),
        summary: Vec::new(),
    }
}

fn numbers(versions: &[&Version]) -> Vec<String> {
    versions
        .iter()
        .map(|version| version.version.clone())
        .collect()
}

#[test]
fn every_version_of_the_embedded_journal_has_a_summary_in_five_languages() {
    let journal = parse(SOURCE).expect("changelog.toml parses");
    assert!(!journal.is_empty());
    assert_eq!(versions(), journal.as_slice());
    for version in &journal {
        assert!(version.number().is_some(), "{}", version.version);
        assert!(!version.date.is_empty(), "{}", version.version);
        assert!(
            !version.summary.is_empty(),
            "{} has no summary: write it with the release-notes skill",
            version.version
        );
        for entry in &version.summary {
            for lang in [Lang::EnUs, Lang::Fr, Lang::Es, Lang::De, Lang::It] {
                assert!(
                    !entry.text(lang).is_empty(),
                    "{} has an empty {lang:?} text",
                    version.version
                );
            }
        }
    }
}

#[test]
fn the_journal_is_sorted_newest_first_and_has_the_running_version() {
    let numbers: Vec<_> = versions().iter().filter_map(Version::number).collect();
    assert!(numbers.windows(2).all(|pair| pair[0] > pair[1]));
    let current = release_part(&super::super::current_version());
    assert!(
        numbers.contains(&current),
        "changelog.toml has no {current}: a release adds it"
    );
}

#[test]
fn a_text_follows_the_language_and_its_base_language() {
    let journal = parse(
        r#"
[[versions]]
version = "1.0.0"
date = "2026-01-01"

[[versions.summary]]
type = "fix"
guide = "tabs.md"
en = """
Fixed.
"""
fr = "Corrigé."
es = "Corregido."
de = "Behoben."
it = "Corretto."
"#,
    )
    .unwrap();
    let entry = &journal[0].summary[0];
    assert_eq!(entry.kind, ChangeType::Fix);
    assert_eq!(entry.guide.as_deref(), Some("tabs.md"));
    assert_eq!(entry.text(Lang::EnUs), "Fixed.", "trimmed");
    assert_eq!(entry.text(Lang::EnGb), "Fixed.");
    assert_eq!(entry.text(Lang::Fr), "Corrigé.");
    assert_eq!(entry.text(Lang::FrCa), "Corrigé.");
    assert_eq!(entry.text(Lang::Es), "Corregido.");
    assert_eq!(entry.text(Lang::De), "Behoben.");
    assert_eq!(entry.text(Lang::It), "Corretto.");
}

#[test]
fn the_groups_are_listed_in_the_documented_order() {
    assert_eq!(
        ChangeType::ALL,
        [
            ChangeType::Feature,
            ChangeType::Breaking,
            ChangeType::Removed,
            ChangeType::Deprecated,
            ChangeType::Change,
            ChangeType::Performance,
            ChangeType::Security,
            ChangeType::Fix,
        ]
    );
    for version in versions() {
        for entry in &version.summary {
            assert!(ChangeType::ALL.contains(&entry.kind));
        }
    }
}

#[test]
fn a_point_of_a_summary_missing_a_language_is_refused() {
    let error = parse(
        "[[versions]]\nversion = \"1.0.0\"\ndate = \"2026-01-01\"\n[[versions.summary]]\ntype = \"fix\"\nen = \"x\"\n",
    );
    assert!(error.is_err());
}

#[test]
fn the_summary_is_read_and_the_detailed_entries_are_not() {
    let journal = parse(
        r#"
[[versions]]
version = "1.0.1"
date = "2026-01-02"

[[versions.entries]]
type = "fix"
pr = 3
en = "Only in English."

[[versions]]
version = "1.0.0"
date = "2026-01-01"

[[versions.summary]]
type = "feature"
en = "a"
fr = "b"
es = "c"
de = "d"
it = "e"

[[versions.entries]]
type = "fix"
commit = "abc1234"
en = "Detail."
"#,
    )
    .unwrap();
    assert!(
        journal[0].summary.is_empty(),
        "released, not yet summarized"
    );
    let [point] = journal[1].summary.as_slice() else {
        panic!("one point: {:?}", journal[1].summary);
    };
    assert_eq!(point.kind, ChangeType::Feature);
    assert_eq!(point.text(Lang::Fr), "b");
}

#[test]
fn between_is_open_on_seen_and_closed_on_current() {
    let journal = [
        version("0.6.1"),
        version("0.6.0"),
        version("0.5.1"),
        version("0.5.0"),
    ];
    let pick =
        |seen: &str, current: &str| numbers(&between(&journal, &number(seen), &number(current)));
    assert_eq!(pick("0.5.0", "0.6.1"), ["0.6.1", "0.6.0", "0.5.1"]);
    assert_eq!(pick("0.5.1", "0.6.0"), ["0.6.0"]);
    assert!(pick("0.6.1", "0.6.1").is_empty());
    assert!(pick("0.6.1", "0.5.0").is_empty(), "seen is newer");
    assert!(pick("0.1.0", "0.4.0").is_empty(), "nothing in the range");
}

#[test]
fn between_ignores_the_pre_release_of_a_dev_build() {
    let journal = [version("0.6.1"), version("0.6.0")];
    let dev = number("0.6.1-dev.20261209120000");
    assert_eq!(
        numbers(&between(&journal, &number("0.6.0"), &dev)),
        ["0.6.1"]
    );
    assert!(between(&journal, &dev, &number("0.6.1")).is_empty());
}

#[test]
fn of_type_keeps_the_order_of_the_journal() {
    let mut version = version("1.0.0");
    let entry = |kind, text: &str| Entry {
        kind,
        guide: None,
        en: text.to_owned(),
        fr: text.to_owned(),
        es: text.to_owned(),
        de: text.to_owned(),
        it: text.to_owned(),
    };
    version.summary = vec![
        entry(ChangeType::Fix, "a"),
        entry(ChangeType::Feature, "b"),
        entry(ChangeType::Fix, "c"),
    ];
    let fixes: Vec<_> = version
        .of_type(ChangeType::Fix)
        .map(|entry| entry.text(Lang::EnUs))
        .collect();
    assert_eq!(fixes, ["a", "c"]);
}
