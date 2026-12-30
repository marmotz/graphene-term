use super::*;

#[test]
fn days_to_civil_gives_the_date_of_a_day_since_the_epoch() {
    for (days, date) in [
        (0, (1970, 1, 1)),
        (-1, (1969, 12, 31)),
        // Leap days, 2000 being divisible by 400.
        (19_782, (2024, 2, 29)),
        (19_783, (2024, 3, 1)),
        (11_016, (2000, 2, 29)),
        // End of a year.
        (20_088, (2024, 12, 31)),
        (20_089, (2025, 1, 1)),
    ] {
        assert_eq!(days_to_civil(days), date, "{days}");
    }
}

#[test]
fn utc_timestamp_formats_date_and_time() {
    assert_eq!(utc_timestamp(0), "19700101000000");
    // 2026-11-12T16:32:49Z
    assert_eq!(utc_timestamp(1_794_501_169), "20261112163249");
    // Last second of 2024.
    assert_eq!(utc_timestamp(1_735_689_599), "20241231235959");
}

#[test]
fn only_a_dev_build_has_a_dated_version() {
    assert_eq!(
        build_version("0.1.0", BuildChannel::Dev, 1_794_501_169),
        "0.1.0-dev.20261112163249"
    );
    assert_eq!(
        build_version("0.1.0", BuildChannel::Stable, 1_794_501_169),
        "0.1.0"
    );
}

#[test]
fn channel_parse() {
    assert_eq!(BuildChannel::parse(None), Ok(BuildChannel::Dev));
    assert_eq!(BuildChannel::parse(Some("")), Ok(BuildChannel::Dev));
    assert_eq!(BuildChannel::parse(Some("dev")), Ok(BuildChannel::Dev));
    assert_eq!(
        BuildChannel::parse(Some("stable")),
        Ok(BuildChannel::Stable)
    );
    assert!(BuildChannel::parse(Some("beta")).is_err());
}

#[test]
fn package_version_is_the_one_being_released_or_that_of_the_manifest() {
    assert_eq!(package_version("0.5.0", None), Ok("0.5.0"));
    assert_eq!(package_version("0.5.0", Some("")), Ok("0.5.0"));
    assert_eq!(package_version("0.5.0", Some("0.6.0")), Ok("0.6.0"));
    assert_eq!(package_version("0.5.0", Some("10.0.12")), Ok("10.0.12"));
    for invalid in ["0.6", "0.6.0.1", "v0.6.0", "0.06.0", "0.+6.0", "0.6.0-rc1"] {
        assert!(
            package_version("0.5.0", Some(invalid)).is_err(),
            "{invalid}"
        );
    }
}
