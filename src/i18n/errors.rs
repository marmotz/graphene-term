//! The messages of the configuration errors: what is wrong with a file, and why a value,
//! a rule, a pattern or a trigger is rejected.

use fluent_bundle::FluentArgs;

messages! {
    /// A text about the errors of the configuration.
    pub enum ErrorMsg {
        /// What is wrong with a configuration file.
        Config(detail: ConfigMsg) => config_fluent,
        /// The first configuration error, as written, followed by the count of the
        /// others.
        MoreConfigErrors { first: String, more: usize } => "more-config-errors",
        /// Banner of unknown keys only: the first error, as written, followed by what
        /// becomes of the key.
        ConfigKeyIgnored { error: String } => "config-key-ignored",
    }
}

/// What is wrong with a configuration error, without its file nor its line (see
/// [`crate::config::ConfigError`]). The texts the application does not write, the
/// detail of the `toml` crate and of an [`std::io::Error`], stay in English after a
/// translated prefix.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigMsg {
    /// The file is not valid TOML, with the detail of the `toml` crate.
    Syntax(String),
    /// The file cannot be read, with the text of the I/O error.
    CannotRead(String),
    /// The theme file cannot be read, with the text of the I/O error.
    CannotReadTheme(String),
    /// The file cannot be written, with the text of the I/O error.
    CannotWrite(String),
    /// The configuration directory of the system is unknown.
    NoConfigDir,
    /// A key the application does not know, by its path.
    UnknownKey(String),
    /// A key, by its path, that holds a value instead of a table.
    MustBeTable(String),
    /// A key, by its path, that does not hold the list of tables it expects.
    MustBeTableList(String),
    /// The keyboard shortcuts of `config.toml` now live in this file.
    KeybindingsMoved(String),
    /// `ai.provider` names a provider that has no table.
    UnknownProvider(String),
    /// A provider has no `type`, or an API no `model`: it is ignored.
    ProviderMissingKey { path: String, key: String },
    /// The key `path` of a provider means nothing for its type, `kind`.
    ProviderUnusedKey { path: String, kind: String },
    /// An API key is written in the file, at this path.
    ApiKeyInFile(String),
    /// `profiles.default` names a profile that has no file.
    UnknownProfile(String),
    /// A profile names a theme that does not exist.
    UnknownProfileTheme(String),
    /// There is no layout of this name.
    UnknownLayout(String),
    /// A pane of a layout names a profile that has no file.
    UnknownLayoutProfile(String),
    /// `window.startup` asks for the default layout, and none is set.
    NoDefaultLayout,
    /// No pane of the layout could be started.
    LayoutNotOpened(String),
    /// A layout cannot be named like this.
    InvalidLayoutName(String),
    /// The condition of a rule does not parse: the rule never applies.
    InvalidRule {
        path: String,
        column: usize,
        reason: RuleError,
    },
    /// A rule has no `profile` or no `when`.
    RuleMissingKey { path: String, key: String },
    /// A rule of `links.open` is ignored because of the value of the key `path`.
    InvalidOpenRule { path: String, reason: OpenRuleError },
    /// A pattern of `hints.patterns` is ignored because of the key or table `path`.
    InvalidHintPattern {
        path: String,
        reason: HintPatternError,
    },
    /// A rule of `secrets.rules` is ignored because of the key or table `path`.
    InvalidSecretRule {
        path: String,
        reason: SecretRuleError,
    },
    /// An entry of `triggers.toml`, or its key `path`, is ignored.
    InvalidTrigger { path: String, reason: TriggerError },
    /// The value of the key `path` is rejected: the previous value stays.
    InvalidValue { path: String, reason: ValueError },
    /// The value of the key `path` is out of `min..=max`: `used` is used instead.
    OutOfRange {
        path: String,
        value: f64,
        min: f64,
        max: f64,
        used: f64,
    },
    /// The value of the key `path` is above `max`, which is used instead.
    AboveMaximum { path: String, value: f64, max: f64 },
    /// The update interval `value` is not one of `expected`: `used` stays.
    UnknownInterval {
        path: String,
        value: String,
        expected: String,
        used: String,
    },
    /// The user shader of an effect key does not compile.
    EffectShader { path: String, message: String },
    /// The effect `value` is neither one of `expected` nor a `.wgsl` path: `used` stays.
    UnknownEffect {
        path: String,
        value: String,
        expected: String,
        used: String,
    },
    /// The ssh mode `value` is not one of `expected`: `used` is used.
    UnknownSshMode {
        path: String,
        value: String,
        expected: String,
        used: String,
    },
    /// The ssh mode of a host is not one of `expected`: the entry is ignored.
    UnknownSshHostMode {
        path: String,
        value: String,
        expected: String,
    },
    /// The configured theme does not exist: `fallback` is used.
    UnknownTheme { name: String, fallback: String },
    /// The theme edited does not exist.
    ThemeNotFound(String),
    /// The name is not a valid theme name.
    InvalidThemeName(String),
    /// A user theme of this name already exists.
    ThemeExists(String),
    /// The global hotkey has no key on this system.
    HotkeyNoKey(String),
    /// Another application already holds the global hotkey.
    HotkeyTaken(String),
    /// The global hotkey cannot be registered, with the system's detail.
    HotkeyFailed(String),
    /// The Wayland desktop has no global shortcuts portal for the hotkey.
    HotkeyNoPortal(String),
    /// The desktop did not grant the global hotkey.
    HotkeyRefused(String),
}

