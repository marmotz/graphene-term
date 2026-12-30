use super::*;

const FIXTURE: &str = include_str!("releases.fixture.json");

fn seen(version: Option<&str>) -> State {
    State {
        seen: version.map(str::to_owned),
        ..State::default()
    }
}

fn range(seen: &str, current: &str) -> Range {
    Range {
        seen: Version::parse(seen).unwrap(),
        current: Version::parse(current).unwrap(),
    }
}

#[test]
fn a_first_launch_records_the_version_and_opens_nothing() {
    let current = Version::parse("0.6.1").unwrap();
    // A seen value that is not a version is a first launch.
    for (seen_version, whats_new) in [(None, true), (None, false), (Some("soon"), true)] {
        assert_eq!(
            whats_new_due(&seen(seen_version), &current, whats_new),
            WhatsNew {
                record: Some("0.6.1".to_owned()),
                open: None,
            },
            "{seen_version:?} {whats_new}"
        );
    }
}

#[test]
fn an_older_seen_version_opens_the_changes_after_it_unless_turned_off() {
    let current = Version::parse("0.6.1").unwrap();
    for (whats_new, open) in [(true, Some(range("0.5.0", "0.6.1"))), (false, None)] {
        assert_eq!(
            whats_new_due(&seen(Some("0.5.0")), &current, whats_new),
            WhatsNew {
                record: Some("0.6.1".to_owned()),
                open,
            },
            "{whats_new}"
        );
    }
}

#[test]
fn the_same_or_a_newer_seen_version_changes_nothing() {
    let current = Version::parse("0.6.1").unwrap();
    for seen_version in ["0.6.1", "0.7.0", "1.0.0"] {
        assert_eq!(
            whats_new_due(&seen(Some(seen_version)), &current, true),
            WhatsNew::default(),
            "{seen_version}"
        );
    }
}

#[test]
fn a_dev_build_counts_as_its_release() {
    let dev = Version::parse("0.6.1-dev.20261209120000").unwrap();
    assert_eq!(
        whats_new_due(&seen(Some("0.6.1")), &dev, true),
        WhatsNew::default()
    );
    assert_eq!(
        whats_new_due(&seen(Some("0.6.0")), &dev, true),
        WhatsNew {
            record: Some("0.6.1".to_owned()),
            open: Some(range("0.6.0", "0.6.1")),
        }
    );
    assert_eq!(
        whats_new_due(&seen(None), &dev, true).record.as_deref(),
        Some("0.6.1"),
        "the record has no pre-release part"
    );
}

#[test]
fn the_range_lists_the_journal_versions_after_seen() {
    let numbers: Vec<_> = range("0.5.0", "0.6.1")
        .versions()
        .iter()
        .map(|version| version.version.clone())
        .collect();
    assert!(numbers.contains(&"0.6.1".to_owned()));
    assert!(!numbers.contains(&"0.5.0".to_owned()));
}

