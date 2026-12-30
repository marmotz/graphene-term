use super::*;

#[test]
fn a_request_comes_back_from_its_line() {
    let request = OpenRequest {
        section: Some("triggers".to_owned()),
        pattern: Some("error\nwarning".to_owned()),
        token: Some("token".to_owned()),
    };
    let line = request.line();

    assert_eq!(line.matches('\n').count(), 1);
    assert_eq!(OpenRequest::parse(&line), Some(request));
}

#[test]
fn an_empty_request_opens_the_settings_as_they_are() {
    assert_eq!(OpenRequest::default().line(), "{}\n");
    assert_eq!(OpenRequest::parse("{}"), Some(OpenRequest::default()));
}

#[test]
fn unknown_fields_of_another_version_are_ignored() {
    let parsed = OpenRequest::parse(r#"{"section":"font","later":{"a":1}}"#);

    assert_eq!(
        parsed.and_then(|request| request.section),
        Some("font".to_owned())
    );
}

#[test]
fn what_is_not_a_request_is_refused() {
    for line in ["", "toggle", "[1]", r#"{"section":1}"#] {
        assert_eq!(OpenRequest::parse(line), None, "{line:?}");
    }
}

#[test]
fn a_section_is_asked_by_the_name_the_settings_process_reads_back() {
    for section in SettingsSection::ALL {
        let request = OpenRequest::section(section);

        let key = request.section.unwrap_or_default();
        assert_eq!(SettingsSection::from_key(&key), Some(section));
    }
}

#[test]
fn a_new_trigger_is_asked_with_its_pattern_alone() {
    let request = OpenRequest::new_trigger("error: .*".to_owned());

    assert_eq!(request.line(), "{\"pattern\":\"error: .*\"}\n");
}
