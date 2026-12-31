use super::*;
use crate::timeline::testing::{Session, start};

/// Four finished blocks, then a fresh prompt.
fn blocks() -> Session {
    let mut session = Session::sized(20, 10, 1000);
    for command in ["one", "two", "three", "four"] {
        session.command(command, &["x"], 0);
    }
    session.feed("$ ");
    session
}

fn ids(selection: &BlockSelection, timeline: &Timeline) -> Vec<u64> {
    selection.present(timeline).iter().map(|id| id.0).collect()
}

#[test]
fn a_click_selects_one_block() {
    let timeline = &blocks().timeline;
    let mut selection = BlockSelection::default();
    selection.press(timeline, BlockId(1), false, false);
    selection.press(timeline, BlockId(2), false, false);
    assert_eq!(ids(&selection, timeline), [2]);
    assert_eq!(selection.focus(timeline), Some(BlockId(2)));

    // Shift without an anchor is a click too.
    let mut selection = BlockSelection::default();
    selection.press(timeline, BlockId(2), true, false);
    assert_eq!(selection, BlockSelection::single(BlockId(2)));
}

#[test]
fn shift_extends_from_the_anchor_both_ways() {
    let timeline = &blocks().timeline;
    let mut selection = BlockSelection::single(BlockId(1));
    selection.press(timeline, BlockId(3), true, false);
    assert_eq!(ids(&selection, timeline), [1, 2, 3]);
    selection.press(timeline, BlockId(0), true, false);
    assert_eq!(ids(&selection, timeline), [0, 1]);
    assert_eq!(selection.focus(timeline), Some(BlockId(0)));

    // The range may end on the current block.
    let current = timeline.current().id;
    selection.press(timeline, current, true, false);
    assert_eq!(ids(&selection, timeline), [1, 2, 3, current.0]);
}

#[test]
fn control_adds_and_removes_blocks_and_moves_the_anchor() {
    let timeline = &blocks().timeline;
    let mut selection = BlockSelection::single(BlockId(0));
    selection.press(timeline, BlockId(2), false, true);
    assert_eq!(ids(&selection, timeline), [0, 2]);
    selection.press(timeline, BlockId(3), true, false);
    assert_eq!(ids(&selection, timeline), [2, 3]);
    selection.press(timeline, BlockId(3), false, true);
    assert_eq!(ids(&selection, timeline), [2]);
    assert_eq!(selection.focus(timeline), Some(BlockId(3)));
    selection.press(timeline, BlockId(2), false, true);
    assert!(selection.is_empty());
    assert_eq!(selection.focus(timeline), None);
}

#[test]
fn evicted_blocks_leave_the_selection_and_the_anchor() {
    // A scrollback of 4 rows keeps the last two blocks only.
    let mut session = Session::new(4);
    session.command("a", &["1"], 0);
    let mut selection = BlockSelection::single(BlockId(0));
    session.command("b", &["1"], 0);
    selection.press(&session.timeline, BlockId(1), false, true);
    session.command("c", &["1"], 0);
    let timeline = &session.timeline;
    assert_eq!(ids(&selection, timeline), [1]);
    assert_eq!(selection.focus(timeline), Some(BlockId(1)));

    let mut gone = BlockSelection::single(BlockId(0));
    assert_eq!(gone.focus(timeline), None);
    gone.press(timeline, BlockId(2), true, false);
    assert_eq!(gone, BlockSelection::single(BlockId(2)));
}

#[test]
fn all_takes_the_finished_blocks_and_the_running_command() {
    let mut session = blocks();
    let timeline = &session.timeline;
    let all = BlockSelection::all(timeline);
    assert_eq!(ids(&all, timeline), [0, 1, 2, 3]);
    assert_eq!(all.focus(timeline), Some(BlockId(3)));
    assert!(all.has_anchor(timeline));
    assert!(!BlockSelection::default().has_anchor(timeline));
    assert!(!all.same_blocks(&BlockSelection::single(BlockId(0))));

    session.feed(&format!("make\r\n{}building\r\n", start("make")));
    let timeline = &session.timeline;
    let current = timeline.current().id;
    assert_eq!(
        ids(&BlockSelection::all(timeline), timeline),
        [0, 1, 2, 3, current.0]
    );
}
