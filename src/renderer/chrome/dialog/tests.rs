use super::*;

/// Every character 10 px wide.
fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

fn window(width: f32, height: f32) -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    }
}

fn confirm(target: Target, programs: &[&str]) -> ConfirmClose {
    ConfirmClose {
        target,
        programs: programs.iter().map(|&p| p.to_owned()).collect(),
        background: false,
        dont_ask: false,
    }
}

/// The dialog that offers to keep the window's programs in the background.
fn keep_dialog(programs: &[&str]) -> ConfirmClose {
    ConfirmClose {
        background: true,
        ..confirm(Target::Window, programs)
    }
}

#[test]
fn messages_for_one_program() {
    let dialog = confirm(Target::Pane(PaneId(1)), &["vim"]);
    assert_eq!(dialog.title(Lang::EnUs), "Close this pane?");
    assert_eq!(dialog.message(Lang::EnUs), "vim is still running");
    assert_eq!(dialog.title(Lang::Fr), "Fermer ce panneau ?");
    assert_eq!(
        dialog.message(Lang::Fr),
        "vim est toujours en cours d'exécution"
    );
}

#[test]
fn messages_for_several_programs() {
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
    let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
    let labels: Vec<_> = layout
        .buttons
        .iter()
        .map(|button| (button.label.to_string(), button.answer))
        .collect();
    assert_eq!(
        labels,
        [
            ("Cancel".to_owned(), Answer::Cancel),
            ("Restart".to_owned(), Answer::Stop)
        ]
    );
    assert!(layout.check.is_none());
}

#[test]
fn a_close_without_program_does_not_ask() {
    assert_eq!(ConfirmClose::request(Target::Window, [None, None]), None);
    assert_eq!(ConfirmClose::request(Target::Pane(PaneId(0)), []), None);
}

