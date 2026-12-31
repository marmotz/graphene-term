//! The changes the settings window makes to layouts: the tree operations on a loaded
//! [`LayoutFile`], then the files of `layouts/` and what names them (`layouts.default`
//! and the shortcuts opening a layout). The comments of the files are kept.

use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, Table};

use super::{
    ConfigEdit, create, default_file_text, rename_file, rename_shortcuts, write, write_error,
    write_existing,
};
use crate::config::CONFIG_FILE;
use crate::config::error::ConfigError;
use crate::config::layouts::{self, LayoutFile, LayoutGroup, LayoutNode, LayoutTab, LeafSpec};
use crate::i18n::ConfigMsg;
use crate::input::keybindings::Launch;
use crate::terminal::PaneId;
use crate::theme::tab_color::{NamedTabColor, TabColor};
use crate::workspace::tree::{Branch, Node};

/// A layout being edited: its tabs and groups, each remembering which one of the file it
/// comes from, so that its comments follow it.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDraft {
    pub layout: LayoutFile,
    sources: Vec<Option<usize>>,
    group_sources: Vec<Option<usize>>,
}

impl LayoutDraft {
    pub fn new(layout: LayoutFile) -> Self {
        let sources = (0..layout.tabs.len()).map(Some).collect();
        let group_sources = (0..layout.groups.len()).map(Some).collect();
        Self {
            layout,
            sources,
            group_sources,
        }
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
            let removed = self.layout.tabs.remove(index);
            self.sources.remove(index);
            self.drop_if_empty(removed.group);
        }
    }

    /// Puts a tab in the group named `name`, or in none. A group it leaves without any
    /// tab is removed.
    pub fn set_group(&mut self, index: usize, name: Option<String>) {
        let Some(tab) = self.layout.tabs.get_mut(index) else {
            return;
        };
        if tab.group != name {
            let left = std::mem::replace(&mut tab.group, name);
            self.drop_if_empty(left);
        }
    }

    /// Puts a tab in a new group named `name`, trimmed, with a number after it when
    /// another group has that name, and the color the fewest groups have. `false`,
    /// nothing changed, for an empty name or an unknown tab.
    pub fn new_group(&mut self, index: usize, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || index >= self.layout.tabs.len() {
            return false;
        }
        let name = self.unique_name(name, None);
        let groups = &self.layout.groups;
        let used = |color: &NamedTabColor| {
            let color = TabColor::Named(*color);
            groups
                .iter()
                .enumerate()
                .filter(|(rank, group)| group.shown_color(*rank) == color)
                .count()
        };
        let color = NamedTabColor::ALL.into_iter().min_by_key(used);
        self.layout.groups.push(LayoutGroup {
            name: name.clone(),
            color: color.map(TabColor::Named),
            collapsed: false,
        });
        self.group_sources.push(None);
        self.set_group(index, Some(name));
        true
    }

    /// Renames the group `from`, the new name made unique as by [`Self::new_group`];
    /// an empty one changes nothing.
    pub fn rename_group(&mut self, from: &str, to: &str) {
        let to = to.trim();
        let Some(rank) = self.layout.groups.iter().position(|g| g.name == from) else {
            return;
        };
        if to.is_empty() {
            return;
        }
        let to = self.unique_name(to, Some(rank));
        for tab in &mut self.layout.tabs {
            if tab.group.as_deref() == Some(from) {
                tab.group = Some(to.clone());
            }
        }
        self.layout.groups[rank].name = to;
    }

    /// Removes the group `name`, its tabs staying where they are.
    pub fn remove_group(&mut self, name: &str) {
        for tab in &mut self.layout.tabs {
            if tab.group.as_deref() == Some(name) {
                tab.group = None;
            }
        }
        if let Some(rank) = self.layout.groups.iter().position(|g| g.name == name) {
            self.layout.groups.remove(rank);
            self.group_sources.remove(rank);
        }
    }

    /// Removes the group `name`, just left by a tab, when it has no other.
    fn drop_if_empty(&mut self, name: Option<String>) {
        if let Some(name) = name
            && self
                .layout
                .tabs
                .iter()
                .all(|tab| tab.group.as_ref() != Some(&name))
        {
            self.remove_group(&name);
        }
    }

    /// `name`, else the first of `name 2`, `name 3`... that no group but the one of rank
    /// `own` has.
    fn unique_name(&self, name: &str, own: Option<usize>) -> String {
        let taken = |name: &str| {
            self.layout
                .groups
                .iter()
                .enumerate()
                .any(|(rank, group)| Some(rank) != own && group.name == name)
        };
        let mut unique = name.to_owned();
        let mut number = 1;
        while taken(&unique) {
            number += 1;
            unique = format!("{name} {number}");
        }
        unique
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
                    ..LayoutFile::default()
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
                    keep_comments(edit.document_mut(), new.document_mut(), draft);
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

fn rename(dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let source = layout_file(dir, from)?;
    let target = layout_file(dir, to)?;
    rename_file(&source, &target)?;
    if default_layout(dir).as_deref() == Some(from) {
        write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
            edit.set(&["layouts", "default"], to)
        })?;
    }
    rename_shortcuts(
        dir,
        &[(
            Launch::OpenLayout(from.to_owned()),
            Launch::OpenLayout(to.to_owned()),
        )],
    )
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

/// Copies the comments of `old` to `new`, freshly written from `draft`.
fn keep_comments(old: &DocumentMut, new: &mut DocumentMut, draft: &LayoutDraft) {
    new.set_trailing(old.trailing().clone());
    copy_tables_decor(old, new, "group", &draft.group_sources);
    copy_tables_decor(old, new, "tab", &draft.sources);
    if old.get("group").is_none() {
        move_header_to_groups(new);
    }
}

/// Copies the comments of the `[[key]]` tables of `old` to those of `new`, the table of
/// rank `i` of `new` coming from the one of rank `sources[i]` of `old`.
fn copy_tables_decor(
    old: &DocumentMut,
    new: &mut DocumentMut,
    key: &str,
    sources: &[Option<usize>],
) {
    let (Some(old_tables), Some(new_tables)) = (
        old.get(key).and_then(Item::as_array_of_tables),
        new.get_mut(key).and_then(Item::as_array_of_tables_mut),
    ) else {
        return;
    };
    for (table, source) in new_tables.iter_mut().zip(sources) {
        if let Some(old_table) = source.and_then(|index| old_tables.get(index)) {
            copy_decor(old_table, table);
        }
    }
}

/// Gives the first group added to a file what was above its first tab, its header
/// comment, the groups being written before the tabs.
fn move_header_to_groups(document: &mut DocumentMut) {
    let first = |document: &mut DocumentMut, key: &str, prefix: Option<String>| {
        let table = document
            .get_mut(key)
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|tables| tables.iter_mut().next())?;
        let old = table
            .decor()
            .prefix()
            .and_then(|prefix| prefix.as_str())
            .unwrap_or_default()
            .to_owned();
        if let Some(prefix) = prefix {
            table.decor_mut().set_prefix(prefix);
        }
        Some(old)
    };
    if first(document, "group", None).is_none() {
        return;
    }
    if let Some(header) = first(document, "tab", Some("\n".to_owned())) {
        first(
            document,
            "group",
            Some(header.trim_start_matches('\n').to_owned()),
        );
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
mod tests;
