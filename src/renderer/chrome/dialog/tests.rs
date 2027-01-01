use super::*;

fn confirm(target: Target, programs: &[&str]) -> ConfirmClose {
    ConfirmClose {
        target,
        programs: programs.iter().map(|&p| p.to_owned()).collect(),
        background: false,
        dont_ask: false,
    }
}

/// The buttons of `content`, left to right.
fn buttons(content: &DialogContent) -> Vec<(Answer, &str)> {
    content
        .answers
        .iter()
        .map(|(answer, label)| (*answer, label.as_str()))
        .collect()
}

/// The dialog that offers to keep the window's programs in the background.
fn keep_dialog(programs: &[&str]) -> ConfirmClose {
    ConfirmClose {
        background: true,
        ..confirm(Target::Window, programs)
    }
}

#[test]
fn messages_name_the_target_and_the_running_programs() {
    let dialog = confirm(Target::Pane(PaneId(1)), &["vim"]);
    assert_eq!(dialog.title(Lang::EnUs), "Close this pane?");
    assert_eq!(dialog.message(Lang::EnUs), "vim is still running");
    assert_eq!(dialog.title(Lang::Fr), "Fermer ce panneau ?");
    assert_eq!(
        dialog.message(Lang::Fr),
        "vim est toujours en cours d'exécution"
    );

    let dialog = confirm(Target::Window, &["vim", "cargo"]);
    assert_eq!(dialog.title(Lang::EnUs), "Close the window?");
    assert_eq!(
        dialog.message(Lang::EnUs),
        "2 programs are still running: vim, cargo"
    );
    assert_eq!(dialog.title(Lang::Fr), "Fermer la fenêtre ?");
    assert_eq!(
        dialog.message(Lang::Fr),
        "2 programmes sont toujours en cours d'exécution : vim, cargo"
    );
    let tab = confirm(Target::Tab(vec![PaneId(1)]), &["vim", "cargo"]);
    assert_eq!(tab.title(Lang::EnUs), "Close this tab?");
    assert_eq!(tab.title(Lang::Fr), "Fermer cet onglet ?");
}

#[test]
fn quitting_the_quick_terminal_asks_for_the_programs_of_every_tab() {
    let mut workspace = Workspace::<()>::new();
    for _ in 0..2 {
        let id = workspace.allocate_id();
        workspace.new_tab(id, ());
    }
    assert_eq!(Target::QuickTerminal.panes(&workspace).len(), 2);
    let request = |programs: [Option<String>; 2], on_close| {
        CloseRequest::new(Target::QuickTerminal, programs, on_close, false)
    };
    let running = || [None, Some("vim".to_owned())];
    let dialog = confirm(Target::QuickTerminal, &["vim"]);
    assert_eq!(dialog.title(Lang::EnUs), "Quit the quick terminal?");
    assert_eq!(
        request([None, None], OnClose::Ask),
        CloseRequest::Now(Answer::Stop)
    );
    // Its programs never go on in the background.
    for on_close in [OnClose::Ask, OnClose::Keep] {
        assert_eq!(
            request(running(), on_close),
            CloseRequest::Ask(dialog.clone())
        );
    }
    assert_eq!(
        request(running(), OnClose::Stop),
        CloseRequest::Now(Answer::Stop)
    );
}

#[test]
fn restarting_with_local_programs_asks_without_offering_to_keep_them() {
    let dialog = confirm(Target::Restart, &["vim"]);
    assert_eq!(dialog.title(Lang::EnUs), "Restart Graphene?");
    assert_eq!(dialog.title(Lang::Fr), "Redémarrer Graphene ?");
    let request = |program: Option<&str>, on_close| {
        CloseRequest::new(
            Target::Restart,
            [program.map(str::to_owned)],
            on_close,
            false,
        )
    };
    assert_eq!(request(None, OnClose::Ask), CloseRequest::Now(Answer::Stop));
    assert_eq!(
        request(Some("vim"), OnClose::Stop),
        CloseRequest::Now(Answer::Stop)
    );
    for on_close in [OnClose::Ask, OnClose::Keep] {
        assert_eq!(
            request(Some("vim"), on_close),
            CloseRequest::Ask(dialog.clone())
        );
    }
    let content = DialogContent::confirm(&dialog, Lang::EnUs);
    assert_eq!(
        buttons(&content),
        [(Answer::Cancel, "Cancel"), (Answer::Stop, "Restart")]
    );
    assert_eq!(content.check, None);
}

