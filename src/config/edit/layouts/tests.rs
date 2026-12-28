use super::*;
use crate::config::KEYBINDINGS_FILE;
use crate::workspace::tree::Axis;

fn temporary(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-edit-layouts-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    dir
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn load(dir: &Path, name: &str) -> LayoutFile {
    let (layout, errors) = layouts::load(dir, name, None).unwrap();
    assert_eq!(errors, []);
    layout
}

fn cwd(path: &str) -> LayoutNode {
    LayoutNode::Pane(LeafSpec {
        cwd: Some(path.into()),
        ..LeafSpec::default()
    })
}

#[test]
fn panes_are_split_removed_focused_and_resized() {
    let mut node = cwd("/a");
    split(&mut node, 0, Axis::Horizontal);
    split(&mut node, 1, Axis::Vertical);
    assert_eq!(leaves(&node).len(), 3);
    leaf_mut(&mut node, 2).unwrap().cwd = Some("/c".into());
    set_focus(&mut node, Some(2));
    set_focus(&mut node, Some(1));
    let focused: Vec<bool> = leaves(&node).iter().map(|leaf| leaf.focus).collect();
    assert_eq!(focused, [false, true, false]);
    set_ratio(&mut node, &[], 0.25);
    assert!(matches!(node, LayoutNode::Split { ratio: 0.25, .. }));
    remove_pane(&mut node, 1);
    remove_pane(&mut node, 0);
    assert_eq!(node, cwd("/c"));
    // The last pane stays.
    remove_pane(&mut node, 0);
    assert_eq!(node, cwd("/c"));
}

#[test]
fn tabs_are_added_moved_removed_and_one_is_shown() {
    let mut draft = LayoutDraft::new(LayoutFile {
        tabs: vec![LayoutTab::default()],
    });
    assert_eq!(draft.add_tab(), 1);
    assert_eq!(draft.move_tab(1, true), 0);
    assert_eq!(draft.sources, [None, Some(0)]);
    assert_eq!(draft.move_tab(0, true), 0);
    draft.set_active(1);
    assert!(draft.layout.tabs[1].active && !draft.layout.tabs[0].active);
    draft.remove_tab(0);
    draft.remove_tab(0);
    assert_eq!(draft.sources, [Some(0)]);
}

#[test]
fn a_layout_is_created_written_with_its_comments_and_never_overwritten() {
    let dir = temporary("write");
    LayoutOp::Create("dev".to_owned()).write(&dir).unwrap();
    assert_eq!(load(&dir, "dev").tabs.len(), 1);
    assert!(LayoutOp::Create("dev".to_owned()).write(&dir).is_err());
    std::fs::write(
        dir.join("layouts/dev.toml"),
        "# head\n[[tab]]\n# the api\ntitle = \"api\" # main\n[tab.pane]\ncwd = \"/a\"\n\n\
             # notes\n[[tab]]\ntitle = \"notes\"\n[tab.pane]\n# end\n",
    )
    .unwrap();
    let mut draft = LayoutDraft::new(load(&dir, "dev"));
    draft.move_tab(1, true);
    split(&mut draft.layout.tabs[1].tree, 0, Axis::Vertical);
    LayoutOp::Write {
        name: "dev".to_owned(),
        draft: draft.clone(),
    }
    .write(&dir)
    .unwrap();
    let text = read(&dir, "layouts/dev.toml");
    for comment in ["# the api", "# main", "# notes", "# end"] {
        assert!(text.contains(comment), "{comment}: {text}");
    }
    assert!(
        text.find("title = \"notes\"") < text.find("title = \"api\""),
        "{text}"
    );
    assert_eq!(load(&dir, "dev"), draft.layout);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn renaming_and_deleting_follow_the_default_layout_and_the_shortcuts() {
    let dir = temporary("rename");
    LayoutOp::Create("dev".to_owned()).write(&dir).unwrap();
    LayoutOp::Create("other".to_owned()).write(&dir).unwrap();
    std::fs::write(dir.join(CONFIG_FILE), "[layouts]\ndefault = \"dev\"\n").unwrap();
    std::fs::write(
        dir.join(KEYBINDINGS_FILE),
        "[keybindings]\n# open\n\"Ctrl+Alt+D\" = \"open_layout:dev\"\n\
             \"Ctrl+Alt+O\" = \"open_layout:other\"\n",
    )
    .unwrap();
    let rename = |from: &str, to: &str| LayoutOp::Rename {
        from: from.to_owned(),
        to: to.to_owned(),
    };
    assert!(rename("dev", "other").write(&dir).is_err());
    rename("dev", "work").write(&dir).unwrap();
    assert!(dir.join("layouts/work.toml").exists());
    assert!(read(&dir, CONFIG_FILE).contains("default = \"work\""));
    let shortcuts = read(&dir, KEYBINDINGS_FILE);
    assert!(shortcuts.contains("open_layout:work") && shortcuts.contains("# open"));
    assert!(shortcuts.contains("open_layout:other"));
    LayoutOp::Delete("work".to_owned()).write(&dir).unwrap();
    assert!(!dir.join("layouts/work.toml").exists());
    assert!(!read(&dir, CONFIG_FILE).contains("default = \""));
    std::fs::remove_dir_all(&dir).unwrap();
}
