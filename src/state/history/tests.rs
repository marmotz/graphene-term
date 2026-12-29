use super::*;

#[test]
fn the_history_has_its_own_folder_of_the_state_directory() {
    let expected = config::state_dir().map(|dir| dir.join("history"));

    assert_eq!(history_dir(), expected);
}
