use std::collections::BTreeSet;

use crate::i18n::{
    ConfigMsg, ErrorMsg, HintPatternError, Lang, Msg, OpenRuleError, RuleError, SecretRuleError,
    TriggerError, ValueError, text,
};

/// A message of every variant, and of every value which has its own identifier: the
/// tests of `i18n` check their texts.
pub(in crate::i18n) fn all_messages() -> Vec<ErrorMsg> {
    let mut messages = vec![
        ErrorMsg::MoreConfigErrors {
            first: "config.toml:3: unknown key `a`".into(),
            more: 2,
        },
        ErrorMsg::ConfigKeyIgnored {
            error: "config.toml:3: unknown key `a`".into(),
        },
    ];
    messages.extend(config_messages().into_iter().map(ErrorMsg::Config));
    messages
}

#[test]
fn all_messages_covers_every_variant() {
    let covered: BTreeSet<usize> = all_messages().iter().map(ErrorMsg::variant_index).collect();
    assert_eq!(
        covered.len(),
        ErrorMsg::VARIANT_COUNT,
        "covered variants: {covered:?}"
    );
}

/// Index of the configuration error, through an exhaustive match: a new variant
/// fails to compile here until `config_messages` covers it.
fn config_index(detail: &ConfigMsg) -> usize {
    match detail {
        ConfigMsg::Syntax(_) => 0,
        ConfigMsg::CannotRead(_) => 1,
        ConfigMsg::CannotReadTheme(_) => 2,
        ConfigMsg::CannotWrite(_) => 3,
        ConfigMsg::UnknownKey(_) => 4,
        ConfigMsg::MustBeTable(_) => 5,
        ConfigMsg::KeybindingsMoved(_) => 6,
        ConfigMsg::InvalidValue { .. } => 7,
        ConfigMsg::OutOfRange { .. } => 8,
        ConfigMsg::AboveMaximum { .. } => 9,
        ConfigMsg::UnknownInterval { .. } => 10,
        ConfigMsg::UnknownTheme { .. } => 11,
        ConfigMsg::ThemeNotFound(_) => 12,
        ConfigMsg::InvalidThemeName(_) => 13,
        ConfigMsg::ThemeExists(_) => 14,
        ConfigMsg::HotkeyNoKey(_) => 15,
        ConfigMsg::HotkeyTaken(_) => 16,
        ConfigMsg::HotkeyFailed(_) => 17,
        ConfigMsg::HotkeyNoPortal(_) => 40,
        ConfigMsg::HotkeyRefused(_) => 41,
        ConfigMsg::NoConfigDir => 18,
        ConfigMsg::UnknownEffect { .. } => 19,
        ConfigMsg::EffectShader { .. } => 20,
        ConfigMsg::UnknownSshMode { .. } => 21,
        ConfigMsg::UnknownSshHostMode { .. } => 22,
        ConfigMsg::UnknownProfile(_) => 23,
        ConfigMsg::UnknownProfileTheme(_) => 24,
        ConfigMsg::UnknownLayout(_) => 25,
        ConfigMsg::UnknownLayoutProfile(_) => 26,
        ConfigMsg::LayoutNotOpened(_) => 27,
        ConfigMsg::InvalidLayoutName(_) => 28,
        ConfigMsg::NoDefaultLayout => 29,
        ConfigMsg::InvalidRule { .. } => 30,
        ConfigMsg::RuleMissingKey { .. } => 31,
        ConfigMsg::InvalidOpenRule { .. } => 32,
        ConfigMsg::InvalidHintPattern { .. } => 33,
        ConfigMsg::InvalidTrigger { .. } => 34,
        ConfigMsg::UnknownProvider(_) => 35,
        ConfigMsg::ProviderMissingKey { .. } => 36,
        ConfigMsg::ProviderUnusedKey { .. } => 37,
        ConfigMsg::ApiKeyInFile(_) => 38,
        ConfigMsg::MustBeTableList(_) => 39,
        ConfigMsg::InvalidSecretRule { .. } => 42,
    }
}
const CONFIG_COUNT: usize = 43;

