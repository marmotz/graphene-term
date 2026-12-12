//! The changes the settings tab makes to layouts: the tree operations on a loaded
//! [`LayoutFile`], then the files of `layouts/` and what names them (`layouts.default`
//! and the shortcuts opening a layout). The comments of the files are kept.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

use super::{
    ConfigEdit, default_file_text, default_keybindings_text, write, write_error, write_existing,
};
use crate::config::error::ConfigError;
use crate::config::layouts::{self, LayoutFile, LayoutNode, LayoutTab, LeafSpec};
use crate::config::{CONFIG_FILE, KEYBINDINGS_FILE};
use crate::i18n::ConfigMsg;
use crate::input::keybindings::Launch;
use crate::terminal::PaneId;
use crate::workspace::tree::{Branch, Node};

/// A layout being edited: its tabs, each remembering which tab of the file it comes
/// from, so that the comments of a tab follow it.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDraft {
    pub layout: LayoutFile,
    sources: Vec<Option<usize>>,
}

impl LayoutDraft {
    pub fn new(layout: LayoutFile) -> Self {
        let sources = (0..layout.tabs.len()).map(Some).collect();
        Self { layout, sources }
    }

    /// Adds a tab of one default pane after the last; returns its index.
    pub fn add_tab(&mut self) -> usize {
        self.layout.tabs.push(LayoutTab::default());
        self.sources.push(None);
        self.layout.tabs.len() - 1
    }

    /// Removes a tab; the last one stays.
    pub fn remove_tab(&mut self, index: usize) {
        if self.layout.tabs.len() > 1 && index < self.layout.tabs.len() {
            self.layout.tabs.remove(index);
            self.sources.remove(index);
        }
    }

    /// Swaps a tab with the one before it (`left`) or after it; returns where it is now.
    pub fn move_tab(&mut self, index: usize, left: bool) -> usize {
        let other = if left {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        match other {
            Some(other) if other < self.layout.tabs.len() && index < self.layout.tabs.len() => {
                self.layout.tabs.swap(index, other);
                self.sources.swap(index, other);
                other
            }
            _ => index,
        }
    }

    /// Marks the tab shown once the layout is open.
    pub fn set_active(&mut self, index: usize) {
        for (tab, shown) in self.layout.tabs.iter_mut().enumerate() {
            shown.active = tab == index;
        }
    }
}

/// The tree of panes of `node`, its leaves numbered from `0` depth first, to lay it out
/// and to find the path of a pane.
pub fn tree(node: &LayoutNode) -> Node {
    fn build(node: &LayoutNode, next: &mut u64) -> Node {
        match node {
            LayoutNode::Pane(_) => {
                let id = PaneId(*next);
                *next += 1;
                Node::Leaf(id)
            }
            LayoutNode::Split {
                axis,
                ratio,
                first,
                second,
            } => Node::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(build(first, next)),
                second: Box::new(build(second, next)),
            },
        }
    }
    build(node, &mut 0)
}

/// The node at `path`.
pub fn node_mut<'a>(node: &'a mut LayoutNode, path: &[Branch]) -> Option<&'a mut LayoutNode> {
    let Some((step, rest)) = path.split_first() else {
        return Some(node);
    };
    match (node, step) {
        (LayoutNode::Split { first, .. }, Branch::First) => node_mut(first, rest),
        (LayoutNode::Split { second, .. }, Branch::Second) => node_mut(second, rest),
        (LayoutNode::Pane(_), _) => None,
    }
}

/// The panes of `node`, depth first.
pub fn leaves(node: &LayoutNode) -> Vec<&LeafSpec> {
    match node {
        LayoutNode::Pane(leaf) => vec![leaf],
        LayoutNode::Split { first, second, .. } => {
            let mut all = leaves(first);
            all.extend(leaves(second));
            all
        }
    }
}