/// Why the condition of a rule of `[[profiles.rules]]` does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    /// A test, `!` or `(` was expected.
    ExpectedCondition,
    /// The name compared is none of `user`, `host`, `dir`, `command`.
    UnknownField(String),
    /// `==`, `!=`, `~` or `!~` was expected.
    ExpectedOperator,
    /// A quoted string was expected.
    ExpectedString,
    UnterminatedString,
    ExpectedParenthesis,
    /// Something follows the end of the condition.
    Unexpected(char),
    /// Too many nested `!` and parentheses.
    TooDeep,
}

/// Why a rule of `links.open` is rejected ([`ConfigMsg::InvalidOpenRule`]).
#[derive(Debug, Clone, PartialEq)]
pub enum OpenRuleError {
    /// `extensions` is not a non-empty list of extensions.
    Extensions,
    /// `command` is not a non-empty text.
    Command,
    UnclosedQuote,
    Mode {
        value: String,
        expected: String,
    },
}

/// Why a rule of `secrets.rules` is rejected ([`ConfigMsg::InvalidSecretRule`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretRuleError {
    /// `name` or `regex` is absent.
    MissingKey(String),
    /// `name` is not a non-empty text.
    Name,
    Regex,
    MatchesEmpty,
    Ignore,
    Enabled,
}

/// Why a pattern of `hints.patterns` is rejected ([`ConfigMsg::InvalidHintPattern`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintPatternError {
    /// `name` or `regex` is absent.
    MissingKey(String),
    /// `name` is not a non-empty text.
    Name,
    /// `regex` is not a text the regex search accepts.
    Regex,
    /// `regex` matches the empty text.
    MatchesEmpty,
}

/// Why a trigger is rejected ([`ConfigMsg::InvalidTrigger`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerError {
    /// `name` or `pattern` is absent from a trigger without `preset`.
    MissingKey(String),
    /// The value is not a non-empty text.
    NotText,
    NotBoolean,
    /// The pattern is not a regex the search accepts.
    Regex,
    /// A key that a built-in trigger does not let change.
    NotOnPreset,
    /// A value that is none of `expected`.
    Unknown {
        value: String,
        expected: String,
    },
}

/// Why the value of a configuration key is rejected ([`ConfigMsg::InvalidValue`]).
#[derive(Debug, Clone, PartialEq)]
pub enum ValueError {
    /// The detail of the `toml` crate: wrong type, unknown variant.
    Detail(String),
    NotANumber,
    /// Not a weight name followed or not by `Italic` or `Oblique`.
    FontStyle(String),
    NotNegative,
    AtLeast(f64),
    GreaterThanZero,
    NotEmpty,
    /// The value must be a string.
    NotString,
    /// An OpenType feature of `font.features` that does not parse.
    InvalidFeature(String),
    /// `quick_terminal.screen` is empty.
    EmptyScreen,
    UnknownModifier {
        modifier: String,
        shortcut: String,
    },
    /// The shortcut has no key after its modifiers.
    MissingKey(String),
    UnknownKeyName {
        key: String,
        shortcut: String,
    },
    UnknownAction(String),
    /// The sequence also being a shortcut, or the start of another one.
    SequencePrefix(String),
    /// `Escape` in a sequence or a mode: it cancels them.
    EscapeReserved,
    SequenceInMode,
    UnknownMode(String),
    ModeName,
    /// A color that is not a string.
    ColorNotString,
    /// A string that is not a `#rrggbb` color.
    NotAColor(String),
    /// Neither the name of a tab color nor `#rrggbb`.
    NotATabColor(String),
    /// A name that cannot be an environment variable.
    VariableName,
    /// A name that cannot be an HTTP header.
    HeaderName,
    /// A header Graphene writes itself.
    HeaderReserved,
    /// A header whose value is a secret, refused in clear.
    HeaderSecret,
    /// A header value with a control or non-ASCII character.
    HeaderValue,
    /// The same header twice, whatever the case.
    HeaderTwice,
    /// `models` of a provider which is not a list of tables with a name and `images`.
    ModelList,
    /// The same model twice.
    ModelTwice,
    /// `secret_headers` which is not a list.
    HeaderList,
    /// The `font.size` of a profile: points from `min` to `max`, or a signed string.
    FontSize {
        min: f64,
        max: f64,
    },
    /// A number of a profile: from `min` to `max`.
    NumberRange {
        min: f64,
        max: f64,
    },
    /// The `direction` of a split of a layout.
    Direction,
    /// The `ratio` of a split of a layout.
    Ratio,
    /// The `tab` key of a layout is not a list of tables.
    TabTables,
    /// The `group` key of a layout is not a list of tables.
    GroupTables,
    /// Two groups of a layout have the same name.
    DuplicateGroup,
    /// A tab of a layout names a group it does not define.
    UnknownGroup(String),
    /// A value that is not one of `expected`.
    NotOneOf {
        value: String,
        expected: String,
    },
    /// The name of a provider of the assistant.
    ProviderName,
    /// Not the address of an API.
    BaseUrl,
    /// An `http` address of another computer.
    RemoteHttp,
}