/// Index of the reason, through an exhaustive match: a new variant fails to
/// compile here until `reasons` covers it.
fn reason_index(reason: &ValueError) -> usize {
    match reason {
        ValueError::Detail(_) => 0,
        ValueError::NotANumber => 1,
        ValueError::NotNegative => 2,
        ValueError::AtLeast(_) => 3,
        ValueError::GreaterThanZero => 4,
        ValueError::NotEmpty => 5,
        ValueError::InvalidFeature(_) => 6,
        ValueError::EmptyScreen => 7,
        ValueError::UnknownModifier { .. } => 8,
        ValueError::MissingKey(_) => 9,
        ValueError::UnknownKeyName { .. } => 10,
        ValueError::UnknownAction(_) => 11,
        ValueError::ColorNotString => 12,
        ValueError::NotAColor(_) => 13,
        ValueError::VariableName => 14,
        ValueError::FontSize { .. } => 15,
        ValueError::Direction => 16,
        ValueError::Ratio => 17,
        ValueError::TabTables => 18,
        ValueError::NotString => 19,
        ValueError::SequencePrefix(_) => 20,
        ValueError::EscapeReserved => 21,
        ValueError::SequenceInMode => 22,
        ValueError::UnknownMode(_) => 23,
        ValueError::ModeName => 24,
        ValueError::NotOneOf { .. } => 25,
        ValueError::ProviderName => 26,
        ValueError::BaseUrl => 27,
        ValueError::RemoteHttp => 28,
        ValueError::HeaderName => 29,
        ValueError::HeaderReserved => 30,
        ValueError::HeaderSecret => 31,
        ValueError::HeaderValue => 32,
        ValueError::HeaderTwice => 33,
        ValueError::ModelList => 35,
        ValueError::ModelTwice => 36,
        ValueError::HeaderList => 34,
        ValueError::NumberRange { .. } => 37,
        ValueError::FontStyle(_) => 38,
        ValueError::NotATabColor(_) => 39,
        ValueError::GroupTables => 40,
        ValueError::DuplicateGroup => 41,
        ValueError::UnknownGroup(_) => 42,
    }
}
const REASON_COUNT: usize = 43;

/// Every reason of a rejected value.
pub(in crate::i18n) fn reasons() -> Vec<ValueError> {
    vec![
        ValueError::Detail("invalid type: string, expected a boolean".into()),
        ValueError::Direction,
        ValueError::Ratio,
        ValueError::FontStyle("Heavy".into()),
        ValueError::TabTables,
        ValueError::GroupTables,
        ValueError::DuplicateGroup,
        ValueError::UnknownGroup("api".into()),
        ValueError::NotOneOf {
            value: "gemini".into(),
            expected: "\"openai\", \"codex\"".into(),
        },
        ValueError::ProviderName,
        ValueError::BaseUrl,
        ValueError::RemoteHttp,
        ValueError::HeaderName,
        ValueError::HeaderReserved,
        ValueError::HeaderSecret,
        ValueError::HeaderValue,
        ValueError::HeaderTwice,
        ValueError::ModelList,
        ValueError::ModelTwice,
        ValueError::HeaderList,
        ValueError::NotANumber,
        ValueError::NotNegative,
        ValueError::AtLeast(1.0),
        ValueError::GreaterThanZero,
        ValueError::NotEmpty,
        ValueError::NotString,
        ValueError::SequencePrefix("Ctrl+A".into()),
        ValueError::EscapeReserved,
        ValueError::SequenceInMode,
        ValueError::UnknownMode("git".into()),
        ValueError::ModeName,
        ValueError::InvalidFeature("liga=x".into()),
        ValueError::EmptyScreen,
        ValueError::UnknownModifier {
            modifier: "Hyper".into(),
            shortcut: "Hyper+C".into(),
        },
        ValueError::MissingKey("Ctrl+".into()),
        ValueError::UnknownKeyName {
            key: "PgUp".into(),
            shortcut: "Ctrl+PgUp".into(),
        },
        ValueError::UnknownAction("fly".into()),
        ValueError::ColorNotString,
        ValueError::NotAColor("#12".into()),
        ValueError::NotATabColor("pink".into()),
        ValueError::VariableName,
        ValueError::FontSize {
            min: 6.0,
            max: 72.0,
        },
        ValueError::NumberRange {
            min: -2.0,
            max: 10.0,
        },
    ]
}

