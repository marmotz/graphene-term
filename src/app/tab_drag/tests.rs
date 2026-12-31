use super::*;

fn target(vertical: bool, cursor: (i32, i32)) -> Target {
    Target {
        id: 1,
        origin: (100, 50),
        bar: PublishedBar {
            area: [0, 0, 800, 30],
            gaps: vec![30.0, 230.0, 430.0],
            vertical,
        },
        cursor,
    }
}

#[test]
fn the_mark_stands_between_the_tabs_the_drop_falls_between() {
    assert_eq!(mark_area(&target(false, (40, 10))), [128, 50, 4, 30]);
    assert_eq!(mark_area(&target(false, (180, 10))), [328, 50, 4, 30]);
    assert_eq!(mark_area(&target(false, (790, 10))), [528, 50, 4, 30]);
    // On a side bar, the tabs are stacked.
    assert_eq!(mark_area(&target(true, (10, 180))), [100, 278, 800, 4]);
}
