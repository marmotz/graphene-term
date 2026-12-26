use super::*;
use crate::terminal::layout::{CellSize, Rect};
use crate::timeline::block_selection::BlockSelection;
use crate::workspace::DIVIDER_THICKNESS;
use crate::workspace::tree::{Axis, Geometry};

fn preedit(text: &str, cursor: Option<(usize, usize)>) -> Ime {
    Ime::Preedit(text.to_owned(), cursor)
}

#[test]
fn a_preedit_starts_and_updates_the_composition() {
    let mut composition = Composition::default();
    assert!(!composition.is_composing());

    let effect = composition.event(preedit("ni", Some((2, 2))), 1);
    assert_eq!(
        effect,
        ImeEffect {
            redraw: true,
            commit: None
        }
    );
    assert_eq!(
        composition.preedit(),
        Some(&Preedit {
            text: "ni".to_owned(),
            cursor: Some((2, 2)),
        })
    );

    let effect = composition.event(preedit("你", None), 1);
    assert!(effect.redraw);
    assert_eq!(composition.preedit().map(|p| p.text.as_str()), Some("你"));
    assert_eq!(composition.preedit().and_then(|p| p.cursor), None);
}

#[test]
fn the_same_preedit_again_needs_no_redraw() {
    let mut composition = Composition::default();
    composition.event(preedit("ka", Some((2, 2))), 1);
    assert!(!composition.event(preedit("ka", Some((2, 2))), 1).redraw);
}

#[test]
fn an_empty_preedit_ends_the_composition() {
    let mut composition = Composition::default();
    composition.event(preedit("ka", Some((2, 2))), 1);
    assert!(composition.event(preedit("", None), 1).redraw);
    assert!(!composition.is_composing());
    // Already empty: nothing to redraw.
    assert!(!composition.event(preedit("", None), 1).redraw);
}

#[test]
fn a_commit_ends_the_composition_and_hands_the_text() {
    let mut composition = Composition::default();
    composition.event(preedit("かんじ", Some((9, 9))), 1);
    let effect = composition.event(Ime::Commit("漢字".to_owned()), 1);
    assert_eq!(
        effect,
        ImeEffect {
            redraw: true,
            commit: Some("漢字".to_owned()),
        }
    );
    assert!(!composition.is_composing());
}

#[test]
fn a_commit_without_composition_still_hands_the_text() {
    let mut composition = Composition::<u8>::default();
    let effect = composition.event(Ime::Commit("é".to_owned()), 1);
    assert_eq!(
        effect,
        ImeEffect {
            redraw: false,
            commit: Some("é".to_owned()),
        }
    );
    assert_eq!(
        composition.event(Ime::Commit(String::new()), 1).commit,
        None
    );
}

#[test]
fn disabling_the_input_method_drops_the_composition() {
    let mut composition = Composition::default();
    composition.event(preedit("ka", None), 1);
    assert!(composition.event(Ime::Disabled, 1).redraw);
    assert!(!composition.is_composing());
    assert_eq!(composition.event(Ime::Enabled, 1), ImeEffect::default());
}

#[test]
fn the_composition_is_dropped_when_the_target_changes() {
    let mut composition = Composition::default();
    composition.event(preedit("ka", None), 1);
    assert!(!composition.follow(&1));
    assert!(composition.is_composing());
    assert!(composition.follow(&2));
    assert!(!composition.is_composing());
    assert!(!composition.follow(&3));
}

#[test]
fn clearing_tells_whether_there_was_a_composition() {
    let mut composition = Composition::default();
    assert!(!composition.clear());
    composition.event(preedit("ka", None), 1);
    assert!(composition.clear());
    assert!(!composition.is_composing());
}

#[derive(Debug, Default)]
struct Fake {
    rich: bool,
    selection: bool,
    typed: Vec<Vec<u8>>,
    replaced: Vec<Vec<u8>>,
}

impl TextTarget for Fake {
    fn rich(&self, _: ModifiersState) -> bool {
        self.rich
    }
    fn replace_selection(&mut self, typed: &[u8]) -> bool {
        if !self.selection {
            return false;
        }
        self.replaced.push(typed.to_vec());
        true
    }
    fn type_bytes(&mut self, bytes: Vec<u8>) {
        self.typed.push(bytes);
    }
}

fn geometry() -> Geometry {
    Geometry {
        area: Rect::from_size(800, 600),
        cell: CellSize {
            width: 10.0,
            height: 20.0,
        },
        divider: DIVIDER_THICKNESS,
        title_bar: 0.0,
    }
}

#[test]
fn committed_text_is_typed_in_the_active_pane_only() {
    let mut workspace = Workspace::new();
    let first = workspace.allocate_id();
    workspace.new_tab(first, Fake::default());
    let second = workspace
        .split(Axis::Horizontal, geometry(), |_| Some(Fake::default()))
        .unwrap();

    commit_to_panes(&mut workspace, "漢字", ModifiersState::empty());

    assert_eq!(
        workspace.pane(second).unwrap().typed,
        vec!["漢字".as_bytes().to_vec()]
    );
    assert!(workspace.pane(first).unwrap().typed.is_empty());
}

