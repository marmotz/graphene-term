//! UI translations: the language of the user interface and the text of every label.
//!
//! The texts live in one Fluent file per language under `i18n/`, embedded in the
//! binary: `en-US.ftl` is the reference, `fr.ftl` the French translation. [`Msg`] is
//! the API of the code: [`fluent`] maps each variant to its Fluent identifier and
//! arguments through an exhaustive `match`, and the tests check that every identifier
//! exists in every file. A domain has its own enum in a module of `i18n`, declared
//! with `messages!` and held by a variant of [`Msg`] ([`ActionMsg`], [`AssistantMsg`],
//! [`ErrorMsg`], [`SettingsMsg`], [`TerminalMsg`]).
//!
//! Numbers and dates follow the conventions of the language through ICU4X: the
//! numbers of the Fluent messages ([`text`]), the number fields of the settings
//! ([`format_number`], [`parse_number`]) and the dates ([`format_datetime`]).

use std::sync::LazyLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::memoizer::MemoizerKind;
use fluent_bundle::{FluentArgs, FluentError, FluentResource, FluentValue};
use icu_calendar::Gregorian;
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::{YMD, YMDT};
use icu_datetime::input::{Date, DateTime};
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_locale::Locale;
use intl_memoizer::Memoizable;
use intl_memoizer::concurrent::IntlLangMemoizer;
use unic_langid::LanguageIdentifier;

#[macro_use]
mod macros;
mod actions;
mod assistant;
mod errors;
mod settings;
mod terminal;

pub use actions::ActionMsg;
pub use assistant::AssistantMsg;
pub use errors::{
    ConfigMsg, ErrorMsg, HintPatternError, OpenRuleError, RuleError, TriggerError, ValueError,
};
pub use settings::{
    AiText, ChoiceMsg, LayoutMsg, ProfileMsg, SettingsField, SettingsGroup, SettingsMsg,
    SettingsSection, SidebarGroup, SnippetHint, SnippetLabel,
};
pub use terminal::{CloseTarget, Exit, TerminalMsg};

use crate::input::ActionGroup;
use crate::theme::NameError;

/// Language of the user interface. A regional variant only defines the texts that
/// differ from its [`Lang::parent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// English (United States), the reference every other language falls back to.
    #[default]
    EnUs,
    /// English (United Kingdom).
    EnGb,
    /// French.
    Fr,
    /// French (Canada).
    FrCa,
    /// Spanish.
    Es,
    /// German.
    De,
    /// Italian.
    It,
}

impl Lang {
    /// Language of the system locale, read from `LC_ALL`, then `LC_MESSAGES`, then
    /// `LANG`. On macOS, an app launched from Finder gets none of them: the first
    /// language preferred in the system settings comes next.
    pub fn detect() -> Self {
        let var = |name| std::env::var(name).ok();
        #[cfg(target_os = "macos")]
        let system = sys_locale::get_locale();
        #[cfg(not(target_os = "macos"))]
        let system: Option<String> = None;
        Self::from_locale_or_system(
            var("LC_ALL").as_deref(),
            var("LC_MESSAGES").as_deref(),
            var("LANG").as_deref(),
            system.as_deref(),
        )
    }

    /// Language of the first non-empty locale value, in POSIX precedence order. The
    /// language is the part before `_` or `-`, the region the part after it, without
    /// the encoding and modifier (`fr_CA.UTF-8` gives `fr` and `CA`). A region without
    /// a variant gives the base language (`fr_BE` gives French), and an unknown
    /// language, or no value at all, English (United States).
    pub fn from_locale(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        Self::from_locale_or_system(lc_all, lc_messages, lang, None)
    }

    /// [`Lang::from_locale`], then the `system` language, a BCP 47 tag such as
    /// `fr-FR`, when no variable has a value.
    pub fn from_locale_or_system(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
        system: Option<&str>,
    ) -> Self {
        let locale = [lc_all, lc_messages, lang, system]
            .into_iter()
            .flatten()
            .find(|value| !value.is_empty());
        let Some(locale) = locale else {
            return Lang::EnUs;
        };
        let name = locale.split(['.', '@']).next().unwrap_or_default();
        let mut subtags = name.split(['_', '-']);
        let language = subtags.next().unwrap_or_default();
        // The region follows the language, after an optional script (`zh-Hant-TW`).
        let has_region = |region: &str| {
            subtags
                .clone()
                .any(|subtag| subtag.eq_ignore_ascii_case(region))
        };
        if language.eq_ignore_ascii_case("fr") {
            if has_region("CA") {
                Lang::FrCa
            } else {
                Lang::Fr
            }
        } else if language.eq_ignore_ascii_case("en") && has_region("GB") {
            Lang::EnGb
        } else if language.eq_ignore_ascii_case("es") {
            Lang::Es
        } else if language.eq_ignore_ascii_case("de") {
            Lang::De
        } else if language.eq_ignore_ascii_case("it") {
            Lang::It
        } else {
            Lang::EnUs
        }
    }

