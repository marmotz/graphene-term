//! Layouts: named arrangements of tabs and splits, one file each in `layouts/` of the
//! config directory, and their conversion from and to the trees of a saved session.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value, value};
use uuid::Uuid;

use super::error::{ConfigError, ConfigErrorKind, key_path};
use super::profiles::{expand_home, invalid, read_env, string};
use super::reader::{Reader, parse_root};
use crate::i18n::{ConfigMsg, ValueError};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::state::session::{NodeSnapshot, TabSnapshot};
use crate::theme::tab_color::{NamedTabColor, TabColor};
use crate::workspace::groups::TabGroup;
use crate::workspace::tree::Axis;

/// Folder of the configuration directory holding the layouts.
pub const LAYOUTS_DIR: &str = "layouts";

/// Share of the first pane of a split that does not give one.
const DEFAULT_RATIO: f32 = 0.5;

/// What a pane of a layout starts with; what it leaves out comes from its profile, else
/// from the usual behaviour of a new pane.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeafSpec {
    pub profile: Option<String>,
    /// The program run instead of the shell, then its arguments.
    pub command: Option<Vec<String>>,
    /// Starting directory, `~` expanded.
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    /// Whether the pane has the focus in its tab.
    pub focus: bool,
}

/// A node of a layout tree, of the shape of [`NodeSnapshot`].
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutNode {
    Pane(LeafSpec),
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<LayoutNode>,
        second: Box<LayoutNode>,
    },
}

impl Default for LayoutNode {
    fn default() -> Self {
        Self::Pane(LeafSpec::default())
    }
}

/// A `[[tab]]` of a layout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutTab {
    pub title: Option<String>,
    /// Whether this is the tab shown once the layout is open.
    pub active: bool,
    /// Color given to the tab; `None` for that of its profile.
    pub color: Option<TabColor>,
    /// Icon given to the tab; `None` for the automatic one.
    pub icon: Option<TabIcon>,
    /// Name of the [`LayoutGroup`] of the tab.
    pub group: Option<String>,
    pub tree: LayoutNode,
}

/// A `[[group]]` of a layout: a named group of tabs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutGroup {
    /// Unique in its file.
    pub name: String,
    /// `None` when the file gives none, see [`LayoutGroup::shown_color`].
    pub color: Option<TabColor>,
    pub collapsed: bool,
}

impl LayoutGroup {
    /// The color of the group of rank `rank` in its file: its own, else the named one
    /// of that rank.
    pub fn shown_color(&self, rank: usize) -> TabColor {
        self.color.unwrap_or(TabColor::Named(
            NamedTabColor::ALL[rank % NamedTabColor::ALL.len()],
        ))
    }
}

/// A layout file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutFile {
    pub groups: Vec<LayoutGroup>,
    pub tabs: Vec<LayoutTab>,
}

/// A layout ready to be opened: the trees of its tabs, then what each of their panes
/// starts with, depth first and tab after tab.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedLayout {
    pub tabs: Vec<TabSnapshot>,
    /// The groups named by the tabs, their ids those of [`TabSnapshot::group`].
    pub groups: Vec<TabGroup>,
    pub active_tab: usize,
    pub leaves: Vec<LeafSpec>,
}

impl LayoutFile {
    /// The trees to open, as a saved session would give them.
    pub fn open(&self) -> OpenedLayout {
        let groups: Vec<TabGroup> = self
            .groups
            .iter()
            .enumerate()
            .map(|(rank, group)| TabGroup {
                id: Uuid::now_v7(),
                name: group.name.clone(),
                color: group.shown_color(rank),
                collapsed: group.collapsed,
            })
            .collect();
        let group_of = |tab: &LayoutTab| {
            let name = tab.group.as_ref()?;
            groups.iter().find(|group| &group.name == name)
        };
        let mut leaves = Vec::new();
        let tabs = self
            .tabs
            .iter()
            .map(|tab| {
                let start = leaves.len();
                let tree = tab.tree.snapshot(&mut leaves);
                TabSnapshot {
                    id: Uuid::now_v7(),
                    title: tab.title.clone(),
                    color: tab.color,
                    icon: tab.icon,
                    group: group_of(tab).map(|group| group.id),
                    tree,
                    active: leaves[start..]
                        .iter()
                        .position(|leaf| leaf.focus)
                        .unwrap_or(0),
                    zoomed: false,
                }
            })
            .collect();
        // Showing a tab of a collapsed group would expand it: without a tab asked for,
        // the first one not hidden.
        let active_tab = self
            .tabs
            .iter()
            .position(|tab| tab.active)
            .or_else(|| {
                self.tabs
                    .iter()
                    .position(|tab| group_of(tab).is_none_or(|group| !group.collapsed))
            })
            .unwrap_or(0);
        OpenedLayout {
            tabs,
            groups,
            active_tab,
            leaves,
        }
    }

