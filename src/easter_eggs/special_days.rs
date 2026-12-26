//! Special days that decorate the window title, from the local date.

use std::time::Duration;

use crate::platform::clock;

/// Local (month, day) now; `None` if the system cannot tell.
pub fn local_today() -> Option<(u32, u32)> {
    let date = clock::local_date()?;
    Some((date.month, date.day))
}

/// Time left until the next local midnight, daylight saving changes included.
pub fn until_midnight() -> Option<Duration> {
    clock::until_midnight()
}

/// The decoration of the special day today, `None` on an ordinary day or when the local
/// date is unknown.
pub fn today() -> Option<Decoration> {
    let (month, day) = local_today()?;
    decoration(month, day)
}

/// How a special day decorates the window title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decoration {
    /// A symbol before the title: `"🎄 <title>"`.
    Prefix(&'static str),
    /// A text after the title: `"<title> - May the fourth..."`.
    Suffix(&'static str),
}

/// Decoration of a special day, `None` on an ordinary day.
pub fn decoration(month: u32, day: u32) -> Option<Decoration> {
    match (month, day) {
        (1, 1) => Some(Decoration::Prefix("🎉")),
        (2, 14) => Some(Decoration::Prefix("❤️")),
        (3, 14) => Some(Decoration::Prefix("π")),
        // English in every language: the pun does not translate.
        (5, 4) => Some(Decoration::Suffix("May the fourth...")),
        (10, 31) => Some(Decoration::Prefix("🎃")),
        // The whole month of December.
        (12, _) => Some(Decoration::Prefix("🎄")),
        _ => None,
    }
}

/// `title` with the `decoration` of the day, or as is without one.
pub fn titled(decoration: Option<&Decoration>, title: &str) -> String {
    match decoration {
        Some(Decoration::Prefix(symbol)) => format!("{symbol} {title}"),
        Some(Decoration::Suffix(text)) => format!("{title} - {text}"),
        None => title.to_owned(),
    }
}

#[cfg(test)]
mod tests;
