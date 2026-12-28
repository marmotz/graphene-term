//! Which windows, tabs and panes a [`Target`] designates in a [`Snapshot`]. Pure, so
//! that the rules are tested on states written by hand.

use uuid::Uuid;

use super::{
    Candidate, ControlError, Filter, Level, PaneInfo, Snapshot, TabInfo, Target, WindowInfo,
};

/// The one pane a [`Target`] designates, with its tab and window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found<'a> {
    pub window: &'a WindowInfo,
    pub tab: &'a TabInfo,
    pub pane: &'a PaneInfo,
}

impl Filter {
    /// Whether the pane `found` matches.
    fn matches(&self, found: Found<'_>) -> bool {
        match self {
            Self::Title(part) => found.pane.title.contains(part) || found.tab.title.contains(part),
            Self::Cwd(part) => found
                .pane
                .cwd
                .as_ref()
                .is_some_and(|cwd| cwd.contains(part)),
            Self::Cmd(part) => found
                .pane
                .command
                .as_ref()
                .is_some_and(|command| command.contains(part)),
            Self::Kind(kind) => found.window.kind == *kind,
        }
    }
}

/// Every pane of `snapshot`, in order.
fn panes(snapshot: &Snapshot) -> impl Iterator<Item = Found<'_>> {
    snapshot.windows.iter().flat_map(|window| {
        window.tabs.iter().flat_map(move |tab| {
            tab.panes
                .iter()
                .map(move |pane| Found { window, tab, pane })
        })
    })
}

/// Whether the pane `found` meets every condition of `target`.
fn designates(target: &Target, found: Found<'_>) -> bool {
    target.window.is_none_or(|id| id == found.window.id)
        && target.tab.is_none_or(|id| id == found.tab.id)
        && target.pane.is_none_or(|id| id == found.pane.id)
        && target.filters.iter().all(|filter| filter.matches(found))
}

/// Whether `window`, whose tabs are not known, meets every condition of `target`: those
/// on its tabs and panes cannot be told, and are not met.
fn designates_window(target: &Target, window: &WindowInfo) -> bool {
    target.window.is_none_or(|id| id == window.id)
        && target.tab.is_none()
        && target.pane.is_none()
        && target
            .filters
            .iter()
            .all(|filter| matches!(filter, Filter::Kind(kind) if *kind == window.kind))
}

/// The part of `snapshot` that `target` designates: the panes that match, with their
/// tabs and windows. Everything without explicit target.
pub fn narrow(mut snapshot: Snapshot, target: &Target) -> Result<Snapshot, ControlError> {
    if !target.is_explicit() {
        return Ok(snapshot);
    }
    let matching: Vec<_> = panes(&snapshot)
        .filter(|found| designates(target, *found))
        .map(|found| found.pane.id)
        .collect();
    snapshot.windows.retain_mut(|window| {
        if window.tabs.is_empty() {
            return designates_window(target, window);
        }
        for tab in &mut window.tabs {
            tab.panes.retain(|pane| matching.contains(&pane.id));
        }
        window.tabs.retain(|tab| !tab.panes.is_empty());
        !window.tabs.is_empty()
    });
    if snapshot.windows.is_empty() {
        return Err(ControlError::NotFound);
    }
    Ok(snapshot)
}

/// The one target of an action on a `level`.
///
/// - Without explicit target: the pane the command was started from, else the active
///   pane of the window that had the focus last, one that is on the screen first.
/// - With ids only: that pane, or the active one of the window or tab designated.
/// - With filters: the pane, tab or window that matches, an error when several do. The
///   active pane stands for a window designated by its kind alone.
pub fn resolve<'a>(
    snapshot: &'a Snapshot,
    target: &Target,
    level: Level,
) -> Result<Found<'a>, ControlError> {
    if !target.is_explicit() {
        return match target.current {
            Some(current) => panes(snapshot)
                .find(|found| found.pane.id == current)
                .ok_or(ControlError::CurrentPaneGone),
            None => panes(snapshot)
                .filter(|found| found.tab.active && found.pane.active)
                // The most recent window when none had the focus: v7 ids are sorted.
                .max_by_key(|Found { window, .. }| {
                    let on_screen = window.attached && !window.hidden;
                    (on_screen, window.focused_at_ms, window.id)
                })
                .ok_or(ControlError::NotFound),
        };
    }
    let matching: Vec<_> = panes(snapshot)
        .filter(|found| designates(target, *found))
        .collect();
    let level = level.min(target.level());
    let candidate = |found: &Found<'_>| match level {
        Level::Window => Candidate {
            id: found.window.id,
            title: found.window.title.clone(),
        },
        Level::Tab => Candidate {
            id: found.tab.id,
            title: found.tab.title.clone(),
        },
        Level::Pane => Candidate {
            id: found.pane.id,
            title: found.pane.title.clone(),
        },
    };
    // The active pane stands for its tab, and the active tab for its window.
    let active =
        |found: &&Found<'_>| (target.tab.is_some() || found.tab.active) && found.pane.active;
    if target.filters.is_empty() {
        return matching
            .iter()
            .find(active)
            .or(matching.first())
            .copied()
            .ok_or(ControlError::NotFound);
    }
    let mut candidates: Vec<_> = matching.iter().map(candidate).collect();
    candidates.dedup_by_key(|candidate| candidate.id);
    match candidates.len() {
        0 => Err(ControlError::NotFound),
        1 => Ok(matching.iter().find(active).copied().unwrap_or(matching[0])),
        _ => Err(ControlError::Ambiguous { candidates }),
    }
}

/// Why nothing of `snapshot` matches `target` when a window whose tabs are not known may
/// be the reason; `owner` is the window of the pane designated, when the server knows it.
pub fn unknown_tabs(
    snapshot: &Snapshot,
    target: &Target,
    owner: Option<Uuid>,
) -> Option<ControlError> {
    let designated = target.window.or(owner);
    let mut unknown = snapshot
        .windows
        .iter()
        .filter(|window| designated.is_none_or(|id| id == window.id));
    if unknown.clone().any(|window| !window.responding) {
        return Some(ControlError::Timeout);
    }
    let told = designated.is_some() || !target.is_explicit();
    (told && unknown.any(|window| !window.controllable)).then_some(ControlError::WindowTooOld)
}

#[cfg(test)]
mod tests;