/// Every configuration error, with every reason of a rejected value.
#[expect(clippy::too_many_lines, reason = "list of every message")]
fn config_messages() -> Vec<ConfigMsg> {
    let mut messages = vec![
        ConfigMsg::Syntax("expected `]`".into()),
        ConfigMsg::CannotRead("Permission denied (os error 13)".into()),
        ConfigMsg::CannotReadTheme("Permission denied (os error 13)".into()),
        ConfigMsg::CannotWrite("No space left on device (os error 28)".into()),
        ConfigMsg::NoConfigDir,
        ConfigMsg::UnknownProvider("work".into()),
        ConfigMsg::ProviderMissingKey {
            path: "ai.providers.work".into(),
            key: "model".into(),
        },
        ConfigMsg::ProviderUnusedKey {
            path: "ai.providers.work.command".into(),
            kind: "openai".into(),
        },
        ConfigMsg::ApiKeyInFile("ai.providers.work.api_key".into()),
        ConfigMsg::UnknownProfile("work".into()),
        ConfigMsg::UnknownProfileTheme("neon".into()),
        ConfigMsg::UnknownLayout("dev".into()),
        ConfigMsg::UnknownLayoutProfile("prod".into()),
        ConfigMsg::LayoutNotOpened("dev".into()),
        ConfigMsg::NoDefaultLayout,
        ConfigMsg::InvalidLayoutName("a/b".into()),
        ConfigMsg::UnknownKey("font.sise".into()),
        ConfigMsg::MustBeTable("font".into()),
        ConfigMsg::MustBeTableList("links.open".into()),
        ConfigMsg::KeybindingsMoved("keybindings.toml".into()),
        ConfigMsg::OutOfRange {
            path: "font.size".into(),
            value: 1234.5,
            min: 6.0,
            max: 72.0,
            used: 72.0,
        },
        ConfigMsg::AboveMaximum {
            path: "scrollback.lines".into(),
            value: 2_000_000.0,
            max: 1_000_000.0,
        },
        ConfigMsg::UnknownInterval {
            path: "updates.interval".into(),
            value: "hourly".into(),
            expected: "\"auto\", \"daily\"".into(),
            used: "auto".into(),
        },
        ConfigMsg::EffectShader {
            path: "effects.cursor".into(),
            message: "unexpected token".into(),
        },
        ConfigMsg::UnknownEffect {
            path: "effects.cursor".into(),
            value: "sparks".into(),
            expected: "\"off\", \"glide\"".into(),
            used: "off".into(),
        },
        ConfigMsg::UnknownSshMode {
            path: "ssh.integration".into(),
            value: "always".into(),
            expected: "\"cache\", \"off\"".into(),
            used: "cache".into(),
        },
        ConfigMsg::UnknownSshHostMode {
            path: "ssh.hosts.\"prod\"".into(),
            value: "always".into(),
            expected: "\"cache\", \"off\"".into(),
        },
        ConfigMsg::UnknownTheme {
            name: "nope".into(),
            fallback: "graphene-night".into(),
        },
        ConfigMsg::ThemeNotFound("nope".into()),
        ConfigMsg::InvalidThemeName("a/b".into()),
        ConfigMsg::ThemeExists("mine".into()),
        ConfigMsg::HotkeyNoKey("Ctrl+€".into()),
        ConfigMsg::HotkeyTaken("Ctrl+`".into()),
        ConfigMsg::HotkeyFailed("no X11 connection".into()),
        ConfigMsg::HotkeyNoPortal("Ctrl+`".into()),
        ConfigMsg::HotkeyRefused("Ctrl+`".into()),
        ConfigMsg::RuleMissingKey {
            path: "profiles.rules[0]".into(),
            key: "when".into(),
        },
    ];
    messages.extend(
        [
            TriggerError::MissingKey("name".into()),
            TriggerError::NotText,
            TriggerError::NotBoolean,
            TriggerError::Regex,
            TriggerError::NotOnPreset,
            TriggerError::Unknown {
                value: "pink".into(),
                expected: "red, cyan".into(),
            },
        ]
        .map(|reason| ConfigMsg::InvalidTrigger {
            path: "trigger[0].color".into(),
            reason,
        }),
    );
    messages.extend(
        [
            OpenRuleError::Extensions,
            OpenRuleError::Command,
            OpenRuleError::UnclosedQuote,
            OpenRuleError::Mode {
                value: "tab".into(),
                expected: "\"auto\", \"pane\"".into(),
            },
        ]
        .map(|reason| ConfigMsg::InvalidOpenRule {
            path: "links.open[0].mode".into(),
            reason,
        }),
    );
    messages.extend(
        [
            HintPatternError::MissingKey("regex".into()),
            HintPatternError::Name,
            HintPatternError::Regex,
            HintPatternError::MatchesEmpty,
        ]
        .map(|reason| ConfigMsg::InvalidHintPattern {
            path: "hints.patterns[0]".into(),
            reason,
        }),
    );
    messages.extend(
        [
            SecretRuleError::MissingKey("regex".into()),
            SecretRuleError::Name,
            SecretRuleError::Regex,
            SecretRuleError::MatchesEmpty,
            SecretRuleError::Ignore,
            SecretRuleError::Enabled,
        ]
        .map(|reason| ConfigMsg::InvalidSecretRule {
            path: "secrets.rules[0]".into(),
            reason,
        }),
    );
    let rule_errors = [
        RuleError::ExpectedCondition,
        RuleError::UnknownField("uid".into()),
        RuleError::ExpectedOperator,
        RuleError::ExpectedString,
        RuleError::UnterminatedString,
        RuleError::ExpectedParenthesis,
        RuleError::Unexpected('x'),
        RuleError::TooDeep,
    ];
    messages.extend(
        rule_errors
            .into_iter()
            .map(|reason| ConfigMsg::InvalidRule {
                path: "profiles.rules[0].when".into(),
                column: 6,
                reason,
            }),
    );
    messages.extend(reasons().into_iter().map(|reason| ConfigMsg::InvalidValue {
        path: "font.size".into(),
        reason,
    }));
    messages
}

