use super::*;

#[test]
fn the_date_is_written_as_a_toml_local_date() {
    let date = LocalDate {
        year: 2026,
        month: 3,
        day: 7,
    };
    assert_eq!(date.iso(), "2026-03-07");
}

#[test]
fn today_is_a_plausible_date() {
    let date = local_date().expect("the local date is known");
    assert!(date.year >= 2024);
    assert!((1..=12).contains(&date.month));
    assert!((1..=31).contains(&date.day));
}

#[test]
fn midnight_is_less_than_a_day_and_a_bit_away() {
    let left = until_midnight().expect("the local time is known");
    assert!(left <= Duration::from_secs(25 * 3600));
}

#[test]
fn the_local_date_and_time_of_a_moment_are_known() {
    let at = local_datetime(SystemTime::now()).expect("the local time is known");
    assert!(at.hour < 24 && at.minute < 60);
    // Two days apart are two dates, whatever the time zone.
    let earlier = local_datetime(SystemTime::now() - Duration::from_secs(48 * 3600)).unwrap();
    assert_ne!(at.date, earlier.date);
    assert_eq!(local_datetime(UNIX_EPOCH - Duration::from_secs(1)), None);
}
