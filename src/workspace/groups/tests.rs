use super::*;
use crate::terminal::PaneId;
use crate::terminal::tmux::layout::{Cell, Content};
use crate::workspace::closed::ClosedStack;
use crate::workspace::tests::{Fake, geometry, workspace};
use crate::workspace::tmux::WindowLayout;
use crate::workspace::tree::Axis;

/// The tabs as their rank of creation, those of a group between brackets after its name.
fn bar(ws: &Workspace<Fake>, ids: &[Uuid]) -> String {
    let mut text = String::new();
    let mut open = None;
    for (index, tab) in ws.tabs().iter().enumerate() {
        let rank = ids.iter().position(|&id| id == tab.id);
        let rank = rank.map_or_else(|| "+".to_owned(), |rank| rank.to_string());
        if open != tab.group {
            if open.is_some() {
                text.push(']');
            }
            if let Some(group) = tab.group.and_then(|id| ws.group(id)) {
                text.push_str(&group.name);
                text.push('[');
            }
            open = tab.group;
        }
        if index == ws.active_index() {
            text.push('*');
        }
        text.push_str(&rank);
        text.push(' ');
    }
    if open.is_some() {
        text.push(']');
    }
    text.replace(" ]", "] ").trim_end().to_owned()
}

/// A workspace of `count` single pane tabs, the first shown, and the ids of the tabs.
fn tabs(count: usize) -> (Workspace<Fake>, Vec<Uuid>) {
    let ws = workspace(&vec![1; count]);
    let ids = ws.tabs().iter().map(|tab| tab.id).collect();
    (ws, ids)
}

/// Groups the tabs `indices`, which are next to each other, as `name`.
fn group(ws: &mut Workspace<Fake>, indices: std::ops::Range<usize>, name: &str) -> Uuid {
    let id = ws.create_group(indices.start, name).unwrap();
    for index in indices.skip(1) {
        assert!(ws.add_to_group(index, id));
    }
    id
}

#[test]
fn a_new_group_has_a_unique_name_and_a_color_of_its_own() {
    let (mut ws, _) = tabs(4);
    let first = group(&mut ws, 0..1, " api ");
    let second = group(&mut ws, 1..2, "api");
    let third = group(&mut ws, 2..3, "api");
    let names: Vec<_> = [first, second, third]
        .map(|id| ws.group(id).unwrap().name.clone())
        .into();
    assert_eq!(names, ["api", "api 2", "api 3"]);
    assert_eq!(
        ws.group(first).unwrap().color,
        TabColor::Named(NamedTabColor::Red)
    );
    assert_eq!(
        ws.group(second).unwrap().color,
        TabColor::Named(NamedTabColor::Green)
    );
    assert_eq!(ws.create_group(3, "  "), None);
    assert_eq!(ws.create_group(9, "web"), None);
}

#[test]
fn renaming_and_coloring_a_group() {
    let (mut ws, _) = tabs(2);
    let api = group(&mut ws, 0..1, "api");
    let web = group(&mut ws, 1..2, "web");
    assert!(ws.rename_group(web, "api"));
    assert_eq!(ws.group(web).unwrap().name, "api 2");
    assert!(ws.rename_group(api, "api"), "its own name is free");
    assert_eq!(ws.group(api).unwrap().name, "api");
    assert!(!ws.rename_group(api, " "));
    assert!(!ws.rename_group(Uuid::nil(), "x"));
    let color = TabColor::Named(NamedTabColor::Cyan);
    assert!(ws.set_group_color(api, color));
    assert!(!ws.set_group_color(api, color), "nothing changes");
}

#[test]
fn a_group_keeps_its_tabs_together_and_goes_once_empty() {
    let (mut ws, ids) = tabs(5);
    let id = group(&mut ws, 0..3, "a");
    assert_eq!(bar(&ws, &ids), "a[*0 1 2] 3 4");
    assert!(ws.add_to_group(4, id));
    assert_eq!(bar(&ws, &ids), "a[*0 1 2 4] 3");
    assert!(!ws.add_to_group(0, id));
    // From inside, the tab goes after the group.
    assert!(ws.remove_from_group(1));
    assert_eq!(bar(&ws, &ids), "a[*0 2 4] 1 3");
    // From an end, it stays where it is.
    assert!(ws.remove_from_group(0));
    assert_eq!(bar(&ws, &ids), "*0 a[2 4] 1 3");
    assert!(!ws.remove_from_group(0));
    // A new group inside another one goes after it.
    assert!(ws.add_to_group(3, id));
    assert_eq!(bar(&ws, &ids), "*0 a[2 4 1] 3");
    group(&mut ws, 2..3, "b");
    assert_eq!(bar(&ws, &ids), "*0 a[2 1] b[4] 3");
    assert!(ws.ungroup(id));
    assert!(!ws.ungroup(id));
    assert_eq!(bar(&ws, &ids), "*0 2 1 b[4] 3");
    ws.close_pane(ws.tabs()[3].active).unwrap();
    assert!(ws.groups().is_empty());
}

