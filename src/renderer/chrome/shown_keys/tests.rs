use super::{CapLegend, ShownKeysLayout};
use crate::input::shown_keys::{KeyGroup, Legend, Symbol};
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::terminal::layout::Rect;

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

fn group(legends: &[&str], count: u32) -> KeyGroup {
    KeyGroup {
        legends: legends
            .iter()
            .map(|&text| Legend::Text(text.to_owned()))
            .collect(),
        count,
    }
}

fn layout(groups: &[KeyGroup], width: f32, height: f32) -> Option<ShownKeysLayout> {
    let area = Rect {
        x: 100.0,
        y: 50.0,
        width,
        height,
    };
    ShownKeysLayout::new(groups, area, METRICS, |text| {
        text.chars().count() as f32 * 10.0
    })
}

fn text(legend: &CapLegend) -> &str {
    match legend {
        CapLegend::Text(line) => &line.text,
        CapLegend::Symbol(_) => "symbol",
    }
}

#[test]
fn the_card_is_centred_at_the_bottom_of_the_panes() {
    let card = layout(&[group(&["Ctrl", "C"], 1), group(&["F1"], 1)], 800.0, 600.0).unwrap();

    assert_eq!(card.rect.x + card.rect.width / 2.0, 500.0);
    assert_eq!(card.rect.y + card.rect.height, 650.0 - 16.0);
    let texts: Vec<_> = card.caps.iter().map(|cap| text(&cap.legend)).collect();
    assert_eq!(texts, ["Ctrl", "C", "F1"]);
    let [ctrl, c, f1] = [0, 1, 2].map(|index| card.caps[index].rect);
    // The keys of a combination are closer than two presses.
    assert_eq!(ctrl.x + ctrl.width + 4.0, c.x);
    assert_eq!(c.x + c.width + 16.0, f1.x);
    assert_eq!(f1.x + f1.width + 10.0, card.rect.x + card.rect.width);
    assert!(card.counts.is_empty());
}

#[test]
fn a_key_is_as_wide_as_high_and_wider_for_a_long_name() {
    let mut symbol = group(&["PrintScreen"], 1);
    symbol.legends.push(Legend::Symbol(Symbol::Up));

    let card = layout(&[symbol], 800.0, 600.0).unwrap();

    assert_eq!(card.caps[0].rect.width, 134.0);
    assert_eq!(card.caps[1].rect.width, 40.0);
    assert_eq!(card.caps[1].rect.height, 40.0);
    assert_eq!(card.caps[1].legend, CapLegend::Symbol(Symbol::Up));
}

#[test]
fn a_repeated_press_is_counted_after_its_keys() {
    let card = layout(&[group(&["Ctrl", "C"], 3)], 800.0, 600.0).unwrap();

    let last = card.caps[1].rect;
    assert_eq!(card.counts.len(), 1);
    assert_eq!(card.counts[0].text, "×3");
    assert_eq!(card.counts[0].x, last.x + last.width + 4.0);
    assert_eq!(
        card.counts[0].x + card.counts[0].width + 10.0,
        card.rect.x + card.rect.width
    );
}

#[test]
fn a_narrow_area_keeps_the_latest_presses_whole() {
    let groups = [group(&["Ctrl", "Alt", "T"], 1), group(&["F1"], 1)];

    let card = layout(&groups, 200.0, 600.0).unwrap();

    assert_eq!(card.caps.len(), 1);
    assert_eq!(text(&card.caps[0].legend), "F1");
}

#[test]
fn no_card_without_a_key_or_without_room() {
    assert_eq!(layout(&[], 800.0, 600.0), None);
    assert_eq!(layout(&[group(&["F1"], 1)], 60.0, 600.0), None);
    assert_eq!(layout(&[group(&["F1"], 1)], 800.0, 40.0), None);
}