    /// Language a missing text falls back to before English (United States): the base
    /// language of a regional variant, `None` for a base language.
    pub fn parent(self) -> Option<Lang> {
        match self {
            Lang::EnGb => Some(Lang::EnUs),
            Lang::FrCa => Some(Lang::Fr),
            Lang::EnUs | Lang::Fr | Lang::Es | Lang::De | Lang::It => None,
        }
    }

    /// BCP 47 tag of the language (`fr-CA`), also the name of its file in `i18n/`.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::EnUs => "en-US",
            Lang::EnGb => "en-GB",
            Lang::Fr => "fr",
            Lang::FrCa => "fr-CA",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::It => "it",
        }
    }
}

/// Direction of a pane focus or resize action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// A translatable label. Messages carrying a value have fields.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// The names of the actions, and the entries of the menus and of the command palette.
    Action(ActionMsg),
    /// The texts of the assistant panel.
    Assistant(AssistantMsg),
    /// A duration below a minute, in seconds (`42 s`).
    DurationSeconds(u64),
    /// A duration below an hour, in minutes and seconds (`2 min 13 s`).
    DurationMinutes { minutes: u64, seconds: u64 },
    /// A longer duration, in hours and minutes (`1 h 5 min`).
    DurationHours { hours: u64, minutes: u64 },
    /// The texts of the configuration errors.
    Error(ErrorMsg),
    /// The texts of the settings tab.
    Settings(SettingsMsg),
    /// The texts of the terminal: its banners, panels, dialogs, blocks and tmux.
    Terminal(TerminalMsg),
}

/// Every language, in [`Lang`] order.
pub const LANGS: [Lang; 7] = [
    Lang::EnUs,
    Lang::EnGb,
    Lang::Fr,
    Lang::FrCa,
    Lang::Es,
    Lang::De,
    Lang::It,
];

impl Lang {
    /// Fluent source of the language, embedded in the binary.
    fn source(self) -> &'static str {
        match self {
            Lang::EnUs => include_str!("../i18n/en-US.ftl"),
            Lang::EnGb => include_str!("../i18n/en-GB.ftl"),
            Lang::Fr => include_str!("../i18n/fr.ftl"),
            Lang::FrCa => include_str!("../i18n/fr-CA.ftl"),
            Lang::Es => include_str!("../i18n/es.ftl"),
            Lang::De => include_str!("../i18n/de.ftl"),
            Lang::It => include_str!("../i18n/it.ftl"),
        }
    }

    /// Languages searched for a text, in order: this one, its parent, then English
    /// (United States).
    fn fallbacks(self) -> impl Iterator<Item = Lang> {
        let parent = self.parent();
        let reference = (self != Lang::EnUs && parent != Some(Lang::EnUs)).then_some(Lang::EnUs);
        [Some(self), parent, reference].into_iter().flatten()
    }
}

type Bundle = FluentBundle<FluentResource>;

/// The bundle of every language, in [`Lang`] order, parsed on first use. The
/// concurrent bundle is `Sync`: notifications are formatted on another thread.
static BUNDLES: LazyLock<[Bundle; LANGS.len()]> = LazyLock::new(|| LANGS.map(bundle));

/// Bundle of `lang`, from its embedded file. A file that does not parse panics: the
/// tests parse every file, so it cannot ship.
fn bundle(lang: Lang) -> Bundle {
    let tag = lang.tag();
    #[expect(
        clippy::expect_used,
        reason = "the tags are constants, all parsed by the tests"
    )]
    let id: LanguageIdentifier = tag.parse().expect("valid language tag");
    let resource = FluentResource::try_new(lang.source().to_owned())
        .unwrap_or_else(|(_, errors)| panic!("i18n/{tag}.ftl: {errors:?}"));
    let names = FluentResource::try_new(LANGUAGE_NAMES.to_owned())
        .unwrap_or_else(|(_, errors)| panic!("i18n/languages.ftl: {errors:?}"));
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // No RTL in the interface, and the isolation marks would show in the grid font.
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(format_fluent_number));
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("i18n/{tag}.ftl: {errors:?}"));
    // An identifier of the file that is also a language name fails here.
    bundle
        .add_resource(names)
        .unwrap_or_else(|errors| panic!("i18n/languages.ftl in {tag}: {errors:?}"));
    bundle
}

/// The name of every language in itself, shared by every bundle: a language reads the
/// same whatever the language of the interface.
const LANGUAGE_NAMES: &str = include_str!("../i18n/languages.ftl");