/// The pane of rank `rank`, depth first.
pub fn leaf_mut(node: &mut LayoutNode, rank: usize) -> Option<&mut LeafSpec> {
    let path = tree(node).path_of(PaneId(rank as u64))?;
    match node_mut(node, &path)? {
        LayoutNode::Pane(leaf) => Some(leaf),
        LayoutNode::Split { .. } => None,
    }
}

/// Marks the pane of rank `rank` as the active one of its tab, or none.
pub fn set_focus(node: &mut LayoutNode, rank: Option<usize>) {
    let count = leaves(node).len();
    for index in 0..count {
        if let Some(leaf) = leaf_mut(node, index) {
            leaf.focus = rank == Some(index);
        }
    }
}

/// Puts the split at `path` of `node` at `ratio`.
pub fn set_ratio(node: &mut LayoutNode, path: &[Branch], ratio: f32) {
    if let Some(LayoutNode::Split { ratio: share, .. }) = node_mut(node, path) {
        *share = ratio;
    }
}

/// Splits the pane of rank `rank` in two halves along `axis`, a default pane second.
pub fn split(node: &mut LayoutNode, rank: usize, axis: crate::workspace::tree::Axis) {
    let Some(path) = tree(node).path_of(PaneId(rank as u64)) else {
        return;
    };
    if let Some(target) = node_mut(node, &path) {
        let first = std::mem::take(target);
        *target = LayoutNode::Split {
            axis,
            ratio: 0.5,
            first: Box::new(first),
            second: Box::default(),
        };
    }
}

/// Removes the pane of rank `rank`, its sibling taking its place; the only pane of a tab
/// stays.
pub fn remove_pane(node: &mut LayoutNode, rank: usize) {
    let Some(path) = tree(node).path_of(PaneId(rank as u64)) else {
        return;
    };
    let Some((last, parent)) = path.split_last() else {
        return;
    };
    if let Some(target) = node_mut(node, parent)
        && let LayoutNode::Split { first, second, .. } = std::mem::take(target)
    {
        *target = match last {
            Branch::First => *second,
            Branch::Second => *first,
        };
    }
}

/// One change to the files of the layouts.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutOp {
    /// Creates a layout of one tab of one pane.
    Create(String),
    /// Renames a layout file, the default layout and the shortcuts opening it.
    Rename { from: String, to: String },
    /// Deletes a layout file; a `layouts.default` naming it is removed.
    Delete(String),
    /// Writes the edited content of a layout.
    Write { name: String, draft: LayoutDraft },
}

impl LayoutOp {
    /// Writes the change to the files of the config directory `dir`.
    pub fn write(&self, dir: &Path) -> Result<(), ConfigError> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        match self {
            Self::Create(name) => {
                let layout = LayoutFile {
                    tabs: vec![LayoutTab::default()],
                };
                create(&layout_file(dir, name)?, &layout.to_toml(None))
            }
            Self::Rename { from, to } => rename(dir, from, to),
            Self::Delete(name) => delete(dir, name),
            Self::Write { name, draft } => {
                let file = layout_file(dir, name)?;
                write_existing(&file, |edit| {
                    let text = draft.layout.to_toml(home.as_deref());
                    let mut new = ConfigEdit::parse(&text, &file)?;
                    keep_comments(edit.document_mut(), new.document_mut(), &draft.sources);
                    *edit.document_mut() = std::mem::take(new.document_mut());
                    Ok(())
                })
            }
        }
    }
}

fn layout_file(dir: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    layouts::file(dir, name).ok_or_else(|| {
        ConfigError::read(
            dir.join(layouts::LAYOUTS_DIR),
            ConfigMsg::InvalidLayoutName(name.to_owned()),
        )
    })
}

/// Writes `text` to the new file `file`; an existing file is never overwritten.
fn create(file: &Path, text: &str) -> Result<(), ConfigError> {
    let result = (|| {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::File::create_new(file)?.write_all(text.as_bytes())
    })();
    result.map_err(|error| write_error(file, &error))
}