#[test]
fn config_messages_cover_every_error_and_every_reason() {
    let mut covered = [false; CONFIG_COUNT];
    for detail in config_messages() {
        covered[config_index(&detail)] = true;
    }
    assert!(covered.iter().all(|&c| c), "missing errors: {covered:?}");
    let mut covered = [false; REASON_COUNT];
    for reason in reasons() {
        covered[reason_index(&reason)] = true;
    }
    assert!(covered.iter().all(|&c| c), "missing reasons: {covered:?}");
}

#[test]
fn config_errors_are_translated_around_the_texts_of_other_crates() {
    let syntax = Msg::Error(ErrorMsg::Config(ConfigMsg::Syntax("expected `]`".into())));
    assert_eq!(text(Lang::EnUs, &syntax), "invalid syntax: expected `]`");
    assert_eq!(text(Lang::Fr, &syntax), "syntaxe invalide : expected `]`");
    let range = Msg::Error(ErrorMsg::Config(ConfigMsg::OutOfRange {
        path: "font.size".into(),
        value: 1234.5,
        min: 6.0,
        max: 72.0,
        used: 72.0,
    }));
    assert_eq!(
        text(Lang::EnUs, &range),
        "`font.size`: 1,234.5 is out of 6 to 72, using 72"
    );
    assert_eq!(
        text(Lang::Fr, &range),
        "`font.size` : 1\u{202f}234,5 est hors de l'intervalle 6 à 72, 72 est utilisé"
    );
    let color = Msg::Error(ErrorMsg::Config(ConfigMsg::InvalidValue {
        path: "colors.foreground".into(),
        reason: ValueError::NotAColor("#12".into()),
    }));
    assert_eq!(
        text(Lang::EnUs, &color),
        "invalid value for `colors.foreground`: `#12` is not a \"#rrggbb\" color"
    );
    assert_eq!(
        text(Lang::EnGb, &color),
        "invalid value for `colors.foreground`: `#12` is not a \"#rrggbb\" colour"
    );
    assert_eq!(
        text(Lang::Fr, &color),
        "valeur invalide pour `colors.foreground` : `#12` n'est pas une couleur \"#rrggbb\""
    );
}

#[test]
fn the_count_of_the_other_config_errors_follows_the_plural_of_the_language() {
    let more = |more| {
        Msg::Error(ErrorMsg::MoreConfigErrors {
            first: "config.toml:2: e".into(),
            more,
        })
    };
    assert_eq!(text(Lang::EnUs, &more(1)), "config.toml:2: e (+1 more)");
    assert_eq!(text(Lang::EnUs, &more(2)), "config.toml:2: e (+2 more)");
    assert_eq!(text(Lang::Fr, &more(1)), "config.toml:2: e (+1 autre)");
    assert_eq!(text(Lang::Fr, &more(2)), "config.toml:2: e (+2 autres)");
}
