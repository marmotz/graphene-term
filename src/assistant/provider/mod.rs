//! What answers a request: the common types, the HTTP APIs and the commands. A call blocks until the
//! whole answer is there: it runs on a thread of its own, see `assistant::worker`.

pub mod anthropic;
pub mod claude_code;
pub mod cli;
pub mod codex;
pub mod openai;
pub mod sse;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::Value;
use ureq::http::Uri;
use uuid::Uuid;

use crate::assistant::secrets::Masker;
use crate::assistant::{Message, Role};
use crate::config::{AiAuth, AiPreview, AiProvider, AiProviderType, is_auth_header, is_local_host};
use crate::platform::keychain::{Keychain, KeychainError, Secret, SystemKeychain, header_account};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest silence of a server. No limit on the whole request, which would cut a long
/// answer.
const READ_TIMEOUT: Duration = Duration::from_secs(120);
/// Longest wait for a local server asked what it serves.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest wait for the whole list of models.
const MODELS_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest text of a server error shown to the user.
const DETAIL_CHARS: usize = 500;
/// How much of an error or of a list of models is read.
const BODY_LIMIT: u64 = 1 << 20;

/// Where the content of a request goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locality {
    /// Stays on this computer.
    Local,
    /// Leaves this computer.
    Remote,
}

impl Locality {
    /// Whether the content is shown to the user before it is sent.
    pub fn needs_preview(self, preview: AiPreview) -> bool {
        self == Locality::Remote || preview == AiPreview::Always
    }
}

/// Why there is no answer, or only the start of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Neither `api_key_env` nor the keychain gives a key to a remote API.
    MissingKey,
    /// The variable `api_key_env` names holds nothing.
    MissingVariable(String),
    Keychain(KeychainError),
    /// The server could not be reached, or stopped answering.
    Network(String),
    /// The server sent the request elsewhere, which is not followed.
    Redirected,
    /// An HTTP error, with what the server said.
    Status {
        code: u16,
        detail: String,
    },
    /// An error sent in the middle of the answer.
    Server(String),
    /// The answer stopped before its end.
    Interrupted,
    /// The model declined to answer.
    Refused,
    /// The answer reached its longest size.
    Truncated,
    /// The server answered something else than a list of models.
    NoModelList,
    /// The keychain has no value for this secret header.
    MissingHeader(String),
    /// The command of a provider was found neither in `PATH` nor at `command`.
    NotFound(String),
    /// The command is older than the version whose restrictions were checked.
    OldVersion {
        found: String,
        needed: String,
    },
    /// The command announced tools or MCP servers, and was stopped.
    Unrestricted,
    /// The command of this provider cannot be restricted on this system.
    Unsupported,
    /// The command failed, with what it said.
    Command(String),
}

/// For the logs: without what the server said, which may quote the request.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingKey => f.write_str("no API key"),
            Self::MissingVariable(name) => write!(f, "the variable {name} is not set"),
            Self::Keychain(error) => error.fmt(f),
            Self::Network(_) => f.write_str("the server did not answer"),
            Self::Redirected => f.write_str("the server redirected the request"),
            Self::Status { code, .. } => write!(f, "HTTP {code}"),
            Self::Server(_) => f.write_str("the server reported an error"),
            Self::Interrupted => f.write_str("the answer was interrupted"),
            Self::Refused => f.write_str("the model declined to answer"),
            Self::Truncated => f.write_str("the answer was cut off"),
            Self::NoModelList => f.write_str("the server did not give a list of models"),
            Self::MissingHeader(name) => write!(f, "no value for the header {name}"),
            Self::NotFound(name) => write!(f, "the command {name} was not found"),
            Self::OldVersion { found, needed } => {
                write!(f, "version {found} of the command is older than {needed}")
            }
            Self::Unrestricted => f.write_str("the command was not limited to answering"),
            Self::Unsupported => f.write_str("the command is not supported on this system"),
            Self::Command(_) => f.write_str("the command failed"),
        }
    }
}

/// What a command sends by itself, along with the content Graphene gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addition {
    AccountEmail,
    WorkingDirectory,
    System,
    Shell,
    Model,
    Date,
    /// Codex adds its own instructions, several thousand tokens.
    CodexInstructions,
}

