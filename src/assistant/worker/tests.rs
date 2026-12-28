use super::*;

struct Fake(Vec<Event>);

impl Provider for Fake {
    fn locality(&self) -> crate::assistant::provider::Locality {
        crate::assistant::provider::Locality::Local
    }

    fn run(&self, _: &Request, _: &Cancel, emit: &mut dyn FnMut(Event)) {
        self.0.iter().cloned().for_each(emit);
    }
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

/// The events `relay` hands over for `events`, all there before it starts.
fn relayed(events: &[Event], cancel: &Cancel) -> Vec<Event> {
    let (sender, receiver) = mpsc::channel();
    for event in events {
        sender.send(event.clone()).expect("listening");
    }
    drop(sender);
    let mut relayed = Vec::new();
    relay(&receiver, cancel, Duration::from_secs(60), &mut |event| {
        relayed.push(event);
    });
    relayed
}

#[test]
fn texts_close_in_time_are_handed_over_together() {
    let events = [text("a"), text("b"), Event::Done];
    assert_eq!(
        relayed(&events, &Cancel::default()),
        [text("ab"), Event::Done]
    );
}

#[test]
fn a_text_does_not_wait_for_the_next_event() {
    let (sender, receiver) = mpsc::channel();
    let (seen, events) = mpsc::channel();
    let thread = thread::spawn(move || {
        relay(&receiver, &Cancel::default(), GROUP, &mut |event| {
            seen.send(event).expect("listening");
        });
    });
    sender.send(text("a")).expect("listening");
    let first = events.recv_timeout(Duration::from_secs(10));
    assert_eq!(first, Ok(text("a")));
    sender.send(Event::Done).expect("listening");
    assert_eq!(events.recv(), Ok(Event::Done));
    thread.join().expect("relay");
}

#[test]
fn a_provider_without_a_last_event_is_interrupted() {
    assert_eq!(
        relayed(&[text("a")], &Cancel::default()),
        [text("a"), Event::Failed(Failure::Interrupted)]
    );
}

#[test]
fn nothing_is_handed_over_once_cancelled() {
    let cancel = Cancel::default();
    cancel.cancel();
    assert_eq!(relayed(&[text("a"), Event::Done], &cancel), []);
}

#[test]
fn a_request_runs_on_its_thread() {
    let (seen, events) = mpsc::channel();
    let request = Request {
        session: uuid::Uuid::nil(),
        system: String::new(),
        messages: Vec::new(),
    };
    let provider = Box::new(Fake(vec![text("a"), Event::Done]));
    spawn(provider, request, Cancel::default(), move |event| {
        seen.send(event).expect("listening");
    })
    .expect("a thread");
    let events: Vec<_> = events.iter().collect();
    assert_eq!(events, [text("a"), Event::Done]);
}
