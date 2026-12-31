use super::*;
use crate::i18n::{self, Lang};
use crate::theme::tab_color::NamedTabColor;
use alacritty_terminal::vte::ansi::Rgb;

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
    assert_eq!(i18n::text(Lang::EnUs, &rename.heading()), "Rename the tab");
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
    assert_eq!(i18n::text(Lang::EnUs, &save.heading()), "Save as layout");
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
    assert_eq!(i18n::text(Lang::EnUs, &name.heading()), "Name the bookmark");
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

#[test]
fn a_color_box_gives_the_typed_color() {
    let mut color = NameBox::tab_color(PaneId(4), None);
    assert_eq!(i18n::text(Lang::EnUs, &color.heading()), "Tab color");
    assert_eq!(color.placeholder(), "#rrggbb");
    typed(&mut color, "#aa3355");
    assert_eq!(
        named(&mut color, NamedKey::Enter),
        Some(NameOutcome::TabColor {
            pane: PaneId(4),
            color: Some(TabColor::Custom(Rgb {
                r: 0xaa,
                g: 0x33,
                b: 0x55
            })),
        })
    );
}

#[test]
fn a_color_box_starts_with_the_free_color_only_and_empty_means_default() {
    let custom = TabColor::Custom(Rgb { r: 1, g: 2, b: 3 });
    assert_eq!(
        NameBox::tab_color(PaneId(0), Some(custom)).field().text(),
        "#010203"
    );
    let red = TabColor::Named(NamedTabColor::Red);
    let mut color = NameBox::tab_color(PaneId(0), Some(red));
    assert_eq!(color.field().text(), "");
    assert_eq!(
        named(&mut color, NamedKey::Enter),
        Some(NameOutcome::TabColor {
            pane: PaneId(0),
            color: None
        })
    );
}

#[test]
fn a_color_box_stays_open_on_a_text_which_is_no_color() {
    let mut color = NameBox::tab_color(PaneId(0), None);
    let hint = |color: &NameBox| {
        let (msg, refused) = color.hint().expect("hint");
        (i18n::text(Lang::EnUs, &msg).to_string(), refused)
    };
    assert!(!hint(&color).1);
    typed(&mut color, "pink");
    assert_eq!(named(&mut color, NamedKey::Enter), None);
    let (text, refused) = hint(&color);
    assert!(refused && text.contains("six hexadecimal digits"), "{text}");
    // Editing clears the refusal.
    named(&mut color, NamedKey::Backspace);
    assert!(!hint(&color).1);
    assert!(NameBox::new(PaneId(0), "x").hint().is_none());
}

#[test]
fn a_group_box_waits_for_a_name() {
    let mut new = NameBox::new_group(PaneId(2));
    assert_eq!(named(&mut new, NamedKey::Enter), None);
    typed(&mut new, "api");
    assert_eq!(
        named(&mut new, NamedKey::Enter),
        Some(NameOutcome::NewGroup {
            pane: PaneId(2),
            name: "api".to_owned()
        })
    );

    let group = uuid::Uuid::from_u128(1);
    let mut rename = NameBox::group(group, "api");
    assert_eq!(rename.field().text(), "api");
    assert_eq!(
        named(&mut rename, NamedKey::Enter),
        Some(NameOutcome::RenameGroup {
            group,
            name: "api".to_owned()
        })
    );
}

#[test]
fn a_group_color_box_refuses_what_is_no_color() {
    let group = uuid::Uuid::from_u128(1);
    let mut color = NameBox::group_color(group, TabColor::Named(NamedTabColor::Red));
    assert_eq!(color.field().text(), "");
    assert_eq!(
        named(&mut color, NamedKey::Enter),
        Some(NameOutcome::Cancel)
    );
    typed(&mut color, "blue");
    assert_eq!(named(&mut color, NamedKey::Enter), None);
    assert!(color.hint().is_some_and(|(_, refused)| refused));
}
