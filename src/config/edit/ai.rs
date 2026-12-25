//! The changes the settings make to the `[ai.providers.<name>]` tables of `config.toml`,
//! keeping its comments.

use std::collections::BTreeMap;
use std::path::Path;

use super::{ConfigEdit, default_file_text, write};
use crate::config::ai::is_provider_name;
use crate::config::error::{ConfigErrorKind, key_path};
use crate::config::{AiPreview, AiProvider, CONFIG_FILE, ConfigError};
use crate::i18n::{ConfigMsg, ValueError};

/// One change to the providers of the assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiOp {
    /// Adds the provider `name`, or writes its keys over its table.
    Set {
        name: String,
        provider: Box<AiProvider>,
    },
    /// Removes the provider of this name, and `ai.provider` when it names it.
    Remove(String),
}

impl AiOp {
    /// Writes the change to the `config.toml` of `dir`, creating it when missing.
    pub fn write(&self, dir: &Path) -> Result<(), ConfigError> {
        write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
            self.apply(edit)
        })
    }

    fn apply(&self, edit: &mut ConfigEdit) -> Result<(), ConfigError> {
        match self {
            Self::Set { name, provider } => set(edit, name, provider),
            Self::Remove(name) => {
                edit.remove(&["ai", "providers", name]);
                let default = edit.value(&["ai", "provider"]);
                if default.and_then(toml_edit::Value::as_str) == Some(name) {
                    edit.remove(&["ai", "provider"]);
                }
                Ok(())
            }
        }
    }
}

fn set(edit: &mut ConfigEdit, name: &str, provider: &AiProvider) -> Result<(), ConfigError> {
    if !is_provider_name(name) {
        let path = key_path(&["ai", "providers", name]);
        return Err(ConfigError {
            file: edit.file.clone(),
            line: None,
            key: Some(path.clone()),
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::InvalidValue {
                path,
                reason: ValueError::ProviderName,
            }),
        });
    }
    let AiProvider {
        kind,
        model,
        base_url,
        api_key_env,
        command,
        auth,
        headers,
        secret_headers,
        preview,
    } = provider;
    // `auto` is the default: it is not written.
    let preview = (*preview != AiPreview::default()).then(|| preview.name());
    let keys = [
        ("type", Some(kind.name())),
        ("model", model.as_deref()),
        ("base_url", base_url.as_deref()),
        ("api_key_env", api_key_env.as_deref()),
        ("command", command.as_deref()),
        ("auth", auth.map(|auth| auth.name())),
        ("preview", preview),
    ];
    for (key, value) in keys {
        let path = ["ai", "providers", name, key];
        match value {
            Some(value) => edit.set(&path, value)?,
            None => edit.remove(&path),
        }
    }
    let path = ["ai", "providers", name, "secret_headers"];
    if secret_headers.is_empty() {
        edit.remove(&path);
    } else {
        let names: toml_edit::Array = secret_headers.iter().map(String::as_str).collect();
        edit.set(&path, names)?;
    }
    set_headers(edit, name, headers)
}

