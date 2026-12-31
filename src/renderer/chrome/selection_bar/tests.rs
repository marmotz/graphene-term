use super::*;

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

/// Ten pixels per character.
fn measure(text: &str) -> f32 {
    10.0 * text.chars().count() as f32
}

fn view(exportable: bool) -> SelectionBarView {
    SelectionBarView {
        count: 3,
        label: "3 blocks selected".to_owned(),
        copy: "Copy".to_owned(),
        export: "Export".to_owned(),
        cancel: "Cancel".to_owned(),
        exportable,
    }
}

fn content(width: f32) -> Rect {
    Rect {
        x: 100.0,
        y: 50.0,
        width,
        height: 300.0,
    }
}

fn layout(width: f32, exportable: bool) -> Option<SelectionBarLayout> {
    SelectionBarLayout::new(
        PaneId(1),
        content(width),
        &view(exportable),
        METRICS,
        measure,
    )
}

fn count(layout: &SelectionBarLayout) -> Option<&str> {
    layout.count.as_ref().map(|(text, _)| text.as_str())
}

/// Each button is inside the bar, right of the one before it.
fn assert_buttons_fit(layout: &SelectionBarLayout) {
    let mut left = layout.rect.x;
    for button in &layout.buttons {
        assert!(button.rect.x >= left, "{button:?}");
        left = button.rect.x + button.rect.width;
        assert!(left <= layout.rect.x + layout.rect.width, "{button:?}");
        assert!(button.label_x + button.label_width <= left, "{button:?}");
    }
}

#[test]
fn the_bar_floats_at_the_bottom_center_of_the_pane() {
    let layout = layout(800.0, true).unwrap();
    assert_eq!(count(&layout), Some("3 blocks selected"));
    assert_eq!(layout.rect.y + layout.rect.height, 50.0 + 300.0 - MARGIN);
    assert_eq!(layout.rect.x + layout.rect.width / 2.0, 500.0);
    assert_buttons_fit(&layout);
    let hits: Vec<_> = layout.buttons.iter().map(|button| button.hit).collect();
    assert_eq!(
        hits,
        [
            SelectionBarHit::Copy,
            SelectionBarHit::Export,
            SelectionBarHit::Cancel
        ]
    );
}

#[test]
fn a_narrow_pane_shortens_the_count_then_drops_it_then_truncates_the_buttons() {
    let short = layout(320.0, true).unwrap();
    assert_eq!(count(&short), Some("3"));
    assert_buttons_fit(&short);

    let none = layout(270.0, true).unwrap();
    assert_eq!(count(&none), None);
    assert_buttons_fit(&none);

    let squeezed = layout(150.0, true).unwrap();
    assert_eq!(count(&squeezed), None);
    assert_eq!(squeezed.rect.width, 150.0 - 2.0 * MARGIN);
    assert_buttons_fit(&squeezed);
    assert!(squeezed.buttons[0].label_width < measure("Copy"));

    assert_eq!(layout(30.0, true), None);
}

#[test]
fn a_press_hits_a_button_the_bar_or_nothing() {
    let layout = layout(800.0, false).unwrap();
    let center = |index: usize| {
        let rect = layout.buttons[index].rect;
        layout.hit(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
    };
    assert_eq!(center(0), Some(SelectionBarHit::Copy));
    // Nothing to export: the greyed out button is the bar.
    assert_eq!(center(1), Some(SelectionBarHit::Bar));
    assert_eq!(center(2), Some(SelectionBarHit::Cancel));
    assert_eq!(
        layout.hit(layout.rect.x + 1.0, layout.rect.y + 1.0),
        Some(SelectionBarHit::Bar)
    );
    assert_eq!(layout.hit(layout.rect.x - 1.0, layout.rect.y), None);
    assert_eq!(layout.hit(layout.rect.x, layout.rect.y - 1.0), None);
}

#[test]
fn a_low_pane_keeps_the_bar_inside_its_content() {
    let content = Rect {
        height: 20.0,
        ..content(800.0)
    };
    let layout =
        SelectionBarLayout::new(PaneId(1), content, &view(true), METRICS, measure).unwrap();
    assert_eq!(layout.rect.y, content.y);
    assert_eq!(layout.rect.height, content.height);
    assert_eq!(layout.hit(layout.rect.x + 1.0, content.y + 21.0), None);
}
