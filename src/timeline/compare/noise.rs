//! What changes from one run to the next without telling anything: dates, durations and
//! identifiers. Only the key a line is compared by forgets them; the line stays as it is.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

/// What stands in a key for any noise.
const TOKEN: char = '\u{1}';

/// A number of a duration, then its unit: attached when short, maybe apart when spelled.
const DURATION: &str = concat!(
    r"\d+(?:\.\d+)?(?:(?:ns|µs|μs|us|ms|[smhd])",
    r"|[ ]?(?:(?:milli|micro|nano)?seconds?|secs?|minutes?|mins?|hours?|hrs?)|[ ]ms)",
);

/// Every pattern, the first one matching at a place winning. The groups `pid` and
/// `bracket` are the noise of a match which has them; `hex` needs a check.
static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    let patterns = [
        // ISO dates, alone or with their time and zone.
        concat!(
            r"\b\d{4}[-/]\d{2}[-/]\d{2}",
            r"(?:[T ]\d{2}:\d{2}(?::\d{2}(?:[.,]\d+)?)?(?:Z\b|[ ]?[+-]\d{2}:?\d{2}\b)?)?",
        )
        .to_owned(),
        // DD/MM/YYYY.
        r"\b\d{1,2}/\d{1,2}/\d{4}\b".to_owned(),
        // Syslog.
        concat!(
            r"\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)",
            r"[ ]{1,2}\d{1,2}[ ]\d{2}:\d{2}:\d{2}\b",
        )
        .to_owned(),
        // Times of day.
        concat!(
            r"\b(?:[01]?\d|2[0-3]):[0-5]\d:[0-5]\d",
            r"(?:[.,]\d+)?(?:Z\b|[+-]\d{2}:?\d{2}\b|\b)",
        )
        .to_owned(),
        // UUIDs and addresses.
        r"\b[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}\b".to_owned(),
        r"\b0x[0-9a-fA-F]+\b".to_owned(),
        // Durations, `1h 2m 3.5s` being one.
        format!(r"\b{DURATION}(?:,?[ ]?{DURATION})*\b"),
        // Process ids.
        r"\b(?i:pid)(?:[=:][ ]?|[ ])(?P<pid>\d+)\b".to_owned(),
        r"\[(?P<bracket>\d{3,})\]".to_owned(),
        // Hashes.
        r"\b(?P<hex>[0-9a-fA-F]{7,})\b".to_owned(),
    ];
    #[expect(
        clippy::expect_used,
        reason = "constant patterns, which a test compiles"
    )]
    Regex::new(&patterns.join("|")).expect("the noise patterns are valid")
});

/// The byte ranges of the noise of `line`, in order and apart.
pub fn ranges(line: &str) -> Vec<Range<usize>> {
    NOISE
        .captures_iter(line)
        .filter_map(|found| {
            if let Some(hex) = found.name("hex") {
                // A word or a number is not a hash.
                let mixed = hex.as_str().bytes().any(|b| b.is_ascii_digit())
                    && hex.as_str().bytes().any(|b| b.is_ascii_alphabetic());
                return mixed.then(|| hex.range());
            }
            let noise = found.name("pid").or_else(|| found.name("bracket"));
            noise.or_else(|| found.get(0)).map(|noise| noise.range())
        })
        .collect()
}

/// `line` with each of its `noise` ranges replaced by one same character.
pub fn key<'a>(line: &'a str, noise: &[Range<usize>]) -> Cow<'a, str> {
    if noise.is_empty() {
        return Cow::Borrowed(line);
    }
    let mut key = String::with_capacity(line.len());
    let mut at = 0;
    for range in noise {
        key.push_str(&line[at..range.start]);
        key.push(TOKEN);
        at = range.end;
    }
    key.push_str(&line[at..]);
    Cow::Owned(key)
}

/// Where each character of the [`key`] of `line` starts in `line`, then its end.
pub fn offsets(line: &str, noise: &[Range<usize>]) -> Vec<usize> {
    let mut noise = noise.iter().peekable();
    let mut offsets = Vec::new();
    let mut end = 0;
    for (offset, _) in line.char_indices() {
        if offset < end {
            continue;
        }
        offsets.push(offset);
        if let Some(range) = noise.next_if(|range| range.start == offset) {
            end = range.end;
        }
    }
    offsets.push(line.len());
    offsets
}

/// The parts of `ranges` outside every one of `noise`, both in order.
pub fn outside(ranges: &[Range<usize>], noise: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut kept = Vec::new();
    for range in ranges {
        let mut start = range.start;
        for hidden in noise {
            if hidden.end <= start || hidden.start >= range.end {
                continue;
            }
            if hidden.start > start {
                kept.push(start..hidden.start);
            }
            start = hidden.end;
        }
        if start < range.end {
            kept.push(start..range.end);
        }
    }
    kept
}

#[cfg(test)]
mod tests;
