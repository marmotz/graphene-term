use winit::keyboard::SmolStr;

use super::*;

const PANES: [PaneId; 2] = [PaneId(1), PaneId(2)];

fn paste(text: &str) -> GuardRequest {
    GuardRequest::paste(text.to_owned(), PANES.to_vec())
}

fn press(request: &mut GuardRequest, key: NamedKey) -> Option<Answer> {
    request.key(&Key::Named(key))
}

#[test]
fn enter_cancels_when_the_dialog_opens() {
    let mut request = paste("ls\n");
    assert_eq!(request.focus, Answer::Cancel);
    assert_eq!(press(&mut request, NamedKey::Enter), Some(Answer::Cancel));
}

#[test]
fn tab_and_the_arrows_move_the_focus() {
    let mut request = paste("ls\n");
    for (key, focus) in [
        (NamedKey::Tab, Answer::Accept),
        (NamedKey::Tab, Answer::Cancel),
        (NamedKey::ArrowRight, Answer::Accept),
        (NamedKey::ArrowRight, Answer::Accept),
        (NamedKey::ArrowLeft, Answer::Cancel),
        (NamedKey::ArrowDown, Answer::Accept),
        (NamedKey::ArrowUp, Answer::Cancel),
    ] {
        assert_eq!(press(&mut request, key), None);
        assert_eq!(request.focus, focus, "{key:?}");
    }
    press(&mut request, NamedKey::Tab);
    assert_eq!(press(&mut request, NamedKey::Enter), Some(Answer::Accept));
}

#[test]
fn escape_cancels_whatever_has_the_focus_and_other_keys_answer_nothing() {
    let mut request = paste("ls\n");
    press(&mut request, NamedKey::Tab);
    assert_eq!(press(&mut request, NamedKey::Escape), Some(Answer::Cancel));
    assert_eq!(request.key(&Key::Character(SmolStr::new("y"))), None);
    assert_eq!(press(&mut request, NamedKey::Home), None);
    assert_eq!(request.focus, Answer::Accept);
}

#[test]
fn space_checks_dont_ask_again_which_only_an_allowed_paste_keeps() {
    let mut request = paste("ls\n");
    assert!(!request.stops_paste_questions(Answer::Accept));
    assert_eq!(press(&mut request, NamedKey::Space), None);
    assert!(request.dont_ask);
    assert!(request.stops_paste_questions(Answer::Accept));
    assert!(!request.stops_paste_questions(Answer::Cancel));
    press(&mut request, NamedKey::Space);
    assert!(!request.dont_ask);
}

#[test]
fn the_title_counts_the_lines_that_run() {
    for (text, title) in [
        ("ls\n", "Paste 1 line?"),
        ("ls\r", "Paste 1 line?"),
        ("cd /\r\nls", "Paste 2 lines?"),
        ("a\n\n", "Paste 2 lines?"),
    ] {
        assert_eq!(paste(text).title(Lang::EnUs), title, "{text:?}");
    }
    let request = paste("a\nb\n");
    assert_eq!(request.title(Lang::Fr), "Coller 2 lignes ?");
    assert_eq!(request.accept_label(Lang::EnUs), "Paste");
}

#[test]
fn the_preview_keeps_eight_lines_and_counts_the_others() {
    let text: String = (1..=11).map(|n| format!("line {n}\n")).collect();
    let request = paste(&text);
    assert_eq!(request.preview.lines.len(), 8);
    assert_eq!(request.preview.lines[7], "line 8");
    assert_eq!(request.preview.more, 3);
    assert_eq!(request.title(Lang::EnUs), "Paste 11 lines?");
}

#[test]
fn the_preview_shows_what_would_be_pasted() {
    let request = paste("\tmake\x1b[31m\x07\necho \u{202E}hi\n");
    assert_eq!(request.preview.lines, ["    make[31m", "echo <U+202E>hi"]);
}

#[test]
fn a_very_long_line_is_cut_in_the_preview() {
    let request = paste(&"x".repeat(10_000));
    assert_eq!(
        request.preview.lines[0].chars().count(),
        PREVIEW_COLUMNS + 1
    );
    assert!(request.preview.lines[0].ends_with('…'));
}