    /// The layout of a window: splits, ratios, titles, colors, icons, groups, active
    /// tab and panes, directories and profiles. The programs running are not part of it.
    pub fn capture(tabs: &[TabSnapshot], groups: &[TabGroup], active_tab: usize) -> Self {
        let group_of = |tab: &TabSnapshot| groups.iter().find(|group| Some(group.id) == tab.group);
        let mut captured: Vec<LayoutGroup> = Vec::new();
        let tabs = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let group = group_of(tab);
                if let Some(group) = group
                    && captured.iter().all(|known| known.name != group.name)
                {
                    captured.push(LayoutGroup {
                        name: group.name.clone(),
                        color: Some(group.color),
                        collapsed: group.collapsed,
                    });
                }
                let mut rank = 0;
                // The single pane of a tab has the focus anyway.
                let focus = matches!(tab.tree, NodeSnapshot::Split { .. }).then_some(tab.active);
                LayoutTab {
                    title: tab.title.clone(),
                    active: index == active_tab,
                    color: tab.color,
                    icon: tab.icon,
                    group: group.map(|group| group.name.clone()),
                    tree: LayoutNode::capture(&tab.tree, focus, &mut rank),
                }
            })
            .collect();
        Self {
            groups: captured,
            tabs,
        }
    }

    /// The text of the file, `home` written `~` in the directories.
    pub fn to_toml(&self, home: Option<&Path>) -> String {
        let mut groups = ArrayOfTables::new();
        for group in &self.groups {
            let mut table = Table::new();
            table["name"] = value(group.name.as_str());
            if let Some(color) = group.color {
                table["color"] = value(color.to_string());
            }
            if group.collapsed {
                table["collapsed"] = value(true);
            }
            groups.push(table);
        }
        let mut tabs = ArrayOfTables::new();
        for tab in &self.tabs {
            let mut table = Table::new();
            if let Some(title) = &tab.title {
                table["title"] = value(title.as_str());
            }
            if tab.active {
                table["active"] = value(true);
            }
            if let Some(group) = &tab.group {
                table["group"] = value(group.as_str());
            }
            if let Some(color) = tab.color {
                table["color"] = value(color.to_string());
            }
            if let Some(icon) = tab.icon {
                table["icon"] = value(icon.name());
            }
            let key = match tab.tree {
                LayoutNode::Pane(_) => "pane",
                LayoutNode::Split { .. } => "split",
            };
            table[key] = Item::Table(tab.tree.table(home));
            tabs.push(table);
        }
        let mut document = DocumentMut::new();
        if !groups.is_empty() {
            document["group"] = Item::ArrayOfTables(groups);
        }
        document["tab"] = Item::ArrayOfTables(tabs);
        document.to_string()
    }
}

impl LayoutNode {
    fn snapshot(&self, leaves: &mut Vec<LeafSpec>) -> NodeSnapshot {
        match self {
            Self::Pane(leaf) => {
                leaves.push(leaf.clone());
                NodeSnapshot::Pane {
                    cwd: leaf.cwd.clone(),
                    font_offset: 0.0,
                    profile: leaf.profile.clone(),
                    private: false,
                }
            }
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => NodeSnapshot::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(first.snapshot(leaves)),
                second: Box::new(second.snapshot(leaves)),
            },
        }
    }

    /// The layout node of `node`, the leaf of rank `focus` marked; `rank` counts the
    /// leaves seen so far.
    fn capture(node: &NodeSnapshot, focus: Option<usize>, rank: &mut usize) -> Self {
        match node {
            NodeSnapshot::Pane { cwd, profile, .. } => {
                let leaf = LeafSpec {
                    profile: profile.clone(),
                    cwd: cwd.clone(),
                    focus: focus == Some(*rank),
                    ..LeafSpec::default()
                };
                *rank += 1;
                Self::Pane(leaf)
            }
            NodeSnapshot::Split {
                axis,
                ratio,
                first,
                second,
            } => Self::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(Self::capture(first, focus, rank)),
                second: Box::new(Self::capture(second, focus, rank)),
            },
        }
    }

    /// The table of `[tab.pane]` for a pane, of `[tab.split]` for a split.
    fn table(&self, home: Option<&Path>) -> Table {
        let mut table = Table::new();
        match self {
            Self::Pane(leaf) => {
                if let Some(profile) = &leaf.profile {
                    table["profile"] = value(profile.as_str());
                }
                if let Some(command) = &leaf.command {
                    table["command"] = value(command.iter().collect::<toml_edit::Array>());
                }
                if let Some(cwd) = &leaf.cwd {
                    table["cwd"] = value(collapse_home(cwd, home));
                }
                if !leaf.env.is_empty() {
                    let mut env = Table::new();
                    for (name, text) in &leaf.env {
                        env[name] = value(text.as_str());
                    }
                    table["env"] = Item::Table(env);
                }
                if leaf.focus {
                    table["focus"] = value(true);
                }
            }
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                table["direction"] = value(match axis {
                    Axis::Horizontal => "right",
                    Axis::Vertical => "down",
                });
                // Rounded: a ratio of cells has no use for more digits.
                let ratio = (f64::from(*ratio) * 1000.0).round() / 1000.0;
                table["ratio"] = Item::Value(Value::from(ratio));
                table["first"] = Item::Table(first.child(home));
                table["second"] = Item::Table(second.child(home));
            }
        }
        table
    }

    /// The table of `first` or `second`: the keys of a pane, or its `split`.
    fn child(&self, home: Option<&Path>) -> Table {
        match self {
            Self::Pane(_) => self.table(home),
            Self::Split { .. } => {
                let mut table = Table::new();
                table.set_implicit(true);
                table["split"] = Item::Table(self.table(home));
                table
            }
        }
    }
}