#[test]
fn a_moved_tab_joins_keeps_or_leaves_its_group() {
    let (mut ws, ids) = tabs(6);
    group(&mut ws, 0..3, "a");
    group(&mut ws, 3..4, "b");
    assert_eq!(bar(&ws, &ids), "a[*0 1 2] b[3] 4 5");
    // Between two tabs of a group.
    assert!(ws.move_tab(4, 1));
    assert_eq!(bar(&ws, &ids), "a[*0 4 1 2] b[3] 5");
    // Next to its own group.
    assert!(ws.move_tab(1, 3));
    assert_eq!(bar(&ws, &ids), "a[*0 1 2 4] b[3] 5");
    // Away from it.
    assert!(ws.move_tab(3, 5));
    assert_eq!(bar(&ws, &ids), "a[*0 1 2] b[3] 5 4");
    // The only tab of a group keeps it anywhere outside another group.
    assert!(ws.move_tab(3, 5));
    assert_eq!(bar(&ws, &ids), "a[*0 1 2] 5 4 b[3]");
    // Before the first tab of a group, a tab does not join it.
    assert!(ws.move_tab(3, 0));
    assert_eq!(bar(&ws, &ids), "5 a[*0 1 2] 4 b[3]");
}

#[test]
fn the_keyboard_leaves_joins_and_jumps_over_groups() {
    let (mut ws, ids) = tabs(5);
    group(&mut ws, 1..3, "a");
    let b = group(&mut ws, 3..4, "b");
    ws.select(0);
    assert!(ws.move_active_tab(1));
    assert_eq!(bar(&ws, &ids), "a[*0 1 2] b[3] 4");
    assert!(ws.move_active_tab(1));
    assert_eq!(bar(&ws, &ids), "a[1 *0 2] b[3] 4");
    assert!(ws.move_active_tab(1));
    assert!(ws.move_active_tab(1));
    assert_eq!(bar(&ws, &ids), "a[1 2] *0 b[3] 4");
    assert!(ws.set_group_collapsed(b, true));
    assert!(ws.move_active_tab(1));
    assert_eq!(bar(&ws, &ids), "a[1 2] b[3] *0 4");
    assert!(ws.group(b).unwrap().collapsed);
    assert!(ws.move_active_tab(-1));
    assert_eq!(bar(&ws, &ids), "a[1 2] *0 b[3] 4");
    // At the end of the bar, a tab still leaves its group.
    let (mut ws, ids) = tabs(2);
    group(&mut ws, 0..2, "a");
    assert!(ws.move_active_tab(-1));
    assert_eq!(bar(&ws, &ids), "*0 a[1]");
    assert!(!ws.move_active_tab(-1));
}

#[test]
fn a_whole_group_moves_past_the_others() {
    let (mut ws, ids) = tabs(6);
    let a = group(&mut ws, 0..2, "a");
    group(&mut ws, 3..5, "b");
    assert!(!ws.move_group(a, 0));
    assert!(!ws.move_group(a, 2));
    assert!(!ws.move_group(a, 7));
    assert!(ws.move_group(a, 3));
    assert_eq!(bar(&ws, &ids), "2 a[*0 1] b[3 4] 5");
    // Dropped inside a group, it goes past it.
    assert!(ws.move_group(a, 4));
    assert_eq!(bar(&ws, &ids), "2 b[3 4] a[*0 1] 5");
    assert!(ws.move_group(a, 2));
    assert_eq!(bar(&ws, &ids), "2 a[*0 1] b[3 4] 5");
    assert!(ws.move_group(a, 6));
    assert_eq!(bar(&ws, &ids), "2 b[3 4] 5 a[*0 1]");
}

#[test]
fn collapsing_the_shown_group_shows_the_nearest_tab() {
    let (mut ws, ids) = tabs(4);
    let a = group(&mut ws, 1..3, "a");
    ws.select(2);
    assert!(ws.set_group_collapsed(a, true));
    assert!(!ws.set_group_collapsed(a, true));
    assert_eq!(bar(&ws, &ids), "0 a[1 2] *3");
    assert!(ws.is_tab_hidden(1));
    // Both neighbours as near: the one after.
    let (mut ws, ids) = tabs(3);
    let a = group(&mut ws, 1..2, "a");
    ws.select(1);
    assert!(ws.set_group_collapsed(a, true));
    assert_eq!(bar(&ws, &ids), "0 a[1] *2");
}

