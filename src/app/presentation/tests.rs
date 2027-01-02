use super::{Presentation, text_enlargement, toggle};
use crate::config::PresentationConfig;

#[test]
fn toggling_twice_leaves_the_mode() {
    let mut presentation = None;

    assert!(toggle(&mut presentation));
    assert!(presentation.is_some());
    assert!(!toggle(&mut presentation));
    assert!(presentation.is_none());
}

#[test]
fn the_text_is_enlarged_by_the_configured_percentage_while_on() {
    let config = PresentationConfig { text_size: 200 };
    let on = Presentation::default();

    assert_eq!(text_enlargement(Some(&on), config), 2.0);
    assert_eq!(text_enlargement(None, config), 1.0);
    assert_eq!(
        text_enlargement(Some(&on), PresentationConfig::default()),
        1.5
    );
    assert_eq!(
        text_enlargement(Some(&on), PresentationConfig { text_size: 100 }),
        1.0
    );
}