/// Writes the `headers` table key by key, so that its comments stay.
fn set_headers(
    edit: &mut ConfigEdit,
    name: &str,
    headers: &BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    let table = ["ai", "providers", name, "headers"];
    if headers.is_empty() {
        edit.remove(&table);
        return Ok(());
    }
    let written: Vec<String> = edit
        .keys(&table)
        .into_iter()
        .filter(|key| !headers.contains_key(key))
        .collect();
    for key in written {
        edit.remove(&["ai", "providers", name, "headers", &key]);
    }
    for (key, value) in headers {
        let path = ["ai", "providers", name, "headers", key];
        edit.set(&path, value.as_str())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ai::{AiAuth, AiProviderType};
    use crate::config::{Config, DEFAULT_CONFIG};

    fn provider(kind: AiProviderType) -> AiProvider {
        AiProvider {
            kind,
            model: None,
            base_url: None,
            api_key_env: None,
            command: None,
            auth: None,
            headers: BTreeMap::new(),
            secret_headers: Default::default(),
            preview: AiPreview::Auto,
        }
    }

    fn ollama() -> AiProvider {
        AiProvider {
            model: Some("local".into()),
            base_url: Some("http://localhost:11434/v1".into()),
            preview: AiPreview::Always,
            auth: Some(AiAuth::XApiKey),
            ..provider(AiProviderType::OpenAi)
        }
    }

    fn op(name: &str, provider: AiProvider) -> AiOp {
        AiOp::Set {
            name: name.to_owned(),
            provider: Box::new(provider),
        }
    }

    fn apply(text: &str, op: &AiOp) -> String {
        let mut edit = ConfigEdit::parse(text, Path::new(CONFIG_FILE)).unwrap();
        op.apply(&mut edit).unwrap();
        edit.to_string()
    }

    /// The configuration of `text`, which has no error.
    fn read(text: &str) -> Config {
        let (config, errors) = Config::parse(text, &Config::default(), Path::new(CONFIG_FILE));
        assert_eq!(errors, [], "{text}");
        config
    }

    #[test]
    fn a_provider_added_to_the_default_file_is_read_back() {
        let text = apply(DEFAULT_CONFIG, &op("ollama", ollama()));
        assert!(text.starts_with(DEFAULT_CONFIG.trim_end()), "{text}");
        assert_eq!(read(&text).ai.providers["ollama"], ollama());
        let text = apply(&text, &op("codex", provider(AiProviderType::Codex)));
        assert_eq!(read(&text).ai.providers.len(), 2);
    }

    #[test]
    fn a_provider_added_between_sections_stays_in_its_own_table() {
        let text = apply(
            "[ai]\nenabled = true # on\n\n[font]\nsize = 12.0\n",
            &op("a", ollama()),
        );
        let config = read(&text);
        assert!(config.ai.enabled && text.contains("enabled = true # on"));
        assert_eq!(config.font.size, 12.0);
        assert_eq!(config.ai.providers["a"], ollama());
    }

    #[test]
    fn a_change_of_type_keeps_the_comments_and_drops_the_other_keys() {
        let text = apply(
            "# mine\n[ai.providers.a] # table\n# the kind\ntype = \"openai\" # api\nmodel = \"m\"\n\
             base_url = \"https://example.com\"\npreview = \"always\"\n",
            &op("a", provider(AiProviderType::Codex)),
        );
        assert_eq!(
            text,
            "# mine\n[ai.providers.a] # table\n# the kind\ntype = \"codex\" # api\n"
        );
    }

    #[test]
    fn removing_the_default_provider_also_clears_the_default() {
        let text = "[ai]\nenabled = true\nprovider = \"a\"\n\n[ai.providers.a]\ntype = \"codex\"\n\n\
                    # second\n[ai.providers.b]\ntype = \"claude-code\"\n";
        let without_a = apply(text, &AiOp::Remove("a".into()));
        assert_eq!(
            without_a,
            "[ai]\nenabled = true\n\n# second\n[ai.providers.b]\ntype = \"claude-code\"\n"
        );
        let without_b = apply(text, &AiOp::Remove("b".into()));
        assert_eq!(read(&without_b).ai.provider.as_deref(), Some("a"));
        assert!(without_b.contains("# second"));
        assert_eq!(apply(text, &AiOp::Remove("c".into())), text);
    }

    #[test]
    fn the_unknown_keys_of_a_provider_are_the_only_ones_listed_for_cleanup() {
        let text = "[ai]\nfuture = 1\n[ai.providers.a]\ntype = \"codex\"\nnew = 2\n\
                    base_url = \"https://example.com\"\napi_key = \"x\"\n";
        let unknown =
            Config::parse_with_unknown_keys(text, &Config::default(), Path::new(CONFIG_FILE)).2;
        let paths: Vec<_> = unknown.iter().map(|key| key.path.as_str()).collect();
        assert_eq!(paths, ["ai.future", "ai.providers.a.new"]);
    }

    #[test]
    fn a_name_that_the_reader_refuses_is_not_written() {
        let mut edit = ConfigEdit::parse("", Path::new(CONFIG_FILE)).unwrap();
        let error = op("a.b", ollama()).apply(&mut edit).unwrap_err();
        assert_eq!(error.key.as_deref(), Some("ai.providers.\"a.b\""));
        assert_eq!(edit.to_string(), "");
    }

    #[test]
    fn the_change_is_written_to_the_file() {
        let dir = std::env::temp_dir().join(format!("graphene-ai-op-{}", std::process::id()));
        op("a", ollama()).write(&dir).unwrap();
        let text = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read(&text).ai.providers["a"], ollama());
    }

    #[test]
    fn headers_are_written_and_removed_keeping_the_comments() {
        let mut sent = ollama();
        sent.headers = [("x-a", "1"), ("x-b", "{session_id}")]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .into();
        let text = apply("", &op("local", sent.clone()));
        let (config, errors) = Config::parse(&text, &Config::default(), Path::new(CONFIG_FILE));
        assert_eq!(errors, []);
        assert_eq!(config.ai.providers["local"].headers, sent.headers);

        let text = text.replace("x-a = \"1\"", "# keep\nx-a = \"1\"");
        sent.headers.remove("x-b");
        let text = apply(&text, &op("local", sent.clone()));
        assert!(text.contains("# keep\nx-a = \"1\""), "{text}");
        assert!(!text.contains("x-b"), "{text}");

        sent.headers.clear();
        let text = apply(&text, &op("local", sent));
        assert!(!text.contains("headers"), "{text}");
    }
}
