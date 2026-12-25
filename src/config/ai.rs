//! The `[ai]` section: the assistant, off by default, and its providers, one free
//! `[ai.providers.<name>]` table each.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{Ipv4Addr, Ipv6Addr};

use toml::Spanned;
use toml::de::{DeTable, DeValue};
use ureq::http::Uri;

use super::error::{ConfigErrorKind, key_path};
use super::reader::Reader;
use crate::i18n::{ConfigMsg, ValueError};

/// The table of the providers, as written in the file.
const PROVIDERS: &str = "ai.providers";
/// The value of `ai.provider` asking for the provider used last. Not a provider name.
pub const LAST_USED: &str = "@last-used";

/// How a provider is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderType {
    /// The `claude` command, with its own account.
    ClaudeCode,
    /// The `codex` command, with its own account.
    Codex,
    /// An HTTP API in the OpenAI format (OpenAI, Ollama...).
    OpenAi,
    /// The HTTP API of Anthropic.
    Anthropic,
}

impl AiProviderType {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, AiProviderType); 4] = [
        ("claude-code", AiProviderType::ClaudeCode),
        ("codex", AiProviderType::Codex),
        ("openai", AiProviderType::OpenAi),
        ("anthropic", AiProviderType::Anthropic),
    ];

    /// The value of `config.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
        }
    }

    /// Whether it is a command of the system, and not an HTTP API.
    pub fn is_cli(self) -> bool {
        matches!(self, Self::ClaudeCode | Self::Codex)
    }

    /// How an API of this type usually receives its key.
    pub fn default_auth(self) -> AiAuth {
        match self {
            Self::Anthropic => AiAuth::XApiKey,
            _ => AiAuth::Bearer,
        }
    }

    /// Whether the key `key` of a provider means something for this type.
    fn takes(self, key: &str) -> bool {
        match key {
            "base_url" | "api_key_env" | "auth" | "headers" | "secret_headers" => !self.is_cli(),
            "command" => self.is_cli(),
            _ => true,
        }
    }
}

/// When the content is shown before it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiPreview {
    /// Before each sending to a remote provider.
    #[default]
    Auto,
    /// Before each sending, to a local provider too.
    Always,
}

impl AiPreview {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, AiPreview); 2] =
        [("auto", AiPreview::Auto), ("always", AiPreview::Always)];

    /// The value of `config.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
        }
    }
}

/// The header an API receives its key in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAuth {
    /// `Authorization: Bearer <key>`.
    Bearer,
    /// `x-api-key: <key>`.
    XApiKey,
}

impl AiAuth {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, AiAuth); 2] =
        [("bearer", AiAuth::Bearer), ("x-api-key", AiAuth::XApiKey)];

    /// The value of `config.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bearer => "bearer",
            Self::XApiKey => "x-api-key",
        }
    }
}

/// An `[[ai.providers.<name>.models]]` table: a model offered in the panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiModel {
    pub name: String,
    /// Whether it reads images.
    pub images: bool,
}

/// An `[ai.providers.<name>]` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProvider {
    pub kind: AiProviderType,
    /// Always set for an API; a command has its own default.
    pub model: Option<String>,
    /// Address of the API, `None` for the public one of its type.
    pub base_url: Option<String>,
    /// Environment variable holding the API key, `None` for the system keychain.
    pub api_key_env: Option<String>,
    /// Path of the command, `None` to look for it in `PATH`.
    pub command: Option<String>,
    /// How the API receives its key, `None` for the usual way of its type.
    pub auth: Option<AiAuth>,
    /// Extra HTTP headers of an API, sent in clear. Names are unique whatever their case.
    pub headers: BTreeMap<String, String>,
    /// Names of the HTTP headers whose value is in the keychain. None is in `headers`.
    pub secret_headers: BTreeSet<String>,
    pub preview: AiPreview,
    /// The models offered besides the default one. No name twice.
    pub models: Vec<AiModel>,
}

impl AiProvider {
    /// What a request is asked of when `picked` was chosen: `None` for the default
    /// model, as for a name no longer offered.
    pub fn offered<'a>(&'a self, picked: Option<&str>) -> Option<&'a str> {
        self.models
            .iter()
            .map(|model| model.name.as_str())
            .find(|&name| Some(name) == picked && self.model.as_deref() != picked)
    }

    /// What can be chosen: the default model (`None`), then the other offered ones.
    pub fn choices(&self) -> Vec<Option<String>> {
        let others = self
            .models
            .iter()
            .filter(|model| Some(&model.name) != self.model.as_ref())
            .map(|model| Some(model.name.clone()));
        std::iter::once(None).chain(others).collect()
    }

    /// This provider asking the model `picked` (see [`Self::offered`]).
    pub fn with_model(&self, picked: Option<&str>) -> AiProvider {
        let mut provider = self.clone();
        if let Some(name) = self.offered(picked) {
            provider.model = Some(name.to_owned());
        }
        provider
    }

    /// Whether the model asked when `picked` was chosen reads images.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used once images can be attached to a question")
    )]
    pub fn reads_images(&self, picked: Option<&str>) -> bool {
        let asked = self.offered(picked).or(self.model.as_deref());
        self.models
            .iter()
            .any(|model| model.images && Some(model.name.as_str()) == asked)
    }
}

