use super::*;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::state::history::Fingerprint;
use crate::terminal::layout::CellSize;
use crate::theme::tab_color::NamedTabColor;

#[test]
fn a_remote_title_names_the_host_and_its_directory() {
    let title = |cwd| remote_title("me@prod", cwd, "/home/me");
    assert_eq!(title("/home/me"), "me@prod:~");
    assert_eq!(title("/home/me/src"), "me@prod:~/src");
    assert_eq!(title("/etc"), "me@prod:/etc");
    assert_eq!(title(""), "me@prod");
}

/// Opens a pane beside the active one of a single pane workspace in an area of
/// `width` by `height`, giving the workspace and the new pane.
fn open_in(width: u32, height: u32) -> (Workspace<Fake>, PaneId) {
    let geometry = Geometry {
        area: Rect::from_size(width, height),
        ..geometry()
    };
    let mut ws = workspace(&[1]);
    let target = ws.active_pane_id().unwrap();
    let id = ws
        .open_beside(target, geometry, |_| Some(Fake::default()))
        .unwrap();
    (ws, id)
}

fn split_axis(ws: &Workspace<Fake>) -> Option<Axis> {
    match ws.tabs()[0].tree {
        Node::Split { axis, .. } => Some(axis),
        Node::Leaf(_) => None,
    }
}

#[test]
fn a_pane_opens_on_the_longer_side_of_its_neighbour() {
    let (wide, id) = open_in(800, 600);
    assert_eq!(split_axis(&wide), Some(Axis::Horizontal));
    assert_eq!(wide.active_pane_id(), Some(id));
    let (tall, _) = open_in(600, 800);
    assert_eq!(split_axis(&tall), Some(Axis::Vertical));
}

#[test]
fn a_refused_split_tries_the_other_axis_then_a_tab() {
    // Wider than tall, but too narrow for two columns of panes.
    let (stacked, _) = open_in(150, 140);
    assert_eq!(split_axis(&stacked), Some(Axis::Vertical));
    assert_eq!(stacked.tabs().len(), 1);
    // Taller than wide, but too low for two rows of panes.
    let (side, _) = open_in(300, 100);
    assert_eq!(split_axis(&side), Some(Axis::Horizontal));
    let (tabbed, id) = open_in(150, 70);
    assert_eq!(tabbed.tabs().len(), 2);
    assert_eq!(tabbed.active_pane_id(), Some(id));
}

#[test]
fn a_failed_spawn_opens_nothing_anywhere_else() {
    let mut ws = workspace(&[1]);
    let target = ws.active_pane_id().unwrap();
    let mut calls = 0;
    let opened = ws.open_beside(target, geometry(), |_| {
        calls += 1;
        None
    });
    assert_eq!((opened, calls), (None, 1));
    assert_eq!(ws.tabs().len(), 1);
    assert_eq!(split_axis(&ws), None);
    assert_eq!(
        ws.open_beside(PaneId(99), geometry(), |_| Some(Fake::default())),
        None
    );
}

#[test]
fn mutable_access_changes_the_pane_revision() {
    let mut workspace = Workspace::new();
    let first = workspace.allocate_id();
    workspace.new_tab(first, ());
    let second = workspace.allocate_id();
    workspace.new_tab(second, ());
    let (a, b) = (workspace.revision(first), workspace.revision(second));

    workspace.pane(first);
    workspace.panes().count();
    assert_eq!(
        (workspace.revision(first), workspace.revision(second)),
        (a, b)
    );

    workspace.pane_mut(first);
    let a2 = workspace.revision(first);
    assert_ne!(a2, a);
    assert_eq!(workspace.revision(second), b);

    workspace.touch(second);
    let b2 = workspace.revision(second);
    assert_ne!(b2, b);

    workspace.panes_mut().count();
    assert_ne!(workspace.revision(first), a2);
    assert_ne!(workspace.revision(second), b2);
    // Unknown panes are not given a revision.
    workspace.pane_mut(PaneId(99));
    assert_eq!(workspace.revision(PaneId(99)), 0);
}

#[derive(Debug, Default)]
pub(super) struct Fake {
    pub(super) title: Option<String>,
    pub(super) cwd: Option<PathBuf>,
    pub(super) shell: Option<String>,
    pub(super) progress: Option<Progress>,
    pub(super) font_offset: f32,
    pub(super) private: bool,
    pub(super) fingerprints: Vec<Fingerprint>,
}

impl ProgressSource for Fake {
    fn progress(&self) -> Option<Progress> {
        self.progress
    }
}

impl ProfileSource for Fake {
    fn fingerprints(&self) -> Vec<Fingerprint> {
        self.fingerprints.clone()
    }

    fn private(&self) -> bool {
        self.private
    }
}

impl FontOffsetSource for Fake {
    fn font_offset(&self) -> f32 {
        self.font_offset
    }
}

impl TitleSource for Fake {
    fn osc_title(&self) -> Option<&str> {
        self.title.as_deref()
    }
    fn current_dir(&self) -> Option<PathBuf> {
        self.cwd.clone()
    }
    fn shell_name(&self) -> Option<String> {
        self.shell.clone()
    }
}

