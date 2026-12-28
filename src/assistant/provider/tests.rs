use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use super::*;
use crate::config::AiModel;
use crate::platform::keychain::fake::FakeKeychain;

/// A request as a test server received it.
pub(super) struct Received {
    pub path: String,
    /// The head, lowercase.
    head: String,
    pub body: String,
}

/// Serves `respond(path)` to each connection, the raw HTTP response.
pub(super) fn serve(
    respond: impl Fn(&str) -> String + Send + 'static,
) -> (String, mpsc::Receiver<Received>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = format!("http://{}", listener.local_addr().expect("address"));
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).expect("read") == 0 || line == "\r\n" {
                    break;
                }
                let line = line.to_ascii_lowercase();
                if let Some(value) = line.strip_prefix("content-length:") {
                    length = value.trim().parse().expect("length");
                }
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).expect("body");
            let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
            let response = respond(&path);
            // Kept only if the test still listens.
            sender
                .send(Received {
                    path,
                    head,
                    body: String::from_utf8(body).expect("utf-8"),
                })
                .ok();
            // The client may be gone already.
            reader.get_mut().write_all(response.as_bytes()).ok();
        }
    });
    (address, receiver)
}

fn response(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub(super) fn stream(events: &[&str]) -> String {
    let body: String = events
        .iter()
        .map(|data| format!("data: {data}\n\n"))
        .collect();
    response("200 OK", "content-type: text/event-stream\r\n", &body)
}

fn provider(kind: AiProviderType, base_url: &str) -> AiProvider {
    AiProvider {
        kind,
        model: Some("model".to_owned()),
        base_url: Some(base_url.to_owned()),
        api_key_env: None,
        auth: None,
        headers: Default::default(),
        secret_headers: Default::default(),
        command: None,
        preview: AiPreview::Auto,
        models: Vec::new(),
    }
}

fn keychain(key: Option<&str>) -> Box<FakeKeychain> {
    let keychain = FakeKeychain::default();
    if let Some(key) = key {
        keychain
            .write("name", &Secret::new(key))
            .expect("fake keychain");
    }
    Box::new(keychain)
}

fn api(kind: AiProviderType, base_url: &str, key: Option<&str>) -> Api {
    Api::new("name", &provider(kind, base_url), keychain(key)).expect("an API")
}

use crate::assistant::image::tests::image;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

const SESSION: Uuid = Uuid::from_u128(7);

fn request() -> Request {
    let message = |role, content: &str| Message {
        role,
        content: content.to_owned(),
        images: Vec::new(),
    };
    Request {
        session: SESSION,
        system: "system".to_owned(),
        messages: vec![
            message(Role::User, "first"),
            message(Role::Assistant, ""),
            message(Role::User, "second"),
        ],
    }
}

fn run(api: &Api) -> Vec<Event> {
    let mut events = Vec::new();
    api.run(&request(), &Cancel::default(), &mut |event| {
        events.push(event);
    });
    events
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

const OPENAI_TEXT: &str = r#"{"choices":[{"delta":{"content":"Hé"},"finish_reason":null}]}"#;
const OPENAI_STOP: &str = r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#;
const ANTHROPIC_TEXT: &str =
    r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hé"}}"#;
const ANTHROPIC_STOP: &str = r#"{"type":"message_stop"}"#;

#[test]
fn an_openai_request_is_sent_and_its_stream_read() {
    let (url, received) = serve(|_| stream(&[OPENAI_TEXT, OPENAI_STOP, "[DONE]"]));
    let api = api(
        AiProviderType::OpenAi,
        &format!("{url}/v1/"),
        Some("the-key"),
    );
    assert_eq!(run(&api), [text("Hé"), Event::Done]);
    let received = received.recv().expect("a request");
    assert_eq!(received.path, "/v1/chat/completions");
    assert!(received.head.contains("authorization: bearer the-key"));
    let body: Value = serde_json::from_str(&received.body).expect("json");
    assert_eq!(
        body,
        serde_json::json!({
            "model": "model",
            "stream": true,
            "messages": [
                {"role": "system", "content": "system"},
                {"role": "user", "content": "first"},
                {"role": "user", "content": "second"},
            ],
        })
    );
}

#[test]
fn an_anthropic_request_is_sent_and_its_stream_read() {
    let (url, received) = serve(|_| {
        stream(&[
            r#"{"type":"message_start"}"#,
            r#"{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"?"}}"#,
            ANTHROPIC_TEXT,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#,
            ANTHROPIC_STOP,
        ])
    });
    let api = api(AiProviderType::Anthropic, &url, Some("the-key"));
    assert_eq!(run(&api), [text("Hé"), Event::Done]);
    let received = received.recv().expect("a request");
    assert_eq!(received.path, "/v1/messages");
    assert!(received.head.contains("x-api-key: the-key"));
    assert!(received.head.contains("anthropic-version: 2026-10-21"));
    let body: Value = serde_json::from_str(&received.body).expect("json");
    assert_eq!(body["max_tokens"], 16_000);
    assert_eq!(body["system"], "system");
    assert_eq!(body["messages"].as_array().map(Vec::len), Some(2));
    for refused in ["temperature", "top_p", "top_k"] {
        assert!(body.get(refused).is_none());
    }
}

#[test]
fn the_key_goes_in_the_chosen_header() {
    let cases = [
        (
            AiProviderType::OpenAi,
            AiAuth::XApiKey,
            "x-api-key: the-key",
        ),
        (
            AiProviderType::Anthropic,
            AiAuth::Bearer,
            "authorization: bearer the-key",
        ),
    ];
    for (kind, auth, sent) in cases {
        let (url, received) = serve(|_| stream(&["[DONE]"]));
        let table = AiProvider {
            auth: Some(auth),
            ..provider(kind, &url)
        };
        let api = Api::new("name", &table, keychain(Some("the-key"))).expect("an API");
        run(&api);
        let received = received.recv().expect("a request");
        assert!(received.head.contains(sent), "{}", received.head);
        assert_eq!(received.head.matches("the-key").count(), 1);
    }
}

#[test]
fn a_recorded_stream_gives_the_same_events_wherever_it_is_cut() {
    for (steps, events) in [
        (
            openai::steps as fn(&str) -> Vec<Step>,
            [OPENAI_TEXT, OPENAI_STOP],
        ),
        (anthropic::steps, [ANTHROPIC_TEXT, ANTHROPIC_STOP]),
    ] {
        let bytes: String = events
            .iter()
            .map(|data| format!("data: {data}\r\n\r\n"))
            .collect();
        for cut in 0..=bytes.len() {
            let (first, second) = bytes.as_bytes().split_at(cut);
            let mut seen = Vec::new();
            read_stream(first.chain(second), steps, &Cancel::default(), &mut |e| {
                seen.push(e);
            });
            assert_eq!(seen, [text("Hé"), Event::Done], "cut at {cut}");
        }
    }
}

#[test]
fn an_http_error_keeps_a_masked_and_cut_detail() {
    for code in [401, 429] {
        let (url, _received) = serve(move |_| {
            let message = format!("bad key the-key TOKEN=abcdef {}", "x".repeat(600));
            let body = serde_json::json!({"error": {"message": message}});
            response(&format!("{code} Error"), "", &body.to_string())
        });
        let events = run(&api(AiProviderType::OpenAi, &url, Some("the-key")));
        let [Event::Failed(Failure::Status { code: got, detail })] = &events[..] else {
            panic!("unexpected events: {events:?}");
        };
        assert_eq!(*got, code);
        assert!(detail.starts_with("bad key [key] TOKEN=[secret 1] x"));
        assert_eq!(detail.chars().count(), DETAIL_CHARS);
    }
}

#[test]
fn a_redirect_is_not_followed() {
    let (elsewhere, followed) = serve(|_| stream(&["[DONE]"]));
    let (url, received) = serve(move |_| {
        let location = format!("location: {elsewhere}/\r\n");
        response("307 Temporary Redirect", &location, "")
    });
    let events = run(&api(AiProviderType::Anthropic, &url, Some("the-key")));
    assert_eq!(events, [Event::Failed(Failure::Redirected)]);
    assert!(received.recv().is_ok());
    assert!(followed.try_recv().is_err());
}

#[test]
fn what_ends_an_answer_early_is_reported() {
    let cases: [(AiProviderType, &[&str], Failure); 6] = [
        (AiProviderType::OpenAi, &[OPENAI_TEXT], Failure::Interrupted),
        (
            AiProviderType::OpenAi,
            &[
                OPENAI_TEXT,
                r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#,
            ],
            Failure::Truncated,
        ),
        (
            AiProviderType::OpenAi,
            &[
                OPENAI_TEXT,
                r#"{"choices":[{"delta":{},"finish_reason":"content_filter"}]}"#,
            ],
            Failure::Refused,
        ),
        (
            AiProviderType::Anthropic,
            &[
                ANTHROPIC_TEXT,
                r#"{"type":"message_delta","delta":{"stop_reason":"refusal"}}"#,
            ],
            Failure::Refused,
        ),
        (
            AiProviderType::Anthropic,
            &[
                ANTHROPIC_TEXT,
                r#"{"type":"message_delta","delta":{"stop_reason":"max_tokens"}}"#,
            ],
            Failure::Truncated,
        ),
        (
            AiProviderType::Anthropic,
            &[
                ANTHROPIC_TEXT,
                r#"{"type":"error","error":{"message":"overloaded"}}"#,
            ],
            Failure::Server("overloaded".to_owned()),
        ),
    ];
    for (kind, events, failure) in cases {
        let events: Vec<String> = events.iter().map(|&e| e.to_owned()).collect();
        let (url, _received) =
            serve(move |_| stream(&events.iter().map(String::as_str).collect::<Vec<_>>()));
        let seen = run(&api(kind, &url, None));
        assert_eq!(seen, [text("Hé"), Event::Failed(failure)]);
    }
}

#[test]
fn a_stream_without_done_after_its_end_is_complete() {
    let (url, _received) = serve(|_| stream(&[OPENAI_TEXT, OPENAI_STOP]));
    let events = run(&api(AiProviderType::OpenAi, &url, None));
    assert_eq!(events, [text("Hé"), Event::Done]);
}

#[test]
fn a_cancelled_request_tells_nothing_more() {
    let (url, _received) = serve(|_| stream(&[OPENAI_TEXT, OPENAI_TEXT, "[DONE]"]));
    let api = api(AiProviderType::OpenAi, &url, None);
    let cancel = Cancel::default();
    cancel.cancel();
    api.run(&request(), &cancel, &mut |event| {
        panic!("unexpected event: {event:?}");
    });
    let mut events = Vec::new();
    let body = format!("data: {OPENAI_TEXT}\n\n").repeat(2000);
    let cancel = Cancel::default();
    read_stream(body.as_bytes(), openai::steps, &cancel, &mut |event| {
        events.push(event);
        cancel.cancel();
    });
    // Only the events of the first read.
    assert!(events.len() < 200, "{}", events.len());
}

#[test]
fn the_key_comes_from_the_variable_then_the_keychain() {
    let remote = "https://api.example.com";
    let mut with_variable = api(AiProviderType::OpenAi, remote, Some("stored"));
    with_variable.api_key_env = Some("KEY".to_owned());
    with_variable.env = |name| (name == "KEY").then(|| " from-env\n".to_owned());
    let key = with_variable.key().expect("a key");
    assert_eq!(key.as_ref().map(Secret::expose), Some("from-env"));
    with_variable.env = |_| None;
    assert_eq!(
        run(&with_variable),
        [Event::Failed(Failure::MissingVariable("KEY".to_owned()))]
    );

    let stored = api(AiProviderType::OpenAi, remote, Some("stored"));
    let key = stored.key().expect("a key");
    assert_eq!(key.as_ref().map(Secret::expose), Some("stored"));

    let missing = api(AiProviderType::OpenAi, remote, None);
    assert_eq!(run(&missing), [Event::Failed(Failure::MissingKey)]);
    let local = api(AiProviderType::OpenAi, "http://localhost:1/v1", None);
    assert_eq!(local.key(), Ok(None));

    let failing = |error| {
        let keychain = Box::new(FakeKeychain::failing(error));
        let provider = provider(AiProviderType::OpenAi, "http://localhost:1");
        Api::new("name", &provider, keychain).expect("an API").key()
    };
    assert_eq!(failing(KeychainError::Unavailable), Ok(None));
    assert_eq!(
        failing(KeychainError::Locked),
        Err(Failure::Keychain(KeychainError::Locked))
    );
}

#[test]
fn an_api_has_the_public_address_of_its_type_and_a_command_is_none() {
    for (kind, public) in [
        (AiProviderType::OpenAi, "https://api.openai.com/v1"),
        (AiProviderType::Anthropic, "https://api.anthropic.com"),
    ] {
        let mut provider = provider(kind, "");
        provider.base_url = None;
        let api = Api::new("name", &provider, keychain(None)).expect("an API");
        assert_eq!(api.base_url, public);
        assert_eq!(api.locality(), Locality::Remote);
    }
    for kind in [AiProviderType::ClaudeCode, AiProviderType::Codex] {
        let provider = provider(kind, "");
        assert!(Api::new("name", &provider, keychain(None)).is_none());
    }
}

/// The locality of `model` on a server answering `tags` and `root`, each a status and a
/// body.
fn locality(model: &str, tags: (&'static str, &'static str), root: &'static str) -> Locality {
    let (url, _received) = serve(move |path| match path {
        "/api/tags" => response(tags.0, "", tags.1),
        _ => response("200 OK", "", root),
    });
    let mut api = api(AiProviderType::OpenAi, &format!("{url}/v1"), None);
    api.model = model.to_owned();
    api.locality()
}

#[test]
fn a_local_server_may_serve_a_remote_model() {
    const TAGS: &str = r#"{"models":[
        {"name":"near:latest","model":"near:latest"},
        {"name":"far:1b","model":"far:1b","remote_host":"https://ollama.com"}]}"#;
    let ollama = "Ollama is running";
    assert_eq!(locality("near", ("200 OK", TAGS), ollama), Locality::Local);
    assert_eq!(
        locality("far:1b", ("200 OK", TAGS), ollama),
        Locality::Remote
    );
    assert_eq!(
        locality("unknown", ("200 OK", TAGS), ollama),
        Locality::Remote
    );
    for cloud in ["near:cloud", "near-cloud"] {
        assert_eq!(locality(cloud, ("200 OK", TAGS), ollama), Locality::Remote);
    }
    let failed = ("500 Error", "");
    assert_eq!(locality("near", failed, ollama), Locality::Remote);
    let absent = ("404 Not Found", "");
    assert_eq!(locality("near", absent, "other server"), Locality::Local);
    let silent = api(AiProviderType::OpenAi, "http://127.0.0.1:1/v1", None);
    assert_eq!(silent.locality(), Locality::Remote);
}

