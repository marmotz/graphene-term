//! Numbers, dates and durations in the conventions of the language, through ICU4X: the
//! numbers of the Fluent messages, the number fields of the settings, the dates and
//! [`DurationMsg`].

use std::sync::LazyLock;

use fluent_bundle::FluentValue;
use fluent_bundle::memoizer::MemoizerKind;
use icu_calendar::Gregorian;
use icu_datetime::fieldsets::{T, YMD, YMDT};
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::{FixedCalendarDateTimeFormatter, NoCalendarFormatter};
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_locale::Locale;
use intl_memoizer::Memoizable;
use intl_memoizer::concurrent::IntlLangMemoizer;
use unic_langid::LanguageIdentifier;

use super::{LANGS, Lang};
use crate::platform::clock::LocalDateTime;

messages! {
    /// A duration, in its whole units.
    pub enum DurationMsg {
        /// Below a minute (`42 s`).
        Seconds { s: u64 } => "duration-seconds",
        /// Below an hour, in minutes and seconds (`2 min 13 s`).
        Minutes { min: u64, s: u64 } => "duration-minutes",
        /// A longer duration, in hours and minutes (`1 h 5 min`).
        Hours { h: u64, min: u64 } => "duration-hours",
    }
}

/// Formatter of the Fluent numbers: each [`FluentValue::Number`] is written in the
/// locale of its bundle, with the formatter kept by the bundle's memoizer. The
/// selection of a plural still reads the raw number; other values keep Fluent's text.
pub(super) fn format_fluent_number(
    value: &FluentValue,
    intls: &IntlLangMemoizer,
) -> Option<String> {
    let FluentValue::Number(number) = value else {
        return None;
    };
    // Fluent's text keeps the minimum fraction digits of the number.
    let decimal: Decimal = number.as_string().parse().ok()?;
    intls
        .with_try_get_threadsafe::<NumberFormatter, _, _>((), |formatter| {
            formatter.0.format_to_string(&decimal)
        })
        .ok()
}

/// Decimal formatter of a bundle's locale, built once by its memoizer.
struct NumberFormatter(DecimalFormatter);

impl Memoizable for NumberFormatter {
    type Args = ();
    type Error = ();

    fn construct(lang: LanguageIdentifier, (): ()) -> Result<Self, ()> {
        let locale: Locale = lang.to_string().parse().map_err(|_| ())?;
        DecimalFormatter::try_new(locale.into(), Default::default())
            .map(NumberFormatter)
            .map_err(|_| ())
    }
}

impl Lang {
    /// ICU locale of the language, from its [tag](Lang::tag).
    #[expect(
        clippy::expect_used,
        reason = "the tags are constants, all parsed by the tests"
    )]
    fn locale(self) -> Locale {
        self.tag().parse().expect("valid language tag")
    }
}

/// How a language writes numbers, from the formatting of a known number.
struct NumberSymbols {
    formatter: DecimalFormatter,
    /// Between the integer part and the fraction (`.` in English, `,` in French).
    decimal: String,
    /// Between the groups of three digits (`,` in English, a narrow space in French).
    group: String,
}

impl NumberSymbols {
    #[expect(
        clippy::expect_used,
        reason = "the ICU data is embedded, and the tests format numbers in every language"
    )]
    fn new(lang: Lang) -> Self {
        let formatter = DecimalFormatter::try_new(lang.locale().into(), Default::default())
            .expect("decimal data of every language");
        // Seven digits: some languages only group numbers of five digits or more.
        let sample = formatter.format_to_string(&"1234567.8".parse().expect("valid decimal"));
        let between = |before: char, after: char| -> String {
            let start = sample.find(before).expect("digit in the sample") + before.len_utf8();
            let end = sample[start..].find(after).expect("digit in the sample") + start;
            sample[start..end].to_owned()
        };
        Self {
            decimal: between('7', '8'),
            group: between('1', '2'),
            formatter,
        }
    }
}

/// The number symbols of every language, in [`Lang`] order, built on first use.
static NUMBER_SYMBOLS: LazyLock<[NumberSymbols; LANGS.len()]> =
    LazyLock::new(|| LANGS.map(NumberSymbols::new));

/// `number` as `lang` writes it: `1,234.5` in English, `1 234,5` in French. It keeps
/// the shortest digits that read back as `number`.
pub fn format_number(lang: Lang, number: f64) -> String {
    let symbols = &NUMBER_SYMBOLS[lang as usize];
    match number.to_string().parse::<Decimal>() {
        Ok(decimal) => symbols.formatter.format_to_string(&decimal),
        // Infinite or NaN: no localized form.
        Err(_) => number.to_string(),
    }
}

