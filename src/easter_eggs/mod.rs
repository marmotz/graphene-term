//! Hidden features: secret command palette entries, the ASCII drawing they open, the
//! hidden theme, the Konami code with its honeycomb, and the special days of the title.

use std::time::{Duration, Instant};

use crate::config::BuiltinEffect;

pub mod art;
pub mod honeycomb;
pub mod konami;
pub mod secrets;
pub mod special_days;

/// The hidden theme, unlocked from the settings.
pub const HIDDEN_THEME: &str = "phosphor-crt";

/// The window effect the theme `name` comes with: only the hidden one has one.
pub fn window_effect(name: &str) -> Option<BuiltinEffect> {
    (name == HIDDEN_THEME).then_some(BuiltinEffect::Crt)
}

/// How many clicks on the version unlock the hidden theme.
const UNLOCK_CLICKS: usize = 7;

/// The time within which those clicks must all land.
const UNLOCK_WINDOW: Duration = Duration::from_secs(2);

/// Keeps the `clicks` of the last 2 seconds before `now`; `true` once at least 7 are
/// left.
pub fn rapid_clicks(clicks: &mut Vec<Instant>, now: Instant) -> bool {
    clicks.retain(|click| now.saturating_duration_since(*click) < UNLOCK_WINDOW);
    clicks.len() >= UNLOCK_CLICKS
}

#[cfg(test)]
mod tests;