/// What a running request tells. `Done` or `Failed` comes last, and nothing after a
/// cancellation.
#[derive(Clone, PartialEq, Eq)]
pub enum Event {
    Text(String),
    Done,
    Failed(Failure),
}

/// The text of an answer may quote the terminal: it is only shown to the tests.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) if cfg!(test) => write!(f, "Text({text:?})"),
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Done => f.write_str("Done"),
            Self::Failed(failure) => write!(f, "Failed({failure})"),
        }
    }
}

/// Asks a running request to stop. Every copy is the same request.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Everything a provider needs: nothing is kept on its side between two requests.
#[derive(Clone)]
pub struct Request {
    /// The system prompt, see `assistant::prompt::system`.
    pub system: String,
    /// The conversation, ending with the question.
    pub messages: Vec<Message>,
    /// The identifier of the conversation, new for a request outside of one.
    pub session: Uuid,
}

impl Request {
    /// The messages an API accepts: an empty answer is left out.
    fn sent(&self) -> impl Iterator<Item = &Message> {
        self.messages
            .iter()
            .filter(|message| !message.content.is_empty())
    }
}

pub trait Provider: Send {
    /// Where the content goes. May ask the server: never on the UI thread.
    fn locality(&self) -> Locality;

    /// Sends `request` and gives the answer to `emit` as it comes.
    fn run(&self, request: &Request, cancel: &Cancel, emit: &mut dyn FnMut(Event));
}

/// The provider an `[ai.providers.<name>]` table describes. `None` when the table lacks
/// what its type needs.
pub fn create(name: &str, provider: &AiProvider) -> Option<Box<dyn Provider>> {
    Some(match provider.kind {
        AiProviderType::ClaudeCode => Box::new(claude_code::ClaudeCode::new(provider)?),
        AiProviderType::Codex => Box::new(codex::Codex::new(provider)?),
        AiProviderType::OpenAi | AiProviderType::Anthropic => {
            Box::new(Api::new(name, provider, Box::new(SystemKeychain))?)
        }
    })
}

/// What a provider of this type sends by itself, known without creating it.
pub fn additions(kind: AiProviderType) -> &'static [Addition] {
    match kind {
        AiProviderType::ClaudeCode => &claude_code::ADDITIONS,
        AiProviderType::Codex => &codex::ADDITIONS,
        AiProviderType::OpenAi | AiProviderType::Anthropic => &[],
    }
}

fn role(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

/// What one event of a stream means, whatever the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Text(String),
    /// The answer is whole, even if the stream ends without saying so.
    Complete,
    End,
    Fail(Failure),
}

/// Reads a stream until it ends, fails or is cancelled.
fn read_stream(
    mut body: impl Read,
    steps: fn(&str) -> Vec<Step>,
    cancel: &Cancel,
    emit: &mut dyn FnMut(Event),
) {
    let mut parser = sse::Parser::default();
    let mut buffer = [0; 8192];
    let mut complete = false;
    loop {
        let read = body.read(&mut buffer);
        if cancel.is_cancelled() {
            return;
        }
        let events = match read {
            Ok(0) => break,
            Ok(length) => parser.push(&buffer[..length]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) if complete => {
                log::debug!("assistant stream closed after its end: {error}");
                break;
            }
            Err(error) => return emit(Event::Failed(network(&error.to_string()))),
        };
        let Ok(events) = events else {
            return emit(Event::Failed(Failure::Interrupted));
        };
        for step in events.iter().flat_map(|data| steps(data)) {
            match step {
                Step::Text(text) => emit(Event::Text(text)),
                Step::Complete => complete = true,
                Step::End => return emit(Event::Done),
                Step::Fail(failure) => return emit(Event::Failed(failure)),
            }
        }
    }
    emit(if complete {
        Event::Done
    } else {
        Event::Failed(Failure::Interrupted)
    });
}

/// Longest run of base64 characters kept: a server may echo an image of the request.
const BASE64_RUN: usize = 100;

fn hide_data(text: &str) -> String {
    let data = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=');
    let mut hidden = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(data) {
        hidden.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c| !data(c)).unwrap_or(rest.len());
        // Encoded data mixes the cases, unlike a long separator or a repeated letter.
        let run = &rest[..end];
        let encoded = end > BASE64_RUN
            && run.contains(|c: char| c.is_ascii_uppercase())
            && run.contains(|c: char| c.is_ascii_lowercase());
        hidden.push_str(if encoded { "[data]" } else { run });
        rest = &rest[end..];
    }
    hidden.push_str(rest);
    hidden
}

