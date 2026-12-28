//! Update check: asks GitHub for the newest release of the running binary's channel and
//! decides whether to notify the user. The HTTP call is a thin adapter; the decisions
//! (`notice`, release selection, scheduling) are pure functions.

pub mod changelog;
pub mod checker;
pub mod installed;
pub mod state;

use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::config::UpdateInterval;
use state::State;

/// Timeout of one GitHub request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Number of releases fetched by a dev build.
const RELEASES_PER_PAGE: u32 = 30;

const HOUR: u64 = 3_600;
const DAY: u64 = 24 * HOUR;

/// Release channel of the running binary, embedded by `build.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Notified of every release, pre-releases included.
    Dev,
    /// Notified of stable releases only.
    Stable,
}

impl Channel {
    pub fn current() -> Self {
        Self::from_build(env!("GRAPHENE_BUILD_CHANNEL"))
    }

    fn from_build(value: &str) -> Self {
        if value == "stable" {
            Self::Stable
        } else {
            Self::Dev
        }
    }
}

/// A release to notify: its tag and its GitHub page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub url: String,
}

/// The fields of a GitHub release used by the check.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
}

/// The running binary's version.
#[expect(
    clippy::expect_used,
    reason = "`build.rs` computes the version, and the tests parse it"
)]
pub fn current_version() -> Version {
    Version::parse(crate::VERSION).expect("GRAPHENE_VERSION is a valid semver version")
}

/// Parses a release tag: `v0.1.0-dev.20261112093000` or `0.1.0`.
pub fn parse_tag(tag: &str) -> Option<Version> {
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()
}

/// Time between two checks. `auto` is 6 hours for a dev build, 24 hours for a stable one.
pub fn interval(interval: UpdateInterval, channel: Channel) -> Duration {
    let secs = match interval {
        UpdateInterval::Auto => match channel {
            Channel::Dev => 6 * HOUR,
            Channel::Stable => 24 * HOUR,
        },
        UpdateInterval::Hours6 => 6 * HOUR,
        UpdateInterval::Hours12 => 12 * HOUR,
        UpdateInterval::Hours24 => 24 * HOUR,
        UpdateInterval::Days2 => 2 * DAY,
        UpdateInterval::Days3 => 3 * DAY,
        UpdateInterval::Week1 => 7 * DAY,
    };
    Duration::from_secs(secs)
}

/// Unix time of the next check after a check made at `last_check`.
pub fn due(last_check: u64, interval: Duration) -> u64 {
    last_check.saturating_add(interval.as_secs())
}

/// The release to show: `latest` when it is newer than the release part of `current`
/// and not the ignored tag, so a dev build of `X.Y.Z` is only notified of a release
/// strictly greater than `X.Y.Z`. A tag that is not a version is never shown.
pub fn notice(
    current: &Version,
    latest: Option<&Release>,
    ignored: Option<&str>,
) -> Option<Release> {
    let latest = latest?;
    if ignored == Some(latest.tag.as_str()) {
        return None;
    }
    let version = parse_tag(&latest.tag)?;
    (version > release_floor(current)).then(|| latest.clone())
}

/// `current` without its pre-release and build metadata: a dev build of `X.Y.Z` is
/// made from code at or after the published `X.Y.Z`.
fn release_floor(current: &Version) -> Version {
    changelog::release_part(current)
}

/// The versions whose changes the user has not seen: `]seen, current]`, compared on
/// `major.minor.patch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub seen: Version,
    pub current: Version,
}

impl Range {
    /// The journal's versions in the range, newest first.
    pub fn versions(&self) -> Vec<&'static changelog::Version> {
        changelog::between(changelog::versions(), &self.seen, &self.current)
    }
}

/// What the start of a version must do about the changes it brings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WhatsNew {
    /// The version to record as seen (`major.minor.patch`), `None` to leave it as is.
    pub record: Option<String>,
    /// The changes to show, `None` to show nothing.
    pub open: Option<Range>,
}

/// Decides, at the start of a window process running `current`, whether to show what
/// changed since `state.seen`:
///
/// - no version seen (first launch, or an `update.json` from before this record): it is
///   recorded and nothing opens, as no earlier version is known;
/// - an older one seen: it is recorded, and the changes open when `whats_new` is on;
/// - the same or a newer one seen (a downgrade): nothing changes.
///
/// Versions compare on `major.minor.patch`, so a dev build of `X.Y.Z` counts as `X.Y.Z`.
pub fn whats_new_due(state: &State, current: &Version, whats_new: bool) -> WhatsNew {
    let current = release_floor(current);
    let seen = state
        .seen
        .as_deref()
        .and_then(|seen| Version::parse(seen).ok())
        .map(|seen| release_floor(&seen));
    match seen {
        Some(seen) if seen >= current => WhatsNew::default(),
        Some(seen) => WhatsNew {
            record: Some(current.to_string()),
            open: whats_new.then(|| Range { seen, current }),
        },
        None => WhatsNew {
            record: Some(current.to_string()),
            open: None,
        },
    }
}

