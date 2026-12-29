use super::*;
use crate::i18n::{self, Lang};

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
fn the_box_renaming_a_tab_is_headed_so() {
    let rename = NameBox::new(PaneId(0), "~/dev");
    assert_eq!(i18n::text(Lang::EnUs, &rename.heading()), "Rename the tab");
}
