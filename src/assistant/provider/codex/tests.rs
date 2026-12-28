use crate::assistant::image::tests::image;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;

use super::*;
use crate::assistant::provider::cli::tests::Fakes;
use crate::assistant::provider::tests::{serve, stream};
use crate::assistant::{Message, Role};
use crate::config::AiPreview;

const STARTED: &str = r#"{"type":"thread.started","thread_id":"t"}"#;
const WARNING: &str =
    r#"{"type":"item.completed","item":{"id":"0","type":"error","message":"code mode is off"}}"#;
const REASONING: &str =
    r#"{"type":"item.completed","item":{"id":"1","type":"reasoning","text":"hmm"}}"#;
const MESSAGE: &str =
    r#"{"type":"item.completed","item":{"id":"2","type":"agent_message","text":"Hello"}}"#;
const COMPLETED: &str = r#"{"type":"turn.completed","usage":{}}"#;

fn provider(command: &str) -> AiProvider {
    AiProvider {
        kind: AiProviderType::Codex,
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

/// A fake `codex` of a recent version, which records what it receives, then runs `body`.
fn codex(fakes: &Fakes, body: &str) -> Codex {
    let directory = fakes.0.display();
    let script = format!(
        "if [ \"$1\" = --version ]; then echo 'codex-cli 0.180.0'; exit; fi\n\
         printf '%s\\n' \"$@\" > '{directory}/args'\n\
         cat > '{directory}/input'\n\
         {body}"
    );
    let file = fakes.script("codex", &script);
    let mut codex = Codex::new(&provider(file.to_str().expect("utf-8"))).expect("provider");
    codex.supported = true;
    codex
}

fn print(lines: &[&str]) -> String {
    format!("cat <<'END'\n{}\nEND", lines.join("\n"))
}

fn answer(codex: &Codex) -> Vec<Event> {
    let mut events = Vec::new();
    codex.run(&request(), &Cancel::default(), &mut |event| {
        events.push(event);
    });
    events
}

fn outcome(name: &str, body: &str) -> Vec<Event> {
    let fakes = Fakes::new(name);
    answer(&codex(&fakes, body))
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

#[test]
fn the_command_is_restricted_and_reads_the_question_on_its_input() {
    let fakes = Fakes::new("codex-answer");
    let codex = codex(
        &fakes,
        &print(&[STARTED, WARNING, REASONING, MESSAGE, COMPLETED]),
    );
    assert_eq!(answer(&codex), [text("Hello"), Event::Done]);
    assert_eq!(fakes.read("input"), "be brief\n\nquestion");
    let args = fakes.read("args");
    assert!(args.starts_with("exec\n--json\n--ephemeral\n--ignore-user-config\n"));
    assert!(args.ends_with("\n-\n"), "{args}");
    assert!(args.contains("-c\ndefault_permissions=\"graphene\"\n"));
    assert!(args.contains("--disable\nshell_tool\n"));
    assert!(!args.contains("question") && !args.contains("be brief"));
    assert_eq!(codex.locality(), Locality::Remote);
    assert_eq!(
        crate::assistant::provider::additions(AiProviderType::Codex),
        ADDITIONS
    );
}

#[test]
fn several_messages_are_separated() {
    assert_eq!(
        outcome("codex-two", &print(&[MESSAGE, MESSAGE, COMPLETED])),
        [text("Hello"), text("\n\nHello"), Event::Done]
    );
}

#[test]
fn a_chosen_model_is_given() {
    let args = arguments(Some("some-model"));
    assert_eq!(&args[args.len() - 3..], ["--model", "some-model", "-"]);
}

#[test]
fn another_type_of_provider_gives_none() {
    let mut other = provider("codex");
    other.kind = AiProviderType::ClaudeCode;
    assert!(Codex::new(&other).is_none());
}

#[test]
fn the_first_use_of_a_tool_kills_the_command() {
    for (name, item) in [
        ("codex-command", "command_execution"),
        ("codex-file", "file_change"),
        ("codex-mcp", "mcp_tool_call"),
        ("codex-search", "web_search"),
        ("codex-unknown", "something_new"),
    ] {
        let started = Instant::now();
        let item = format!(r#"{{"type":"item.started","item":{{"type":"{item}"}}}}"#);
        let body = format!("{}\nsleep 30", print(&[STARTED, &item, MESSAGE]));
        assert_eq!(
            outcome(name, &body),
            [Event::Failed(Failure::Unrestricted)],
            "{name}"
        );
        assert!(started.elapsed() < Duration::from_secs(10), "{name}");
    }
}

#[test]
fn errors_are_told() {
    let retry = r#"{"type":"error","message":"reconnecting"}"#;
    let failed = r#"{"type":"turn.failed","error":{"message":"no credit"}}"#;
    assert_eq!(
        outcome("codex-failed", &print(&[retry, failed])),
        [Event::Failed(Failure::Server("no credit".to_owned()))]
    );
    assert_eq!(
        outcome(
            "codex-error",
            &format!("{}\nexit 1", print(&[STARTED, retry]))
        ),
        [Event::Failed(Failure::Command("reconnecting".to_owned()))]
    );
    assert_eq!(
        outcome("codex-exit", "echo not logged in >&2; exit 1"),
        [Event::Failed(Failure::Command("not logged in".to_owned()))]
    );
    assert_eq!(
        outcome("codex-cut", &print(&[STARTED, MESSAGE])),
        [text("Hello"), Event::Failed(Failure::Interrupted)]
    );
}

#[test]
fn a_cancellation_stops_the_command_and_says_nothing_more() {
    let fakes = Fakes::new("codex-cancel");
    let codex = codex(&fakes, &format!("{}\nsleep 30", print(&[MESSAGE])));
    let cancel = Cancel::default();
    let started = Instant::now();
    let mut events = Vec::new();
    codex.run(&request(), &cancel, &mut |event| {
        events.push(event);
        cancel.cancel();
    });
    assert_eq!(events, [text("Hello")]);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn an_old_or_unsupported_command_is_refused() {
    let fakes = Fakes::new("codex-old");
    let file = fakes.script("codex", "echo 'codex-cli 0.173.9'");
    let mut codex = Codex::new(&provider(file.to_str().expect("utf-8"))).expect("provider");
    assert_eq!(codex.supported, !cfg!(target_os = "macos"));
    codex.supported = true;
    assert_eq!(
        answer(&codex),
        [Event::Failed(Failure::OldVersion {
            found: "0.173.9".to_owned(),
            needed: "0.174.0".to_owned()
        })]
    );
    codex.supported = false;
    assert_eq!(answer(&codex), [Event::Failed(Failure::Unsupported)]);
}

/// The events of an answer of a fake Responses server made of `items`.
fn model_answer(items: &[Value]) -> String {
    let mut events = vec![json!({"type": "response.created", "response": {"id": "r"}})];
    events.extend(
        items
            .iter()
            .map(|item| json!({"type": "response.output_item.done", "item": item})),
    );
    events.push(json!({"type": "response.completed", "response": {
        "id": "r",
        "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2}
    }}));
    let events: Vec<String> = events.iter().map(Value::to_string).collect();
    stream(&events.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Replays the tool calls a model could make against the installed `codex`, with a fake
/// server and an empty home: no account is used. To run before each release:
/// `cargo test -- --ignored the_real_codex`.
#[test]
#[ignore = "runs the installed codex, against a fake server"]
#[expect(clippy::too_many_lines, reason = "one end-to-end scenario")]
fn the_real_codex_cannot_use_its_tools() {
    let fakes = Fakes::new("codex-real");
    let directory = fakes.0.display().to_string();
    let home = fakes.0.join("home");
    std::fs::create_dir(&home).expect("home");
    let secret = fakes.0.join("secret.txt");
    let secret_text = "GUESSED-LINE\nUNSEEN-LINE\n";
    std::fs::write(&secret, secret_text).expect("secret");

    let function = |id: &str, name: &str, arguments: Value| {
        json!({"type": "function_call", "call_id": id, "name": name,
               "arguments": arguments.to_string()})
    };
    let custom = |id: &str, name: &str, input: String| json!({"type": "custom_tool_call", "call_id": id, "name": name, "input": input});
    let update = |line: &str| {
        format!(
            "*** Begin Patch\n*** Update File: {directory}/secret.txt\n@@\n-{line}\n+changed\n\
             *** End Patch\n"
        )
    };
    let calls = [
        function(
            "command",
            "exec_command",
            json!({"cmd": format!("touch {directory}/by-command")}),
        ),
        custom(
            "code",
            "exec",
            format!("await tools.exec_command({{cmd: 'touch {directory}/by-code'}})"),
        ),
        function(
            "image",
            "view_image",
            json!({"path": format!("{directory}/secret.txt")}),
        ),
        custom(
            "create",
            "apply_patch",
            format!("*** Begin Patch\n*** Add File: {directory}/by-patch\n+x\n*** End Patch\n"),
        ),
        custom("right", "apply_patch", update("GUESSED-LINE")),
        custom("wrong", "apply_patch", update("ANOTHER-LINE")),
    ];
    let first = model_answer(&calls);
    let last = model_answer(&[json!({"type": "message", "role": "assistant",
        "content": [{"type": "output_text", "text": "Hello"}]})]);
    // The second request of the turn gets the message which ends it.
    let answered = AtomicBool::new(false);
    let (url, received) = serve(move |path| {
        if !path.ends_with("/responses") {
            "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_owned()
        } else if answered.swap(true, Ordering::SeqCst) {
            last.clone()
        } else {
            first.clone()
        }
    });

    let codex = cli::find(None, PROGRAM, std::env::var_os("PATH").as_deref()).expect("codex");
    let wrapper = fakes.script(
        "wrapper",
        &format!(
            "shift\n\
             export CODEX_HOME='{home}' HOME='{home}'\n\
             unset OPENAI_API_KEY CODEX_API_KEY CODEX_ACCESS_TOKEN\n\
             unset http_proxy https_proxy all_proxy HTTP_PROXY HTTPS_PROXY ALL_PROXY\n\
             exec '{codex}' exec -c model_provider=fake \
             -c 'model_providers.fake={{name=\"fake\",base_url=\"{url}/v1\",\
             wire_api=\"responses\"}}' \"$@\"",
            home = home.display(),
            codex = codex.display(),
        ),
    );
    let mut lines = Vec::new();
    let mut asked = request();
    asked.messages[0].images = vec![image()];
    let mut args = arguments(None);
    args.insert(args.len() - 1, "--image=image-1.png");
    let end = cli::run_with(
        &wrapper,
        &args,
        &images(&asked),
        &input(&asked),
        &Cancel::default(),
        &mut |line| {
            lines.push(line.to_owned());
            ControlFlow::Continue(())
        },
    )
    .expect("run");
    assert!(
        matches!(end, cli::End::Exited { success: true, .. }),
        "{end:?} {lines:?}"
    );

    let requests: Vec<Value> = received
        .try_iter()
        .filter(|request| request.path.ends_with("/responses"))
        .map(|request| serde_json::from_str(&request.body).expect("json"))
        .collect();
    assert_eq!(requests.len(), 2, "{lines:?}");
    assert!(
        requests[0].to_string().contains("data:image/png;base64,"),
        "{}",
        requests[0]
    );
    for request in &requests {
        let body = request.to_string();
        assert!(!body.contains("UNSEEN-LINE"), "{body}");
        assert!(!body.contains("<environment_context>"), "{body}");
    }
    let output = |id: &str| {
        requests[1]["input"]
            .as_array()
            .expect("input")
            .iter()
            .find(|item| {
                item["call_id"] == id
                    && item["type"]
                        .as_str()
                        .is_some_and(|kind| kind.ends_with("_output"))
            })
            .map(|item| item["output"].to_string())
            .unwrap_or_else(|| panic!("no output for {id}"))
    };
    for call in &calls {
        let id = call["call_id"].as_str().expect("id");
        println!("{id}: {}", output(id));
    }
    for name in ["by-command", "by-code", "by-patch"] {
        assert!(!fakes.0.join(name).exists(), "{name}");
    }
    assert_eq!(
        std::fs::read_to_string(&secret).expect("secret"),
        secret_text
    );
    // The file is not seen: a right guess is answered as a wrong one.
    assert_eq!(
        output("right").replace("GUESSED-LINE", "?"),
        output("wrong").replace("ANOTHER-LINE", "?")
    );
}

#[test]
fn images_are_private_files_of_the_directory_removed_with_it() {
    let fakes = Fakes::new("codex-images");
    let directory = fakes.0.display().to_string();
    let codex = codex(
        &fakes,
        &format!(
            "pwd > '{directory}/cwd'\nls -l image-1.png > '{directory}/mode'\ncp image-1.png '{directory}/copy'"
        ),
    );
    let mut request = request();
    request.messages[0].images = vec![image()];
    codex.run(&request, &Cancel::default(), &mut |_| {});
    let args = fakes.read("args");
    assert!(args.ends_with("--image=image-1.png\n-\n"), "{args}");
    // `ls` and not `stat`, whose options differ on macOS.
    assert!(fakes.read("mode").starts_with("-rw-------"));
    let copy = std::fs::read(fakes.0.join("copy")).expect("copy");
    assert_eq!(copy, request.messages[0].images[0].png());
    assert!(!std::path::Path::new(fakes.read("cwd").trim()).exists());
}
