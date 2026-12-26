//! Detection of the Konami code: up, up, down, down, left, right, left, right, B, A.

use winit::keyboard::{Key, NamedKey};

/// One key of the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Named(NamedKey),
    Letter(char),
}

const SEQUENCE: [Step; 10] = [
    Step::Named(NamedKey::ArrowUp),
    Step::Named(NamedKey::ArrowUp),
    Step::Named(NamedKey::ArrowDown),
    Step::Named(NamedKey::ArrowDown),
    Step::Named(NamedKey::ArrowLeft),
    Step::Named(NamedKey::ArrowRight),
    Step::Named(NamedKey::ArrowLeft),
    Step::Named(NamedKey::ArrowRight),
    Step::Letter('b'),
    Step::Letter('a'),
];

/// Whether `key` is the key of `step`: letters compared ignoring case.
fn matches(step: Step, key: &Key) -> bool {
    match (step, key) {
        (Step::Named(named), Key::Named(key)) => named == *key,
        (Step::Letter(letter), Key::Character(text)) => {
            let mut chars = text.chars();
            chars
                .next()
                .is_some_and(|c| c.eq_ignore_ascii_case(&letter))
                && chars.next().is_none()
        }
        _ => false,
    }
}

/// Follows the keys typed towards the Konami code.
#[derive(Debug, Default)]
pub struct KonamiDetector {
    /// How many keys of the sequence were typed in a row.
    progress: usize,
}

impl KonamiDetector {
    /// Takes the next key typed; `true` when it completes the sequence, which then
    /// starts over. A key out of the sequence starts it over, and counts as its first
    /// key when it is one: an up after the two ups that start it leaves the last two
    /// keys typed as that start, so `↑↑↑↓↓…` still triggers.
    pub fn feed(&mut self, key: &Key) -> bool {
        if matches(SEQUENCE[self.progress], key) {
            self.progress += 1;
        } else if matches(SEQUENCE[0], key) {
            self.progress = if self.progress == 2 { 2 } else { 1 };
        } else {
            self.progress = 0;
        }
        if self.progress == SEQUENCE.len() {
            self.progress = 0;
            return true;
        }
        false
    }

    /// Starts the sequence over.
    pub fn reset(&mut self) {
        self.progress = 0;
    }
}

#[cfg(test)]
mod tests;
