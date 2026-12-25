use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::*;
use crate::assistant::provider::Locality;
use crate::config::AiAuth;
use crate::platform::keychain::fake::FakeKeychain;

fn replies() -> (Replies, Receiver<Reply>) {
    let (sender, receiver) = mpsc::channel();
    let replies: Replies = Arc::new(move |reply| {
        let _sent = sender.send(reply);
    });
    (replies, receiver)
}

fn next(receiver: &Receiver<Reply>) -> Reply {
    receiver.recv_timeout(Duration::from_secs(5)).unwrap()
}

fn api_form() -> Form {
    Form {
        name: "work".into(),
        kind: AiProviderType::Anthropic,
        model: "model".into(),
        ..Form::new()
    }
}

#[test]
fn a_form_gives_back_the_provider_it_shows() {
    let provider = api_form().provider();
    let form = Form::of("work", &provider);
    assert_eq!(form.provider(), provider);
    assert!(!form.modified());
    assert!(form.problems(true).is_empty());
}

#[test]
fn the_keys_of_the_other_type_and_the_blank_ones_are_left_out() {
    let form = Form {
        base_url: " https://example.com ".into(),
        api_key_env: "  ".into(),
        command: "/usr/bin/claude".into(),
        ..api_form()
    };
    let provider = form.provider();
    assert_eq!(provider.base_url.as_deref(), Some("https://example.com"));
    assert_eq!(provider.api_key_env, None);
    assert_eq!(provider.command, None);
    let cli = Form {
        kind: AiProviderType::Codex,
        ..form
    }
    .provider();
    assert_eq!(cli.base_url, None);
    assert_eq!(cli.command.as_deref(), Some("/usr/bin/claude"));
}

#[test]
fn the_key_header_follows_the_type_unless_chosen() {
    let mut form = api_form();
    assert_eq!(form.provider().auth, None);
    form.auth = Some(AiAuth::Bearer);
    assert_eq!(form.provider().auth, Some(AiAuth::Bearer));
    assert_eq!(
        Form::of("work", &form.provider()).auth,
        Some(AiAuth::Bearer)
    );
    form.kind = AiProviderType::ClaudeCode;
    assert_eq!(form.provider().auth, None);
}

#[test]
fn the_header_lines_give_the_table_and_their_problems() {
    let mut form = api_form();
    form.headers = [(" x-a ", " 1 "), ("", ""), ("x-b", "{session_id}")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into();
    assert_eq!(form.problems(false), []);
    let provider = form.provider();
    assert_eq!(
        provider.headers.into_iter().collect::<Vec<_>>(),
        [("x-a", "1"), ("x-b", "{session_id}")]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
    let shown = Form::of("work", &form.provider());
    assert_eq!(shown.headers.len(), 2);
    assert!(!shown.modified());

    form.headers = [
        ("authorization", "1"),
        ("", "1"),
        ("x-a", "1"),
        ("X-A", "2"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .into();
    assert_eq!(
        form.problems(false),
        [
            ValueError::HeaderSecret,
            ValueError::HeaderName,
            ValueError::HeaderTwice
        ]
        .map(Problem::Header)
    );
    form.kind = AiProviderType::Codex;
    assert_eq!(form.problems(false), []);
    assert!(form.provider().headers.is_empty());
}

#[test]
fn what_is_wrong_with_a_form_is_listed() {
    let form = Form {
        name: "a b".into(),
        model: String::new(),
        base_url: "http://example.com".into(),
        api_key_env: "sk-123".into(),
        ..api_form()
    };
    assert_eq!(
        form.problems(false),
        [
            Problem::Name(ValueError::ProviderName),
            Problem::Model,
            Problem::Address(ValueError::RemoteHttp),
            Problem::KeyVariable,
        ]
    );
    assert_eq!(api_form().problems(true), [Problem::NameTaken]);
    assert!(
        Form {
            name: "claude".into(),
            ..Form::new()
        }
        .problems(false)
        .is_empty()
    );
}

#[test]
fn a_typed_key_is_trimmed_and_never_shown() {
    let input = KeyInput("  sk-secret  ".into());
    assert_eq!(input.secret().unwrap().expose(), "sk-secret");
    assert_eq!(KeyInput("  ".into()).secret(), None);
    let op = AssistantOp::Save {
        name: "work".into(),
        provider: Box::new(api_form().provider()),
        key: input.secret(),
    };
    assert!(!format!("{input:?} {op:?}").contains("sk-secret"));
}

#[test]
fn a_key_is_stored_then_removed_off_the_ui_thread() {
    let (replies, receiver) = replies();
    store_key(
        FakeKeychain::default(),
        "work".into(),
        Secret::new("key"),
        replies.clone(),
    );
    assert_eq!(
        next(&receiver),
        Reply::Key {
            name: "work".into(),
            result: Ok(KeyDone::Stored)
        }
    );
    // A key that was not there is as removed.
    remove_key(
        FakeKeychain::default(),
        "work".into(),
        Some(replies.clone()),
    );
    assert_eq!(
        next(&receiver),
        Reply::Key {
            name: "work".into(),
            result: Ok(KeyDone::Removed)
        }
    );
}

#[test]
fn a_keychain_that_fails_is_reported() {
    let (replies, receiver) = replies();
    store_key(
        FakeKeychain::failing(KeychainError::Unavailable),
        "work".into(),
        Secret::new("key"),
        replies,
    );
    assert_eq!(
        next(&receiver),
        Reply::Key {
            name: "work".into(),
            result: Err(KeychainError::Unavailable)
        }
    );
}

/// Answers with `end`, after checking that only the fixed text is sent.
struct Fake(Event);

impl Provider for Fake {
    fn locality(&self) -> Locality {
        Locality::Local
    }

    fn run(&self, request: &Request, _: &Cancel, emit: &mut dyn FnMut(Event)) {
        assert_eq!(request.system, TEST_SYSTEM);
        assert_eq!(request.messages.len(), 1);
        assert_eq!(request.messages[0].content, TEST_PROMPT);
        emit(Event::Text("OK".into()));
        emit(self.0.clone());
    }
}

#[test]
fn a_test_replies_with_its_outcome() {
    for (end, result) in [
        (Event::Done, Ok(())),
        (Event::Failed(Failure::Refused), Err(Failure::Refused)),
    ] {
        let (replies, receiver) = replies();
        test(Box::new(Fake(end)), 7, Cancel::default(), replies);
        assert_eq!(next(&receiver), Reply::Test { id: 7, result });
    }
}

#[test]
fn a_cancelled_test_replies_nothing() {
    let (replies, receiver) = replies();
    let cancel = Cancel::default();
    cancel.cancel();
    test(Box::new(Fake(Event::Done)), 1, cancel, replies);
    assert!(receiver.recv_timeout(Duration::from_secs(5)).is_err());
}

#[test]
fn every_type_of_provider_can_be_tested() {
    for kind in AiProviderType::VALUES.map(|(_, kind)| kind) {
        let table = Form { kind, ..api_form() }.provider();
        assert!(tested("work", &table, None).is_some(), "{kind:?}");
        assert!(tested("work", &table, Some(Secret::new("k"))).is_some());
    }
}
