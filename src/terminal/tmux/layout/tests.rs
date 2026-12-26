use super::testing::layout as summed;
use super::*;
use crate::terminal::layout::{CellSize, Rect};
use crate::workspace::tree::Geometry;

fn pane(id: u32, x: u32, y: u32, width: u32, height: u32) -> Cell {
    Cell {
        x,
        y,
        width,
        height,
        content: Content::Pane(id),
    }
}

fn some_id(pane: u32) -> Option<PaneId> {
    Some(PaneId(u64::from(pane) + 100))
}

/// Three columns, the middle one cut in three lines.
const NESTED: &str =
    "160x48,0,0{53x48,0,0,1,53x48,54,0[53x24,54,0,2,53x11,54,25,3,53x11,54,37,4],52x48,108,0,5}";

#[test]
fn reads_the_layout_of_the_tmux_manual() {
    // `list-windows` example of tmux(1).
    assert_eq!(
        parse("bb62,159x48,0,0{79x48,0,0,79x48,80,0}"),
        Err(LayoutError::Syntax),
        "the manual leaves the pane identifiers out"
    );
    assert_eq!(parse("b25f,80x24,0,0,2"), Ok(pane(2, 0, 0, 80, 24)));
}

#[test]
fn reads_nested_splits() {
    let root = parse(&summed(NESTED)).unwrap();
    assert_eq!((root.width, root.height), (160, 48));
    let Content::Split { axis, cells } = &root.content else {
        panic!("{root:?}");
    };
    assert_eq!((*axis, cells.len()), (Axis::Horizontal, 3));
    assert!(matches!(
        &cells[1].content,
        Content::Split { axis: Axis::Vertical, cells } if cells.len() == 3
    ));
    let panes = root.panes();
    assert_eq!(
        panes.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5]
    );
    assert_eq!(panes[2].1, &pane(3, 54, 25, 53, 11));
}

#[test]
fn refuses_a_wrong_checksum() {
    assert_eq!(parse("b25e,80x24,0,0,2"), Err(LayoutError::Checksum));
    assert_eq!(parse("b25f,80x25,0,0,2"), Err(LayoutError::Checksum));
}

#[test]
fn refuses_a_broken_layout() {
    for cells in [
        "",
        "80x24",
        "80x24,0,0",
        "80x24,0,0,",
        "80x24,0,0,1 ",
        "80x24,0,0{}",
        "80x24,0,0{80x24,0,0,1]",
        "80x24,0,0{80x24,0,0,1",
        "80x24,0,0,99999999999",
        "-1x24,0,0,1",
    ] {
        assert_eq!(parse(&summed(cells)), Err(LayoutError::Syntax), "{cells}");
    }
    assert_eq!(parse("b25f"), Err(LayoutError::Syntax));
    assert_eq!(parse("zz,80x24,0,0,2"), Err(LayoutError::Syntax));
}

#[test]
fn refuses_a_pane_present_twice() {
    assert_eq!(
        parse(&summed("81x24,0,0{40x24,0,0,1,40x24,41,0,1}")),
        Err(LayoutError::DuplicatePane)
    );
}

#[test]
fn refuses_a_layout_too_deep() {
    let cells = "1x1,0,0{".repeat(MAX_CELLS + 1);
    assert_eq!(parse(&summed(&cells)), Err(LayoutError::TooManyCells));
}

#[test]
fn nests_the_first_cells_of_a_split() {
    let root = parse(&summed("32x9,0,0{10x9,0,0,1,10x9,11,0,2,10x9,22,0,3}")).unwrap();
    let leaf = |id| Box::new(Node::Leaf(PaneId(id)));
    assert_eq!(
        root.to_node(&some_id),
        Some(Node::Split {
            axis: Axis::Horizontal,
            ratio: 21.0 / 31.0,
            first: Box::new(Node::Split {
                axis: Axis::Horizontal,
                ratio: 0.5,
                first: leaf(101),
                second: leaf(102),
            }),
            second: leaf(103),
        })
    );
}

#[test]
fn the_tree_gives_back_the_cells_of_tmux() {
    let root = parse(&summed(NESTED)).unwrap();
    let node = root.to_node(&some_id).unwrap();
    // One pixel per cell, and a divider as thick as the border of tmux.
    let layout = node.layout(Geometry {
        area: Rect {
            x: 0.0,
            y: 0.0,
            width: 160.0,
            height: 48.0,
        },
        cell: CellSize {
            width: 1.0,
            height: 1.0,
        },
        divider: 1.0,
        title_bar: 0.0,
    });
    let expected: Vec<(PaneId, Rect)> = root
        .panes()
        .into_iter()
        .map(|(pane, cell)| {
            let rect = Rect {
                x: cell.x as f32,
                y: cell.y as f32,
                width: cell.width as f32,
                height: cell.height as f32,
            };
            (PaneId(u64::from(pane) + 100), rect)
        })
        .collect();
    assert_eq!(layout.panes, expected);
}

#[test]
fn a_pane_not_shown_gives_no_tree() {
    let root = parse(&summed("21x9,0,0{10x9,0,0,1,10x9,11,0,2}")).unwrap();
    assert_eq!(root.to_node(&|pane| (pane == 1).then_some(PaneId(1))), None);
}