/// `text`, from a server or the system, fit to be shown: secrets masked, those of the
/// request removed, image data hidden, then cut.
fn detail(text: &str, secrets: &[&Secret]) -> String {
    let mut text = text.to_owned();
    for secret in secrets.iter().map(|secret| secret.expose()) {
        if !secret.is_empty() {
            text = text.replace(secret, "[key]");
        }
    }
    let masked = Masker::default()
        .mask(&hide_data(&text), &BTreeSet::new())
        .text;
    masked.trim().chars().take(DETAIL_CHARS).collect()
}

fn network(error: &str) -> Failure {
    Failure::Network(detail(error, &[]))
}

/// The response to a request when the server accepted it, else why it did not, without
/// the secrets `hidden`.
fn accepted(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    hidden: &[&Secret],
) -> Result<ureq::http::Response<ureq::Body>, Failure> {
    let mut response =
        response.map_err(|error| Failure::Network(detail(&error.to_string(), hidden)))?;
    let status = response.status();
    if status.is_redirection() {
        return Err(Failure::Redirected);
    }
    if !status.is_success() {
        let body = read_body(&mut response).unwrap_or_default();
        let parsed: Option<Value> = serde_json::from_str(&body).ok();
        let message = parsed.as_ref().and_then(|value| {
            let error = &value["error"];
            error["message"].as_str().or_else(|| error.as_str())
        });
        return Err(Failure::Status {
            code: status.as_u16(),
            detail: detail(message.unwrap_or(&body), hidden),
        });
    }
    Ok(response)
}

