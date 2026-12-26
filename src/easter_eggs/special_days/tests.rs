use super::*;

#[test]
fn special_days_have_their_decoration() {
    assert_eq!(decoration(1, 1), Some(Decoration::Prefix("🎉")));
    assert_eq!(decoration(2, 14), Some(Decoration::Prefix("❤️")));
    assert_eq!(decoration(3, 14), Some(Decoration::Prefix("π")));
    assert_eq!(
        decoration(5, 4),
        Some(Decoration::Suffix("May the fourth..."))
    );
    assert_eq!(decoration(10, 31), Some(Decoration::Prefix("🎃")));
}

#[test]
fn the_whole_of_december_is_decorated() {
    for day in 1..=31 {
        assert_eq!(decoration(12, day), Some(Decoration::Prefix("🎄")));
    }
    assert_eq!(decoration(11, 30), None);
    assert_eq!(decoration(1, 2), None);
}

#[test]
fn an_ordinary_day_has_no_decoration() {
    assert_eq!(decoration(6, 15), None);
    assert_eq!(decoration(4, 5), None);
}

#[test]
fn a_prefix_goes_before_the_title() {
    assert_eq!(titled(Some(&Decoration::Prefix("🎄")), "vim"), "🎄 vim");
}

#[test]
fn a_suffix_goes_after_the_title() {
    assert_eq!(
        titled(Some(&Decoration::Suffix("May the fourth...")), "vim"),
        "vim - May the fourth..."
    );
}

#[test]
fn no_decoration_keeps_the_title() {
    assert_eq!(titled(None, "vim"), "vim");
}

#[test]
fn the_local_date_and_next_midnight_are_known() {
    let (month, day) = local_today().expect("local date");
    assert!((1..=12).contains(&month));
    assert!((1..=31).contains(&day));
    let left = until_midnight().expect("next midnight");
    assert!(left > Duration::ZERO && left <= Duration::from_secs(25 * 3600));
}
