use super::*;

const HOUR: u64 = 3_600;
/// A realistic Unix time: a state never checked (`last_check = 0`) is long overdue.
const NOW: u64 = 1_800_000_000;
const SIX_HOURS: Duration = Duration::from_secs(6 * HOUR);
/// The Unix time the incident was reported (2026-12-06), before the poisoned check.
const REPORTED: u64 = 1_796_546_271;

/// The state of the real incident: a check recorded while the system clock
/// displayed 2027-01-01, its cached release frozen on the one current back then.
fn poisoned() -> State {
    State {
        last_check: 1_798_842_609,
        latest: Some(release("v0.2.1")),
        ignored: None,
        seen: None,
    }
}

fn release(tag: &str) -> Release {
    Release {
        tag: tag.to_owned(),
        url: format!("https://github.com/marmotz/graphene-term/releases/tag/{tag}"),
    }
}

fn current() -> Version {
    Version::parse("0.1.0").unwrap()
}

fn unreachable_fetch() -> anyhow::Result<Option<Release>> {
    panic!("no check expected")
}

#[test]
fn never_checked_checks_at_once() {
    let mut state = State::default();
    let tick = tick(&mut state, NOW, SIX_HOURS, &current(), || {
        Ok(Some(release("v0.2.0")))
    });
    assert_eq!(
        tick,
        Tick {
            state_changed: true,
            notice: Some(release("v0.2.0")),
            wake_at: NOW + 6 * HOUR,
        }
    );
    assert_eq!(state.last_check, NOW);
}

#[test]
fn a_check_in_the_future_is_caught_up_at_once() {
    let mut state = poisoned();
    let tick = tick(
        &mut state,
        REPORTED,
        SIX_HOURS,
        &Version::parse("0.5.1").unwrap(),
        || Ok(Some(release("v0.6.0"))),
    );
    assert_eq!(
        tick,
        Tick {
            state_changed: true,
            notice: Some(release("v0.6.0")),
            wake_at: REPORTED + 6 * HOUR,
        }
    );
    assert_eq!(state.last_check, REPORTED);
    assert_eq!(state.latest, Some(release("v0.6.0")));
}

#[test]
fn a_check_in_the_future_keeps_the_ignored_tag() {
    let mut state = State {
        ignored: Some("v0.2.0".to_owned()),
        ..poisoned()
    };
    let tick = tick(
        &mut state,
        REPORTED,
        SIX_HOURS,
        &Version::parse("0.5.1").unwrap(),
        || Ok(Some(release("v0.6.0"))),
    );
    assert_eq!(tick.notice, Some(release("v0.6.0")));
    assert_eq!(state.ignored, Some("v0.2.0".to_owned()));
}

#[test]
fn a_check_in_the_future_drops_the_cache_offline() {
    let mut state = poisoned();
    let tick = tick(&mut state, REPORTED, SIX_HOURS, &current(), || {
        anyhow::bail!("offline")
    });
    assert_eq!(
        tick,
        Tick {
            state_changed: false,
            notice: None,
            wake_at: REPORTED + HOUR,
        }
    );
    assert_eq!(state.last_check, 0);
    assert_eq!(state.latest, None);
}

#[test]
fn fresh_cache_is_reused_without_a_check() {
    let mut state = State {
        last_check: 10_000,
        latest: Some(release("v0.2.0")),
        ignored: None,
        seen: None,
    };
    let tick = tick(
        &mut state,
        10_000 + HOUR,
        SIX_HOURS,
        &current(),
        unreachable_fetch,
    );
    assert_eq!(
        tick,
        Tick {
            state_changed: false,
            notice: Some(release("v0.2.0")),
            wake_at: 10_000 + 6 * HOUR,
        }
    );
}

#[test]
fn due_check_refreshes_the_cache() {
    let mut state = State {
        last_check: 10_000,
        latest: Some(release("v0.2.0")),
        ignored: None,
        seen: None,
    };
    let now = 10_000 + 6 * HOUR;
    let tick = tick(&mut state, now, SIX_HOURS, &current(), || {
        Ok(Some(release("v0.3.0")))
    });
    assert!(tick.state_changed);
    assert_eq!(tick.notice, Some(release("v0.3.0")));
    assert_eq!(tick.wake_at, now + 6 * HOUR);
}

#[test]
fn failed_check_keeps_the_cache_and_retries_later() {
    let mut state = State {
        last_check: 10_000,
        latest: Some(release("v0.2.0")),
        ignored: None,
        seen: None,
    };
    let now = 10_000 + 7 * HOUR;
    let tick = tick(&mut state, now, SIX_HOURS, &current(), || {
        anyhow::bail!("offline")
    });
    assert_eq!(
        tick,
        Tick {
            state_changed: false,
            notice: Some(release("v0.2.0")),
            wake_at: now + HOUR,
        }
    );
}

#[test]
fn retry_delay_is_capped_by_the_interval() {
    let mut state = State::default();
    let interval = Duration::from_secs(60);
    let tick = tick(&mut state, 10_000, interval, &current(), || {
        anyhow::bail!("offline")
    });
    assert_eq!(tick.wake_at, 10_060);
}

#[test]
fn ignored_or_older_release_gives_no_notice() {
    let mut state = State {
        last_check: 10_000,
        latest: Some(release("v0.2.0")),
        ignored: Some("v0.2.0".to_owned()),
        seen: None,
    };
    let tick_ignored = tick(&mut state, 10_000, SIX_HOURS, &current(), unreachable_fetch);
    assert_eq!(tick_ignored.notice, None);

    let mut state = State {
        last_check: 10_000,
        latest: Some(release("v0.0.9")),
        ignored: None,
        seen: None,
    };
    let tick_older = tick(&mut state, 10_000, SIX_HOURS, &current(), unreachable_fetch);
    assert_eq!(tick_older.notice, None);
}

#[test]
fn longer_interval_postpones_the_next_wake_up() {
    let mut state = State {
        last_check: 10_000,
        latest: None,
        ignored: None,
        seen: None,
    };
    let week = Duration::from_secs(7 * 24 * HOUR);
    let tick = tick(
        &mut state,
        10_000 + 6 * HOUR,
        week,
        &current(),
        unreachable_fetch,
    );
    assert!(!tick.state_changed);
    assert_eq!(tick.wake_at, 10_000 + 7 * 24 * HOUR);
}

#[test]
fn disabled_checker_starts_no_thread() {
    let notified = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = notified.clone();
    let mut checker = Checker::new(move |release| sink.lock().unwrap().push(release));
    checker.apply(&UpdatesConfig {
        check: false,
        interval: crate::config::UpdateInterval::Auto,
        whats_new: true,
    });
    assert!(checker.sender.is_none());
    // Nothing was running: no notice to clear.
    assert!(notified.lock().unwrap().is_empty());
}
