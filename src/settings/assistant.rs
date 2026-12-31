//! What the assistant section of the settings does: the provider being edited and what
//! is wrong with it, then the writes to the keychain and the test request, each on a
//! thread of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use uuid::Uuid;

use crate::assistant::provider::{self, Api, Cancel, Event, Failure, Provider, Request};
use crate::assistant::{Message, Role};
use crate::config::{AiAuth, AiModel, AiPreview, AiProvider, AiProviderType};
use crate::config::{check_base_url, check_header, check_header_name, check_header_value};
use crate::config::{is_provider_name, is_variable_name};
use crate::i18n::ValueError;
use crate::platform::keychain::{
    self, Keychain, KeychainError, Secret, SystemKeychain, header_account,
};

/// The whole of a test request: nothing of the terminal goes with it.
const TEST_SYSTEM: &str = "You are being tested. Answer in one word.";
const TEST_PROMPT: &str = "Reply with OK.";

/// The key being typed: no log shows it.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct KeyInput(pub String);

impl KeyInput {
    /// The key typed, if any.
    pub fn secret(&self) -> Option<Secret> {
        let typed = self.0.trim();
        (!typed.is_empty()).then(|| Secret::new(typed))
    }
}

impl fmt::Debug for KeyInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyInput(..)")
    }
}

/// A header line of the form, as typed. The value of a secret one is only what is to be
/// stored: the stored one is never read back.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct HeaderLine {
    pub name: String,
    pub value: String,
    pub secret: bool,
}

impl fmt::Debug for HeaderLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeaderLine")
            .field("name", &self.name)
            .field("secret", &self.secret)
            .finish_non_exhaustive()
    }
}

/// Why the provider being edited cannot be saved.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Name(ValueError),
    NameTaken,
    Model,
    Address(ValueError),
    KeyVariable,
    Header(ValueError),
    ModelTwice,
}

/// The fields of the provider being edited, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    /// The provider as the file has it, `None` for a new one.
    pub original: Option<(String, AiProvider)>,
    pub name: String,
    pub kind: AiProviderType,
    pub model: String,
    pub base_url: String,
    pub api_key_env: String,
    pub command: String,
    /// `None` follows the type.
    pub auth: Option<AiAuth>,
    /// The lines of the headers.
    pub headers: Vec<HeaderLine>,
    pub preview: AiPreview,
    /// The lines of the offered models.
    pub models: Vec<AiModel>,
}

impl Form {
    /// The form of a new provider.
    pub fn new() -> Self {
        Self {
            original: None,
            name: String::new(),
            kind: AiProviderType::ClaudeCode,
            model: String::new(),
            base_url: String::new(),
            api_key_env: String::new(),
            command: String::new(),
            auth: None,
            headers: Vec::new(),
            preview: AiPreview::default(),
            models: Vec::new(),
        }
    }

    /// The form of the provider `name` of the file.
    pub fn of(name: &str, provider: &AiProvider) -> Self {
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        Self {
            original: Some((name.to_owned(), provider.clone())),
            name: name.to_owned(),
            kind: provider.kind,
            model: text(&provider.model),
            base_url: text(&provider.base_url),
            api_key_env: text(&provider.api_key_env),
            command: text(&provider.command),
            auth: provider.auth,
            headers: {
                let clear = provider.headers.iter().map(|(name, value)| HeaderLine {
                    name: name.clone(),
                    value: value.clone(),
                    secret: false,
                });
                let secret = provider.secret_headers.iter().map(|name| HeaderLine {
                    name: name.clone(),
                    value: String::new(),
                    secret: true,
                });
                clear.chain(secret).collect()
            },
            preview: provider.preview,
            models: provider.models.clone(),
        }
    }

    pub fn name(&self) -> &str {
        self.name.trim()
    }

