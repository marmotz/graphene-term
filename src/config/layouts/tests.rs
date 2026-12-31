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
        private: false,
    };
    let tabs = [
        TabSnapshot {
            id: Uuid::from_u128(1),
            title: None,
            color: None,
            icon: None,
            group: None,
            tree: pane("/a", None),
            active: 0,
            zoomed: false,
        },
        TabSnapshot {
            id: Uuid::from_u128(2),
            title: Some("api".to_owned()),
            color: None,
            icon: None,
            group: None,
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
    let layout = LayoutFile::capture(&tabs, &[], 1);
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

const GROUPED: &str = r##"
[[group]]
name = "api"
color = "green"

[[group]]
name = "logs"
collapsed = true

[[tab]]
group = "logs"
[tab.pane]

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]

[[tab]]
group = "api"
[tab.pane]
"##;

#[test]
fn colors_icons_and_groups_open_with_their_tabs() {
    let (layout, errors) = read(GROUPED);
    assert_eq!(errors, []);
    let opened = layout.open();
    let [logs, docker, last] = opened.tabs.as_slice() else {
        panic!("three tabs");
    };
    let [api, collapsed] = opened.groups.as_slice() else {
        panic!("two groups");
    };
    assert_eq!(api.name, "api");
    assert_eq!(api.color, TabColor::Named(NamedTabColor::Green));
    assert!(!api.collapsed);
    // Without a color in the file, the named one of its rank.
    assert_eq!(collapsed.color, TabColor::Named(NamedTabColor::Green));
    assert!(collapsed.collapsed);
    assert_eq!(logs.group, Some(collapsed.id));
    assert_eq!((docker.group, last.group), (Some(api.id), Some(api.id)));
    assert_eq!(docker.color, "#aa3355".parse().ok());
    assert_eq!(docker.icon, Some(TabIcon::Docker));
    assert_eq!((logs.color, logs.icon), (None, None));
    // The first tab is hidden in its collapsed group: the next one is shown.
    assert_eq!(opened.active_tab, 1);
    let (again, errors) = read(&layout.to_toml(None));
    assert_eq!(errors, []);
    assert_eq!(again, layout);
}

#[test]
fn wrong_groups_colors_and_icons_are_reported_and_the_rest_applies() {
    let (layout, errors) = read(
        "[[group]]\nname = \"api\"\ncolor = \"pink\"\n[[group]]\nname = \"api\"\n\
         [[group]]\ncollapsed = true\n[[tab]]\ngroup = \"web\"\ncolor = 3\n\
         icon = \"cow\"\ntitle = \"kept\"\n",
    );
    let keys: Vec<_> = errors.iter().filter_map(|e| e.key.as_deref()).collect();
    assert_eq!(
        keys,
        [
            "group.color",
            "group.name",
            "group.name",
            "tab.group",
            "tab.color",
            "tab.icon"
        ]
    );
    assert_eq!(layout.groups.len(), 1);
    assert_eq!(layout.groups[0].color, None);
    let tab = &layout.tabs[0];
    assert_eq!(tab.title.as_deref(), Some("kept"));
    assert_eq!((tab.color, tab.icon, &tab.group), (None, None, &None));
    let (_, errors) = read("group = 1\n");
    assert_eq!(errors.len(), 1);
}

#[test]
fn capture_names_the_groups_of_the_tabs() {
    let group = |id, name: &str| TabGroup {
        id: Uuid::from_u128(id),
        name: name.to_owned(),
        color: TabColor::Named(NamedTabColor::Cyan),
        collapsed: id == 2,
    };
    let tab = |group| TabSnapshot {
        id: Uuid::now_v7(),
        title: None,
        color: "#102030".parse().ok(),
        icon: Some(TabIcon::Git),
        group: Some(Uuid::from_u128(group)),
        tree: NodeSnapshot::Pane {
            cwd: None,
            font_offset: 0.0,
            profile: None,
            private: false,
        },
        active: 0,
        zoomed: false,
    };
    let groups = [group(1, "api"), group(2, "logs")];
    let layout = LayoutFile::capture(&[tab(2), tab(1), tab(1)], &groups, 1);
    let names: Vec<_> = layout.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["logs", "api"]);
    assert!(layout.groups[0].collapsed);
    assert_eq!(layout.tabs[1].group.as_deref(), Some("api"));
    assert_eq!(layout.tabs[0].icon, Some(TabIcon::Git));
    let (again, errors) = read(&layout.to_toml(None));
    assert_eq!(errors, []);
    assert_eq!(again, layout);
}