pub(super) fn geometry() -> Geometry {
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

/// A workspace with one tab per entry, each holding that many panes split side by
/// side; the first tab is shown.
pub(super) fn workspace(panes_per_tab: &[usize]) -> Workspace<Fake> {
    let mut ws = Workspace::new();
    for &count in panes_per_tab {
        let id = ws.allocate_id();
        ws.new_tab(id, Fake::default());
        for _ in 1..count {
            ws.split(Axis::Horizontal, geometry(), |_| Some(Fake::default()))
                .expect("split fits");
        }
    }
    ws.select(0);
    ws
}

#[test]
fn a_snapshot_leaves_the_tmux_tabs_out() {
    use crate::terminal::tmux::layout::{Cell, Content};
    let mut ws = workspace(&[1, 2, 1]);
    let control = ws.tabs()[1].tree.leaves()[0];
    let cell = Cell {
        x: 0,
        y: 0,
        width: 80,
        height: 24,
        content: Content::Pane(1),
    };
    for window in 1..=2 {
        let id = ws.allocate_id();
        let layout = tmux::WindowLayout::new(&cell, &cell, &|_| Some(id)).unwrap();
        let panes = vec![(id, Fake::default())];
        assert!(ws.insert_tmux_tab((control, window), "w", layout, id, panes));
    }
    let ids = |ws: &Workspace<Fake>| ws.tabs().iter().map(|tab| tab.id).collect::<Vec<_>>();
    let all = ids(&ws);
    for (shown, saved) in [(0, 0), (1, 1), (2, 1), (3, 1), (4, 2)] {
        ws.select(shown);
        let (tabs, _, active) = ws.snapshot();
        let kept: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(kept, [all[0], all[1], all[4]]);
        assert_eq!(active, saved, "tab {shown} shown");
    }
}

#[test]
fn neighbour_follows_the_layout_of_the_shown_tab() {
    let ws = workspace(&[3]);
    let panes = ws.tabs()[0].tree.leaves();
    // The last pane split off is active, on the right.
    assert_eq!(ws.active_pane_id(), Some(panes[2]));
    assert_eq!(ws.neighbour(Direction::Left, geometry()), Some(panes[1]));
    assert_eq!(ws.neighbour(Direction::Right, geometry()), None);
    assert_eq!(ws.neighbour(Direction::Up, geometry()), None);
}

#[test]
fn neighbour_ignores_the_zoom() {
    let mut ws = workspace(&[2]);
    let panes = ws.tabs()[0].tree.leaves();
    assert!(ws.toggle_zoom());
    assert_eq!(ws.neighbour(Direction::Left, geometry()), Some(panes[0]));
    // Focusing it unzooms the tab.
    assert!(ws.focus(panes[0]));
    assert!(!ws.tabs()[0].zoomed);
}

#[test]
fn next_and_previous_pane_wrap_and_skip_a_single_pane() {
    let mut ws = workspace(&[3, 1]);
    let panes = ws.tabs()[0].tree.leaves();
    assert_eq!(ws.next_pane(), Some(panes[0]));
    assert_eq!(ws.previous_pane(), Some(panes[1]));
    ws.select(1);
    assert_eq!(ws.next_pane(), None);
    assert_eq!(ws.previous_pane(), None);
}

#[test]
fn resize_active_moves_the_divider_but_not_while_zoomed() {
    let mut ws = workspace(&[2]);
    let before = ws.layout(0, geometry());
    assert!(ws.resize_active(Direction::Left, 2, geometry()));
    let after = ws.layout(0, geometry());
    let active = ws.active_pane_id().unwrap();
    let width = |layout: &Layout| layout.rect_of(active).unwrap().width;
    assert_eq!(width(&after), width(&before) + 20.0);
    // The right edge is outside the window, so the opposite divider moves right.
    assert!(ws.resize_active(Direction::Right, 2, geometry()));
    let after = ws.layout(0, geometry());
    assert_eq!(width(&after), width(&before));
    assert!(ws.toggle_zoom());
    assert!(!ws.resize_active(Direction::Left, 2, geometry()));
}

#[test]
fn resize_active_moves_vertical_dividers_at_the_window_edges() {
    let mut ws = Workspace::<Fake>::new();
    let first = ws.allocate_id();
    ws.new_tab(first, Fake::default());
    let second = ws
        .split(Axis::Vertical, geometry(), |_| Some(Fake::default()))
        .expect("vertical split fits");
    let before = ws.layout(0, geometry());
    let height = |layout: &Layout, id| layout.rect_of(id).unwrap().height;

    // The active pane is at the bottom; its lower edge is the window edge.
    assert!(ws.resize_active(Direction::Down, 2, geometry()));
    let after_down = ws.layout(0, geometry());
    assert_eq!(height(&after_down, second), height(&before, second) - 40.0);

    // The top pane has no upper divider either, so the same divider moves up.
    assert!(ws.focus(first));
    assert!(ws.resize_active(Direction::Up, 2, geometry()));
    let after_up = ws.layout(0, geometry());
    assert_eq!(height(&after_up, first), height(&after_down, first) - 40.0);
}

#[test]
fn can_resize_active_answers_like_resize_active_without_moving_anything() {
    let mut ws = workspace(&[2]);
    let before = ws.layout(0, geometry());
    assert!(ws.can_resize_active(Direction::Left, 2, geometry()));
    assert!(ws.can_resize_active(Direction::Right, 2, geometry()));
    assert!(!ws.can_resize_active(Direction::Up, 2, geometry()));
    assert_eq!(ws.layout(0, geometry()), before);
    assert!(ws.toggle_zoom());
    assert!(!ws.can_resize_active(Direction::Left, 2, geometry()));
}

#[test]
fn can_split_is_refused_once_the_pane_is_too_small() {
    let mut ws = workspace(&[1]);
    let tiny = Geometry {
        area: Rect::from_size(40, 600),
        ..geometry()
    };
    assert!(!ws.can_split(Axis::Horizontal, tiny));
    assert!(ws.can_split(Axis::Vertical, tiny));
    assert!(ws.can_split(Axis::Horizontal, geometry()));
    // Probing allocates no id and leaves the tree alone.
    assert!(ws.tabs()[0].is_single());
    assert_eq!(ws.allocate_id(), PaneId(1));
    assert!(!Workspace::<Fake>::new().can_split(Axis::Horizontal, geometry()));
}

#[test]
fn set_divider_moves_the_split_of_the_shown_tab() {
    let mut ws = workspace(&[2]);
    let path = ws.layout(0, geometry()).dividers[0].node_path.clone();
    assert!(ws.set_divider(&path, 200.0, geometry()));
    let first = ws.tabs()[0].tree.leaves()[0];
    assert_eq!(
        ws.layout(0, geometry()).rect_of(first).unwrap().width,
        200.0
    );
}

#[test]
fn equalise_unzooms_and_refuses_a_single_pane() {
    let mut ws = workspace(&[2, 1]);
    let path = ws.layout(0, geometry()).dividers[0].node_path.clone();
    ws.set_divider(&path, 200.0, geometry());
    ws.toggle_zoom();
    assert!(ws.equalise());
    assert!(!ws.tabs()[0].zoomed);
    let layout = ws.layout(0, geometry());
    // Equal up to the rounding to whole cells.
    let (a, b) = (layout.panes[0].1.width, layout.panes[1].1.width);
    assert!((a - b).abs() < geometry().cell.width, "{a} vs {b}");
    ws.select(1);
    assert!(!ws.equalise());
}

#[test]
fn start_dir_prefers_the_active_pane_then_home() {
    let cwd = PathBuf::from("/srv/project");
    let home = PathBuf::from("/home/user");
    assert_eq!(start_dir(Some(cwd.clone()), Some(home.clone())), Some(cwd));
    assert_eq!(start_dir(None, Some(home.clone())), Some(home));
    assert_eq!(start_dir(None, None), None);
}

#[test]
fn clear_closes_everything_and_keeps_the_ids_unique() {
    let mut ws = workspace(&[2, 1]);
    let used: Vec<PaneId> = ws.panes().map(|(id, _)| id).collect();
    ws.clear();
    assert!(ws.tabs().is_empty());
    assert_eq!(ws.panes().count(), 0);
    assert_eq!(ws.active_pane_id(), None);
    let id = ws.allocate_id();
    assert!(!used.contains(&id));
    ws.new_tab(id, Fake::default());
    assert_eq!(ws.active_pane_id(), Some(id));
    assert_eq!(ws.tabs().len(), 1);
}

#[test]
fn new_tab_goes_last_and_is_shown() {
    let mut ws = workspace(&[1, 1]);
    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    assert_eq!(ws.tabs().len(), 3);
    assert_eq!(ws.active_index(), 2);
    assert_eq!(ws.active_pane_id(), Some(id));
}

#[test]
fn closing_a_pane_keeps_the_tab_and_moves_the_focus() {
    let mut ws = workspace(&[2]);
    let panes = ws.tabs()[0].tree.leaves();
    assert_eq!(ws.active_pane_id(), Some(panes[1]));
    assert_eq!(ws.close_pane(panes[1]), Ok(()));
    assert_eq!(ws.tabs().len(), 1);
    assert_eq!(ws.tabs()[0].tree, Node::Leaf(panes[0]));
    assert_eq!(ws.active_pane_id(), Some(panes[0]));
    assert!(ws.pane(panes[1]).is_none());
}

#[test]
fn closing_the_last_pane_of_a_tab_closes_it_and_keeps_a_valid_active_tab() {
    let mut ws = workspace(&[1, 1, 1]);
    ws.select(1);
    let middle = ws.active_pane_id().unwrap();
    assert_eq!(ws.close_pane(middle), Ok(()));
    assert_eq!(ws.tabs().len(), 2);
    // The next tab takes the closed tab's place.
    assert_eq!(ws.active_index(), 1);

    // The last tab was shown.
    let last = ws.active_pane_id().unwrap();
    assert_eq!(ws.close_pane(last), Ok(()));
    assert_eq!(ws.active_index(), 0);

    // A tab before the shown one keeps it shown.
    let mut ws = workspace(&[1, 1, 1]);
    ws.select(2);
    let shown = ws.active_pane_id();
    let first = ws.tabs()[0].active;
    assert_eq!(ws.close_pane(first), Ok(()));
    assert_eq!(ws.active_pane_id(), shown);
    assert_eq!(ws.active_index(), 1);
}

#[test]
fn closing_the_only_pane_empties_the_workspace_but_an_unknown_one_does_nothing() {
    let mut ws = workspace(&[1]);
    assert_eq!(ws.close_pane(PaneId(99)), Ok(()));
    assert_eq!(ws.tabs().len(), 1);
    let only = ws.active_pane_id().unwrap();
    assert_eq!(ws.close_pane(only), Err(WorkspaceEmpty));
    assert!(ws.tabs().is_empty());
}

#[test]
fn select_next_and_previous_wrap() {
    let mut ws = workspace(&[1, 1, 1]);
    assert!(!ws.select(3));
    ws.previous();
    assert_eq!(ws.active_index(), 2);
    ws.next();
    assert_eq!(ws.active_index(), 0);
    ws.next();
    assert_eq!(ws.active_index(), 1);
}

#[test]
fn move_tab_keeps_the_active_tab_active() {
    let mut ws = workspace(&[1, 1, 1, 1]);
    ws.select(1);
    let shown = ws.active_pane_id();
    // The shown tab itself moves.
    assert!(ws.move_tab(1, 3));
    assert_eq!(ws.active_index(), 3);
    assert_eq!(ws.active_pane_id(), shown);
    // A tab moves from before to after the shown one.
    assert!(ws.move_tab(0, 3));
    assert_eq!(ws.active_pane_id(), shown);
    // A tab moves from after to before the shown one.
    assert!(ws.move_tab(3, 0));
    assert_eq!(ws.active_pane_id(), shown);
    assert!(!ws.move_tab(0, 4));
}

#[test]
fn move_active_tab_stops_at_the_edges() {
    let mut ws = workspace(&[1, 1, 1]);
    ws.select(0);
    let shown = ws.active_pane_id();
    assert!(!ws.move_active_tab(-1));
    assert!(ws.move_active_tab(1));
    assert_eq!(ws.active_index(), 1);
    assert!(ws.move_active_tab(1));
    assert!(!ws.move_active_tab(1));
    assert_eq!(ws.active_index(), 2);
    assert!(ws.move_active_tab(-1));
    assert_eq!(ws.active_index(), 1);
    assert_eq!(ws.active_pane_id(), shown);
}

#[test]
fn detach_opens_a_tab_after_its_own_unless_the_pane_is_alone() {
    let mut alone = workspace(&[1]);
    let only = alone.active_pane_id().unwrap();
    assert!(!alone.detach(only));
    assert_eq!(alone.tabs().len(), 1);

    let mut ws = workspace(&[2, 1]);
    let panes = ws.tabs()[0].tree.leaves();
    assert!(ws.detach(panes[1]));
    assert_eq!(ws.tabs().len(), 3);
    assert_eq!(ws.tabs()[0].tree, Node::Leaf(panes[0]));
    assert_eq!(ws.tabs()[0].active, panes[0]);
    assert_eq!(ws.tabs()[1].tree, Node::Leaf(panes[1]));
    assert_eq!(ws.active_index(), 1);
}

fn ids(tab: &Tab) -> Vec<u64> {
    tab.tree.leaves().into_iter().map(|id| id.0).collect()
}

fn snapshot(ws: &Workspace<Fake>) -> (Vec<Tab>, usize) {
    (ws.tabs().to_vec(), ws.active_index())
}

#[test]
fn move_pane_within_a_tab_reorders_and_focuses_it() {
    let mut ws = workspace(&[3]);
    ws.toggle_zoom();
    assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Left, geometry()));
    let tab = &ws.tabs()[0];
    assert_eq!(ids(tab), vec![2, 0, 1]);
    assert_eq!(tab.active, PaneId(2));
    assert!(!tab.zoomed);
}