/// The `[ai]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiConfig {
    pub enabled: bool,
    /// Name of the default provider, `None` when it is not set.
    pub provider: Option<String>,
    pub providers: BTreeMap<String, AiProvider>,
}

impl AiConfig {
    /// Whether the default provider is the one used last.
    pub fn follows_last_used(&self) -> bool {
        self.provider.as_deref() == Some(LAST_USED)
    }

    /// The default provider with its name: the one `provider` names, or the first one
    /// when it is not set. A name without a provider gives none, never another one.
    /// With [`LAST_USED`], `last` is it, or the first one while it names no provider.
    pub fn default_provider(&self, last: Option<&str>) -> Option<(&str, &AiProvider)> {
        match &self.provider {
            Some(name) if name == LAST_USED => last
                .and_then(|last| self.providers.get_key_value(last))
                .or_else(|| self.providers.first_key_value()),
            Some(name) => self.providers.get_key_value(name),
            None => self.providers.first_key_value(),
        }
        .map(|(name, provider)| (name.as_str(), provider))
    }
}

/// Whether `name` can name a provider: a TOML key without quotes, which is also the
/// account of its key in the keychain.
pub fn is_provider_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Whether `host`, the one of a URL, is this computer. A private network is not.
pub fn is_local_host(host: &str) -> bool {
    let address = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'));
    if let Some(address) = address {
        return address.parse() == Ok(Ipv6Addr::LOCALHOST);
    }
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<Ipv4Addr>()
            .is_ok_and(|address| address.is_loopback())
}

/// Checks the address of an API: `https`, or `http` to this computer only, since the key
/// and the content would travel in clear.
pub fn check_base_url(url: &str) -> Result<(), ValueError> {
    // `Uri` drops the fragment without a word.
    let uri = (!url.contains('#'))
        .then(|| url.parse::<Uri>().ok())
        .flatten()
        .ok_or(ValueError::BaseUrl)?;
    let host = uri.host().filter(|host| !host.is_empty());
    let credentials = uri.authority().is_some_and(|a| a.as_str().contains('@'));
    let (Some(host), false, None) = (host, credentials, uri.query()) else {
        return Err(ValueError::BaseUrl);
    };
    match uri.scheme_str() {
        Some("https") => Ok(()),
        Some("http") if is_local_host(host) => Ok(()),
        Some("http") => Err(ValueError::RemoteHttp),
        _ => Err(ValueError::BaseUrl),
    }
}

