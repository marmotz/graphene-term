use crate::assistant::image::tests::image;
use serde_json::Value;
use std::time::{Duration, Instant};

use super::*;
use crate::assistant::provider::cli::tests::Fakes;
use crate::assistant::{Message, Role};
use crate::config::AiPreview;

const INIT: &str = r#"{"type":"system","subtype":"init","tools":[],"mcp_servers":[]}"#;
const DELTA: &str = r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hello"}}}"#;
const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"result":"Hello"}"#;

fn provider(command: &str) -> AiProvider {
    AiProvider {
        kind: AiProviderType::ClaudeCode,
        model: None,
        base_url: None,
        api_key_env: None,
        auth: None,
        headers: Default::default(),
        secret_headers: Default::default(),
        command: Some(command.to_owned()),
        preview: AiPreview::Auto,
        models: Vec::new(),
    }
}

fn request() -> Request {
    Request {
        session: uuid::Uuid::nil(),
        system: "be brief".to_owned(),
        messages: vec![Message {
            role: Role::User,
            content: "question".to_owned(),
            images: Vec::new(),
        }],
    }
}

/// A fake `claude` of a recent version, which records what it receives, then runs
/// `body`.
fn claude(fakes: &Fakes, body: &str) -> ClaudeCode {
    let directory = fakes.0.display();
    let script = format!(
        "if [ \"$1\" = --version ]; then echo '2.1.358 (Claude Code)'; exit; fi\n\
         printf '%s\\n' \"$@\" > '{directory}/args'\n\
         cat > '{directory}/input'\n\
         {body}"
    );
    let file = fakes.script("claude", &script);
    ClaudeCode::new(&provider(file.to_str().expect("utf-8"))).expect("provider")
}

fn print(lines: &[&str]) -> String {
    format!("cat <<'END'\n{}\nEND", lines.join("\n"))
}

fn answer(claude: &ClaudeCode) -> Vec<Event> {
    let mut events = Vec::new();
    claude.run(&request(), &Cancel::default(), &mut |event| {
        events.push(event);
    });
    events
}

fn outcome(name: &str, body: &str) -> Vec<Event> {
    let fakes = Fakes::new(name);
    answer(&claude(&fakes, body))
}

fn text() -> Event {
    Event::Text("Hello".to_owned())
}

#[test]
fn the_command_is_restricted_and_reads_the_question_on_its_input() {
    let fakes = Fakes::new("claude-answer");
    let claude = claude(&fakes, &print(&[INIT, DELTA, RESULT]));
    assert_eq!(answer(&claude), [text(), Event::Done]);
    assert_eq!(fakes.read("input"), "question");
    assert_eq!(
        fakes.read("args"),
        "-p\n--tools\n\n--strict-mcp-config\n--setting-sources\n\n\
         --disable-slash-commands\n--no-session-persistence\n--system-prompt\nbe brief\n\
         --output-format\nstream-json\n--include-partial-messages\n--verbose\n"
    );
    assert_eq!(claude.locality(), Locality::Remote);
    assert_eq!(
        crate::assistant::provider::additions(AiProviderType::ClaudeCode),
        ADDITIONS
    );
}

#[test]
fn a_chosen_model_is_given() {
    let args = arguments("s", Some("sonnet"));
    assert_eq!(&args[args.len() - 2..], ["--model", "sonnet"]);
}

#[test]
fn another_type_of_provider_gives_none() {
    let mut other = provider("claude");
    other.kind = AiProviderType::Codex;
    assert!(ClaudeCode::new(&other).is_none());
}

#[test]
fn tools_or_mcp_servers_kill_the_command() {
    for (name, init) in [
        (
            "claude-tools",
            r#"{"type":"system","subtype":"init","tools":["Bash"],"mcp_servers":[]}"#,
        ),
        (
            "claude-mcp",
            r#"{"type":"system","subtype":"init","tools":[],"mcp_servers":[{}]}"#,
        ),
        ("claude-silent", r#"{"type":"system","subtype":"init"}"#),
    ] {
        let started = Instant::now();
        let body = format!("{}\nsleep 30", print(&[init, DELTA]));
        assert_eq!(
            outcome(name, &body),
            [Event::Failed(Failure::Unrestricted)],
            "{name}"
        );
        assert!(started.elapsed() < Duration::from_secs(10), "{name}");
    }
}

#[test]
fn an_answer_without_the_first_event_is_refused() {
    assert_eq!(
        outcome("claude-noinit", &print(&[DELTA, RESULT])),
        [Event::Failed(Failure::Unrestricted)]
    );
}

#[test]
fn errors_are_told() {
    let error =
        r#"{"type":"result","subtype":"success","is_error":true,"result":"Please run /login"}"#;
    assert_eq!(
        outcome("claude-error", &print(&[INIT, error])),
        [Event::Failed(Failure::Server(
            "Please run /login".to_owned()
        ))]
    );
    assert_eq!(
        outcome("claude-exit", "echo unknown option >&2; exit 1"),
        [Event::Failed(Failure::Command("unknown option".to_owned()))]
    );
    assert_eq!(
        outcome("claude-cut", &print(&[INIT, DELTA])),
        [text(), Event::Failed(Failure::Interrupted)]
    );
    let refused = r#"{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":"refusal"}}}"#;
    assert_eq!(
        outcome("claude-refused", &print(&[INIT, refused])),
        [Event::Failed(Failure::Refused)]
    );
}

#[test]
fn an_answer_not_streamed_comes_from_the_result() {
    assert_eq!(
        outcome("claude-result", &print(&[INIT, RESULT])),
        [text(), Event::Done]
    );
}

#[test]
fn a_cancellation_stops_the_command_and_says_nothing_more() {
    let fakes = Fakes::new("claude-cancel");
    let claude = claude(&fakes, &format!("{}\nsleep 30", print(&[INIT, DELTA])));
    let cancel = Cancel::default();
    let started = Instant::now();
    let mut events = Vec::new();
    claude.run(&request(), &cancel, &mut |event| {
        events.push(event);
        cancel.cancel();
    });
    assert_eq!(events, [text()]);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_missing_command_is_told() {
    let claude = ClaudeCode::new(&provider("/no/claude")).expect("provider");
    assert_eq!(
        answer(&claude),
        [Event::Failed(Failure::NotFound("/no/claude".to_owned()))]
    );
}

/// To run before each release: `cargo test -- --ignored the_real_claude`.
#[test]
#[ignore = "calls the installed claude with the connected account"]
fn the_real_claude_answers_without_tools() {
    let mut real = provider("claude");
    real.command = None;
    let events = answer(&ClaudeCode::new(&real).expect("provider"));
    assert_eq!(events.last(), Some(&Event::Done), "{events:?}");
}

#[test]
fn images_are_sent_as_a_structured_message_with_the_same_restrictions() {
    let fakes = Fakes::new("claude-images");
    let claude = claude(&fakes, "true");
    let mut request = request();
    request.messages[0].images = vec![image()];
    claude.run(&request, &Cancel::default(), &mut |_| {});
    let args = fakes.read("args");
    assert!(args.contains("--input-format\nstream-json\n"), "{args}");
    assert!(
        args.starts_with("-p\n--tools\n\n--strict-mcp-config\n"),
        "{args}"
    );
    let sent: Value = serde_json::from_str(&fakes.read("input")).expect("one line of JSON");
    let content = &sent["message"]["content"];
    assert_eq!(content[0]["text"], "question\n[attached: Image 1]");
    assert_eq!(content[1]["text"], "Image 1:");
    assert_eq!(content[2]["source"]["media_type"], "image/png");
}