#[test]
fn move_pane_across_tabs_shows_the_target_tab() {
    let mut ws = workspace(&[2, 2]);
    ws.select(1);
    ws.toggle_zoom();
    ws.select(0);
    ws.toggle_zoom();
    assert!(ws.move_pane(PaneId(1), PaneId(2), Direction::Down, geometry()));
    assert_eq!(ws.active_index(), 1);
    let (source, target) = (&ws.tabs()[0], &ws.tabs()[1]);
    assert_eq!(ids(source), vec![0]);
    assert_eq!(source.active, PaneId(0));
    assert!(!source.zoomed);
    assert_eq!(ids(target), vec![2, 1, 3]);
    assert_eq!(target.active, PaneId(1));
    assert!(!target.zoomed);
}

#[test]
fn move_of_the_last_pane_of_a_tab_closes_it() {
    // Tabs: [0, 1], [2], [3]; the last tab is shown.
    let mut ws = workspace(&[2, 1, 1]);
    ws.select(2);
    assert!(ws.move_pane(PaneId(2), PaneId(3), Direction::Right, geometry()));
    assert_eq!(ws.tabs().len(), 2);
    assert_eq!(ws.active_index(), 1);
    assert_eq!(ids(&ws.tabs()[1]), vec![3, 2]);
    assert_eq!(ws.active_pane_id(), Some(PaneId(2)));
}

#[test]
fn move_of_the_last_pane_to_an_earlier_tab_keeps_its_index() {
    let mut ws = workspace(&[1, 1, 1]);
    assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Up, geometry()));
    assert_eq!(ws.tabs().len(), 2);
    assert_eq!(ws.active_index(), 0);
    assert_eq!(ids(&ws.tabs()[0]), vec![2, 0]);
    assert_eq!(ids(&ws.tabs()[1]), vec![1]);
}

#[test]
fn refused_moves_change_nothing() {
    let mut ws = workspace(&[2, 1]);
    let before = snapshot(&ws);
    let too_small = Geometry {
        area: Rect::from_size(150, 600),
        ..geometry()
    };
    assert!(!ws.move_pane(PaneId(1), PaneId(2), Direction::Left, too_small));
    assert!(!ws.move_pane(PaneId(0), PaneId(1), Direction::Left, too_small));
    assert!(!ws.move_pane(PaneId(1), PaneId(1), Direction::Left, geometry()));
    assert!(!ws.move_pane(PaneId(9), PaneId(1), Direction::Left, geometry()));
    assert!(!ws.move_pane(PaneId(1), PaneId(9), Direction::Left, geometry()));
    assert_eq!(snapshot(&ws), before);
}

