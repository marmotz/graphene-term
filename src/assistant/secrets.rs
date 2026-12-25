//! Secret detection and masking. A detected value becomes `[secret N]`, with the same
//! number for the same value. Pure. Detection cannot find everything: the interface must
//! not suggest it does.

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

/// Shortest known value also masked where no pattern recognises it.
const REPEATED_MIN: usize = 6;

/// What a pattern match must satisfy to be a secret.
#[derive(Clone, Copy)]
enum Check {
    Any,
    /// API keys with a short prefix, to leave kebab-case names alone.
    HasDigit,
    Authorization,
    Password,
    Assignment,
}

/// The secret is the group `v` (or `d`, `s` when quoted), the whole match without one.
static PATTERNS: LazyLock<Vec<(Regex, Check)>> = LazyLock::new(|| {
    [
        (
            r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\s\S]*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)",
            Check::Any,
        ),
        // GitHub, GitLab, AWS, Slack, Stripe.
        (r"\bgh[pousr]_[A-Za-z0-9]{36,}", Check::Any),
        (r"\bgithub_pat_[A-Za-z0-9_]{22,}", Check::Any),
        (r"\bglpat-[A-Za-z0-9_-]{20,}", Check::Any),
        (r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b", Check::Any),
        (r"\bxox[abposr]-[A-Za-z0-9-]{10,}", Check::Any),
        (r"\b[rs]k_(?:live|test)_[A-Za-z0-9]{16,}", Check::Any),
        // OpenAI and Anthropic.
        (r"\bsk-[A-Za-z0-9_-]{20,}", Check::HasDigit),
        // JWT.
        (
            r"\beyJ[A-Za-z0-9_-]{5,}\.eyJ[A-Za-z0-9_-]{2,}\.[A-Za-z0-9_-]{5,}",
            Check::Any,
        ),
        (
            r#"(?i)\bauthorization["']?\s*[:=]\s*["']?(?:(?:bearer|basic|token|apikey)\s+)?(?P<v>[^\s"',;]+)"#,
            Check::Authorization,
        ),
        // Password in a URL.
        (
            r#"\b[A-Za-z][A-Za-z0-9+.-]*://[^\s/:@"']*:(?P<v>[^\s/"']+)@"#,
            Check::Password,
        ),
        // Assignments. An unquoted value after `:` needs a space, so that
        // `secrets.rs:12` is left alone.
        (
            r#"(?i)[A-Za-z0-9_.-]*(?:password|passwd|secret|token|api[_-]?key)[A-Za-z0-9_.-]*["']?(?:\s*[:=]\s*(?:"(?P<d>[^"\n]+)"|'(?P<s>[^'\n]+)')|(?:\s*=\s*|\s*:\s+)(?P<v>[^\s"'&;,)]+))"#,
            Check::Assignment,
        ),
    ]
    .into_iter()
    .filter_map(|(pattern, check)| match Regex::new(pattern) {
        Ok(regex) => Some((regex, check)),
        Err(error) => {
            // Cannot happen with the patterns above: a test counts them.
            log::error!("invalid secret pattern: {error}");
            None
        }
    })
    .collect()
});

impl Check {
    fn accepts(self, value: &str) -> bool {
        // A reference to a variable or a placeholder is not a value.
        let literal = !value.starts_with(['$', '<', '{', '[', '*', '&', '=', '%']);
        match self {
            Check::Any => true,
            Check::HasDigit => value.bytes().any(|byte| byte.is_ascii_digit()),
            Check::Authorization => literal && value.len() >= 8,
            Check::Password => literal,
            Check::Assignment => {
                literal
                    && !value.bytes().all(|byte| byte.is_ascii_digit())
                    && !["null", "none", "nil", "true", "false", "undefined"]
                        .iter()
                        .any(|word| value.eq_ignore_ascii_case(word))
            }
        }
    }
}

