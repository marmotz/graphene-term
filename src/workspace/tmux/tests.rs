use super::*;
use crate::terminal::layout::CellSize;
use crate::workspace::DIVIDER_THICKNESS;

const CONTROL: PaneId = PaneId(0);

fn geometry() -> Geometry {
    Geometry {
        area: Rect {
            x: 5.0,
            y: 30.0,
            width: 805.0,
            height: 510.0,
        },
        cell: CellSize {
            width: 10.0,
            height: 20.0,
        },
        divider: DIVIDER_THICKNESS,
        title_bar: 30.0,
    }
}

fn pane(id: u32, x: u32, y: u32, width: u32, height: u32) -> Cell {
    Cell {
        x,
        y,
        width,
        height,
        content: Content::Pane(id),
    }
}

fn split(axis: Axis, cells: Vec<Cell>) -> Cell {
    let last = cells.last().unwrap();
    Cell {
        x: cells[0].x,
        y: cells[0].y,
        width: last.x + last.width - cells[0].x,
        height: last.y + last.height - cells[0].y,
        content: Content::Split { axis, cells },
    }
}

/// The pane showing the tmux pane `pane`.
fn id(pane: u32) -> PaneId {
    PaneId(u64::from(pane) + 100)
}

fn window(whole: &Cell, visible: &Cell) -> WindowLayout {
    WindowLayout::new(whole, visible, &|pane| Some(id(pane))).unwrap()
}

/// A control pane then a local one, each in a tab, the first shown.
fn workspace() -> Workspace<&'static str> {
    let mut ws = Workspace::new();
    for name in ["control", "local"] {
        let id = ws.allocate_id();
        ws.new_tab(id, name);
    }
    ws.select(0);
    ws
}

/// Opens the tab of a window of one pane, both numbered `number`.
fn insert(ws: &mut Workspace<&'static str>, number: u32) {
    let cell = pane(number, 0, 0, 80, 24);
    assert!(ws.insert_tmux_tab(
        (CONTROL, number),
        &format!("w{number}"),
        window(&cell, &cell),
        id(number),
        vec![(id(number), "tmux")],
    ));
}

