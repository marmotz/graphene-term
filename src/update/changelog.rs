//! The journal of the versions, `changelog.toml`, embedded in the binary: the summary of
//! what each released version added or changed, in the five languages of the interface.
//! `scripts/changeset.mjs` writes the detailed entries of a version when it is released,
//! and its summary is added before the release is committed; the application only reads
//! the summaries.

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

/// One point of the summary of a version: a change, or several related ones.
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

/// A released version and the summary of its changes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Version {
    /// `major.minor.patch`.
    pub version: String,
    /// Release date, `YYYY-MM-DD`.
    pub date: String,
    /// Empty between the release script and the writing of the summary. The detailed
    /// `entries` of the file are not read.
    #[serde(default)]
    pub summary: Vec<Entry>,
}

impl Version {
    /// The version number, `None` when `version` is not one.
    pub fn number(&self) -> Option<SemVer> {
        SemVer::parse(&self.version).ok()
    }

    /// The points of the summary of one type, in the order of the journal.
    pub fn of_type(&self, kind: ChangeType) -> impl Iterator<Item = &Entry> {
        self.summary.iter().filter(move |entry| entry.kind == kind)
    }
}

#[derive(Debug, Deserialize)]
struct Journal {
    #[serde(default)]
    versions: Vec<Version>,
}

/// Parses a journal, newest version first as written. The text of a point loses the
/// line break a multi-line TOML string ends with.
pub fn parse(source: &str) -> Result<Vec<Version>, toml::de::Error> {
    let mut journal: Journal = toml::from_str(source)?;
    for entry in journal
        .versions
        .iter_mut()
        .flat_map(|version| version.summary.iter_mut())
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
mod tests;
