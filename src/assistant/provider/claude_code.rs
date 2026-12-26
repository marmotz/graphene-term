//! The `claude` command, with its own account, limited to answering: no tool, no MCP
//! server, no setting of the user, which its first event is checked to confirm.

use std::ffi::OsString;
use std::ops::ControlFlow;

use serde_json::{Value, json};

use crate::assistant::provider::anthropic;
use crate::assistant::provider::{
    Addition, Cancel, Event, Failure, Locality, Provider, Request, cli, detail,
};
use crate::config::{AiProvider, AiProviderType};

const PROGRAM: &str = "claude";

/// The version whose restrictions were checked.
const MINIMUM_VERSION: cli::Version = [2, 1, 335];

/// What the command sends by itself, along with the request.
pub const ADDITIONS: [Addition; 6] = [
    Addition::AccountEmail,
    Addition::WorkingDirectory,
    Addition::System,
    Addition::Shell,
    Addition::Model,
    Addition::Date,
];

pub struct ClaudeCode {
    command: Option<String>,
    model: Option<String>,
    path: Option<OsString>,
}

impl ClaudeCode {
    /// `None` for a provider of another type.
    pub fn new(provider: &AiProvider) -> Option<Self> {
        (provider.kind == AiProviderType::ClaudeCode).then(|| Self {
            command: provider.command.clone(),
            model: provider.model.clone(),
            path: std::env::var_os("PATH"),
        })
    }
}

/// The options of one request. Nothing of the terminal is among them.
fn arguments<'a>(system: &'a str, model: Option<&'a str>) -> Vec<&'a str> {
    let mut args = vec![
        "-p",
        "--tools",
        "",
        "--strict-mcp-config",
        "--setting-sources",
        "",
        "--disable-slash-commands",
        "--no-session-persistence",
        "--system-prompt",
        system,
        "--output-format",
        "stream-json",
        "--include-partial-messages",
        "--verbose",
    ];
    if let Some(model) = model {
        args.extend(["--model", model]);
    }
    args
}

/// The standard input of a request holding images: one user message, the conversation
/// then each image under its number.
fn message(request: &Request) -> String {
    let mut content = vec![json!({"type": "text", "text": cli::transcript(request)})];
    let images = request.sent().flat_map(|message| &message.images);
    for (number, image) in (1..).zip(images) {
        content.push(json!({"type": "text", "text": format!("Image {number}:")}));
        content.push(anthropic::image_block(image));
    }
    let line = json!({"type": "user", "message": {"role": "user", "content": content}});
    format!("{line}\n")
}

/// Reads the `stream-json` events of one answer.
#[derive(Default)]
struct Reader {
    /// The command announced that it has no tool and no MCP server.
    restricted: bool,
    answered: bool,
}

impl Reader {
    /// The texts of `line` go to `emit`. Breaks with the last event of the request.
    fn read(&mut self, line: &str, emit: &mut dyn FnMut(Event)) -> ControlFlow<Event> {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return ControlFlow::Continue(());
        };
        let fail = |failure| ControlFlow::Break(Event::Failed(failure));
        match value["type"].as_str() {
            Some("system") if value["subtype"] == "init" => {
                let is_empty = |key: &str| value[key].as_array().is_some_and(Vec::is_empty);
                self.restricted = is_empty("tools") && is_empty("mcp_servers");
                if !self.restricted {
                    return fail(Failure::Unrestricted);
                }
            }
            Some("stream_event") => {
                if !self.restricted {
                    return fail(Failure::Unrestricted);
                }
                let event = &value["event"];
                if event["type"] == "content_block_delta"
                    && event["delta"]["type"] == "text_delta"
                    && let Some(text) = event["delta"]["text"].as_str()
                {
                    self.answered = true;
                    emit(Event::Text(text.to_owned()));
                } else if event["type"] == "message_delta" {
                    match event["delta"]["stop_reason"].as_str() {
                        Some("refusal") => return fail(Failure::Refused),
                        Some("max_tokens" | "model_context_window_exceeded") => {
                            return fail(Failure::Truncated);
                        }
                        _ => {}
                    }
                }
            }
            Some("result") => {
                let result = value["result"].as_str();
                if value["is_error"] != false {
                    let said = result.or_else(|| value["subtype"].as_str());
                    return fail(Failure::Server(detail(said.unwrap_or_default(), &[])));
                }
                if !self.restricted {
                    return fail(Failure::Unrestricted);
                }
                // An answer which was not streamed.
                if let Some(text) = result.filter(|text| !self.answered && !text.is_empty()) {
                    emit(Event::Text(text.to_owned()));
                }
                return ControlFlow::Break(Event::Done);
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

impl ClaudeCode {
    /// The last event of the request, `None` once cancelled.
    fn answer(
        &self,
        request: &Request,
        cancel: &Cancel,
        emit: &mut dyn FnMut(Event),
    ) -> Result<Option<Event>, Failure> {
        let file = cli::find(self.command.as_deref(), PROGRAM, self.path.as_deref())?;
        cli::check_version(&file, MINIMUM_VERSION, cancel)?;
        let mut args = arguments(&request.system, self.model.as_deref());
        let mut reader = Reader::default();
        let mut last = None;
        // Images only go as a structured message.
        let input = if request.sent().any(|message| !message.images.is_empty()) {
            args.extend(["--input-format", "stream-json"]);
            message(request)
        } else {
            cli::transcript(request)
        };
        let end = cli::run(
            &file,
            &args,
            &input,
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
            } if last.is_none() => Err(cli::command_failure(&stderr)),
            cli::End::Stopped | cli::End::Exited { .. } => {
                Ok(Some(last.unwrap_or(Event::Failed(Failure::Interrupted))))
            }
        }
    }
}

impl Provider for ClaudeCode {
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