fn titles(ws: &Workspace<&'static str>) -> Vec<String> {
    ws.tabs()
        .iter()
        .map(|tab| tab.custom_title.clone().unwrap_or("-".into()))
        .collect()
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn the_windows_of_a_session_follow_its_control_pane() {
    let mut ws = workspace();
    ws.select(1);
    insert(&mut ws, 1);
    insert(&mut ws, 2);
    assert_eq!(titles(&ws), ["-", "w1", "w2", "-"]);
    assert_eq!(ws.active_index(), 3, "the shown tab stays shown");
    assert!(ws.tabs()[1].is_tmux() && !ws.tabs()[3].is_tmux());
    assert_eq!(ws.tabs()[2].tmux_window(), Some((CONTROL, 2)));
    // After the last one, wherever it was moved.
    ws.move_tab(2, 3);
    insert(&mut ws, 3);
    assert_eq!(titles(&ws), ["-", "w1", "-", "w2", "w3"]);
    let cell = pane(9, 0, 0, 80, 24);
    assert!(!ws.insert_tmux_tab(
        (PaneId(99), 9),
        "",
        window(&cell, &cell),
        id(9),
        vec![(id(9), "tmux")]
    ));
    assert_eq!(ws.pane(id(9)), None);
}

#[test]
fn a_window_is_placed_on_the_cells_of_tmux_with_one_line_bars() {
    // 80 x 24: a pane on the left, two stacked on the right.
    let whole = split(
        Axis::Horizontal,
        vec![
            pane(1, 0, 0, 40, 24),
            split(
                Axis::Vertical,
                vec![pane(2, 41, 0, 39, 11), pane(3, 41, 12, 39, 12)],
            ),
        ],
    );
    let mut ws = workspace();
    ws.insert_tmux_tab((CONTROL, 1), "w", window(&whole, &whole), id(1), vec![]);
    let layout = ws.layout(1, geometry());
    assert_eq!(
        layout.panes,
        [
            (id(1), rect(5.0, 30.0, 400.0, 500.0)),
            (id(2), rect(415.0, 30.0, 390.0, 240.0)),
            // Its bar is the border line, right under the last line of the other.
            (id(3), rect(415.0, 270.0, 390.0, 260.0)),
        ]
    );
    assert_eq!(layout.title_bar, Some(20.0));
    let dividers: Vec<_> = layout.dividers.iter().map(|d| d.rect).collect();
    assert_eq!(
        dividers,
        [
            rect(409.0, 30.0, 1.0, 500.0),
            // On the top edge of the bar of the lower pane.
            rect(415.0, 270.0, 390.0, 1.0),
        ]
    );
    assert_eq!(ws.tabs()[1].tmux_size(id(3)), Some((39, 12)));
    assert_eq!(ws.tabs()[1].tmux_size(CONTROL), None);
    // The focus moves between them.
    ws.focus(id(3));
    assert_eq!(ws.neighbour(Direction::Left, geometry()), Some(id(1)));
    assert_eq!(ws.neighbour(Direction::Up, geometry()), Some(id(2)));
}

#[test]
fn a_window_larger_than_the_tab_is_cut() {
    let cell = split(
        Axis::Horizontal,
        vec![
            pane(1, 0, 0, 60, 90),
            pane(2, 61, 0, 60, 90),
            pane(3, 122, 0, 9, 90),
        ],
    );
    let layout = window(&cell, &cell).placement.layout(geometry());
    let area = geometry().area;
    for (_, rect) in layout.panes {
        assert!(rect.width >= 0.0 && rect.x + rect.width <= area.x + area.width);
        assert!(rect.height >= 0.0 && rect.y + rect.height <= area.y + area.height);
    }
}

#[test]
fn a_zoomed_window_shows_its_pane_alone() {
    let whole = split(
        Axis::Horizontal,
        vec![pane(1, 0, 0, 40, 24), pane(2, 41, 0, 39, 24)],
    );
    let zoomed = pane(2, 0, 0, 80, 24);
    let mut ws = workspace();
    ws.insert_tmux_tab(
        (CONTROL, 1),
        "w",
        window(&whole, &whole),
        id(1),
        vec![(id(1), "a"), (id(2), "b")],
    );
    ws.set_tmux_layout(1, window(&whole, &zoomed), Vec::new());
    ws.select(1);
    assert!(ws.tabs()[1].zoomed);
    assert_eq!(ws.active_pane_id(), Some(id(2)));
    assert!(ws.is_visible(id(2)) && !ws.is_visible(id(1)));
    assert_eq!(
        ws.layout(1, geometry()).panes,
        [(id(2), rect(5.0, 30.0, 800.0, 500.0))]
    );
    assert_eq!(ws.panes().count(), 4, "the hidden pane is kept");
    ws.set_tmux_layout(1, window(&whole, &whole), Vec::new());
    assert!(!ws.tabs()[1].zoomed);
}

#[test]
fn a_new_layout_adds_and_closes_panes() {
    let mut ws = workspace();
    insert(&mut ws, 1);
    ws.toggle_broadcast(id(1));
    let both = split(
        Axis::Vertical,
        vec![pane(1, 0, 0, 80, 12), pane(2, 0, 13, 80, 11)],
    );
    ws.set_tmux_layout(1, window(&both, &both), vec![(id(2), "new")]);
    assert_eq!(ws.tabs()[1].tree.leaves(), [id(1), id(2)]);
    assert_eq!(ws.tabs()[1].active, id(1));
    ws.activate_tmux_pane(id(2));
    assert_eq!(ws.tabs()[1].active, id(2));
    assert_eq!(ws.active_index(), 0);
    let one = pane(2, 0, 0, 80, 24);
    ws.set_tmux_layout(1, window(&one, &one), Vec::new());
    assert_eq!(ws.pane(id(1)), None);
    assert!(ws.tabs()[1].broadcast.is_empty());
    // A local tab has no tmux layout.
    ws.set_tmux_layout(2, window(&one, &one), Vec::new());
    assert_eq!(ws.tabs()[2].tree, Node::Leaf(PaneId(1)));
}

#[test]
fn closing_the_shown_window_goes_to_its_neighbour_then_to_the_control_pane() {
    let mut ws = workspace();
    for number in 1..=3 {
        insert(&mut ws, number);
    }
    ws.select(2);
    assert!(ws.remove_tmux_tab(CONTROL, 2));
    assert_eq!(ws.active_pane_id(), Some(id(3)));
    assert!(ws.remove_tmux_tab(CONTROL, 3));
    assert_eq!(ws.active_pane_id(), Some(id(1)));
    assert!(ws.remove_tmux_tab(CONTROL, 1));
    assert_eq!(ws.active_pane_id(), Some(CONTROL));
    assert!(!ws.remove_tmux_tab(CONTROL, 1));
    assert_eq!(ws.panes().count(), 2);
}

#[test]
fn the_end_of_a_session_closes_its_tabs_only() {
    let mut ws = workspace();
    insert(&mut ws, 1);
    insert(&mut ws, 2);
    ws.select(3);
    assert!(ws.remove_tmux_tabs(CONTROL));
    assert_eq!(titles(&ws), ["-", "-"]);
    assert_eq!(ws.active_index(), 1, "the shown tab stays shown");
    assert!(!ws.remove_tmux_tabs(CONTROL));
}

/// 80 x 24: 1 | (2 over 3) | 4.
fn three_columns() -> Cell {
    split(
        Axis::Horizontal,
        vec![
            pane(1, 0, 0, 20, 24),
            split(
                Axis::Vertical,
                vec![pane(2, 21, 0, 30, 11), pane(3, 21, 12, 30, 12)],
            ),
            pane(4, 52, 0, 28, 24),
        ],
    )
}

/// The workspace showing the window 1, laid out as `whole` and `visible`.
fn showing(whole: &Cell, visible: &Cell) -> Workspace<&'static str> {
    let mut ws = workspace();
    let panes: Vec<_> = whole.panes().iter().map(|(n, _)| (id(*n), "t")).collect();
    let layout = window(whole, visible);
    let first = panes[0].0;
    assert!(ws.insert_tmux_tab((CONTROL, 1), "w", layout, first, panes));
    ws.select(1);
    ws
}