#[test]
fn committed_text_is_broadcast_to_every_target() {
    let mut workspace = Workspace::new();
    let first = workspace.allocate_id();
    workspace.new_tab(first, Fake::default());
    let second = workspace
        .split(Axis::Horizontal, geometry(), |_| Some(Fake::default()))
        .unwrap();
    assert!(workspace.toggle_broadcast_all());

    commit_to_panes(&mut workspace, "é", ModifiersState::empty());

    for id in [first, second] {
        assert_eq!(
            workspace.pane(id).unwrap().typed,
            vec!["é".as_bytes().to_vec()],
            "{id:?}"
        );
    }
}

#[test]
fn at_the_prompt_committed_text_replaces_the_selection() {
    let mut workspace = Workspace::new();
    let id = workspace.allocate_id();
    workspace.new_tab(
        id,
        Fake {
            rich: true,
            selection: true,
            ..Fake::default()
        },
    );

    commit_to_panes(&mut workspace, "日本", ModifiersState::empty());

    let pane = workspace.pane(id).unwrap();
    assert_eq!(pane.replaced, vec!["日本".as_bytes().to_vec()]);
    assert!(pane.typed.is_empty());
}

#[test]
fn at_the_prompt_without_selection_committed_text_is_typed() {
    let mut workspace = Workspace::new();
    let id = workspace.allocate_id();
    workspace.new_tab(
        id,
        Fake {
            rich: true,
            ..Fake::default()
        },
    );

    commit_to_panes(&mut workspace, "日本", ModifiersState::empty());

    let pane = workspace.pane(id).unwrap();
    assert!(pane.replaced.is_empty());
    assert_eq!(pane.typed, vec!["日本".as_bytes().to_vec()]);
}

#[test]
fn outside_the_prompt_a_selection_is_not_replaced() {
    let mut workspace = Workspace::new();
    let id = workspace.allocate_id();
    workspace.new_tab(
        id,
        Fake {
            selection: true,
            ..Fake::default()
        },
    );

    commit_to_panes(&mut workspace, "a", ModifiersState::empty());

    let pane = workspace.pane(id).unwrap();
    assert!(pane.replaced.is_empty());
    assert_eq!(pane.typed, vec![b"a".to_vec()]);
}

#[test]
fn an_empty_commit_types_nothing() {
    let mut workspace = Workspace::new();
    let id = workspace.allocate_id();
    workspace.new_tab(id, Fake::default());
    commit_to_panes(&mut workspace, "", ModifiersState::empty());
    assert!(workspace.pane(id).unwrap().typed.is_empty());
}

/// The frame of a 10x3 terminal fed with `bytes`, with a block cursor.
fn frame_of(bytes: &str) -> Frame {
    use crate::theme::palette::Palette;
    use crate::timeline::testing::Session;
    let mut session = Session::sized(10, 3, 100);
    session.feed(bytes);
    let rows = crate::timeline::view::rows(&session.timeline, &session.term, 3);
    Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        &Palette::default(),
        true,
        true,
        &BlockSelection::default(),
    )
}

fn grid() -> GridLayout {
    GridLayout::new(
        Rect::from_size(400, 200),
        CellSize {
            width: 10.0,
            height: 20.0,
        },
        0.0,
    )
}

#[test]
fn cursor_area_is_the_cell_of_the_cursor() {
    let layout = grid();
    let area = CursorArea::of_cursor(&frame_of("ab\r\ncd"), &layout).unwrap();
    assert_eq!(
        area,
        CursorArea {
            x: layout.cell_x(2) as i32,
            y: layout.row_top(2) as i32,
            width: 10,
            height: 20,
        }
    );
}

#[test]
fn cursor_area_stays_at_the_start_of_the_composition() {
    let layout = grid();
    let mut frame = frame_of("ab");
    let before = CursorArea::of_cursor(&frame, &layout);
    frame.with_preedit(
        &Preedit {
            text: "xyz".to_owned(),
            cursor: Some((3, 3)),
        },
        true,
    );
    assert_eq!(CursorArea::of_cursor(&frame, &layout), before);
    assert_eq!(before.map(|area| area.x), Some(layout.cell_x(2) as i32));
}

#[test]
fn no_cursor_area_while_the_application_hides_the_cursor() {
    assert_eq!(
        CursorArea::of_cursor(&frame_of("ab\x1b[?25l"), &grid()),
        None
    );
}

#[test]
fn cursor_area_is_given_again_only_when_it_changes() {
    let area = CursorArea {
        x: 10,
        y: 20,
        width: 10,
        height: 20,
    };
    let mut last = None;
    assert!(area.replace(&mut last));
    assert!(!area.replace(&mut last));
    assert!(CursorArea { x: 20, ..area }.replace(&mut last));
    assert_eq!(last.map(|area| area.x), Some(20));
}

#[test]
fn cursor_area_of_a_rect_is_rounded_and_never_empty() {
    let area = CursorArea::of_rect(Rect {
        x: 10.4,
        y: 19.6,
        width: 0.4,
        height: 18.0,
    });
    assert_eq!(
        area,
        CursorArea {
            x: 10,
            y: 20,
            width: 1,
            height: 18,
        }
    );
}
