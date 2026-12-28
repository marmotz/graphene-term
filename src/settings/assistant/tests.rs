use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::*;
use crate::assistant::provider::Locality;
use crate::config::{AiAuth, AiModel};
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

fn line((name, value): (&str, &str)) -> HeaderLine {
    HeaderLine {
        name: name.to_owned(),
        value: value.to_owned(),
        secret: false,
    }
}

fn secret_line(name: &str, value: &str) -> HeaderLine {
    HeaderLine {
        secret: true,
        ..line((name, value))
    }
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
        .map(line)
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
    .map(line)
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
        headers: Vec::new(),
        forgotten: Vec::new(),
    };
    assert!(!format!("{input:?} {op:?}").contains("sk-secret"));
}

#[test]
fn a_secret_header_keeps_its_value_out_of_the_provider_and_the_logs() {
    let mut form = api_form();
    form.headers = vec![secret_line("Authorization", " token-value ")];
    assert_eq!(form.problems(false), []);
    let provider = form.provider();
    assert!(provider.headers.is_empty());
    assert_eq!(
        provider.secret_headers.iter().collect::<Vec<_>>(),
        ["Authorization"]
    );
    assert_eq!(
        form.secret_values(),
        [("Authorization".to_owned(), Secret::new("token-value"))]
    );
    assert!(!format!("{form:?} {provider:?}").contains("token-value"));

    // Saved: the field is empty, and keeps what is stored.
    let shown = Form::of("work", &provider);
    assert_eq!(shown.headers, [secret_line("Authorization", "")]);
    assert!(shown.problems(false).is_empty());
    assert!(shown.secret_values().is_empty());
    assert!(!shown.modified());
    assert!(shown.forgotten_headers().is_empty());

    for (headers, forgotten) in [
        (Vec::new(), vec!["Authorization"]),
        (vec![line(("x-a", "1"))], vec!["Authorization"]),
        // Unticked, the value is typed again in clear.
        (vec![line(("Authorization", ""))], vec!["Authorization"]),
        // Header names ignore case: it is the same entry.
        (vec![secret_line("authorization", "")], Vec::new()),
    ] {
        let form = Form {
            headers,
            ..shown.clone()
        };
        assert_eq!(form.forgotten_headers(), forgotten);
    }
    let cli = Form {
        kind: AiProviderType::Codex,
        ..shown
    };
    assert_eq!(cli.forgotten_headers(), ["Authorization"]);
    assert!(cli.secret_values().is_empty());
}

#[test]
fn a_new_secret_header_needs_a_value_which_can_be_sent() {
    let mut form = api_form();
    form.headers = vec![secret_line("x-a", "")];
    assert_eq!(
        form.problems(false),
        [Problem::Header(ValueError::NotEmpty)]
    );
    form.headers = vec![secret_line("x-a", "é")];
    assert_eq!(
        form.problems(false),
        [Problem::Header(ValueError::HeaderValue)]
    );
    form.headers = vec![secret_line("host", "1")];
    assert_eq!(
        form.problems(false),
        [Problem::Header(ValueError::HeaderReserved)]
    );
    form.headers = vec![line(("x-a", "1")), secret_line("X-A", "2")];
    assert_eq!(
        form.problems(false),
        [Problem::Header(ValueError::HeaderTwice)]
    );
}

#[test]
fn the_keychain_is_changed_off_the_ui_thread() {
    let (replies, receiver) = replies();
    let keychain = FakeKeychain::default();
    let done = |result| Reply::Key {
        name: "work".into(),
        result,
    };
    change_keychain(
        keychain.clone(),
        "work".into(),
        vec![
            ("work".into(), Secret::new("key")),
            ("work/x-a".into(), Secret::new("value")),
        ],
        Vec::new(),
        Some(replies.clone()),
    );
    assert_eq!(next(&receiver), done(Ok(KeyDone::Stored)));
    assert_eq!(keychain.read("work/x-a"), Ok(Secret::new("value")));
    // An entry that was not there is as removed.
    change_keychain(
        keychain.clone(),
        "work".into(),
        Vec::new(),
        vec!["work/x-a".into(), "work/x-b".into()],
        Some(replies),
    );
    assert_eq!(next(&receiver), done(Ok(KeyDone::Removed)));
    assert_eq!(keychain.read("work/x-a"), Err(KeychainError::Missing));
    assert_eq!(keychain.read("work"), Ok(Secret::new("key")));
}

#[test]
fn a_keychain_that_fails_is_reported() {
    let (replies, receiver) = replies();
    change_keychain(
        FakeKeychain::failing(KeychainError::Unavailable),
        "work".into(),
        vec![("work".into(), Secret::new("key"))],
        Vec::new(),
        Some(replies),
    );
    assert_eq!(
        next(&receiver),
        Reply::Key {
            name: "work".into(),
            result: Err(KeychainError::Unavailable)
        }
    );
}

#[test]
fn what_was_typed_replaces_what_is_stored_for_a_test() {
    let stored = FakeKeychain::default();
    stored.write("work", &Secret::new("old")).unwrap();
    stored.write("work/x-a", &Secret::new("kept")).unwrap();
    let typed = Typed {
        typed: BTreeMap::from([("work".to_owned(), Secret::new("new"))]),
        stored: Box::new(stored),
    };
    assert_eq!(typed.read("work"), Ok(Secret::new("new")));
    assert_eq!(typed.read("work/x-a"), Ok(Secret::new("kept")));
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
        assert!(
            tested("work", &table, None, Vec::new()).is_some(),
            "{kind:?}"
        );
        assert!(tested("work", &table, Some(Secret::new("k")), Vec::new()).is_some());
    }
}

#[test]
fn the_models_need_an_api_and_an_address_but_no_model_name() {
    let form = Form {
        model: String::new(),
        ..api_form()
    };
    assert!(form.can_load_models(false));
    // A new provider may not be named yet, but not take the name of another one.
    let mut new = Form {
        original: None,
        name: String::new(),
        ..form.clone()
    };
    assert!(new.can_load_models(false));
    new.name = "taken".into();
    assert!(!new.can_load_models(true));
    let wrong = Form {
        base_url: "http://example.com".into(),
        ..form.clone()
    };
    assert!(!wrong.can_load_models(false));
    let command = Form {
        kind: AiProviderType::ClaudeCode,
        ..form
    };
    assert!(!command.can_load_models(false));
}

#[test]
fn the_offered_models_are_trimmed_kept_for_a_command_and_named_once() {
    let line = |name: &str, images| AiModel {
        name: name.to_owned(),
        images,
    };
    let mut form = Form::new();
    form.name = "cli".to_owned();
    form.models = vec![
        line(" opus ", true),
        line("  ", true),
        line("sonnet", false),
    ];
    let provider = form.provider();
    assert_eq!(provider.models, [line("opus", true), line("sonnet", false)]);
    assert_eq!(Form::of("cli", &provider).models, provider.models);
    assert_eq!(form.problems(false), []);
    form.models.push(line("opus", false));
    assert_eq!(form.problems(false), [Problem::ModelTwice]);
}