#[test]
fn can_move_pane_matches_move_pane_without_changing_anything() {
    let ws = workspace(&[2, 1]);
    let before = snapshot(&ws);
    let too_small = Geometry {
        area: Rect::from_size(150, 600),
        ..geometry()
    };
    assert!(ws.can_move_pane(PaneId(1), PaneId(0), Direction::Left, geometry()));
    assert!(ws.can_move_pane(PaneId(1), PaneId(2), Direction::Down, geometry()));
    assert!(!ws.can_move_pane(PaneId(1), PaneId(2), Direction::Left, too_small));
    assert!(!ws.can_move_pane(PaneId(1), PaneId(1), Direction::Left, geometry()));
    assert!(!ws.can_move_pane(PaneId(9), PaneId(1), Direction::Left, geometry()));
    assert_eq!(snapshot(&ws), before);
}

#[test]
fn swap_within_a_tab_focuses_the_moved_pane() {
    let mut ws = workspace(&[3]);
    assert!(ws.swap_panes(PaneId(0), PaneId(2)));
    let tab = &ws.tabs()[0];
    assert_eq!(ids(tab), vec![2, 1, 0]);
    assert_eq!(tab.active, PaneId(0));
}

#[test]
fn swap_across_tabs_fixes_both_active_panes() {
    // Tab 0 active pane is 1, tab 1 holds 2 and 3, 3 active.
    let mut ws = workspace(&[2, 2]);
    assert!(ws.swap_panes(PaneId(1), PaneId(2)));
    assert_eq!(ws.active_index(), 1);
    assert_eq!(ids(&ws.tabs()[0]), vec![0, 2]);
    assert_eq!(ws.tabs()[0].active, PaneId(2));
    assert_eq!(ids(&ws.tabs()[1]), vec![1, 3]);
    assert_eq!(ws.tabs()[1].active, PaneId(1));
}

#[test]
fn swap_keeps_the_source_focus_on_another_pane() {
    let mut ws = workspace(&[2, 1]);
    assert!(ws.swap_panes(PaneId(0), PaneId(2)));
    assert_eq!(ids(&ws.tabs()[0]), vec![2, 1]);
    assert_eq!(ws.tabs()[0].active, PaneId(1));
    assert_eq!(ws.tabs()[1].active, PaneId(0));
}

#[test]
fn refused_swaps_change_nothing() {
    let mut ws = workspace(&[2, 1]);
    let before = snapshot(&ws);
    assert!(!ws.swap_panes(PaneId(1), PaneId(1)));
    assert!(!ws.swap_panes(PaneId(1), PaneId(9)));
    assert!(!ws.swap_panes(PaneId(9), PaneId(1)));
    assert_eq!(snapshot(&ws), before);
}

#[test]
fn move_to_tab_splits_its_active_pane_on_the_longer_side() {
    // 800x600: a single pane is wider than tall.
    let mut ws = workspace(&[2, 1]);
    assert!(ws.move_pane_to_tab(PaneId(0), 1, geometry()));
    let tab = &ws.tabs()[1];
    assert!(matches!(
        tab.tree,
        Node::Split {
            axis: Axis::Horizontal,
            ..
        }
    ));
    assert_eq!(ids(tab), vec![2, 0]);
    assert_eq!(ws.active_index(), 1);

    // The target tab now has two 400-wide panes, taller than wide.
    assert!(ws.move_pane_to_tab(PaneId(1), 1, geometry()));
    assert_eq!(ws.tabs().len(), 1);
    let tab = &ws.tabs()[0];
    assert_eq!(ids(tab), vec![2, 0, 1]);
    match &tab.tree {
        Node::Split { second, .. } => assert!(matches!(
            **second,
            Node::Split {
                axis: Axis::Vertical,
                ..
            }
        )),
        Node::Leaf(_) => panic!("split expected"),
    }
}

#[test]
fn move_to_its_own_or_a_missing_tab_is_refused() {
    let mut ws = workspace(&[2, 1]);
    let before = snapshot(&ws);
    assert!(!ws.move_pane_to_tab(PaneId(0), 0, geometry()));
    assert!(!ws.move_pane_to_tab(PaneId(0), 5, geometry()));
    assert!(!ws.move_pane_to_tab(PaneId(9), 1, geometry()));
    assert_eq!(snapshot(&ws), before);
}

#[test]
fn move_to_new_tab_opens_a_last_tab() {
    let mut ws = workspace(&[2, 1, 1]);
    ws.toggle_zoom();
    assert!(ws.move_pane_to_new_tab(PaneId(1)));
    assert_eq!(ws.tabs().len(), 4);
    assert_eq!(ws.active_index(), 3);
    assert_eq!(ids(&ws.tabs()[3]), vec![1]);
    assert_eq!(ids(&ws.tabs()[0]), vec![0]);
    assert_eq!(ws.tabs()[0].active, PaneId(0));
    assert!(!ws.tabs()[0].zoomed);
}

#[test]
fn move_of_a_single_pane_to_new_tab_moves_its_tab_last() {
    let mut ws = workspace(&[1, 1, 1]);
    assert!(ws.move_pane_to_new_tab(PaneId(0)));
    assert_eq!(ws.tabs().len(), 3);
    assert_eq!(ws.active_index(), 2);
    let order: Vec<_> = ws.tabs().iter().map(ids).collect();
    assert_eq!(order, vec![vec![1], vec![2], vec![0]]);
    assert!(!ws.move_pane_to_new_tab(PaneId(9)));
}

#[test]
fn zoom_needs_several_panes() {
    let mut ws = workspace(&[1]);
    assert!(!ws.toggle_zoom());
    assert!(!ws.active_tab().unwrap().zoomed);
}

#[test]
fn zoomed_layout_shows_only_the_active_pane() {
    let mut ws = workspace(&[2]);
    let active = ws.active_pane_id().unwrap();
    let other = ws.tabs()[0].tree.leaves()[0];
    assert!(ws.toggle_zoom());
    let layout = ws.layout(0, geometry());
    assert_eq!(layout.panes, vec![(active, geometry().area)]);
    assert!(layout.dividers.is_empty());
    assert!(ws.is_visible(active));
    assert!(!ws.is_visible(other));
}

#[test]
fn focus_change_clears_the_zoom() {
    let mut ws = workspace(&[2]);
    let panes = ws.tabs()[0].tree.leaves();
    assert!(ws.toggle_zoom());
    // Focusing the zoomed pane again keeps the zoom.
    assert!(ws.focus(panes[1]));
    assert!(ws.active_tab().unwrap().zoomed);
    assert!(ws.focus(panes[0]));
    assert!(!ws.active_tab().unwrap().zoomed);
    assert_eq!(ws.active_pane_id(), Some(panes[0]));
}