    /// The table the fields describe, with the keys its type uses only.
    pub fn provider(&self) -> AiProvider {
        let text = |value: &str, taken: bool| {
            let value = value.trim();
            (taken && !value.is_empty()).then(|| value.to_owned())
        };
        let api = !self.kind.is_cli();
        AiProvider {
            kind: self.kind,
            model: text(&self.model, true),
            base_url: text(&self.base_url, api),
            api_key_env: text(&self.api_key_env, api),
            command: text(&self.command, !api),
            auth: self.auth.filter(|_| api),
            headers: self
                .header_lines()
                .filter(|(_, _, secret)| api && !secret)
                .map(|(name, value, _)| (name.to_owned(), value.to_owned()))
                .collect::<BTreeMap<_, _>>(),
            secret_headers: self
                .header_lines()
                .filter(|(name, _, secret)| api && *secret && !name.is_empty())
                .map(|(name, _, _)| name.to_owned())
                .collect::<BTreeSet<_>>(),
            preview: self.preview,
            models: self
                .models
                .iter()
                .map(|model| AiModel {
                    name: model.name.trim().to_owned(),
                    images: model.images,
                })
                .filter(|model| !model.name.is_empty())
                .collect(),
        }
    }

    /// The header lines with something typed in them, trimmed: name, value, secret.
    fn header_lines(&self) -> impl Iterator<Item = (&str, &str, bool)> {
        self.headers
            .iter()
            .map(|line| (line.name.trim(), line.value.trim(), line.secret))
            .filter(|(name, value, _)| !name.is_empty() || !value.is_empty())
    }

    /// Whether the keychain has, as far as the file tells, a value for this header.
    pub fn is_stored(&self, header: &str) -> bool {
        self.original.as_ref().is_some_and(|(_, provider)| {
            provider
                .secret_headers
                .iter()
                .any(|name| name.eq_ignore_ascii_case(header.trim()))
        })
    }

    /// The values of the secret headers typed, to be stored in the keychain.
    pub fn secret_values(&self) -> Vec<(String, Secret)> {
        self.header_lines()
            .filter(|(name, value, secret)| {
                !self.kind.is_cli() && *secret && !name.is_empty() && !value.is_empty()
            })
            .map(|(name, value, _)| (name.to_owned(), Secret::new(value)))
            .collect()
    }

    /// The secret headers of the file the form no longer has: their values are to be
    /// removed from the keychain.
    pub fn forgotten_headers(&self) -> Vec<String> {
        let Some((_, original)) = &self.original else {
            return Vec::new();
        };
        let kept = self.provider().secret_headers;
        original
            .secret_headers
            .iter()
            .filter(|name| !kept.iter().any(|kept| kept.eq_ignore_ascii_case(name)))
            .cloned()
            .collect()
    }

    /// The first thing wrong with each header line.
    fn header_problems(&self) -> impl Iterator<Item = Problem> {
        let mut seen = BTreeSet::new();
        self.header_lines()
            .filter_map(move |(name, value, secret)| {
                let checked = if !secret {
                    check_header(name, value)
                } else if value.is_empty() && !self.is_stored(name) {
                    check_header_name(name).and(Err(ValueError::NotEmpty))
                } else {
                    check_header_name(name).and_then(|()| check_header_value(value))
                };
                let checked = checked.and_then(|()| {
                    if seen.insert(name.to_ascii_lowercase()) {
                        Ok(())
                    } else {
                        Err(ValueError::HeaderTwice)
                    }
                });
                checked.err().map(Problem::Header)
            })
    }

    /// Whether the models of the server can be asked with what is typed: no name of a
    /// model is needed, nor one of a new provider, which has nothing stored.
    pub fn can_load_models(&self, taken: bool) -> bool {
        !self.kind.is_cli()
            && self.problems(taken).iter().all(|problem| match problem {
                Problem::Model | Problem::ModelTwice => true,
                Problem::Name(_) => self.name().is_empty(),
                _ => false,
            })
    }

