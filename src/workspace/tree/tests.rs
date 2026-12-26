use super::*;

const CELL: CellSize = CellSize {
    width: 10.0,
    height: 20.0,
};

fn id(n: u64) -> PaneId {
    PaneId(n)
}

fn geometry(width: f32, height: f32) -> Geometry {
    Geometry {
        area: Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        cell: CELL,
        divider: 1.0,
        title_bar: 0.0,
    }
}

fn rect(layout: &Layout, n: u64) -> Rect {
    layout.rect_of(id(n)).expect("pane in layout")
}

/// Pane 1 on the left, the full height; panes 2 (above) and 3 (below) on the right.
fn l_shape(g: Geometry) -> Node {
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), g));
    assert!(tree.split(id(2), Axis::Vertical, id(3), g));
    tree
}

#[test]
fn split_replaces_the_leaf_and_keeps_the_others() {
    let g = geometry(1001.0, 601.0);
    let tree = l_shape(g);
    assert_eq!(tree.leaves(), vec![id(1), id(2), id(3)]);
    assert_eq!(
        tree,
        Node::Split {
            axis: Axis::Horizontal,
            ratio: 0.5,
            first: Box::new(Node::Leaf(id(1))),
            second: Box::new(Node::Split {
                axis: Axis::Vertical,
                ratio: 0.5,
                first: Box::new(Node::Leaf(id(2))),
                second: Box::new(Node::Leaf(id(3))),
            }),
        }
    );
}

#[test]
fn insert_puts_the_moved_pane_on_the_given_side() {
    let g = geometry(1001.0, 601.0);
    let leaf = |n| Box::new(Node::Leaf(id(n)));
    let cases = [
        (Direction::Left, Axis::Horizontal, leaf(2), leaf(1)),
        (Direction::Right, Axis::Horizontal, leaf(1), leaf(2)),
        (Direction::Up, Axis::Vertical, leaf(2), leaf(1)),
        (Direction::Down, Axis::Vertical, leaf(1), leaf(2)),
    ];
    for (side, axis, first, second) in cases {
        let mut tree = Node::Leaf(id(1));
        assert!(tree.insert(id(1), side, id(2), g), "{side:?}");
        assert_eq!(
            tree,
            Node::Split {
                axis,
                ratio: 0.5,
                first,
                second,
            },
            "{side:?}"
        );
    }
}

#[test]
fn insert_into_a_nested_pane_keeps_the_others() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    assert!(tree.insert(id(3), Direction::Left, id(4), g));
    assert_eq!(tree.leaves(), vec![id(1), id(2), id(4), id(3)]);
}

#[test]
fn insert_is_refused_when_too_small_or_missing() {
    // 15 columns: two halves of 7 are under the minimum of 10.
    let g = geometry(151.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.insert(id(1), Direction::Left, id(2), g));
    assert_eq!(tree, Node::Leaf(id(1)));
    assert!(!tree.insert(id(9), Direction::Down, id(2), g));
    assert_eq!(tree, Node::Leaf(id(1)));
}

#[test]
fn replace_swaps_a_leaf_for_another_pane() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    let before = tree.clone();
    assert!(tree.replace(id(2), id(7)));
    assert_eq!(tree.leaves(), vec![id(1), id(7), id(3)]);
    assert!(tree.replace(id(7), id(2)));
    assert_eq!(tree, before);
    assert!(!tree.replace(id(9), id(8)));
    assert_eq!(tree, before);
}

#[test]
fn swap_exchanges_two_panes_and_keeps_the_ratios() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    assert!(tree.set_divider(&[], 300.0, g));
    let ratio = |tree: &Node| match tree {
        Node::Split { ratio, .. } => *ratio,
        Node::Leaf(_) => panic!("split expected"),
    };
    let before = ratio(&tree);
    assert!(tree.swap(id(1), id(3)));
    assert_eq!(tree.leaves(), vec![id(3), id(2), id(1)]);
    assert_eq!(ratio(&tree), before);
}

#[test]
fn swap_is_refused_for_a_missing_or_the_same_pane() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    let before = tree.clone();
    assert!(!tree.swap(id(1), id(9)));
    assert!(!tree.swap(id(9), id(1)));
    assert!(!tree.swap(id(2), id(2)));
    assert_eq!(tree, before);
}

#[test]
fn a_split_gives_the_new_pane_its_share() {
    let g = geometry(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split_at(id(1), Axis::Horizontal, id(2), 0.25, g));
    let layout = tree.layout(g);
    let width = |pane| {
        let (_, rect) = layout.panes.iter().find(|(id, _)| *id == pane).unwrap();
        rect.width
    };
    assert_eq!((width(id(1)), width(id(2))), (750.0, 250.0));
    // Refused when that share is too small, though a half would fit.
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.split_at(id(1), Axis::Horizontal, id(2), 0.05, g));
    assert_eq!(tree, Node::Leaf(id(1)));
}