#[test]
fn focus_shows_the_tab_of_the_pane() {
    let mut ws = workspace(&[1, 2]);
    let target = ws.tabs()[1].tree.leaves()[0];
    assert!(ws.focus(target));
    assert_eq!(ws.active_index(), 1);
    assert_eq!(ws.active_pane_id(), Some(target));
    assert!(!ws.focus(PaneId(99)));
}

#[test]
fn split_clears_the_zoom_and_focuses_the_new_pane() {
    let mut ws = workspace(&[2]);
    assert!(ws.toggle_zoom());
    let new = ws
        .split(Axis::Vertical, geometry(), |_| Some(Fake::default()))
        .unwrap();
    let tab = ws.active_tab().unwrap();
    assert!(!tab.zoomed);
    assert_eq!(tab.active, new);
    assert!(ws.pane(new).is_some());
}

#[test]
fn a_refused_or_failed_split_changes_nothing() {
    let mut ws = workspace(&[1]);
    let before = ws.active_tab().unwrap().clone();
    assert_eq!(ws.split(Axis::Horizontal, geometry(), |_| None), None);
    assert_eq!(ws.active_tab().unwrap(), &before);

    // Refused for lack of room: nothing is spawned.
    let small = Geometry {
        area: Rect::from_size(150, 600),
        ..geometry()
    };
    let mut spawned = false;
    let result = ws.split(Axis::Horizontal, small, |_| {
        spawned = true;
        Some(Fake::default())
    });
    assert_eq!(result, None);
    assert!(!spawned);
}

#[test]
fn closing_a_pane_clears_the_zoom() {
    let mut ws = workspace(&[3]);
    assert!(ws.toggle_zoom());
    let first = ws.tabs()[0].tree.leaves()[0];
    assert_eq!(ws.close_pane(first), Ok(()));
    assert!(!ws.active_tab().unwrap().zoomed);
}

#[test]
fn title_is_the_osc_title_then_the_directory_then_the_shell() {
    let home = Some(Path::new("/home/me"));
    let title = title_for(
        Some("vim"),
        Some(Path::new("/home/me/dev")),
        home,
        Some("zsh"),
    );
    assert_eq!(title.as_deref(), Some("vim"));

    // The directory, with home as a tilde.
    let at = |dir: &str| title_for(None, Some(Path::new(dir)), home, Some("zsh"));
    assert_eq!(at("/home/me/dev/x").as_deref(), Some("~/dev/x"));
    assert_eq!(at("/home/me").as_deref(), Some("~"));
    assert_eq!(at("/home/meow").as_deref(), Some("/home/meow"));
    assert_eq!(at("/tmp").as_deref(), Some("/tmp"));
    // An empty OSC title counts as none.
    let title = title_for(Some(""), Some(Path::new("/tmp")), home, None);
    assert_eq!(title.as_deref(), Some("/tmp"));

    assert_eq!(
        title_for(None, None, None, Some("fish")).as_deref(),
        Some("fish")
    );
    assert_eq!(title_for(None, None, None, None), None);
}

#[test]
fn snapshot_keeps_trees_titles_focus_and_directories() {
    let mut ws = workspace(&[3, 1]);
    let first = ws.tabs()[0].tree.leaves();
    for (index, id) in first.iter().enumerate() {
        ws.pane_mut(*id).unwrap().cwd = Some(PathBuf::from(format!("/p{index}")));
    }
    assert!(ws.focus(first[1]));
    assert!(ws.toggle_zoom());
    assert!(ws.rename_tab(0, "build"));
    ws.select(1);

    let (tabs, _, active_tab) = ws.snapshot();
    assert_eq!(active_tab, 1);
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0].title.as_deref(), Some("build"));
    assert_eq!((tabs[0].active, tabs[0].zoomed), (1, true));
    let pane = |dir: &str| NodeSnapshot::Pane {
        cwd: Some(PathBuf::from(dir)),
        font_offset: 0.0,
        profile: None,
        private: false,
    };
    let Node::Split {
        ratio: outer,
        second: inner,
        ..
    } = &ws.tabs()[0].tree
    else {
        panic!("split tab");
    };
    let Node::Split { ratio: inner, .. } = **inner else {
        panic!("nested split");
    };
    assert_eq!(
        tabs[0].tree,
        NodeSnapshot::Split {
            axis: Axis::Horizontal,
            ratio: *outer,
            first: Box::new(pane("/p0")),
            second: Box::new(NodeSnapshot::Split {
                axis: Axis::Horizontal,
                ratio: inner,
                first: Box::new(pane("/p1")),
                second: Box::new(pane("/p2")),
            }),
        }
    );
    assert_eq!(
        tabs[1],
        TabSnapshot {
            id: ws.tabs()[1].id,
            title: None,
            color: None,
            icon: None,
            group: None,
            tree: NodeSnapshot::Pane {
                cwd: None,
                font_offset: 0.0,
                profile: None,
                private: false,
            },
            active: 0,
            zoomed: false,
        }
    );
}

/// A workspace restored from `tabs`, its fake panes starting in the saved directory,
/// except the ones of the leaves of rank (in creation order) listed in `failing`.
fn restore_fakes(tabs: &[TabSnapshot], active_tab: usize, failing: &[usize]) -> Workspace<Fake> {
    let mut rank = 0;
    Workspace::restore(tabs, &[], active_tab, |_, saved| {
        rank += 1;
        (!failing.contains(&(rank - 1))).then(|| Fake {
            cwd: saved.cwd,
            font_offset: saved.font_offset,
            ..Fake::default()
        })
    })
}

#[test]
fn tabs_keep_their_id_and_a_pane_moved_to_a_new_tab_gets_another() {
    let mut ws = workspace(&[3, 1]);
    let (first, second) = (ws.tabs()[0].id, ws.tabs()[1].id);
    assert_ne!(first, second);
    assert_eq!(first.get_version_num(), 7);
    assert!(ws.move_tab(0, 1));
    assert_eq!([ws.tabs()[0].id, ws.tabs()[1].id], [second, first]);

    let leaves = ws.tabs()[1].tree.leaves();
    assert!(ws.detach(leaves[0]));
    assert!(ws.move_pane_to_new_tab(leaves[1]));
    let ids: BTreeSet<_> = ws.tabs().iter().map(|tab| tab.id).collect();
    assert_eq!(ids.len(), 4);
    assert!(ids.contains(&first) && ids.contains(&second));

    // The tab a pane is moved into stays the same tab.
    let target = ws.tabs()[0].tree.leaves()[0];
    assert!(ws.move_pane(leaves[0], target, Direction::Right, geometry()));
    assert_eq!(ws.active_tab().map(|tab| tab.id), Some(second));
}

