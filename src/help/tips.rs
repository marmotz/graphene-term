//! Contextual tips: a short note shown once, in a bubble over the panes, when a
//! feature becomes useful (a second pane, a long command, a long scroll...).
//!
//! [`Tips`] follows what the user does in a window and decides which tip shows: one at
//! a time, never while something else is over the window (see [`Tips::next`]), each
//! once for all the windows and the quick terminal (`tips_seen` in `help.json`), and
//! none with `help.tips = false`. The bubble itself is laid out by
//! [`renderer::chrome::tip`](crate::renderer::chrome::tip).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::help::HelpTopic;
use crate::input::Action;

/// How long a window stays with a single pane in each tab before the tip on splits
/// shows.
pub const CREATE_SPLIT_DELAY: Duration = Duration::from_secs(5 * 60);

/// Tabs open when the tip on tabs shows.
pub const TABS_COUNT: usize = 3;

/// Pages scrolled up, in a row, past which the tip on the search shows.
pub const SCROLLED_PAGES: usize = 3;

/// Shortcuts used without the command palette ever opened before its tip shows.
pub const SHORTCUTS_COUNT: u32 = 10;

/// A contextual tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tip {
    /// The window still has a single pane in each tab, minutes after it opened: how to
    /// split one.
    CreateSplit,
    /// A second pane was created: dragging, zooming and broadcasting.
    Split,
    /// A command ran longer than the notification threshold: the command blocks.
    Long,
    /// A third tab was opened: going to a tab directly.
    Tabs,
    /// The view was scrolled up by several pages: the search.
    Search,
    /// Many shortcuts used without the command palette: the palette.
    Palette,
    /// The hint mode was entered: what it does and its keys.
    Hints,
}

impl Tip {
    /// Every tip.
    pub const ALL: [Tip; 7] = [
        Tip::CreateSplit,
        Tip::Split,
        Tip::Long,
        Tip::Tabs,
        Tip::Search,
        Tip::Palette,
        Tip::Hints,
    ];

    /// Stable name of the tip: in `tips_seen` of `help.json` and in the Fluent
    /// selectors.
    pub fn id(self) -> &'static str {
        match self {
            Tip::CreateSplit => "create_split",
            Tip::Split => "split",
            Tip::Long => "long",
            Tip::Tabs => "tabs",
            Tip::Search => "search",
            Tip::Palette => "palette",
            Tip::Hints => "hints",
        }
    }

    /// The tip of an [`Tip::id`].
    pub fn from_id(id: &str) -> Option<Tip> {
        Tip::ALL.into_iter().find(|tip| tip.id() == id)
    }

    /// The actions the tip shows with their shortcuts, in order.
    pub fn actions(self) -> &'static [Action] {
        match self {
            Tip::CreateSplit => &[Action::SplitRight, Action::SplitDown],
            Tip::Split => &[Action::ToggleZoom, Action::ToggleBroadcastAll],
            Tip::Long => &[
                Action::PreviousBlock,
                Action::ToggleFold,
                Action::CopyOutput,
            ],
            Tip::Tabs => &[Action::GoToTab(1), Action::NextTab, Action::CommandPalette],
            Tip::Search => &[Action::OpenSearch],
            Tip::Palette => &[Action::CommandPalette],
            Tip::Hints => &[Action::Hints],
        }
    }

    /// What "Learn more" opens in the help panel.
    pub fn topic(self) -> HelpTopic {
        match self {
            Tip::CreateSplit | Tip::Split => HelpTopic::Action(Action::SplitRight),
            Tip::Long => HelpTopic::Page {
                page: "command-blocks.md",
                anchor: None,
            },
            Tip::Tabs => HelpTopic::Action(Action::NewTab),
            Tip::Search => HelpTopic::Action(Action::OpenSearch),
            Tip::Palette => HelpTopic::Action(Action::CommandPalette),
            Tip::Hints => HelpTopic::Page {
                page: "hints.md",
                anchor: None,
            },
        }
    }
}

/// What the window knows of the tips: the ones seen, the ones waiting to show, the one
/// shown, and the counts that trigger them.
#[derive(Debug, Default)]
pub struct Tips {
    /// `help.tips`: off, no tip shows.
    enabled: bool,
    /// Tips seen, here or in another window, as far as this window knows.
    seen: BTreeSet<Tip>,
    /// Tips triggered and not shown yet, in the order they were.
    pending: Vec<Tip>,
    /// The tip in the bubble.
    shown: Option<Tip>,
    /// When the tip on splits is due, from the first appearance of the window.
    create_split_at: Option<Instant>,
    /// Shortcuts used since the window opened, the command palette never opened.
    shortcuts: u32,
    /// Whether the command palette was opened in this window.
    palette_opened: bool,
    /// Rows scrolled up in a row, since the last scroll down.
    scrolled_up: usize,
}