    /// Whether the fields differ from the file.
    pub fn modified(&self) -> bool {
        match &self.original {
            Some((_, provider)) => *provider != self.provider(),
            None => true,
        }
    }

    /// What keeps the provider from being saved; `taken` is whether a new provider's name
    /// is already used.
    pub fn problems(&self, taken: bool) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.original.is_none() {
            if !is_provider_name(self.name()) {
                problems.push(Problem::Name(ValueError::ProviderName));
            } else if taken {
                problems.push(Problem::NameTaken);
            }
        }
        let provider = self.provider();
        if !self.kind.is_cli() && provider.model.is_none() {
            problems.push(Problem::Model);
        }
        if let Some(Err(reason)) = provider.base_url.as_deref().map(check_base_url) {
            problems.push(Problem::Address(reason));
        }
        if provider
            .api_key_env
            .as_deref()
            .is_some_and(|name| !is_variable_name(name))
        {
            problems.push(Problem::KeyVariable);
        }
        if !self.kind.is_cli() {
            problems.extend(self.header_problems());
        }
        let mut names = BTreeSet::new();
        if !provider
            .models
            .iter()
            .all(|model| names.insert(model.name.as_str()))
        {
            problems.push(Problem::ModelTwice);
        }
        problems
    }
}

/// What the section asks of the keychain or of a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantOp {
    /// Writes the provider to the file, then the key and the secret headers typed to the
    /// keychain, and removes there those the provider no longer has.
    Save {
        name: String,
        provider: Box<AiProvider>,
        key: Option<Secret>,
        headers: Vec<(String, Secret)>,
        forgotten: Vec<String>,
    },
    /// Removes the provider from the file, with its key and its secret headers.
    Remove {
        name: String,
        kind: AiProviderType,
        headers: Vec<String>,
    },
    /// Forgets the key of a provider.
    RemoveKey(String),
    /// Asks the server of the API as typed for its models.
    Models {
        id: u64,
        name: String,
        provider: Box<AiProvider>,
        key: Option<Secret>,
        headers: Vec<(String, Secret)>,
    },
    /// Sends the test request to the provider as typed.
    Test {
        id: u64,
        name: String,
        provider: Box<AiProvider>,
        key: Option<Secret>,
        headers: Vec<(String, Secret)>,
    },
}

/// What a change of a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDone {
    Stored,
    Removed,
}

/// What a thread of the settings hands back to the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Key {
        name: String,
        result: Result<KeyDone, KeychainError>,
    },
    Test {
        id: u64,
        result: Result<(), Failure>,
    },
    Models {
        id: u64,
        result: Result<Vec<String>, Failure>,
    },
    /// The theme file chosen in the dialog of the theme editor, if any.
    ThemeFile(Option<std::path::PathBuf>),
}

/// Where the threads send their replies.
pub type Replies = Arc<dyn Fn(Reply) + Send + Sync>;

/// A number no other test or list of models of the process has.
pub fn request_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Stores `writes` then removes `deletes`, accounts of the keychain belonging to the
/// provider `name`, off the UI thread. `replies` is told once, with the first failure;
/// without it only the log tells, as for a provider removed, which maybe had nothing.
pub fn change_keychain<K: Keychain + 'static>(
    keychain: K,
    name: String,
    writes: Vec<(String, Secret)>,
    deletes: Vec<String>,
    replies: Option<Replies>,
) {
    if writes.is_empty() && deletes.is_empty() {
        return;
    }
    let spawned = keychain::in_background(keychain, move |keychain| {
        let done = if writes.is_empty() {
            KeyDone::Removed
        } else {
            KeyDone::Stored
        };
        let written = writes
            .iter()
            .map(|(account, value)| keychain.write(account, value));
        let deleted = deletes
            .iter()
            .map(|account| match keychain.delete(account) {
                Ok(()) | Err(KeychainError::Missing) => Ok(()),
                Err(error) => Err(error),
            });
        // Every account is tried, whatever fails.
        let mut result = Ok(done);
        for outcome in written.chain(deleted) {
            if let Err(error) = outcome {
                if replies.is_some() {
                    log::warn!("cannot change the keychain for {name}: {error}");
                } else {
                    log::debug!("nothing removed from the keychain for {name}: {error}");
                }
                result = result.and(Err(error));
            }
        }
        if let Some(replies) = replies {
            replies(Reply::Key { name, result });
        }
    });
    if let Err(error) = spawned {
        log::warn!("cannot start the keychain thread: {error}");
    }
}

