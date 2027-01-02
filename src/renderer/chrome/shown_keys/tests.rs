use super::ShownKeysLayout;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::terminal::layout::Rect;

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

fn layout(labels: &[&str], width: f32, height: f32) -> Option<ShownKeysLayout> {
    let labels: Vec<String> = labels.iter().map(|&label| label.to_owned()).collect();
    let area = Rect {
        x: 100.0,
        y: 50.0,
        width,
        height,
    };
    ShownKeysLayout::new(&labels, area, METRICS, |text| {
        text.chars().count() as f32 * 10.0
    })
}

#[test]
fn the_card_is_centred_at_the_bottom_of_the_panes() {
    let card = layout(&["Ctrl+C", "Enter"], 800.0, 600.0).unwrap();

    assert_eq!(card.rect.x + card.rect.width / 2.0, 500.0);
    assert_eq!(card.rect.y + card.rect.height, 650.0 - 16.0);
    let texts: Vec<_> = card.caps.iter().map(|cap| cap.text.text.as_str()).collect();
    assert_eq!(texts, ["Ctrl+C", "Enter"]);
    let (first, second) = (card.caps[0].rect, card.caps[1].rect);
    assert_eq!(first.x + first.width + 8.0, second.x);
    assert_eq!(
        second.x + second.width + 10.0,
        card.rect.x + card.rect.width
    );
}

#[test]
fn a_narrow_area_keeps_the_latest_keys() {
    let card = layout(&["Ctrl+Shift+T", "Enter"], 200.0, 600.0).unwrap();

    assert_eq!(card.caps.len(), 1);
    assert_eq!(card.caps[0].text.text, "Enter");
}

#[test]
fn no_card_without_a_key_or_without_room() {
    assert_eq!(layout(&[], 800.0, 600.0), None);
    assert_eq!(layout(&["Enter"], 60.0, 600.0), None);
    assert_eq!(layout(&["Enter"], 800.0, 40.0), None);
}