/// Whether `name` can be an environment variable. Strict, so that a key pasted here by
/// mistake is refused.
pub fn is_variable_name(name: &str) -> bool {
    !name.starts_with(|c: char| c.is_ascii_digit())
        && !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Headers Graphene writes itself: a configured one would break the request.
const RESERVED_HEADERS: [&str; 5] = [
    "content-type",
    "content-length",
    "host",
    "connection",
    "transfer-encoding",
];

/// Headers whose value is a secret, never written in the file.
const SECRET_HEADERS: [&str; 4] = ["authorization", "x-api-key", "api-key", "cookie"];

/// Headers which authenticate a request by themselves: with one, the key is optional.
const AUTH_HEADERS: [&str; 3] = ["authorization", "x-api-key", "api-key"];

/// Whether `name` authenticates a request.
pub fn is_auth_header(name: &str) -> bool {
    AUTH_HEADERS.iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Checks the name of a header whose value is secret.
pub fn check_header_name(name: &str) -> Result<(), ValueError> {
    let token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    if name.is_empty() || !name.bytes().all(token) {
        Err(ValueError::HeaderName)
    } else if RESERVED_HEADERS
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
    {
        Err(ValueError::HeaderReserved)
    } else {
        Ok(())
    }
}

/// Checks the value of a header. The error never holds it.
pub fn check_header_value(value: &str) -> Result<(), ValueError> {
    if value.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) {
        Ok(())
    } else {
        Err(ValueError::HeaderValue)
    }
}

/// Checks a header written in clear. The error never holds the value.
pub fn check_header(name: &str, value: &str) -> Result<(), ValueError> {
    check_header_name(name)?;
    if SECRET_HEADERS.iter().any(|n| name.eq_ignore_ascii_case(n)) {
        Err(ValueError::HeaderSecret)
    } else {
        check_header_value(value)
    }
}

/// The value of `values` named `value`.
fn choice<T: Copy>(value: &str, values: &[(&str, T)]) -> Result<T, ValueError> {
    values
        .iter()
        .find(|(name, _)| *name == value)
        .map(|&(_, choice)| choice)
        .ok_or_else(|| ValueError::NotOneOf {
            value: value.to_owned(),
            expected: values
                .iter()
                .map(|(name, _)| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(", "),
        })
}

fn not_empty(value: &str) -> Result<String, ValueError> {
    if value.trim().is_empty() {
        Err(ValueError::NotEmpty)
    } else {
        Ok(value.to_owned())
    }
}

impl Reader<'_> {
    /// Reads the `[ai.providers.<name>]` tables. A provider with an invalid value keeps
    /// the one of `previous` as a whole, or is dropped: falling back to a default value
    /// key by key could send the content to another host or without its preview.
    pub(super) fn read_ai_providers(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        providers: &mut BTreeMap<String, AiProvider>,
        previous: &BTreeMap<String, AiProvider>,
    ) {
        let DeValue::Table(tables) = value.get_ref() else {
            self.ai_error(
                value,
                PROVIDERS.to_owned(),
                ConfigMsg::MustBeTable(PROVIDERS.to_owned()),
            );
            providers.clone_from(previous);
            return;
        };
        for (key, value) in tables.iter() {
            let name = key.get_ref().as_ref();
            let path = key_path(&["ai", "providers", name]);
            if !is_provider_name(name) {
                let reason = ValueError::ProviderName;
                self.ai_error(
                    value,
                    path.clone(),
                    ConfigMsg::InvalidValue { path, reason },
                );
                continue;
            }
            let provider = match value.get_ref() {
                DeValue::Table(table) => self.read_ai_provider(value, table, &path),
                _ => {
                    self.ai_error(value, path.clone(), ConfigMsg::MustBeTable(path));
                    None
                }
            };
            if let Some(provider) = provider.or_else(|| previous.get(name).cloned()) {
                providers.insert(name.to_owned(), provider);
            }
        }
    }

    /// The provider of `table`, `None` when one of its values is invalid or a required
    /// key is missing.
    fn read_ai_provider(
        &mut self,
        item: &Spanned<DeValue<'_>>,
        table: &DeTable<'_>,
        path: &str,
    ) -> Option<AiProvider> {
        let mut valid = true;
        let mut kind = None;
        let mut model = None;
        let mut base_url = None;
        let mut api_key_env = None;
        let mut command = None;
        let mut auth = None;
        let mut headers = BTreeMap::new();
        let mut secret_headers = BTreeSet::new();
        let mut secrets_item = None;
        let mut preview = AiPreview::default();
        let mut models = Vec::new();
        for (key, value) in table.iter() {
            let name = key.get_ref().as_ref();
            let key_path = format!("{path}.{name}");
            if name == "api_key" {
                // Neither the message nor the log ever holds the value.
                self.ai_error(value, key_path.clone(), ConfigMsg::ApiKeyInFile(key_path));
                continue;
            }
            if !matches!(
                name,
                "type"
                    | "model"
                    | "base_url"
                    | "api_key_env"
                    | "command"
                    | "auth"
                    | "headers"
                    | "secret_headers"
                    | "preview"
                    | "models"
            ) {
                self.unknown_key(
                    Some(path),
                    name,
                    matches!(value.get_ref(), DeValue::Table(_)),
                    Some(key.span()),
                );
                continue;
            }
            if name == "models" {
                valid &= self.read_ai_models(value, &key_path, &mut models);
                continue;
            }
            if name == "headers" {
                valid &= self.read_ai_headers(value, &key_path, &mut headers);
                continue;
            }
            if name == "secret_headers" {
                secrets_item = Some((value, key_path));
                continue;
            }
            let read = match value.get_ref() {
                DeValue::String(text) => match name {
                    "type" => choice(text, &AiProviderType::VALUES).map(|v| kind = Some(v)),
                    "model" => not_empty(text).map(|v| model = Some(v)),
                    "base_url" => check_base_url(text).map(|()| base_url = Some(text.to_string())),
                    "api_key_env" if is_variable_name(text) => {
                        api_key_env = Some(text.to_string());
                        Ok(())
                    }
                    "api_key_env" => Err(ValueError::VariableName),
                    "command" => not_empty(text).map(|v| command = Some(v)),
                    "auth" => choice(text, &AiAuth::VALUES).map(|v| auth = Some(v)),
                    _ => choice(text, &AiPreview::VALUES).map(|v| preview = v),
                },
                _ => Err(ValueError::NotString),
            };
            if let Err(reason) = read {
                valid = false;
                let detail = ConfigMsg::InvalidValue {
                    path: key_path.clone(),
                    reason,
                };
                self.ai_error(value, key_path, detail);
            }
        }
        if let Some((value, path)) = secrets_item {
            valid &= self.read_ai_secret_headers(value, &path, &headers, &mut secret_headers);
        }
        // One error is enough: the keys below depend on the type.
        if !valid {
            return None;
        }
        let missing = match kind {
            None => Some("type"),
            Some(kind) if !kind.is_cli() && model.is_none() => Some("model"),
            Some(_) => None,
        };
        if let Some(key) = missing {
            let detail = ConfigMsg::ProviderMissingKey {
                path: path.to_owned(),
                key: key.to_owned(),
            };
            self.ai_error(item, path.to_owned(), detail);
        }
        let kind = kind.filter(|_| missing.is_none())?;
        for (key, value) in table.iter() {
            let name = key.get_ref().as_ref();
            if !kind.takes(name) {
                let key_path = format!("{path}.{name}");
                let detail = ConfigMsg::ProviderUnusedKey {
                    path: key_path.clone(),
                    kind: kind.name().to_owned(),
                };
                self.ai_error(value, key_path, detail);
            }
        }
        Some(AiProvider {
            kind,
            model,
            base_url: base_url.filter(|_| kind.takes("base_url")),
            api_key_env: api_key_env.filter(|_| kind.takes("api_key_env")),
            command: command.filter(|_| kind.takes("command")),
            auth: auth.filter(|_| kind.takes("auth")),
            headers: if kind.takes("headers") {
                headers
            } else {
                BTreeMap::new()
            },
            secret_headers: if kind.takes("secret_headers") {
                secret_headers
            } else {
                BTreeSet::new()
            },
            preview,
            models,
        })
    }

    /// Reads the `models` tables into `models`, `false` when one of them is refused.
    fn read_ai_models(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        path: &str,
        models: &mut Vec<AiModel>,
    ) -> bool {
        let DeValue::Array(items) = value.get_ref() else {
            return self.refuse_ai_model(value, path, ValueError::ModelList);
        };
        let mut valid = true;
        for item in items.iter() {
            let DeValue::Table(table) = item.get_ref() else {
                valid = self.refuse_ai_model(item, path, ValueError::ModelList);
                continue;
            };
            let mut model = AiModel::default();
            let mut read = Ok(());
            for (key, value) in table.iter() {
                match (key.get_ref().as_ref(), value.get_ref()) {
                    ("name", DeValue::String(name)) => model.name = name.trim().to_owned(),
                    ("images", DeValue::Boolean(images)) => model.images = *images,
                    ("name", _) => read = Err(ValueError::NotString),
                    ("images", _) => read = Err(ValueError::ModelList),
                    (name, _) => self.unknown_key(
                        Some(path),
                        name,
                        matches!(value.get_ref(), DeValue::Table(_)),
                        Some(key.span()),
                    ),
                }
            }
            let read = read.and_then(|()| {
                if model.name.is_empty() {
                    Err(ValueError::NotEmpty)
                } else if models.iter().any(|other| other.name == model.name) {
                    Err(ValueError::ModelTwice)
                } else {
                    Ok(())
                }
            });
            match read {
                Ok(()) => models.push(model),
                Err(reason) => valid = self.refuse_ai_model(item, path, reason),
            }
        }
        valid
    }

    /// Reports why `value` of the `models` of a provider is refused; returns `false`.
    fn refuse_ai_model(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        path: &str,
        reason: ValueError,
    ) -> bool {
        let detail = ConfigMsg::InvalidValue {
            path: path.to_owned(),
            reason,
        };
        self.ai_error(value, path.to_owned(), detail);
        false
    }

    /// Reads the `secret_headers` list into `secrets`, `false` when a name is refused.
    fn read_ai_secret_headers(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        path: &str,
        headers: &BTreeMap<String, String>,
        secrets: &mut BTreeSet<String>,
    ) -> bool {
        let mut seen: BTreeSet<String> = headers
            .keys()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        let checked = match value.get_ref() {
            DeValue::Array(items) => items.iter().try_for_each(|item| {
                let DeValue::String(name) = item.get_ref() else {
                    return Err(ValueError::NotString);
                };
                check_header_name(name)?;
                if !seen.insert(name.to_ascii_lowercase()) {
                    return Err(ValueError::HeaderTwice);
                }
                secrets.insert(name.to_string());
                Ok(())
            }),
            _ => Err(ValueError::HeaderList),
        };
        let Err(reason) = checked else {
            return true;
        };
        let detail = ConfigMsg::InvalidValue {
            path: path.to_owned(),
            reason,
        };
        self.ai_error(value, path.to_owned(), detail);
        false
    }

    /// Reads a `headers` table into `headers`, `false` when one of them is refused.
    fn read_ai_headers(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        path: &str,
        headers: &mut BTreeMap<String, String>,
    ) -> bool {
        let DeValue::Table(table) = value.get_ref() else {
            let detail = ConfigMsg::MustBeTable(path.to_owned());
            self.ai_error(value, path.to_owned(), detail);
            return false;
        };
        let mut valid = true;
        let mut seen = BTreeSet::new();
        for (key, value) in table.iter() {
            let name = key.get_ref().as_ref();
            let read = match value.get_ref() {
                DeValue::String(text) => check_header(name, text).and_then(|()| {
                    if seen.insert(name.to_ascii_lowercase()) {
                        headers.insert(name.to_owned(), text.to_string());
                        Ok(())
                    } else {
                        Err(ValueError::HeaderTwice)
                    }
                }),
                _ => Err(ValueError::NotString),
            };
            if let Err(reason) = read {
                valid = false;
                let key_path = format!("{path}.{name}");
                let detail = ConfigMsg::InvalidValue {
                    path: key_path.clone(),
                    reason,
                };
                self.ai_error(value, key_path, detail);
            }
        }
        valid
    }

    /// Reports an `ai.provider` that names none of the tables of the file. A table that
    /// is there but invalid has its own error.
    pub(super) fn check_ai_provider(&mut self, ai: &DeTable<'_>) {
        let find = |key: &str| {
            ai.iter()
                .find(|(name, _)| name.get_ref().as_ref() == key)
                .map(|(_, value)| value)
        };
        let Some(value) = find("provider") else {
            return;
        };
        let DeValue::String(name) = value.get_ref() else {
            return;
        };
        let known = match find("providers").map(Spanned::get_ref) {
            Some(DeValue::Table(tables)) => tables
                .iter()
                .any(|(key, _)| key.get_ref().as_ref() == name.as_ref()),
            _ => false,
        };
        if !name.is_empty() && name.as_ref() != LAST_USED && !known {
            let detail = ConfigMsg::UnknownProvider(name.to_string());
            self.ai_error(value, "ai.provider".to_owned(), detail);
        }
    }

    fn ai_error(&mut self, value: &Spanned<DeValue<'_>>, key: String, detail: ConfigMsg) {
        self.error(
            Some(value.span()),
            Some(key),
            ConfigErrorKind::InvalidValue,
            detail,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::{Config, ConfigError};
    use crate::i18n::Lang;

    fn parse_over(text: &str, previous: &Config) -> (AiConfig, Vec<ConfigError>) {
        let (config, errors) = Config::parse(text, previous, Path::new("config.toml"));
        (config.ai, errors)
    }

    fn parse(text: &str) -> (AiConfig, Vec<ConfigError>) {
        parse_over(text, &Config::default())
    }

    /// The line and the key of each error.
    fn places(errors: &[ConfigError]) -> Vec<(usize, &str)> {
        errors
            .iter()
            .map(|error| (error.line.unwrap(), error.key.as_deref().unwrap()))
            .collect()
    }

    fn cli(kind: AiProviderType) -> AiProvider {
        AiProvider {
            kind,
            model: None,
            base_url: None,
            api_key_env: None,
            command: None,
            auth: None,
            headers: BTreeMap::new(),
            secret_headers: BTreeSet::new(),
            preview: AiPreview::Auto,
            models: Vec::new(),
        }
    }

    #[test]
    fn auth_chooses_the_header_of_the_key_of_an_api() {
        let table = "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n";
        let (ai, errors) = parse(table);
        assert_eq!((ai.providers["a"].auth, errors), (None, vec![]));
        for (name, auth) in AiAuth::VALUES {
            let (ai, errors) = parse(&format!("{table}auth = \"{name}\"\n"));
            assert_eq!((ai.providers["a"].auth, errors), (Some(auth), vec![]));
        }
        let (ai, errors) = parse(&format!("{table}auth = \"basic\"\n"));
        assert!(ai.providers.is_empty());
        assert_eq!(places(&errors), [(4, "ai.providers.a.auth")]);
        let (ai, errors) = parse("[ai.providers.c]\ntype = \"codex\"\nauth = \"bearer\"\n");
        assert_eq!(ai.providers["c"].auth, None);
        assert_eq!(places(&errors), [(3, "ai.providers.c.auth")]);
    }

    #[test]
    fn extra_headers_of_an_api_are_read() {
        let table =
            "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n[ai.providers.a.headers]\n";
        let (ai, errors) = parse(&format!(
            "{table}x-session = \"ses_{{session_id}}\"\nUser-Agent = \"me\"\n"
        ));
        assert_eq!(errors, []);
        let headers = &ai.providers["a"].headers;
        assert_eq!(headers["x-session"], "ses_{session_id}");
        assert_eq!(headers["User-Agent"], "me");
        let (ai, errors) = parse("[ai.providers.c]\ntype = \"codex\"\nheaders = { x-a = \"b\" }\n");
        assert!(ai.providers["c"].headers.is_empty());
        assert_eq!(places(&errors), [(3, "ai.providers.c.headers")]);
    }

    #[test]
    fn a_refused_header_drops_the_provider_without_showing_its_value() {
        let table =
            "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n[ai.providers.a.headers]\n";
        for line in [
            "Content-Type = \"hidden\"",
            "Authorization = \"hidden\"",
            "X-Api-Key = \"hidden\"",
            "cookie = \"hidden\"",
            "\"a b\" = \"hidden\"",
            "x-a = \"hidden\\n\"",
            "x-a = 3",
            "x-a = \"1\"\nX-A = \"hidden\"",
        ] {
            let (ai, errors) = parse(&format!("{table}{line}\n"));
            assert!(ai.providers.is_empty(), "{line}");
            assert_eq!(errors.len(), 1, "{line}");
            let message = errors[0].message(Lang::EnUs).to_string();
            assert!(!format!("{message}{errors:?}").contains("hidden"), "{line}");
        }
        let (_, errors) = parse("[ai.providers.a]\ntype = \"openai\"\nheaders = 3\n");
        assert_eq!(places(&errors), [(3, "ai.providers.a.headers")]);
    }

    #[test]
    fn secret_header_names_are_read_without_their_values() {
        let table = "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n";
        let (ai, errors) = parse(&format!(
            "{table}secret_headers = [\"Authorization\", \"x-team\"]\n"
        ));
        assert_eq!(places(&errors), []);
        let names: Vec<_> = ai.providers["a"].secret_headers.iter().collect();
        assert_eq!(names, ["Authorization", "x-team"]);
        for line in [
            "secret_headers = \"x-team\"",
            "secret_headers = [1]",
            "secret_headers = [\"host\"]",
            "secret_headers = [\"a b\"]",
            "secret_headers = [\"x-a\", \"X-A\"]",
            "secret_headers = [\"x-a\"]\nheaders = { X-A = \"1\" }",
        ] {
            let (ai, errors) = parse(&format!("{table}{line}\n"));
            assert!(ai.providers.is_empty(), "{line}");
            assert_eq!(errors.len(), 1, "{line}");
        }
        let (ai, errors) =
            parse("[ai.providers.c]\ntype = \"codex\"\nsecret_headers = [\"x-a\"]\n");
        assert!(ai.providers["c"].secret_headers.is_empty());
        assert_eq!(places(&errors), [(3, "ai.providers.c.secret_headers")]);
    }

    #[test]
    fn each_api_format_has_its_usual_header() {
        assert_eq!(AiProviderType::OpenAi.default_auth(), AiAuth::Bearer);
        assert_eq!(AiProviderType::Anthropic.default_auth(), AiAuth::XApiKey);
    }

    #[test]
    fn the_assistant_is_off_without_a_provider_by_default() {
        let (ai, errors) = parse("");
        assert_eq!((ai, errors), (AiConfig::default(), vec![]));
        assert!(!AiConfig::default().enabled);
    }

    #[test]
    fn providers_of_each_type_are_read() {
        let (ai, errors) = parse(
            r#"
[ai]
enabled = true
provider = "ollama"
[ai.providers.claude]
type = "claude-code"
[ai.providers.codex]
type = "codex"
command = "/opt/codex"
model = "small"
[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "local"
preview = "always"
[ai.providers.work]
type = "anthropic"
model = "large"
api_key_env = "ANTHROPIC_API_KEY"
"#,
        );
        assert_eq!(errors, []);
        assert!(ai.enabled);
        assert_eq!(ai.provider.as_deref(), Some("ollama"));
        let expected = [
            ("claude", cli(AiProviderType::ClaudeCode)),
            (
                "codex",
                AiProvider {
                    command: Some("/opt/codex".into()),
                    model: Some("small".into()),
                    ..cli(AiProviderType::Codex)
                },
            ),
            (
                "ollama",
                AiProvider {
                    base_url: Some("http://localhost:11434/v1".into()),
                    model: Some("local".into()),
                    preview: AiPreview::Always,
                    models: Vec::new(),
                    ..cli(AiProviderType::OpenAi)
                },
            ),
            (
                "work",
                AiProvider {
                    model: Some("large".into()),
                    api_key_env: Some("ANTHROPIC_API_KEY".into()),
                    ..cli(AiProviderType::Anthropic)
                },
            ),
        ];
        assert_eq!(
            ai.providers,
            expected.map(|(name, p)| (name.to_owned(), p)).into()
        );
    }

    #[test]
    fn choices_are_the_accepted_names() {
        for (name, kind) in AiProviderType::VALUES {
            assert_eq!(kind.name(), name);
        }
        for (name, preview) in AiPreview::VALUES {
            assert_eq!(preview.name(), name);
        }
    }

    #[test]
    fn an_api_key_in_the_file_is_refused_without_showing_it() {
        let (ai, errors) = parse(
            "[ai.providers.work]\ntype = \"anthropic\"\nmodel = \"m\"\napi_key = \"sk-hidden\"\n",
        );
        assert!(ai.providers.contains_key("work"));
        assert_eq!(places(&errors), [(4, "ai.providers.work.api_key")]);
        let message = errors[0].message(Lang::EnUs).to_string();
        assert!(message.contains("keychain"), "{message}");
        assert!(!format!("{message}{errors:?}").contains("sk-hidden"));
    }

    #[test]
    fn a_key_pasted_as_a_variable_name_is_refused_without_showing_it() {
        let (ai, errors) = parse(
            "[ai.providers.work]\ntype = \"anthropic\"\nmodel = \"m\"\napi_key_env = \"sk-hidden\"\n",
        );
        assert!(ai.providers.is_empty());
        assert_eq!(places(&errors), [(4, "ai.providers.work.api_key_env")]);
        assert!(!format!("{errors:?}").contains("sk-hidden"));
    }

    #[test]
    fn an_invalid_value_drops_the_provider_alone() {
        for (key, line) in [
            ("type", "type = \"gemini\""),
            ("model", "model = \" \""),
            ("model", "model = 3"),
            ("base_url", "base_url = \"http://192.168.1.4/v1\""),
            ("preview", "preview = \"never\""),
            ("command", "command = \"\""),
        ] {
            let (ai, errors) = parse(&format!(
                "[ai.providers.bad]\n{line}\n[ai.providers.good]\ntype = \"codex\"\n"
            ));
            assert_eq!(places(&errors), [(2, &*format!("ai.providers.bad.{key}"))]);
            assert_eq!(ai.providers.keys().collect::<Vec<_>>(), ["good"], "{line}");
        }
    }

    #[test]
    fn a_required_key_is_reported_at_the_provider() {
        for text in ["model = \"m\"", "type = \"openai\"", "type = \"anthropic\""] {
            let (ai, errors) = parse(&format!("[ai.providers.work]\n{text}\n"));
            assert!(ai.providers.is_empty(), "{text}");
            assert_eq!(places(&errors), [(1, "ai.providers.work")], "{text}");
        }
    }

    #[test]
    fn a_key_of_another_type_is_reported_and_ignored() {
        let (ai, errors) = parse(
            "[ai.providers.a]\ntype = \"codex\"\nbase_url = \"https://example.com\"\n\
             [ai.providers.b]\ntype = \"openai\"\nmodel = \"m\"\ncommand = \"/bin/b\"\n",
        );
        assert_eq!(
            places(&errors),
            [
                (3, "ai.providers.a.base_url"),
                (7, "ai.providers.b.command")
            ]
        );
        assert_eq!(ai.providers["a"].base_url, None);
        assert_eq!(ai.providers["b"].command, None);
    }

    #[test]
    fn names_are_bare_keys() {
        let (ai, errors) = parse("[ai.providers.\"a.b\"]\ntype = \"codex\"\n");
        assert!(ai.providers.is_empty());
        assert_eq!(places(&errors), [(1, "ai.providers.\"a.b\"")]);
        assert!(is_provider_name("my-local_2"));
        assert!(!is_provider_name(""));
    }

    #[test]
    fn a_default_provider_without_a_table_is_reported() {
        let (_, errors) = parse("[ai]\nprovider = \"work\"\n");
        assert_eq!(places(&errors), [(2, "ai.provider")]);
        // Its table is there: only the error of the table is reported.
        let (_, errors) =
            parse("[ai]\nprovider = \"work\"\n[ai.providers.work]\ntype = \"openai\"\n");
        assert_eq!(places(&errors), [(3, "ai.providers.work")]);
        assert_eq!(
            parse("[ai]\nprovider = \"\"\n"),
            (AiConfig::default(), vec![])
        );
    }

    #[test]
    fn the_first_provider_is_the_default_unless_another_is_named() {
        let tables = "[ai.providers.b]\ntype = \"codex\"\n[ai.providers.a]\ntype = \"codex\"\n";
        let default = |head: &str| {
            let (ai, _) = parse(&format!("{head}{tables}"));
            ai.default_provider(None).map(|(name, _)| name.to_owned())
        };
        assert_eq!(default("").as_deref(), Some("a"));
        assert_eq!(default("[ai]\nprovider = \"b\"\n").as_deref(), Some("b"));
        assert_eq!(default("[ai]\nprovider = \"c\"\n"), None);
        assert_eq!(AiConfig::default().default_provider(None), None);
    }

    #[test]
    fn the_providers_must_be_tables() {
        let (_, errors) = parse("[ai]\nproviders = 3\n");
        assert_eq!(places(&errors), [(2, "ai.providers")]);
        let (_, errors) = parse("[ai.providers]\nwork = 3\n");
        assert_eq!(places(&errors), [(2, "ai.providers.work")]);
    }

    #[test]
    fn a_reload_keeps_the_whole_provider_before_an_invalid_value() {
        let good = "[ai]\nenabled = true\n[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n\
                    base_url = \"http://localhost/v1\"\n";
        let (previous, errors) = Config::parse(good, &Config::default(), Path::new("config.toml"));
        assert_eq!(errors, []);
        let (ai, errors) = parse_over(
            "[ai.providers.a]\ntype = \"openai\"\nmodel = \"new\"\nbase_url = \"ftp://x\"\n",
            &previous,
        );
        assert_eq!(places(&errors), [(4, "ai.providers.a.base_url")]);
        assert_eq!(ai.providers, previous.ai.providers);
        assert!(!ai.enabled, "a missing key takes its default");
        // A removed table is not kept.
        assert_eq!(parse_over("", &previous), (AiConfig::default(), vec![]));
    }

    #[test]
    fn base_urls_are_https_or_local() {
        for url in [
            "https://api.example.com/v1",
            "https://192.168.1.4:8443",
            "http://localhost:11434/v1",
            "http://LOCALHOST",
            "http://127.0.0.1:8080/",
            "http://127.1.2.3",
            "http://[::1]:8080/v1",
        ] {
            assert_eq!(check_base_url(url), Ok(()), "{url}");
        }
        for url in [
            "http://192.168.1.4/v1",
            "http://example.com",
            "http://localhost.example.com",
            "http://127.0.0.1.example.com",
            "http://0.0.0.0",
            "http://[::2]",
        ] {
            assert_eq!(check_base_url(url), Err(ValueError::RemoteHttp), "{url}");
        }
        for url in [
            "",
            "localhost:11434",
            "/v1",
            "ftp://localhost",
            "http://localhost@example.com",
            "https://user:secret@example.com",
            "https://example.com/v1?key=secret",
            "https://example.com/#a",
            "https://exa mple.com",
        ] {
            assert_eq!(check_base_url(url), Err(ValueError::BaseUrl), "{url}");
        }
    }

    #[test]
    fn the_last_used_provider_can_be_the_default_one() {
        let (ai, errors) = parse(
            "[ai]\nprovider = \"@last-used\"\n[ai.providers.a]\ntype = \"codex\"\n\
             [ai.providers.b]\ntype = \"codex\"\n",
        );
        assert_eq!(errors, vec![]);
        assert!(ai.follows_last_used());
        let chosen = |last| ai.default_provider(last).map(|(name, _)| name);
        assert_eq!(chosen(Some("b")), Some("b"));
        assert_eq!(chosen(Some("gone")), Some("a"));
        assert_eq!(chosen(None), Some("a"));
    }

    #[test]
    fn the_offered_models_are_read_and_chosen() {
        let (ai, errors) = parse(
            "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n\
             [[ai.providers.a.models]]\nname = \"m\"\nimages = true\n\
             [[ai.providers.a.models]]\nname = \"big\"\n\
             [ai.providers.c]\ntype = \"codex\"\nmodels = [{ name = \"x\", images = true }]\n",
        );
        assert_eq!(errors, vec![]);
        let a = &ai.providers["a"];
        assert_eq!(a.choices(), [None, Some("big".to_owned())]);
        assert_eq!(a.offered(Some("big")), Some("big"));
        // The default one, and one no longer offered.
        assert_eq!(a.offered(Some("m")), None);
        assert_eq!(a.offered(Some("gone")), None);
        assert_eq!(a.with_model(Some("big")).model.as_deref(), Some("big"));
        assert_eq!(a.with_model(Some("gone")).model.as_deref(), Some("m"));
        assert!(a.reads_images(None) && !a.reads_images(Some("big")));
        let c = &ai.providers["c"];
        assert_eq!(c.with_model(None).model, None);
        assert!(!c.reads_images(None) && c.reads_images(Some("x")));
    }

    #[test]
    fn a_refused_model_ignores_the_provider() {
        let table = "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n";
        for models in [
            "models = 3",
            "models = [\"x\"]",
            "models = [{ images = true }]",
            "models = [{ name = 3 }]",
            "models = [{ name = \"x\", images = \"yes\" }]",
            "models = [{ name = \"x\" }, { name = \"x\" }]",
        ] {
            let (ai, errors) = parse(&format!("{table}{models}\n"));
            assert!(ai.providers.is_empty(), "{models}");
            assert_eq!(places(&errors), [(4, "ai.providers.a.models")], "{models}");
        }
    }
}
