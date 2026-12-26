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
    let key = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNz\n-----END OPENSSH PRIVATE KEY-----";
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
