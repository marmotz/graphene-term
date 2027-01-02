use super::{key, offsets, outside, ranges};

/// The parts of `line` which are noise.
fn noise(line: &str) -> Vec<&str> {
    ranges(line).into_iter().map(|range| &line[range]).collect()
}

#[test]
fn dates_and_times_are_noise() {
    for (line, expected) in [
        ("on 2027-01-31 at", "2027-01-31"),
        (
            "2027-01-31T08:09:10.123456Z ok",
            "2027-01-31T08:09:10.123456Z",
        ),
        (
            "2027-01-31 08:09:10,5 +0100 ok",
            "2027-01-31 08:09:10,5 +0100",
        ),
        ("2027/01/31 08:09:10 start", "2027/01/31 08:09:10"),
        ("built 31/01/2027.", "31/01/2027"),
        ("Jan  3 08:09:10 host", "Jan  3 08:09:10"),
        ("[08:09:10.004+01:00] ok", "08:09:10.004+01:00"),
        ("at 8:09:10 sharp", "8:09:10"),
    ] {
        assert_eq!(noise(line), [expected], "{line}");
    }
}

#[test]
fn durations_are_noise() {
    for (line, expected) in [
        ("done in 1.23s", "1.23s"),
        ("took 450ms.", "450ms"),
        ("(3 µs)", ""),
        ("(3µs)", "3µs"),
        ("ran 2m 3s", "2m 3s"),
        ("ran 1h2m3.5s", "1h2m3.5s"),
        ("finished in 4.5 seconds", "4.5 seconds"),
        ("1 hour, 5 mins ago", "1 hour, 5 mins"),
    ] {
        let expected: Vec<&str> = [expected].into_iter().filter(|e| !e.is_empty()).collect();
        assert_eq!(noise(line), expected, "{line}");
    }
}

#[test]
fn identifiers_are_noise() {
    for (line, expected) in [
        (
            "id 123e4567-e89b-12d3-a456-426614174000 saved",
            "123e4567-e89b-12d3-a456-426614174000",
        ),
        ("at 0x7ffd5e8c", "0x7ffd5e8c"),
        ("commit 9fceb02d5a", "9fceb02d5a"),
        ("sha256:4b825dc642cb6eb9a060", "4b825dc642cb6eb9a060"),
        ("pid=123 up", "123"),
        ("PID: 7 up", "7"),
        ("sshd[1234]: ok", "1234"),
    ] {
        assert_eq!(noise(line), [expected], "{line}");
    }
}

#[test]
fn words_counts_and_versions_are_not_noise() {
    for line in [
        "3 tests passed, 12 failed",
        "total 1234567",
        "defaced the facade",
        "abc123",
        "version 1.2.3",
        "step [1/5] [12]",
        "ratio 16:9",
        "12 files, 5 matches",
        "size 4096 bytes",
    ] {
        assert!(noise(line).is_empty(), "{line}: {:?}", noise(line));
    }
}

#[test]
fn the_key_replaces_each_noise_by_one_character() {
    let line = "é 12:00:00 in 3s!";
    let found = ranges(line);

    assert_eq!(key(line, &found), "é \u{1} in \u{1}!");
    let places = offsets(line, &found);
    assert_eq!(places.len(), key(line, &found).chars().count() + 1);
    assert_eq!(&line[places[2]..places[3]], "12:00:00");
    assert_eq!(places.last(), Some(&line.len()));
    assert_eq!(key("plain", &[]), "plain");
}

#[test]
fn ranges_outside_the_noise_are_cut_around_it() {
    let (whole, two, three) = (0..10, 2..4, 6..8);
    assert_eq!(
        outside(std::slice::from_ref(&whole), &[two.clone(), three]),
        [0..2, 4..6, 8..10]
    );
    let around = 0..5;
    assert!(outside(std::slice::from_ref(&two), std::slice::from_ref(&around)).is_empty());
    let across = 2..8;
    assert_eq!(
        outside(&[0..3, 7..9], std::slice::from_ref(&across)),
        [0..2, 8..9]
    );
}
