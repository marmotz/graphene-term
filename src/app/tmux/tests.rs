use super::*;
use crate::terminal::tmux::layout::testing::layout as text;

/// A pane of the workspace: the one of tmux it shows, with its size.
type Fake = (u32, (usize, usize));

const CONTROL: PaneId = PaneId(0);

fn workspace() -> Workspace<Fake> {
    let mut workspace = Workspace::new();
    for _ in 0..2 {
        let id = workspace.allocate_id();
        workspace.new_tab(id, (u32::MAX, (0, 0)));
    }
    workspace.select(0);
    workspace
}

fn window(id: u32, pane: u32, layout: &str, active: bool) -> Window {
    Window {
        id,
        pane,
        active,
        layout: text(layout),
        visible: text(layout),
        name: format!("w{id}"),
    }
}

fn spawn(_: PaneId, pane: u32, size: (usize, usize)) -> Fake {
    (pane, size)
}

fn list(workspace: &mut Workspace<Fake>, session: &mut ControlSession, windows: &[Window]) {
    session.selected = windows.iter().map(|w| (w.id, w.pane)).collect();
    show_windows(workspace, session, CONTROL, windows, &mut spawn);
}

fn change(workspace: &mut Workspace<Fake>, session: &mut ControlSession, id: u32, to: &str) {
    let layout = text(to);
    let layouts = (layout.as_str(), layout.as_str());
    show_window(workspace, session, CONTROL, id, None, layouts, &mut spawn);
}

/// The panes of tmux in the tab of the window `id`.
fn shown(workspace: &Workspace<Fake>, id: u32) -> Vec<u32> {
    let tab = &workspace.tabs()[workspace.tmux_tab(CONTROL, id).unwrap()];
    let panes = tab.tree.leaves();
    panes
        .iter()
        .map(|id| workspace.pane(*id).unwrap().0)
        .collect()
}

#[test]
fn each_window_gets_a_tab_and_the_current_one_is_shown() {
    let (mut ws, mut session) = (workspace(), ControlSession::default());
    let split = "80x24,0,0{40x24,0,0,1,39x24,41,0,2}";
    let windows = [
        window(1, 0, "80x24,0,0,0", false),
        window(2, 2, split, true),
    ];
    list(&mut ws, &mut session, &windows);
    assert_eq!(ws.tabs().len(), 4);
    assert_eq!(ws.active_index(), ws.tmux_tab(CONTROL, 2).unwrap());
    assert_eq!(shown(&ws, 2), [1, 2]);
    assert_eq!(ws.active_pane(), Some(&(2, (39, 24))));
    assert_eq!(session.panes.len(), 3);
    // Listed again, nothing is opened twice and the shown tab does not change.
    ws.select(0);
    let before = session.panes.clone();
    list(&mut ws, &mut session, &windows);
    assert_eq!((ws.active_index(), &session.panes), (0, &before));
    // A window gone meanwhile loses its tab, a new one gets its own.
    list(
        &mut ws,
        &mut session,
        &[
            window(2, 2, split, false),
            window(3, 5, "80x24,0,0,5", true),
        ],
    );
    assert_eq!(ws.tmux_windows(CONTROL), [2, 3]);
    assert_eq!(ws.active_index(), 0);
    assert!(!session.panes.contains_key(&0));
}

#[test]
fn a_window_asked_for_is_shown_once_it_has_its_tab() {
    let (mut ws, mut session) = (workspace(), ControlSession::default());
    let first = window(1, 0, "80x24,0,0,0", true);
    list(&mut ws, &mut session, std::slice::from_ref(&first));
    ws.select(0);
    // Told before its tab is there, then after.
    session.awaited = Some(2);
    show_awaited(&mut ws, &mut session, CONTROL);
    assert_eq!((ws.active_index(), session.awaited), (0, Some(2)));
    let second = window(2, 1, "80x24,0,0,1", true);
    list(&mut ws, &mut session, &[first, second]);
    assert_eq!(Some(ws.active_index()), ws.tmux_tab(CONTROL, 2));
    assert_eq!(session.awaited, None);
    session.awaited = Some(1);
    show_awaited(&mut ws, &mut session, CONTROL);
    assert_eq!(Some(ws.active_index()), ws.tmux_tab(CONTROL, 1));
}

#[test]
fn the_user_who_left_the_control_pane_stays_where_they_are() {
    let (mut ws, mut session) = (workspace(), ControlSession::default());
    ws.select(1);
    let shown = ws.active_pane_id();
    list(&mut ws, &mut session, &[window(1, 0, "80x24,0,0,0", true)]);
    assert_eq!(ws.active_pane_id(), shown);
}

#[test]
fn a_new_layout_opens_and_closes_its_panes() {
    let (mut ws, mut session) = (workspace(), ControlSession::default());
    list(&mut ws, &mut session, &[window(1, 0, "80x24,0,0,0", true)]);
    let first = session.panes[&0];
    // tmux may name the active pane before its layout.
    session.selected.insert(1, 4);
    change(
        &mut ws,
        &mut session,
        1,
        "80x24,0,0[80x12,0,0,0,80x11,0,13,4]",
    );
    assert_eq!(shown(&ws, 1), [0, 4]);
    assert_eq!(session.panes[&0], first, "the pane there stays");
    assert_eq!(ws.active_pane(), Some(&(4, (80, 11))));
    change(&mut ws, &mut session, 1, "80x24,0,0,4");
    assert_eq!(shown(&ws, 1), [4]);
    assert!(ws.pane(first).is_none() && !session.panes.contains_key(&0));
    // An unreadable layout changes nothing.
    let layouts = ("nonsense", "nonsense");
    show_window(&mut ws, &mut session, CONTROL, 1, None, layouts, &mut spawn);
    assert_eq!(shown(&ws, 1), [4]);
}

#[test]
fn a_pane_moved_to_another_window_is_opened_there() {
    let (mut ws, mut session) = (workspace(), ControlSession::default());
    list(
        &mut ws,
        &mut session,
        &[
            window(1, 0, "80x24,0,0[80x12,0,0,0,80x11,0,13,1]", true),
            window(2, 2, "80x24,0,0,2", false),
        ],
    );
    change(
        &mut ws,
        &mut session,
        2,
        "80x24,0,0[80x12,0,0,2,80x11,0,13,1]",
    );
    change(&mut ws, &mut session, 1, "80x24,0,0,0");
    assert_eq!((shown(&ws, 1), shown(&ws, 2)), (vec![0], vec![2, 1]));
    let moved = session.panes[&1];
    assert_eq!(ws.tab_of(moved), ws.tmux_tab(CONTROL, 2));
}

#[test]
fn a_new_window_has_no_tmux_card_drawn_nor_tab_hovered() {
    let ui = TmuxUi::default();
    assert!(ui.cards_drawn.is_empty());
    assert_eq!(ui.hovered_tab, None);
}