#[test]
fn restore_rebuilds_what_snapshot_saved() {
    let mut ws = workspace(&[3, 2, 1]);
    for (index, (_, pane)) in ws.panes_mut().enumerate() {
        pane.cwd = Some(PathBuf::from(format!("/p{index}")));
    }
    let leaves = ws.tabs()[0].tree.leaves();
    ws.pane_mut(leaves[1]).unwrap().font_offset = 4.0;
    assert!(ws.focus(leaves[2]));
    assert!(ws.toggle_zoom());
    assert!(ws.rename_tab(0, "build"));
    assert!(ws.set_divider(&[], 500.0, geometry()));
    ws.select(1);
    let (tabs, _, active_tab) = ws.snapshot();

    let restored = restore_fakes(&tabs, active_tab, &[]);
    assert_eq!(restored.snapshot(), (tabs, Vec::new(), 1));
    assert_eq!(restored.tabs().len(), 3);
    let tab = &restored.tabs()[0];
    assert_eq!(tab.custom_title.as_deref(), Some("build"));
    assert!(tab.zoomed);
    assert_eq!(tab.active, tab.tree.leaves()[2]);
    assert_eq!(restored.panes().count(), 6);
    let offsets: Vec<f32> = tab
        .tree
        .leaves()
        .iter()
        .map(|&id| restored.pane(id).unwrap().font_offset)
        .collect();
    assert_eq!(offsets, [0.0, 4.0, 0.0]);
}

#[test]
fn a_pane_that_fails_to_start_leaves_its_place_to_its_sibling() {
    let mut ws = workspace(&[3]);
    let leaves = ws.tabs()[0].tree.leaves();
    assert!(ws.focus(leaves[2]));
    assert!(ws.toggle_zoom());
    let (tabs, _, _) = ws.snapshot();

    let restored = restore_fakes(&tabs, 0, &[1]);
    let tab = &restored.tabs()[0];
    assert_eq!(tab.tree.leaves().len(), 2);
    assert_eq!(tab.active, tab.tree.leaves()[1]);
    assert!(tab.zoomed);

    // The active pane fails: the focus goes to the first pane, without zoom.
    let restored = restore_fakes(&tabs, 0, &[2]);
    let tab = &restored.tabs()[0];
    assert_eq!(tab.active, tab.tree.leaves()[0]);
    assert!(!tab.zoomed);
}

#[test]
fn append_adds_the_tabs_after_the_open_ones() {
    let (tabs, _, _) = workspace(&[2, 1]).snapshot();
    let mut ws = workspace(&[1, 1]);
    let before = ws.tabs()[..]
        .iter()
        .map(|tab| tab.active)
        .collect::<Vec<_>>();
    assert!(ws.append(&tabs, &[], 1, |_, _| Some(Fake::default())));
    assert_eq!(ws.tabs().len(), 4);
    assert_eq!(ws.active_index(), 3);
    assert_eq!(ws.panes().count(), 5);
    assert_eq!([ws.tabs()[0].active, ws.tabs()[1].active], before[..]);

    // The asked tab cannot open: the first appended one is shown.
    let mut rank = 0;
    ws.select(0);
    assert!(ws.append(&tabs, &[], 1, |_, _| {
        rank += 1;
        (rank < 3).then(Fake::default)
    }));
    assert_eq!((ws.tabs().len(), ws.active_index()), (5, 4));

    // Nothing opens: nothing changes.
    ws.select(1);
    assert!(!ws.append(&tabs, &[], 0, |_, _| None));
    assert_eq!((ws.tabs().len(), ws.active_index()), (5, 1));
}

#[test]
fn a_tab_without_any_pane_is_left_out() {
    let ws = workspace(&[1, 2, 1]);
    let (tabs, _, _) = ws.snapshot();

    // The shown tab is left out: the first one is shown.
    let restored = restore_fakes(&tabs, 1, &[1, 2]);
    assert_eq!(restored.tabs().len(), 2);
    assert_eq!(restored.active_index(), 0);

    // Its index moves when a tab before it is left out.
    let restored = restore_fakes(&tabs, 2, &[0]);
    assert_eq!(restored.tabs().len(), 2);
    assert_eq!(restored.active_index(), 1);

    let restored = restore_fakes(&tabs, 0, &[0, 1, 2, 3]);
    assert!(restored.tabs().is_empty());
    assert_eq!(restored.panes().count(), 0);
    // A rank out of bounds is the first tab.
    assert_eq!(restore_fakes(&tabs, 9, &[]).active_index(), 0);
}

#[test]
fn snapshot_of_an_empty_workspace_has_no_tab() {
    let ws: Workspace<Fake> = Workspace::new();
    assert_eq!(ws.snapshot(), (Vec::new(), Vec::new(), 0));
}

#[test]
fn a_custom_title_wins_over_the_pane_title_until_emptied() {
    let mut ws = workspace(&[2]);
    let active = ws.active_pane_id().unwrap();
    ws.pane_mut(active).unwrap().title = Some("htop".to_owned());
    // The automatic title reads the active pane.
    assert_eq!(ws.tab_title(0).as_deref(), Some("htop"));
    assert_eq!(ws.tab_title(5), None);

    assert!(ws.rename_tab(0, "  build  "));
    assert_eq!(ws.tabs()[0].custom_title.as_deref(), Some("build"));
    assert_eq!(ws.tab_title(0).as_deref(), Some("build"));
    // The pane keeps its own title.
    assert_eq!(ws.pane_title(active).as_deref(), Some("htop"));
    assert!(!ws.rename_tab(3, "x"));

    assert!(ws.rename_tab(0, "   "));
    assert_eq!(ws.tabs()[0].custom_title, None);
    assert_eq!(ws.tab_title(0).as_deref(), Some("htop"));
}

#[test]
fn a_custom_title_follows_its_tab() {
    let mut ws = workspace(&[2, 1, 1]);
    ws.rename_tab(0, "build");
    assert!(ws.move_tab(0, 2));
    assert_eq!(ws.tabs()[2].custom_title.as_deref(), Some("build"));
    assert_eq!(ws.tabs()[0].custom_title, None);
    // A pane detached from it opens a tab with the automatic title.
    let panes = ws.tabs()[2].tree.leaves();
    assert!(ws.detach(panes[1]));
    assert_eq!(ws.tabs()[2].custom_title.as_deref(), Some("build"));
    assert_eq!(ws.tabs()[3].custom_title, None);
    // A pane moved into it keeps the target tab's title.
    let moved = ws.tabs()[0].tree.leaves()[0];
    assert!(ws.move_pane(moved, panes[0], Direction::Right, geometry()));
    assert!(
        ws.tabs()
            .iter()
            .any(|tab| tab.custom_title.as_deref() == Some("build") && tab.tree.contains(moved))
    );
}

fn progress(value: u8) -> Progress {
    Progress {
        state: crate::terminal::progress::ProgressState::Normal,
        value,
        updated: std::time::Instant::now(),
    }
}

#[test]
fn tab_progress_follows_the_active_pane() {
    let mut ws = workspace(&[2, 1]);
    let panes = ws.tabs()[0].tree.leaves();
    let reported = progress(10);
    ws.pane_mut(panes[0]).unwrap().progress = Some(reported);
    // The active pane, the last one split off, has none.
    assert_eq!(ws.tab_progress(0), None);
    assert_eq!(ws.pane_progress(panes[0]), Some(reported));
    assert!(ws.focus(panes[0]));
    assert_eq!(ws.tab_progress(0), Some(reported));
    assert_eq!(ws.tab_progress(1), None);
    assert_eq!(ws.tab_progress(5), None);
}

