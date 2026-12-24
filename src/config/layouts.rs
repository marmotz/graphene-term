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
use super::reader::Reader;
use crate::i18n::{ConfigMsg, ValueError};
use crate::state::session::{NodeSnapshot, TabSnapshot};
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
    pub tree: LayoutNode,
}

/// A layout file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutFile {
    pub tabs: Vec<LayoutTab>,
}

/// A layout ready to be opened: the trees of its tabs, then what each of their panes
/// starts with, depth first and tab after tab.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedLayout {
    pub tabs: Vec<TabSnapshot>,
    pub active_tab: usize,
    pub leaves: Vec<LeafSpec>,
}

impl LayoutFile {
    /// The trees to open, as a saved session would give them.
    pub fn open(&self) -> OpenedLayout {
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
                    tree,
                    active: leaves[start..]
                        .iter()
                        .position(|leaf| leaf.focus)
                        .unwrap_or(0),
                    zoomed: false,
                }
            })
            .collect();
        OpenedLayout {
            tabs,
            active_tab: self.tabs.iter().position(|tab| tab.active).unwrap_or(0),
            leaves,
        }
    }

    /// The layout of a window: splits, ratios, titles, active tab and panes,
    /// directories and profiles. The programs running are not part of it.
    pub fn capture(tabs: &[TabSnapshot], active_tab: usize) -> Self {
        let tabs = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let mut rank = 0;
                // The single pane of a tab has the focus anyway.
                let focus = matches!(tab.tree, NodeSnapshot::Split { .. }).then_some(tab.active);
                LayoutTab {
                    title: tab.title.clone(),
                    active: index == active_tab,
                    tree: LayoutNode::capture(&tab.tree, focus, &mut rank),
                }
            })
            .collect();
        Self { tabs }
    }

    /// The text of the file, `home` written `~` in the directories.
    pub fn to_toml(&self, home: Option<&Path>) -> String {
        let mut tabs = ArrayOfTables::new();
        for tab in &self.tabs {
            let mut table = Table::new();
            if let Some(title) = &tab.title {
                table["title"] = value(title.as_str());
            }
            if tab.active {
                table["active"] = value(true);
            }
            let key = match tab.tree {
                LayoutNode::Pane(_) => "pane",
                LayoutNode::Split { .. } => "split",
            };
            table[key] = Item::Table(tab.tree.table(home));
            tabs.push(table);
        }
        let mut document = DocumentMut::new();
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
    match DeTable::parse(text) {
        Ok(root) => {
            for (key, value) in root.get_ref().iter() {
                match key.get_ref().as_ref() {
                    "tab" => parser.tabs(value, &mut layout.tabs),
                    name => parser.unknown(None, name, key.span(), value),
                }
            }
        }
        Err(error) => parser.reader.error(
            error.span(),
            None,
            ConfigErrorKind::Syntax,
            ConfigMsg::Syntax(error.message().trim_end().to_owned()),
        ),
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

    fn tabs(&mut self, value: &Spanned<DeValue<'_>>, tabs: &mut Vec<LayoutTab>) {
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
                let tab = self.tab(table);
                tabs.push(tab);
            }
        }
    }

    fn tab(&mut self, table: &DeTable<'_>) -> LayoutTab {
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
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
[[tab]]
title = "api"
active = true

[tab.split]
direction = "right"
ratio = 0.6

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.first.env]
PORT = "3000"

[tab.split.second.split.second]
profile = "prod"
focus = true

