use super::*;

fn mask(text: &str) -> String {
    Masker::default().mask(text, &BTreeSet::new()).text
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
        format!("AIza{}", &tail[..35]),
        format!("npm_{tail}"),
        format!("hf_{}", &tail[..34]),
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
        "AIzaTooShort",
        "npm_config_registry_of_the_project_is_set",
        "npm_short",
        "hf_hub_download",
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
fn values_of_secret_options_are_masked() {
    for (text, expected) in [
        (
            "mysql --password hunter2 db",
            "mysql --password [secret 1] db",
        ),
        ("x --passwd  'a b c'", "x --passwd  '[secret 1]'"),
        (r#"x --token "abc.def""#, r#"x --token "[secret 1]""#),
        ("x --api-key abc;ls", "x --api-key [secret 1];ls"),
        ("x --client-secret s3cr3t", "x --client-secret [secret 1]"),
        // Accepted false positive: the preview lets the user restore it.
        (
            "use --password to set it",
            "use --password [secret 1] set it",
        ),
    ] {
        assert_eq!(mask(text), expected);
    }
    for text in [
        "x --password --verbose",
        "x --password -",
        "x --password-stdin registry",
        "x --token $TOKEN",
        r#"x --token "$TOKEN""#,
        "x --password <password>",
        "x --token | grep a",
        "x --password\nnext line",
        "x --tokens 16000",
    ] {
        assert_eq!(mask(text), text);
    }
}

#[test]
fn names_ending_in_pass_or_pwd_are_masked() {
    for (text, expected) in [
        ("DB_PASS=hunter2", "DB_PASS=[secret 1]"),
        ("export ROOT_PWD='a b c'", "export ROOT_PWD='[secret 1]'"),
        ("smtp-pass: s3cr3t", "smtp-pass: [secret 1]"),
        ("x --db-pwd=xyz", "x --db-pwd=[secret 1]"),
        (r#"{"db_pass":"abc.def"}"#, r#"{"db_pass":"[secret 1]"}"#),
    ] {
        assert_eq!(mask(text), expected);
    }
    for text in [
        "PWD=/home/bob",
        "OLDPWD=/tmp",
        "PASSTHROUGH=yes",
        "GPU_PASSTHROUGH=enabled",
        "BY_PASSED=abc",
        "DB_PASS=$OTHER",
        "tests_pass: 12",
    ] {
        assert_eq!(mask(text), text);
    }
}

#[test]
fn curl_user_passwords_are_masked() {
    for (text, expected) in [
        (
            "curl -u bob:hunter2 https://x",
            "curl -u bob:[secret 1] https://x",
        ),
        ("curl --user bob:hunter2 x", "curl --user bob:[secret 1] x"),
        ("curl --user=bob:hunter2 x", "curl --user=bob:[secret 1] x"),
        ("curl -sSu bob:hunter2 x", "curl -sSu bob:[secret 1] x"),
        ("curl -ubob:hunter2 x", "curl -ubob:[secret 1] x"),
        (r#"curl -u "bob:a b:c" x"#, r#"curl -u "bob:[secret 1]" x"#),
        ("curl -u 'bob:a b' x", "curl -u 'bob:[secret 1]' x"),
        (r#"curl -u bob:"a b" x"#, r#"curl -u bob:"[secret 1]" x"#),
        ("curl -u bob:'a b' x", "curl -u bob:'[secret 1]' x"),
        (
            r#"curl "https://x?a=1&b=2" -u bob:hunter2"#,
            r#"curl "https://x?a=1&b=2" -u bob:[secret 1]"#,
        ),
        (
            "curl https://x \\\n  -u bob:hunter2",
            "curl https://x \\\n  -u bob:[secret 1]",
        ),
    ] {
        assert_eq!(mask(text), expected);
    }
    for text in [
        "curl -u bob https://x",
        "curl -u bob:$PASSWORD x",
        r#"curl -u "bob:${PASSWORD}" x"#,
        "curl --user-agent a:b x",
        "curl -U proxy x",
        "curl https://x | docker run -u 1000:1000 img",
        "curl https://x && docker run -u 1000:1000 img",
        "curl https://x; docker run -u 1000:1000 img",
        "curl https://x\ndocker run -u 1000:1000 img",
        "docker run -u 1000:1000 img",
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

#[test]
fn ranges_give_each_secret_and_its_number() {
    let mut masker = Masker::default();

    let text = "password=hunter22 token=abcdef99 hunter22";

    assert_eq!(masker.ranges(text), [(9..17, 1), (24..32, 2)]);
    // Read again, the values are known where nothing tells they are secrets.
    assert_eq!(masker.ranges(text), [(9..17, 1), (24..32, 2), (33..41, 1)]);
    assert_eq!(masker.value(2), Some("abcdef99"));
    assert_eq!(masker.ranges("nothing"), []);
}

#[test]
fn spans_remember_nothing_and_a_registered_value_is_known() {
    let mut masker = Masker::default();

    assert_eq!(masker.spans("TOKEN=abcdef99").first(), Some(&(6..14)));
    assert_eq!(masker.value(1), None);
    assert_eq!(masker.register("abcdef99"), 1);
    assert_eq!(masker.register("by hand"), 2);
    assert_eq!(masker.register("abcdef99"), 1);
    assert_eq!(masker.spans("by hand").first(), Some(&(0..7)));
}
