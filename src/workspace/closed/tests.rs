use std::path::PathBuf;

use super::*;
use crate::state::history::Fingerprint;
use crate::terminal::layout::Rect;
use crate::workspace::tests::{Fake, geometry, workspace};
use crate::workspace::tree::{Axis, Node};

fn close(ws: &mut Workspace<Fake>, stack: &mut ClosedStack, id: PaneId) {
    stack.push(ws.closed_pane(id));
    ws.close_pane(id).expect("panes left");
}

fn reopen(ws: &mut Workspace<Fake>, stack: &mut ClosedStack, geometry: Geometry) -> bool {
    reopened(ws, stack, geometry).is_some()
}

fn reopened(
    ws: &mut Workspace<Fake>,
    stack: &mut ClosedStack,
    geometry: Geometry,
) -> Option<PaneBlocks> {
    stack.reopen(ws, geometry, |_, saved| {
        Some(Fake {
            cwd: saved.cwd,
            font_offset: saved.font_offset,
            ..Fake::default()
        })
    })
}

fn print(byte: u8) -> Fingerprint {
    Fingerprint([byte; 32])
}

/// The shape of a tree, each pane shown by its directory.
fn shape(ws: &Workspace<Fake>, node: &Node) -> String {
    match node {
        Node::Leaf(id) => ws
            .pane(*id)
            .and_then(|pane| pane.cwd.clone())
            .map_or_else(|| "?".to_owned(), |dir| dir.display().to_string()),
        Node::Split {
            axis,
            first,
            second,
            ..
        } => {
            let axis = match axis {
                Axis::Horizontal => 'H',
                Axis::Vertical => 'V',
            };
            format!("{axis}({},{})", shape(ws, first), shape(ws, second))
        }
    }
}

fn shapes(ws: &Workspace<Fake>) -> Vec<String> {
    ws.tabs().iter().map(|tab| shape(ws, &tab.tree)).collect()
}

fn name(ws: &mut Workspace<Fake>, id: PaneId, dir: &str) {
    ws.pane_mut(id).expect("pane").cwd = Some(PathBuf::from(dir));
}

/// One tab `H(a,V(b,c))`.
fn three_panes() -> (Workspace<Fake>, [PaneId; 3]) {
    let mut ws = workspace(&[1]);
    let a = ws.active_pane_id().unwrap();
    let b = ws
        .split(Axis::Horizontal, geometry(), |_| Some(Fake::default()))
        .unwrap();
    let c = ws
        .split(Axis::Vertical, geometry(), |_| Some(Fake::default()))
        .unwrap();
    for (id, dir) in [(a, "a"), (b, "b"), (c, "c")] {
        name(&mut ws, id, dir);
    }
    (ws, [a, b, c])
}

#[test]
fn a_pane_comes_back_at_its_place_with_its_directory_and_font() {
    let (mut ws, [_, b, _]) = three_panes();
    ws.pane_mut(b).unwrap().font_offset = 2.0;
    let before = ws.tabs()[0].tree.clone();
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    assert_eq!(shapes(&ws), ["H(a,c)"]);
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert_eq!(shapes(&ws), ["H(a,V(b,c))"]);
    let new = ws.active_pane_id().unwrap();
    assert_ne!(new, b);
    assert_eq!(ws.pane(new).unwrap().font_offset, 2.0);
    let ratio = |node: &Node| match node {
        Node::Split { ratio, .. } => *ratio,
        Node::Leaf(_) => 0.0,
    };
    assert_eq!(ratio(&ws.tabs()[0].tree), ratio(&before));
    assert!(stack.is_empty());
}

#[test]
fn panes_closed_one_after_the_other_come_back_in_their_places() {
    let (mut ws, [_, b, c]) = three_panes();
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    close(&mut ws, &mut stack, c);
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert_eq!(shapes(&ws), ["H(a,c)"]);
    // The older closure finds the new id of its neighbour.
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert_eq!(shapes(&ws), ["H(a,V(b,c))"]);
}

#[test]
fn a_pane_goes_beside_the_smallest_subtree_of_the_neighbours_left() {
    let (mut ws, [a, _, c]) = three_panes();
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, a);
    close(&mut ws, &mut stack, c);
    // Of the two neighbours of `a`, only `b` is left.
    stack.entries.pop_back();
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert_eq!(shapes(&ws), ["H(a,b)"]);
}