/// The names of the models in `data[].id`, sorted.
fn model_ids(body: &str) -> Result<Vec<String>, Failure> {
    let value: Value = serde_json::from_str(body).map_err(|_| Failure::NoModelList)?;
    let data = value["data"].as_array().ok_or(Failure::NoModelList)?;
    let mut ids: Vec<String> = data
        .iter()
        .filter_map(|model| model["id"].as_str().map(str::to_owned))
        .collect();
    if ids.is_empty() && !data.is_empty() {
        return Err(Failure::NoModelList);
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// The start of a body, `None` when it cannot be read.
fn read_body(response: &mut ureq::http::Response<ureq::Body>) -> Option<String> {
    let mut bytes = Vec::new();
    let reader = response.body_mut().as_reader();
    if let Err(error) = reader.take(BODY_LIMIT).read_to_end(&mut bytes) {
        log::debug!("cannot read the answer of the assistant server: {error}");
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    OpenAi,
    Anthropic,
}

/// The header carrying the key.
fn key_header(auth: AiAuth, key: &str) -> (&'static str, String) {
    match auth {
        AiAuth::Bearer => ("authorization", format!("Bearer {key}")),
        AiAuth::XApiKey => ("x-api-key", key.to_owned()),
    }
}

/// Replaced in the value of a configured header by the identifier of the conversation.
const SESSION_ID: &str = "{session_id}";

/// An HTTP API, as an `[ai.providers.<name>]` table describes it.
pub struct Api {
    format: Format,
    /// Without a trailing `/`.
    base_url: String,
    model: String,
    /// The account of the key in the keychain.
    name: String,
    api_key_env: Option<String>,
    auth: AiAuth,
    /// The configured headers, as written.
    extra_headers: BTreeMap<String, String>,
    /// The names of the headers whose value is in the keychain.
    secret_headers: BTreeSet<String>,
    keychain: Box<dyn Keychain>,
    env: fn(&str) -> Option<String>,
}

impl Api {
    /// The API of the provider `name`, `None` for a command or without a model.
    pub fn new(name: &str, provider: &AiProvider, keychain: Box<dyn Keychain>) -> Option<Self> {
        let (format, public) = match provider.kind {
            AiProviderType::OpenAi => (Format::OpenAi, openai::BASE_URL),
            AiProviderType::Anthropic => (Format::Anthropic, anthropic::BASE_URL),
            AiProviderType::ClaudeCode | AiProviderType::Codex => return None,
        };
        let base_url = provider.base_url.as_deref().unwrap_or(public);
        Some(Self {
            format,
            base_url: base_url.trim_end_matches('/').to_owned(),
            model: provider.model.clone()?,
            name: name.to_owned(),
            api_key_env: provider.api_key_env.clone(),
            auth: provider.auth.unwrap_or(provider.kind.default_auth()),
            extra_headers: provider.headers.clone(),
            secret_headers: provider.secret_headers.clone(),
            keychain,
            env: |name| std::env::var(name).ok(),
        })
    }
}

impl Api {
    fn address(&self) -> Option<Uri> {
        self.base_url.parse().ok()
    }

    /// The headers of a request of the conversation `session`: those of Graphene, then
    /// the configured ones, which replace those of the same name.
    fn headers(
        &self,
        key: Option<&Secret>,
        secrets: &[(&str, Secret)],
        session: Uuid,
    ) -> Vec<(String, String)> {
        let mut headers = vec![(
            "user-agent".to_owned(),
            format!("graphene/{}", crate::VERSION),
        )];
        let format = match self.format {
            Format::OpenAi => Vec::new(),
            Format::Anthropic => anthropic::headers(),
        };
        let key = key.map(|key| key_header(self.auth, key.expose()));
        headers.extend(
            format
                .into_iter()
                .chain(key)
                .map(|(name, value)| (name.to_owned(), value)),
        );
        let session = session.to_string();
        let clear = self
            .extra_headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()));
        let secret = secrets.iter().map(|(name, value)| (*name, value.expose()));
        for (name, value) in clear.chain(secret) {
            headers.retain(|(sent, _)| !sent.eq_ignore_ascii_case(name));
            headers.push((name.to_owned(), value.replace(SESSION_ID, &session)));
        }
        headers
    }

    /// The models the server lists, asked with the headers and the key of a request.
    /// Blocks: never on the UI thread.
    pub fn models(&self) -> Result<Vec<String>, Failure> {
        let secrets = self.secret_values()?;
        let key = self.key()?;
        let hidden: Vec<&Secret> = secrets
            .iter()
            .map(|(_, value)| value)
            .chain(key.as_ref())
            .collect();
        let url = match self.format {
            Format::OpenAi => openai::models_url(&self.base_url),
            Format::Anthropic => anthropic::models_url(&self.base_url),
        };
        let mut get = self.agent(Some(MODELS_TIMEOUT)).get(&url);
        for (name, value) in self.headers(key.as_ref(), &secrets, Uuid::now_v7()) {
            get = get.header(name, value);
        }
        let mut response = accepted(get.call(), &hidden)?;
        model_ids(&read_body(&mut response).ok_or(Failure::Interrupted)?)
    }

    fn is_local_host(&self) -> bool {
        self.address()
            .is_some_and(|uri| uri.host().is_some_and(is_local_host))
    }

    /// The values of the secret headers, all from the keychain.
    fn secret_values(&self) -> Result<Vec<(&str, Secret)>, Failure> {
        self.secret_headers
            .iter()
            .map(
                |header| match self.keychain.read(&header_account(&self.name, header)) {
                    Ok(value) => Ok((header.as_str(), value)),
                    Err(KeychainError::Missing) => Err(Failure::MissingHeader(header.clone())),
                    Err(error) => Err(Failure::Keychain(error)),
                },
            )
            .collect()
    }

    /// The key to send: from the variable `api_key_env` names, else from the keychain. A
    /// local API may have none, as one authenticated by a secret header.
    fn key(&self) -> Result<Option<Secret>, Failure> {
        if let Some(variable) = &self.api_key_env {
            return match (self.env)(variable).map(|value| value.trim().to_owned()) {
                Some(value) if !value.is_empty() => Ok(Some(Secret::from_env(value))),
                _ => Err(Failure::MissingVariable(variable.clone())),
            };
        }
        let optional = self.is_local_host()
            || (self.extra_headers.keys().chain(&self.secret_headers))
                .any(|name| is_auth_header(name));
        match self.keychain.read(&self.name) {
            Ok(key) => Ok(Some(key)),
            Err(KeychainError::Missing | KeychainError::Unavailable) if optional => Ok(None),
            Err(KeychainError::Missing) => Err(Failure::MissingKey),
            Err(error) => Err(Failure::Keychain(error)),
        }
    }

    /// An agent which follows no redirect, so that the key and the content only go to the
    /// configured host, and uses no proxy to reach this computer.
    fn agent(&self, total: Option<Duration>) -> ureq::Agent {
        let mut config = ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .timeout_global(total)
            .max_redirects(0)
            .http_status_as_error(false);
        if self.is_local_host() {
            config = config.proxy(None);
        }
        config.build().into()
    }

    /// The body of a successful `GET` of `path` on the server of a local API, `None` when
    /// it answers anything else. An error when it does not answer.
    fn probe(&self, path: &str) -> Result<Option<String>, ()> {
        let uri = self.address().ok_or(())?;
        let (Some(scheme), Some(authority)) = (uri.scheme_str(), uri.authority()) else {
            return Err(());
        };
        let url = format!("{scheme}://{authority}{path}");
        let mut response = self
            .agent(Some(PROBE_TIMEOUT))
            .get(&url)
            .call()
            .map_err(|error| log::debug!("cannot ask the local server: {error}"))?;
        if response.status().as_u16() != 200 {
            return Ok(None);
        }
        read_body(&mut response).map(Some).ok_or(())
    }

    /// Where a model served on this computer runs: Ollama also serves remote ones.
    fn local_model(&self) -> Locality {
        if self.model.ends_with(":cloud") || self.model.ends_with("-cloud") {
            return Locality::Remote;
        }
        let Ok(tags) = self.probe("/api/tags") else {
            return Locality::Remote;
        };
        let tags: Option<Value> = tags.and_then(|body| serde_json::from_str(&body).ok());
        if let Some(models) = tags.as_ref().and_then(|tags| tags["models"].as_array()) {
            let latest = format!("{}:latest", self.model);
            let is_model = |name: &Value| {
                name.as_str()
                    .is_some_and(|name| name == self.model || name == latest)
            };
            let entry = models
                .iter()
                .find(|entry| is_model(&entry["name"]) || is_model(&entry["model"]));
            return match entry {
                Some(entry) if entry["remote_host"].as_str().is_none_or(str::is_empty) => {
                    Locality::Local
                }
                _ => Locality::Remote,
            };
        }
        // No list: only Ollama is known to serve remote models.
        match self.probe("/") {
            Ok(Some(body)) if body.contains("Ollama") => Locality::Remote,
            Ok(_) => Locality::Local,
            Err(()) => Locality::Remote,
        }
    }
}

impl Provider for Api {
    fn locality(&self) -> Locality {
        if self.is_local_host() {
            self.local_model()
        } else {
            Locality::Remote
        }
    }

    fn run(&self, request: &Request, cancel: &Cancel, emit: &mut dyn FnMut(Event)) {
        let read = self
            .secret_values()
            .and_then(|secrets| Ok((secrets, self.key()?)));
        let (secrets, key) = match read {
            Ok(read) => read,
            Err(failure) => return emit(Event::Failed(failure)),
        };
        // Removed from whatever is shown of an error.
        let hidden: Vec<&Secret> = secrets
            .iter()
            .map(|(_, value)| value)
            .chain(key.as_ref())
            .collect();
        // Reading the key may have waited for the user to unlock the keychain.
        if cancel.is_cancelled() {
            return;
        }
        let (url, body) = match self.format {
            Format::OpenAi => (
                openai::url(&self.base_url),
                openai::body(&self.model, request),
            ),
            Format::Anthropic => (
                anthropic::url(&self.base_url),
                anthropic::body(&self.model, request),
            ),
        };
        let mut post = self
            .agent(None)
            .post(&url)
            .header("content-type", "application/json");
        for (name, value) in self.headers(key.as_ref(), &secrets, request.session) {
            post = post.header(name, value);
        }
        let response = post.send(body.to_string());
        if cancel.is_cancelled() {
            return;
        }
        let mut response = match accepted(response, &hidden) {
            Ok(response) => response,
            Err(failure) => return emit(Event::Failed(failure)),
        };
        let steps = match self.format {
            Format::OpenAi => openai::steps,
            Format::Anthropic => anthropic::steps,
        };
        let reader = response.body_mut().as_reader();
        read_stream(reader, steps, cancel, &mut |event| {
            emit(match event {
                Event::Failed(Failure::Server(text)) => {
                    Event::Failed(Failure::Server(detail(&text, &hidden)))
                }
                event => event,
            });
        });
    }
}

#[cfg(test)]
mod tests;
