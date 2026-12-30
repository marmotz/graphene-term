use super::*;
use crate::timeline::testing::*;

fn run(session: &Session, editor: &mut TriggerEditor) -> Preview {
    let mut searcher = Searcher::new();
    let _ = searcher.set_query(editor.query().search_query());
    preview(&mut searcher, &session.timeline, &session.term)
}

fn texts(preview: &Preview) -> Vec<(&str, Vec<&str>)> {
    preview
        .lines
        .iter()
        .map(|line| {
            let found = line.matches.iter().map(|r| &line.text[r.clone()]).collect();
            (line.text.as_str(), found)
        })
        .collect()
}

#[test]
fn the_preview_lists_the_matching_lines_the_most_recent_first() {
    let mut session = Session::new(100);
    session.command("x", &["err one err", "fine"], 0);
    session.command("y", &["err two"], 0);
    let preview = run(&session, &mut TriggerEditor::new("err".to_owned()));
    assert!(preview.output);
    assert_eq!(preview.total, 3);
    assert_eq!(
        texts(&preview),
        [
            ("err two", vec!["err"]),
            ("err one err", vec!["err", "err"])
        ]
    );
}

#[test]
fn a_header_is_not_searched_and_a_pane_without_output_says_so() {
    let session = Session::new(100);
    let preview = run(&session, &mut TriggerEditor::new("x".to_owned()));
    assert!(!preview.output);

    let mut session = Session::new(100);
    session.command("needle", &["hay"], 0);
    let preview = run(&session, &mut TriggerEditor::new("needle".to_owned()));
    assert!(preview.output);
    assert_eq!((preview.total, preview.lines.len()), (0, 0));
}

#[test]
fn the_preview_keeps_fifty_lines_and_counts_every_match() {
    let mut session = Session::new(1000);
    let lines: Vec<String> = (0..60).map(|i| format!("err {i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    session.command("x", &lines, 0);
    let preview = run(&session, &mut TriggerEditor::new("err".to_owned()));
    assert_eq!((preview.total, preview.lines.len()), (60, PREVIEW_LINES));
    assert_eq!(preview.lines[0].text, "err 59");
}

#[test]
fn a_long_line_is_cut_around_its_match() {
    let text = format!("{}needle{}", "a".repeat(500), "b".repeat(500));
    let mut line = PreviewLine {
        text,
        matches: std::iter::once(500..506).collect(),
    };
    shorten(&mut line);
    assert_eq!(line.text.len(), LINE_CHARS);
    assert_eq!(&line.text[line.matches[0].clone()], "needle");
}

#[test]
fn saving_needs_a_name_and_a_valid_pattern() {
    let mut editor = TriggerEditor::new("a(".to_owned());
    assert!(editor.save().is_empty(), "no name");
    editor.name = " Deploy ".to_owned();
    editor.regex = true;
    assert!(editor.invalid_regex());
    assert!(editor.save().is_empty());
    editor.regex = false;
    let ops = editor.save();
    let [TriggerOp::Add(trigger)] = &ops[..] else {
        panic!("an addition: {ops:?}");
    };
    assert_eq!((trigger.name.as_str(), trigger.highlight), ("Deploy", None));
}

#[test]
fn customizing_copies_the_built_in_trigger_and_turns_it_off() {
    let preset = TriggerPreset::Errors;
    let (triggers, errors) =
        crate::config::parse_triggers("[[trigger]]\npreset = \"errors\"\nnotify = true\n");
    assert!(errors.is_empty());
    let editor = TriggerEditor::customize(preset, &triggers, Lang::EnUs);
    assert!(editor.notify && editor.highlight && editor.regex);
    let ops = editor.save();
    assert!(matches!(&ops[0], TriggerOp::Add(t) if t.name == "Errors" && t.preset.is_none()));
    assert_eq!(ops[1], TriggerOp::DisablePreset(preset));
}

#[test]
fn editing_replaces_the_entry_until_it_changes_in_the_file() {
    let (triggers, _) = crate::config::parse_triggers(
        "[[trigger]]\nname = \"a\"\npattern = \"x\"\nenabled = false\n",
    );
    let editor = TriggerEditor::edit(&triggers[0]);
    assert!(matches!(
        &editor.save()[..],
        [TriggerOp::Replace { index: 0, trigger }] if !trigger.enabled
    ));
    assert!(!editor.outdated(&triggers));
    assert!(editor.outdated(&[]));
}

#[test]
fn a_query_is_asked_again_only_when_it_changes() {
    let mut editor = TriggerEditor::new("err".to_owned());
    assert_eq!(editor.preview(), None);
    let query = editor.take_query().expect("a new editor asks");
    assert_eq!(query.pattern, "err");
    assert_eq!(editor.take_query(), None);
    editor.show_preview(Preview::default());
    assert_eq!(editor.preview(), Some(&Preview::default()));
    editor.case_sensitive = true;
    assert!(
        editor
            .take_query()
            .is_some_and(|query| query.case_sensitive)
    );
}

#[test]
fn the_query_and_its_preview_cross_a_process() {
    let session = {
        let mut session = Session::new(100);
        session.command("x", &["an err"], 0);
        session
    };
    let query = TriggerQuery {
        pattern: "err".to_owned(),
        regex: true,
        case_sensitive: false,
    };
    let json = serde_json::to_string(&query).unwrap();
    assert_eq!(serde_json::from_str::<TriggerQuery>(&json).unwrap(), query);
    let preview = query.search(&FairMutex::new(session.term), &Mutex::new(session.timeline));
    assert_eq!(preview.total, 1);
    let json = serde_json::to_string(&preview).unwrap();
    assert_eq!(serde_json::from_str::<Preview>(&json).unwrap(), preview);
}