#[test]
fn a_pane_without_neighbours_or_tab_opens_in_a_new_tab() {
    let (mut ws, [a, b, c]) = three_panes();
    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    name(&mut ws, id, "d");
    ws.rename_tab(0, "work");
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, a);
    // The tab goes without being recorded.
    ws.close_pane(b).unwrap();
    ws.close_pane(c).unwrap();
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert_eq!(shapes(&ws), ["d", "a"]);
    assert_eq!(ws.active_index(), 1);
    assert_eq!(ws.tabs()[1].custom_title.as_deref(), Some("work"));
}

#[test]
fn a_pane_too_big_for_the_window_opens_in_a_new_tab() {
    let (mut ws, [_, b, _]) = three_panes();
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    // Two columns of 10 cells of 10 pixels fit, two rows of 3 lines of 20 do not.
    let low = Geometry {
        area: Rect::from_size(800, 100),
        ..geometry()
    };
    assert!(reopen(&mut ws, &mut stack, low));
    assert_eq!(shapes(&ws), ["H(a,c)", "b"]);
}

#[test]
fn a_tab_comes_back_at_its_index_with_its_layout_name_and_zoom() {
    let (mut ws, [a, b, c]) = three_panes();
    for _ in 0..2 {
        let id = ws.allocate_id();
        ws.new_tab(id, Fake::default());
    }
    ws.move_tab(0, 1);
    ws.rename_tab(1, "work");
    ws.focus(b);
    ws.toggle_zoom();
    let tab = ws.tabs()[1].id;
    let mut stack = ClosedStack::default();
    let whole = ws.closed_whole_tab(&[a, b, c]);
    assert!(whole.is_some());
    stack.push(whole);
    for id in [a, b, c] {
        ws.close_pane(id).unwrap();
    }
    assert!(reopen(&mut ws, &mut stack, geometry()));
    let restored = &ws.tabs()[1];
    assert_eq!(ws.active_index(), 1);
    assert_eq!(restored.id, tab);
    assert_eq!(restored.custom_title.as_deref(), Some("work"));
    assert!(restored.zoomed);
    assert_eq!(shape(&ws, &restored.tree), "H(a,V(b,c))");
    assert_eq!(ws.pane(restored.active).unwrap().cwd, Some("b".into()));
}

#[test]
fn an_index_past_the_tabs_left_puts_the_tab_last() {
    let mut ws = workspace(&[1, 1, 1]);
    let ids: Vec<_> = ws.tabs().iter().map(|tab| tab.id).collect();
    let panes: Vec<_> = ws.tabs().iter().map(|tab| tab.active).collect();
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, panes[2]);
    ws.close_pane(panes[1]).unwrap();
    assert!(reopen(&mut ws, &mut stack, geometry()));
    let now: Vec<_> = ws.tabs().iter().map(|tab| tab.id).collect();
    assert_eq!(now, [ids[0], ids[2]]);
}

#[test]
fn a_pane_closed_before_its_tab_comes_back_into_it() {
    let (mut ws, [a, b, c]) = three_panes();
    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    stack.push(ws.closed_whole_tab(&[a, c]));
    ws.close_pane(a).unwrap();
    ws.close_pane(c).unwrap();
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert!(reopen(&mut ws, &mut stack, geometry()));
    assert_eq!(shapes(&ws), ["H(a,V(b,c))", "?"]);
}

#[test]
fn only_a_whole_tab_is_recorded_as_one() {
    let (ws, [a, b, c]) = three_panes();
    assert!(ws.closed_whole_tab(&[a, b]).is_none());
    assert!(ws.closed_whole_tab(&[]).is_none());
    assert!(ws.closed_whole_tab(&[c, b, a]).is_some());
    assert!(ws.closed_pane(PaneId(99)).is_none());
}

