use super::*;

fn target(vertical: bool, cursor: (i32, i32)) -> Target {
    Target {
        id: 1,
        origin: (100, 50),
        bar: PublishedBar {
            area: [0, 0, 800, 30],
            start: 30.0,
            step: 200.0,
            count: 2,
            vertical,
        },
        cursor,
    }
}

#[test]
fn the_mark_stands_between_the_tabs_the_drop_falls_between() {
    assert_eq!(mark_area(target(false, (40, 10))), [128, 50, 4, 30]);
    assert_eq!(mark_area(target(false, (180, 10))), [328, 50, 4, 30]);
    assert_eq!(mark_area(target(false, (790, 10))), [528, 50, 4, 30]);
}

#[test]
fn the_mark_of_a_side_bar_lies_between_the_stacked_tabs() {
    assert_eq!(mark_area(target(true, (10, 180))), [100, 278, 800, 4]);
}