#[test]
fn the_chosen_model_decides_where_the_content_goes() {
    let (url, _received) = serve(|_| response("404 Not Found", "", "other server"));
    let mut config = provider(AiProviderType::OpenAi, &format!("{url}/v1"));
    config.model = Some("near".to_owned());
    config.models = vec![AiModel {
        name: "far:cloud".to_owned(),
        images: false,
    }];
    let locality = |picked| {
        Api::new(
            "work",
            &config.with_model(picked),
            Box::new(FakeKeychain::default()),
        )
        .map(|api| api.locality())
    };
    assert_eq!(locality(None), Some(Locality::Local));
    assert_eq!(locality(Some("far:cloud")), Some(Locality::Remote));
}

#[test]
fn a_local_content_is_only_previewed_when_asked() {
    assert!(Locality::Remote.needs_preview(AiPreview::Auto));
    assert!(!Locality::Local.needs_preview(AiPreview::Auto));
    assert!(Locality::Local.needs_preview(AiPreview::Always));
}

#[test]
fn configured_headers_are_sent_with_the_session_and_replace_those_of_graphene() {
    let (url, received) = serve(|_| stream(&[ANTHROPIC_TEXT, ANTHROPIC_STOP]));
    let mut table = provider(AiProviderType::Anthropic, &url);
    table.headers = [
        ("x-session", "ses_{session_id}"),
        ("Anthropic-Version", "mine"),
        ("User-Agent", "other"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .into();
    let api = Api::new("name", &table, keychain(Some("the-key"))).expect("an API");
    run(&api);
    let head = received.recv().expect("a request").head;
    assert!(
        head.contains(&format!("x-session: ses_{SESSION}\r\n")),
        "{head}"
    );
    for (name, value) in [("anthropic-version", "mine"), ("user-agent", "other")] {
        assert_eq!(head.matches(&format!("{name}:")).count(), 1, "{head}");
        assert!(head.contains(&format!("{name}: {value}\r\n")), "{head}");
    }
    assert!(head.contains("x-api-key: the-key\r\n"), "{head}");
}

fn with_secret_header(url: &str, header: &str, keychain: FakeKeychain) -> Api {
    let mut table = provider(AiProviderType::OpenAi, url);
    table.secret_headers = [header.to_owned()].into();
    Api::new("name", &table, Box::new(keychain)).expect("an API")
}

#[test]
fn a_secret_header_is_sent_from_the_keychain_and_can_replace_the_key() {
    let (url, received) = serve(|_| stream(&[OPENAI_TEXT, OPENAI_STOP, "[DONE]"]));
    let stored = FakeKeychain::default();
    stored
        .write("name/authorization", &Secret::new("Token {session_id}"))
        .expect("fake keychain");
    // No key is stored: the header authenticates, so a remote API would not miss it.
    let events = run(&with_secret_header(&url, "Authorization", stored));
    assert_eq!(events, [text("Hé"), Event::Done]);
    let sent = received.recv().expect("a request");
    assert!(
        sent.head
            .contains(&format!("authorization: token {SESSION}"))
    );
    let remote = with_secret_header("https://example.com", "x-api-key", FakeKeychain::default());
    assert_eq!(remote.key(), Ok(None));
}

#[test]
fn a_missing_secret_header_stops_the_request_before_it_is_sent() {
    let (url, received) = serve(|_| stream(&[OPENAI_TEXT, OPENAI_STOP, "[DONE]"]));
    let api = with_secret_header(&url, "x-team", FakeKeychain::default());
    assert_eq!(
        run(&api),
        [Event::Failed(Failure::MissingHeader("x-team".into()))]
    );
    assert!(received.try_recv().is_err());
}

#[test]
fn the_value_of_a_secret_header_is_removed_from_errors() {
    let (url, _received) =
        serve(|_| response("401 Unauthorized", "", "{\"error\":\"bad team-value\"}"));
    let stored = FakeKeychain::default();
    stored
        .write("name/x-team", &Secret::new("team-value"))
        .expect("fake keychain");
    let events = run(&with_secret_header(&url, "x-team", stored));
    assert_eq!(
        events,
        [Event::Failed(Failure::Status {
            code: 401,
            detail: "bad [key]".into()
        })]
    );
}

#[test]
fn the_models_are_listed_with_the_headers_and_the_key_of_a_request() {
    let (address, received) = serve(|_| {
        response(
            "200 OK",
            "",
            r#"{"data":[{"id":"b"},{"id":"a"},{"id":"b"},{"name":"x"}]}"#,
        )
    });
    for (kind, path, header) in [
        (
            AiProviderType::OpenAi,
            "/models",
            "authorization: bearer secret",
        ),
        (
            AiProviderType::Anthropic,
            "/v1/models?limit=1000",
            "x-api-key: secret",
        ),
    ] {
        let listed = api(kind, &address, Some("secret")).models();
        assert_eq!(listed, Ok(vec!["a".to_owned(), "b".to_owned()]));
        let request = received.recv().expect("a request");
        assert_eq!(request.path, path);
        assert!(request.head.starts_with("get "), "{}", request.head);
        assert!(request.head.contains(header), "{}", request.head);
    }
}

#[test]
fn a_list_of_models_which_cannot_be_read_is_an_error() {
    let models = |status: &'static str, body: &'static str| {
        let (address, _received) = serve(move |_| response(status, "", body));
        api(AiProviderType::OpenAi, &address, None).models()
    };
    assert_eq!(
        models("404 Not Found", r#"{"error":"no such page"}"#),
        Err(Failure::Status {
            code: 404,
            detail: "no such page".to_owned()
        })
    );
    for body in ["<html>", r#"{"models":[]}"#, r#"{"data":[{"name":"x"}]}"#] {
        assert_eq!(models("200 OK", body), Err(Failure::NoModelList), "{body}");
    }
    assert_eq!(models("200 OK", r#"{"data":[]}"#), Ok(Vec::new()));
}

#[test]
fn images_go_before_the_text_of_their_message() {
    let mut request = request();
    request.messages[0].images = vec![image()];
    let data = BASE64.encode(request.messages[0].images[0].png());
    let body = openai::body("model", &request);
    assert_eq!(
        body["messages"][1]["content"],
        serde_json::json!([
            {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{data}")}},
            {"type": "text", "text": "first"},
        ])
    );
    assert_eq!(body["messages"][2]["content"], "second");
    let body = anthropic::body("model", &request);
    assert_eq!(
        body["messages"][0]["content"],
        serde_json::json!([
            {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": data}},
            {"type": "text", "text": "first"},
        ])
    );
}

#[test]
fn image_data_echoed_by_a_server_is_not_kept() {
    let said = format!("bad image {} here", "QUJDabc1".repeat(30));
    assert_eq!(detail(&said, &[]), "bad image [data] here");
}
