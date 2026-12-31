use super::*;
use crate::mux::control::TextRange;
use crate::mux::layout::PaneLayout;
use crate::state::session::{SESSION_VERSION, TabSnapshot, WindowKind, WindowSnapshot};
use crate::state::window_state::WindowState;
use crate::workspace::tree::Axis;

const A: ClientId = ClientId(1);
const B: ClientId = ClientId(2);

fn saved(pane: u64) -> Option<PaneLayout> {
    Some(PaneLayout {
        pane: ServerPaneId(pane),
        shell_name: Some("zsh".into()),
        ..PaneLayout::default()
    })
}

fn leaf() -> NodeSnapshot {
    NodeSnapshot::Pane {
        cwd: None,
        font_offset: 0.0,
        profile: None,
        private: false,
    }
}

/// A quick terminal of two tabs: panes 1 and 2 side by side, then pane 3, shown.
fn layout() -> Layout {
    let tab = |id, title: Option<&str>, tree, active| TabSnapshot {
        id: Uuid::from_u128(id),
        title: title.map(str::to_owned),
        color: None,
        icon: None,
        group: None,
        tree,
        active,
        zoomed: false,
    };
    let split = NodeSnapshot::Split {
        axis: Axis::Horizontal,
        ratio: 0.5,
        first: Box::new(leaf()),
        second: Box::new(leaf()),
    };
    let window = WindowSnapshot {
        version: SESSION_VERSION,
        kind: WindowKind::Quick,
        window: WindowState {
            width: 800,
            height: 600,
            maximized: false,
        },
        placement: None,
        tabs: vec![tab(10, Some("build"), split, 1), tab(20, None, leaf(), 0)],
        groups: Vec::new(),
        active_tab: 1,
        closed_at: None,
    };
    Layout::new(window, vec![saved(1), saved(2), saved(3)])
}

/// The detached window of panes 1 to 4, of which only `running` still run.
fn described(layout: Option<&Layout>, running: &[u64]) -> WindowInfo {
    let window = Window {
        uuid: Uuid::from_u128(99),
        panes: running.iter().map(|&pane| ServerPaneId(pane)).collect(),
        ..Window::default()
    };
    describe_detached(&window, layout, Some(Path::new("/home/me")), |pane| {
        running.contains(&pane.0).then(|| PaneInfo {
            id: Uuid::from_u128(pane.0.into()),
            cwd: Some(format!("/home/me/{}", pane.0)),
            ..PaneInfo::default()
        })
    })
}

/// The id of a tab, and of its panes, the active ones as `true`.
type Shape = (u128, bool, Vec<(u128, bool)>);

fn shape(window: &WindowInfo) -> Vec<Shape> {
    let panes = |tab: &TabInfo| {
        tab.panes
            .iter()
            .map(|pane| (pane.id.as_u128(), pane.active))
            .collect()
    };
    window
        .tabs
        .iter()
        .map(|tab| (tab.id.as_u128(), tab.active, panes(tab)))
        .collect()
}

#[test]
fn a_detached_window_is_described_from_its_layout() {
    let window = described(Some(&layout()), &[1, 2, 3]);
    assert_eq!(window.id, Uuid::from_u128(99));
    assert_eq!(window.kind, Kind::Quick);
    assert!(!window.attached && !window.focused);
    assert!(window.controllable && window.responding);
    assert_eq!(
        shape(&window),
        [
            (10, false, vec![(1, false), (2, true)]),
            (20, true, vec![(3, true)]),
        ]
    );
    assert_eq!(window.tabs[0].title, "build");
    assert_eq!(window.tabs[1].title, "~/3");
    assert_eq!(window.title, "~/3");
}

#[test]
fn the_tabs_of_a_detached_window_follow_the_panes_that_run() {
    // A pane that ended is left out, with the tab it leaves empty.
    let window = described(Some(&layout()), &[1]);
    assert_eq!(shape(&window), [(10, true, vec![(1, true)])]);

    // A pane out of the layout has a tab of its own.
    let window = described(Some(&layout()), &[3, 4]);
    assert_eq!(
        shape(&window),
        [(20, true, vec![(3, true)]), (4, false, vec![(4, true)])]
    );
    // The window left before it wrote its layout.
    let window = described(None, &[1, 2]);
    assert_eq!(
        shape(&window),
        [(1, true, vec![(1, true)]), (2, false, vec![(2, true)])]
    );
}

fn pending(deadline: Instant, waiting: &[(u64, ClientId)]) -> PendingList {
    PendingList {
        client: ClientId(9),
        request: 1,
        action: None,
        target: Target::default(),
        owner: None,
        waiting: waiting
            .iter()
            .map(|&(command, client)| (command, (WindowId(client.0), client)))
            .collect(),
        described: BTreeMap::new(),
        deadline,
    }
}

