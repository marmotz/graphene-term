use super::*;

#[test]
fn the_last_provider_is_read_back_and_nothing_from_a_missing_or_broken_file() {
    let dir = std::env::temp_dir().join(format!("graphene-assistant-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).expect("directory");
    let file = dir.join(ASSISTANT_FILE);
    assert_eq!(AssistantState::load(&file), AssistantState::default());
    let state = AssistantState {
        last_provider: Some("work".into()),
        last_model: Some("big".into()),
    };
    state.save(&file).expect("saved");
    assert_eq!(AssistantState::load(&file), state);
    std::fs::write(&file, "{").expect("written");
    assert_eq!(AssistantState::load(&file), AssistantState::default());
    let _ = std::fs::remove_dir_all(&dir);
}
