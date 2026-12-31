use super::*;
use crate::renderer::chrome::tab_bar::{TabBarHit, UiMetrics};
use crate::terminal::progress::ProgressState;

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};
const RED: Rgb = Rgb { r: 200, g: 0, b: 0 };
const BLUE: Rgb = Rgb { r: 0, g: 0, b: 200 };

fn group(id: u128, tabs: Range<usize>, collapsed: bool) -> BarGroup {
    BarGroup {
        id: Uuid::from_u128(id),
        name: "api".to_owned(),
        color: RED,
        collapsed,
        tabs,
        badge: 0,
        error: None,
    }
}

fn bar_on(position: TabBarPosition, count: usize, groups: Vec<BarGroup>) -> TabBarLayout {
    let window = Rect {
        x: 0.0,
        y: 0.0,
        width: 2000.0,
        height: 900.0,
    };
    let titles: Vec<String> = (0..count).map(|index| format!("tab {index}")).collect();
    let mut bar = TabBarLayout::new(window, position, &titles, 0, METRICS);
    bar.set_groups(groups);
    bar
}

fn bar(count: usize, groups: Vec<BarGroup>) -> TabBarLayout {
    bar_on(TabBarPosition::Top, count, groups)
}

fn indices(bar: &TabBarLayout) -> Vec<usize> {
    bar.tabs.iter().map(|tab| tab.index).collect()
}

fn placed(to: usize, group: Option<u128>) -> TabDrop {
    TabDrop::Place {
        to,
        group: group.map(Uuid::from_u128),
    }
}

/// Where tab `index` starts along the bar.
fn at(bar: &TabBarLayout, index: usize) -> f32 {
    bar.tab(index).unwrap().rect.x
}

#[test]
fn a_label_stands_before_the_tabs_of_its_group() {
    let bar = bar(3, vec![group(1, 1..3, false)]);
    let label = &bar.groups[0];

    assert_eq!(label.rect.x, at(&bar, 0) + bar.tab_width);
    assert_eq!(at(&bar, 1), label.rect.x + label.rect.width);
    assert_eq!(at(&bar, 2), at(&bar, 1) + bar.tab_width);
    assert_eq!(bar.new_tab.x, at(&bar, 2) + bar.tab_width);
    assert_eq!(label.count, None);
    assert!(label.name_width > 0.0);
}

#[test]
fn the_tabs_of_a_group_have_its_mark_on_their_bottom_edge() {
    let bar = bar(2, vec![group(1, 1..2, false)]);
    let tab = bar.tab(1).unwrap();
    let (line, color) = tab.line.unwrap();

    assert_eq!(color, RED);
    assert_eq!(
        (line.y + line.height, line.height),
        (tab.rect.y + tab.rect.height, 3.0)
    );
    assert_eq!(bar.tab(0).unwrap().line, None);
    assert_eq!(tab.group, Some(Uuid::from_u128(1)));
}

#[test]
fn the_progress_of_a_grouped_tab_stays_above_its_mark_even_while_dragged() {
    let mut bar = bar(2, vec![group(1, 1..2, false)]);
    let view = ProgressView {
        state: ProgressState::Normal,
        value: 50,
        offset: 0.0,
    };
    let colors = ProgressColors::resolve(
        &crate::theme::palette::Palette::default(),
        &alacritty_terminal::term::color::Colors::default(),
    );
    bar.set_progress(&[Some(view), Some(view)], colors);
    let bottom = |tab: &TabSlot| {
        let progress = tab.progress.unwrap().rect;
        progress.y + progress.height
    };

    let grouped = bar.tab(1).unwrap();
    assert_eq!(bottom(grouped), grouped.line.unwrap().0.y);
    let alone = bar.tab(0).unwrap();
    assert_eq!(bottom(alone), alone.rect.y + alone.rect.height);

    // Past the label of the group, the first tab joins it and takes its mark.
    let start = bar.groups[0].rect.x + bar.groups[0].rect.width - bar.tab_width;
    bar.dragged(0, start);
    let dragged = bar.tabs.last().unwrap();
    assert_eq!(bottom(dragged), dragged.line.unwrap().0.y);
}

#[test]
fn the_mark_is_on_the_outer_side_of_a_side_bar() {
    let right = bar_on(TabBarPosition::Right, 1, vec![group(1, 0..1, false)]);
    let tab = right.tab(0).unwrap();
    let (line, _) = tab.line.unwrap();

    assert_eq!(line.x + line.width, tab.rect.x + tab.rect.width);
    let label = &right.groups[0];
    assert_eq!(tab.rect.y, label.rect.y + label.rect.height);
    assert_eq!(label.rect.width, tab.rect.width);
}

#[test]
fn a_collapsed_group_hides_its_tabs_behind_a_count() {
    let mut collapsed = group(1, 1..3, true);
    collapsed.badge = 4;
    collapsed.error = Some((
        ProgressView {
            state: ProgressState::Error,
            value: 50,
            offset: 0.0,
        },
        ProgressColors::resolve(
            &crate::theme::palette::Palette::default(),
            &alacritty_terminal::term::color::Colors::default(),
        ),
    ));
    let bar = bar(4, vec![collapsed]);
    let label = &bar.groups[0];

    assert_eq!(indices(&bar), [0, 3]);
    assert_eq!(
        label.count.as_ref().map(|count| count.0.as_str()),
        Some("2")
    );
    assert_eq!(
        label.pill.as_ref().map(|pill| pill.label.as_str()),
        Some("4")
    );
    let progress = label.progress.unwrap();
    assert_eq!(progress.rect.y + progress.rect.height, label.line.y);
    assert_eq!(at(&bar, 3), label.rect.x + label.rect.width);
}

