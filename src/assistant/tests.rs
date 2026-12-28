use super::*;
use crate::assistant::image::tests::image;

fn asking(question: &str) -> Conversation {
    let mut conversation = Conversation::default();
    let mut draft = Draft::new(Action::Ask, None);
    draft.question = question.to_owned();
    conversation.set_draft(Some(draft));
    conversation
}

fn contents(conversation: &Conversation) -> Vec<(Role, &str)> {
    conversation
        .messages()
        .iter()
        .map(|message| (message.role, message.content.as_str()))
        .collect()
}

#[test]
fn an_answer_is_received_then_kept() {
    let mut conversation = asking("why?");
    let id = conversation.send().expect("sent");
    assert_eq!(conversation.state(), &State::Running(id));
    assert!(conversation.draft().is_none());
    conversation.receive(id, "be");
    conversation.receive(id, "cause");
    assert_eq!(conversation.answer(), "because");
    conversation.finish(id);
    assert_eq!(conversation.state(), &State::Idle);
    assert_eq!(conversation.answer(), "");
    assert_eq!(
        contents(&conversation),
        [(Role::User, "why?"), (Role::Assistant, "because")]
    );
}

#[test]
fn nothing_is_sent_without_draft_or_text_or_while_running() {
    assert!(Conversation::default().send().is_none());
    assert!(asking("  ").send().is_none());
    let mut conversation = asking("a");
    let id = conversation.send().expect("sent");
    conversation.set_draft(Some(Draft::new(Action::Explain, None)));
    assert!(conversation.send().is_none());
    conversation.finish(id);
    assert!(conversation.send().is_some());
}

#[test]
fn a_failure_without_answer_gives_the_draft_back() {
    let mut conversation = asking("why?");
    let id = conversation.send().expect("sent");
    conversation.fail(id, Failure::Interrupted);
    assert_eq!(conversation.state(), &State::Failed(Failure::Interrupted));
    assert!(conversation.messages().is_empty());
    assert_eq!(
        conversation.draft().map(|d| d.question.as_str()),
        Some("why?")
    );
    assert!(conversation.send().is_some());
}

#[test]
fn a_cancelled_answer_keeps_what_came_and_ignores_the_rest() {
    let mut conversation = asking("why?");
    let id = conversation.send().expect("sent");
    conversation.receive(id, "be");
    conversation.cancel();
    conversation.receive(id, "cause");
    conversation.finish(id);
    conversation.fail(id, Failure::Refused);
    assert_eq!(conversation.state(), &State::Cancelled);
    assert_eq!(
        contents(&conversation),
        [(Role::User, "why?"), (Role::Assistant, "be")]
    );
}

#[test]
fn events_of_an_older_request_are_ignored() {
    let mut conversation = asking("a");
    let old = conversation.send().expect("sent");
    conversation.cancel();
    let new = conversation.send().expect("sent again");
    assert_ne!(old, new);
    conversation.receive(old, "stale");
    conversation.finish(old);
    assert_eq!(conversation.answer(), "");
    assert_eq!(conversation.state(), &State::Running(new));
}

#[test]
fn the_preview_is_what_gets_sent_and_secrets_can_be_restored() {
    let mut conversation = asking("is TOKEN=abcdef valid?");
    let preview = conversation.preview().expect("a draft");
    assert_eq!(preview.content, "is TOKEN=[secret 1] valid?");
    assert_eq!(preview.secrets, BTreeSet::from([1]));
    assert_eq!(preview.masker.value(1), Some("abcdef"));
    if let Some(draft) = conversation.draft_mut() {
        draft.restored.insert(1);
    }
    conversation.send().expect("sent");
    assert_eq!(
        contents(&conversation),
        [(Role::User, "is TOKEN=abcdef valid?")]
    );
}

#[test]
fn a_context_is_masked_with_the_question() {
    let mut conversation = Conversation::default();
    let context = Context::selection("PASSWORD=hunter22".into(), None, None);
    let mut draft = Draft::new(Action::Explain, Some(context));
    draft.question = "is hunter22 weak?".into();
    conversation.set_draft(Some(draft));
    let preview = conversation.preview().expect("a draft");
    assert!(!preview.content.contains("hunter22"), "{}", preview.content);
    assert!(preview.content.contains("is [secret 1] weak?"));
}

#[test]
fn images_follow_the_question_and_come_back_with_the_draft() {
    let mut conversation = Conversation::default();
    assert!(!conversation.holds_images());
    conversation.attach(image()).expect("attached");
    conversation.replace_draft(Draft::new(Action::Explain, None));
    let draft = conversation.draft().expect("a draft");
    assert_eq!((draft.action, draft.images.len()), (Action::Explain, 1));
    let id = conversation.send().expect("sent");
    conversation.fail(id, Failure::Refused);
    assert_eq!(conversation.draft().map(|d| d.images.len()), Some(1));
    let id = conversation.send().expect("sent");
    conversation.receive(id, "seen");
    conversation.finish(id);
    assert_eq!(conversation.messages()[0].images.len(), 1);
    assert!(conversation.holds_images(), "resent with the next question");
    conversation.remove_images();
    assert!(!conversation.holds_images());
}

#[test]
fn a_question_and_a_request_take_a_limited_number_of_images() {
    let mut conversation = Conversation::default();
    let mut attached = 0;
    while attached < image::MAX_PER_REQUEST {
        for _ in 0..image::MAX_PER_QUESTION {
            conversation.attach(image()).expect("attached");
            attached += 1;
        }
        assert_eq!(conversation.attach(image()), Err(ImageError::TooMany));
        if let Some(draft) = conversation.draft_mut() {
            draft.question = "what?".into();
        }
        let id = conversation.send().expect("sent");
        conversation.receive(id, "that");
        conversation.finish(id);
    }
    assert_eq!(conversation.attach(image()), Err(ImageError::TooMany));
}