#[test]
fn only_the_window_asked_answers_a_command() {
    let mut relays = Relays::default();
    relays
        .lists
        .push(pending(Instant::now(), &[(1, A), (2, B)]));
    let window = || Ok(Reply::Described(WindowInfo::default()));
    relays.answered(B, 1, window());
    assert_eq!(relays.lists[0].waiting.len(), 2);
    relays.answered(A, 1, window());
    relays.answered(A, 1, Err(ControlError::Unsupported));
    assert_eq!(relays.lists[0].waiting.len(), 1);
    assert_eq!(
        relays.lists[0].described.get(&WindowId(A.0)),
        Some(&Some(WindowInfo::default()))
    );
}

#[test]
fn a_late_answer_is_not_taken_for_the_one_of_the_next_action() {
    let action = |command| PendingAction {
        client: ClientId(9),
        request: 1,
        command,
        window: WindowId(A.0),
        asked: A,
        closes: false,
        result: None,
        deadline: Instant::now(),
    };
    let mut relays = Relays::default();
    // The command 1 was given up.
    relays.actions.push(action(2));
    relays.answered(A, 1, Ok(Reply::Done));
    relays.answered(B, 2, Ok(Reply::Done));
    assert_eq!(relays.actions[0].result, None);
    relays.answered(A, 2, Ok(Reply::Done));
    assert_eq!(relays.actions[0].result, Some(Ok(Reply::Done)));
}

/// A window waited for, created by the client `A` and asked to describe itself by the
/// command 1.
fn waited(deadline: Instant, layout: bool) -> PendingWindow {
    PendingWindow {
        client: ClientId(9),
        request: 1,
        token: Uuid::from_u128(7),
        layout,
        opened: Some((WindowId(A.0), A, Uuid::from_u128(1))),
        command: Some(1),
        result: None,
        deadline,
    }
}

#[test]
fn a_new_window_is_known_by_the_tab_and_the_pane_it_shows() {
    use crate::mux::control::tests::{pane, tab, window};
    let info = window(
        0,
        None,
        vec![tab(11, "", 0, vec![pane(111, "", "/", None)])],
    );
    let result = |info, layout| {
        let mut relays = Relays::default();
        relays.windows.push(waited(Instant::now(), layout));
        relays.answered(B, 1, Ok(Reply::Done));
        assert_eq!(relays.windows[0].result, None);
        relays.answered(A, 1, Ok(Reply::Described(info)));
        relays.windows.remove(0).result
    };
    let created = Created {
        window: Uuid::from_u128(1),
        tab: Uuid::from_u128(11),
        pane: Uuid::from_u128(111),
        tabs: Vec::new(),
    };
    assert_eq!(
        result(info.clone(), false),
        Some(Ok(Reply::Created(created.clone())))
    );
    let with_layout = Created {
        tabs: vec![CreatedTab {
            tab: created.tab,
            panes: vec![created.pane],
        }],
        ..created
    };
    assert_eq!(result(info, true), Some(Ok(Reply::Created(with_layout))));
    assert_eq!(
        result(WindowInfo::default(), false),
        Some(Err(ControlError::SpawnFailed))
    );
}

#[test]
fn an_action_is_relayed_on_the_ids_of_its_level() {
    use crate::mux::control::tests::{pane, tab, window};
    let id = |id| Some(Uuid::from_u128(id));
    let mut kept = window(
        2,
        None,
        vec![tab(21, "", 0, vec![pane(211, "", "/", None)])],
    );
    kept.attached = false;
    let mut snapshot = Snapshot {
        windows: vec![
            window(
                1,
                Some(5),
                vec![tab(11, "", 0, vec![pane(111, "", "/", None)])],
            ),
            kept,
        ],
    };
    let relayed = |snapshot: &Snapshot, action: &Action, target: &Target| {
        resolve(snapshot, action, target, None).map(|destination| match destination {
            Destination::Attached { window, target } => {
                assert_eq!(window, Uuid::from_u128(1));
                (target.window, target.tab, target.pane)
            }
            other => panic!("not relayed: {other:?}"),
        })
    };
    let new_tab = Action::NewTab {
        title: None,
        launch: Default::default(),
    };
    let none = Target::default();
    assert_eq!(relayed(&snapshot, &new_tab, &none), Ok((id(1), None, None)));
    assert_eq!(
        relayed(&snapshot, &Action::Close, &none),
        Ok((None, None, id(111)))
    );
    let by_tab = Target {
        tab: id(11),
        ..Target::default()
    };
    assert_eq!(
        relayed(&snapshot, &Action::Focus, &by_tab),
        Ok((None, id(11), None))
    );
    // The silent window may be the one that had the focus last.
    snapshot.windows.push(WindowInfo {
        id: Uuid::from_u128(3),
        attached: true,
        controllable: true,
        ..WindowInfo::default()
    });
    assert_eq!(
        relayed(&snapshot, &Action::Close, &none),
        Err(ControlError::Timeout)
    );
    assert_eq!(
        relayed(&snapshot, &Action::Close, &by_tab),
        Ok((None, id(11), None))
    );
}

