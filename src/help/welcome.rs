//! When the welcome page opens by itself: at the first appearance of a window, once
//! for all the windows and the quick terminal (`welcome_seen` in `help.json`), and
//! never with `help.tips = false`.

/// Whether a window opened the welcome page by itself yet: decided at its first
/// appearance, the quick terminal started hidden waiting until it first shows.
#[derive(Debug, Default)]
pub struct WelcomeGate {
    /// Whether the window appeared once, the welcome page opened or not.
    decided: bool,
}

impl WelcomeGate {
    /// Whether the window opens the welcome page now that it is drawn, `visible` or
    /// still hidden: only at its first appearance, with `tips` on and the page never
    /// `seen` (read only then). A hidden window decides nothing.
    pub fn appear(&mut self, visible: bool, tips: bool, seen: impl FnOnce() -> bool) -> bool {
        if self.decided || !visible {
            return false;
        }
        self.decided = true;
        tips && !seen()
    }
}

#[cfg(test)]
mod tests;
