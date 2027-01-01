use super::*;

fn box_in(directory: Option<&str>) -> WatchBox {
    WatchBox::new(
        PaneId(1),
        BlockId(2),
        directory.map(PathBuf::from),
        Some("/home/me".into()),
    )
}

fn press(watch: &mut WatchBox, key: NamedKey) -> Option<WatchOutcome> {
    watch.key(&Key::Named(key), None, ModifiersState::empty(), |path| {
        !path.ends_with("missing")
    })
}

fn type_text(watch: &mut WatchBox, text: &str) {
    watch.edit(|field| field.insert(text));
}

fn started(root: &str, patterns: &[&str]) -> Option<WatchOutcome> {
    Some(WatchOutcome::Start {
        pane: PaneId(1),
        block: BlockId(2),
        root: root.into(),
        patterns: patterns.iter().map(|&p| p.to_owned()).collect(),
    })
}

#[test]
fn enter_watches_the_directory_of_the_block() {
    let mut watch = box_in(Some("/work"));
    assert_eq!(watch.field(WatchField::Directory).text(), "/work");
    assert_eq!(press(&mut watch, NamedKey::Enter), started("/work", &[]));
}

#[test]
fn the_patterns_are_split_on_spaces() {
    let mut watch = box_in(Some("/work"));
    press(&mut watch, NamedKey::Tab);
    assert_eq!(watch.active(), WatchField::Patterns);
    type_text(&mut watch, " *.log  build/ ");
    assert_eq!(
        press(&mut watch, NamedKey::Enter),
        started("/work", &["*.log", "build/"])
    );
}

#[test]
fn a_typed_directory_replaces_the_offered_one() {
    // All selected at first.
    let mut watch = box_in(Some("/work"));
    type_text(&mut watch, "src");
    assert_eq!(
        press(&mut watch, NamedKey::Enter),
        started("/work/src", &[])
    );
    let mut watch = box_in(Some("/work"));
    type_text(&mut watch, "~/code");
    assert_eq!(
        press(&mut watch, NamedKey::Enter),
        started("/home/me/code", &[])
    );
}

#[test]
fn a_missing_directory_keeps_the_box_open() {
    for directory in [Some("/work/missing"), None] {
        let mut watch = box_in(directory);
        press(&mut watch, NamedKey::Tab);
        assert_eq!(press(&mut watch, NamedKey::Enter), None);
        assert!(watch.error().is_some());
        assert_eq!(watch.active(), WatchField::Directory);
        type_text(&mut watch, "x");
        assert!(watch.error().is_none(), "an edit clears the error");
    }
}

#[test]
fn an_invalid_pattern_keeps_the_box_open() {
    let mut watch = box_in(Some("/work"));
    press(&mut watch, NamedKey::Tab);
    type_text(&mut watch, "a{b");
    assert_eq!(press(&mut watch, NamedKey::Enter), None);
    assert!(watch.error().is_some());
    assert_eq!(watch.active(), WatchField::Patterns);
}

#[test]
fn escape_cancels_and_the_arrows_change_the_field() {
    let mut watch = box_in(Some("/work"));
    press(&mut watch, NamedKey::ArrowDown);
    assert_eq!(watch.active(), WatchField::Patterns);
    press(&mut watch, NamedKey::ArrowUp);
    assert_eq!(watch.active(), WatchField::Directory);
    assert_eq!(
        press(&mut watch, NamedKey::Escape),
        Some(WatchOutcome::Cancel)
    );
}

#[test]
fn a_click_gives_its_field_the_keyboard() {
    let mut watch = box_in(Some("/work"));
    watch.click(WatchField::Patterns, 0);
    assert_eq!(watch.active(), WatchField::Patterns);
}