#[test]
fn the_server_acts_on_the_panes_of_a_detached_window() {
    use crate::mux::control::tests::{pane, tab, window};
    let id = |id| Some(Uuid::from_u128(id));
    let one = |id| pane(id, "", "/", None);
    let mut kept = window(
        2,
        None,
        vec![
            tab(21, "", 1, vec![one(211), one(212)]),
            tab(22, "", 0, vec![one(221)]),
        ],
    );
    kept.attached = false;
    let mut open = window(1, Some(5), vec![tab(11, "", 0, vec![one(111)])]);
    open.kind = Kind::Quick;
    let mut snapshot = Snapshot {
        windows: vec![kept, open],
    };
    let panes = |action: &Action, target: &Target| {
        resolve(&snapshot, action, target, None).map(|destination| match destination {
            Destination::Detached { window, panes, .. } => {
                assert_eq!(window, Uuid::from_u128(2));
                panes.iter().map(Uuid::as_u128).collect::<Vec<_>>()
            }
            other => panic!("not detached: {other:?}"),
        })
    };
    let by_window = Target {
        window: id(2),
        ..Target::default()
    };
    let by_tab = Target {
        tab: id(21),
        ..Target::default()
    };
    let by_pane = Target {
        pane: id(211),
        ..Target::default()
    };
    let close = Action::Close;
    assert_eq!(panes(&close, &by_window), Ok(vec![211, 212, 221]));
    assert_eq!(panes(&close, &by_tab), Ok(vec![211, 212]));
    assert_eq!(panes(&close, &by_pane), Ok(vec![211]));
    assert_eq!(panes(&Action::Show, &by_pane), Ok(vec![211, 212, 221]));
    let text = Action::SendText { text: "a".into() };
    assert_eq!(panes(&text, &by_tab), Ok(vec![212]));
    let split = Action::Split {
        side: Default::default(),
        share: Default::default(),
        launch: Default::default(),
    };
    assert_eq!(panes(&split, &by_pane), Err(ControlError::Detached));
    assert_eq!(panes(&Action::Focus, &by_tab), Err(ControlError::Detached));
    let layout = Action::OpenLayout { name: "dev".into() };
    assert_eq!(panes(&layout, &by_window), Err(ControlError::Detached));

    // An open window is shown already, but the quick terminal may be hidden: it is
    // told so either way, and the window does nothing when it is.
    let show = |snapshot: &Snapshot| {
        let target = Target {
            window: id(1),
            ..Target::default()
        };
        resolve(snapshot, &Action::Show, &target, None)
    };
    assert_eq!(show(&snapshot), Ok(on_quick(1)));
    snapshot.windows[1].kind = Kind::Normal;
    assert_eq!(show(&snapshot), Ok(Destination::Shown));
}

/// Where an action on the running quick terminal `id` goes.
fn on_quick(id: u128) -> Destination {
    let window = Uuid::from_u128(id);
    Destination::Attached {
        window,
        target: Target {
            window: Some(window),
            ..Target::default()
        },
    }
}

/// A window of one pane, whose ids follow `id`.
fn single(id: u128, kind: Kind, attached: bool) -> WindowInfo {
    use crate::mux::control::tests::{pane, tab, window};
    let panes = vec![pane(id * 100, "", "/", None)];
    WindowInfo {
        kind,
        attached,
        ..window(id, None, vec![tab(id * 10, "", 0, panes)])
    }
}

