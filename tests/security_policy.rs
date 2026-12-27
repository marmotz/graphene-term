//! Checks invariants of the security policy and of the issue forms: vulnerabilities are
//! always sent to the private report form, and blank issues stay allowed.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::fs;

const REPORT_URL: &str = "https://github.com/marmotz/graphene-term/security/advisories/new";

fn repository_file(path: &str) -> String {
    fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn policy_links_the_private_report_form_and_publishes_no_email_address() {
    let policy = repository_file("SECURITY.md");

    assert!(policy.contains(REPORT_URL));
    assert!(!policy.contains('@'));
}

#[test]
fn template_chooser_links_the_private_report_form_and_allows_blank_issues() {
    let config = repository_file(".github/ISSUE_TEMPLATE/config.yml");

    assert!(config.contains(&format!("url: {REPORT_URL}")));
    assert!(
        config
            .lines()
            .any(|line| line == "blank_issues_enabled: true")
    );
}

#[test]
fn issue_forms_send_vulnerabilities_to_the_private_report_form() {
    for form in ["bug.yml", "feature.yml"] {
        let content = repository_file(&format!(".github/ISSUE_TEMPLATE/{form}"));

        assert!(content.contains(REPORT_URL), "{form}");
    }
}

#[test]
fn policy_points_to_the_file_verification_of_the_installation_page() {
    let policy = repository_file("SECURITY.md");

    assert!(policy.contains("(docs/en/installation.md#check-a-download)"));
    assert!(repository_file("docs/en/installation.md").contains("\n### Check a download\n"));
}

#[test]
fn installation_pages_explain_how_to_verify_the_attestation() {
    for language in ["en", "fr", "es", "de", "it"] {
        let page = repository_file(&format!("docs/{language}/installation.md"));

        assert!(
            page.contains("gh attestation verify <file> --repo marmotz/graphene-term"),
            "{language}"
        );
    }
}
