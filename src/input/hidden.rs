//! Characters which make a text read differently from what it holds: bidirectional
//! controls and invisible characters. Pure.
//!
//! Text the user did not type is refused when it holds one. Control characters are not
//! covered here: each insertion keeps its own rule for them.

use std::fmt::Write;
use std::ops::RangeInclusive;

/// Refused wherever they are; joiners and variation selectors depend on their neighbours.
const HIDDEN: [RangeInclusive<char>; 21] = [
    // Bidirectional controls.
    '\u{061C}'..='\u{061C}',
    '\u{200E}'..='\u{200F}',
    '\u{202A}'..='\u{202E}',
    '\u{2066}'..='\u{2069}',
    // Invisible characters.
    '\u{00AD}'..='\u{00AD}',
    '\u{034F}'..='\u{034F}',
    '\u{115F}'..='\u{1160}',
    '\u{17B4}'..='\u{17B5}',
    '\u{180B}'..='\u{180F}',
    '\u{200B}'..='\u{200B}',
    '\u{2028}'..='\u{2029}',
    '\u{2060}'..='\u{2065}',
    '\u{206A}'..='\u{206F}',
    '\u{3164}'..='\u{3164}',
    '\u{FEFF}'..='\u{FEFF}',
    '\u{FFA0}'..='\u{FFA0}',
    '\u{FFF0}'..='\u{FFFB}',
    '\u{1BCA0}'..='\u{1BCA3}',
    '\u{1D173}'..='\u{1D17A}',
    // Tags and the unassigned default ignorable code points around them.
    '\u{E0000}'..='\u{E00FF}',
    '\u{E01F0}'..='\u{E0FFF}',
];

/// What turns a base character into a keycap, as in `1️⃣`.
const KEYCAP: char = '\u{20E3}';

fn joiner(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}')
}

fn selector(c: char) -> bool {
    matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}')
}

/// Whether `c` is refused between `previous` and `next`. A joiner is part of a text only
/// between two characters beyond ASCII, as in emoji and several scripts; a variation
/// selector only after such a character, or before the keycap sign.
fn refused(previous: Option<char>, c: char, next: Option<char>) -> bool {
    if joiner(c) {
        let joined = |c: Option<char>| c.is_some_and(|c| !c.is_ascii() && !joiner(c));
        !(joined(previous) && joined(next))
    } else if selector(c) {
        let varied = previous.is_some_and(|c| !c.is_ascii() && !selector(c) && !joiner(c));
        !(varied || next == Some(KEYCAP))
    } else {
        HIDDEN.iter().any(|range| range.contains(&c))
    }
}

/// The characters of `text`, each with its position in bytes and whether it is refused.
fn scan(text: &str) -> impl Iterator<Item = (usize, char, bool)> + '_ {
    let mut previous = None;
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        let (at, c) = chars.next()?;
        let next = chars.peek().map(|&(_, c)| c);
        let found = refused(previous.replace(c), c, next);
        Some((at, c, found))
    })
}

/// The positions, in bytes, of the refused characters of `text`.
pub fn find(text: &str) -> Vec<usize> {
    scan(text)
        .filter_map(|(at, _, refused)| refused.then_some(at))
        .collect()
}

/// Adds `c` to `shown`, as `<U+XXXX>` when it is refused.
fn push(shown: &mut String, c: char, refused: bool) {
    if refused {
        // Writing to a string cannot fail.
        #[expect(clippy::let_underscore_must_use, reason = "a String takes any text")]
        let _ = write!(shown, "<U+{:04X}>", u32::from(c));
    } else {
        shown.push(c);
    }
}

/// `text` with each refused character written as `<U+XXXX>`.
pub fn reveal(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for (_, c, refused) in scan(text) {
        push(&mut shown, c, refused);
    }
    shown
}

/// Characters of an excerpt kept before the first refused one, and from it.
const BEFORE: usize = 24;
const AFTER: usize = 40;

/// The revealed text on one line, cut around its first refused character.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "for the banner of a refused snippet or hint")
)]
pub fn excerpt(text: &str) -> String {
    let chars: Vec<(usize, char, bool)> = scan(text).collect();
    let first = chars.iter().position(|&(.., refused)| refused).unwrap_or(0);
    let start = first.saturating_sub(BEFORE);
    let end = chars.len().min(first + AFTER);
    let mut shown = String::new();
    if start > 0 {
        shown.push('…');
    }
    for &(_, c, refused) in &chars[start..end] {
        let c = if !refused && c.is_control() { ' ' } else { c };
        push(&mut shown, c, refused);
    }
    if end < chars.len() {
        shown.push('…');
    }
    shown
}

#[cfg(test)]
mod tests;