#[test]
fn the_quick_terminal_is_found_by_its_kind_or_started() {
    let by_kind = Target {
        filters: vec![crate::mux::control::Filter::Kind(Kind::Quick)],
        // The command may run in any pane.
        current: Some(Uuid::from_u128(100)),
        ..Target::default()
    };
    let to = |action: Action, target: &Target, windows: &[WindowInfo]| {
        let windows = windows.to_vec();
        resolve(&Snapshot { windows }, &action, target, None)
    };
    let normal = single(1, Kind::Normal, true);
    let open = single(2, Kind::Quick, true);
    let kept = single(3, Kind::Quick, false);
    let show = |windows: &[WindowInfo]| to(Action::Show, &by_kind, windows);
    let hide = |windows: &[WindowInfo]| to(Action::Hide, &by_kind, windows);

    assert_eq!(show(&[]), Ok(Destination::StartQuick));
    assert_eq!(
        show(std::slice::from_ref(&normal)),
        Ok(Destination::StartQuick)
    );
    assert_eq!(
        hide(std::slice::from_ref(&normal)),
        Err(ControlError::NoQuick)
    );
    // The running one, whatever another left behind.
    let both = [kept.clone(), open.clone()];
    assert_eq!(show(&both), Ok(on_quick(2)));
    assert_eq!(hide(&both), Ok(on_quick(2)));
    assert!(matches!(
        show(std::slice::from_ref(&kept)),
        Ok(Destination::Detached {
            kind: Kind::Quick,
            ..
        })
    ));
    assert_eq!(
        hide(std::slice::from_ref(&kept)),
        Err(ControlError::NoQuick)
    );
    let on = |id| Target {
        window: Some(Uuid::from_u128(id)),
        ..Target::default()
    };
    assert_eq!(
        to(Action::Show, &on(3), &both),
        Err(ControlError::QuickRunning)
    );
    assert_eq!(
        to(Action::Hide, &on(1), std::slice::from_ref(&normal)),
        Err(ControlError::NotQuick)
    );

    let silent = |kind| WindowInfo {
        tabs: Vec::new(),
        responding: false,
        ..single(4, kind, true)
    };
    assert_eq!(show(&[silent(Kind::Quick)]), Err(ControlError::Timeout));
    assert_eq!(hide(&[silent(Kind::Normal)]), Err(ControlError::Timeout));
    let old = WindowInfo {
        tabs: Vec::new(),
        controllable: false,
        ..open
    };
    assert_eq!(show(&[old]), Err(ControlError::WindowTooOld));
}

#[test]
fn a_new_tab_does_not_open_unseen() {
    let hidden = WindowInfo {
        hidden: true,
        focused_at_ms: Some(9),
        ..single(2, Kind::Quick, true)
    };
    let new_tab = |target: &Target, windows: &[WindowInfo]| {
        let action = Action::NewTab {
            title: None,
            launch: Default::default(),
        };
        let snapshot = Snapshot {
            windows: windows.to_vec(),
        };
        let layout = Action::OpenLayout { name: "dev".into() };
        let destination = resolve(&snapshot, &action, target, None);
        assert_eq!(resolve(&snapshot, &layout, target, None), destination);
        destination
    };
    let none = Target::default();
    let kept = single(3, Kind::Normal, false);
    assert_eq!(
        new_tab(&none, &[hidden.clone(), kept]),
        Ok(Destination::NewWindow)
    );
    let normal = single(1, Kind::Normal, true);
    assert_eq!(new_tab(&none, &[hidden.clone(), normal]), Ok(on_quick(1)));
    // Asked for, or from one of its panes.
    let current = Target {
        current: Some(Uuid::from_u128(200)),
        ..Target::default()
    };
    assert_eq!(
        new_tab(&current, std::slice::from_ref(&hidden)),
        Ok(on_quick(2))
    );
    let by_id = Target {
        window: Some(Uuid::from_u128(2)),
        ..Target::default()
    };
    assert_eq!(new_tab(&by_id, &[hidden]), Ok(on_quick(2)));
}

#[test]
fn a_window_has_longer_to_send_a_text_than_to_do_an_action() {
    let get = Action::GetText {
        range: TextRange::History,
        ansi: false,
    };

    assert_eq!(answer_timeout(&get), Duration::from_secs(10));
    assert_eq!(answer_timeout(&Action::Close), Duration::from_secs(2));
}

#[test]
fn the_loop_sleeps_until_the_first_deadline() {
    let now = Instant::now();
    let mut relays = Relays::default();
    assert_eq!(relays.timeout(now), None);
    relays.lists.push(pending(now + RELAY_TIMEOUT, &[(1, A)]));
    relays
        .lists
        .push(pending(now + RELAY_TIMEOUT / 2, &[(2, B)]));
    assert_eq!(relays.timeout(now), Some(RELAY_TIMEOUT / 2));
    assert_eq!(relays.timeout(now + RELAY_TIMEOUT), Some(Duration::ZERO));

    let mut relays = Relays::default();
    relays.windows.push(waited(now + OPEN_TIMEOUT, false));
    assert_eq!(relays.timeout(now), Some(OPEN_TIMEOUT));
}
