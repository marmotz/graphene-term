//! Desktop notifications: which notices of a pane raise one, what it says, and the
//! counters of unseen notices. The UI thread decides with these pure functions and
//! hands the result to a [`backend`].

pub mod backend;
pub mod limit;
#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;

use std::time::{Duration, Instant};

use crate::config::{NotificationsConfig, RateLimit};
use crate::i18n::{self, DurationMsg, Lang, Msg, TerminalMsg, UiText};
use crate::terminal::PaneId;
use crate::timeline::signals;
use crate::timeline::{PaneNotice, Status};

use self::backend::Command;
use self::limit::Bucket;

/// Title of a notification when the pane has none.
const APP_NAME: &str = "Graphene";

/// Something in a pane that may raise a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// Queued by the pane's timeline: a program's request or a finished command.
    Pane(PaneNotice),
    /// The terminal bell rang.
    Bell,
}

/// Whether the configuration asks for a notification of `notice`: its source is
/// switched on and, for a finished command, it ran at least `command_threshold`
/// seconds.
pub fn wanted(notice: &Notice, config: &NotificationsConfig) -> bool {
    match notice {
        Notice::Pane(PaneNotice::Program(_)) => config.program,
        Notice::Pane(PaneNotice::CommandFinished {
            duration,
            unchanged,
            ..
        }) => {
            config.command_finished
                && !unchanged
                && *duration >= Duration::from_secs(config.command_threshold)
        }
        // Asked for by the trigger itself, in `triggers.toml`.
        Notice::Pane(PaneNotice::Trigger { .. }) => true,
        Notice::Bell => config.bell,
    }
}

/// Whether the user is looking at `pane`: the window has the focus and `pane` is its
/// active pane. A watched pane gets neither a notification nor a count.
pub fn watched(focused: bool, active_pane: Option<PaneId>, pane: PaneId) -> bool {
    focused && active_pane == Some(pane)
}

/// Whether `notice` is left out, with `unseen` notices of its pane not looked at yet: a
/// pane shows one notification, and the end of a command would replace the one of its
/// trigger.
pub fn superseded(notice: &Notice, unseen: u32) -> bool {
    matches!(
        notice,
        Notice::Pane(PaneNotice::CommandFinished {
            triggered: true,
            ..
        })
    ) && unseen > 0
}

/// Title and body of the notification of `notice`, in `lang`. `pane_title` is the
/// title of the pane the notice comes from, if it has one.
pub fn content(notice: &Notice, pane_title: Option<&str>, lang: Lang) -> (UiText, UiText) {
    let pane_title = || UiText::user(pane_title.unwrap_or(APP_NAME));
    match notice {
        Notice::Pane(PaneNotice::Program(signals::Notice::Program { title, body })) => (
            title.clone().map_or_else(pane_title, UiText::user),
            UiText::user(body.clone()),
        ),
        Notice::Pane(PaneNotice::CommandFinished {
            command,
            status,
            duration,
            ..
        }) => {
            let title = match status {
                Status::Failure(code) => Msg::Terminal(TerminalMsg::CommandFailed { code: *code }),
                _ => Msg::Terminal(TerminalMsg::CommandFinished),
            };
            let duration = format_duration(*duration, lang);
            let body = if command.is_empty() {
                duration
            } else {
                duration.after(format!("{command} · "))
            };
            (i18n::text(lang, &title), body)
        }
        Notice::Pane(PaneNotice::Trigger { name, line }) => {
            (UiText::user(name.clone()), UiText::user(line.clone()))
        }
        Notice::Bell => (
            pane_title(),
            i18n::text(lang, &Msg::Terminal(TerminalMsg::Bell)),
        ),
    }
}

/// `duration` in whole units, in `lang`: `42 s` below a minute, `2 min 13 s` below an
/// hour, else `1 h 5 min`. A zero last unit is left out (`2 min`, `1 h`).
pub fn format_duration(duration: Duration, lang: Lang) -> UiText {
    let seconds = duration.as_secs();
    let msg = match seconds {
        0..60 => DurationMsg::Seconds { s: seconds },
        60..3600 => DurationMsg::Minutes {
            min: seconds / 60,
            s: seconds % 60,
        },
        _ => DurationMsg::Hours {
            h: seconds / 3600,
            min: seconds % 3600 / 60,
        },
    };
    i18n::text(lang, &Msg::Duration(msg))
}

/// Resets the `unseen` count of `pane` once it is watched: the command closing the
/// notification it still shows, `None` when it had nothing unseen.
pub fn clear(unseen: &mut u32, pane: PaneId) -> Option<Command> {
    if *unseen == 0 {
        return None;
    }
    *unseen = 0;
    Some(Command::Close { pane })
}

/// The count last shown on the window's taskbar or Dock icon.
#[derive(Debug, Default)]
pub struct Badge {
    shown: u32,
    /// The increases already sent.
    bucket: Bucket,
}

impl Badge {
    /// The command showing `total`, the unseen notices of every pane, when it differs
    /// from the count shown. An increase waits for `limit` (see [`Self::deadline`]), a
    /// decrease never does.
    pub fn sync(&mut self, total: u32, limit: RateLimit, now: Instant) -> Option<Command> {
        if total == self.shown || total > self.shown && !self.bucket.take(limit, now) {
            return None;
        }
        self.shown = total;
        Some(Command::Badge(total))
    }

    /// `total` held down to the count shown, while notifications are muted: the badge
    /// may then go down, never up.
    pub fn capped(&self, total: u32) -> u32 {
        total.min(self.shown)
    }

    /// When the badge can catch up with `total`, `None` when it is not behind.
    pub fn deadline(&self, total: u32, limit: RateLimit, now: Instant) -> Option<Instant> {
        if total > self.shown {
            self.bucket.ready_at(limit, now)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