#[test]
fn a_close_asks_with_the_running_programs_in_order() {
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
fn a_pane_target_is_that_pane_while_it_is_open() {
    let mut workspace = workspace();
    let target = Target::Pane(PaneId(2));
    assert_eq!(target.panes(&workspace), [PaneId(2)]);
    workspace.close_pane(PaneId(2)).unwrap();
    assert!(target.panes(&workspace).is_empty());
}

#[test]
fn a_tab_target_is_its_panes_at_request_time() {
    let mut workspace = workspace();
    let target = Target::tab(&workspace, 0).unwrap();
    assert_eq!(target, Target::Tab(vec![PaneId(0), PaneId(2)]));
    assert_eq!(Target::tab(&workspace, 2), None);
    workspace.close_pane(PaneId(0)).unwrap();
    assert_eq!(target.panes(&workspace), [PaneId(2)]);
}

#[test]
fn the_window_target_is_every_pane() {
    let workspace = workspace();
    assert_eq!(
        Target::Window.panes(&workspace),
        [PaneId(0), PaneId(2), PaneId(1)]
    );
}

#[test]
fn enter_closes_and_escape_cancels() {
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
}

#[test]
fn the_keep_dialog_keeps_on_enter_and_toggles_its_box_on_space() {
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
fn the_keep_dialog_has_its_box_above_cancel_stop_and_keep() {
    let dialog = keep_dialog(&["vim"]);
    let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
    let answers: Vec<(Answer, &str, bool)> = layout
        .buttons
        .iter()
        .map(|b| (b.answer, b.label.as_str(), b.default))
        .collect();
    assert_eq!(
        answers,
        [
            (Answer::Cancel, "Cancel", false),
            (Answer::Stop, "Stop all", false),
            (Answer::Keep, "Keep in background", true),
        ]
    );
    // All three as wide as the widest label, a gap apart, the last at the edge.
    let widest = width("Keep in background") + 2.0 * BUTTON_PADDING;
    assert!(layout.buttons.iter().all(|b| b.rect.width == widest));
    let right = layout.rect.x + layout.rect.width - PADDING;
    assert_eq!(layout.buttons[2].rect.x + widest, right);
    assert_eq!(
        layout.buttons[1].rect.x + widest + GAP,
        layout.buttons[2].rect.x
    );
    // The box is wide enough for the three buttons.
    assert_eq!(layout.rect.width, 3.0 * widest + 2.0 * GAP + 2.0 * PADDING);

    let check = layout.check.as_ref().expect("the box is offered");
    assert_eq!(check.label, "Don't ask again");
    assert!(!check.checked);
    // Aligned with the text, below the message, above the buttons.
    assert_eq!(check.square.x, layout.text_x);
    assert_eq!(check.square.width, METRICS.line_height);
    assert_eq!(
        check.square.y,
        layout.message_y + METRICS.line_height + 2.0 * GAP
    );
    assert_eq!(check.label_y, check.square.y);
    assert_eq!(check.label_x, check.square.x + check.square.width + GAP);
    let buttons_top = layout.buttons[0].rect.y;
    assert_eq!(
        check.square.y + check.square.height + 2.0 * GAP,
        buttons_top
    );
    assert_eq!(
        layout.rect.y + layout.rect.height - PADDING,
        buttons_top + layout.buttons[0].rect.height
    );
    // Without the box, the dialog has no such row.
    let plain = DialogLayout::new(
        &confirm(Target::Window, &["vim"]),
        Lang::EnUs,
        window(1000.0, 600.0),
        METRICS,
        width,
    );
    assert_eq!(plain.check, None);
    assert_eq!(
        layout.rect.height - plain.rect.height,
        METRICS.line_height + 2.0 * GAP
    );
}

#[test]
fn the_keep_dialog_box_is_hit_by_its_square_and_its_label() {
    let mut dialog = keep_dialog(&["vim"]);
    dialog.dont_ask = true;
    let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
    let check = layout.check.as_ref().unwrap();
    assert!(check.checked);
    let middle = check.square.y + check.square.height / 2.0;
    assert_eq!(
        layout.hit(check.square.x + 1.0, middle),
        Some(DialogHit::DontAsk)
    );
    assert_eq!(
        layout.hit(check.label_x + width(&check.label) - 1.0, middle),
        Some(DialogHit::DontAsk)
    );
    assert_eq!(
        layout.hit(check.label_x + width(&check.label) + 1.0, middle),
        Some(DialogHit::Box)
    );
    let keep = &layout.buttons[2].rect;
    assert_eq!(
        layout.hit(keep.x + 1.0, keep.y + 1.0),
        Some(DialogHit::Button(Answer::Keep))
    );
}

#[test]
fn the_box_is_centered_with_cancel_then_close_on_the_right() {
    let dialog = confirm(Target::Pane(PaneId(0)), &["vim"]);
    let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
    assert_eq!(layout.rect.width, MIN_WIDTH);
    assert_eq!(layout.rect.x, 340.0);
    assert_eq!(
        layout.rect.y,
        ((600.0 - layout.rect.height) / 2.0_f32).round()
    );
    let [cancel, close] = layout.buttons.as_slice() else {
        panic!("two buttons");
    };
    assert_eq!(
        (cancel.answer, cancel.label.as_str()),
        (Answer::Cancel, "Cancel")
    );
    assert_eq!(
        (close.answer, close.label.as_str()),
        (Answer::Stop, "Close")
    );
    assert!(close.default && !cancel.default);
    assert_eq!(close.rect.x + close.rect.width, 340.0 + MIN_WIDTH - PADDING);
    assert!(cancel.rect.x + cancel.rect.width < close.rect.x);
    // Labels are centered: "Cancel" is the widest, "Close" sits 5 px in.
    assert_eq!(cancel.label_x, cancel.rect.x + BUTTON_PADDING);
    assert_eq!(close.label_x, close.rect.x + BUTTON_PADDING + 5.0);
    assert!(
        layout
            .rect
            .contains(close.rect.x, close.rect.y + close.rect.height - 1.0)
    );
}

#[test]
fn the_box_grows_with_its_text_up_to_the_window() {
    let programs: Vec<String> = (0..10).map(|i| format!("program{i}")).collect();
    let names: Vec<&str> = programs.iter().map(String::as_str).collect();
    let dialog = confirm(Target::Window, &names);
    let wide = DialogLayout::new(&dialog, Lang::EnUs, window(2000.0, 600.0), METRICS, width);
    let message = width(&dialog.message(Lang::EnUs));
    assert_eq!(wide.rect.width, message + 2.0 * PADDING);
    assert_eq!(wide.text_width, message);
    let narrow = DialogLayout::new(&dialog, Lang::EnUs, window(500.0, 600.0), METRICS, width);
    assert_eq!(narrow.rect.width, 500.0 - 2.0 * MARGIN);
    assert_eq!(narrow.rect.x, MARGIN);
}

#[test]
fn hits_find_the_buttons_and_the_box() {
    let dialog = confirm(Target::Pane(PaneId(0)), &["vim"]);
    let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
    let center = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (x, y) = center(layout.buttons[0].rect);
    assert_eq!(layout.hit(x, y), Some(DialogHit::Button(Answer::Cancel)));
    let (x, y) = center(layout.buttons[1].rect);
    assert_eq!(layout.hit(x, y), Some(DialogHit::Button(Answer::Stop)));
    assert_eq!(
        layout.hit(layout.text_x, layout.title_y),
        Some(DialogHit::Box)
    );
    assert_eq!(layout.hit(0.0, 0.0), None);
}

#[test]
fn the_ssh_dialog_keeps_cached_on_enter_and_cancels_on_escape() {
    let key = |named| SshModeRequest::key(&Key::Named(named));
    assert_eq!(key(NamedKey::Enter), Some(Answer::Ssh(SshMode::Cache)));
    assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
    assert_eq!(key(NamedKey::Space), None);
}

#[test]
fn the_ssh_dialog_names_the_host_and_offers_three_modes() {
    let request = SshModeRequest {
        pane: PaneId(0),
        id: 7,
        host: "deploy@prod".to_owned(),
        from: None,
    };
    let layout = DialogLayout::ssh(&request, Lang::EnUs, window(1400.0, 600.0), METRICS, width);
    assert_eq!(layout.title, "Shell integration on deploy@prod");
    assert!(layout.secondary_message);
    assert!(layout.check.is_none());
    let buttons: Vec<(Answer, &str, bool)> = layout
        .buttons
        .iter()
        .map(|b| (b.answer, b.label.as_str(), b.default))
        .collect();
    assert_eq!(
        buttons,
        [
            (Answer::Ssh(SshMode::Off), "Disable", false),
            (Answer::Ssh(SshMode::Ephemeral), "Leave no trace", false),
            (Answer::Ssh(SshMode::Cache), "Keep cached", true),
        ]
    );
}

#[test]
fn replacing_a_layout_offers_cancel_and_replace() {
    let key = |named| ReplaceLayout::key(&Key::Named(named));
    assert_eq!(key(NamedKey::Enter), Some(Answer::Replace));
    assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
    assert_eq!(key(NamedKey::Space), None);

    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let layout = DialogLayout::replace_layout(
        "dev",
        Lang::EnUs,
        Rect::from_size(1000, 600),
        metrics,
        |text| text.chars().count() as f32 * 8.0,
    );
    let buttons: Vec<_> = layout
        .buttons
        .iter()
        .map(|button| (button.answer, button.default))
        .collect();
    assert_eq!(buttons, [(Answer::Cancel, false), (Answer::Replace, true)]);
    assert!(layout.title.to_string().contains("dev"));
}

const MONO: UiMetrics = UiMetrics {
    line_height: 16.0,
    scale: 1.0,
};

fn guard_layout(request: &GuardRequest, window_width: f32, window_height: f32) -> DialogLayout {
    DialogLayout::guard(
        request,
        Lang::EnUs,
        window(window_width, window_height),
        METRICS,
        MONO,
        |_, text| width(text),
    )
}

fn pasted(text: &str) -> GuardRequest {
    GuardRequest::paste(text.to_owned(), vec![PaneId(1)])
}

/// Whether `inner` lies inside `outer`.
fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

#[test]
fn a_paste_dialog_frames_its_preview_between_the_message_and_the_box() {
    let layout = guard_layout(&pasted("cd /tmp\nls\n"), 1000.0, 600.0);
    let preview = layout.preview.as_ref().expect("a preview");
    let lines: Vec<_> = preview
        .lines
        .iter()
        .map(|(line, _)| line.as_str())
        .collect();
    assert_eq!(lines, ["cd /tmp", "ls"]);
    assert_eq!(preview.more, None);
    assert!(inside(preview.rect, layout.rect));
    assert!(preview.rect.y >= layout.message_y + METRICS.line_height);
    assert_eq!(preview.lines[1].1 - preview.lines[0].1, MONO.line_height);
    assert!(preview.lines[1].1 + MONO.line_height <= preview.rect.y + preview.rect.height);
    let check = layout.check.as_ref().expect("Don't ask again");
    assert!(check.square.y >= preview.rect.y + preview.rect.height);
    for button in &layout.buttons {
        assert!(button.rect.y >= check.square.y + check.square.height);
        assert!(inside(button.rect, layout.rect));
    }
}

#[test]
fn a_paste_dialog_highlights_the_focused_button() {
    let mut request = pasted("ls\n");
    let highlighted = |request: &GuardRequest| -> Vec<(String, Answer, bool)> {
        guard_layout(request, 1000.0, 600.0)
            .buttons
            .iter()
            .map(|b| (b.label.to_string(), b.answer, b.default))
            .collect()
    };
    assert_eq!(
        highlighted(&request),
        [
            ("Cancel".to_owned(), Answer::Cancel, true),
            ("Paste".to_owned(), Answer::Accept, false)
        ]
    );
    request.key(&Key::Named(NamedKey::Tab));
    assert!(highlighted(&request)[1].2);
}

#[test]
fn a_long_paste_counts_the_lines_left_out_under_the_preview() {
    let text = "ls\n".repeat(20);
    let layout = guard_layout(&pasted(&text), 1000.0, 600.0);
    let preview = layout.preview.expect("a preview");
    assert_eq!(preview.lines.len(), 8);
    let (notice, y) = preview.more.expect("a notice");
    assert_eq!(notice.to_string(), "+ 12 lines");
    assert!(y >= preview.lines[7].1 + MONO.line_height);
    assert!(y + METRICS.line_height <= preview.rect.y + preview.rect.height);
}

#[test]
fn a_short_window_shows_fewer_lines_and_counts_the_others() {
    let text = "ls\n".repeat(8);
    let layout = guard_layout(&pasted(&text), 1000.0, 300.0);
    assert!(layout.rect.y >= 0.0 && layout.rect.height <= 300.0);
    let preview = layout.preview.expect("a preview");
    assert!(preview.lines.len() < 8);
    let (notice, _) = preview.more.expect("a notice");
    assert_eq!(
        notice.to_string(),
        format!("+ {} lines", 8 - preview.lines.len())
    );
    // Too short for any line: the dialog still asks.
    let tiny = guard_layout(&pasted(&text), 1000.0, 120.0);
    assert!(tiny.preview.is_none());
    assert_eq!(tiny.buttons.len(), 2);
}

#[test]
fn a_wide_preview_widens_the_dialog_up_to_the_window() {
    let request = pasted(&format!("{}\n", "x".repeat(60)));
    let wide = guard_layout(&request, 1000.0, 600.0);
    let preview = wide.preview.as_ref().expect("a preview");
    assert!(preview.text_width >= 600.0);
    let narrow = guard_layout(&request, 400.0, 600.0);
    let preview = narrow.preview.as_ref().expect("a preview");
    assert!(inside(narrow.rect, window(400.0, 600.0)));
    assert!(inside(preview.rect, narrow.rect));
    assert!(preview.text_width < 600.0);
}

#[test]
fn a_clipboard_write_dialog_shows_its_text_and_no_box() {
    let request = GuardRequest::clipboard_write("secret".to_owned(), PaneId(1));
    let layout = guard_layout(&request, 1000.0, 600.0);
    assert!(layout.check.is_none());
    let preview = layout.preview.as_ref().expect("a preview");
    assert_eq!(preview.lines.len(), 1);
    assert!(inside(preview.rect, layout.rect));
    let buttons: Vec<_> = layout
        .buttons
        .iter()
        .map(|b| (b.label.to_string(), b.answer, b.default))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Cancel".to_owned(), Answer::Cancel, true),
            ("Copy".to_owned(), Answer::Accept, false),
        ]
    );
}

