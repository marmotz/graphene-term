use super::*;

#[test]
fn the_last_view_is_read_back_and_unified_comes_first() {
    let dir = std::env::temp_dir().join(format!("graphene-compare-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join(COMPARE_FILE);
    assert_eq!(CompareState::load(&file).view, ViewMode::Unified);
    let state = CompareState {
        view: ViewMode::SideBySide,
    };
    state.save(&file).unwrap();
    assert_eq!(CompareState::load(&file), state);
    std::fs::write(&file, "nonsense").unwrap();
    assert_eq!(CompareState::load(&file).view, ViewMode::Unified);
    let _ = std::fs::remove_dir_all(&dir);
}