fn rename(dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let source = layout_file(dir, from)?;
    let target = layout_file(dir, to)?;
    if target.exists() {
        return Err(write_error(
            &target,
            &std::io::Error::from(std::io::ErrorKind::AlreadyExists),
        ));
    }
    std::fs::rename(&source, &target).map_err(|error| write_error(&source, &error))?;
    if default_layout(dir).as_deref() == Some(from) {
        write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
            edit.set(&["layouts", "default"], to)
        })?;
    }
    rename_shortcuts(dir, from, to)
}

/// Points the entries of `keybindings.toml` opening the layout `from` to `to`.
fn rename_shortcuts(dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let file = dir.join(KEYBINDINGS_FILE);
    let old = Launch::OpenLayout(from.to_owned()).id();
    let new = Launch::OpenLayout(to.to_owned()).id();
    // A missing or faulty file has no shortcut; its errors are reported by the load.
    let Some(edit) = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| ConfigEdit::parse(&text, &file).ok())
    else {
        return Ok(());
    };
    let mut edit = edit;
    let keys: Vec<String> = edit
        .document_mut()
        .get("keybindings")
        .and_then(Item::as_table_like)
        .map(|table| {
            table
                .iter()
                .filter(|(_, item)| item.as_str() == Some(old.as_str()))
                .map(|(key, _)| key.to_owned())
                .collect()
        })
        .unwrap_or_default();
    if keys.is_empty() {
        return Ok(());
    }
    write(&file, default_keybindings_text, |edit| {
        for key in &keys {
            edit.set(&["keybindings", key], new.as_str())?;
        }
        Ok(())
    })
}

fn delete(dir: &Path, name: &str) -> Result<(), ConfigError> {
    let file = layout_file(dir, name)?;
    std::fs::remove_file(&file).map_err(|error| write_error(&file, &error))?;
    if default_layout(dir).as_deref() != Some(name) {
        return Ok(());
    }
    write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
        edit.remove(&["layouts", "default"]);
        Ok(())
    })
}

/// `layouts.default` as written in the `config.toml` of `dir`.
fn default_layout(dir: &Path) -> Option<String> {
    let file = dir.join(CONFIG_FILE);
    // A missing or faulty file names no layout; its errors are reported by the load.
    let text = std::fs::read_to_string(&file).ok()?;
    let edit = ConfigEdit::parse(&text, &file).ok()?;
    edit.value(&["layouts", "default"])?
        .as_str()
        .map(str::to_owned)
}

/// Copies the comments of `old` to the freshly written `new`, the tab of rank `i` of
/// `new` coming from the tab `sources[i]` of `old`.
fn keep_comments(old: &DocumentMut, new: &mut DocumentMut, sources: &[Option<usize>]) {
    new.set_trailing(old.trailing().clone());
    let tabs = |document: &DocumentMut| -> Option<ArrayOfTables> {
        document
            .get("tab")
            .and_then(Item::as_array_of_tables)
            .cloned()
    };
    let (Some(old_tabs), Some(new_tabs)) = (
        tabs(old),
        new.get_mut("tab").and_then(Item::as_array_of_tables_mut),
    ) else {
        return;
    };
    for (tab, source) in new_tabs.iter_mut().zip(sources) {
        if let Some(old_tab) = source.and_then(|index| old_tabs.get(index)) {
            copy_decor(old_tab, tab);
        }
    }
}

/// Copies the comments of the keys and tables `new` shares with `old`.
fn copy_decor(old: &Table, new: &mut Table) {
    *new.decor_mut() = old.decor().clone();
    let keys: Vec<String> = new.iter().map(|(key, _)| key.to_owned()).collect();
    for key in keys {
        let Some((old_key, old_item)) = old.get_key_value(&key) else {
            continue;
        };
        if let Some(mut new_key) = new.key_mut(&key) {
            *new_key.leaf_decor_mut() = old_key.leaf_decor().clone();
        }
        match (old_item, new.get_mut(&key)) {
            (Item::Value(before), Some(Item::Value(after))) => {
                *after.decor_mut() = before.decor().clone();
            }
            (Item::Table(before), Some(Item::Table(after))) => copy_decor(before, after),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
