//! The `codex` command, with its own account, limited to answering: its tools are turned
//! off and its sandbox sees no file of the user. It has no event announcing its tools:
//! the first one it uses stops the request.

use std::ffi::OsString;
use std::ops::ControlFlow;

use serde_json::Value;

use crate::assistant::provider::{
    Addition, Cancel, Event, Failure, Locality, Provider, Request, cli, detail,
};
use crate::config::{AiProvider, AiProviderType};

const PROGRAM: &str = "codex";

/// The version whose restrictions were checked.
const MINIMUM_VERSION: cli::Version = [0, 174, 0];

/// What the command sends by itself, along with the request.
pub const ADDITIONS: [Addition; 1] = [Addition::CodexInstructions];

/// Settings which leave the command nothing to read, run or add to the request.
const SETTINGS: [&str; 9] = [
    r#"approval_policy="never""#,
    r#"web_search="disabled""#,
    "agents.enabled=false",
    "skills.include_instructions=false",
    "project_doc_max_bytes=0",
    "include_environment_context=false",
    "include_permissions_instructions=false",
    // Not `-s read-only`: it lets `apply_patch` confirm a guessed line of a file.
    r#"default_permissions="graphene""#,
    r#"permissions.graphene.filesystem={":minimal"="read"}"#,
];

const DISABLED_FEATURES: [&str; 18] = [
    "shell_tool",
    "unified_exec",
    "view_image",
    "multi_agent",
    "apps",
    "plugins",
    "hooks",
    "browser_use",
    "computer_use",
    "image_generation",
    "goals",
    "sleep_tool",
    "tool_suggest",
    "in_app_browser",
    "code_mode_host",
    "skill_mcp_dependency_install",
    "workspace_dependencies",
    "shell_snapshot",
];

pub struct Codex {
    command: Option<String>,
    model: Option<String>,
    path: Option<OsString>,
    /// Its restrictions are not checked on macOS.
    supported: bool,
}

impl Codex {
    /// `None` for a provider of another type.
    pub fn new(provider: &AiProvider) -> Option<Self> {
        (provider.kind == AiProviderType::Codex).then(|| Self {
            command: provider.command.clone(),
            model: provider.model.clone(),
            path: std::env::var_os("PATH"),
            supported: !cfg!(target_os = "macos"),
        })
    }
}

/// The options of one request. Nothing of the terminal is among them: `-` makes the
/// command read the question from its input.
fn arguments(model: Option<&str>) -> Vec<&str> {
    let mut args = vec![
        "exec",
        "--json",
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--skip-git-repo-check",
    ];
    for setting in SETTINGS {
        args.extend(["-c", setting]);
    }
    for feature in DISABLED_FEATURES {
        args.extend(["--disable", feature]);
    }
    if let Some(model) = model {
        args.extend(["--model", model]);
    }
    args.push("-");
    args
}

/// The images of the request as files of the directory it runs in, in order.
fn images(request: &Request) -> Vec<(String, &[u8])> {
    let images = request.sent().flat_map(|message| &message.images);
    (1..)
        .zip(images)
        .map(|(number, image)| (format!("image-{number}.png"), image.png()))
        .collect()
}

/// The command takes no system prompt: it leads the text.
fn input(request: &Request) -> String {
    format!("{}\n\n{}", request.system, cli::transcript(request))
}

/// Reads the JSON events of one answer.
#[derive(Default)]
struct Reader {
    answered: bool,
    /// The last error the command told, which does not end the request by itself.
    error: Option<String>,
}

impl Reader {
    /// The texts of `line` go to `emit`. Breaks with the last event of the request.
    fn read(&mut self, line: &str, emit: &mut dyn FnMut(Event)) -> ControlFlow<Event> {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return ControlFlow::Continue(());
        };
        let fail = |failure| ControlFlow::Break(Event::Failed(failure));
        match value["type"].as_str() {
            Some(kind @ ("item.started" | "item.updated" | "item.completed")) => {
                let item = &value["item"];
                match item["type"].as_str() {
                    Some("agent_message") => {
                        if kind == "item.completed"
                            && let Some(text) = item["text"].as_str()
                        {
                            let separator = if self.answered { "\n\n" } else { "" };
                            self.answered = true;
                            emit(Event::Text(format!("{separator}{text}")));
                        }
                    }
                    // An `error` item is a warning.
                    Some("reasoning" | "error") => {}
                    _ => return fail(Failure::Unrestricted),
                }
            }
            Some("turn.completed") => return ControlFlow::Break(Event::Done),
            Some("turn.failed") => {
                let said = value["error"]["message"].as_str();
                return fail(Failure::Server(detail(said.unwrap_or_default(), &[])));
            }
            Some("error") => self.error = value["message"].as_str().map(str::to_owned),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

impl Codex {
    /// The last event of the request, `None` once cancelled.
    fn answer(
        &self,
        request: &Request,
        cancel: &Cancel,
        emit: &mut dyn FnMut(Event),
    ) -> Result<Option<Event>, Failure> {
        if !self.supported {
            return Err(Failure::Unsupported);
        }
        let file = cli::find(self.command.as_deref(), PROGRAM, self.path.as_deref())?;
        cli::check_version(&file, MINIMUM_VERSION, cancel)?;
        let images = images(request);
        let attached: Vec<_> = images
            .iter()
            .map(|(name, _)| format!("--image={name}"))
            .collect();
        let mut args = arguments(self.model.as_deref());
        // Before the `-` which names the standard input.
        args.splice(
            args.len() - 1..args.len() - 1,
            attached.iter().map(String::as_str),
        );
        let mut reader = Reader::default();
        let mut last = None;
        let end = cli::run_with(
            &file,
            &args,
            &images,
            &input(request),
            cancel,
            &mut |line| match reader.read(line, emit) {
                ControlFlow::Break(event) => {
                    last = Some(event);
                    ControlFlow::Break(())
                }
                ControlFlow::Continue(()) => ControlFlow::Continue(()),
            },
        )?;
        match end {
            cli::End::Cancelled => Ok(None),
            cli::End::Exited {
                success: false,
                stderr,
            } if last.is_none() => Err(cli::command_failure(
                reader.error.as_deref().unwrap_or(&stderr),
            )),
            cli::End::Stopped | cli::End::Exited { .. } => {
                Ok(Some(last.unwrap_or(Event::Failed(Failure::Interrupted))))
            }
        }
    }
}

impl Provider for Codex {
    fn locality(&self) -> Locality {
        Locality::Remote
    }

    fn run(&self, request: &Request, cancel: &Cancel, emit: &mut dyn FnMut(Event)) {
        let last = self.answer(request, cancel, emit);
        if cancel.is_cancelled() {
            return;
        }
        match last {
            Ok(Some(event)) => emit(event),
            Ok(None) => {}
            Err(failure) => emit(Event::Failed(failure)),
        }
    }
}

#[cfg(test)]
mod tests;