[[tab]]
title = "notes"
[tab.pane]
cwd = "~/notes"
"#;

    fn read(text: &str) -> (LayoutFile, Vec<ConfigError>) {
        parse(text, Path::new("dev.toml"), Some(Path::new("/home/me")))
    }

    #[test]
    fn a_layout_gives_its_trees_and_what_its_panes_start_with() {
        let (layout, errors) = read(EXAMPLE);
        assert_eq!(errors, []);
        let opened = layout.open();
        assert_eq!(opened.active_tab, 0);
        assert_eq!(opened.tabs.len(), 2);
        assert_eq!(opened.tabs[0].title.as_deref(), Some("api"));
        assert_eq!(opened.tabs[0].active, 2);
        assert_eq!(opened.tabs[1].active, 0);
        let NodeSnapshot::Split {
            axis,
            ratio,
            second,
            ..
        } = &opened.tabs[0].tree
        else {
            panic!("a split");
        };
        assert_eq!((*axis, *ratio), (Axis::Horizontal, 0.6));
        assert!(matches!(
            **second,
            NodeSnapshot::Split {
                axis: Axis::Vertical,
                ratio: DEFAULT_RATIO,
                ..
            }
        ));
        assert_eq!(opened.leaves.len(), 4);
        assert_eq!(opened.leaves[0].profile.as_deref(), Some("server"));
        assert_eq!(
            opened.leaves[1],
            LeafSpec {
                command: Some(vec!["npm".into(), "run".into(), "dev".into()]),
                cwd: Some("/home/me/work/api/front".into()),
                env: vec![("PORT".into(), "3000".into())],
                ..LeafSpec::default()
            }
        );
        assert_eq!(opened.leaves[3].cwd, Some("/home/me/notes".into()));
    }

    #[test]
    fn mistakes_are_reported_and_the_rest_applies() {
        let (layout, errors) = read(
            r#"
name = "x"
[[tab]]
colour = 1
[tab.split]
direction = "left"
ratio = 2.0
[tab.split.first]
command = []
focus = "yes"
[tab.split.second]
cwd = "/tmp"
"#,
        );
        let keys: Vec<_> = errors.iter().filter_map(|e| e.key.as_deref()).collect();
        assert_eq!(
            keys,
            [
                "name",
                "tab.colour",
                "tab.split.direction",
                "tab.split.ratio",
                "tab.split.first.command",
                "tab.split.first.focus",
            ]
        );
        let opened = layout.open();
        assert_eq!(opened.leaves[1].cwd, Some("/tmp".into()));
    }

    #[test]
    fn a_syntax_error_gives_no_tab() {
        let (layout, errors) = read("[[tab]\n");
        assert_eq!(layout.tabs, []);
        assert_eq!(errors[0].kind, ConfigErrorKind::Syntax);
    }

    #[test]
    fn a_tab_without_pane_nor_split_has_one_default_pane() {
        let (layout, errors) = read("[[tab]]\ntitle = \"one\"\n");
        assert_eq!(errors, []);
        assert_eq!(layout.open().leaves, [LeafSpec::default()]);
    }

    #[test]
    fn a_written_layout_reads_back_the_same() {
        let (layout, _) = read(EXAMPLE);
        let text = layout.to_toml(Some(Path::new("/home/me")));
        assert!(text.contains("cwd = \"~/notes\""), "{text}");
        let (again, errors) = read(&text);
        assert_eq!(errors, [], "{text}");
        assert_eq!(again, layout, "{text}");
    }

    #[test]
    fn capture_keeps_the_trees_and_what_a_session_saves() {
        let pane = |cwd: &str, profile: Option<&str>| NodeSnapshot::Pane {
            cwd: Some(cwd.into()),
            font_offset: 2.0,
            profile: profile.map(str::to_owned),
        };
        let tabs = [
            TabSnapshot {
                id: Uuid::from_u128(1),
                title: None,
                tree: pane("/a", None),
                active: 0,
                zoomed: false,
            },
            TabSnapshot {
                id: Uuid::from_u128(2),
                title: Some("api".to_owned()),
                tree: NodeSnapshot::Split {
                    axis: Axis::Vertical,
                    ratio: 0.25,
                    first: Box::new(pane("/b", Some("prod"))),
                    second: Box::new(pane("/c", None)),
                },
                active: 1,
                zoomed: true,
            },
        ];
        let layout = LayoutFile::capture(&tabs, 1);
        let (again, errors) = read(&layout.to_toml(None));
        assert_eq!(errors, []);
        assert_eq!(again, layout);
        let opened = again.open();
        assert_eq!(opened.active_tab, 1);
        assert_eq!(opened.tabs[0].active, 0);
        assert_eq!(opened.tabs[1].active, 1);
        assert_eq!(opened.tabs[1].title.as_deref(), Some("api"));
        assert_eq!(opened.leaves[1].profile.as_deref(), Some("prod"));
        assert!(!opened.leaves[0].focus);
    }

    #[test]
    fn a_name_stays_inside_the_layouts_folder() {
        let dir = Path::new("/c");
        assert_eq!(file(dir, "dev"), Some("/c/layouts/dev.toml".into()));
        for name in ["", "a/b", "..", ".hidden"] {
            assert_eq!(file(dir, name), None, "{name}");
        }
    }

    #[test]
    fn save_creates_the_folder_and_load_reads_it_back() {
        let dir = std::env::temp_dir().join(format!("graphene-layouts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir, "dev", None), None);
        let (layout, _) = read(EXAMPLE);
        save(&file(&dir, "dev").unwrap(), &layout, None).unwrap();
        assert_eq!(load(&dir, "dev", None), Some((layout, Vec::new())));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
