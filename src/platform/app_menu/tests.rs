use super::quit_position;

fn menu(actions: &[Option<&str>]) -> Vec<Option<String>> {
    actions
        .iter()
        .map(|action| action.map(str::to_owned))
        .collect()
}

#[test]
fn finds_the_quit_entry_of_the_menu_of_winit() {
    let application = menu(&[
        Some("orderFrontStandardAboutPanel:"),
        None,
        None,
        Some("hide:"),
        Some("hideOtherApplications:"),
        Some("unhideAllApplications:"),
        None,
        Some("terminate:"),
    ]);

    assert_eq!(quit_position(&[application]), Some((0, 7)));
}

#[test]
fn finds_the_quit_entry_in_a_later_menu() {
    let menus = [menu(&[]), menu(&[Some("hide:"), Some("terminate:")])];

    assert_eq!(quit_position(&menus), Some((1, 1)));
}

#[test]
fn a_menu_without_a_quit_entry_is_left_alone() {
    assert_eq!(quit_position(&[menu(&[Some("hide:"), None])]), None);
    assert_eq!(quit_position(&[]), None);
}