#[test]
fn split_of_a_missing_pane_is_refused() {
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.split(id(9), Axis::Horizontal, id(2), geometry(1001.0, 601.0)));
    assert_eq!(tree, Node::Leaf(id(1)));
}

#[test]
fn remove_puts_the_sibling_in_place_of_the_parent() {
    let mut tree = l_shape(geometry(1001.0, 601.0));
    assert!(tree.remove(id(2)));
    assert_eq!(tree.leaves(), vec![id(1), id(3)]);
    assert!(matches!(
        &tree,
        Node::Split { axis: Axis::Horizontal, first, second, .. }
            if **first == Node::Leaf(id(1)) && **second == Node::Leaf(id(3))
    ));
    assert!(tree.remove(id(1)));
    assert_eq!(tree, Node::Leaf(id(3)));
}

#[test]
fn remove_of_the_only_or_a_missing_pane_is_refused() {
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.remove(id(1)));
    assert!(!tree.remove(id(2)));
    assert_eq!(tree, Node::Leaf(id(1)));
}

#[test]
fn split_is_refused_under_the_minimum_size() {
    // 201 px: 200 px left once the divider is out, two halves of 10 columns.
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), geometry(201.0, 601.0)));
    // 200 px: one half would be 99 px, under 10 columns.
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.split(id(1), Axis::Horizontal, id(2), geometry(200.0, 601.0)));
    assert_eq!(tree, Node::Leaf(id(1)));
    // 121 px high: two halves of 3 lines; 120 px is too short.
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Vertical, id(2), geometry(1001.0, 121.0)));
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.split(id(1), Axis::Vertical, id(2), geometry(1001.0, 120.0)));
}

#[test]
fn title_bar_raises_the_minimum_height_only() {
    let with_bar = |width, height| Geometry {
        title_bar: 20.0,
        ..geometry(width, height)
    };
    // 3 lines and a 20 px bar: 80 px a pane. 161 px high gives two halves of 80 px.
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Vertical, id(2), with_bar(1001.0, 161.0)));
    // 121 px was enough without the bar, not with it.
    let mut tree = Node::Leaf(id(1));
    assert!(!tree.split(id(1), Axis::Vertical, id(2), with_bar(1001.0, 121.0)));
    assert_eq!(tree, Node::Leaf(id(1)));
    // The width minimum ignores the bar.
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), with_bar(201.0, 601.0)));
    // A resize stops at 3 lines plus the bar.
    let g = with_bar(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Vertical, id(2), g));
    assert!(tree.resize(id(2), Direction::Up, 1000, g));
    assert_eq!(rect(&tree.layout(g), 1).height, 80.0);
}

#[test]
fn single_pane_fills_the_area_without_divider() {
    let g = geometry(1001.0, 601.0);
    let layout = Node::Leaf(id(1)).layout(g);
    assert_eq!(layout.panes, vec![(id(1), g.area)]);
    assert!(layout.dividers.is_empty());
}

#[test]
fn layout_fills_the_area_exactly() {
    let mut g = geometry(1001.0, 601.0);
    g.area.x = 5.0;
    g.area.y = 7.0;
    let layout = l_shape(g).layout(g);
    let (left, top, bottom) = (rect(&layout, 1), rect(&layout, 2), rect(&layout, 3));

    assert_eq!((left.x, left.y, left.height), (5.0, 7.0, 601.0));
    assert_eq!(left.width + 1.0 + top.width, 1001.0);
    assert_eq!(top.x, left.x + left.width + 1.0);
    assert_eq!(top.x + top.width, 5.0 + 1001.0);
    assert_eq!(bottom.x, top.x);
    assert_eq!(bottom.width, top.width);
    assert_eq!(top.y, 7.0);
    assert_eq!(top.height + 1.0 + bottom.height, 601.0);
    assert_eq!(bottom.y + bottom.height, 7.0 + 601.0);

    assert_eq!(layout.dividers.len(), 2);
    let root = &layout.dividers[0];
    assert_eq!(root.node_path, Vec::<Branch>::new());
    assert_eq!(root.axis, Axis::Horizontal);
    assert_eq!(
        root.rect,
        Rect {
            x: left.x + left.width,
            y: 7.0,
            width: 1.0,
            height: 601.0
        }
    );
    let inner = &layout.dividers[1];
    assert_eq!(inner.node_path, vec![Branch::Second]);
    assert_eq!(inner.axis, Axis::Vertical);
    assert_eq!(
        inner.rect,
        Rect {
            x: top.x,
            y: top.y + top.height,
            width: top.width,
            height: 1.0
        }
    );
}