#[test]
fn a_group_is_not_collapsed_when_it_would_hide_every_tab() {
    let (mut ws, _) = tabs(3);
    let a = group(&mut ws, 0..2, "a");
    let b = group(&mut ws, 2..3, "b");
    ws.select(2);
    assert!(ws.set_group_collapsed(a, true));
    assert!(!ws.set_group_collapsed(b, true));
    assert!(!ws.group(b).unwrap().collapsed);
}

#[test]
fn going_to_a_hidden_tab_expands_its_group() {
    let (mut ws, _) = tabs(3);
    let a = group(&mut ws, 1..2, "a");
    let collapsed = |ws: &Workspace<Fake>| ws.group(a).unwrap().collapsed;
    let pane = ws.tabs()[1].active;
    type Go = fn(&mut Workspace<Fake>, PaneId);
    let ways: [(usize, Go); 4] = [
        (0, |ws, _| {
            ws.select(1);
        }),
        (0, |ws, _| ws.next()),
        (2, |ws, _| ws.previous()),
        (0, |ws, pane| {
            ws.focus(pane);
        }),
    ];
    for (from, go) in ways {
        ws.select(from);
        assert!(ws.set_group_collapsed(a, true));
        go(&mut ws, pane);
        assert_eq!(ws.active_index(), 1);
        assert!(!collapsed(&ws));
    }
    // Closing the shown tab may reveal a hidden one.
    ws.select(0);
    assert!(ws.set_group_collapsed(a, true));
    ws.close_pane(ws.tabs()[0].active).unwrap();
    assert!(!collapsed(&ws));
}

#[test]
fn a_detached_pane_stays_in_the_group_and_a_new_tab_does_not() {
    let mut ws = workspace(&[2, 1]);
    let ids: Vec<_> = ws.tabs().iter().map(|tab| tab.id).collect();
    group(&mut ws, 0..2, "a");
    let pane = ws.tabs()[0].active;
    assert!(ws.detach(pane));
    assert_eq!(bar(&ws, &ids), "a[0 *+ 1]");
    assert!(ws.move_pane_to_new_tab(pane));
    assert_eq!(bar(&ws, &ids), "a[0 1] *+");
    let id = ws.allocate_id();
    ws.new_tab(id, Fake::default());
    assert_eq!(ws.tabs()[3].group, None);
    let mut ws = workspace(&[2, 1]);
    let ids: Vec<_> = ws.tabs().iter().map(|tab| tab.id).collect();
    group(&mut ws, 0..2, "a");
    ws.split(Axis::Vertical, geometry(), |_| Some(Fake::default()))
        .unwrap();
    assert!(ws.move_pane_to_new_tab(ws.tabs()[0].active));
    assert_eq!(bar(&ws, &ids), "a[0 1] *+");
}

#[test]
fn moving_panes_between_tabs_keeps_the_group_of_the_target() {
    let mut ws = workspace(&[1, 2, 1]);
    let ids: Vec<_> = ws.tabs().iter().map(|tab| tab.id).collect();
    group(&mut ws, 1..3, "a");
    let pane = ws.tabs()[0].active;
    assert!(ws.move_pane_to_tab(pane, 1, geometry()));
    assert_eq!(bar(&ws, &ids), "a[*1 2]");
}

#[test]
fn a_tmux_tab_opened_inside_a_group_joins_it() {
    let (mut ws, ids) = tabs(2);
    let control = ws.tabs()[0].active;
    let cell = Cell {
        x: 0,
        y: 0,
        width: 80,
        height: 24,
        content: Content::Pane(1),
    };
    let insert = |ws: &mut Workspace<Fake>, window| {
        let id = ws.allocate_id();
        let layout = WindowLayout::new(&cell, &cell, &|_| Some(id)).unwrap();
        let panes = vec![(id, Fake::default())];
        assert!(ws.insert_tmux_tab((control, window), "w", layout, id, panes));
    };
    let a = group(&mut ws, 0..2, "a");
    insert(&mut ws, 1);
    assert_eq!(bar(&ws, &ids), "a[*0 + 1]");
    assert!(ws.remove_from_group(1));
    assert!(ws.ungroup(a));
    group(&mut ws, 0..1, "b");
    insert(&mut ws, 2);
    assert_eq!(bar(&ws, &ids), "b[*0] 1 + +");
    // A group of tmux tabs alone is not saved.
    let c = group(&mut ws, 2..4, "c");
    assert!(ws.group(c).is_some());
    let (saved, groups, _) = ws.snapshot();
    assert_eq!(saved.len(), 2);
    let names: Vec<_> = groups.iter().map(|group| group.name.as_str()).collect();
    assert_eq!(names, ["b"]);
}