fn size(pane: u32, axis: Axis, cells: u32) -> Option<PaneSize> {
    Some(PaneSize {
        pane: id(pane),
        axis,
        cells,
    })
}

#[test]
fn a_dragged_border_gives_the_size_of_the_pane_before_it() {
    let cell = three_columns();
    let ws = showing(&cell, &cell);
    let g = geometry();
    // The column 20 is 10 px wide from x = 205, the panes 2 and 3 are in its split.
    let first = ws.tmux_border_at(209.0, 300.0, g).unwrap();
    assert_eq!(first.axis, Axis::Horizontal);
    assert_eq!(
        first.dragged(209.0, 0.0, g),
        size(1, Axis::Horizontal, 20),
        "in place"
    );
    assert_eq!(first.dragged(259.0, 0.0, g), size(1, Axis::Horizontal, 25));
    // A cell stays on each side.
    assert_eq!(first.dragged(-90.0, 0.0, g), size(1, Axis::Horizontal, 1));
    assert_eq!(first.dragged(9e9, 0.0, g), size(1, Axis::Horizontal, 49));
    let second = ws.tmux_border_at(519.0, 300.0, g).unwrap();
    assert_eq!(second.dragged(519.0, 0.0, g), size(2, Axis::Horizontal, 30));
    // The line under 11 lines and the bar of the first one: 30 + 12 * 20.
    let lines = ws.tmux_border_at(300.0, 271.0, g).unwrap();
    assert_eq!(lines.axis, Axis::Vertical);
    assert_eq!(lines.dragged(0.0, 271.0, g), size(2, Axis::Vertical, 11));
    assert_eq!(lines.dragged(0.0, 329.0, g), size(2, Axis::Vertical, 14));
    // The title of the bar is still there to drag the pane.
    assert_eq!(ws.tmux_border_at(300.0, 281.0, g), None);
    let mut ws = ws;
    ws.select(0);
    assert_eq!(ws.tmux_border_at(209.0, 300.0, g), None);
}

#[test]
fn a_border_no_pane_ends_at_moves_by_the_last_one() {
    // Each line of the first column is itself split in columns.
    let row = |ids: [u32; 2], y| {
        split(
            Axis::Horizontal,
            vec![pane(ids[0], 0, y, 20, 11), pane(ids[1], 21, y, 20, 11)],
        )
    };
    let rows = || split(Axis::Vertical, vec![row([1, 2], 0), row([3, 4], 12)]);
    let cell = split(Axis::Horizontal, vec![rows(), pane(5, 42, 0, 38, 23)]);
    let g = geometry();
    let ws = showing(&cell, &cell);
    let border = ws.tmux_border_at(419.0, 100.0, g).unwrap();
    assert_eq!(border.dragged(419.0, 0.0, g), size(5, Axis::Horizontal, 38));
    assert_eq!(border.dragged(399.0, 0.0, g), size(5, Axis::Horizontal, 40));
    // tmux gives the last pane the border before it, not this one.
    let cell = split(
        Axis::Horizontal,
        vec![rows(), pane(5, 42, 0, 18, 23), pane(6, 61, 0, 19, 23)],
    );
    let ws = showing(&cell, &cell);
    let border = ws.tmux_border_at(419.0, 100.0, g).unwrap();
    assert_eq!(border.dragged(399.0, 0.0, g), None);
}

