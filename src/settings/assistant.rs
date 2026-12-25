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
use crate::config::{AiAuth, AiPreview, AiProvider, AiProviderType};
use crate::config::{check_base_url, check_header, is_provider_name, is_variable_name};
use crate::i18n::ValueError;
use crate::platform::keychain::{self, Keychain, KeychainError, Secret};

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

/// Why the provider being edited cannot be saved.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Name(ValueError),
    NameTaken,
    Model,
    Address(ValueError),
    KeyVariable,
    Header(ValueError),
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
    /// The lines of the headers, name then value.
    pub headers: Vec<(String, String)>,
    pub preview: AiPreview,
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
            headers: provider
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            preview: provider.preview,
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
                .filter(|_| api)
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect::<BTreeMap<_, _>>(),
            preview: self.preview,
        }
    }

    /// The header lines with something typed in them, trimmed.
    fn header_lines(&self) -> impl Iterator<Item = (&str, &str)> {
        self.headers
            .iter()
            .map(|(name, value)| (name.trim(), value.trim()))
            .filter(|(name, value)| !name.is_empty() || !value.is_empty())
    }

    /// The first thing wrong with each header line.
    fn header_problems(&self) -> impl Iterator<Item = Problem> {
        let mut seen = BTreeSet::new();
        self.header_lines().filter_map(move |(name, value)| {
            let checked = check_header(name, value).and_then(|()| {
                if seen.insert(name.to_ascii_lowercase()) {
                    Ok(())
                } else {
                    Err(ValueError::HeaderTwice)
                }
            });
            checked.err().map(Problem::Header)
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
        problems
    }
}

/// What the section asks of the keychain or of a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantOp {
    /// Writes the provider to the file, then its key to the keychain when one is typed.
    Save {
        name: String,
        provider: Box<AiProvider>,
        key: Option<Secret>,
    },
    /// Removes the provider from the file, and its key.
    Remove { name: String, kind: AiProviderType },
    /// Forgets the key of a provider.
    RemoveKey(String),
    /// Sends the test request to the provider as typed.
    Test {
        id: u64,
        name: String,
        provider: Box<AiProvider>,
        key: Option<Secret>,
    },
}

/// What a change of a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDone {
    Stored,
    Removed,
}

/// What a thread of the section hands back to the UI thread.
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
}

/// Where the threads send their replies.
pub type Replies = Arc<dyn Fn(Reply) + Send + Sync>;

/// A number no other test request of the process has.
pub fn test_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Stores the key of the provider `name`, off the UI thread.
pub fn store_key<K: Keychain + 'static>(keychain: K, name: String, key: Secret, replies: Replies) {
    let spawned = keychain::in_background(keychain, move |keychain| {
        let result = keychain.write(&name, &key).map(|()| KeyDone::Stored);
        if let Err(error) = &result {
            log::warn!("cannot store the key of {name}: {error}");
        }
        replies(Reply::Key { name, result });
    });
    if let Err(error) = spawned {
        log::warn!("cannot start the keychain thread: {error}");
    }
}

/// Forgets the key of the provider `name`, off the UI thread. A provider removed had
/// maybe none: `replies` is then `None`, and only the log tells.
pub fn remove_key<K: Keychain + 'static>(keychain: K, name: String, replies: Option<Replies>) {
    let spawned = keychain::in_background(keychain, move |keychain| {
        let result = match keychain.delete(&name) {
            Ok(()) | Err(KeychainError::Missing) => Ok(KeyDone::Removed),
            Err(error) => Err(error),
        };
        match replies {
            Some(replies) => {
                if let Err(error) = &result {
                    log::warn!("cannot remove the key of {name}: {error}");
                }
                replies(Reply::Key { name, result });
            }
            None => {
                if let Err(error) = result {
                    log::debug!("no key removed for {name}: {error}");
                }
            }
        }
    });
    if let Err(error) = spawned {
        log::warn!("cannot start the keychain thread: {error}");
    }
}

/// A keychain holding the key just typed, so that it is tested before being saved.
struct Typed(Secret);

impl Keychain for Typed {
    fn read(&self, _: &str) -> Result<Secret, KeychainError> {
        Ok(self.0.clone())
    }

    fn write(&self, _: &str, _: &Secret) -> Result<(), KeychainError> {
        Err(KeychainError::Unavailable)
    }

    fn delete(&self, _: &str) -> Result<(), KeychainError> {
        Err(KeychainError::Unavailable)
    }
}

/// The provider to test: with the key typed when there is one, else the stored one.
pub fn tested(name: &str, table: &AiProvider, key: Option<Secret>) -> Option<Box<dyn Provider>> {
    match key {
        Some(key) if !table.kind.is_cli() => Api::new(name, table, Box::new(Typed(key)))
            .map(|api| Box::new(api) as Box<dyn Provider>),
        _ => provider::create(name, table),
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
