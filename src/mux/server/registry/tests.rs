use super::*;

const A: ClientId = ClientId(1);
const B: ClientId = ClientId(2);

fn pane(id: u64) -> ServerPaneId {
    ServerPaneId(id)
}

/// A window of `client` holding `panes`.
fn window_with(registry: &mut Registry, client: ClientId, panes: &[u64]) -> WindowId {
    let window = registry.create(client, 0);
    for &id in panes {
        assert!(registry.add_pane(window, pane(id)));
    }
    window
}

#[test]
fn created_windows_are_attached_to_their_client_with_new_ids() {
    let mut registry = Registry::new();
    let first = registry.create(A, 0);
    let second = registry.create(B, 0);
    assert_ne!(first, second);
    assert_eq!(registry.window_of(A), Some(first));
    assert_eq!(registry.window_of(B), Some(second));
    assert!(registry.detached().is_empty());
}

#[test]
fn detaching_keeps_a_window_with_panes() {
    let mut registry = Registry::new();
    let window = window_with(&mut registry, A, &[1, 2]);
    registry.set_layout(A, "{\"tabs\":1}".into());
    registry.detach(A, 42);
    assert_eq!(registry.window_of(A), None);
    assert_eq!(
        registry.detached(),
        vec![DetachedWindow {
            id: window,
            detached_at_ms: 42,
            layout: "{\"tabs\":1}".into(),
            panes: vec![pane(1), pane(2)],
        }]
    );
}

#[test]
fn a_window_keeps_its_uuid_when_detached_then_attached() {
    let mut registry = Registry::new();
    let window = window_with(&mut registry, A, &[1]);
    let other = window_with(&mut registry, B, &[2]);
    let uuid = registry.get(window).unwrap().uuid;
    assert_eq!(uuid.get_version_num(), 7);
    assert_ne!(uuid, registry.get(other).unwrap().uuid);
    registry.detach(A, 10);
    assert_eq!(registry.get(window).unwrap().uuid, uuid);
    assert_eq!(registry.attach(window, A, 20), Ok(()));
    assert_eq!(registry.get(window).unwrap().uuid, uuid);
}

#[test]
fn detaching_drops_an_empty_window() {
    let mut registry = Registry::new();
    let window = registry.create(A, 0);
    registry.detach(A, 42);
    assert_eq!(registry.get(window), None);
    assert!(registry.detached().is_empty());
}

#[test]
fn detaching_a_client_without_window_changes_nothing() {
    let mut registry = Registry::new();
    let window = window_with(&mut registry, A, &[1]);
    registry.detach(B, 42);
    assert_eq!(registry.window_of(A), Some(window));
}

#[test]
fn detached_windows_come_most_recent_first() {
    let mut registry = Registry::new();
    let old = window_with(&mut registry, A, &[1]);
    registry.detach(A, 10);
    let new = window_with(&mut registry, A, &[2]);
    registry.detach(A, 20);
    let tie = window_with(&mut registry, A, &[3]);
    registry.detach(A, 20);
    let order: Vec<_> = registry.detached().iter().map(|window| window.id).collect();
    assert_eq!(order, vec![tie, new, old]);
}

#[test]
fn a_detached_window_can_be_attached_by_one_client() {
    let mut registry = Registry::new();
    let window = window_with(&mut registry, A, &[1]);
    registry.detach(A, 10);
    assert_eq!(registry.attach(window, B, 20), Ok(()));
    assert_eq!(registry.window_of(B), Some(window));
    assert_eq!(registry.attach(window, A, 30), Err(AttachError::Taken));
    assert_eq!(registry.attach(window, B, 30), Ok(()));
    assert_eq!(
        registry.attach(WindowId(99), A, 30),
        Err(AttachError::Unknown)
    );
}

#[test]
fn attaching_or_creating_detaches_the_previous_window() {
    let mut registry = Registry::new();
    let first = window_with(&mut registry, A, &[1]);
    registry.detach(A, 10);
    let second = window_with(&mut registry, A, &[2]);
    assert_eq!(registry.attach(first, A, 20), Ok(()));
    assert_eq!(registry.window_of(A), Some(first));
    assert_eq!(registry.get(second).unwrap().client, None);
    assert_eq!(registry.get(second).unwrap().detached_at_ms, 20);
    let third = registry.create(A, 30);
    assert_eq!(registry.window_of(A), Some(third));
    assert_eq!(registry.get(first).unwrap().client, None);
}

#[test]
fn panes_are_found_with_their_window_and_client() {
    let mut registry = Registry::new();
    let window = window_with(&mut registry, A, &[1, 2]);
    assert_eq!(registry.window_of_pane(pane(2)), Some(window));
    assert_eq!(registry.client_of_pane(pane(2)), Some(A));
    assert_eq!(registry.window_of_pane(pane(3)), None);
    registry.detach(A, 10);
    assert_eq!(registry.client_of_pane(pane(2)), None);
    assert!(!registry.add_pane(WindowId(99), pane(3)));
}

#[test]
fn removing_the_last_pane_drops_a_detached_window_only() {
    let mut registry = Registry::new();
    let attached = window_with(&mut registry, A, &[1]);
    registry.remove_pane(pane(1));
    assert_eq!(registry.get(attached).unwrap().panes, vec![]);
    let detached = window_with(&mut registry, B, &[2, 3]);
    registry.detach(B, 10);
    registry.remove_pane(pane(2));
    assert_eq!(registry.get(detached).unwrap().panes, vec![pane(3)]);
    registry.remove_pane(pane(3));
    assert_eq!(registry.get(detached), None);
}