/// A number typed in `lang`: the decimal separator of the language or a point, and
/// the group separator of the language ignored (any space when it is a space). A
/// point that groups the digits in the language is a group separator, not a decimal
/// one. `None` when the text is not a number.
pub fn parse_number(lang: Lang, text: &str) -> Option<f64> {
    let symbols = &NUMBER_SYMBOLS[lang as usize];
    let group_is_space = symbols.group.chars().all(char::is_whitespace);
    let mut digits = text.trim().to_owned();
    if group_is_space {
        digits.retain(|c| !c.is_whitespace());
    } else {
        digits = digits.replace(&symbols.group, "");
    }
    let digits = digits
        .replace(&symbols.decimal, ".")
        .replace('\u{2212}', "-");
    digits.parse().ok()
}

/// Date and time formatter of each language, in [`Lang`] order, built on first use.
/// The Gregorian calendar is the one of every language of the interface, and fixing
/// it leaves out the data of the others.
#[expect(
    clippy::expect_used,
    reason = "the ICU data is embedded, and the tests format dates in every language"
)]
static DATETIME_FORMATTERS: LazyLock<
    [FixedCalendarDateTimeFormatter<Gregorian, YMDT>; LANGS.len()],
> = LazyLock::new(|| {
    LANGS.map(|lang| {
        FixedCalendarDateTimeFormatter::try_new(lang.locale().into(), YMD::medium().with_time_hm())
            .expect("date data of every language")
    })
});

/// `datetime` as `lang` writes it, with the date in medium length and the time in
/// hours and minutes: `Jan 15, 2025, 4:09 PM` in English, `15 janv. 2025, 16:09` in
/// French.
pub fn format_datetime(lang: Lang, datetime: &DateTime<Gregorian>) -> String {
    DATETIME_FORMATTERS[lang as usize]
        .format(datetime)
        .to_string()
}

/// Time formatter of each language, in [`Lang`] order, built on first use.
#[expect(
    clippy::expect_used,
    reason = "the ICU data is embedded, and the tests format times in every language"
)]
static TIME_FORMATTERS: LazyLock<[NoCalendarFormatter<T>; LANGS.len()]> = LazyLock::new(|| {
    LANGS.map(|lang| {
        NoCalendarFormatter::try_new(lang.locale().into(), T::hm())
            .expect("time data of every language")
    })
});

/// `at`, a local date and time, as `lang` writes it: the time alone when `today`
/// (`4:09 PM` in English, `16:09` in French), else with the date
/// (see [`format_datetime`]). `None` for a date out of the calendar.
pub fn format_start_time(lang: Lang, at: LocalDateTime, today: bool) -> Option<String> {
    let time = Time::try_new(at.hour, at.minute, 0, 0).ok()?;
    if today {
        return Some(TIME_FORMATTERS[lang as usize].format(&time).to_string());
    }
    let month = u8::try_from(at.date.month).ok()?;
    let day = u8::try_from(at.date.day).ok()?;
    let date = Date::try_new_gregorian(at.date.year, month, day).ok()?;
    Some(format_datetime(lang, &DateTime { date, time }))
}

/// Date formatter of each language, in [`Lang`] order, built on first use.
#[expect(
    clippy::expect_used,
    reason = "the ICU data is embedded, and the tests format dates in every language"
)]
static DATE_FORMATTERS: LazyLock<[FixedCalendarDateTimeFormatter<Gregorian, YMD>; LANGS.len()]> =
    LazyLock::new(|| {
        LANGS.map(|lang| {
            FixedCalendarDateTimeFormatter::try_new(lang.locale().into(), YMD::medium())
                .expect("date data of every language")
        })
    });

/// `date`, written `YYYY-MM-DD`, as `lang` writes it, in medium length: `Jan 15, 2025`
/// in English, `15 janv. 2025` in French. A text that is not a date is given back as
/// it is.
pub fn format_date(lang: Lang, date: &str) -> String {
    let mut parts = date.split('-');
    let parsed = (|| {
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Date::try_new_gregorian(year, month, day).ok()
    })();
    match parsed {
        Some(date) => DATE_FORMATTERS[lang as usize].format(&date).to_string(),
        None => date.to_owned(),
    }
}

#[cfg(test)]
pub(super) mod tests;
