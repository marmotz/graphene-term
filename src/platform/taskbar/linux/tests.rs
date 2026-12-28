use super::*;

fn shown(state: ProgressState, value: u8) -> Option<Shown> {
    Some(Shown { state, value })
}

#[test]
fn a_percentage_shows_its_fraction() {
    assert_eq!(
        progress_properties(shown(ProgressState::Normal, 0)),
        (0.0, true)
    );
    assert_eq!(
        progress_properties(shown(ProgressState::Normal, 25)),
        (0.25, true)
    );
    assert_eq!(
        progress_properties(shown(ProgressState::Normal, 100)),
        (1.0, true)
    );
}

#[test]
fn an_error_or_a_pause_shows_its_value() {
    assert_eq!(
        progress_properties(shown(ProgressState::Error, 60)),
        (0.6, true)
    );
    assert_eq!(
        progress_properties(shown(ProgressState::Paused, 30)),
        (0.3, true)
    );
}

#[test]
fn an_indeterminate_progress_or_none_hides_the_bar() {
    assert_eq!(
        progress_properties(shown(ProgressState::Indeterminate, 0)),
        (0.0, false)
    );
    assert_eq!(progress_properties(None), (0.0, false));
}

#[test]
fn the_update_targets_the_desktop_entry() {
    let (app, properties) = update_args(shown(ProgressState::Normal, 50));
    assert_eq!(app, "application://graphene.desktop");
    assert_eq!(properties.len(), 2);
    assert_eq!(properties["progress"], Variant::from(0.5));
    assert_eq!(properties["progress-visible"], Variant::from(true));
}

#[test]
fn the_update_leaves_the_badge_alone() {
    let (_, properties) = update_args(None);
    assert!(!properties.contains_key("count"));
    assert!(!properties.contains_key("count-visible"));
    assert!(!properties.contains_key("urgent"));
}