fn opening(address: &str) -> GuardRequest {
    GuardRequest::open_links(vec![address.to_owned()], PaneId(1))
}

fn preview_lines(layout: &DialogLayout) -> Vec<&str> {
    let preview = layout.preview.as_ref().expect("a preview");
    preview
        .lines
        .iter()
        .map(|(line, _)| line.as_str())
        .collect()
}

#[test]
fn a_link_dialog_folds_its_address_within_the_window() {
    let address = format!("ssh://{}/end", "h".repeat(150));
    for window_width in [1000.0, 400.0] {
        let layout = guard_layout(&opening(&address), window_width, 600.0);
        assert!(layout.check.is_none());
        assert!(inside(layout.rect, window(window_width, 600.0)));
        let lines = preview_lines(&layout);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), address);
        let text_width = layout.preview.as_ref().map(|p| p.text_width);
        assert!(lines.iter().all(|line| Some(width(line)) <= text_width));
    }
}

#[test]
fn a_short_window_cuts_the_middle_of_an_address_not_its_end() {
    let address = format!("ssh://{}/end", "h".repeat(2000));
    let layout = guard_layout(&opening(&address), 1000.0, 300.0);
    assert!(layout.rect.height <= 300.0);
    let lines = preview_lines(&layout);
    assert!(lines.len() < 12);
    assert!(lines[0].starts_with("ssh://"));
    assert!(lines.last().is_some_and(|line| line.ends_with("/end")));
    assert!(lines.contains(&"…"));
    assert!(layout.preview.as_ref().is_some_and(|p| p.more.is_none()));
}

