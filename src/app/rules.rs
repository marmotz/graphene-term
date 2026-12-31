//! Automatic profile switching: the rules of `[[profiles.rules]]` checked against what
//! runs in each pane.

use std::time::Instant;

use super::Session;
use super::application::earliest;
use crate::config::rules::{self, Rule};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::terminal::PaneId;
use crate::terminal::appearance::{Appearance, Appearances};
use crate::terminal::context::RuleContext;
use crate::terminal::pane::Pane;

impl Session {
    /// Whether what runs in the panes is to be read: the rules compare it, and the tab
    /// icons show it.
    pub(super) fn reads_context(&self) -> bool {
        !self.rules.is_empty() || self.tab_icons
    }

    /// Reads the context of the panes whose time came and applies the rules to those
    /// that changed. Returns when the next one is to be read.
    pub(super) fn rules_tick(&mut self, now: Instant) -> Option<Instant> {
        if !self.reads_context() {
            return None;
        }
        let due: Vec<PaneId> = self
            .workspace
            .panes()
            .filter(|(_, pane)| pane.context_deadline().is_some_and(|due| due <= now))
            .map(|(id, _)| id)
            .collect();
        let mut resize = false;
        for id in due {
            let Some(pane) = self.workspace.pane_mut(id) else {
                continue;
            };
            if !pane.take_context_due(now) {
                continue;
            }
            let context = pane.terminal.context();
            if pane.context.as_ref() == Some(&context) {
                continue;
            }
            match apply(&self.rules, &self.appearances, pane, context) {
                Change::None => {}
                Change::Redraw => self.window.request_redraw(),
                Change::Font => resize = true,
            }
        }
        if resize {
            self.relayout();
        }
        self.workspace
            .panes()
            .filter_map(|(_, pane)| pane.context_deadline())
            .fold(None, |next, due| earliest(next, Some(due)))
    }

    /// Applies the rules anew to every pane, as after they changed. The caller lays the
    /// panes out again.
    pub(super) fn reapply_rules(&mut self) {
        let reads = self.reads_context();
        for (_, pane) in self.workspace.panes_mut() {
            if !reads {
                pane.rule_profiles.clear();
                pane.context = None;
            } else {
                let context = pane.terminal.context();
                apply(&self.rules, &self.appearances, pane, context);
            }
        }
    }
}

/// What a new context changed in the look of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    None,
    /// The window has to be redrawn: colors of the pane or of its tab, or its icon.
    Redraw,
    /// The grid has to be laid out again.
    Font,
}

/// Matches `rules` against `context` for `pane`.
fn apply(
    rules: &[Rule],
    appearances: &Appearances,
    pane: &mut Pane,
    context: RuleContext,
) -> Change {
    let matching = rules::matching_profiles(rules, &context);
    let icon = icon_change(pane.context.as_ref(), &context);
    pane.context = Some(context);
    if matching == pane.rule_profiles {
        return icon;
    }
    let before = appearances.of_layers(&pane.rule_profiles, pane.profile.as_deref());
    let after = appearances.of_layers(&matching, pane.profile.as_deref());
    pane.rule_profiles = matching;
    match change(&before, &after) {
        Change::None => icon,
        change => change,
    }
}

/// What the context going from `before` to `after` changes in the icon of the pane.
fn icon_change(before: Option<&RuleContext>, after: &RuleContext) -> Change {
    if TabIcon::of_context(before) == TabIcon::of_context(Some(after)) {
        Change::None
    } else {
        Change::Redraw
    }
}

/// What differs from `before` to `after`.
fn change(before: &Appearance, after: &Appearance) -> Change {
    if before.font != after.font {
        Change::Font
    } else if before.palette != after.palette || before.tab_color != after.tab_color {
        Change::Redraw
    } else {
        Change::None
    }
}

#[cfg(test)]
mod tests;
