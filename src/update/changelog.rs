//! The journal of the versions, `changelog.toml`, embedded in the binary: what each
//! released version added or changed, in the five languages of the interface. The file
//! is written by `scripts/changeset.mjs` when a version is released; the application
//! only reads it.

use std::sync::LazyLock;

use semver::Version as SemVer;
use serde::Deserialize;

use crate::i18n::Lang;

/// The journal as written in the repository.
const SOURCE: &str = include_str!("../../changelog.toml");

/// The kind of a change, in the order the journal groups them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeType {
    Feature,
    Breaking,
    Removed,
    Deprecated,
    Change,
    Performance,
    Security,
    Fix,
}

impl ChangeType {
    /// Every type, in the order the groups are shown.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the journal view, which comes next")
    )]
    pub const ALL: [ChangeType; 8] = [
        ChangeType::Feature,
        ChangeType::Breaking,
        ChangeType::Removed,
        ChangeType::Deprecated,
        ChangeType::Change,
        ChangeType::Performance,
        ChangeType::Security,
        ChangeType::Fix,
    ];
}

/// One change of a version.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entry {
    #[serde(rename = "type")]
    pub kind: ChangeType,
    /// Page of the guide that explains the change, when there is one.
    #[serde(default)]
    pub guide: Option<String>,
    en: String,
    fr: String,
    es: String,
    de: String,
    it: String,
}

impl Entry {
    /// The text of the change in `lang`: in its base language for a regional variant
    /// (`fr-CA` reads French). Markdown, without surrounding blank lines.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the journal view, which comes next")
    )]
    pub fn text(&self, lang: Lang) -> &str {
        match lang.parent().unwrap_or(lang) {
            Lang::Fr => &self.fr,
            Lang::Es => &self.es,
            Lang::De => &self.de,
            Lang::It => &self.it,
            Lang::EnUs | Lang::EnGb | Lang::FrCa => &self.en,
        }
    }
}

/// A released version and its changes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Version {
    /// `major.minor.patch`.
    pub version: String,
    /// Release date, `YYYY-MM-DD`.
    pub date: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl Version {
    /// The version number, `None` when `version` is not one.
    pub fn number(&self) -> Option<SemVer> {
        SemVer::parse(&self.version).ok()
    }

    /// The entries of one type, in the order of the journal.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the journal view, which comes next")
    )]
    pub fn of_type(&self, kind: ChangeType) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| entry.kind == kind)
    }
}

#[derive(Debug, Deserialize)]
struct Journal {
    #[serde(default)]
    versions: Vec<Version>,
}

/// Parses a journal, newest version first as written. The text of an entry loses the
/// line break a multi-line TOML string ends with.
pub fn parse(source: &str) -> Result<Vec<Version>, toml::de::Error> {
    let mut journal: Journal = toml::from_str(source)?;
    for entry in journal
        .versions
        .iter_mut()
        .flat_map(|version| version.entries.iter_mut())
    {
        for text in [
            &mut entry.en,
            &mut entry.fr,
            &mut entry.es,
            &mut entry.de,
            &mut entry.it,
        ] {
            *text = text.trim().to_owned();
        }
    }
    Ok(journal.versions)
}

static VERSIONS: LazyLock<Vec<Version>> = LazyLock::new(|| {
    parse(SOURCE).unwrap_or_else(|error| {
        // A test parses the embedded file, so this cannot ship.
        log::error!("cannot read the embedded changelog.toml: {error}");
        Vec::new()
    })
});

/// The embedded journal, newest version first.
pub fn versions() -> &'static [Version] {
    &VERSIONS
}

/// `version` without its pre-release and build metadata: a dev build of `X.Y.Z` counts
/// as `X.Y.Z`.
pub fn release_part(version: &SemVer) -> SemVer {
    SemVer::new(version.major, version.minor, version.patch)
}

/// The versions in `]seen, current]`, newest first, compared on `major.minor.patch`
/// only. Empty when `seen` is not older than `current`.
pub fn between<'a>(journal: &'a [Version], seen: &SemVer, current: &SemVer) -> Vec<&'a Version> {
    let (seen, current) = (release_part(seen), release_part(current));
    journal
        .iter()
        .filter(|version| {
            version
                .number()
                .is_some_and(|number| number > seen && number <= current)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> SemVer {
        SemVer::parse(text).unwrap()
    }

    fn version(number: &str) -> Version {
        Version {
            version: number.to_owned(),
            date: "2026-01-01".to_owned(),
            entries: Vec::new(),
        }
    }

    fn numbers(versions: &[&Version]) -> Vec<String> {
        versions
            .iter()
            .map(|version| version.version.clone())
            .collect()
    }

    #[test]
    fn the_embedded_journal_parses_with_five_texts_everywhere() {
        let journal = parse(SOURCE).expect("changelog.toml parses");
        assert!(!journal.is_empty());
        assert_eq!(versions(), journal.as_slice());
        for version in &journal {
            assert!(version.number().is_some(), "{}", version.version);
            assert!(!version.date.is_empty(), "{}", version.version);
            for entry in &version.entries {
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

[[versions.entries]]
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
        let entry = &journal[0].entries[0];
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
            for entry in &version.entries {
                assert!(ChangeType::ALL.contains(&entry.kind));
            }
        }
    }

    #[test]
    fn an_entry_missing_a_language_is_refused() {
        let error = parse(
            "[[versions]]\nversion = \"1.0.0\"\ndate = \"2026-01-01\"\n[[versions.entries]]\ntype = \"fix\"\nen = \"x\"\n",
        );
        assert!(error.is_err());
    }

    #[test]
    fn between_is_open_on_seen_and_closed_on_current() {
        let journal = [
            version("0.6.1"),
            version("0.6.0"),
            version("0.5.1"),
            version("0.5.0"),
        ];
        let pick = |seen: &str, current: &str| {
            numbers(&between(&journal, &number(seen), &number(current)))
        };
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
        version.entries = vec![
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
}