#[test]
fn a_close_asks_only_with_running_programs_and_lists_them_in_order() {
    assert_eq!(ConfirmClose::request(Target::Window, [None, None]), None);
    assert_eq!(ConfirmClose::request(Target::Pane(PaneId(0)), []), None);
    let request = ConfirmClose::request(
        Target::Window,
        [Some("vim".into()), None, Some("cargo".into())],
    );
    assert_eq!(request, Some(confirm(Target::Window, &["vim", "cargo"])));
}

/// Two tabs: panes 0 and 2 (split) in the first, pane 1 in the second.
fn workspace() -> Workspace<()> {
    use crate::terminal::layout::{CellSize, Rect};
    use crate::workspace::tree::{Axis, Geometry};
    let mut workspace = Workspace::new();
    let first = workspace.allocate_id();
    workspace.new_tab(first, ());
    let second = workspace.allocate_id();
    workspace.new_tab(second, ());
    workspace.select(0);
    let geometry = Geometry {
        area: Rect::from_size(1000, 1000),
        cell: CellSize {
            width: 10.0,
            height: 20.0,
        },
        divider: 1.0,
        title_bar: 0.0,
    };
    workspace
        .split(Axis::Horizontal, geometry, |_| Some(()))
        .expect("split accepted");
    workspace
}

#[test]
fn a_target_names_its_panes() {
    assert_eq!(
        Target::Window.panes(&workspace()),
        [PaneId(0), PaneId(2), PaneId(1)]
    );

    // A pane, while it is open.
    let mut open = workspace();
    let target = Target::Pane(PaneId(2));
    assert_eq!(target.panes(&open), [PaneId(2)]);
    open.close_pane(PaneId(2)).unwrap();
    assert!(target.panes(&open).is_empty());

    // A tab, its panes at request time.
    let mut open = workspace();
    let target = Target::tab(&open, 0).unwrap();
    assert_eq!(target, Target::Tab(vec![PaneId(0), PaneId(2)]));
    assert_eq!(Target::tab(&open, 2), None);
    open.close_pane(PaneId(0)).unwrap();
    assert_eq!(target.panes(&open), [PaneId(2)]);
}

#[test]
fn enter_accepts_escape_cancels_and_space_toggles_the_box_of_the_keep_dialog() {
    let mut dialog = confirm(Target::Pane(PaneId(0)), &["vim"]);
    assert_eq!(dialog.key(&Key::Named(NamedKey::Enter)), Some(Answer::Stop));
    assert_eq!(
        dialog.key(&Key::Named(NamedKey::Escape)),
        Some(Answer::Cancel)
    );
    assert_eq!(dialog.key(&Key::Named(NamedKey::Tab)), None);
    assert_eq!(dialog.key(&Key::Character("y".into())), None);
    // Without the box, Space changes nothing.
    assert_eq!(dialog.key(&Key::Named(NamedKey::Space)), None);
    assert!(!dialog.dont_ask);

    // The dialog that keeps the programs has the box.
    let mut dialog = keep_dialog(&["vim"]);
    assert_eq!(dialog.key(&Key::Named(NamedKey::Enter)), Some(Answer::Keep));
    assert_eq!(dialog.key(&Key::Named(NamedKey::Space)), None);
    assert!(dialog.dont_ask);
    dialog.toggle_dont_ask();
    assert!(!dialog.dont_ask);
}

#[test]
fn a_window_without_program_closes_and_stops_whatever_the_setting() {
    for on_close in [OnClose::Ask, OnClose::Keep, OnClose::Stop] {
        for background in [true, false] {
            assert_eq!(
                CloseRequest::new(Target::Window, [None, None], on_close, background),
                CloseRequest::Now(Answer::Stop),
                "{on_close:?} {background}"
            );
        }
    }
}

#[test]
fn a_window_with_programs_follows_on_close() {
    let programs = || [Some("vim".to_owned()), None];
    assert_eq!(
        CloseRequest::new(Target::Window, programs(), OnClose::Ask, true),
        CloseRequest::Ask(keep_dialog(&["vim"]))
    );
    assert_eq!(
        CloseRequest::new(Target::Window, programs(), OnClose::Keep, true),
        CloseRequest::Now(Answer::Keep)
    );
    assert_eq!(
        CloseRequest::new(Target::Window, programs(), OnClose::Stop, true),
        CloseRequest::Now(Answer::Stop)
    );
}