#[test]
fn layout_rounds_split_positions_to_whole_cells() {
    let g = geometry(1001.0, 601.0);
    let tree = Node::Split {
        axis: Axis::Horizontal,
        ratio: 0.333,
        first: Box::new(Node::Leaf(id(1))),
        second: Box::new(Node::Leaf(id(2))),
    };
    let layout = tree.layout(g);
    // 1000 px * 0.333 = 333 px, rounded to 33 cells.
    assert_eq!(rect(&layout, 1).width, 330.0);
    assert_eq!(rect(&layout, 2).width, 670.0);
}

#[test]
fn divider_hit_area_spreads_three_pixels_each_side() {
    let g = geometry(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), g));
    let layout = tree.layout(g);
    let divider = &layout.dividers[0];
    assert_eq!(divider.rect.x, 500.0);
    assert!(divider.hit(497.0, 10.0));
    assert!(divider.hit(503.9, 10.0));
    assert!(!divider.hit(496.9, 10.0));
    assert!(!divider.hit(504.0, 10.0));
    assert!(layout.divider_at(502.0, 10.0).is_some());
    assert_eq!(layout.pane_at(502.0, 10.0), Some(id(2)));
}

#[test]
fn neighbour_in_the_four_directions_on_an_l_shape() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    // Pane 3 taller than pane 2, so it overlaps pane 1 the most.
    assert!(tree.set_divider(&[Branch::Second], 180.0, g));
    let layout = tree.layout(g);
    assert_eq!(rect(&layout, 2).height, 180.0);

    assert_eq!(neighbour(id(1), Direction::Right, &layout), Some(id(3)));
    assert_eq!(neighbour(id(2), Direction::Left, &layout), Some(id(1)));
    assert_eq!(neighbour(id(3), Direction::Left, &layout), Some(id(1)));
    assert_eq!(neighbour(id(2), Direction::Down, &layout), Some(id(3)));
    assert_eq!(neighbour(id(3), Direction::Up, &layout), Some(id(2)));
    assert_eq!(neighbour(id(1), Direction::Left, &layout), None);
    assert_eq!(neighbour(id(1), Direction::Up, &layout), None);
    assert_eq!(neighbour(id(2), Direction::Right, &layout), None);
    assert_eq!(neighbour(id(3), Direction::Down, &layout), None);
}

#[test]
fn neighbour_tie_goes_to_the_pane_on_the_centre_line() {
    let square = |x, y, height| Rect {
        x,
        y,
        width: 100.0,
        height,
    };
    let layout = Layout {
        panes: vec![
            (id(1), square(0.0, 0.0, 100.0)),
            (id(2), square(101.0, 0.0, 50.0)),
            (id(3), square(101.0, 50.0, 50.0)),
        ],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    // Both overlap pane 1 by 50 px; its centre line (y = 50) is in pane 3.
    assert_eq!(neighbour(id(1), Direction::Right, &layout), Some(id(3)));
}

#[test]
fn resize_moves_the_nearest_ancestor_on_its_axis() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    // Pane 3 is below pane 2: the nearest split facing left is the root.
    assert!(tree.resize(id(3), Direction::Left, 2, g));
    assert_eq!(rect(&tree.layout(g), 1).width, 480.0);
    // Pane 2 grows down: the inner vertical split.
    assert!(tree.resize(id(2), Direction::Down, 1, g));
    let layout = tree.layout(g);
    assert_eq!(rect(&layout, 2).height, 320.0);
    assert_eq!(rect(&layout, 1).width, 480.0);
    // Pane 1 has no split on its left, so its opposite edge moves left instead.
    assert!(tree.resize(id(1), Direction::Left, 1, g));
    assert_eq!(rect(&tree.layout(g), 1).width, 470.0);
    assert!(!tree.resize(id(1), Direction::Up, 1, g));
}

#[test]
fn resize_uses_the_opposite_edge_at_the_window_boundary() {
    let g = geometry(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), g));
    let before = tree.layout(g);
    let first_width = rect(&before, 1).width;
    let second_width = rect(&before, 2).width;

    // The outside edge cannot move; the divider at the other edge moves in the
    // requested direction, shrinking the active pane.
    assert!(tree.resize(id(1), Direction::Left, 2, g));
    let after = tree.layout(g);
    assert_eq!(rect(&after, 1).width, first_width - 20.0);
    assert_eq!(rect(&after, 2).width, second_width + 20.0);

    assert!(tree.resize(id(2), Direction::Right, 2, g));
    let after = tree.layout(g);
    assert_eq!(rect(&after, 1).width, first_width);
    assert_eq!(rect(&after, 2).width, second_width);
}

