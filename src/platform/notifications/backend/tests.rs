use super::*;

#[test]
fn the_channel_hands_over_the_commands_in_order() {
    let (notifier, receiver) = Notifier::channel();
    notifier.send(Command::Badge(2));
    notifier.send(Command::Close { pane: PaneId(1) });
    assert_eq!(receiver.try_recv(), Ok(Command::Badge(2)));
    assert_eq!(receiver.try_recv(), Ok(Command::Close { pane: PaneId(1) }));
}

#[test]
fn a_stopped_backend_or_none_is_ignored() {
    Notifier::null().send(Command::Badge(1));
    let (notifier, receiver) = Notifier::channel();
    drop(receiver);
    notifier.send(Command::Badge(1));
}
