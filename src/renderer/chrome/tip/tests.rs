use super::*;

const AREA: Rect = Rect {
    x: 0.0,
    y: 30.0,
    width: 1000.0,
    height: 600.0,
};

const CHROME: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

const TITLE: UiMetrics = UiMetrics {
    line_height: 22.0,
    scale: 1.0,
};

/// Every character 7 px wide, 9 in the palette font.
fn measure(font: UiFont, text: &str) -> f32 {
    let per = if font == UiFont::Palette { 9.0 } else { 7.0 };
    text.chars().count() as f32 * per
}

fn content() -> TipContent {
    TipContent {
        badge: "Tip".to_owned(),
        title: "Split the pane in two".to_owned(),
        text: "Run two programs side by side: split the pane, then drag its bar to \
                   move it anywhere in the window."
            .to_owned(),
        rows: vec![
            TipRow {
                label: "Split right".to_owned(),
                note: None,
                keys: vec!["Ctrl".to_owned(), "Shift".to_owned(), "O".to_owned()],
            },
            TipRow {
                label: "Equalise the panes".to_owned(),
                note: Some("Palette".to_owned()),
                keys: vec!["Ctrl".to_owned(), "Shift".to_owned(), "P".to_owned()],
            },
        ],
        learn_more: "Learn more ›".to_owned(),
    }
}

fn layout(area: Rect) -> TipLayout {
    TipLayout::new(&content(), area, CHROME, TITLE, measure).unwrap()
}

fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn line_rect(line: &TextLine, height: f32) -> Rect {
    Rect {
        x: line.x,
        y: line.y,
        width: line.width,
        height,
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

#[test]
fn wrap_cuts_at_the_spaces() {
    let width = |text: &str| text.chars().count() as f32;
    assert_eq!(
        wrap("one two three four", 9.0, width),
        vec!["one two", "three", "four"]
    );
    assert_eq!(wrap("  ", 9.0, width), Vec::<String>::new());
    assert_eq!(
        wrap("unbreakable word", 5.0, width),
        vec!["unbreakable", "word"]
    );
}

#[test]
fn the_card_sits_in_the_bottom_right_corner_of_the_panes() {
    let tip = layout(AREA);
    assert_eq!(tip.rect.width, WIDTH);
    assert_eq!(tip.rect.x + tip.rect.width, AREA.x + AREA.width - MARGIN);
    assert_eq!(tip.rect.y + tip.rect.height, AREA.y + AREA.height - MARGIN);
    assert!(inside(tip.rect, AREA));
}

#[test]
fn the_card_follows_the_panes_beside_the_help_panel() {
    // The help panel takes the right of the window: the panes end before it.
    let panes = Rect {
        width: 560.0,
        ..AREA
    };
    let tip = layout(panes);
    assert!(inside(tip.rect, panes));
    assert_eq!(tip.rect.x + tip.rect.width, 560.0 - MARGIN);
}

#[test]
fn everything_is_inside_the_card_in_order_and_apart() {
    for width in [1000.0, 300.0, 252.0] {
        let tip = layout(Rect { width, ..AREA });
        let card = tip.rect;
        let line = CHROME.line_height;
        let mut shapes = vec![tip.badge, tip.close, tip.link];
        shapes.extend(tip.title.iter().map(|l| line_rect(l, TITLE.line_height)));
        shapes.extend(tip.text.iter().map(|l| line_rect(l, line)));
        for row in &tip.rows {
            shapes.extend(row.label.iter().map(|l| line_rect(l, line)));
            shapes.extend(row.note.iter().map(|n| line_rect(n, line)));
            shapes.extend(row.caps.iter().map(|c| c.rect));
        }
        for shape in &shapes {
            assert!(inside(*shape, card), "{width}: {shape:?} out of {card:?}");
        }
        // Top to bottom: label, title, text, line, rows, link.
        let bottom = |r: Rect| r.y + r.height;
        assert!(bottom(tip.badge) <= tip.title[0].y);
        let title_end = tip.title.last().unwrap().y + TITLE.line_height;
        assert!(title_end <= tip.text[0].y);
        let separator = tip.separator.unwrap();
        assert!(tip.text.last().unwrap().y + line <= separator.y);
        assert!(bottom(separator) <= tip.rows[0].caps[0].rect.y);
        let last_row = tip.rows.last().unwrap();
        assert!(bottom(last_row.caps[0].rect) <= tip.link_text.y);
        // Within a row, the label, the note and the caps do not overlap.
        for row in &tip.rows {
            let mut pieces: Vec<Rect> = row.label.iter().map(|l| line_rect(l, line)).collect();
            pieces.extend(row.note.iter().map(|n| line_rect(n, line)));
            pieces.extend(row.caps.iter().map(|c| c.rect));
            for (i, a) in pieces.iter().enumerate() {
                for b in &pieces[i + 1..] {
                    assert!(!overlap(*a, *b), "{width}: {a:?} over {b:?}");
                }
            }
            let last = row.caps.last().unwrap().rect;
            assert_eq!(last.x + last.width, card.x + card.width - PADDING);
        }
        // The close button stays clear of the label.
        assert!(!overlap(tip.badge, tip.close));
    }
}

#[test]
fn a_long_action_name_wraps_beside_its_caps() {
    let mut content = content();
    content.rows[0].label = "Send the typed input to every pane of the tab".to_owned();
    let tip = TipLayout::new(&content, AREA, CHROME, TITLE, measure).unwrap();
    let row = &tip.rows[0];
    assert!(row.label.len() > 1);
    let caps_left = row.caps[0].rect.x;
    assert!(row.label.iter().all(|l| l.x + l.width < caps_left));
    assert!(
        row.label
            .iter()
            .all(|l| measure(UiFont::Chrome, &l.text) <= l.width)
    );
    // The next row starts below the last line of the name.
    let last = row.label.last().unwrap();
    assert!(last.y + CHROME.line_height <= tip.rows[1].caps[0].rect.y);
}

#[test]
fn a_narrow_area_wraps_the_text_on_more_lines() {
    let wide = layout(AREA);
    let narrow = layout(Rect {
        width: 260.0,
        ..AREA
    });
    assert!(narrow.text.len() > wide.text.len());
    assert!(narrow.rect.height > wide.rect.height);
    assert_eq!(narrow.rect.width, 260.0 - 2.0 * MARGIN);
}

#[test]
fn no_card_in_a_too_small_area() {
    let thin = Rect {
        width: 200.0,
        ..AREA
    };
    assert!(TipLayout::new(&content(), thin, CHROME, TITLE, measure).is_none());
    let flat = Rect {
        height: 120.0,
        ..AREA
    };
    assert!(TipLayout::new(&content(), flat, CHROME, TITLE, measure).is_none());
}

#[test]
fn hits_find_the_close_button_the_link_and_the_card() {
    let tip = layout(AREA);
    let centre = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (x, y) = centre(tip.close);
    assert_eq!(tip.hit(x, y), Some(TipHit::Close));
    let (x, y) = centre(tip.link);
    assert_eq!(tip.hit(x, y), Some(TipHit::LearnMore));
    let (x, y) = centre(line_rect(&tip.text[0], CHROME.line_height));
    assert_eq!(tip.hit(x, y), Some(TipHit::Body));
    assert_eq!(tip.hit(tip.rect.x - 1.0, tip.rect.y), None);
}

#[test]
fn a_tip_without_shortcuts_has_no_line() {
    let content = TipContent {
        rows: Vec::new(),
        ..content()
    };
    let tip = TipLayout::new(&content, AREA, CHROME, TITLE, measure).unwrap();
    assert!(tip.separator.is_none());
    assert!(tip.rows.is_empty());
}

#[test]
fn layout_follows_the_scale_factor() {
    let chrome = UiMetrics {
        line_height: 36.0,
        scale: 2.0,
    };
    let title = UiMetrics {
        line_height: 44.0,
        scale: 2.0,
    };
    let area = Rect {
        width: 2000.0,
        height: 1200.0,
        ..AREA
    };
    let tip = TipLayout::new(&content(), area, chrome, title, |font, text| {
        2.0 * measure(font, text)
    })
    .unwrap();
    assert_eq!(tip.rect.width, 2.0 * WIDTH);
    assert_eq!(tip.rect.x + tip.rect.width, 2000.0 - 2.0 * MARGIN);
    assert_eq!(tip.close.width, 2.0 * CLOSE);
}
