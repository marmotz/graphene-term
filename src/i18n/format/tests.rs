use icu_datetime::input::{Date, DateTime, Time};

use super::*;
use crate::i18n::{Msg, SettingsMsg, text};
use crate::platform::clock::LocalDate;

/// One sample of every message of the durations.
pub(in crate::i18n) fn all_messages() -> Vec<DurationMsg> {
    vec![
        DurationMsg::Seconds { s: 42 },
        DurationMsg::Minutes { min: 2, s: 13 },
        DurationMsg::Hours { h: 1, min: 5 },
    ]
}

#[test]
fn all_messages_covers_every_variant() {
    let covered: std::collections::BTreeSet<usize> = all_messages()
        .iter()
        .map(DurationMsg::variant_index)
        .collect();
    assert_eq!(covered.len(), DurationMsg::VARIANT_COUNT);
}

#[test]
fn numbers_are_written_in_the_format_of_the_language() {
    assert_eq!(format_number(Lang::EnUs, 1234.5), "1,234.5");
    assert_eq!(format_number(Lang::EnGb, 1234.5), "1,234.5");
    assert_eq!(format_number(Lang::Fr, 1234.5), "1\u{202f}234,5");
    assert_eq!(format_number(Lang::FrCa, 1234.5), "1\u{a0}234,5");
    // Spanish and Italian only group from five digits.
    assert_eq!(format_number(Lang::Es, 1234.5), "1234,5");
    assert_eq!(format_number(Lang::Es, 12345.5), "12.345,5");
    assert_eq!(format_number(Lang::De, 1234.5), "1.234,5");
    assert_eq!(format_number(Lang::It, 1234.5), "1234,5");
    assert_eq!(format_number(Lang::It, 12345.5), "12.345,5");
    // The shortest digits, without trailing zeros.
    assert_eq!(format_number(Lang::Fr, 0.9), "0,9");
    assert_eq!(format_number(Lang::EnUs, 72.0), "72");
    assert_eq!(format_number(Lang::EnUs, -3.0), "-3");
}

#[test]
fn numbers_of_the_messages_are_written_in_the_format_of_the_language() {
    assert_eq!(
        text(
            Lang::EnUs,
            &Msg::Settings(SettingsMsg::AtLeast { min: 1234.5 })
        ),
        "Must be at least 1,234.5"
    );
    assert_eq!(
        text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::AtMost { max: 1234.5 })
        ),
        "Doit valoir au plus 1\u{202f}234,5"
    );
    assert_eq!(
        text(Lang::Fr, &Msg::Settings(SettingsMsg::AtLeast { min: 0.5 })),
        "Doit valoir au moins 0,5"
    );
}

#[test]
fn typed_numbers_take_the_decimal_separator_of_the_language_or_a_point() {
    assert_eq!(parse_number(Lang::Fr, "0,9"), Some(0.9));
    assert_eq!(parse_number(Lang::Fr, "0.9"), Some(0.9));
    assert_eq!(parse_number(Lang::EnUs, "0.9"), Some(0.9));
    assert_eq!(parse_number(Lang::Fr, " -12 "), Some(-12.0));
    assert_eq!(parse_number(Lang::Fr, "abc"), None);
    assert_eq!(parse_number(Lang::Fr, ""), None);
}

#[test]
fn typed_numbers_ignore_the_group_separator_of_the_language() {
    assert_eq!(parse_number(Lang::EnUs, "1,234.5"), Some(1234.5));
    // A comma groups the digits in English.
    assert_eq!(parse_number(Lang::EnUs, "1,5"), Some(15.0));
    // Any space groups the digits in French, the one typed or the one shown.
    for space in [" ", "\u{a0}", "\u{202f}"] {
        assert_eq!(
            parse_number(Lang::Fr, &format!("1{space}234,5")),
            Some(1234.5)
        );
    }
}

#[test]
fn a_written_number_reads_back_in_every_language() {
    for lang in LANGS {
        for number in [0.0, 0.9, 6.5, 72.0, 1280.0, 100_000.0, 1234.5, -3.25] {
            let written = format_number(lang, number);
            assert_eq!(
                parse_number(lang, &written),
                Some(number),
                "{lang:?} {written}"
            );
        }
    }
}

#[test]
fn dates_are_written_in_the_format_of_the_language() {
    let datetime = DateTime {
        date: Date::try_new_gregorian(2025, 1, 15).unwrap(),
        time: Time::try_new(16, 9, 35, 0).unwrap(),
    };
    assert_eq!(
        format_datetime(Lang::EnUs, &datetime),
        "Jan 15, 2025, 4:09\u{202f}PM"
    );
    assert_eq!(format_datetime(Lang::Fr, &datetime), "15 janv. 2025, 16:09");
    for lang in LANGS {
        assert!(
            format_datetime(lang, &datetime).contains("2025"),
            "{lang:?}"
        );
    }
}

#[test]
fn a_date_is_written_in_the_format_of_the_language_without_a_time() {
    assert_eq!(format_date(Lang::EnUs, "2025-01-15"), "Jan 15, 2025");
    assert_eq!(format_date(Lang::Fr, "2025-01-15"), "15 janv. 2025");
    for lang in LANGS {
        assert!(format_date(lang, "2025-01-15").contains("2025"), "{lang:?}");
    }
    for not_a_date in ["", "soon", "2025-13-01", "2025-01-15-3", "2025-01"] {
        assert_eq!(format_date(Lang::EnUs, not_a_date), not_a_date);
    }
}

#[test]
fn a_start_time_of_today_is_written_without_its_date() {
    let at = LocalDateTime {
        date: LocalDate {
            year: 2025,
            month: 1,
            day: 15,
        },
        hour: 16,
        minute: 9,
    };
    let written = |lang, today| format_start_time(lang, at, today).unwrap();
    assert_eq!(written(Lang::EnUs, true), "4:09\u{202f}PM");
    assert_eq!(written(Lang::Fr, true), "16:09");
    assert_eq!(written(Lang::Fr, false), "15 janv. 2025, 16:09");
    for lang in LANGS {
        assert!(!written(lang, true).contains("2025"), "{lang:?}");
        assert!(written(lang, false).contains("2025"), "{lang:?}");
    }
    let nowhere = LocalDateTime {
        date: LocalDate {
            month: 13,
            ..at.date
        },
        ..at
    };
    assert_eq!(format_start_time(Lang::EnUs, nowhere, false), None);
}
