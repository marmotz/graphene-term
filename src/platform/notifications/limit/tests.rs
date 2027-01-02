use super::*;

const LIMIT: RateLimit = RateLimit {
    per_second: 1.0,
    burst_count: 5,
};
const OFF: RateLimit = RateLimit {
    per_second: 0.0,
    burst_count: 1,
};

fn seconds(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

/// A bucket whose burst is used up at `now`.
fn used_up(limit: RateLimit, now: Instant) -> Bucket {
    let mut bucket = Bucket::default();
    for _ in 0..limit.burst_count {
        assert!(bucket.take(limit, now));
    }
    assert!(!bucket.take(limit, now));
    bucket
}

/// Pushes the notification `body` and tries to send it at once: the body sent.
fn notify(outbox: &mut Outbox, body: usize, now: Instant) -> Option<String> {
    outbox.push("title".to_owned(), body.to_string());
    outbox.poll(LIMIT, now).map(|(_, body)| body)
}

#[test]
fn two_close_notifications_are_both_sent() {
    let now = Instant::now();
    let mut outbox = Outbox::default();
    assert_eq!(notify(&mut outbox, 1, now).as_deref(), Some("1"));
    let later = now + seconds(0.2);
    assert_eq!(notify(&mut outbox, 2, later).as_deref(), Some("2"));
    assert_eq!(outbox.deadline(LIMIT, later), None);
}

#[test]
fn a_flood_sends_the_burst_then_its_last_notification_once() {
    let now = Instant::now();
    let mut outbox = Outbox::default();
    let sent: Vec<_> = (1..=10)
        .filter_map(|body| notify(&mut outbox, body, now))
        .collect();
    assert_eq!(sent, ["1", "2", "3", "4", "5"]);

    let due = outbox.deadline(LIMIT, now).unwrap();
    assert_eq!(due, now + seconds(1.0));
    assert_eq!(outbox.poll(LIMIT, due - seconds(0.01)), None);
    assert_eq!(
        outbox.poll(LIMIT, due),
        Some(("title".to_owned(), "10".to_owned()))
    );
    assert_eq!(outbox.poll(LIMIT, due + seconds(60.0)), None);
    assert_eq!(outbox.deadline(LIMIT, due), None);
}

#[test]
fn a_send_is_accepted_exactly_when_ready() {
    for per_second in [0.2, 0.3, 1.0, 3.0, 7.7, 1000.0] {
        let limit = RateLimit {
            per_second,
            ..LIMIT
        };
        let mut now = Instant::now();
        let mut bucket = used_up(limit, now);
        for _ in 0..50 {
            now = bucket.ready_at(limit, now).unwrap();
            assert!(bucket.take(limit, now), "{per_second}");
            assert!(!bucket.take(limit, now), "{per_second}");
        }
    }
}

#[test]
fn a_rate_below_one_waits_several_seconds() {
    let limit = RateLimit {
        per_second: 0.2,
        ..LIMIT
    };
    let now = Instant::now();
    let mut bucket = used_up(limit, now);
    assert!(!bucket.take(limit, now + seconds(4.9)));
    assert!(bucket.take(limit, now + seconds(5.0)));
}

#[test]
fn a_quiet_time_gives_the_whole_burst_back_and_no_more() {
    let now = Instant::now();
    let mut bucket = used_up(LIMIT, now);
    let later = now + seconds(3600.0);
    for _ in 0..LIMIT.burst_count {
        assert!(bucket.take(LIMIT, later));
    }
    assert!(!bucket.take(LIMIT, later));
}

#[test]
fn a_rate_of_zero_turns_the_limit_off() {
    let now = Instant::now();
    let mut bucket = Bucket::default();
    for _ in 0..100 {
        assert!(bucket.take(OFF, now));
    }
    assert_eq!(bucket.ready_at(OFF, now), Some(now));
    // Nothing was counted: the burst is whole once the limit is back.
    assert!(bucket.take(LIMIT, now));
}

#[test]
fn an_extreme_rate_does_not_panic() {
    let now = Instant::now();
    for per_second in [f32::MIN_POSITIVE, f32::from_bits(1)] {
        let limit = RateLimit {
            per_second,
            burst_count: 1,
        };
        let bucket = used_up(limit, now);
        assert_eq!(bucket.ready_at(limit, now), None);
    }
    let huge = RateLimit {
        per_second: f32::MAX,
        burst_count: 1,
    };
    assert!(used_up(huge, now).ready_at(huge, now).unwrap() > now);
}

#[test]
fn a_changed_limit_applies_to_the_waiting_notification() {
    let now = Instant::now();
    let mut outbox = Outbox::default();
    for body in 1..=6 {
        notify(&mut outbox, body, now);
    }
    let slower = RateLimit {
        per_second: 0.5,
        ..LIMIT
    };
    assert_eq!(outbox.deadline(slower, now), Some(now + seconds(2.0)));
    let larger = RateLimit {
        burst_count: 6,
        ..LIMIT
    };
    assert_eq!(outbox.deadline(larger, now), Some(now));
    assert_eq!(outbox.deadline(OFF, now), Some(now));
    assert!(outbox.poll(OFF, now).is_some());
}

#[test]
fn clearing_drops_the_waiting_notification_but_not_the_count() {
    let now = Instant::now();
    let mut outbox = Outbox::default();
    for body in 1..=6 {
        notify(&mut outbox, body, now);
    }
    outbox.clear();
    assert_eq!(outbox.deadline(LIMIT, now), None);
    assert_eq!(outbox.poll(LIMIT, now + seconds(0.5)), None);
    // The burst is still used up.
    assert_eq!(notify(&mut outbox, 7, now + seconds(0.5)), None);
    let due = now + seconds(1.0);
    assert_eq!(outbox.poll(LIMIT, due).unwrap().1, "7");
}

#[test]
fn a_notification_waits_until_taken_or_dropped() {
    let mut outbox = Outbox::default();
    assert!(!outbox.is_waiting());
    outbox.push("title".to_owned(), "body".to_owned());
    assert!(outbox.is_waiting());
    outbox.clear();
    assert!(!outbox.is_waiting());
}
