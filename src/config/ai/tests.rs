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
    let table = "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n[ai.providers.a.headers]\n";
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
    let table = "[ai.providers.a]\ntype = \"openai\"\nmodel = \"m\"\n[ai.providers.a.headers]\n";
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
    let (ai, errors) = parse("[ai.providers.c]\ntype = \"codex\"\nsecret_headers = [\"x-a\"]\n");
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
    let (_, errors) = parse("[ai]\nprovider = \"work\"\n[ai.providers.work]\ntype = \"openai\"\n");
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