#[test]
fn a_message_of_a_fractional_width_is_never_cut() {
    // Rounding the box to the nearest pixel could leave less room than the message.
    let request = pasted("cd /tmp\nls\n");
    let message = request.message(Lang::EnUs);
    let measured = 500.2;
    let layout = DialogLayout::guard(
        &request,
        Lang::EnUs,
        window(1000.0, 600.0),
        METRICS,
        MONO,
        |_, text| {
            if text == &*message {
                measured
            } else {
                width(text)
            }
        },
    );
    assert!(layout.text_width >= measured);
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
fn the_ssh_dialog_says_which_host_asks_on_a_line_under_the_title() {
    let layout = |from| {
        let request = ssh_from(from);
        DialogLayout::ssh(&request, Lang::EnUs, window(1400.0, 600.0), METRICS, width)
    };
    let local = layout(None);
    assert_eq!(local.origin, None);
    let remote = layout(Some("me@prod"));
    assert_eq!(remote.origin.as_deref(), Some("Requested from me@prod"));
    // Its own row: the rest moves down by a line and a gap.
    let row = METRICS.line_height + GAP;
    assert_eq!(remote.origin_y, remote.title_y + row);
    assert_eq!(remote.message_y, remote.origin_y + row);
    assert_eq!(remote.rect.height, local.rect.height + row);
    let buttons = remote.buttons[0].rect;
    assert!(remote.message_y + METRICS.line_height < buttons.y);
    assert!(buttons.y + buttons.height <= remote.rect.y + remote.rect.height - PADDING);
}

#[test]
fn a_long_host_keeps_its_two_ends_in_the_ssh_dialog() {
    let from = format!("me@{}.example.org", "a".repeat(600));
    let request = ssh_from(Some(&from));
    let layout = DialogLayout::ssh(&request, Lang::EnUs, window(1400.0, 600.0), METRICS, width);
    let origin = layout.origin.expect("the origin is named");
    let shown = origin.strip_prefix("Requested from ").expect("the host");
    assert_eq!(shown.chars().count(), MAX_SHOWN_HOST_LEN);
    assert!(shown.starts_with("me@aaa"), "{shown}");
    assert!(shown.ends_with("a.example.org"), "{shown}");
    assert!(shown.contains(ELLIPSIS), "{shown}");
    assert!(layout.rect.width < 1400.0 - 2.0 * MARGIN);
}
