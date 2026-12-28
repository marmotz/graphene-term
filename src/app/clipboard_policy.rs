//! What happens when a program asks to write the clipboard (OSC 52), pure.

use crate::config::ProgramWrite;

/// What to do with the text a program copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Decision {
    /// Writes it, and says so.
    Write,
    /// Shows it and waits for the user's answer.
    Ask,
    /// Leaves the clipboard as it is, and says so: the user is not looking at the pane.
    RefuseUnfocused,
    /// Leaves the clipboard as it is, as the setting says.
    Deny,
}

/// The decision for a program of a pane, `focused` telling whether the window has the
/// focus and `pane_is_active` whether input goes to that pane.
pub(super) fn decide(setting: ProgramWrite, focused: bool, pane_is_active: bool) -> Decision {
    match setting {
        ProgramWrite::Deny => Decision::Deny,
        _ if !(focused && pane_is_active) => Decision::RefuseUnfocused,
        ProgramWrite::Allow => Decision::Write,
        ProgramWrite::Ask => Decision::Ask,
    }
}

#[cfg(test)]
mod tests;