#[test]
fn the_keyboard_moves_the_border_on_the_side_it_points_to() {
    let cell = three_columns();
    let mut ws = showing(&cell, &cell);
    let resized = |ws: &mut Workspace<_>, pane, direction| {
        ws.focus(id(pane));
        let size = ws.tmux_resize(direction, 2);
        assert_eq!(
            ws.can_resize_active(direction, 2, geometry()),
            size.is_some()
        );
        size
    };
    let across = Axis::Horizontal;
    assert_eq!(resized(&mut ws, 1, Direction::Right), size(1, across, 22));
    // On the edge of the window, the other border moves.
    assert_eq!(resized(&mut ws, 1, Direction::Left), size(1, across, 18));
    assert_eq!(resized(&mut ws, 4, Direction::Right), size(2, across, 32));
    assert_eq!(resized(&mut ws, 3, Direction::Right), size(2, across, 32));
    assert_eq!(resized(&mut ws, 3, Direction::Left), size(1, across, 18));
    let down = size(2, Axis::Vertical, 13);
    assert_eq!(resized(&mut ws, 3, Direction::Down), down);
    assert_eq!(resized(&mut ws, 1, Direction::Down), None);
    // A border that cannot go further.
    let narrow = split(
        Axis::Horizontal,
        vec![pane(1, 0, 0, 1, 24), pane(2, 2, 0, 78, 24)],
    );
    let mut ws = showing(&narrow, &narrow);
    assert_eq!(resized(&mut ws, 1, Direction::Left), None);
    // Nothing moves while a pane is zoomed.
    let cell = three_columns();
    let mut ws = showing(&cell, &pane(1, 0, 0, 80, 24));
    assert_eq!(resized(&mut ws, 1, Direction::Right), None);
}

#[test]
fn tmux_splits_a_pane_of_three_cells() {
    let cell = split(
        Axis::Horizontal,
        vec![pane(1, 0, 0, 2, 24), pane(2, 3, 0, 77, 24)],
    );
    // The room is the one without the zoom.
    for visible in [&cell, &pane(1, 0, 0, 80, 24)] {
        let ws = showing(&cell, visible);
        assert!(!ws.can_split(Axis::Horizontal, geometry()));
        assert!(ws.can_split(Axis::Vertical, geometry()));
    }
}

#[test]
fn a_pane_of_tmux_only_moves_inside_its_session() {
    let cell = three_columns();
    let mut ws = showing(&cell, &cell);
    insert(&mut ws, 9);
    // The session of the second local pane.
    let other = pane(50, 0, 0, 80, 24);
    let panes = vec![(id(50), "t")];
    ws.insert_tmux_tab((PaneId(1), 1), "", window(&other, &other), id(50), panes);
    let g = geometry();
    let tab = |ws: &Workspace<_>, pane| DropTarget::Tab(ws.tab_of(pane).unwrap());
    let center = |pane| DropTarget::Center { pane };
    let left = Direction::Left;
    for inside in [
        center(id(2)),
        center(id(9)),
        tab(&ws, id(9)),
        DropTarget::NewTab,
    ] {
        assert!(ws.can_drop(id(1), inside), "{inside:?}");
    }
    assert!(ws.can_move_pane(id(1), id(2), left, g));
    assert!(ws.can_move_pane(id(1), id(9), left, g));
    assert!(!ws.can_move_pane(id(1), id(1), left, g));
    for (moved, target) in [
        (id(1), id(50)),
        (id(1), CONTROL),
        (id(1), PaneId(1)),
        (PaneId(1), id(1)),
        (CONTROL, id(1)),
    ] {
        assert!(!ws.can_move_pane(moved, target, left, g), "{moved:?}");
        assert!(!ws.can_drop(moved, center(target)));
        assert!(!ws.can_drop(moved, tab(&ws, target)));
        let side = left;
        let edge = DropTarget::Edge { pane: target, side };
        assert!(!ws.can_drop(moved, edge));
    }
    // No room beside a pane of two columns.
    let cell = split(
        Axis::Horizontal,
        vec![pane(1, 0, 0, 2, 24), pane(2, 3, 0, 77, 24)],
    );
    let ws = showing(&cell, &cell);
    assert!(!ws.can_move_pane(id(2), id(1), left, g));
    assert!(ws.can_move_pane(id(2), id(1), Direction::Up, g));
}