#[test]
fn hidden_progress_reads_none() {
    let mut ws = workspace(&[1]);
    let id = ws.active_pane_id().unwrap();
    ws.pane_mut(id).unwrap().progress = Some(progress(30));
    ws.set_progress_shown(false);
    assert_eq!(ws.tab_progress(0), None);
    assert_eq!(ws.pane_progress(id), None);
    assert!(!ws.progress_on_screen(id));
    // Shown again, the pane's current progress is back.
    ws.set_progress_shown(true);
    assert_eq!(ws.tab_progress(0).map(|p| p.value), Some(30));
}

#[test]
fn progress_is_on_screen_on_the_pane_or_its_tab() {
    let mut ws = workspace(&[2, 2]);
    let first = ws.tabs()[0].tree.leaves();
    let second = ws.tabs()[1].tree.leaves();
    // Both panes of the shown tab are on screen.
    assert!(ws.progress_on_screen(first[0]));
    assert!(ws.progress_on_screen(first[1]));
    // In a hidden tab, only the active pane shows, on its tab.
    assert!(ws.progress_on_screen(second[1]));
    assert!(!ws.progress_on_screen(second[0]));
    // A pane hidden by a zoom still shows on its tab when active.
    assert!(ws.focus(first[0]));
    assert!(ws.toggle_zoom());
    assert!(!ws.progress_on_screen(first[1]));
}

#[test]
fn tab_bar_area_is_taken_from_its_edge() {
    let window = Rect::from_size(800, 600);
    let area = |position: TabBarPosition| position.content_area(window, 30.0);
    let rect = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    assert_eq!(area(TabBarPosition::Top), rect(0.0, 30.0, 800.0, 570.0));
    assert_eq!(area(TabBarPosition::Bottom), rect(0.0, 0.0, 800.0, 570.0));
    assert_eq!(area(TabBarPosition::Left), rect(30.0, 0.0, 770.0, 600.0));
    assert_eq!(area(TabBarPosition::Right), rect(0.0, 0.0, 770.0, 600.0));
    for position in [
        TabBarPosition::Top,
        TabBarPosition::Bottom,
        TabBarPosition::Left,
        TabBarPosition::Right,
    ] {
        assert_eq!(position.content_area(window, 0.0), window);
    }
    // A bar thicker than the window leaves an empty area, never a negative one.
    let narrow = Rect::from_size(20, 600);
    assert_eq!(TabBarPosition::Left.content_area(narrow, 30.0).width, 0.0);

    // The window below a 40 px banner strip.
    let window = Rect {
        x: 0.0,
        y: 40.0,
        width: 800.0,
        height: 560.0,
    };
    let area = |position: TabBarPosition| position.content_area(window, 30.0);
    assert_eq!(area(TabBarPosition::Top), rect(0.0, 70.0, 800.0, 530.0));
    assert_eq!(area(TabBarPosition::Bottom), rect(0.0, 40.0, 800.0, 530.0));
    assert_eq!(area(TabBarPosition::Left), rect(30.0, 40.0, 770.0, 560.0));
    assert_eq!(area(TabBarPosition::Right), rect(0.0, 40.0, 770.0, 560.0));
}

#[test]
fn configured_position_maps_to_the_bar_edge() {
    assert_eq!(TabBarPosition::from(TabPosition::Top), TabBarPosition::Top);
    assert_eq!(
        TabBarPosition::from(TabPosition::Bottom),
        TabBarPosition::Bottom
    );
    assert_eq!(
        TabBarPosition::from(TabPosition::Left),
        TabBarPosition::Left
    );
    assert_eq!(
        TabBarPosition::from(TabPosition::Right),
        TabBarPosition::Right
    );
    assert!(TabBarPosition::Left.is_vertical() && TabBarPosition::Right.is_vertical());
    assert!(!TabBarPosition::Top.is_vertical() && !TabBarPosition::Bottom.is_vertical());
}

fn broadcast_ids(ws: &Workspace<Fake>, index: usize) -> Vec<u64> {
    ws.tabs()[index].broadcast.iter().map(|id| id.0).collect()
}

#[test]
fn ctrl_click_toggles_a_pane_and_brings_the_active_one_only_when_adding_another() {
    let mut ws = workspace(&[3]);
    let active = ws.active_pane_id().unwrap();
    let other = PaneId((active.0 + 1) % 3);
    assert!(ws.toggle_broadcast_click(other));
    assert!(ws.is_broadcast(active) && ws.is_broadcast(other));
    assert_eq!(ws.broadcast_count(0), 2);
    // Clicking it again removes only that pane.
    assert!(ws.toggle_broadcast_click(other));
    assert!(ws.is_broadcast(active) && !ws.is_broadcast(other));

    // The active pane alone.
    let mut ws = workspace(&[3]);
    assert!(ws.toggle_broadcast_click(active));
    assert_eq!(ws.broadcast_count(0), 1);
    assert!(ws.is_broadcast(active));

    // Removing a pane does not bring the active one.
    let mut ws = workspace(&[3]);
    ws.toggle_broadcast(other);
    assert!(ws.toggle_broadcast_click(other));
    assert_eq!(ws.broadcast_count(0), 0);
    assert!(!ws.toggle_broadcast_click(PaneId(99)));
}

#[test]
fn ctrl_click_on_the_only_pane_of_a_tab_does_not_broadcast() {
    let mut ws = workspace(&[1]);
    let only = ws.active_pane_id().unwrap();
    assert!(!ws.takes_broadcast_click(only));
    assert!(!ws.toggle_broadcast_click(only));
    assert!(!ws.is_broadcast(only));

    // A pane left alone in the set can still be taken out.
    ws.toggle_broadcast(only);
    assert!(ws.takes_broadcast_click(only));
    assert!(ws.toggle_broadcast_click(only));
    assert!(!ws.is_broadcast(only));
}

#[test]
fn a_new_tab_and_a_split_start_without_broadcast() {
    let mut ws = workspace(&[2]);
    assert_eq!(ws.broadcast_count(0), 0);
    ws.toggle_broadcast_all();
    let id = ws.split(Axis::Vertical, geometry(), |_| Some(Fake::default()));
    assert!(!ws.is_broadcast(id.unwrap()));
    assert_eq!(ws.broadcast_count(0), 2);
}

#[test]
fn toggle_broadcast_adds_then_removes_a_pane() {
    let mut ws = workspace(&[2, 1]);
    assert!(ws.toggle_broadcast(PaneId(1)));
    assert!(ws.is_broadcast(PaneId(1)));
    assert!(!ws.is_broadcast(PaneId(0)));
    assert_eq!(ws.broadcast_count(0), 1);
    assert_eq!(ws.broadcast_count(1), 0);
    assert!(ws.toggle_broadcast(PaneId(1)));
    assert!(!ws.is_broadcast(PaneId(1)));
    assert!(!ws.toggle_broadcast(PaneId(99)));
    assert!(!ws.is_broadcast(PaneId(99)));
}