/// `path` with `home` written `~`.
fn collapse_home(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Names of the layouts of `config_dir`, sorted. The folder is optional.
pub fn list(config_dir: &Path) -> Vec<String> {
    super::profiles::toml_names(&config_dir.join(LAYOUTS_DIR))
}

/// File of the layout `name`, `<config_dir>/layouts/<name>.toml`; `None` for a name
/// that would point outside the layouts directory.
pub fn file(config_dir: &Path, name: &str) -> Option<PathBuf> {
    let plain = !name.is_empty() && !name.contains(['/', '\\', '\0']) && !name.starts_with('.');
    plain.then(|| config_dir.join(LAYOUTS_DIR).join(format!("{name}.toml")))
}

/// The layout `name` and the errors of its file; `None` when there is no such file or
/// it cannot be read.
pub fn load(
    config_dir: &Path,
    name: &str,
    home: Option<&Path>,
) -> Option<(LayoutFile, Vec<ConfigError>)> {
    let file = file(config_dir, name)?;
    match std::fs::read_to_string(&file) {
        Ok(text) => Some(parse(&text, &file, home)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            log::warn!("cannot read {}: {error}", file.display());
            None
        }
    }
}

/// Writes `layout` to `file`, its folder created when missing.
pub fn save(file: &Path, layout: &LayoutFile, home: Option<&Path>) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, layout.to_toml(home))
}

/// Parses a layout file. An invalid or unknown key is reported and ignored, the rest
/// applies; a TOML syntax error gives a layout without tab.
pub fn parse(text: &str, file: &Path, home: Option<&Path>) -> (LayoutFile, Vec<ConfigError>) {
    let mut parser = Parser {
        reader: Reader {
            text,
            file,
            errors: Vec::new(),
            unknown_keys: Vec::new(),
        },
        home,
    };
    let mut layout = LayoutFile::default();
    match parse_root(text) {
        Ok(root) => {
            // Before the tabs, which name them.
            if let Some((_, value)) = root.iter().find(|(key, _)| key.get_ref() == "group") {
                parser.groups(value, &mut layout.groups);
            }
            for (key, value) in root.iter() {
                match key.get_ref().as_ref() {
                    "group" => {}
                    "tab" => parser.tabs(value, &layout.groups, &mut layout.tabs),
                    name => parser.unknown(None, name, key.span(), value),
                }
            }
        }
        Err((span, detail)) => parser
            .reader
            .error(span, None, ConfigErrorKind::Syntax, *detail),
    }
    // Keys are visited in alphabetical order: report errors in file order.
    let mut errors = parser.reader.errors;
    errors.sort_by_key(|error| error.line);
    (layout, errors)
}

struct Parser<'a> {
    reader: Reader<'a>,
    home: Option<&'a Path>,
}