/// Applies [`whats_new_due`] to the state file `file`: records the version before the
/// caller opens anything, so that a window closed without reading does not bring the
/// changes back. Returns the changes to show.
pub fn start_whats_new(file: &Path, current: &Version, whats_new: bool) -> Option<Range> {
    let mut state = State::load(file);
    let due = whats_new_due(&state, current, whats_new);
    if let Some(record) = due.record {
        state.seen = Some(record);
        if let Err(error) = state.save(file) {
            log::warn!(
                "cannot record the version seen in {}: {error}",
                file.display()
            );
        }
    }
    due.open
}

/// The highest version among `releases`, drafts and tags that are not a version
/// excluded. Pre-releases and stable releases compete: `0.1.0` beats `0.1.0-dev.X`.
fn select_latest(releases: &[GithubRelease]) -> Option<Release> {
    releases
        .iter()
        .filter(|release| !release.draft)
        .filter_map(|release| Some((parse_tag(&release.tag_name)?, release)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, release)| release.into())
}

impl From<&GithubRelease> for Release {
    fn from(release: &GithubRelease) -> Self {
        Release {
            tag: release.tag_name.clone(),
            url: release.html_url.clone(),
        }
    }
}

/// Picks the release to compare against from a GitHub response body: the list of
/// releases for a dev build, the latest stable release for a stable build.
fn parse_response(channel: Channel, body: &str) -> anyhow::Result<Option<Release>> {
    match channel {
        Channel::Dev => {
            let releases: Vec<GithubRelease> = serde_json::from_str(body)?;
            Ok(select_latest(&releases))
        }
        Channel::Stable => {
            let release: GithubRelease = serde_json::from_str(body)?;
            Ok(select_latest(std::slice::from_ref(&release)))
        }
    }
}

/// `owner/name` of a GitHub repository URL.
fn repository_path(url: &str) -> Option<&str> {
    let path = url.strip_prefix("https://github.com/")?;
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (path.split('/').count() == 2).then_some(path)
}

/// The GitHub API endpoint queried by `channel`.
fn releases_url(channel: Channel) -> String {
    #[expect(
        clippy::expect_used,
        reason = "the URL is a constant of `Cargo.toml`, read by the tests"
    )]
    let repository = repository_path(env!("CARGO_PKG_REPOSITORY"))
        .expect("Cargo.toml `repository` is a GitHub repository URL");
    let base = format!("https://api.github.com/repos/{repository}/releases");
    match channel {
        Channel::Dev => format!("{base}?per_page={RELEASES_PER_PAGE}"),
        Channel::Stable => format!("{base}/latest"),
    }
}

/// Asks GitHub for the newest release of `channel`. `Ok(None)` when there is none.
pub fn fetch_latest(channel: Channel) -> anyhow::Result<Option<Release>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(REQUEST_TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into();
    let url = releases_url(channel);
    let mut response = agent
        .get(&url)
        .header("User-Agent", format!("graphene/{}", crate::VERSION))
        .header("Accept", "application/vnd.github+json")
        .call()
        .with_context(|| format!("GET {url}"))?;
    let status = response.status().as_u16();
    // `/releases/latest` answers 404 when there is no stable release yet.
    if status == 404 && channel == Channel::Stable {
        return Ok(None);
    }
    anyhow::ensure!(status == 200, "GET {url}: HTTP {status}");
    let body = response
        .body_mut()
        .read_to_string()
        .with_context(|| format!("GET {url}: reading the body"))?;
    parse_response(channel, &body).with_context(|| format!("GET {url}: parsing the body"))
}

/// Runs a check at `now` with `fetch` and records its result in `state`. A failed check
/// is logged at `debug` and leaves `state` unchanged, so the next one waits for the next
/// interval only if it succeeds. Returns whether `state` changed.
pub fn refresh(
    state: &mut State,
    now: u64,
    fetch: impl FnOnce() -> anyhow::Result<Option<Release>>,
) -> bool {
    match fetch() {
        Ok(latest) => {
            state.last_check = now;
            state.latest = latest;
            true
        }
        Err(error) => {
            log::debug!("update check failed: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests;