impl Tips {
    /// The tips of a window, with `help.tips` `enabled` and the tips already `seen`
    /// (their ids, as `help.json` stores them; unknown ones are ignored).
    pub fn new<'a>(enabled: bool, seen: impl IntoIterator<Item = &'a String>) -> Self {
        Self {
            enabled,
            seen: seen.into_iter().filter_map(|id| Tip::from_id(id)).collect(),
            ..Self::default()
        }
    }

    /// Whether `help.tips` is on.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Turns the tips on or off; off, the tip shown goes away and none waits.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.pending.clear();
            self.shown = None;
        }
    }

    /// Whether a tip waits to show and could: the tips are on and no bubble is shown.
    pub fn waiting(&self) -> bool {
        self.enabled && self.shown.is_none() && !self.pending.is_empty()
    }

    /// The tip in the bubble.
    pub fn shown(&self) -> Option<Tip> {
        self.shown
    }

    /// Closes the bubble: by its ×, or by "Learn more".
    pub fn close(&mut self) {
        self.shown = None;
    }

    /// Asks for `tip` to show, unless it was seen, is shown or already waits.
    fn trigger(&mut self, tip: Tip) {
        if self.enabled
            && !self.seen.contains(&tip)
            && self.shown != Some(tip)
            && !self.pending.contains(&tip)
        {
            self.pending.push(tip);
        }
    }

    /// Notes `tip` seen without showing it. Returns whether it was not seen before:
    /// `help.json` then has to note it too.
    fn mark_seen(&mut self, tip: Tip) -> bool {
        self.pending.retain(|&pending| pending != tip);
        self.seen.insert(tip)
    }

    /// The window appeared, at `now`: the tip on splits is due some minutes later.
    pub fn appear(&mut self, now: Instant) {
        if self.create_split_at.is_none() && !self.seen.contains(&Tip::CreateSplit) {
            self.create_split_at = Some(now + CREATE_SPLIT_DELAY);
        }
    }

    /// At `now`, asks for the tip on splits when it is due and the window still has a
    /// single pane in each tab (`single_panes`). Returns when it is due, `None` when it
    /// is not waited for.
    pub fn tick(&mut self, now: Instant, single_panes: bool) -> Option<Instant> {
        let due = self.create_split_at?;
        if now < due {
            return Some(due);
        }
        self.create_split_at = None;
        if single_panes {
            self.trigger(Tip::CreateSplit);
        }
        None
    }

    /// A pane was split: the tip on panes shows, the one on splits is no longer
    /// needed. Returns the tips to note seen in `help.json`.
    pub fn split(&mut self) -> Vec<Tip> {
        self.create_split_at = None;
        self.trigger(Tip::Split);
        if self.mark_seen(Tip::CreateSplit) {
            vec![Tip::CreateSplit]
        } else {
            Vec::new()
        }
    }

    /// The hint mode was entered.
    pub fn hints_entered(&mut self) {
        self.trigger(Tip::Hints);
    }

    /// A tab was opened: `tabs` are open now.
    pub fn tab_opened(&mut self, tabs: usize) {
        if tabs >= TABS_COUNT {
            self.trigger(Tip::Tabs);
        }
    }

    /// A command ended after `duration`, the notifications counting a command long from
    /// `threshold`.
    pub fn command_finished(&mut self, duration: Duration, threshold: Duration) {
        if duration >= threshold {
            self.trigger(Tip::Long);
        }
    }

    /// The view of a pane `page_rows` rows high was scrolled by `rows` rows, positive
    /// toward older rows: more than [`SCROLLED_PAGES`] pages up in a row asks for the
    /// tip on the search.
    pub fn scrolled(&mut self, rows: isize, page_rows: usize) {
        if rows <= 0 {
            self.scrolled_up = 0;
            return;
        }
        self.scrolled_up = self.scrolled_up.saturating_add(rows.unsigned_abs());
        if self.scrolled_up > SCROLLED_PAGES * page_rows.max(1) {
            self.trigger(Tip::Search);
        }
    }

    /// The shortcut of `action` was used: the tenth without the command palette ever
    /// opened asks for its tip.
    pub fn shortcut_used(&mut self, action: Action) {
        if action == Action::CommandPalette {
            return self.palette_opened();
        }
        if self.palette_opened {
            return;
        }
        self.shortcuts += 1;
        if self.shortcuts >= SHORTCUTS_COUNT {
            self.trigger(Tip::Palette);
        }
    }

    /// The command palette was opened: its tip is not needed in this window.
    pub fn palette_opened(&mut self) {
        self.palette_opened = true;
        self.pending.retain(|&tip| tip != Tip::Palette);
    }

    /// The tip to show now, if any: the first one waiting that nobody saw, unless a tip
    /// is shown already or the window is `blocked` (palette, dialog, welcome page...).
    /// `seen_elsewhere` gives the ids the other windows noted seen since (read only
    /// when a tip waits). The tip returned is shown and noted seen: `help.json` has to
    /// note it too.
    pub fn next(
        &mut self,
        blocked: bool,
        seen_elsewhere: impl FnOnce() -> BTreeSet<String>,
    ) -> Option<Tip> {
        if !self.enabled || self.shown.is_some() || blocked || self.pending.is_empty() {
            return None;
        }
        self.seen
            .extend(seen_elsewhere().iter().filter_map(|id| Tip::from_id(id)));
        let seen = &self.seen;
        self.pending.retain(|tip| !seen.contains(tip));
        if self.pending.is_empty() {
            return None;
        }
        let tip = self.pending.remove(0);
        self.seen.insert(tip);
        self.shown = Some(tip);
        Some(tip)
    }
}

#[cfg(test)]
mod tests;
