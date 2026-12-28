use super::*;

pub fn pane(id: u128, title: &str, cwd: &str, command: Option<&str>) -> PaneInfo {
    PaneInfo {
        id: Uuid::from_u128(id),
        title: title.to_owned(),
        cwd: Some(cwd.to_owned()),
        command: command.map(str::to_owned),
        active: false,
    }
}

/// A tab whose pane of rank `active` has the focus.
pub fn tab(id: u128, title: &str, active: usize, mut panes: Vec<PaneInfo>) -> TabInfo {
    panes[active].active = true;
    TabInfo {
        id: Uuid::from_u128(id),
        title: title.to_owned(),
        active: false,
        panes,
    }
}

/// An attached window whose first tab is shown.
pub fn window(id: u128, focused_at_ms: Option<u64>, mut tabs: Vec<TabInfo>) -> WindowInfo {
    tabs[0].active = true;
    let mut window = WindowInfo {
        id: Uuid::from_u128(id),
        attached: true,
        focused_at_ms,
        controllable: true,
        responding: true,
        tabs,
        ..WindowInfo::default()
    };
    window.title_from_tabs();
    window
}

#[test]
fn an_action_of_a_newer_version_reads_as_unknown() {
    let request: Request =
        serde_json::from_str(r#"{"request":3,"action":{"type":"fly","speed":2}}"#).unwrap();
    assert_eq!(request.request, 3);
    assert_eq!(request.action, Action::Unknown);
    assert!(!request.target.is_explicit());
}

#[test]
fn a_window_reads_back_what_it_is_started_with() {
    let launch = ControlLaunch {
        token: Uuid::from_u128(7),
        start: WindowStart {
            title: Some("-e".into()),
            layout: Some("my dev".into()),
            launch: PaneLaunch {
                profile: Some("work".into()),
                cwd: Some("/a b".into()),
                command: Some(vec!["vim".into(), "--help".into()]),
            },
        },
    };
    let args: Vec<_> = launch
        .args()
        .into_iter()
        .map(|arg| arg.into_string().unwrap())
        .collect();
    assert_eq!(args[0], ControlLaunch::TOKEN_OPTION);
    assert_eq!(args[2], ControlLaunch::START_OPTION);
    assert_eq!(ControlLaunch::parse(&args[1], Some(&args[3])), Ok(launch));

    let bare = ControlLaunch::parse(&args[1], None).unwrap();
    assert_eq!(bare.start, WindowStart::default());
    assert!(ControlLaunch::parse("7", None).is_err());
    assert!(ControlLaunch::parse(&args[1], Some("vim")).is_err());
}

#[test]
fn a_share_is_a_number_between_0_and_1() {
    assert_eq!(Share::parse("0.3").map(Share::ratio), Some(0.3));
    assert_eq!(Share::default().ratio(), 0.5);
    for text in ["0", "1", "1.5", "-0.2", "30%", "NaN", "inf", ""] {
        assert_eq!(Share::parse(text), None, "{text}");
    }
}

#[test]
fn the_smallest_condition_tells_what_is_designated() {
    let id = Some(Uuid::from_u128(1));
    let target = |window, tab, pane, filters: &[Filter]| Target {
        window,
        tab,
        pane,
        filters: filters.to_vec(),
        current: id,
    };
    let quick = Filter::Kind(Kind::Quick);
    let title = Filter::Title("a".into());
    assert_eq!(target(None, None, None, &[]).level(), Level::Pane);
    assert_eq!(target(id, None, None, &[]).level(), Level::Window);
    assert_eq!(target(id, id, None, &[]).level(), Level::Tab);
    assert_eq!(target(id, id, id, &[]).level(), Level::Pane);
    let by_kind = target(None, None, None, std::slice::from_ref(&quick));
    assert_eq!(by_kind.level(), Level::Window);
    assert!(by_kind.is_quick_terminal());
    assert!(!target(None, None, None, &[]).is_quick_terminal());
    assert!(!target(id, None, None, std::slice::from_ref(&quick)).is_quick_terminal());
    let both = [quick.clone(), title.clone()];
    assert!(!target(None, None, None, &both).is_quick_terminal());
    assert_eq!(target(id, None, None, &[quick, title]).level(), Level::Pane);
}

#[test]
fn an_ambiguous_target_lists_its_candidates() {
    let error = ControlError::Ambiguous {
        candidates: vec![Candidate {
            id: Uuid::from_u128(1),
            title: "vim\x1b[31m".into(),
        }],
    };
    let text = error.to_string();
    assert!(text.contains("00000000-0000-0000-0000-000000000001  vim"));
    assert!(!text.contains('\x1b'));
}