/// A masked text.
#[derive(Debug, PartialEq, Eq)]
pub struct Masked {
    pub text: String,
    /// Numbers of the secrets found in the text, the restored ones included.
    pub found: BTreeSet<usize>,
}

/// The secrets met so far: the number of a value is its position, from 1.
///
/// Not `Debug`: the values must not reach the logs.
#[derive(Default)]
pub struct Masker {
    values: Vec<String>,
}

impl Masker {
    /// The value numbered `number`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the assistant panel (#349)")
    )]
    pub fn value(&self, number: usize) -> Option<&str> {
        self.values.get(number.checked_sub(1)?).map(String::as_str)
    }

    /// `text` with its secrets replaced, except those whose number is in `restored`.
    pub fn mask(&mut self, text: &str, restored: &BTreeSet<usize>) -> Masked {
        let mut masked = Masked {
            text: String::with_capacity(text.len()),
            found: BTreeSet::new(),
        };
        let mut copied = 0;
        for span in self.spans(text) {
            let number = self.number(&text[span.clone()]);
            masked.found.insert(number);
            if restored.contains(&number) {
                continue;
            }
            masked.text.push_str(&text[copied..span.start]);
            masked.text.push_str(&format!("[secret {number}]"));
            copied = span.end;
        }
        masked.text.push_str(&text[copied..]);
        masked
    }

    /// Secret parts of `text`, in order, the overlapping ones merged.
    fn spans(&self, text: &str) -> Vec<Range<usize>> {
        let mut spans = Vec::new();
        for (regex, check) in PATTERNS.iter() {
            for captures in regex.captures_iter(text) {
                let found = ["v", "d", "s"]
                    .iter()
                    .find_map(|name| captures.name(name))
                    .or_else(|| captures.get(0));
                if let Some(found) = found.filter(|found| check.accepts(found.as_str())) {
                    spans.push(found.range());
                }
            }
        }
        for value in &self.values {
            if value.len() >= REPEATED_MIN {
                spans.extend(
                    text.match_indices(value.as_str())
                        .map(|(start, value)| start..start + value.len()),
                );
            }
        }
        spans.sort_by_key(|span| (span.start, span.end));
        let mut merged: Vec<Range<usize>> = Vec::with_capacity(spans.len());
        for span in spans {
            match merged.last_mut() {
                Some(last) if span.start < last.end => last.end = last.end.max(span.end),
                _ => merged.push(span),
            }
        }
        merged
    }

    fn number(&mut self, value: &str) -> usize {
        match self.values.iter().position(|known| known == value) {
            Some(index) => index + 1,
            None => {
                self.values.push(value.to_owned());
                self.values.len()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(text: &str) -> String {
        Masker::default().mask(text, &BTreeSet::new()).text
    }

    #[test]
    fn every_pattern_compiles() {
        assert_eq!(PATTERNS.len(), 12);
    }

    #[test]
    fn private_keys_are_masked_even_when_truncated() {
        let key =
            "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNz\n-----END OPENSSH PRIVATE KEY-----";
        assert_eq!(mask(&format!("a\n{key}\nb")), "a\n[secret 1]\nb");
        assert_eq!(mask("-----BEGIN PRIVATE KEY-----\nMIIE"), "[secret 1]");
        let public = "-----BEGIN PUBLIC KEY-----\nMIIE\n-----END PUBLIC KEY-----";
        assert_eq!(mask(public), public);
    }

    #[test]
    fn prefixed_tokens_are_masked() {
        let tail = "a1B2".repeat(9);
        for token in [
            format!("ghp_{tail}"),
            format!("gho_{tail}"),
            format!("github_pat_{tail}"),
            format!("glpat-{}", &tail[..20]),
            "AKIAIOSFODNN7EXAMPLE".to_owned(),
            "xoxb-123456789012-abcdef".to_owned(),
            format!("sk_live_{}", &tail[..24]),
            format!("rk_test_{}", &tail[..24]),
            format!("sk-proj-{tail}"),
            format!("sk-ant-api03-{tail}"),
        ] {
            assert_eq!(
                mask(&format!("key {token} end")),
                "key [secret 1] end",
                "{token}"
            );
        }
    }

    #[test]
    fn look_alikes_of_tokens_are_kept() {
        for text in [
            "ghp_short",
            "AKIASHORT",
            "xoxo-hugs",
            "task-0123456789012345678901",
            "sk-a-very-long-kebab-case-name",
            "eyJhbGci.only-two-parts",
            "git checkout 1f2e3d4c5b6a79881f2e3d4c5b6a79881f2e3d4c",
        ] {
            assert_eq!(mask(text), text);
        }
    }

    #[test]
    fn jwt_and_authorization_headers_are_masked() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";
        assert_eq!(mask(&format!("jwt {jwt}")), "jwt [secret 1]");
        assert_eq!(
            mask("curl -H 'Authorization: Bearer abcdef123456' x"),
            "curl -H 'Authorization: Bearer [secret 1]' x"
        );
        assert_eq!(
            mask("proxy-authorization: Basic dXNlcjpwYXNz"),
            "proxy-authorization: Basic [secret 1]"
        );
        for text in [
            "Authorization: failed",
            "Authorization: Bearer $TOKEN",
            "Authorization: Bearer <your-token>",
        ] {
            assert_eq!(mask(text), text);
        }
    }

    #[test]
    fn url_passwords_are_masked() {
        assert_eq!(
            mask("git clone https://bob:p@ss@example.com/r.git"),
            "git clone https://bob:[secret 1]@example.com/r.git"
        );
        for text in [
            "https://example.com:8080/a@b",
            "ssh://git@github.com/r.git",
            "postgres://bob:${PASSWORD}@db/app",
        ] {
            assert_eq!(mask(text), text);
        }
    }

    #[test]
    fn assignments_are_masked() {
        for (text, expected) in [
            ("PASSWORD=hunter2", "PASSWORD=[secret 1]"),
            (
                "export MY_API_KEY='a b c'",
                "export MY_API_KEY='[secret 1]'",
            ),
            ("client_secret: s3cr3t", "client_secret: [secret 1]"),
            (r#"{"token":"abc.def"}"#, r#"{"token":"[secret 1]"}"#),
            ("--api-key=xyz", "--api-key=[secret 1]"),
            (
                "url?access_token=abc&b=1",
                "url?access_token=[secret 1]&b=1",
            ),
        ] {
            assert_eq!(mask(text), expected);
        }
    }

    #[test]
    fn harmless_assignments_are_kept() {
        for text in [
            "src/assistant/secrets.rs:12: error",
            "max_tokens: 16000",
            "TOKEN=$OTHER",
            "password = null",
            "if token == other",
            "Enter your password:",
            "PATH=/usr/bin",
        ] {
            assert_eq!(mask(text), text);
        }
    }

    #[test]
    fn the_same_value_keeps_its_number() {
        let mut masker = Masker::default();
        let none = BTreeSet::new();
        assert_eq!(
            masker.mask("TOKEN=aaaaaa SECRET=bbbbbb", &none).text,
            "TOKEN=[secret 1] SECRET=[secret 2]"
        );
        // Also where no pattern recognises it.
        assert_eq!(
            masker.mask("got bbbbbb then aaaaaa", &none).text,
            "got [secret 2] then [secret 1]"
        );
        assert_eq!(masker.value(2), Some("bbbbbb"));
        assert_eq!(masker.value(0), None);
        assert_eq!(masker.value(3), None);
    }

    #[test]
    fn a_restored_value_is_left_as_is() {
        let mut masker = Masker::default();
        let masked = masker.mask("TOKEN=aaaaaa SECRET=bbbbbb", &BTreeSet::from([1]));
        assert_eq!(masked.text, "TOKEN=aaaaaa SECRET=[secret 2]");
        assert_eq!(masked.found, BTreeSet::from([1, 2]));
    }
}