#[test]
fn a_window_whose_programs_cannot_go_on_never_offers_to_keep_them() {
    let programs = || [Some("vim".to_owned())];
    let plain = CloseRequest::Ask(confirm(Target::Window, &["vim"]));
    assert_eq!(
        CloseRequest::new(Target::Window, programs(), OnClose::Ask, false),
        plain
    );
    assert_eq!(
        CloseRequest::new(Target::Window, programs(), OnClose::Keep, false),
        plain
    );
    assert_eq!(
        CloseRequest::new(Target::Window, programs(), OnClose::Stop, false),
        CloseRequest::Now(Answer::Stop)
    );
}

#[test]
fn closing_a_pane_or_a_tab_ignores_on_close() {
    for target in [Target::Pane(PaneId(0)), Target::Tab(vec![PaneId(0)])] {
        for on_close in [OnClose::Ask, OnClose::Keep, OnClose::Stop] {
            assert_eq!(
                CloseRequest::new(target.clone(), [Some("vim".into())], on_close, true),
                CloseRequest::Ask(confirm(target.clone(), &["vim"]))
            );
        }
        assert_eq!(
            CloseRequest::new(target.clone(), [None], OnClose::Ask, true),
            CloseRequest::Now(Answer::Stop)
        );
    }
}

#[test]
fn a_checked_box_remembers_the_answer_that_closes() {
    let mut dialog = keep_dialog(&["vim"]);
    assert_eq!(dialog.remembered(Answer::Keep), None);
    dialog.dont_ask = true;
    assert_eq!(dialog.remembered(Answer::Keep), Some(OnClose::Keep));
    assert_eq!(dialog.remembered(Answer::Stop), Some(OnClose::Stop));
    assert_eq!(dialog.remembered(Answer::Cancel), None);
    let plain = ConfirmClose {
        dont_ask: true,
        ..confirm(Target::Window, &["vim"])
    };
    assert_eq!(plain.remembered(Answer::Stop), None);
}

#[test]
fn the_ssh_dialog_keeps_cached_on_enter_and_cancels_on_escape() {
    let key = |named| SshModeRequest::key(&Key::Named(named));
    assert_eq!(key(NamedKey::Enter), Some(Answer::Ssh(SshMode::Cache)));
    assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
    assert_eq!(key(NamedKey::Space), None);
}

#[test]
fn the_ssh_dialog_names_the_hosts_and_offers_three_modes() {
    let content = DialogContent::ssh(&ssh_from(None), Lang::EnUs);
    assert_eq!(content.title, "Shell integration on me@db");
    assert!(content.secondary_message);
    assert_eq!(content.origin, None);
    assert_eq!(content.check, None);
    assert_eq!(
        buttons(&content),
        [
            (Answer::Ssh(SshMode::Off), "Disable"),
            (Answer::Ssh(SshMode::Ephemeral), "Leave no trace"),
            (Answer::Ssh(SshMode::Cache), "Keep cached"),
        ]
    );
    assert_eq!(content.default, Answer::Ssh(SshMode::Cache));

    let content = DialogContent::ssh(&ssh_from(Some("me@prod")), Lang::EnUs);
    assert_eq!(content.origin.as_deref(), Some("Requested from me@prod"));
}

#[test]
fn a_window_that_can_keep_its_programs_offers_the_box_and_three_buttons() {
    let mut dialog = keep_dialog(&["vim"]);
    dialog.dont_ask = true;
    let content = DialogContent::confirm(&dialog, Lang::EnUs);
    assert_eq!(
        buttons(&content),
        [
            (Answer::Cancel, "Cancel"),
            (Answer::Stop, "Stop all"),
            (Answer::Keep, "Keep in background"),
        ]
    );
    assert_eq!(content.default, Answer::Keep);
    let check = content.check.expect("the box is offered");
    assert_eq!((check.0.as_str(), check.1), ("Don't ask again", true));
}

#[test]
fn the_guard_dialogs_follow_the_focus_and_preview_what_they_allow() {
    let mut request = GuardRequest::paste("ls\n".to_owned(), vec![PaneId(1)]);
    let content = DialogContent::guard(&request, Lang::EnUs);
    assert_eq!(
        buttons(&content),
        [(Answer::Cancel, "Cancel"), (Answer::Accept, "Paste")]
    );
    assert_eq!(content.default, Answer::Cancel);
    assert!(content.check.is_some());
    assert!(matches!(content.preview, Some(PreviewText::Lines(_))));
    request.key(&Key::Named(NamedKey::Tab));
    assert_eq!(
        DialogContent::guard(&request, Lang::EnUs).default,
        Answer::Accept
    );

    let copy = GuardRequest::clipboard_write("secret".to_owned(), PaneId(1));
    let content = DialogContent::guard(&copy, Lang::EnUs);
    assert_eq!(buttons(&content)[1], (Answer::Accept, "Copy"));
    assert_eq!(content.check, None);

    let links = GuardRequest::open_links(vec!["ssh://host".to_owned()], PaneId(1));
    let content = DialogContent::guard(&links, Lang::EnUs);
    assert_eq!(
        content.preview,
        Some(PreviewText::Addresses(vec!["ssh://host".to_owned()]))
    );
}

