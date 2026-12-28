use super::*;

fn typed(rename: &mut NameBox, text: &str) -> Option<NameOutcome> {
    rename.key(
        &Key::Character(text.into()),
        Some(text),
        ModifiersState::empty(),
    )
}

fn named(rename: &mut NameBox, key: NamedKey) -> Option<NameOutcome> {
    rename.key(&Key::Named(key), None, ModifiersState::empty())
}

#[test]
fn enter_renames_with_the_trimmed_text() {
    let mut rename = NameBox::new(PaneId(2), "~/dev");
    assert_eq!(typed(&mut rename, " build"), None);
    assert_eq!(typed(&mut rename, " "), None);
    assert_eq!(
        named(&mut rename, NamedKey::Enter),
        Some(NameOutcome::Rename {
            pane: PaneId(2),
            title: "build".to_owned()
        })
    );
}

#[test]
fn an_emptied_field_renames_to_nothing() {
    let mut rename = NameBox::new(PaneId(0), "~/dev");
    assert_eq!(named(&mut rename, NamedKey::Backspace), None);
    assert_eq!(
        named(&mut rename, NamedKey::Enter),
        Some(NameOutcome::Rename {
            pane: PaneId(0),
            title: String::new()
        })
    );
}

#[test]
fn a_layout_box_gives_the_name_under_its_own_heading() {
    let mut save = NameBox::save_layout();
    typed(&mut save, " dev ");
    assert_eq!(
        layout(&save, Rect::from_size(1000, 600)).heading,
        "Save as layout"
    );
    assert_eq!(
        named(&mut save, NamedKey::Enter),
        Some(NameOutcome::SaveLayout {
            name: "dev".to_owned()
        })
    );
}

#[test]
fn a_bookmark_box_names_its_block_under_its_own_heading() {
    let mut name = NameBox::bookmark(PaneId(3), BlockId(7), "build");
    assert_eq!(name.field().text(), "build");
    assert_eq!(name.field().selection(), Some(0..5));
    assert_eq!(
        layout(&name, Rect::from_size(1000, 600)).heading,
        "Name the bookmark"
    );
    typed(&mut name, " ok ");
    assert_eq!(
        named(&mut name, NamedKey::Enter),
        Some(NameOutcome::NameBookmark {
            pane: PaneId(3),
            block: BlockId(7),
            name: "ok".to_owned()
        })
    );
}

#[test]
fn escape_cancels() {
    let mut rename = NameBox::new(PaneId(0), "~/dev");
    typed(&mut rename, "x");
    assert_eq!(
        named(&mut rename, NamedKey::Escape),
        Some(NameOutcome::Cancel)
    );
}

fn layout(rename: &NameBox, window: Rect) -> NameBoxLayout {
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    NameBoxLayout::new(rename, Lang::EnUs, window, metrics, |t| {
        t.chars().count() as f32 * 8.0
    })
}

#[test]
fn layout_is_centered_like_the_palette_with_a_heading() {
    let rename = NameBox::new(PaneId(0), "~/dev");
    let layout = layout(&rename, Rect::from_size(1000, 600));
    assert_eq!(layout.rect.width, 600.0);
    assert_eq!(layout.rect.x, 200.0);
    assert_eq!(layout.rect.y, 90.0);
    assert_eq!(layout.heading, "Rename the tab");
    assert!(layout.heading_y < layout.input.y);
    assert_eq!(layout.input_text, "~/dev");
    // The prefilled text is selected and the caret sits after it.
    let selection = layout.selection.unwrap();
    assert_eq!(selection.x, layout.text_x);
    assert_eq!(selection.width, 40.0);
    assert_eq!(layout.caret.x, layout.text_x + 40.0);
    assert!(layout.rect.contains(layout.input.x, layout.input.y));
    assert!(layout.contains(250.0, 100.0));
    assert!(!layout.contains(10.0, 10.0));
}

#[test]
fn layout_drops_the_selection_once_edited() {
    let mut rename = NameBox::new(PaneId(0), "~/dev");
    typed(&mut rename, "ab");
    let layout = layout(&rename, Rect::from_size(300, 600));
    assert_eq!(layout.selection, None);
    assert_eq!(layout.input_text, "ab");
    // A narrow window keeps the margins.
    assert_eq!(layout.rect.width, 268.0);
}

#[test]
fn layout_places_the_caret_and_a_partial_selection() {
    let mut rename = NameBox::new(PaneId(0), "hello");
    named(&mut rename, NamedKey::End);
    for _ in 0..2 {
        rename.key(
            &Key::Named(NamedKey::ArrowLeft),
            None,
            ModifiersState::SHIFT,
        );
    }
    let layout = layout(&rename, Rect::from_size(1000, 600));
    assert_eq!(layout.caret.x, layout.text_x + 24.0);
    let selection = layout.selection.unwrap();
    assert_eq!(selection.x, layout.text_x + 24.0);
    assert_eq!(selection.width, 16.0);
}

#[test]
fn a_click_in_the_field_gives_the_offset_of_the_scrolled_text() {
    let mut rename = NameBox::save_layout();
    typed(&mut rename, &"x".repeat(100));
    let layout = layout(&rename, Rect::from_size(300, 600));
    let measure = |text: &str| text.chars().count() as f32 * 8.0;
    let y = layout.input.y + 1.0;
    let start = 100 - layout.input_text.len();
    assert_eq!(
        layout.caret_at(layout.text_x + 16.0, y, measure),
        Some(start + 2)
    );
    assert_eq!(layout.caret_at(layout.input.x, y, measure), Some(start));
    assert_eq!(
        layout.caret_at(layout.text_x, layout.heading_y, measure),
        None
    );
}

#[test]
fn layout_scrolls_a_long_text_to_keep_the_caret_in_the_field() {
    let mut rename = NameBox::save_layout();
    typed(&mut rename, &"x".repeat(100));
    let end = layout(&rename, Rect::from_size(300, 600));
    assert!(end.input_text.len() < 100);
    assert!(end.caret.x <= end.text_x + end.text_width);
    named(&mut rename, NamedKey::Home);
    let start = layout(&rename, Rect::from_size(300, 600));
    assert_eq!(start.input_text.len(), 100);
    assert_eq!(start.caret.x, start.text_x);
}