#[test]
fn a_request_is_abandoned_once_all_its_panes_are_gone() {
    let request = paste("ls\n");
    assert!(!request.abandoned(|id| id == PaneId(2)));
    assert!(request.abandoned(|_| false));
}

fn copy(text: &str) -> GuardRequest {
    GuardRequest::clipboard_write(text.to_owned(), PaneId(1))
}

#[test]
fn a_clipboard_write_asks_with_cancel_focused_and_no_box() {
    let mut request = copy("secret");
    assert_eq!(request.title(Lang::EnUs), "A program wants to copy");
    assert_eq!(request.accept_label(Lang::EnUs), "Copy");
    assert!(!request.offers_dont_ask());
    assert_eq!(press(&mut request, NamedKey::Space), None);
    assert!(!request.dont_ask);
    assert!(!request.stops_paste_questions(Answer::Accept));
    assert_eq!(press(&mut request, NamedKey::Enter), Some(Answer::Cancel));
}

#[test]
fn the_preview_of_a_copy_writes_out_what_reaches_the_clipboard() {
    let request = copy("\tmake\x1b[31m\x07\necho \u{202E}hi\x08\n");
    assert_eq!(
        request.preview.lines,
        ["    make<U+001B>[31m<U+0007>", "echo <U+202E>hi<U+0008>"]
    );
    assert_eq!(copy("").preview, Preview::default());
}

#[test]
fn a_clipboard_write_is_abandoned_once_its_pane_is_gone() {
    let request = copy("text");
    assert!(!request.abandoned(|id| id == PaneId(1)));
    assert!(request.abandoned(|id| id == PaneId(2)));
}

fn opening(addresses: &[&str]) -> GuardRequest {
    GuardRequest::open_links(addresses.iter().map(|&a| a.to_owned()).collect(), PaneId(1))
}

#[test]
fn opening_links_asks_with_cancel_focused_and_counts_the_addresses() {
    let mut request = opening(&["ssh://host"]);
    assert_eq!(request.title(Lang::EnUs), "Open this address?");
    assert_eq!(request.accept_label(Lang::EnUs), "Open");
    assert!(!request.offers_dont_ask());
    assert_eq!(press(&mut request, NamedKey::Enter), Some(Answer::Cancel));
    assert_eq!(
        opening(&["a:1", "b:2"]).title(Lang::EnUs),
        "Open these 2 addresses?"
    );
    assert!(!request.abandoned(|id| id == PaneId(1)));
    assert!(request.abandoned(|_| false));
}

#[test]
fn a_previewed_address_is_written_in_printable_ascii_and_opened_as_it_is() {
    let address = "ssh://h\u{0430}st/a b\u{202E}\x1b%41";
    let request = opening(&[address]);
    assert_eq!(
        request.preview.lines,
        ["ssh://h%D0%B0st/a%20b%E2%80%AE%1B%41"]
    );
    assert_eq!(
        request.action,
        GuardAction::OpenLinks {
            addresses: vec![address.to_owned()],
            pane: PaneId(1),
        }
    );
}

#[test]
fn an_address_is_folded_whole_while_it_fits() {
    let lines = fold_addresses(&["abcdefghij".to_owned(), "k:l".to_owned()], 4, 12);
    assert_eq!(lines, ["abcd", "efgh", "ij", "", "k:l"]);
}

#[test]
fn a_long_address_keeps_its_start_and_its_end() {
    let address = format!("start{}end", "x".repeat(1000));
    let lines = fold_addresses(std::slice::from_ref(&address), 10, ADDRESS_LINES);
    assert_eq!(lines.len(), ADDRESS_LINES);
    assert!(lines[0].starts_with("start"));
    assert!(lines[ADDRESS_LINES - 1].ends_with("end"));
    assert_eq!(lines.iter().filter(|line| *line == "…").count(), 1);
    // Too few lines for a line of its own: the cut is inside the only one.
    for limit in [1, 2] {
        let lines = fold_addresses(std::slice::from_ref(&address), 11, limit);
        assert_eq!(lines, ["start…xxend"], "{limit}");
    }
}