#[test]
fn replacing_a_layout_offers_cancel_and_replace() {
    let key = |named| ReplaceLayout::key(&Key::Named(named));
    assert_eq!(key(NamedKey::Enter), Some(Answer::Replace));
    assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
    assert_eq!(key(NamedKey::Space), None);

    let content = DialogContent::replace_layout("dev", Lang::EnUs);
    assert_eq!(
        buttons(&content),
        [(Answer::Cancel, "Cancel"), (Answer::Replace, "Replace")]
    );
    assert_eq!(content.default, Answer::Replace);
    assert!(content.title.contains("dev"));
}

/// The request of an `ssh` to `me@db` run on `from`.
fn ssh_from(from: Option<&str>) -> SshModeRequest {
    SshModeRequest {
        pane: PaneId(0),
        id: 1,
        host: "me@db".to_owned(),
        from: from.map(Into::into),
    }
}

#[test]
fn a_long_host_keeps_its_two_ends_in_the_ssh_dialog() {
    let from = format!("me@{}.example.org", "a".repeat(600));
    let content = DialogContent::ssh(&ssh_from(Some(&from)), Lang::EnUs);
    let origin = content.origin.expect("the origin is named");
    let shown = origin.strip_prefix("Requested from ").expect("the host");
    assert_eq!(shown.chars().count(), MAX_SHOWN_HOST_LEN);
    assert!(shown.starts_with("me@aaa"), "{shown}");
    assert!(shown.ends_with("a.example.org"), "{shown}");
    assert!(shown.contains(ELLIPSIS), "{shown}");
}

/// A block run in `original`, the prompt elsewhere.
fn moved(original: &str, enterable: bool) -> RerunDirectory {
    RerunDirectory {
        pane: PaneId(0),
        block: BlockId(0),
        directories: Directories {
            original: original.into(),
            current: "/home/me".into(),
            enterable,
        },
    }
}

#[test]
fn the_directory_dialog_offers_the_original_one_first() {
    let request = moved("/work", true);
    let content = DialogContent::rerun_directory(&request, Lang::EnUs);
    assert_eq!(content.title, "Run in the directory of the block?");
    assert_eq!(
        buttons(&content),
        [
            (Answer::Cancel, "Cancel"),
            (Answer::RunHere, "Run here"),
            (Answer::RunOriginal, "Original directory"),
        ]
    );
    assert_eq!(content.default, Answer::RunOriginal);
    let Some(PreviewText::Lines(preview)) = content.preview else {
        panic!("the two directories");
    };
    assert_eq!(preview.lines.len(), 2);
    assert!(preview.lines[0].ends_with("/work"), "{:?}", preview.lines);
    assert!(
        preview.lines[1].ends_with("/home/me"),
        "{:?}",
        preview.lines
    );
    let key = |named| request.key(&Key::Named(named));
    assert_eq!(key(NamedKey::Enter), Some(Answer::RunOriginal));
    assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
    assert_eq!(key(NamedKey::Space), None);
}

#[test]
fn a_shell_unable_to_go_there_only_offers_here() {
    let request = moved("/work", false);
    let content = DialogContent::rerun_directory(&request, Lang::EnUs);
    assert_eq!(
        buttons(&content),
        [(Answer::Cancel, "Cancel"), (Answer::RunHere, "Run here")]
    );
    assert_eq!(content.default, Answer::RunHere);
    assert_eq!(
        content.message,
        "This shell cannot go back there for one command. Open a new one."
    );
    assert_eq!(
        request.key(&Key::Named(NamedKey::Enter)),
        Some(Answer::RunHere)
    );
}

#[test]
fn a_long_or_disguised_directory_is_shortened_and_spelled_out() {
    let long = format!("/start/{}/end\u{202e}", "x".repeat(200));
    let content = DialogContent::rerun_directory(&moved(&long, false), Lang::EnUs);
    let Some(PreviewText::Lines(preview)) = content.preview else {
        panic!("the two directories");
    };
    let line = &preview.lines[0];
    assert!(line.chars().count() <= MAX_SHOWN_PATH_LEN + 10, "{line}");
    assert!(line.contains("/start/"), "{line}");
    assert!(line.ends_with("/end<U+202E>"), "{line}");
}