#[test]
fn tmux_tabs_are_not_recorded() {
    use crate::terminal::tmux::layout::{Cell, Content};
    let mut ws = workspace(&[1]);
    let control = ws.active_pane_id().unwrap();
    let cell = Cell {
        x: 0,
        y: 0,
        width: 80,
        height: 24,
        content: Content::Pane(1),
    };
    let id = ws.allocate_id();
    let layout = crate::workspace::tmux::WindowLayout::new(&cell, &cell, &|_| Some(id)).unwrap();
    let panes = vec![(id, Fake::default())];
    assert!(ws.insert_tmux_tab((control, 1), "w", layout, id, panes));
    assert!(ws.closed_pane(id).is_none());
    assert!(ws.closed_whole_tab(&[id]).is_none());
    assert!(ws.reopenable_panes(&[id]).is_empty());
    // The tabs of tmux go with the pane controlling them: nothing is left.
    assert!(ws.reopenable_panes(&[control]).is_empty());
}

#[test]
fn only_the_last_ten_closures_are_kept() {
    let mut ws = workspace(&[1; 13]);
    let mut stack = ClosedStack::default();
    for _ in 0..12 {
        let id = ws.tabs()[1].active;
        close(&mut ws, &mut stack, id);
    }
    stack.push(None);
    let reopened = std::iter::from_fn(|| reopen(&mut ws, &mut stack, geometry()).then_some(()));
    assert_eq!(reopened.count(), CAPACITY);
    stack.push(ws.closed_pane(ws.tabs()[0].active));
    stack.clear();
    assert!(stack.is_empty());
}

#[test]
fn a_closure_whose_shells_cannot_start_is_kept() {
    let (mut ws, [_, b, c]) = three_panes();
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    assert!(stack.reopen(&mut ws, geometry(), |_, _| None).is_none());
    stack.push(ws.closed_pane(c));
    ws.close_pane(c).unwrap();
    assert!(stack.reopen(&mut ws, geometry(), |_, _| None).is_none());
    assert_eq!(shapes(&ws), ["a"]);
    assert_eq!(stack.entries.len(), 2);
    assert!(
        ClosedStack::default()
            .reopen(&mut ws, geometry(), |_, _| None)
            .is_none()
    );
}

#[test]
fn a_pane_comes_back_with_its_blocks_under_its_new_id() {
    let (mut ws, [_, b, _]) = three_panes();
    ws.pane_mut(b).unwrap().fingerprints = vec![print(1), print(2)];
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    let blocks = reopened(&mut ws, &mut stack, geometry()).unwrap();
    let new = ws.active_pane_id().unwrap();
    assert_eq!(blocks, [(new, vec![print(1), print(2)])]);
}

#[test]
fn a_pane_opened_in_a_new_tab_comes_back_with_its_blocks() {
    let (mut ws, [a, b, c]) = three_panes();
    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    ws.pane_mut(b).unwrap().fingerprints = vec![print(3)];
    let mut stack = ClosedStack::default();
    close(&mut ws, &mut stack, b);
    // Its tab goes without being recorded.
    ws.close_pane(a).unwrap();
    ws.close_pane(c).unwrap();
    let blocks = reopened(&mut ws, &mut stack, geometry()).unwrap();
    assert_eq!(blocks, [(ws.active_pane_id().unwrap(), vec![print(3)])]);
}

#[test]
fn each_pane_of_a_tab_comes_back_with_its_own_blocks() {
    let (mut ws, [a, b, c]) = three_panes();
    ws.pane_mut(a).unwrap().fingerprints = vec![print(1)];
    ws.pane_mut(c).unwrap().fingerprints = vec![print(3)];
    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    let mut stack = ClosedStack::default();
    stack.push(ws.closed_whole_tab(&[a, b, c]));
    for id in [a, b, c] {
        ws.close_pane(id).unwrap();
    }
    let blocks = reopened(&mut ws, &mut stack, geometry()).unwrap();
    let new = ws.tabs()[0].tree.leaves();
    assert_eq!(
        blocks,
        [
            (new[0], vec![print(1)]),
            (new[1], Vec::new()),
            (new[2], vec![print(3)]),
        ]
    );
}

#[test]
fn the_panes_of_a_closure_which_keeps_the_window_can_be_opened_again() {
    let (mut ws, [a, b, c]) = three_panes();
    assert_eq!(ws.reopenable_panes(&[b]), [b]);
    assert_eq!(ws.reopenable_panes(&[b, c]), [b, c]);
    // The window ends with them.
    assert!(ws.reopenable_panes(&[a, b, c]).is_empty());

    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    assert_eq!(ws.reopenable_panes(&[a, b, c]), [a, b, c]);
    assert_eq!(ws.reopenable_panes(&[id]), [id]);
}