#[test]
fn closing_forgets_the_window_and_returns_its_panes() {
    let mut registry = Registry::new();
    let window = window_with(&mut registry, A, &[1, 2]);
    assert_eq!(registry.close(window), vec![pane(1), pane(2)]);
    assert_eq!(registry.window_of(A), None);
    assert_eq!(registry.close(window), vec![]);
}

#[test]
fn a_layout_needs_an_attached_window() {
    let mut registry = Registry::new();
    assert!(!registry.set_layout(A, "x".into()));
    let window = registry.create(A, 0);
    assert!(registry.set_layout(A, "x".into()));
    assert_eq!(registry.get(window).unwrap().layout, "x");
}

#[test]
fn the_detached_windows_are_counted() {
    let mut registry = Registry::new();
    assert_eq!(registry.detached_count(), 0);
    window_with(&mut registry, A, &[1]);
    window_with(&mut registry, B, &[2]);
    assert_eq!(registry.detached_count(), 0);
    registry.detach(A, 1);
    assert_eq!(registry.detached_count(), 1);
    registry.detach(B, 2);
    assert_eq!(registry.detached_count(), 2);
}

#[test]
fn stopping_all_closes_the_detached_windows_only() {
    let mut registry = Registry::new();
    let kept = window_with(&mut registry, A, &[1]);
    window_with(&mut registry, B, &[2, 3]);
    registry.detach(B, 1);
    let other = window_with(&mut registry, ClientId(3), &[4]);
    registry.detach(ClientId(3), 2);
    assert_eq!(registry.detached_count(), 2);

    let mut panes = registry.close_detached();
    panes.sort();
    assert_eq!(panes, vec![pane(2), pane(3), pane(4)]);
    assert_eq!(registry.detached_count(), 0);
    assert!(registry.get(other).is_none());
    assert_eq!(registry.window_of(A), Some(kept));
    assert_eq!(registry.get(kept).unwrap().panes, vec![pane(1)]);
    assert!(registry.close_detached().is_empty());
}

#[test]
fn split_off_panes_go_to_a_new_detached_window() {
    let mut registry = Registry::new();
    let source = window_with(&mut registry, A, &[1, 2, 3]);
    let moved = registry
        .split_off(A, &[pane(3), pane(1)], "tab".into(), 7)
        .unwrap();
    assert_ne!(moved, source);
    assert_eq!(registry.window_of(A), Some(source));
    assert_eq!(registry.get(source).unwrap().panes, vec![pane(2)]);
    assert_eq!(
        registry.detached(),
        vec![DetachedWindow {
            id: moved,
            detached_at_ms: 7,
            layout: "tab".into(),
            panes: vec![pane(3), pane(1)],
        }]
    );
    assert_ne!(
        registry.get(moved).unwrap().uuid,
        registry.get(source).unwrap().uuid
    );
}

#[test]
fn a_window_that_gave_all_its_panes_stays_for_its_client() {
    let mut registry = Registry::new();
    let source = window_with(&mut registry, A, &[1]);
    registry.split_off(A, &[pane(1)], String::new(), 0).unwrap();
    assert!(registry.get(source).unwrap().panes.is_empty());
    assert_eq!(registry.window_of(A), Some(source));
}

#[test]
fn only_the_panes_of_its_window_are_split_off() {
    let mut registry = Registry::new();
    let source = window_with(&mut registry, A, &[1]);
    window_with(&mut registry, B, &[2]);
    for panes in [
        &[][..],
        &[pane(2)],
        &[pane(1), pane(2)],
        &[pane(1), pane(1)],
    ] {
        assert_eq!(
            registry.split_off(A, panes, String::new(), 0),
            Err(MoveError::NotOwned),
            "{panes:?}"
        );
    }
    assert_eq!(
        registry.split_off(ClientId(9), &[pane(1)], String::new(), 0),
        Err(MoveError::NoWindow)
    );
    assert_eq!(registry.get(source).unwrap().panes, vec![pane(1)]);
    assert!(registry.detached().is_empty());
}

#[test]
fn merging_adds_the_panes_and_keeps_the_target_attached() {
    let mut registry = Registry::new();
    window_with(&mut registry, A, &[1, 2]);
    let target = window_with(&mut registry, B, &[3]);
    let moved = registry.split_off(A, &[pane(2)], String::new(), 0).unwrap();
    assert_eq!(registry.merge(moved, B), Ok(vec![pane(2)]));
    assert_eq!(registry.window_of(B), Some(target));
    assert_eq!(registry.get(target).unwrap().panes, vec![pane(3), pane(2)]);
    assert!(registry.get(moved).is_none());
    assert!(registry.detached().is_empty());
}

#[test]
fn only_a_detached_window_is_merged() {
    let mut registry = Registry::new();
    let first = window_with(&mut registry, A, &[1]);
    let second = window_with(&mut registry, B, &[2]);
    assert_eq!(registry.merge(first, B), Err(MoveError::Taken));
    assert_eq!(registry.merge(second, B), Err(MoveError::Taken));
    assert_eq!(registry.merge(WindowId(99), B), Err(MoveError::Unknown));
    assert_eq!(registry.merge(first, ClientId(9)), Err(MoveError::NoWindow));
    assert_eq!(registry.get(second).unwrap().panes, vec![pane(2)]);
}