impl Parser<'_> {
    fn unknown(
        &mut self,
        section: Option<&str>,
        name: &str,
        span: std::ops::Range<usize>,
        value: &Spanned<DeValue<'_>>,
    ) {
        let table = matches!(value.get_ref(), DeValue::Table(_));
        self.reader.unknown_key(section, name, table, Some(span));
    }

    /// The table of `value`, else an error for the key `path`.
    fn table<'t, 'v>(
        &mut self,
        value: &'t Spanned<DeValue<'v>>,
        path: &str,
    ) -> Option<&'t DeTable<'v>> {
        match value.get_ref() {
            DeValue::Table(table) => Some(table),
            _ => {
                let segments: Vec<&str> = path.split('.').collect();
                invalid(
                    &mut self.reader,
                    value,
                    &segments,
                    ConfigMsg::MustBeTable(path.to_owned()),
                );
                None
            }
        }
    }

    fn groups(&mut self, value: &Spanned<DeValue<'_>>, groups: &mut Vec<LayoutGroup>) {
        let DeValue::Array(array) = value.get_ref() else {
            self.rejected(value, "group", ValueError::GroupTables);
            return;
        };
        for item in array.iter() {
            let Some(table) = self.table(item, "group") else {
                continue;
            };
            let mut group = LayoutGroup::default();
            let mut name_span = None;
            for (key, value) in table.iter() {
                match key.get_ref().as_ref() {
                    "name" => {
                        name_span = Some(value);
                        group.name = string(&mut self.reader, value, &["group", "name"])
                            .map(|name| name.trim().to_owned())
                            .unwrap_or_default();
                    }
                    "color" => group.color = self.color(value, "group.color"),
                    "collapsed" => group.collapsed = self.flag(value, "group.collapsed"),
                    name => self.unknown(Some("group"), name, key.span(), value),
                }
            }
            if group.name.is_empty() {
                self.rejected(
                    name_span.unwrap_or(item),
                    "group.name",
                    ValueError::NotEmpty,
                );
            } else if groups.iter().any(|known| known.name == group.name) {
                let value = name_span.unwrap_or(item);
                self.rejected(value, "group.name", ValueError::DuplicateGroup);
            } else {
                groups.push(group);
            }
        }
    }

    fn color(&mut self, value: &Spanned<DeValue<'_>>, path: &str) -> Option<TabColor> {
        let segments: Vec<&str> = path.split('.').collect();
        let text = string(&mut self.reader, value, &segments)?;
        match text.parse() {
            Ok(color) => Some(color),
            Err(_) => {
                self.rejected(value, path, ValueError::NotATabColor(text));
                None
            }
        }
    }

    fn icon(&mut self, value: &Spanned<DeValue<'_>>, path: &str) -> Option<TabIcon> {
        match TabIcon::deserialize(ValueDeserializer::from(value.clone())) {
            Ok(icon) => Some(icon),
            Err(error) => {
                let detail = error.message().trim_end().to_owned();
                self.rejected(value, path, ValueError::Detail(detail));
                None
            }
        }
    }

    fn tabs(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        groups: &[LayoutGroup],
        tabs: &mut Vec<LayoutTab>,
    ) {
        let DeValue::Array(array) = value.get_ref() else {
            let detail = ConfigMsg::InvalidValue {
                path: "tab".to_owned(),
                reason: ValueError::TabTables,
            };
            invalid(&mut self.reader, value, &["tab"], detail);
            return;
        };
        for item in array.iter() {
            if let Some(table) = self.table(item, "tab") {
                let tab = self.tab(table, groups);
                tabs.push(tab);
            }
        }
    }

    fn tab(&mut self, table: &DeTable<'_>, groups: &[LayoutGroup]) -> LayoutTab {
        let mut tab = LayoutTab::default();
        let (mut pane, mut split) = (None, None);
        for (key, value) in table.iter() {
            match key.get_ref().as_ref() {
                "title" => {
                    tab.title = string(&mut self.reader, value, &["tab", "title"])
                        .map(|title| title.trim().to_owned())
                        .filter(|title| !title.is_empty());
                }
                "active" => tab.active = self.flag(value, "tab.active"),
                "color" => tab.color = self.color(value, "tab.color"),
                "icon" => tab.icon = self.icon(value, "tab.icon"),
                "group" => {
                    if let Some(name) = string(&mut self.reader, value, &["tab", "group"]) {
                        let name = name.trim();
                        if groups.iter().any(|group| group.name == name) {
                            tab.group = Some(name.to_owned());
                        } else if !name.is_empty() {
                            let reason = ValueError::UnknownGroup(name.to_owned());
                            self.rejected(value, "tab.group", reason);
                        }
                    }
                }
                "pane" => {
                    pane = self
                        .table(value, "tab.pane")
                        .map(|table| LayoutNode::Pane(self.leaf(table, "tab.pane")));
                }
                "split" => {
                    split = self
                        .table(value, "tab.split")
                        .map(|table| self.split(table, "tab.split"));
                }
                name => self.unknown(Some("tab"), name, key.span(), value),
            }
        }
        tab.tree = split.or(pane).unwrap_or_default();
        tab
    }

    fn split(&mut self, table: &DeTable<'_>, path: &str) -> LayoutNode {
        let mut axis = Axis::Horizontal;
        let mut ratio = DEFAULT_RATIO;
        let (mut first, mut second) = (LayoutNode::default(), LayoutNode::default());
        for (key, value) in table.iter() {
            let name = key.get_ref().as_ref();
            let child = format!("{path}.{name}");
            match name {
                "direction" => {
                    let segments: Vec<&str> = child.split('.').collect();
                    match string(&mut self.reader, value, &segments).as_deref() {
                        Some("right") => axis = Axis::Horizontal,
                        Some("down") => axis = Axis::Vertical,
                        Some(_) => self.rejected(value, &child, ValueError::Direction),
                        None => {}
                    }
                }
                "ratio" => match f32::deserialize(ValueDeserializer::from(value.clone())) {
                    Ok(share) if share > 0.0 && share < 1.0 => ratio = share,
                    _ => self.rejected(value, &child, ValueError::Ratio),
                },
                "first" | "second" => {
                    if let Some(table) = self.table(value, &child) {
                        let node = self.node(table, &child);
                        if name == "first" {
                            first = node;
                        } else {
                            second = node;
                        }
                    }
                }
                _ => self.unknown(Some(path), name, key.span(), value),
            }
        }
        LayoutNode::Split {
            axis,
            ratio,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    /// `first` or `second` of a split: a `split` of its own, else the keys of a pane.
    fn node(&mut self, table: &DeTable<'_>, path: &str) -> LayoutNode {
        let Some((key, value)) = table.iter().find(|(key, _)| key.get_ref() == "split") else {
            return LayoutNode::Pane(self.leaf(table, path));
        };
        for (other, value) in table.iter() {
            if other.get_ref() != key.get_ref() {
                self.unknown(Some(path), other.get_ref(), other.span(), value);
            }
        }
        let path = format!("{path}.split");
        match self.table(value, &path) {
            Some(split) => self.split(split, &path),
            None => LayoutNode::default(),
        }
    }

    fn leaf(&mut self, table: &DeTable<'_>, path: &str) -> LeafSpec {
        let mut leaf = LeafSpec::default();
        for (key, value) in table.iter() {
            let name = key.get_ref().as_ref();
            let child = format!("{path}.{name}");
            let segments: Vec<&str> = child.split('.').collect();
            match name {
                "profile" => {
                    leaf.profile = string(&mut self.reader, value, &segments)
                        .filter(|profile| !profile.is_empty());
                }
                "cwd" => {
                    leaf.cwd = string(&mut self.reader, value, &segments)
                        .filter(|cwd| !cwd.is_empty())
                        .map(|cwd| expand_home(&cwd, self.home));
                }
                "command" => {
                    match Vec::<String>::deserialize(ValueDeserializer::from(value.clone())) {
                        Ok(command) if command.first().is_some_and(|p| !p.is_empty()) => {
                            leaf.command = Some(command);
                        }
                        Ok(_) => self.rejected(value, &child, ValueError::NotEmpty),
                        Err(error) => {
                            let detail = error.message().trim_end().to_owned();
                            self.rejected(value, &child, ValueError::Detail(detail));
                        }
                    }
                }
                "env" => {
                    if let Some(table) = self.table(value, &child) {
                        read_env(&mut self.reader, table, &mut leaf.env);
                    }
                }
                "focus" => leaf.focus = self.flag(value, &child),
                _ => self.unknown(Some(path), name, key.span(), value),
            }
        }
        leaf
    }

    fn flag(&mut self, value: &Spanned<DeValue<'_>>, path: &str) -> bool {
        match bool::deserialize(ValueDeserializer::from(value.clone())) {
            Ok(flag) => flag,
            Err(error) => {
                let detail = error.message().trim_end().to_owned();
                self.rejected(value, path, ValueError::Detail(detail));
                false
            }
        }
    }

    fn rejected(&mut self, value: &Spanned<DeValue<'_>>, path: &str, reason: ValueError) {
        let segments: Vec<&str> = path.split('.').collect();
        self.reader.error(
            Some(value.span()),
            Some(key_path(&segments)),
            ConfigErrorKind::InvalidValue,
            ConfigMsg::InvalidValue {
                path: path.to_owned(),
                reason,
            },
        );
    }
}

#[cfg(test)]
mod tests;