/// Formatter of the Fluent numbers: each [`FluentValue::Number`] is written in the
/// locale of its bundle, with the formatter kept by the bundle's memoizer. The
/// selection of a plural still reads the raw number; other values keep Fluent's text.
fn format_fluent_number(value: &FluentValue, intls: &IntlLangMemoizer) -> Option<String> {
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
#[cfg_attr(not(test), expect(dead_code, reason = "no date is shown yet"))]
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
#[cfg_attr(not(test), expect(dead_code, reason = "no date is shown yet"))]
pub fn format_datetime(lang: Lang, datetime: &DateTime<Gregorian>) -> String {
    DATETIME_FORMATTERS[lang as usize]
        .format(datetime)
        .to_string()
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

/// Text of the message `id` with `args` in `bundle`, and the formatting errors.
/// `None` when the bundle has no such message.
fn format(bundle: &Bundle, id: &str, args: &FluentArgs) -> Option<(String, Vec<FluentError>)> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle
        .format_pattern(pattern, Some(args), &mut errors)
        .into_owned();
    Some((text, errors))
}

/// A text shown in the interface. It is built only by [`text`], from a translated
/// message, by [`UiText::user`], for content that is not a text of the application,
/// or by [`UiText::symbol`]: a string literal does not become a label by mistake.
///
/// It reads as a `str` ([`Deref`](std::ops::Deref), [`Display`](std::fmt::Display))
/// and turns back into a `String`, but no `String` turns into it.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UiText(String);

impl UiText {
    /// Content that is not a text of the application, shown as is: a tab title, a
    /// program, theme or font name, a command, a path, an error from the system.
    pub fn user(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// A symbol written the same in every language, such as `×`.
    pub fn symbol(symbol: &'static str) -> Self {
        Self(symbol.to_owned())
    }

    /// This text after `prefix`, content that is not a text of the application either,
    /// such as a file name and a line number.
    pub fn after(self, prefix: impl Into<String>) -> Self {
        let mut text = prefix.into();
        text.push_str(&self.0);
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::ops::Deref for UiText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for UiText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for UiText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<UiText> for String {
    fn from(text: UiText) -> Self {
        text.0
    }
}

impl PartialEq<str> for UiText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for UiText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for UiText {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

/// Text of `msg` in `lang`, or in the first of its [fallbacks](Lang::fallbacks) that
/// defines it.
pub fn text(lang: Lang, msg: &Msg) -> UiText {
    let (id, args) = fluent(msg);
    let found = lang.fallbacks().find_map(|lang| {
        format(&BUNDLES[lang as usize], id, &args).map(|formatted| (lang, formatted))
    });
    match found {
        Some((lang, (text, errors))) => {
            if !errors.is_empty() {
                log::warn!("i18n: {id} in {}: {errors:?}", lang.tag());
            }
            UiText(text)
        }
        // The tests check that every message exists in every base language.
        None => UiText(id.to_owned()),
    }
}

/// Fluent identifier of `msg` and its arguments. Exhaustive: a new [`Msg`] variant
/// fails to compile here until it gets an identifier, and the tests then require it
/// in the file of every language.
fn fluent(msg: &Msg) -> (&'static str, FluentArgs<'_>) {
    let mut args = FluentArgs::new();
    let id = match msg {
        Msg::Action(msg) => msg.fluent(&mut args),
        Msg::Assistant(msg) => msg.fluent(&mut args),
        Msg::Settings(msg) => msg.fluent(&mut args),
        Msg::DurationSeconds(seconds) => {
            args.set("s", *seconds);
            "duration-seconds"
        }
        Msg::DurationMinutes { minutes, seconds } => {
            args.set("min", *minutes);
            args.set("s", *seconds);
            "duration-minutes"
        }
        Msg::DurationHours { hours, minutes } => {
            args.set("h", *hours);
            args.set("min", *minutes);
            "duration-hours"
        }
        Msg::Error(msg) => msg.fluent(&mut args),
        Msg::Terminal(msg) => msg.fluent(&mut args),
    };
    (id, args)
}

/// Identifier of the name of `lang` in `languages.ftl`.
fn language_id(lang: Lang) -> &'static str {
    match lang {
        Lang::EnUs => "language-en-US",
        Lang::EnGb => "language-en-GB",
        Lang::Fr => "language-fr",
        Lang::FrCa => "language-fr-CA",
        Lang::Es => "language-es",
        Lang::De => "language-de",
        Lang::It => "language-it",
    }
}

/// Selector key of a group of actions in the Fluent files.
fn action_group_key(group: ActionGroup) -> &'static str {
    match group {
        ActionGroup::Tabs => "tabs",
        ActionGroup::Panes => "panes",
        ActionGroup::Clipboard => "clipboard",
        ActionGroup::Blocks => "blocks",
        ActionGroup::Scroll => "scroll",
        ActionGroup::Font => "font",
        ActionGroup::Application => "application",
    }
}

/// Selector key of a theme name error in the Fluent files.
fn name_error_key(error: NameError) -> &'static str {
    match error {
        NameError::Empty => "empty",
        NameError::Invalid => "invalid",
        NameError::Taken => "taken",
    }
}

#[cfg(test)]
mod tests;