#[test]
fn what_is_added_to_tabs_follows_their_index() {
    let mut bar = bar(4, vec![group(1, 1..3, true)]);
    bar.set_badges(&[0, 1, 2, 3]);
    bar.set_private(&[false, true, false, true]);
    bar.set_colors(&[None, Some(RED), None, Some(BLUE)]);

    assert_eq!(bar.tab(3).unwrap().badge, 3);
    assert!(bar.tab(3).unwrap().private.is_some());
    assert_eq!(bar.tab(3).unwrap().color, Some(BLUE));
    assert!(bar.tab(0).unwrap().private.is_none());
}

#[test]
fn hit_finds_the_label_and_the_workspace_index() {
    let bar = bar(3, vec![group(1, 0..2, true)]);
    let label = bar.groups[0].rect;
    let tab = bar.tab(2).unwrap().rect;

    assert_eq!(
        bar.hit(label.x + 1.0, label.y + 1.0),
        Some(TabBarHit::Group(Uuid::from_u128(1)))
    );
    assert_eq!(bar.hit(tab.x + 1.0, tab.y + 1.0), Some(TabBarHit::Tab(2)));
}

#[test]
fn long_labels_leave_room_to_the_tabs() {
    let groups = (0..10)
        .map(|index| BarGroup {
            name: "a very long name of group".to_owned(),
            ..group(index, index as usize..index as usize + 1, false)
        })
        .collect();
    let bar = bar(10, groups);

    assert!(bar.tab_width >= 80.0);
    assert!(bar.new_tab_menu.x + bar.new_tab_menu.width <= bar.rect.width);
}

#[test]
fn a_tab_dropped_after_a_label_joins_the_group_first() {
    let layout = bar(4, vec![group(1, 1..3, false)]);
    let target = layout.groups[0].rect.x;

    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged(3, at(&layout, 1)), placed(1, Some(1)));
    assert!(dragged.tabs.last().unwrap().line.is_some());

    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged(3, target), placed(1, None));
}

#[test]
fn a_tab_dropped_between_tabs_of_a_group_joins_it() {
    let mut layout = bar(4, vec![group(1, 1..3, false)]);
    let start = at(&layout, 2);

    assert_eq!(
        layout.dragged(0, start - layout.tab_width),
        placed(1, Some(1))
    );
}

#[test]
fn a_tab_of_a_group_leaves_it_past_its_label_or_its_last_neighbour() {
    let layout = bar(4, vec![group(1, 1..3, false)]);
    let label = layout.groups[0].rect.x;

    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged(1, label), placed(1, None));
    assert_eq!(dragged.tabs.last().unwrap().line, None);

    // Next to its group still: it stays in it.
    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged(1, at(&layout, 2)), placed(2, Some(1)));

    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged(1, at(&layout, 3)), placed(3, None));
}

#[test]
fn the_only_tab_of_a_group_takes_it_along() {
    let mut layout = bar(3, vec![group(1, 0..1, false)]);

    assert_eq!(layout.dragged(0, 5000.0), placed(2, Some(1)));
    assert!(layout.groups.is_empty());
    assert!(layout.tabs.last().unwrap().line.is_some());
}

#[test]
fn a_tab_dropped_on_a_collapsed_label_joins_it() {
    let layout = bar(4, vec![group(1, 1..3, true)]);
    let label = layout.groups[0].clone();

    let mut dragged = layout.clone();
    let drop = dragged.dragged(3, label.rect.x + label.rect.width / 2.0);
    assert_eq!(drop, TabDrop::Join(label.id));
    assert!(dragged.groups[0].target);

    // Past the label, it goes after the hidden tabs, in no group.
    let mut dragged = layout.clone();
    assert_eq!(
        dragged.dragged(0, label.rect.x + label.rect.width - layout.tab_width),
        placed(2, None)
    );
}

#[test]
fn a_dragged_group_goes_between_groups_and_tabs_of_none() {
    let layout = bar(5, vec![group(1, 1..3, false), group(2, 3..5, false)]);
    let first = Uuid::from_u128(1);

    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged_group(first, 0.0), Some(0));
    assert_eq!(dragged.lifted_group, Some(first));

    // Anywhere over the other group, it goes before or after it.
    let other = layout.groups[1].rect.x;
    let mut dragged = layout.clone();
    assert_eq!(dragged.dragged_group(first, other + 500.0), Some(5));
    let second = &dragged.groups[1];
    assert!(second.rect.x < dragged.groups[0].rect.x);
}

#[test]
fn the_places_for_a_tab_of_another_window_skip_the_inside_of_labels() {
    let bar = bar(4, vec![group(1, 1..3, false)]);
    let gaps = bar.gaps();
    let ranks: Vec<usize> = gaps.iter().map(|&(_, index)| index).collect();

    assert_eq!(ranks, [0, 1, 2, 3, 4]);
    assert_eq!(bar.insertion_index(bar.groups[0].rect.x), 1);
    assert_eq!(bar.insertion_index(at(&bar, 2) + 5.0), 2);
    assert_eq!(bar.insertion_index(5000.0), 4);
}