#[test]
fn a_pane_dropped_on_a_tab_goes_on_the_longer_side_with_room() {
    let place = |cell: &Cell| {
        let ws = showing(cell, cell);
        ws.tmux_place_in(1, geometry())
    };
    // 80 columns of 10 px, 24 lines of 20 px.
    let wide = pane(1, 0, 0, 80, 24);
    assert_eq!(place(&wide), Some((id(1), Direction::Right)));
    assert_eq!(
        place(&pane(1, 0, 0, 40, 24)),
        Some((id(1), Direction::Down))
    );
    assert_eq!(place(&pane(1, 0, 0, 2, 3)), Some((id(1), Direction::Down)));
    assert_eq!(place(&pane(1, 0, 0, 3, 2)), Some((id(1), Direction::Right)));
    assert_eq!(place(&pane(1, 0, 0, 2, 2)), None);
    assert_eq!(workspace().tmux_place_in(1, geometry()), None);
}

#[test]
fn a_window_of_one_pane_is_moved_last_as_its_tab() {
    let mut ws = workspace();
    insert(&mut ws, 1);
    assert!(ws.move_pane_to_new_tab(id(1)));
    assert_eq!(titles(&ws), ["-", "-", "w1"]);
    assert_eq!(ws.active_index(), 2);
    assert_eq!(ws.tabs()[2].tmux_window(), Some((CONTROL, 1)));
}

#[test]
fn graphene_does_not_change_the_tabs_of_tmux() {
    let whole = split(
        Axis::Horizontal,
        vec![pane(1, 0, 0, 40, 24), pane(2, 41, 0, 39, 24)],
    );
    let mut ws = workspace();
    ws.insert_tmux_tab(
        (CONTROL, 1),
        "w",
        window(&whole, &whole),
        id(1),
        vec![(id(1), "a"), (id(2), "b")],
    );
    ws.select(1);
    let before = ws.tabs().to_vec();
    let g = geometry();
    let local = PaneId(1);
    assert_eq!(ws.split(Axis::Horizontal, g, |_| panic!("spawned")), None);
    assert!(!ws.resize_active(Direction::Right, 2, g));
    assert!(!ws.set_divider(&[], 100.0, g));
    assert!(!ws.equalise());
    assert!(!ws.toggle_zoom());
    assert!(!ws.rename_tab(1, "mine"));
    assert!(!ws.detach(id(1)));
    assert!(!ws.move_pane(id(1), local, Direction::Left, g));
    assert!(!ws.move_pane(local, id(1), Direction::Left, g));
    assert!(!ws.move_pane(id(1), id(2), Direction::Right, g));
    assert!(!ws.swap_panes(id(1), id(2)));
    assert!(!ws.swap_panes(local, id(1)));
    assert!(!ws.move_pane_to_tab(local, 1, g));
    assert!(!ws.move_pane_to_tab(id(1), 2, g));
    assert!(!ws.move_pane_to_new_tab(id(1)));
    assert_eq!(ws.tabs(), before);
    assert_eq!(ws.active_index(), 1);
    assert!(!ws.can_drop(local, DropTarget::Tab(1)));
    assert!(!ws.can_drop(local, DropTarget::Center { pane: id(1) }));
    assert!(ws.can_drop(local, DropTarget::Center { pane: CONTROL }));
}

#[test]
fn a_pane_opened_beside_one_of_tmux_gets_its_own_tab() {
    let mut ws = workspace();
    insert(&mut ws, 1);
    let opened = ws
        .open_beside(id(1), geometry(), |_| Some("editor"))
        .unwrap();
    assert_eq!(ws.tabs().len(), 4);
    assert_eq!(ws.active_pane_id(), Some(opened));
    assert!(!ws.active_tab().unwrap().is_tmux());
}

#[test]
fn the_client_size_keeps_a_line_for_the_bars() {
    assert_eq!(client_size(geometry()), Some((80, 24)));
    let area = |width, height| Geometry {
        area: rect(0.0, 0.0, width, height),
        ..geometry()
    };
    assert_eq!(client_size(area(9.0, 500.0)), None);
    assert_eq!(client_size(area(500.0, 39.0)), None);
    assert_eq!(client_size(area(10.0, 40.0)), Some((1, 1)));
}