/// Fluent identifier of a configuration error, its arguments set in `args`.
#[expect(clippy::too_many_lines, reason = "one arm per message")]
fn config_fluent<'a>(detail: &'a ConfigMsg, args: &mut FluentArgs<'a>) -> &'static str {
    match detail {
        ConfigMsg::Syntax(detail) => {
            args.set("detail", detail.as_str());
            "config-syntax"
        }
        ConfigMsg::CannotRead(detail) => {
            args.set("detail", detail.as_str());
            "config-cannot-read"
        }
        ConfigMsg::CannotReadTheme(detail) => {
            args.set("detail", detail.as_str());
            "config-cannot-read-theme"
        }
        ConfigMsg::CannotWrite(detail) => {
            args.set("detail", detail.as_str());
            "config-cannot-write"
        }
        ConfigMsg::NoConfigDir => "config-no-config-dir",
        ConfigMsg::UnknownKey(path) => {
            args.set("path", path.as_str());
            "config-unknown-key"
        }
        ConfigMsg::MustBeTable(path) => {
            args.set("path", path.as_str());
            "config-must-be-table"
        }
        ConfigMsg::MustBeTableList(path) => {
            args.set("path", path.as_str());
            "config-must-be-table-list"
        }
        ConfigMsg::UnknownProvider(name) => {
            args.set("name", name.as_str());
            "config-unknown-provider"
        }
        ConfigMsg::ProviderMissingKey { path, key } => {
            args.set("path", path.as_str());
            args.set("key", key.as_str());
            "config-provider-missing-key"
        }
        ConfigMsg::ProviderUnusedKey { path, kind } => {
            args.set("path", path.as_str());
            args.set("type", kind.as_str());
            "config-provider-unused-key"
        }
        ConfigMsg::ApiKeyInFile(path) => {
            args.set("path", path.as_str());
            "config-api-key-in-file"
        }
        ConfigMsg::UnknownProfile(name) => {
            args.set("name", name.as_str());
            "config-unknown-profile"
        }
        ConfigMsg::UnknownProfileTheme(name) => {
            args.set("name", name.as_str());
            "config-unknown-profile-theme"
        }
        ConfigMsg::UnknownLayout(name) => {
            args.set("name", name.as_str());
            "config-unknown-layout"
        }
        ConfigMsg::UnknownLayoutProfile(name) => {
            args.set("name", name.as_str());
            "config-unknown-layout-profile"
        }
        ConfigMsg::NoDefaultLayout => "config-no-default-layout",
        ConfigMsg::InvalidRule {
            path,
            column,
            reason,
        } => {
            args.set("path", path.as_str());
            args.set("column", column.to_string());
            match reason {
                RuleError::ExpectedCondition => "config-rule-expected-condition",
                RuleError::UnknownField(name) => {
                    args.set("name", name.as_str());
                    "config-rule-unknown-field"
                }
                RuleError::ExpectedOperator => "config-rule-expected-operator",
                RuleError::ExpectedString => "config-rule-expected-string",
                RuleError::UnterminatedString => "config-rule-unterminated-string",
                RuleError::ExpectedParenthesis => "config-rule-expected-parenthesis",
                RuleError::Unexpected(character) => {
                    args.set("character", character.to_string());
                    "config-rule-unexpected"
                }
                RuleError::TooDeep => "config-rule-too-deep",
            }
        }
        ConfigMsg::RuleMissingKey { path, key } => {
            args.set("path", path.as_str());
            args.set("key", key.as_str());
            "config-rule-missing-key"
        }
        ConfigMsg::InvalidOpenRule { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                OpenRuleError::Extensions => "config-open-rule-extensions",
                OpenRuleError::Command => "config-open-rule-command",
                OpenRuleError::UnclosedQuote => "config-open-rule-quote",
                OpenRuleError::Mode { value, expected } => {
                    args.set("value", value.as_str());
                    args.set("expected", expected.as_str());
                    "config-open-rule-mode"
                }
            }
        }
        ConfigMsg::InvalidHintPattern { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                HintPatternError::MissingKey(key) => {
                    args.set("key", key.as_str());
                    "config-hint-pattern-missing-key"
                }
                HintPatternError::Name => "config-hint-pattern-name",
                HintPatternError::Regex => "config-hint-pattern-regex",
                HintPatternError::MatchesEmpty => "config-hint-pattern-empty",
            }
        }
        ConfigMsg::InvalidSecretRule { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                SecretRuleError::MissingKey(key) => {
                    args.set("key", key.as_str());
                    "config-secret-rule-missing-key"
                }
                SecretRuleError::Name => "config-secret-rule-name",
                SecretRuleError::Regex => "config-secret-rule-regex",
                SecretRuleError::MatchesEmpty => "config-secret-rule-empty",
                SecretRuleError::Ignore => "config-secret-rule-ignore",
                SecretRuleError::Enabled => "config-secret-rule-enabled",
            }
        }
        ConfigMsg::InvalidTrigger { path, reason } => {
            args.set("path", path.as_str());
            match reason {
                TriggerError::MissingKey(key) => {
                    args.set("key", key.as_str());
                    "config-trigger-missing-key"
                }
                TriggerError::NotText => "config-trigger-text",
                TriggerError::NotBoolean => "config-trigger-boolean",
                TriggerError::Regex => "config-trigger-regex",
                TriggerError::NotOnPreset => "config-trigger-preset-key",
                TriggerError::Unknown { value, expected } => {
                    args.set("value", value.as_str());
                    args.set("expected", expected.as_str());
                    "config-trigger-unknown"
                }
            }
        }
        ConfigMsg::LayoutNotOpened(name) => {
            args.set("name", name.as_str());
            "config-layout-not-opened"
        }
        ConfigMsg::InvalidLayoutName(name) => {
            args.set("name", name.as_str());
            "config-invalid-layout-name"
        }
        ConfigMsg::KeybindingsMoved(file) => {
            args.set("file", file.as_str());
            "config-keybindings-moved"
        }
        ConfigMsg::InvalidValue { path, reason } => {
            args.set("path", path.as_str());
            let reason = reason_fluent(reason, args);
            args.set("reason", reason);
            "config-invalid-value"
        }
        ConfigMsg::OutOfRange {
            path,
            value,
            min,
            max,
            used,
        } => {
            args.set("path", path.as_str());
            args.set("value", *value);
            args.set("min", *min);
            args.set("max", *max);
            args.set("used", *used);
            "config-out-of-range"
        }
        ConfigMsg::AboveMaximum { path, value, max } => {
            args.set("path", path.as_str());
            args.set("value", *value);
            args.set("max", *max);
            "config-above-maximum"
        }
        ConfigMsg::UnknownInterval {
            path,
            value,
            expected,
            used,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            args.set("used", used.as_str());
            "config-unknown-interval"
        }
        ConfigMsg::EffectShader { path, message } => {
            args.set("path", path.as_str());
            args.set("message", message.as_str());
            "config-effect-shader"
        }
        ConfigMsg::UnknownEffect {
            path,
            value,
            expected,
            used,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            args.set("used", used.as_str());
            "config-unknown-effect"
        }
        ConfigMsg::UnknownSshMode {
            path,
            value,
            expected,
            used,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            args.set("used", used.as_str());
            "config-unknown-ssh-mode"
        }
        ConfigMsg::UnknownSshHostMode {
            path,
            value,
            expected,
        } => {
            args.set("path", path.as_str());
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            "config-unknown-ssh-host-mode"
        }
        ConfigMsg::UnknownTheme { name, fallback } => {
            args.set("name", name.as_str());
            args.set("fallback", fallback.as_str());
            "config-unknown-theme"
        }
        ConfigMsg::ThemeNotFound(name) => {
            args.set("name", name.as_str());
            "config-theme-not-found"
        }
        ConfigMsg::InvalidThemeName(name) => {
            args.set("name", name.as_str());
            "config-invalid-theme-name"
        }
        ConfigMsg::ThemeExists(name) => {
            args.set("name", name.as_str());
            "config-theme-exists"
        }
        ConfigMsg::HotkeyNoKey(hotkey) => {
            args.set("hotkey", hotkey.as_str());
            "config-hotkey-no-key"
        }
        ConfigMsg::HotkeyTaken(hotkey) => {
            args.set("hotkey", hotkey.as_str());
            "config-hotkey-taken"
        }
        ConfigMsg::HotkeyFailed(detail) => {
            args.set("detail", detail.as_str());
            "config-hotkey-failed"
        }
        ConfigMsg::HotkeyNoPortal(hotkey) => {
            args.set("hotkey", hotkey.as_str());
            "config-hotkey-no-portal"
        }
        ConfigMsg::HotkeyRefused(hotkey) => {
            args.set("hotkey", hotkey.as_str());
            "config-hotkey-refused"
        }
    }
}

