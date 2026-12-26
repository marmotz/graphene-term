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
