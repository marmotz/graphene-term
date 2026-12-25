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
mod tests {
    use super::*;
    use crate::mux::control::Kind;
    use crate::mux::control::tests::{pane, tab, window};

    /// Window 1 (focused at 10): tab 11 (panes 111 and 112, active), tab 12 (pane 121).
    /// Window 2 (focused at 20): tab 21 (pane 211). Window 3: old, without tabs.
    fn snapshot() -> Snapshot {
        let mut quick = window(
            2,
            Some(20),
            vec![tab(
                21,
                "logs",
                0,
                vec![pane(211, "logs", "/var/log", Some("tail -f x"))],
            )],
        );
        quick.kind = Kind::Quick;
        Snapshot {
            windows: vec![
                window(
                    1,
                    Some(10),
                    vec![
                        tab(
                            11,
                            "build",
                            1,
                            vec![
                                pane(111, "~/app", "/home/me/app", Some("cargo build")),
                                pane(112, "~/app", "/home/me/app", None),
                            ],
                        ),
                        tab(
                            12,
                            "vim",
                            0,
                            vec![pane(121, "vim", "/etc", Some("vim hosts"))],
                        ),
                    ],
                ),
                quick,
                WindowInfo {
                    id: Uuid::from_u128(3),
                    attached: true,
                    ..WindowInfo::default()
                },
            ],
        }
    }

    fn id(id: u128) -> Option<Uuid> {
        Some(Uuid::from_u128(id))
    }

    fn matching(filters: &[Filter]) -> Target {
        Target {
            filters: filters.to_vec(),
            ..Target::default()
        }
    }

    /// The ids of the panes left by [`narrow`].
    fn narrowed(target: &Target) -> Result<Vec<u128>, ControlError> {
        let snapshot = narrow(snapshot(), target)?;
        Ok(panes(&snapshot)
            .map(|found| found.pane.id.as_u128())
            .collect())
    }

    fn resolved(target: &Target, level: Level) -> Result<u128, ControlError> {
        resolve(&snapshot(), target, level).map(|found| found.pane.id.as_u128())
    }

    #[test]
    fn everything_is_kept_without_target() {
        let target = Target {
            current: id(111),
            ..Target::default()
        };
        assert_eq!(narrow(snapshot(), &target), Ok(snapshot()));
    }

    #[test]
    fn the_filters_add_up() {
        let title = Filter::Title("build".into());
        let cwd = Filter::Cwd("/home/me".into());
        let cmd = Filter::Cmd("cargo".into());
        for filter in [&title, &cwd] {
            let target = matching(std::slice::from_ref(filter));
            assert_eq!(narrowed(&target), Ok(vec![111, 112]));
        }
        assert_eq!(
            narrowed(&matching(&[title, cwd, cmd.clone()])),
            Ok(vec![111])
        );
        assert_eq!(
            narrowed(&matching(&[cmd, Filter::Kind(Kind::Quick)])),
            Err(ControlError::NotFound)
        );
        assert_eq!(
            narrowed(&matching(&[Filter::Kind(Kind::Quick)])),
            Ok(vec![211])
        );
    }

    #[test]
    fn an_id_keeps_what_it_designates() {
        let window = Target {
            window: id(1),
            ..Target::default()
        };
        assert_eq!(narrowed(&window), Ok(vec![111, 112, 121]));
        let tab = Target {
            tab: id(12),
            ..Target::default()
        };
        assert_eq!(narrowed(&tab), Ok(vec![121]));
        // A pane that is not in the window given with it.
        let pane = Target {
            window: id(2),
            pane: id(121),
            ..Target::default()
        };
        assert_eq!(narrowed(&pane), Err(ControlError::NotFound));
    }

    #[test]
    fn a_window_without_known_tabs_only_matches_what_can_be_told() {
        let kept = |target: &Target| {
            narrow(snapshot(), target)
                .map(|snapshot| snapshot.windows.iter().any(|w| w.id.as_u128() == 3))
        };
        let old = Target {
            window: id(3),
            ..Target::default()
        };
        assert_eq!(kept(&old), Ok(true));
        assert_eq!(kept(&matching(&[Filter::Kind(Kind::Normal)])), Ok(true));
        assert_eq!(kept(&matching(&[Filter::Title(String::new())])), Ok(false));
    }

