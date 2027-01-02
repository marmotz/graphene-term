use super::*;

#[test]
fn the_last_choices_are_read_back_unified_and_with_noise_first() {
    let dir = std::env::temp_dir().join(format!("graphene-compare-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join(COMPARE_FILE);
    assert_eq!(CompareState::load(&file).view, ViewMode::Unified);
    assert!(!CompareState::load(&file).ignore_noise);
    let state = CompareState {
        view: ViewMode::SideBySide,
        ignore_noise: true,
    };
    state.save(&file).unwrap();
    assert_eq!(CompareState::load(&file), state);
    // A file written before the noise choice.
    std::fs::write(&file, r#"{"view":"side_by_side"}"#).unwrap();
    assert!(!CompareState::load(&file).ignore_noise);
    std::fs::write(&file, "nonsense").unwrap();
    assert_eq!(CompareState::load(&file).view, ViewMode::Unified);
    let _ = std::fs::remove_dir_all(&dir);
}
