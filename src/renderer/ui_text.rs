//! Texts of the interface cut to the width they have.

/// Marks a truncated text.
pub const ELLIPSIS: char = '…';

/// `text`, or its longest prefix followed by [`ELLIPSIS`] that `measure` finds no wider
/// than `max_width` (the ellipsis alone when no prefix fits, nothing when even the
/// ellipsis does not fit). Trailing spaces before the ellipsis are dropped.
pub fn truncate(text: &str, max_width: f32, mut measure: impl FnMut(&str) -> f32) -> String {
    if measure(text) <= max_width {
        return text.to_owned();
    }
    let with_ellipsis = |count: usize| {
        let prefix: String = text.chars().take(count).collect();
        let mut cut = prefix.trim_end().to_owned();
        cut.push(ELLIPSIS);
        cut
    };
    let ellipsis = ELLIPSIS.to_string();
    if measure(&ellipsis) > max_width {
        return String::new();
    }
    // Binary search on the number of characters kept: widths grow with the prefix.
    let (mut fits, mut too_wide) = (0, text.chars().count());
    while too_wide - fits > 1 {
        let middle = (fits + too_wide) / 2;
        if measure(&with_ellipsis(middle)) <= max_width {
            fits = middle;
        } else {
            too_wide = middle;
        }
    }
    with_ellipsis(fits)
}

#[cfg(test)]
mod tests;