/// The keychain, with what was just typed in place of what it holds, so that it is tested
/// before being saved.
struct Typed {
    typed: BTreeMap<String, Secret>,
    stored: Box<dyn Keychain>,
}

impl Keychain for Typed {
    fn read(&self, account: &str) -> Result<Secret, KeychainError> {
        match self.typed.get(account) {
            Some(value) => Ok(value.clone()),
            None => self.stored.read(account),
        }
    }

    fn write(&self, _: &str, _: &Secret) -> Result<(), KeychainError> {
        Err(KeychainError::Unavailable)
    }

    fn delete(&self, _: &str) -> Result<(), KeychainError> {
        Err(KeychainError::Unavailable)
    }
}

/// The API `table` describes, with what was typed, else what is stored.
pub fn typed_api(
    name: &str,
    table: &AiProvider,
    key: Option<Secret>,
    headers: Vec<(String, Secret)>,
) -> Option<Api> {
    let mut typed: BTreeMap<String, Secret> = headers
        .into_iter()
        .map(|(header, value)| (header_account(name, &header), value))
        .collect();
    typed.extend(key.map(|key| (name.to_owned(), key)));
    if typed.is_empty() {
        return Api::new(name, table, Box::new(SystemKeychain));
    }
    let keychain = Typed {
        typed,
        stored: Box::new(SystemKeychain),
    };
    Api::new(name, table, Box::new(keychain))
}

/// The provider to test: with what was typed, else what is stored.
pub fn tested(
    name: &str,
    table: &AiProvider,
    key: Option<Secret>,
    headers: Vec<(String, Secret)>,
) -> Option<Box<dyn Provider>> {
    if table.kind.is_cli() {
        return provider::create(name, table);
    }
    typed_api(name, table, key, headers).map(|api| Box::new(api) as Box<dyn Provider>)
}

/// Asks `api` for its models on a thread of its own. Nothing is replied once cancelled.
pub fn load_models(api: Api, id: u64, cancel: Cancel, replies: Replies) {
    let spawned = thread::Builder::new()
        .name("assistant-models".to_owned())
        .spawn(move || {
            let result = api.models();
            if !cancel.is_cancelled() {
                replies(Reply::Models { id, result });
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot start the thread listing the models: {error}");
    }
}

/// Sends the test request to `provider` on a thread of its own. Nothing is replied once
/// cancelled.
pub fn test(provider: Box<dyn Provider>, id: u64, cancel: Cancel, replies: Replies) {
    let spawned = thread::Builder::new()
        .name("assistant-test".to_owned())
        .spawn(move || {
            let request = Request {
                session: Uuid::now_v7(),
                system: TEST_SYSTEM.to_owned(),
                messages: vec![Message {
                    role: Role::User,
                    content: TEST_PROMPT.to_owned(),
                    images: Vec::new(),
                }],
            };
            let mut result = Err(Failure::Interrupted);
            provider.run(&request, &cancel, &mut |event| match event {
                Event::Done => result = Ok(()),
                Event::Failed(failure) => result = Err(failure),
                Event::Text(_) => {}
            });
            if !cancel.is_cancelled() {
                replies(Reply::Test { id, result });
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot start the assistant test thread: {error}");
    }
}

#[cfg(test)]
mod tests;