/// Selector key of a rejected value in `config-invalid-value`, its arguments set in
/// `args`.
fn reason_fluent<'a>(reason: &'a ValueError, args: &mut FluentArgs<'a>) -> &'static str {
    match reason {
        ValueError::Detail(detail) => {
            args.set("detail", detail.as_str());
            "detail"
        }
        ValueError::NotANumber => "not-a-number",
        ValueError::NotNegative => "not-negative",
        ValueError::AtLeast(min) => {
            args.set("min", *min);
            "at-least"
        }
        ValueError::GreaterThanZero => "greater-than-zero",
        ValueError::NotEmpty => "not-empty",
        ValueError::NotString => "not-string",
        ValueError::Direction => "direction",
        ValueError::Ratio => "ratio",
        ValueError::TabTables => "tab-tables",
        ValueError::GroupTables => "group-tables",
        ValueError::DuplicateGroup => "duplicate-group",
        ValueError::UnknownGroup(name) => {
            args.set("name", name.as_str());
            "unknown-group"
        }
        ValueError::NotOneOf { value, expected } => {
            args.set("value", value.as_str());
            args.set("expected", expected.as_str());
            "not-one-of"
        }
        ValueError::ProviderName => "provider-name",
        ValueError::BaseUrl => "base-url",
        ValueError::RemoteHttp => "remote-http",
        ValueError::InvalidFeature(item) => {
            args.set("item", item.as_str());
            "invalid-feature"
        }
        ValueError::FontStyle(style) => {
            args.set("style", style.as_str());
            "font-style"
        }
        ValueError::EmptyScreen => "empty-screen",
        ValueError::UnknownModifier { modifier, shortcut } => {
            args.set("modifier", modifier.as_str());
            args.set("shortcut", shortcut.as_str());
            "unknown-modifier"
        }
        ValueError::MissingKey(shortcut) => {
            args.set("shortcut", shortcut.as_str());
            "missing-key"
        }
        ValueError::UnknownKeyName { key, shortcut } => {
            args.set("key", key.as_str());
            args.set("shortcut", shortcut.as_str());
            "unknown-key-name"
        }
        ValueError::UnknownAction(action) => {
            args.set("action", action.as_str());
            "unknown-action"
        }
        ValueError::SequencePrefix(shortcut) => {
            args.set("shortcut", shortcut.as_str());
            "sequence-prefix"
        }
        ValueError::EscapeReserved => "escape-reserved",
        ValueError::SequenceInMode => "sequence-in-mode",
        ValueError::UnknownMode(mode) => {
            args.set("mode", mode.as_str());
            "unknown-mode"
        }
        ValueError::ModeName => "mode-name",
        ValueError::ColorNotString => "color-not-string",
        ValueError::NotAColor(text) => {
            args.set("text", text.as_str());
            "not-a-color"
        }
        ValueError::NotATabColor(text) => {
            args.set("text", text.as_str());
            "not-a-tab-color"
        }
        ValueError::VariableName => "variable-name",
        ValueError::HeaderName => "header-name",
        ValueError::HeaderReserved => "header-reserved",
        ValueError::HeaderSecret => "header-secret",
        ValueError::HeaderValue => "header-value",
        ValueError::HeaderTwice => "header-twice",
        ValueError::ModelList => "model-list",
        ValueError::ModelTwice => "model-twice",
        ValueError::HeaderList => "header-list",
        ValueError::FontSize { min, max } => {
            args.set("min", *min);
            args.set("max", *max);
            "font-size"
        }
        ValueError::NumberRange { min, max } => {
            args.set("min", *min);
            args.set("max", *max);
            "number-range"
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
