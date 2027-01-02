use super::grid_size;
use crate::config::MAX_FONT_SIZE;
use crate::renderer::GridSize;

#[test]
fn the_grid_is_the_pane_size_at_the_scale_of_the_window() {
    assert_eq!(grid_size(14.0, 2.0, 1.0, 2.0), GridSize::new(32.0));
}

#[test]
fn the_enlargement_applies_over_the_zoom() {
    assert_eq!(grid_size(14.0, 2.0, 1.5, 1.0), GridSize::new(24.0));
    assert_eq!(grid_size(14.0, 2.0, 1.5, 2.0), GridSize::new(48.0));
}

#[test]
fn an_enlarged_size_stays_within_the_largest_font_size() {
    assert_eq!(
        grid_size(40.0, 0.0, 3.0, 2.0),
        GridSize::new(MAX_FONT_SIZE * 2.0)
    );
}