#[test]
fn resize_uses_the_opposite_edge_at_the_top_and_bottom_boundaries() {
    let g = geometry(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Vertical, id(2), g));
    let before = tree.layout(g);
    let first_height = rect(&before, 1).height;
    let second_height = rect(&before, 2).height;

    assert!(tree.resize(id(1), Direction::Up, 2, g));
    let after = tree.layout(g);
    assert_eq!(rect(&after, 1).height, first_height - 40.0);
    assert_eq!(rect(&after, 2).height, second_height + 40.0);

    assert!(tree.resize(id(2), Direction::Down, 2, g));
    let after = tree.layout(g);
    assert_eq!(rect(&after, 1).height, first_height);
    assert_eq!(rect(&after, 2).height, second_height);
}

#[test]
fn resize_central_pane_keeps_using_its_nearest_divider_on_each_side() {
    let g = geometry(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), g));
    assert!(tree.split(id(2), Axis::Horizontal, id(3), g));
    let before = tree.layout(g);
    let root_divider = before.dividers[0].rect.x;

    assert!(tree.resize(id(2), Direction::Left, 2, g));
    let after_left = tree.layout(g);
    assert_eq!(after_left.dividers[0].rect.x, root_divider - 20.0);

    assert!(tree.resize(id(2), Direction::Right, 2, g));
    let after_right = tree.layout(g);
    assert_eq!(
        after_right.dividers[1].rect.x,
        after_left.dividers[1].rect.x + 20.0
    );
}

#[test]
fn resize_clamps_to_the_minimum_sizes() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    assert!(tree.resize(id(1), Direction::Right, 1000, g));
    let layout = tree.layout(g);
    assert_eq!(rect(&layout, 2).width, 100.0);
    assert_eq!(rect(&layout, 1).width, 900.0);
    assert!(!tree.resize(id(1), Direction::Right, 1, g));
    assert!(tree.resize(id(3), Direction::Left, 1000, g));
    assert_eq!(rect(&tree.layout(g), 1).width, 100.0);
    assert!(tree.resize(id(3), Direction::Up, 1000, g));
    assert_eq!(rect(&tree.layout(g), 2).height, 60.0);
}

#[test]
fn set_divider_rounds_and_clamps() {
    let g = geometry(1001.0, 601.0);
    let mut tree = l_shape(g);
    assert!(tree.set_divider(&[], 304.0, g));
    assert_eq!(rect(&tree.layout(g), 1).width, 300.0);
    assert!(tree.set_divider(&[], 5.0, g));
    assert_eq!(rect(&tree.layout(g), 1).width, 100.0);
    assert!(!tree.set_divider(&[Branch::First], 5.0, g));
}

#[test]
fn equalise_gives_three_columns_the_same_width() {
    // 992 px: 991 px left at the root, 330 + 1 + 661, then 330 + 1 + 330.
    let g = geometry(992.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), g));
    assert!(tree.split(id(2), Axis::Horizontal, id(3), g));
    let before = tree.layout(g);
    assert_ne!(rect(&before, 1).width, rect(&before, 2).width);
    tree.equalise();
    let layout = tree.layout(g);
    assert_eq!(rect(&layout, 1).width, 330.0);
    assert_eq!(rect(&layout, 2).width, 330.0);
    assert_eq!(rect(&layout, 3).width, 330.0);
}

#[test]
fn equalise_counts_columns_of_a_stacked_child() {
    // Pane 1 | (panes 2 | 3 above pane 4): the right child spans two columns.
    let g = geometry(1001.0, 601.0);
    let mut tree = Node::Leaf(id(1));
    assert!(tree.split(id(1), Axis::Horizontal, id(2), g));
    assert!(tree.split(id(2), Axis::Vertical, id(4), g));
    assert!(tree.split(id(2), Axis::Horizontal, id(3), g));
    tree.equalise();
    let Node::Split { ratio, .. } = tree else {
        panic!("root is a split");
    };
    assert!((ratio - 1.0 / 3.0).abs() < 1e-6);
}

#[test]
fn next_and_previous_wrap() {
    let tree = l_shape(geometry(1001.0, 601.0));
    assert_eq!(tree.next(id(1)), Some(id(2)));
    assert_eq!(tree.next(id(3)), Some(id(1)));
    assert_eq!(tree.previous(id(1)), Some(id(3)));
    assert_eq!(tree.previous(id(2)), Some(id(1)));
    assert_eq!(tree.next(id(9)), None);
    let single = Node::Leaf(id(1));
    assert_eq!(single.next(id(1)), Some(id(1)));
    assert_eq!(single.previous(id(1)), Some(id(1)));
}
