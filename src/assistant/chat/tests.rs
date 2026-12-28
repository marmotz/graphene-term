use super::*;
use crate::assistant::{Action, Draft};

fn ask(chat: &mut Chat, question: &str) {
    let mut draft = Draft::new(Action::Ask, None);
    draft.question = question.to_owned();
    chat.conversation.set_draft(Some(draft));
}

#[test]
fn a_request_is_started_fed_and_finished() {
    let mut chat = Chat::default();
    assert!(chat.start(&Choice::of("a")).is_none(), "no draft");
    ask(&mut chat, "why?");
    let sending = chat.start(&Choice::of("a")).expect("sent");
    assert_eq!(sending.messages.len(), 1);
    assert!(chat.is_running());
    chat.receive(sending.id, Event::Text("because".into()));
    chat.receive(sending.id, Event::Done);
    assert!(!chat.is_running());
    assert_eq!(chat.conversation.messages().len(), 2);
}

#[test]
fn cancelling_or_dropping_stops_the_request() {
    let mut chat = Chat::default();
    ask(&mut chat, "why?");
    let sending = chat.start(&Choice::of("a")).expect("sent");
    chat.cancel();
    assert!(sending.cancel.is_cancelled());
    assert_eq!(chat.conversation.state(), &State::Cancelled);

    let sending = chat.start(&Choice::of("a")).expect("the draft came back");
    drop(chat);
    assert!(sending.cancel.is_cancelled());
}

#[test]
fn the_history_is_shown_after_a_change_of_provider() {
    let mut chat = Chat::default();
    assert!(!chat.shows_history(&Choice::of("a")));
    ask(&mut chat, "why?");
    let sending = chat.start(&Choice::of("a")).expect("sent");
    chat.receive(sending.id, Event::Text("because".into()));
    chat.receive(sending.id, Event::Done);
    assert!(!chat.shows_history(&Choice::of("a")));
    assert!(chat.shows_history(&Choice::of("b")));
}

#[test]
fn a_conversation_keeps_its_session() {
    let mut chat = Chat::default();
    ask(&mut chat, "why?");
    let first = chat.start(&Choice::of("a")).expect("sent");
    chat.receive(first.id, Event::Text("because".into()));
    chat.receive(first.id, Event::Done);
    ask(&mut chat, "and?");
    assert_eq!(
        chat.start(&Choice::of("b")).expect("sent").session,
        first.session
    );
    let mut other = Chat::default();
    ask(&mut other, "why?");
    assert_ne!(
        other.start(&Choice::of("a")).expect("sent").session,
        first.session
    );
}

#[test]
fn a_failure_is_kept() {
    let mut chat = Chat::default();
    ask(&mut chat, "why?");
    let sending = chat.start(&Choice::of("a")).expect("sent");
    chat.receive(sending.id, Event::Failed(Failure::Refused));
    assert_eq!(chat.conversation.state(), &State::Failed(Failure::Refused));
}

#[test]
fn the_history_is_shown_after_a_change_of_model() {
    let mut chat = Chat::default();
    ask(&mut chat, "why?");
    let sending = chat.start(&Choice::of("a")).expect("sent");
    chat.receive(sending.id, Event::Text("because".into()));
    chat.receive(sending.id, Event::Done);
    let other = Choice {
        model: Some("big".into()),
        ..Choice::of("a")
    };
    assert!(chat.shows_history(&other));
    assert!(!chat.shows_history(&Choice::of("a")));
}