#[test]
fn start_records_the_version_before_returning_the_changes() {
    let dir = std::env::temp_dir().join(format!("graphene-whats-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("graphene").join("update.json");
    let current = Version::parse("0.6.1").unwrap();

    // First launch: recorded, nothing to show; the other fields are kept.
    State {
        last_check: 42,
        ..State::default()
    }
    .save(&file)
    .unwrap();
    assert_eq!(start_whats_new(&file, &current, true), None);
    let state = State::load(&file);
    assert_eq!(state.seen.as_deref(), Some("0.6.1"));
    assert_eq!(state.last_check, 42);

    // Same version again: nothing.
    assert_eq!(start_whats_new(&file, &current, true), None);

    // A newer version: the changes since the recorded one, recorded at once.
    let newer = Version::parse("0.7.0").unwrap();
    assert_eq!(
        start_whats_new(&file, &newer, true),
        Some(range("0.6.1", "0.7.0"))
    );
    assert_eq!(State::load(&file).seen.as_deref(), Some("0.7.0"));
    assert_eq!(start_whats_new(&file, &newer, true), None);

    // A downgrade leaves the highest version seen.
    assert_eq!(start_whats_new(&file, &current, true), None);
    assert_eq!(State::load(&file).seen.as_deref(), Some("0.7.0"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn release(tag: &str) -> Release {
    Release {
        tag: tag.to_owned(),
        url: format!("https://github.com/marmotz/graphene-term/releases/tag/{tag}"),
    }
}

fn github(tag: &str, draft: bool) -> GithubRelease {
    GithubRelease {
        tag_name: tag.to_owned(),
        html_url: release(tag).url,
        draft,
    }
}

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn current_build_is_a_version() {
    assert_eq!(current_version().to_string(), crate::VERSION);
}

#[test]
fn channel_from_build() {
    assert_eq!(Channel::from_build("stable"), Channel::Stable);
    assert_eq!(Channel::from_build("dev"), Channel::Dev);
}

#[test]
fn parse_tag_strips_the_v_prefix() {
    assert_eq!(parse_tag("v0.1.0"), Some(version("0.1.0")));
    assert_eq!(
        parse_tag("0.1.0-dev.20261112093000"),
        Some(version("0.1.0-dev.20261112093000"))
    );
    assert_eq!(parse_tag("nightly"), None);
}

#[test]
fn a_notice_is_given_only_for_a_newer_release_that_is_not_ignored() {
    const DEV: &str = "0.1.0-dev.20261112000000";
    // Running version, latest release, ignored tag, whether it is notified.
    let cases = [
        ("0.1.0-dev.20261101000000", "v0.1.1", None, true),
        (
            "0.1.0-dev.20261101000000",
            "v0.1.1-dev.20261112000000",
            None,
            true,
        ),
        (DEV, "v0.1.0-dev.20261120000000", None, false),
        (DEV, "v0.1.0-dev.20261112000000", None, false),
        (DEV, "v0.1.0-dev.20261101000000", None, false),
        (DEV, "v0.0.9", None, false),
        // The release of a dev build.
        (DEV, "v0.1.0", None, false),
        ("0.1.0", "v0.1.0", None, false),
        ("0.1.0", "v0.1.1", None, true),
        ("0.1.0", "v0.2.0", Some("v0.2.0"), false),
        ("0.1.0", "v0.3.0", Some("v0.2.0"), true),
        // Not a version.
        ("0.1.0", "latest", None, false),
    ];
    for (current, tag, ignored, notified) in cases {
        let latest = release(tag);
        assert_eq!(
            notice(&version(current), Some(&latest), ignored),
            notified.then(|| latest.clone()),
            "{current} {tag} {ignored:?}"
        );
    }
    assert_eq!(notice(&version(DEV), None, None), None);
}

#[test]
fn select_latest_takes_the_highest_version_but_no_draft_nor_unparsable_tag() {
    let releases = [
        github("v0.1.0-dev.20261101000000", false),
        github("v0.1.0", false),
        github("v0.1.0-dev.20261112000000", false),
    ];
    assert_eq!(select_latest(&releases), Some(release("v0.1.0")));
    let releases = [
        github("v0.1.0-dev.20261101000000", false),
        github("v0.2.0", true),
        github("nightly", false),
    ];
    assert_eq!(
        select_latest(&releases),
        Some(release("v0.1.0-dev.20261101000000"))
    );
    assert_eq!(select_latest(&[github("nightly", false)]), None);
    assert_eq!(select_latest(&[]), None);
}

#[test]
fn parse_response_reads_the_answer_of_each_channel() {
    assert_eq!(
        parse_response(Channel::Dev, FIXTURE).unwrap(),
        Some(release("v0.1.0-dev.4"))
    );

    let releases: Vec<serde_json::Value> = serde_json::from_str(FIXTURE).unwrap();
    let mut latest = releases[1].clone();
    latest["tag_name"] = "v0.1.0".into();
    latest["html_url"] = release("v0.1.0").url.into();
    let body = serde_json::to_string(&latest).unwrap();
    assert_eq!(
        parse_response(Channel::Stable, &body).unwrap(),
        Some(release("v0.1.0"))
    );
}

#[test]
fn parse_invalid_response() {
    assert!(parse_response(Channel::Dev, "{\"message\": \"Not Found\"}").is_err());
    assert!(parse_response(Channel::Stable, "<html>").is_err());
}

#[test]
fn repository_from_cargo_toml() {
    assert_eq!(
        repository_path(env!("CARGO_PKG_REPOSITORY")),
        Some("marmotz/graphene-term")
    );
    assert_eq!(
        repository_path("https://github.com/owner/name.git/"),
        Some("owner/name")
    );
    assert_eq!(repository_path("https://gitlab.com/owner/name"), None);
    assert_eq!(repository_path("https://github.com/owner"), None);
}

#[test]
fn endpoints_per_channel() {
    assert_eq!(
        releases_url(Channel::Dev),
        "https://api.github.com/repos/marmotz/graphene-term/releases?per_page=30"
    );
    assert_eq!(
        releases_url(Channel::Stable),
        "https://api.github.com/repos/marmotz/graphene-term/releases/latest"
    );
}

#[test]
fn only_the_auto_interval_depends_on_the_channel() {
    let cases = [
        (UpdateInterval::Auto, 6, 24),
        (UpdateInterval::Hours6, 6, 6),
        (UpdateInterval::Hours12, 12, 12),
        (UpdateInterval::Hours24, 24, 24),
        (UpdateInterval::Days2, 48, 48),
        (UpdateInterval::Days3, 72, 72),
        (UpdateInterval::Week1, 168, 168),
    ];
    for (value, dev, stable) in cases {
        for (channel, hours) in [(Channel::Dev, dev), (Channel::Stable, stable)] {
            assert_eq!(
                interval(value, channel),
                Duration::from_secs(hours * 3_600),
                "{value:?}"
            );
        }
    }
}

#[test]
fn due_is_one_interval_after_the_last_check() {
    let six_hours = Duration::from_secs(6 * 3_600);
    assert_eq!(due(1_000, six_hours), 1_000 + 6 * 3_600);
    // Never checked: due at once.
    assert_eq!(due(0, six_hours), 6 * 3_600);
    assert_eq!(due(u64::MAX, six_hours), u64::MAX);
}

#[test]
fn refresh_records_a_successful_check() {
    let mut state = State {
        ignored: Some("v0.2.0".to_owned()),
        ..State::default()
    };
    assert!(refresh(&mut state, 5_000, || Ok(Some(release("v0.3.0")))));
    assert_eq!(
        state,
        State {
            last_check: 5_000,
            latest: Some(release("v0.3.0")),
            ignored: Some("v0.2.0".to_owned()),
            seen: None,
        }
    );
    assert!(refresh(&mut state, 6_000, || Ok(None)));
    assert_eq!(state.last_check, 6_000);
    assert_eq!(state.latest, None);
}

#[test]
fn refresh_keeps_the_state_on_error() {
    let mut state = State {
        last_check: 1_000,
        latest: Some(release("v0.2.0")),
        ignored: None,
        seen: None,
    };
    let before = state.clone();
    assert!(!refresh(&mut state, 5_000, || anyhow::bail!("offline")));
    assert_eq!(state, before);
}

/// Calls the real GitHub API: run by hand with `cargo test -- --ignored`.
#[test]
#[ignore = "network"]
fn fetch_latest_from_github() {
    let latest = fetch_latest(Channel::Dev).unwrap().unwrap();
    assert!(parse_tag(&latest.tag).is_some(), "{latest:?}");
    fetch_latest(Channel::Stable).unwrap();
}
