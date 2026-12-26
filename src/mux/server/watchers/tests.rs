use super::*;

fn windows(windows: &[(u64, Option<u64>)]) -> Windows {
    windows
        .iter()
        .map(|&(id, client)| {
            (
                WindowId(id),
                (Uuid::from_u128(id.into()), client.map(ClientId)),
            )
        })
        .collect()
}

fn told(before: &[(u64, Option<u64>)], after: &[(u64, Option<u64>)]) -> Vec<(u128, Change)> {
    window_events(&windows(before), &windows(after))
        .into_iter()
        .map(|event| (event.window.as_u128(), event.change))
        .collect()
}

#[test]
fn a_window_opens_detaches_and_closes_once() {
    let open = [(1, Some(1))];
    let detached = [(1, None)];
    assert_eq!(told(&[], &open), [(1, Change::WindowOpened)]);
    assert_eq!(told(&open, &open), []);
    assert_eq!(told(&open, &detached), [(1, Change::WindowDetached)]);
    assert_eq!(told(&detached, &detached), []);
    assert_eq!(told(&detached, &open), [(1, Change::WindowOpened)]);
    assert_eq!(told(&open, &[]), [(1, Change::WindowClosed)]);
    assert_eq!(told(&detached, &[]), [(1, Change::WindowClosed)]);
}

#[test]
fn a_window_taken_back_during_the_turn_is_told_detached_then_opened() {
    assert_eq!(
        told(&[(1, Some(1))], &[(1, Some(2))]),
        [(1, Change::WindowDetached), (1, Change::WindowOpened)]
    );
}

#[test]
fn a_watch_wants_the_types_it_asked_or_all_of_them() {
    let watch = |kinds| Watch { request: 1, kinds };
    assert!(watch(vec![]).wants(EventKind::TabOpened));
    assert!(watch(vec![EventKind::TabOpened]).wants(EventKind::TabOpened));
    assert!(!watch(vec![EventKind::TabOpened]).wants(EventKind::TabClosed));
}