    #[test]
    fn without_target_the_pane_of_the_command_then_the_last_focused_window() {
        let current = Target {
            current: id(121),
            ..Target::default()
        };
        assert_eq!(resolved(&current, Level::Pane), Ok(121));
        assert_eq!(resolved(&Target::default(), Level::Pane), Ok(211));
        // Out of the screen, it comes last.
        let without = |change: fn(&mut WindowInfo)| {
            let mut snapshot = snapshot();
            change(&mut snapshot.windows[1]);
            resolve(&snapshot, &Target::default(), Level::Pane).map(|found| found.pane.id)
        };
        assert_eq!(without(|quick| quick.hidden = true).ok(), id(112));
        assert_eq!(without(|quick| quick.attached = false).ok(), id(112));
        let gone = Target {
            current: id(999),
            ..Target::default()
        };
        assert_eq!(
            resolved(&gone, Level::Pane),
            Err(ControlError::CurrentPaneGone)
        );
        assert_eq!(
            resolve(&Snapshot::default(), &Target::default(), Level::Pane),
            Err(ControlError::NotFound)
        );
    }

    #[test]
    fn a_window_or_a_tab_stands_for_its_active_pane() {
        let window = Target {
            window: id(1),
            ..Target::default()
        };
        assert_eq!(resolved(&window, Level::Pane), Ok(112));
        // A tab that is not the one shown.
        let tab = Target {
            tab: id(12),
            ..Target::default()
        };
        assert_eq!(resolved(&tab, Level::Pane), Ok(121));
        let pane = Target {
            pane: id(111),
            ..Target::default()
        };
        assert_eq!(resolved(&pane, Level::Pane), Ok(111));
    }

    #[test]
    fn several_matches_are_ambiguous_for_the_level_of_the_action_only() {
        let target = matching(&[Filter::Cwd("/home/me/app".into())]);
        let Err(ControlError::Ambiguous { candidates }) = resolved(&target, Level::Pane) else {
            panic!("expected an ambiguous target");
        };
        let ids: Vec<_> = candidates.iter().map(|c| c.id.as_u128()).collect();
        assert_eq!(ids, [111, 112]);
        assert_eq!(resolved(&target, Level::Tab), Ok(112));
        assert_eq!(resolved(&target, Level::Window), Ok(112));
        // The kind designates a window, not each of its panes.
        let normal = matching(&[Filter::Kind(Kind::Normal)]);
        assert_eq!(resolved(&normal, Level::Pane), Ok(112));
        assert_eq!(
            resolved(&matching(&[Filter::Cmd("emacs".into())]), Level::Pane),
            Err(ControlError::NotFound)
        );
    }

    #[test]
    fn a_window_without_known_tabs_explains_why_nothing_matches() {
        let explain = |target: &Target, owner| unknown_tabs(&snapshot(), target, owner);
        let window = |id: u128| Target {
            window: Some(Uuid::from_u128(id)),
            ..Target::default()
        };
        // Window 3 neither answered nor knows the remote control.
        assert_eq!(explain(&window(3), None), Some(ControlError::Timeout));
        assert_eq!(explain(&window(1), None), None);
        assert_eq!(
            explain(&Target::default(), id(3)),
            Some(ControlError::Timeout)
        );
        assert_eq!(explain(&Target::default(), id(1)), None);

        let mut old = snapshot();
        old.windows[2].responding = true;
        let too_old = Some(ControlError::WindowTooOld);
        assert_eq!(unknown_tabs(&old, &window(3), None), too_old);
        assert_eq!(unknown_tabs(&old, &Target::default(), id(3)), too_old);
        // Another window may match: this one is not what was asked for.
        let title = matching(&[Filter::Title("x".into())]);
        assert_eq!(unknown_tabs(&old, &title, None), None);
    }
}