#[test]
fn toggle_broadcast_all_fills_the_shown_tab_then_empties_it() {
    let mut ws = workspace(&[3, 2]);
    assert!(ws.toggle_broadcast_all());
    assert_eq!(broadcast_ids(&ws, 0), vec![0, 1, 2]);
    assert_eq!(ws.broadcast_count(1), 0);
    // A partial set is emptied, not completed.
    assert!(ws.toggle_broadcast_all());
    assert_eq!(ws.broadcast_count(0), 0);
    ws.toggle_broadcast(PaneId(0));
    assert!(ws.toggle_broadcast_all());
    assert_eq!(ws.broadcast_count(0), 0);
    assert!(!Workspace::<Fake>::new().toggle_broadcast_all());
}

#[test]
fn input_targets_are_the_set_of_the_active_pane_with_it_first() {
    let mut ws = workspace(&[3]);
    assert_eq!(ws.input_targets(), vec![PaneId(2)]);
    assert!(Workspace::<Fake>::new().input_targets().is_empty());
    // A set the active pane is not in is ignored.
    ws.toggle_broadcast(PaneId(0));
    ws.toggle_broadcast(PaneId(1));
    assert_eq!(ws.input_targets(), vec![PaneId(2)]);
    ws.toggle_broadcast(PaneId(2));
    assert_eq!(ws.input_targets(), vec![PaneId(2), PaneId(0), PaneId(1)]);
    ws.focus(PaneId(1));
    assert_eq!(ws.input_targets(), vec![PaneId(1), PaneId(0), PaneId(2)]);
}

#[test]
fn input_targets_only_look_at_the_shown_tab_and_survive_a_zoom() {
    let mut ws = workspace(&[2, 2]);
    ws.toggle_broadcast_all();
    ws.toggle_zoom();
    assert_eq!(ws.input_targets().len(), 2);
    ws.select(1);
    assert_eq!(ws.input_targets(), vec![PaneId(3)]);
}

#[test]
fn closing_a_pane_removes_it_from_the_set() {
    let mut ws = workspace(&[3]);
    ws.toggle_broadcast_all();
    assert_eq!(ws.close_pane(PaneId(1)), Ok(()));
    assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
}

#[test]
fn detaching_a_pane_removes_it_from_the_set() {
    let mut ws = workspace(&[3]);
    ws.toggle_broadcast_all();
    assert!(ws.detach(PaneId(1)));
    assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
    assert_eq!(ws.broadcast_count(1), 0);
}

#[test]
fn moving_a_pane_across_tabs_leaves_the_source_set_and_joins_without_broadcast() {
    let mut ws = workspace(&[2, 2]);
    ws.toggle_broadcast_all();
    ws.select(1);
    ws.toggle_broadcast(PaneId(2));
    assert!(ws.move_pane(PaneId(0), PaneId(2), Direction::Right, geometry()));
    assert_eq!(broadcast_ids(&ws, 0), vec![1]);
    assert_eq!(broadcast_ids(&ws, 1), vec![2]);
    assert!(!ws.is_broadcast(PaneId(0)));
}

#[test]
fn moving_a_pane_within_its_tab_keeps_the_set() {
    let mut ws = workspace(&[3]);
    ws.toggle_broadcast(PaneId(0));
    ws.toggle_broadcast(PaneId(2));
    assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Left, geometry()));
    assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
}

#[test]
fn moving_the_last_pane_of_a_tab_does_not_carry_its_set_over() {
    let mut ws = workspace(&[2, 1]);
    ws.select(1);
    ws.toggle_broadcast(PaneId(2));
    assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Right, geometry()));
    assert_eq!(ws.tabs().len(), 1);
    assert_eq!(ws.broadcast_count(0), 0);
}

#[test]
fn swapping_keeps_the_set_within_a_tab_and_leaves_both_across_tabs() {
    let mut ws = workspace(&[3, 3]);
    // Tabs: [0, 1, 2] and [3, 4, 5].
    ws.toggle_broadcast_all();
    assert!(ws.swap_panes(PaneId(0), PaneId(1)));
    assert_eq!(broadcast_ids(&ws, 0), vec![0, 1, 2]);
    ws.select(1);
    ws.toggle_broadcast_all();
    assert!(ws.swap_panes(PaneId(0), PaneId(3)));
    assert_eq!(broadcast_ids(&ws, 0), vec![1, 2]);
    assert_eq!(broadcast_ids(&ws, 1), vec![4, 5]);
}

#[test]
fn moving_a_pane_to_a_new_tab_leaves_the_set_behind() {
    let mut ws = workspace(&[3]);
    ws.toggle_broadcast_all();
    assert!(ws.move_pane_to_new_tab(PaneId(1)));
    assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
    assert_eq!(ws.broadcast_count(1), 0);

    // The single pane of a tab.
    let mut ws = workspace(&[1, 1]);
    ws.toggle_broadcast(PaneId(0));
    assert!(ws.move_pane_to_new_tab(PaneId(0)));
    assert_eq!(ws.broadcast_count(0), 0);
    assert_eq!(ws.broadcast_count(1), 0);
    assert!(!ws.is_broadcast(PaneId(0)));
}

#[test]
fn a_private_pane_is_saved_and_restored_as_such() {
    let mut ws = workspace(&[1]);
    let id = ws.tabs()[0].active;
    ws.pane_mut(id).unwrap().private = true;
    let (tabs, _, _) = ws.snapshot();
    assert!(matches!(
        tabs[0].tree,
        NodeSnapshot::Pane { private: true, .. }
    ));
    let mut spawned = Vec::new();
    ws.append(&tabs, &[], 0, |_, saved| {
        spawned.push(saved.private);
        Some(Fake::default())
    });
    assert_eq!(spawned, [true]);
}

#[test]
fn the_color_of_a_tab_is_saved_and_restored_with_it() {
    let mut ws = workspace(&[1, 1]);
    let color = TabColor::Named(NamedTabColor::Blue);
    assert!(ws.set_tab_color(1, Some(color)));
    assert!(!ws.set_tab_color(1, Some(color)), "nothing changes");
    assert!(!ws.set_tab_color(2, Some(color)), "no such tab");
    let (tabs, _, active) = ws.snapshot();
    let colors: Vec<_> = tabs.iter().map(|tab| tab.color).collect();
    assert_eq!(colors, [None, Some(color)]);
    let restored = Workspace::restore(&tabs, &[], active, |_, _| Some(Fake::default()));
    assert_eq!(restored.tabs()[1].color, Some(color));
    assert!(ws.set_tab_color(1, None));
    assert_eq!(ws.tabs()[1].color, None);
}

#[test]
fn the_icon_of_a_tab_is_saved_and_restored_with_it() {
    let mut ws = workspace(&[1, 1]);
    let icon = TabIcon::Docker;
    assert!(ws.set_tab_icon(1, Some(icon)));
    assert!(!ws.set_tab_icon(1, Some(icon)), "nothing changes");
    assert!(!ws.set_tab_icon(2, Some(icon)), "no such tab");
    let (tabs, _, active) = ws.snapshot();
    let icons: Vec<_> = tabs.iter().map(|tab| tab.icon).collect();
    assert_eq!(icons, [None, Some(icon)]);
    let restored = Workspace::restore(&tabs, &[], active, |_, _| Some(Fake::default()));
    assert_eq!(restored.tabs()[1].icon, Some(icon));
    assert!(ws.set_tab_icon(1, None));
    assert_eq!(ws.tabs()[1].icon, None);
}
