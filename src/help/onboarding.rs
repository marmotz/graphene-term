//! When the first steps window opens by itself: once for all the windows and the quick
//! terminal (`onboarding_seen` in `help.json`), at the first appearance of a window, and
//! never with `help.tips = false`. While another box is open over the window, the
//! decision waits for it to close.

/// Whether a window decided yet to open the first steps window: not before it first
/// appears, the quick terminal started hidden waiting until it first shows.
#[derive(Debug, Default)]
pub struct OnboardingGate {
    state: State,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    /// The window has not appeared yet.
    #[default]
    Hidden,
    /// The window appeared with the tips on: the decision is left to take.
    Appeared,
    Decided,
}

impl OnboardingGate {
    /// Notes that the window is drawn, `visible` or still hidden. Only its first
    /// appearance counts, with `tips` as they are then.
    pub fn appear(&mut self, visible: bool, tips: bool) {
        if self.state == State::Hidden && visible {
            self.state = if tips {
                State::Appeared
            } else {
                State::Decided
            };
        }
    }

    /// Whether the window opens the first steps window now: once, after its first
    /// appearance, as soon as it is not `covered` by another box, when the window was
    /// never `seen` (read only then).
    pub fn due(&mut self, covered: bool, seen: impl FnOnce() -> bool) -> bool {
        if self.state != State::Appeared || covered {
            return false;
        }
        self.state = State::Decided;
        !seen()
    }
}

#[cfg(test)]
mod tests;
