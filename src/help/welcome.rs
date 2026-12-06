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
mod tests {
    use super::*;

    #[test]
    fn the_welcome_page_opens_at_the_first_appearance_only() {
        let mut gate = WelcomeGate::default();
        assert!(gate.appear(true, true, || false));
        assert!(!gate.appear(true, true, || false));
    }

    #[test]
    fn the_welcome_page_seen_once_does_not_open_again() {
        let mut gate = WelcomeGate::default();
        assert!(!gate.appear(true, true, || true));
    }

    #[test]
    fn the_welcome_page_does_not_open_with_the_tips_off() {
        let mut gate = WelcomeGate::default();
        let mut read = false;
        assert!(!gate.appear(true, false, || {
            read = true;
            false
        }));
        assert!(!read, "help.json is not read with the tips off");
        assert!(
            !gate.appear(true, true, || false),
            "turned on later, it waits for the next window"
        );
    }

    #[test]
    fn a_quick_terminal_started_hidden_waits_for_its_first_appearance() {
        let mut gate = WelcomeGate::default();
        assert!(!gate.appear(false, true, || false));
        assert!(gate.appear(true, true, || false));
        assert!(!gate.appear(true, true, || false));
    }
}