#[test]
fn groups_are_saved_restored_and_appended() {
    let (mut ws, ids) = tabs(4);
    let a = group(&mut ws, 1..3, "a");
    assert!(ws.set_group_collapsed(a, true));
    let (saved, groups, active) = ws.snapshot();
    let mut restored = Workspace::restore(&saved, &groups, active, |_, _| Some(Fake::default()));
    assert_eq!(bar(&restored, &ids), "*0 a[1 2] 3");
    let opened = restored.groups()[0].clone();
    assert_ne!(opened.id, a, "a new id is drawn");
    assert_eq!((opened.color, opened.collapsed), (groups[0].color, true));
    // Appended once more, its name is made unique and both groups stay apart.
    assert!(restored.append(&saved, &groups, 1, |_, _| Some(Fake::default())));
    assert_eq!(bar(&restored, &ids), "0 a[1 2] 3 0 a 2[*1 2] 3");
    let collapsed: Vec<_> = restored
        .groups()
        .iter()
        .map(|group| group.collapsed)
        .collect();
    assert_eq!(collapsed, [true, false], "the shown tab is expanded");
}

#[test]
fn a_saved_group_is_gathered_and_an_unknown_one_ignored() {
    let (mut ws, ids) = tabs(4);
    group(&mut ws, 0..2, "a");
    let (mut saved, groups, _) = ws.snapshot();
    saved.swap(1, 2);
    saved[3].group = Some(Uuid::nil());
    let restored = Workspace::restore(&saved, &groups, 1, |_, _| Some(Fake::default()));
    assert_eq!(bar(&restored, &ids), "a[0 1] *2 3");
    // A group none of whose panes could be opened is not kept.
    let mut calls = 0;
    let restored = Workspace::restore(&saved, &groups, 0, |_, _| {
        calls += 1;
        (calls % 2 == 0).then(Fake::default)
    });
    assert_eq!(restored.tabs().len(), 2);
    assert!(restored.tabs().iter().all(|tab| tab.group.is_none()));
    assert!(restored.groups().is_empty());
}

#[test]
fn a_reopened_tab_goes_back_to_its_group() {
    let (mut ws, ids) = tabs(4);
    let a = group(&mut ws, 1..3, "a");
    let mut closed = ClosedStack::default();
    let close = |ws: &mut Workspace<Fake>, closed: &mut ClosedStack, index: usize| {
        let pane = ws.tabs()[index].active;
        closed.push(ws.closed_pane(pane));
        ws.close_pane(pane).unwrap();
    };
    let reopen = |ws: &mut Workspace<Fake>, closed: &mut ClosedStack| {
        closed
            .reopen(ws, geometry(), |_, _| Some(Fake::default()))
            .unwrap();
    };
    close(&mut ws, &mut closed, 2);
    reopen(&mut ws, &mut closed);
    assert_eq!(bar(&ws, &ids), "0 a[1 *2] 3");
    // The group went with its last tab: it opens again.
    close(&mut ws, &mut closed, 2);
    close(&mut ws, &mut closed, 1);
    assert!(ws.group(a).is_none());
    reopen(&mut ws, &mut closed);
    reopen(&mut ws, &mut closed);
    assert_eq!(bar(&ws, &ids), "0 a[1 *2] 3");
    assert_eq!(ws.group(a).map(|group| group.name.as_str()), Some("a"));
}

#[test]
fn a_tab_placed_in_the_bar_takes_the_group_asked_for() {
    let (mut ws, ids) = tabs(4);
    let api = group(&mut ws, 1..3, "api");

    assert!(ws.place_tab(3, 1, Some(api)));
    assert_eq!(bar(&ws, &ids), "*0 api[3 1 2]");
    // The first tab of a group leaves it without moving.
    assert!(ws.place_tab(1, 1, None));
    assert_eq!(bar(&ws, &ids), "*0 3 api[1 2]");
    assert!(!ws.place_tab(1, 1, None));
    assert!(!ws.place_tab(9, 0, None));
}

#[test]
fn a_group_can_collapse_while_another_tab_stays_shown() {
    let (mut ws, _) = tabs(3);
    let api = group(&mut ws, 0..2, "api");
    assert!(ws.can_collapse(api));
    assert!(ws.add_to_group(2, api));
    assert!(!ws.can_collapse(api));
}
