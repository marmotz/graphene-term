use crate::i18n::ActionMsg;
use crate::input::platform::Platform;
use crate::renderer::chrome::tab_icon::TabIcon;
use std::collections::BTreeMap;

use super::*;
use crate::i18n::Direction;
use crate::input::keybindings::ModeTables;
use crate::terminal::layout::{CellSize, Rect};
use crate::theme::tab_color::{NamedTabColor, TabColor};
use crate::timeline::BlockId;
use crate::timeline::testing::TOKEN;
use crate::timeline::testing::{Session, start};
use crate::workspace::DIVIDER_THICKNESS;

fn entry(label: &str, action: Action) -> Entry {
    Entry {
        command: Command::Action(action),
        group: PaletteGroup::Actions(action.group()),
        label: UiText::user(label),
        shortcut: None,
        keywords: String::new(),
        description: None,
        topic: None,
    }
}

fn labels(palette: &CommandPalette) -> Vec<&str> {
    palette
        .matches()
        .iter()
        .map(|found| palette.entry(found).label.as_str())
        .collect()
}

fn typed(palette: &mut CommandPalette, text: &str) {
    for c in text.chars() {
        let s = c.to_string();
        assert_eq!(
            palette.key(
                &Key::Character(s.as_str().into()),
                Some(&s),
                ModifiersState::empty(),
            ),
            None
        );
    }
}

fn named(palette: &mut CommandPalette, key: NamedKey) -> Option<Outcome> {
    palette.key(&Key::Named(key), None, ModifiersState::empty())
}

/// The table of Linux, with `config` applied, so the tests hold on macOS too.
fn linux_table(config: &std::collections::BTreeMap<String, String>) -> Keybindings {
    Keybindings::for_platform(Platform::Linux, config, &Default::default())
}

fn linux_keys(entries: &[(&str, &str)]) -> Keybindings {
    linux_table(
        &entries
            .iter()
            .map(|&(key, action)| (key.to_owned(), action.to_owned()))
            .collect(),
    )
}

#[test]
fn fuzzy_query_keeps_the_matching_entries_best_first() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("Scroll to top", Action::ScrollToTop),
            entry("Paste", Action::Paste),
            entry("Split right", Action::SplitRight),
        ],
        Vec::new(),
    );
    typed(&mut palette, "sp");
    // A contiguous match at the start of a word wins; "Paste" has no `s` before
    // a `p`.
    assert_eq!(labels(&palette), ["Split right", "Scroll to top"]);
    assert_eq!(palette.matches()[0].indices, [0, 1]);
}

#[test]
fn match_indices_are_char_indices() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![entry("Égaliser à droite", Action::Copy)],
        Vec::new(),
    );
    typed(&mut palette, "ad");
    let found = &palette.matches()[0];
    let chars: Vec<char> = palette.entry(found).label.chars().collect();
    let matched: String = found.indices.iter().map(|&i| chars[i]).collect();
    // Byte offsets would point inside `É` and `à`; `a` also matches `à`.
    assert_eq!(matched, "àd");
}

#[test]
fn query_case_is_smart() {
    let entries = vec![
        entry("copy output", Action::CopyOutput),
        entry("Copy", Action::Copy),
    ];
    let mut palette = CommandPalette::new(Lang::EnUs, entries.clone(), Vec::new());
    typed(&mut palette, "copy");
    assert_eq!(palette.matches().len(), 2);
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    typed(&mut palette, "Copy");
    assert_eq!(labels(&palette), ["Copy"]);
}

#[test]
fn recent_actions_come_first_on_an_empty_query() {
    let palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Split right", Action::SplitRight),
            entry("Copy", Action::Copy),
            entry("Paste", Action::Paste),
        ],
        vec![
            "paste".to_owned(),
            "split_right".to_owned(),
            "gone".to_owned(),
        ],
    );
    assert_eq!(
        labels(&palette),
        ["Paste", "Split right", "New tab", "Copy"]
    );
}

#[test]
fn recent_rank_breaks_equal_scores() {
    let entries = vec![
        entry("Next tab", Action::NextTab),
        entry("Next pane", Action::NextPane),
    ];
    let mut palette = CommandPalette::new(Lang::EnUs, entries.clone(), Vec::new());
    typed(&mut palette, "next");
    assert_eq!(labels(&palette), ["Next tab", "Next pane"]);
    let mut palette = CommandPalette::new(Lang::EnUs, entries, vec!["next_pane".to_owned()]);
    typed(&mut palette, "next");
    assert_eq!(labels(&palette), ["Next pane", "Next tab"]);
}

#[test]
fn keys_edit_the_query_move_and_run() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Next tab", Action::NextTab),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    typed(&mut palette, "tx");
    assert!(palette.matches().is_empty());
    // Enter without match does nothing.
    assert_eq!(named(&mut palette, NamedKey::Enter), None);
    assert_eq!(named(&mut palette, NamedKey::Backspace), None);
    assert_eq!(palette.query(), "t");
    assert_eq!(labels(&palette), ["New tab", "Next tab"]);
    // Control characters typed with Ctrl are not text.
    assert_eq!(
        palette.key(
            &Key::Character("p".into()),
            Some("\x10"),
            ModifiersState::empty()
        ),
        None
    );
    assert_eq!(palette.query(), "t");

    named(&mut palette, NamedKey::ArrowDown);
    assert_eq!(palette.selected(), 1);
    named(&mut palette, NamedKey::ArrowDown);
    assert_eq!(palette.selected(), 0, "wraps to the first");
    named(&mut palette, NamedKey::ArrowUp);
    assert_eq!(palette.selected(), 1, "wraps to the last");
    assert_eq!(
        named(&mut palette, NamedKey::Enter),
        Some(Outcome::Run(Command::Action(Action::NextTab)))
    );
    assert_eq!(named(&mut palette, NamedKey::Escape), Some(Outcome::Close));
    // Editing the query selects the best match again.
    typed(&mut palette, "a");
    assert_eq!(palette.selected(), 0);
    assert_eq!(
        palette.choose(1, ModifiersState::empty()),
        Some(Outcome::Run(Command::Action(Action::NextTab)))
    );
    assert_eq!(palette.choose(5, ModifiersState::empty()), None);
}

#[test]
fn selection_scrolls_past_the_visible_rows() {
    let entries = Action::ALL
        .into_iter()
        .map(|action| entry(&action.id(), action))
        .collect();
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    for _ in 0..VISIBLE_ROWS {
        named(&mut palette, NamedKey::ArrowDown);
    }
    assert_eq!((palette.selected(), palette.scroll()), (VISIBLE_ROWS, 1));
    named(&mut palette, NamedKey::ArrowUp);
    named(&mut palette, NamedKey::ArrowUp);
    assert_eq!(palette.scroll(), 1);
    // Up from the first wraps to the last, at the bottom of the shown rows.
    let mut palette = CommandPalette::new(Lang::EnUs, palette.entries.clone(), Vec::new());
    named(&mut palette, NamedKey::ArrowUp);
    let last = Action::ALL.len() - 1;
    assert_eq!(
        (palette.selected(), palette.scroll()),
        (last, last + 1 - VISIBLE_ROWS)
    );
    // Scrolling keeps the selection on a shown row.
    palette.scroll_by(-1000);
    assert_eq!(palette.scroll(), 0);
    assert_eq!(palette.selected(), VISIBLE_ROWS - 1);
    palette.scroll_by(3);
    assert_eq!(palette.scroll(), 3);
}

#[derive(Default)]
struct Fake(Option<String>);

impl TitleSource for Fake {
    fn osc_title(&self) -> Option<&str> {
        self.0.as_deref()
    }
    fn current_dir(&self) -> Option<PathBuf> {
        None
    }
    fn shell_name(&self) -> Option<String> {
        None
    }
}

fn geometry() -> Geometry {
    Geometry {
        area: Rect::from_size(800, 600),
        cell: CellSize {
            width: 10.0,
            height: 20.0,
        },
        divider: DIVIDER_THICKNESS,
        title_bar: 0.0,
    }
}

fn snippet(name: &str, description: &str, tags: &[&str], origin: Origin) -> Snippet {
    Snippet {
        name: name.into(),
        command: format!("run {name}"),
        description: description.into(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: Vec::new(),
        origin,
    }
}

fn sample_snippets() -> Vec<Snippet> {
    vec![
        snippet(
            "Deploy",
            "Ship the build to production",
            &["release", "ops"],
            Origin::Dir(PathBuf::from("/home/me/dev/api")),
        ),
        snippet("Disk usage", "", &[], Origin::Global),
    ]
}

#[test]
fn snippet_entries_show_their_origin_and_search_their_description_and_tags() {
    let home = PathBuf::from("/home/me");
    let found = snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home));
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].command, Command::Snippet(0));
    assert_eq!(found[0].label, "Deploy");
    assert_eq!(found[0].shortcut.as_deref(), Some("~/dev/api"));
    assert_eq!(
        found[0].keywords,
        "Ship the build to production release ops"
    );
    assert_eq!(
        found[0].description.as_deref(),
        Some("Ship the build to production")
    );
    assert_eq!(found[1].shortcut.as_deref(), Some("global"));
    assert_eq!(found[1].description, None);
    assert_eq!(
        found[1].topic,
        Some(HelpTopic::Action(Action::Snippets)),
        "F1 opens the help of the snippets"
    );
    let outside = snippet_entries(&sample_snippets(), Lang::EnUs, None);
    assert_eq!(outside[0].shortcut.as_deref(), Some("/home/me/dev/api"));
}

#[test]
fn bookmark_entries_are_named_or_show_their_command_and_status() {
    let block = |id, name: Option<&str>, command: &str, status| BookmarkedBlock {
        id: BlockId(id),
        name: name.map(str::to_owned),
        command: command.to_owned(),
        status,
    };
    let entries = bookmark_entries(
        PaneId(7),
        &[
            block(3, None, "top", Status::Running),
            block(2, Some("release"), "cargo build", Status::Failure(2)),
            block(1, None, "", Status::Success),
        ],
    );
    let shown: Vec<_> = entries
        .iter()
        .map(|e| (e.label.to_string(), e.shortcut.clone().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [
            ("top".to_owned(), "…".to_owned()),
            ("release".to_owned(), "✗ 2".to_owned()),
            ("#1".to_owned(), "✓".to_owned()),
        ]
    );
    assert_eq!(entries[1].command, Command::Bookmark(PaneId(7), BlockId(2)));
    // A named block is found by its command too.
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    typed(&mut palette, "cargo");
    assert_eq!(labels(&palette), ["release"]);
}

#[test]
fn the_home_directory_alone_is_written_as_a_tilde() {
    let home = Path::new("/home/me");
    assert_eq!(abbreviate(home, Some(home)), "~");
    assert_eq!(
        abbreviate(Path::new("/home/meow"), Some(home)),
        "/home/meow"
    );
}

#[test]
fn the_search_reaches_the_description_and_the_tags_but_highlights_the_label_only() {
    let home = PathBuf::from("/home/me");
    let entries = snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home));
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    assert_eq!(labels(&palette), ["Deploy", "Disk usage"]);

    typed(&mut palette, "production");
    assert_eq!(labels(&palette), ["Deploy"]);
    assert!(palette.matches()[0].indices.is_empty(), "no label char");

    let mut palette = CommandPalette::new(
        Lang::EnUs,
        snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home)),
        Vec::new(),
    );
    typed(&mut palette, "ops");
    assert_eq!(labels(&palette), ["Deploy"]);

    let mut palette = CommandPalette::new(
        Lang::EnUs,
        snippet_entries(&sample_snippets(), Lang::EnUs, Some(&home)),
        Vec::new(),
    );
    typed(&mut palette, "dep");
    assert_eq!(labels(&palette)[0], "Deploy");
    assert_eq!(palette.matches()[0].indices, [0, 1, 2]);

    // The same with a non-ASCII label.
    let mut snippets = sample_snippets();
    snippets[0].name = "Déployer".into();
    let entries = snippet_entries(&snippets, Lang::EnUs, None);
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    typed(&mut palette, "ops");
    assert_eq!(labels(&palette), ["Déployer"]);
    assert!(palette.matches()[0].indices.is_empty());
    typed(&mut palette, "x");
    assert!(palette.matches().is_empty());
    let entries = snippet_entries(&snippets, Lang::EnUs, None);
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    typed(&mut palette, "dép");
    assert_eq!(palette.matches()[0].indices, [0, 1, 2]);
}

#[test]
fn a_snippet_is_chosen_by_its_index_and_never_remembered() {
    let entries = snippet_entries(&sample_snippets(), Lang::EnUs, None);
    let mut palette = CommandPalette::new(Lang::EnUs, entries, vec!["snippets".into()]);
    assert_eq!(
        named(&mut palette, NamedKey::Enter),
        Some(Outcome::Run(Command::Snippet(0)))
    );
    typed(&mut palette, "disk");
    assert_eq!(
        palette.choose(0, ModifiersState::empty()),
        Some(Outcome::Run(Command::Snippet(1)))
    );
    assert_eq!(
        palette.recent_rank(palette.entry(&palette.matches()[0])),
        None
    );
}

#[test]
fn the_snippets_come_after_the_actions_and_before_the_tabs() {
    let mut ws = Workspace::new();
    let first = ws.allocate_id();
    ws.new_tab(first, Fake(Some("~/dev".into())));
    let found = entries(
        &ws,
        geometry(),
        &context(),
        Lang::EnUs,
        &Keybindings::default(),
        &sample_snippets(),
        None,
    );
    let kinds: Vec<&str> = found
        .iter()
        .map(|e| match e.command {
            Command::Action(_) | Command::Launch(_) => "action",
            Command::Mode(_) => "mode",
            Command::Snippet(_) => "snippet",
            Command::Tab(_) | Command::Pane(_) => "tab",
            Command::Secret(_) => "secret",
            Command::Startup(_) => "startup",
            Command::Bookmark(..) => "bookmark",
            Command::MoveTab(_) => "window",
            Command::Host(..) => "host",
        })
        .collect();
    let first_snippet = kinds.iter().position(|k| *k == "snippet").expect("listed");
    assert!(kinds[..first_snippet].iter().all(|k| *k == "action"));
    assert_eq!(&kinds[first_snippet..], ["snippet", "snippet", "tab"]);
    assert_eq!(
        found[first_snippet - 1].command,
        Command::Action(Action::Snippets),
        "the entry opening the snippets ends the actions"
    );
    let insert = &found[first_snippet - 1];
    assert_eq!(insert.label, "Insert a snippet");
    assert_eq!(insert.topic, Some(HelpTopic::Action(Action::Snippets)));
    assert_eq!(found[first_snippet].command, Command::Snippet(0));
}

#[test]
fn the_snippets_palette_lists_only_them_with_its_own_hint() {
    let entries = snippet_entries(&sample_snippets(), Lang::EnUs, None);
    let palette = CommandPalette::new(Lang::EnUs, entries, Vec::new())
        .with_placeholder(Msg::Action(ActionMsg::SnippetsPlaceholder));
    assert_eq!(labels(&palette), ["Deploy", "Disk usage"]);
    assert_eq!(
        palette.placeholder(),
        &Msg::Action(ActionMsg::SnippetsPlaceholder)
    );
    let all = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    assert_eq!(
        all.placeholder(),
        &Msg::Action(ActionMsg::PalettePlaceholder)
    );
}

#[test]
fn entries_list_actions_then_tabs_and_their_panes() {
    let mut ws = Workspace::new();
    let first = ws.allocate_id();
    ws.new_tab(first, Fake(Some("~/dev".into())));
    let second = ws.allocate_id();
    ws.new_tab(second, Fake(Some("htop".into())));
    let third = ws
        .split(Axis::Horizontal, geometry(), |_| {
            Some(Fake(Some("vim".into())))
        })
        .expect("split fits");

    let entries = entries(
        &ws,
        geometry(),
        &context(),
        Lang::EnUs,
        &linux_keys(&[]),
        &[],
        None,
    );
    let actions = entries
        .iter()
        .filter(|e| matches!(e.command, Command::Action(_)))
        .count();
    assert_eq!(entries.len(), actions + 4);
    assert_eq!(entries[0].label, "New tab");
    assert_eq!(entries[0].shortcut.as_deref(), Some("Ctrl+Shift+T"));
    assert_eq!(
        entries[0].description.as_deref(),
        Some("Opens a tab after the last one, with a new shell.")
    );
    assert_eq!(
        entries[0].topic,
        Some(HelpTopic::Action(Action::NewTab)),
        "an action opens its own help"
    );
    assert!(
        entries[actions..]
            .iter()
            .all(|e| e.description.is_none() && e.topic.is_none()),
        "tabs and panes have neither"
    );
    assert!(
        entries[actions..]
            .iter()
            .all(|e| e.group == PaletteGroup::Actions(ActionGroup::Tabs)),
        "listed with the tab actions"
    );
    let rest: Vec<(&str, Command, Option<&str>)> = entries[actions..]
        .iter()
        .map(|e| (e.label.as_str(), e.command.clone(), e.shortcut.as_deref()))
        .collect();
    assert_eq!(
        rest,
        [
            ("Tab 1: ~/dev", Command::Tab(0), Some("Alt+1")),
            // The tab title follows its active pane, the one split off.
            ("Tab 2: vim", Command::Tab(1), Some("Alt+2")),
            ("Tab 2 > pane 1: htop", Command::Pane(second), None),
            ("Tab 2 > pane 2: vim", Command::Pane(third), None),
        ]
    );
    // Pane entries are found by their program.
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    typed(&mut palette, "htop");
    assert_eq!(
        palette.choose(0, ModifiersState::empty()),
        Some(Outcome::Run(Command::Pane(second)))
    );
}

/// A window with a pane allowing nothing, an empty clipboard and the default
/// font size.
fn context() -> Context {
    Context {
        compare_with_marked: false,
        comparisons: 0,
        comparing: false,
        pane: Some(PaneContext::default()),
        paste: false,
        font_size: 12.0,
        default_font_size: 12.0,
        any_pane_font_changed: false,
        quick: false,
        assistant: false,
        reopen: false,
        move_to_new_window: false,
        move_to_window: false,
    }
}

fn actions<P: TitleSource>(workspace: &Workspace<P>, context: &Context) -> Vec<Action> {
    entries(
        workspace,
        geometry(),
        context,
        Lang::EnUs,
        &Keybindings::default(),
        &[],
        None,
    )
    .into_iter()
    .filter_map(|e| match e.command {
        Command::Action(action) => Some(action),
        _ => None,
    })
    .collect()
}

fn single_pane() -> Workspace<Fake> {
    let mut ws = Workspace::new();
    let id = ws.allocate_id();
    ws.new_tab(id, Fake(None));
    ws
}

#[test]
fn a_lone_pane_with_nothing_to_act_on_offers_only_what_it_can_do() {
    assert_eq!(
        actions(&single_pane(), &context()),
        [
            Action::NewTab,
            Action::CloseTab,
            Action::RenameTab,
            Action::TabColor(TabColorChoice::Named(NamedTabColor::Red)),
            Action::TabColor(TabColorChoice::Named(NamedTabColor::Green)),
            Action::TabColor(TabColorChoice::Named(NamedTabColor::Yellow)),
            Action::TabColor(TabColorChoice::Named(NamedTabColor::Blue)),
            Action::TabColor(TabColorChoice::Named(NamedTabColor::Magenta)),
            Action::TabColor(TabColorChoice::Named(NamedTabColor::Cyan)),
            Action::TabColor(TabColorChoice::Custom),
            Action::TabIcon(Some(TabIcon::Shell)),
            Action::TabIcon(Some(TabIcon::Editor)),
            Action::TabIcon(Some(TabIcon::Ssh)),
            Action::TabIcon(Some(TabIcon::Docker)),
            Action::TabIcon(Some(TabIcon::Kubernetes)),
            Action::TabIcon(Some(TabIcon::Git)),
            Action::TabIcon(Some(TabIcon::Python)),
            Action::TabIcon(Some(TabIcon::Rust)),
            Action::TabIcon(Some(TabIcon::Javascript)),
            Action::TabIcon(Some(TabIcon::Java)),
            Action::TabIcon(Some(TabIcon::Database)),
            Action::TabIcon(Some(TabIcon::Build)),
            Action::TabIcon(Some(TabIcon::Packages)),
            Action::TabIcon(Some(TabIcon::Files)),
            Action::TabIcon(Some(TabIcon::Pager)),
            Action::TabIcon(Some(TabIcon::Monitor)),
            Action::TabIcon(Some(TabIcon::Network)),
            Action::TabIcon(Some(TabIcon::Assistant)),
            Action::TabIcon(Some(TabIcon::Program)),
            Action::NewTabGroup,
            Action::ClosePane,
            Action::SplitRight,
            Action::SplitDown,
            Action::TogglePanePrivate,
            Action::ToggleTabPrivate,
            Action::OpenHistory,
            Action::Hints,
            Action::CopyMode,
            Action::FontSizeIncrease,
            Action::FontSizeDecrease,
            Action::OpenSettings,
            Action::ToggleHelp,
            Action::ShowShortcuts,
            Action::ShowWelcome,
            Action::ShowOnboarding,
            Action::Changelog,
            Action::Restart,
            Action::NewWindow,
            Action::ToggleFullscreen,
            Action::TogglePresentationMode,
            Action::Quit,
            Action::Snippets,
        ]
    );
}

#[test]
fn only_the_quick_terminal_offers_to_quit_it() {
    let quick = Context {
        quick: true,
        ..context()
    };
    let offered = actions(&single_pane(), &quick);
    // Next to the action that only hides it.
    assert!(offered.ends_with(&[Action::Quit, Action::QuitQuickTerminal, Action::Snippets]));
    assert!(!actions(&single_pane(), &context()).contains(&Action::QuitQuickTerminal));
}

#[test]
fn the_restart_action_is_filterable_without_a_shortcut_and_remembered() {
    let all = entries(
        &single_pane(),
        geometry(),
        &context(),
        Lang::EnUs,
        &Keybindings::default(),
        &[],
        None,
    );
    let restart = all
        .iter()
        .find(|e| matches!(e.command, Command::Action(Action::Restart)))
        .expect("offered");
    assert_eq!(restart.label, "Restart Graphene");
    assert_eq!(restart.shortcut, None);
    assert!(restart.description.is_some());
    let mut palette = CommandPalette::new(Lang::EnUs, all.clone(), Vec::new());
    typed(&mut palette, "restart");
    assert_eq!(labels(&palette), ["Restart Graphene"]);
    assert_eq!(
        named(&mut palette, NamedKey::Enter),
        Some(Outcome::Run(Command::Action(Action::Restart)))
    );
    assert_eq!(remember(&[], Action::Restart), ["restart"]);
    let palette = CommandPalette::new(Lang::EnUs, all, vec!["restart".to_owned()]);
    assert_eq!(labels(&palette)[0], "Restart Graphene");
}

#[test]
fn the_version_log_and_restart_are_offered_in_every_window() {
    for quick in [false, true] {
        let context = Context { quick, ..context() };
        let offered = actions(&single_pane(), &context);
        assert!(offered.contains(&Action::Changelog), "{quick}");
        assert!(offered.contains(&Action::Restart), "{quick}");
    }
}

#[test]
fn rename_tab_needs_a_tab() {
    assert!(available(
        Action::RenameTab,
        &single_pane(),
        geometry(),
        &context()
    ));
    assert!(!available(
        Action::RenameTab,
        &Workspace::<Fake>::new(),
        geometry(),
        &context()
    ));
}

#[test]
fn tab_and_pane_actions_follow_the_workspace() {
    let mut ws = single_pane();
    let id = ws.allocate_id();
    ws.new_tab(id, Fake(None));
    ws.split(Axis::Horizontal, geometry(), |_| Some(Fake(None)))
        .expect("split fits");
    let shown = actions(&ws, &context());
    for action in [
        Action::NextTab,
        Action::PreviousTab,
        Action::NextPane,
        Action::PreviousPane,
        Action::FocusPane(Direction::Left),
        Action::ResizePane(Direction::Left),
        Action::ToggleZoom,
        Action::ToggleBroadcastAll,
        Action::TogglePanePrivate,
        Action::ToggleTabPrivate,
        Action::EqualisePanes,
        Action::DetachPane,
    ] {
        assert!(shown.contains(&action), "{action:?} is missing");
    }
    // The active pane is the right one of a side by side split.
    for action in [
        Action::FocusPane(Direction::Right),
        Action::FocusPane(Direction::Up),
        Action::ResizePane(Direction::Down),
    ] {
        assert!(!shown.contains(&action), "{action:?} is shown");
    }
    // The right edge is the window boundary, so resizing right uses the divider
    // on the pane's opposite side.
    assert!(shown.contains(&Action::ResizePane(Direction::Right)));
    // A zoomed pane cannot be resized.
    assert!(ws.toggle_zoom());
    assert!(!actions(&ws, &context()).contains(&Action::ResizePane(Direction::Left)));
}

#[test]
fn split_is_left_out_when_the_pane_is_too_small() {
    let ws = single_pane();
    let narrow = Geometry {
        area: Rect::from_size(40, 600),
        ..geometry()
    };
    assert!(!available(Action::SplitRight, &ws, narrow, &context()));
    assert!(available(Action::SplitDown, &ws, narrow, &context()));
}

#[test]
fn font_size_actions_follow_the_limits_and_the_resized_panes() {
    let ws = single_pane();
    let at = |font_size| Context {
        font_size,
        ..context()
    };
    let shown = actions(&ws, &at(MAX_FONT_SIZE));
    assert!(!shown.contains(&Action::FontSizeIncrease));
    assert!(shown.contains(&Action::FontSizeDecrease));
    assert!(shown.contains(&Action::FontSizeReset));
    let shown = actions(&ws, &at(MIN_FONT_SIZE));
    assert!(shown.contains(&Action::FontSizeIncrease));
    assert!(!shown.contains(&Action::FontSizeDecrease));
    // Resetting them all is offered once a pane was resized.
    assert!(!actions(&ws, &context()).contains(&Action::FontSizeResetAll));
    let resized = Context {
        any_pane_font_changed: true,
        ..context()
    };
    assert!(actions(&ws, &resized).contains(&Action::FontSizeResetAll));
}

#[test]
fn the_export_entry_counts_the_selected_blocks() {
    let with = |export| Context {
        pane: Some(PaneContext {
            export,
            ..PaneContext::default()
        }),
        ..context()
    };
    let label = |export| {
        i18n::text(
            Lang::EnUs,
            &action_label(Action::ExportBlock, &with(export)),
        )
    };
    assert_eq!(label(1).into_string(), "Export block…");
    assert_eq!(label(3).into_string(), "Export 3 blocks…");
}

#[test]
fn pane_and_clipboard_actions_follow_the_context() {
    let ws = single_pane();
    let everything = PaneContext {
        compare: true,
        compare_previous: true,
        mark_for_compare: true,
        stop_watch: true,
        watch_block: true,
        reconnect: true,
        assistant_explain: true,
        assistant_fix: true,
        copy: true,
        copy_command: true,
        copy_output: true,
        export: 1,
        previous_block: true,
        next_block: true,
        select_all_blocks: true,
        clear_block_selection: true,
        toggle_fold: true,
        toggle_fold_all: true,
        rerun: true,
        toggle_bookmark: true,
        structured_view: true,
        filter: true,
        name_bookmark: true,
        previous_bookmark: true,
        next_bookmark: true,
        list_bookmarks: true,
        scroll_page_up: true,
        scroll_page_down: true,
        scroll_to_top: true,
        scroll_to_bottom: true,
        search: true,
        create_trigger: true,
    };
    let full = Context {
        pane: Some(everything),
        paste: true,
        compare_with_marked: true,
        assistant: true,
        reopen: true,
        move_to_new_window: true,
        move_to_window: true,
        ..context()
    };
    let shown = actions(&ws, &full);
    for action in Action::ALL {
        let expected = !matches!(
            action,
            Action::NextTab
                | Action::PreviousTab
                | Action::MoveTabLeft
                | Action::MoveTabRight
                | Action::NextPane
                | Action::PreviousPane
                | Action::FocusPane(_)
                | Action::ResizePane(_)
                | Action::ToggleZoom
                | Action::ToggleBroadcastAll
                | Action::EqualisePanes
                | Action::DetachPane
                | Action::FontSizeReset
                | Action::FontSizeResetAll
                | Action::TabColor(TabColorChoice::Default)
                | Action::TabIcon(None)
                // The shown tab is in no group.
                | Action::RemoveTabFromGroup
                | Action::RenameTabGroup
                | Action::CollapseTabGroup
                | Action::UngroupTabs
                | Action::TabGroupColor(_)
                | Action::QuitQuickTerminal
                | Action::CopyMove(_)
                | Action::CopySelect(_)
                | Action::CopyExtend(_)
        );
        assert_eq!(shown.contains(&action), expected, "{action:?}");
    }
    // Without a pane, there is nothing to paste into.
    let off = Context {
        assistant: false,
        ..full
    };
    assert!(!available(Action::ToggleAssistant, &ws, geometry(), &off));
    let no_pane = Context { pane: None, ..full };
    assert!(!available(Action::Paste, &ws, geometry(), &no_pane));
}

#[test]
fn creating_a_trigger_needs_a_text_selection() {
    let ws = single_pane();
    for create_trigger in [false, true] {
        let context = Context {
            pane: Some(PaneContext {
                create_trigger,
                ..PaneContext::default()
            }),
            ..context()
        };
        let shown = actions(&ws, &context).contains(&Action::CreateTrigger);
        assert_eq!(shown, create_trigger);
    }
}

#[test]
fn pane_context_of_an_empty_session_allows_the_search_and_the_navigation() {
    let session = Session::new(1000);
    // A navigation selects the current block, the only one.
    let search = PaneContext {
        search: true,
        previous_block: true,
        next_block: true,
        ..PaneContext::default()
    };
    let context = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::default(),
        false,
    );
    assert_eq!(context, search);
    let context = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::default(),
        true,
    );
    assert_eq!(
        context,
        PaneContext {
            assistant_explain: true,
            copy: true,
            ..search
        }
    );
    // Once selected, it stays selected either way.
    let current = Some(session.timeline.current().id);
    let context = PaneContext::read(
        &session.timeline,
        &session.term,
        &current.map_or_else(BlockSelection::default, BlockSelection::single),
        false,
    );
    assert!(!context.previous_block && !context.next_block);
}

#[test]
fn pane_context_has_no_search_on_the_alternate_screen() {
    let mut session = Session::new(1000);
    session.feed("\x1b[?1049h");
    let pane = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::default(),
        false,
    );
    assert!(!pane.search);
    let full = Context {
        pane: Some(pane),
        ..context()
    };
    assert!(!available(
        Action::OpenSearch,
        &single_pane(),
        geometry(),
        &full
    ));
}

#[test]
fn pane_context_follows_the_blocks_and_the_selected_one() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("one", &["1"], 0);
    session.command("two", &["2"], 0);
    session.feed("$ ");
    let (timeline, term) = (&session.timeline, &session.term);
    let first = timeline.blocks()[0].id;
    let last = timeline.blocks()[1].id;

    let none = PaneContext::read(timeline, term, &BlockSelection::default(), false);
    assert!(!none.copy);
    assert!(none.copy_command && none.copy_output);
    assert!(none.toggle_fold && none.toggle_fold_all);
    // Without a selected block, a navigation selects the last one.
    assert!(none.previous_block && none.next_block);

    let on_last = PaneContext::read(timeline, term, &BlockSelection::single(last), false);
    assert!(on_last.copy);
    // The current block comes after the last finished one.
    assert!(on_last.previous_block && on_last.next_block);
    let on_first = PaneContext::read(timeline, term, &BlockSelection::single(first), false);
    assert!(!on_first.previous_block && on_first.next_block);
    let current = timeline.current().id;
    let on_current = PaneContext::read(timeline, term, &BlockSelection::single(current), false);
    assert!(on_current.previous_block && !on_current.next_block);
    // At the prompt, the current block has nothing to copy but folds.
    assert!(!on_current.copy_command && !on_current.copy_output);
    assert!(on_current.toggle_fold);
    assert!(!on_current.previous_bookmark && !on_current.next_bookmark);
}

#[test]
fn pane_context_offers_the_bookmark_actions_that_have_an_effect() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("one", &["1"], 0);
    session.command("two", &["2"], 0);
    session.feed("$ ");
    let (first, current) = (BlockId(0), session.timeline.current().id);
    let read = |session: &Session, selection: &BlockSelection| {
        PaneContext::read(&session.timeline, &session.term, selection, false)
    };
    let none = read(&session, &BlockSelection::default());
    assert!(none.name_bookmark);
    assert!(none.toggle_bookmark && !none.previous_bookmark && !none.next_bookmark);
    session.timeline.add_bookmark(first);
    let marked = read(&session, &BlockSelection::default());
    assert!(marked.previous_bookmark && !marked.next_bookmark);
    assert!(!none.list_bookmarks && marked.list_bookmarks);
    let on_first = read(&session, &BlockSelection::single(first));
    assert!(!on_first.previous_bookmark && !on_first.next_bookmark);
    // The prompt cannot be marked.
    assert!(!read(&session, &BlockSelection::single(current)).toggle_bookmark);
    assert!(!read(&session, &BlockSelection::single(current)).name_bookmark);
}

#[test]
fn pane_context_copies_the_command_of_a_selected_running_block() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("one", &["1"], 0);
    session.feed(&format!("$ make\r\n{}building\r\n", start("make")));
    let (timeline, term) = (&session.timeline, &session.term);
    let current = timeline.current().id;
    let running = PaneContext::read(timeline, term, &BlockSelection::single(current), false);
    assert!(running.copy_command && !running.copy_output);
    assert!(running.toggle_fold);
}

#[test]
fn pane_context_scrolls_only_where_there_is_room() {
    let mut session = Session::sized(20, 5, 1000);
    for name in ["a", "b", "c", "d", "e", "f"] {
        session.command(name, &["1", "2", "3"], 0);
    }
    session.feed("$ ");
    let at_rest = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::default(),
        false,
    );
    assert!(at_rest.scroll_page_up && at_rest.scroll_to_top);
    assert!(!at_rest.scroll_page_down && !at_rest.scroll_to_bottom);

    session.timeline.scroll = 2;
    let scrolled = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::default(),
        false,
    );
    assert!(scrolled.scroll_page_up && scrolled.scroll_to_top);
    assert!(scrolled.scroll_page_down && scrolled.scroll_to_bottom);

    session.timeline.scroll = usize::MAX;
    let at_top = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::default(),
        false,
    );
    assert!(!at_top.scroll_page_up && !at_top.scroll_to_top);
    assert!(at_top.scroll_page_down && at_top.scroll_to_bottom);
}

#[test]
fn pane_context_reads_several_selected_blocks() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("a", &[], 0);
    session.command("b", &["2"], 0);
    session.command("c", &[], 0);
    session.feed("$ ");
    let mut selection = BlockSelection::default();
    for id in [0, 1] {
        selection.press(&session.timeline, BlockId(id), false, true);
    }
    let context = PaneContext::read(&session.timeline, &session.term, &selection, false);
    // One of the two has an output; the navigation goes back to one block.
    assert!(context.copy && context.copy_command && context.copy_output);
    assert!(context.previous_block && context.next_block);
}

#[test]
fn pane_context_pages_through_a_selected_block_cut_by_its_cap() {
    let mut session = Session::sized(20, 5, 1000);
    let output: Vec<String> = (0..20).map(|n| n.to_string()).collect();
    let output: Vec<&str> = output.iter().map(String::as_str).collect();
    session.command("long", &output, 0);
    session.feed("$ ");
    let id = session.timeline.blocks()[0].id;
    assert!(view::can_scroll(&session.timeline, &session.term, id, 5));

    let at_bottom = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::single(id),
        false,
    );
    assert!(at_bottom.scroll_page_up);
    assert!(!at_bottom.scroll_page_down);

    session
        .timeline
        .block_mut(id)
        .expect("finished block")
        .scroll = usize::MAX;
    // At the top of the output, a page up still moves the history.
    let top_of_output = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::single(id),
        false,
    );
    assert!(top_of_output.scroll_page_up);

    session.timeline.scroll = usize::MAX;
    let at_top = PaneContext::read(
        &session.timeline,
        &session.term,
        &BlockSelection::single(id),
        false,
    );
    assert!(!at_top.scroll_page_up);
    assert!(at_top.scroll_page_down);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("graphene-palette-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn recent_path_prefers_xdg_state_home() {
    let path = recent_path_from(Some("/state".into()), Some("/home/u".into()));
    assert_eq!(path, Some(PathBuf::from("/state/graphene/palette-recent")));
    #[cfg(target_os = "macos")]
    let fallback = PathBuf::from("/home/u/Library/Application Support/graphene/palette-recent");
    #[cfg(not(target_os = "macos"))]
    let fallback = PathBuf::from("/home/u/.local/state/graphene/palette-recent");
    let path = recent_path_from(Some("relative".into()), Some("/home/u".into()));
    assert_eq!(path, Some(fallback));
    assert_eq!(recent_path_from(None, None), None);
}

#[test]
fn recent_file_round_trips_and_is_capped() {
    let dir = TempDir::new("round-trip");
    let file = dir.0.join("graphene").join(RECENT_FILE);
    assert!(load_recent(&file).is_empty(), "missing file");

    let mut recent = Vec::new();
    for action in Action::ALL.into_iter().chain(Action::ALL) {
        recent = remember(&recent, action);
    }
    // Each action once, the last run first.
    assert_eq!(recent.len(), Action::ALL.len());
    assert_eq!(recent[0], Action::ALL[Action::ALL.len() - 1].id());
    let many: Vec<String> = (0..MAX_RECENT + 16)
        .map(|i| format!("action_{i}"))
        .collect();
    save_recent(&file, &many).expect("saved");
    let loaded = load_recent(&file);
    assert_eq!(loaded.len(), MAX_RECENT);
    assert_eq!(loaded, many[..MAX_RECENT]);
    assert_eq!(remember(&loaded, Action::Copy).len(), MAX_RECENT);

    save_recent(&file, &recent).expect("saved");
    assert_eq!(load_recent(&file), recent);
}

#[test]
fn unreadable_recent_file_is_an_empty_list() {
    let dir = TempDir::new("unreadable");
    // A directory cannot be read as a file.
    assert!(load_recent(&dir.0).is_empty());
    let file = dir.0.join(RECENT_FILE);
    std::fs::write(&file, [0xff, 0xfe, b'\n']).expect("written");
    assert!(load_recent(&file).is_empty());
}

fn described(label: &str, action: Action, description: &str) -> Entry {
    Entry {
        description: Some(UiText::user(description)),
        topic: Some(HelpTopic::Action(action)),
        ..entry(label, action)
    }
}

#[test]
fn f1_opens_the_help_of_the_selected_entry_or_of_the_palette() {
    let tab = Entry {
        command: Command::Tab(0),
        ..entry("Tab 1: ~", Action::Copy)
    };
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![described("Split right", Action::SplitRight, "Splits"), tab],
        Vec::new(),
    );
    assert_eq!(
        named(&mut palette, NamedKey::F1),
        Some(Outcome::Help(HelpTopic::Action(Action::SplitRight)))
    );
    assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
    assert_eq!(
        named(&mut palette, NamedKey::F1),
        Some(Outcome::Help(HelpTopic::Action(Action::CommandPalette))),
        "a tab has no help of its own"
    );
    typed(&mut palette, "zzz");
    assert_eq!(
        palette.help(),
        Outcome::Help(HelpTopic::Action(Action::CommandPalette)),
        "nor has no match"
    );
    assert_eq!(palette.query(), "zzz", "F1 does not edit the query");
}

#[test]
fn a_secret_keyword_puts_its_entry_first_and_selected() {
    let mut palette = CommandPalette::new(
        Lang::Fr,
        vec![
            entry("Copy", Action::Copy),
            entry("Quit Graphene", Action::Quit),
        ],
        Vec::new(),
    );
    typed(&mut palette, "Graphene");
    assert_eq!(labels(&palette), ["Graphene", "Quit Graphene"]);
    assert_eq!(palette.matches()[0].indices, Vec::<usize>::new());
    assert_eq!(palette.selected(), 0);
    assert_eq!(
        named(&mut palette, NamedKey::Enter),
        Some(Outcome::Run(Command::Secret(Secret::Graphene)))
    );

    let mut palette = CommandPalette::new(Lang::Fr, Vec::new(), Vec::new());
    typed(&mut palette, " 42 ");
    assert_eq!(
        labels(&palette),
        ["La grande question sur la vie, l'univers et le reste"]
    );
    assert_eq!(
        palette.choose(0, ModifiersState::empty()),
        Some(Outcome::Run(Command::Secret(Secret::Answer)))
    );
}

#[test]
fn secret_entries_are_hidden_from_other_queries() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![entry("Quit Graphene", Action::Quit)],
        Vec::new(),
    );
    assert_eq!(labels(&palette), ["Quit Graphene"]);
    typed(&mut palette, "graph");
    assert_eq!(labels(&palette), ["Quit Graphene"]);
    typed(&mut palette, "ene");
    assert_eq!(labels(&palette), ["Graphene", "Quit Graphene"]);
    named(&mut palette, NamedKey::Backspace);
    assert_eq!(labels(&palette), ["Quit Graphene"]);

    let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    typed(&mut palette, "4");
    assert!(palette.matches().is_empty());
    assert_eq!(palette.choose(0, ModifiersState::empty()), None);
    typed(&mut palette, "2");
    assert_eq!(labels(&palette), ["The Answer to the Ultimate Question"]);
}

#[test]
fn a_secret_entry_is_never_a_recent_action() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![entry("Copy", Action::Copy)],
        vec!["copy".to_owned()],
    );
    typed(&mut palette, "marmotz");
    let found = &palette.matches()[0];
    assert_eq!(
        palette.entry(found).command,
        Command::Secret(Secret::Author)
    );
    assert_eq!(palette.recent_rank(palette.entry(found)), None);
    assert_eq!(palette.recent(), ["copy"]);
}

#[test]
fn the_startup_list_holds_the_session_the_layouts_and_the_empty_window() {
    let layouts = ["dev".to_owned(), "ops".to_owned()];
    let commands = |session| {
        startup_entries(Lang::EnUs, session, &layouts)
            .iter()
            .map(|entry| entry.command.clone())
            .collect::<Vec<_>>()
    };
    let all = [
        StartupChoice::LastSession,
        StartupChoice::Layout(0),
        StartupChoice::Layout(1),
        StartupChoice::EmptyWindow,
    ]
    .map(Command::Startup);
    assert_eq!(commands(true), all);
    assert_eq!(commands(false), all[1..]);
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        startup_entries(Lang::EnUs, false, &layouts),
        Vec::new(),
    );
    assert_eq!(
        palette.key(&Key::Named(NamedKey::Enter), None, ModifiersState::empty()),
        Some(Outcome::Run(Command::Startup(StartupChoice::Layout(0))))
    );
}

#[test]
fn layouts_and_profiles_have_their_entries_shortcuts_and_recency() {
    let shortcuts = std::collections::BTreeMap::from([(
        "Ctrl+Alt+W".to_owned(),
        "new_tab_profile:work".to_owned(),
    )]);
    let keys = Keybindings::for_platform(Platform::Linux, &shortcuts, &Default::default());
    let entries = launch_entries(
        Lang::EnUs,
        &keys,
        &["work".to_owned()],
        &["dev".to_owned()],
        |action| action != Action::SplitDown,
    );
    let found: Vec<(&str, Option<&str>)> = entries
        .iter()
        .map(|e| (e.label.as_str(), e.shortcut.as_deref()))
        .collect();
    assert_eq!(
        found,
        [
            ("Open layout: dev", None),
            ("New tab: work", Some("Ctrl+Alt+W")),
            ("Split right: work", None),
            ("Save as layout", None),
        ]
    );

    // A recent launch comes first.
    let launch = Launch::OpenLayout("dev".into());
    let entries = launch_entries(
        Lang::EnUs,
        &Keybindings::default(),
        &[],
        &["abc".to_owned(), "dev".to_owned()],
        |_| true,
    );
    let recent = remember(&[], launch.clone());
    assert_eq!(recent, ["open_layout:dev"]);
    let palette = CommandPalette::new(Lang::EnUs, entries, recent);
    assert_eq!(
        palette.entry(&palette.matches()[0]).command,
        Command::Launch(launch)
    );
}

#[test]
fn modes_have_entries_with_their_first_sequence_and_are_remembered() {
    let shortcuts = BTreeMap::from([("Ctrl+A R".to_owned(), "switch_mode:resize".to_owned())]);
    let mut modes = ModeTables::new();
    modes
        .entry("git".to_owned())
        .or_default()
        .insert("S".to_owned(), "new_tab".to_owned());
    let keybindings = Keybindings::for_platform(Platform::Linux, &shortcuts, &modes);
    let entries = mode_entries(Lang::EnUs, &keybindings);
    let found = |name: &str| {
        entries
            .iter()
            .find(|entry| entry.command == Command::Mode(name.to_owned()))
            .expect("listed")
    };
    assert_eq!(found("resize").label.as_str(), "Enter Resize mode");
    assert_eq!(found("resize").shortcut.as_deref(), Some("Ctrl+A R"));
    assert_eq!(found("git").label.as_str(), "Enter git mode");
    assert_eq!(found("git").shortcut, None);

    let recent = remember_mode(&["copy".to_owned()], "git");
    assert_eq!(recent, ["switch_mode:git", "copy"]);
    let mut palette = CommandPalette::new(Lang::EnUs, entries, recent);
    assert_eq!(labels(&palette)[0], "Enter git mode");
    typed(&mut palette, "resize");
    assert_eq!(labels(&palette), ["Enter Resize mode"]);
    assert_eq!(
        palette.choose(0, ModifiersState::empty()),
        Some(Outcome::Run(Command::Mode("resize".to_owned())))
    );
}

#[test]
fn inserted_text_edits_the_query_at_the_caret_and_filters_again() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    palette.insert("cpy");
    palette.insert("\n");
    assert_eq!(palette.query(), "cpy", "control characters are left out");
    let key = |palette: &mut CommandPalette, key, mods| {
        assert_eq!(palette.key(&Key::Named(key), None, mods), None);
    };
    key(&mut palette, NamedKey::Home, ModifiersState::empty());
    key(&mut palette, NamedKey::ArrowRight, ModifiersState::empty());
    palette.insert("o");
    assert_eq!(palette.query(), "copy");
    assert_eq!(labels(&palette), ["Copy"]);
    key(&mut palette, NamedKey::End, ModifiersState::SHIFT);
    palette.edit(|query| query.insert("zzz"));
    assert_eq!(palette.query(), "cozzz");
    assert!(labels(&palette).is_empty());
}

#[test]
fn cmd_with_up_or_down_leaves_the_selected_entry() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    let none = ModifiersState::empty();
    palette.key(
        &Key::Named(NamedKey::ArrowDown),
        None,
        ModifiersState::SUPER,
    );
    assert_eq!(palette.selected(), 0);
    palette.key(&Key::Named(NamedKey::ArrowDown), None, none);
    assert_eq!(palette.selected(), 1);
    palette.key(&Key::Named(NamedKey::ArrowUp), None, ModifiersState::SUPER);
    assert_eq!(palette.selected(), 1);
}

#[test]
fn the_assistant_actions_need_the_assistant_and_something_to_ask_about() {
    let ws = single_pane();
    let asked = [
        Action::AssistantExplain,
        Action::AssistantFix,
        Action::AssistantSuggest,
    ];
    let off = Context {
        pane: Some(PaneContext {
            assistant_explain: true,
            assistant_fix: true,
            ..PaneContext::default()
        }),
        assistant: false,
        ..context()
    };
    let empty = Context {
        pane: Some(PaneContext::default()),
        assistant: true,
        ..context()
    };
    for action in asked {
        assert!(!available(action, &ws, geometry(), &off));
    }
    assert!(!available(
        Action::AssistantExplain,
        &ws,
        geometry(),
        &empty
    ));
    assert!(!available(Action::AssistantFix, &ws, geometry(), &empty));
    assert!(available(Action::AssistantSuggest, &ws, geometry(), &empty));
}

#[test]
fn moving_a_tab_is_offered_only_where_it_can_go() {
    let ws = single_pane();
    let listed = |new_window, window| {
        let context = Context {
            move_to_new_window: new_window,
            move_to_window: window,
            ..context()
        };
        let shown = actions(&ws, &context);
        (
            shown.contains(&Action::MoveTabToNewWindow),
            shown.contains(&Action::MoveTabToWindow),
        )
    };
    assert_eq!(listed(false, false), (false, false));
    assert_eq!(listed(true, false), (true, false));
    assert_eq!(listed(false, true), (false, true));
    assert_eq!(listed(true, true), (true, true));
}

#[test]
fn the_list_of_windows_names_each_and_counts_its_tabs() {
    let windows = [
        OtherWindow {
            window: WindowId(4),
            title: "~/dev".into(),
            tabs: 1,
        },
        OtherWindow {
            window: WindowId(7),
            title: String::new(),
            tabs: 3,
        },
    ];
    let listed: Vec<(Command, String)> = window_entries(&windows, Lang::EnUs)
        .into_iter()
        .map(|entry| (entry.command, entry.label.into_string()))
        .collect();
    let plain = |label: &str| label.replace(['\u{2068}', '\u{2069}'], "");
    let listed: Vec<(Command, String)> = listed
        .into_iter()
        .map(|(command, label)| (command, plain(&label)))
        .collect();
    assert_eq!(
        listed,
        [
            (Command::MoveTab(WindowId(4)), "~/dev (1 tab)".to_owned()),
            (
                Command::MoveTab(WindowId(7)),
                "Untitled window (3 tabs)".to_owned()
            ),
        ]
    );
}

/// The group of each match, with its label.
fn listed(palette: &CommandPalette) -> Vec<(Option<PaletteGroup>, &str)> {
    palette
        .matches()
        .iter()
        .map(|found| (found.section, palette.entry(found).label.as_str()))
        .collect()
}

fn grouped_palette(recent: &[Action]) -> CommandPalette {
    let entries = vec![
        entry("Copy", Action::Copy),
        entry("New tab", Action::NewTab),
        Entry {
            group: PaletteGroup::Snippets,
            ..entry("A snippet", Action::Snippets)
        },
        entry("Split right", Action::SplitRight),
        entry("Close tab", Action::CloseTab),
    ];
    let recent = recent.iter().map(|action| action.id()).collect();
    CommandPalette::new(Lang::EnUs, entries, recent).grouped()
}

#[test]
fn a_grouped_palette_lists_the_recent_actions_then_each_group() {
    let palette = grouped_palette(&[Action::SplitRight, Action::Copy]);
    let tabs = Some(PaletteGroup::Actions(ActionGroup::Tabs));
    let recent = Some(PaletteGroup::Recent);
    assert_eq!(
        listed(&palette),
        [
            (recent, "Split right"),
            (recent, "Copy"),
            (tabs, "New tab"),
            (tabs, "Close tab"),
            (
                Some(PaletteGroup::Actions(ActionGroup::Panes)),
                "Split right"
            ),
            (Some(PaletteGroup::Actions(ActionGroup::Clipboard)), "Copy"),
            (Some(PaletteGroup::Snippets), "A snippet"),
        ]
    );

    // Without recent actions, there is no recent group.
    let palette = grouped_palette(&[]);
    assert_eq!(palette.matches()[0].section, tabs);
    assert_eq!(palette.matches().len(), 5);
}

#[test]
fn the_recent_group_holds_five_actions_at_most() {
    let actions = [
        Action::Copy,
        Action::Paste,
        Action::NewTab,
        Action::CloseTab,
        Action::SplitRight,
        Action::SplitDown,
        Action::Quit,
    ];
    let entries = actions.iter().map(|&a| entry(&a.id(), a)).collect();
    let recent = actions.iter().rev().map(|action| action.id()).collect();
    let palette = CommandPalette::new(Lang::EnUs, entries, recent).grouped();
    let shown: Vec<&str> = listed(&palette)
        .into_iter()
        .filter(|(section, _)| *section == Some(PaletteGroup::Recent))
        .map(|(_, label)| label)
        .collect();
    let expected: Vec<String> = actions
        .iter()
        .rev()
        .take(RECENT_SHOWN)
        .map(|action| action.id())
        .collect();
    assert_eq!(shown, expected);
    assert_eq!(palette.matches().len(), RECENT_SHOWN + actions.len());
}

#[test]
fn a_typed_query_gives_a_flat_list_and_clearing_it_the_groups() {
    let mut palette = grouped_palette(&[Action::Copy]);
    let groups = listed(&palette).len();
    typed(&mut palette, "c");
    assert!(
        palette
            .matches()
            .iter()
            .all(|found| found.section.is_none())
    );
    assert_eq!(labels(&palette), ["Copy", "Close tab"]);
    named(&mut palette, NamedKey::Backspace);
    assert_eq!(listed(&palette).len(), groups);
}

#[test]
fn the_selection_of_a_grouped_palette_runs_through_entries_only() {
    let mut palette = grouped_palette(&[Action::Copy]);
    named(&mut palette, NamedKey::ArrowDown);
    assert_eq!(
        named(&mut palette, NamedKey::Enter),
        Some(Outcome::Run(Command::Action(Action::NewTab)))
    );
    named(&mut palette, NamedKey::ArrowUp);
    named(&mut palette, NamedKey::ArrowUp);
    assert_eq!(palette.selected(), palette.matches().len() - 1);
}

#[test]
fn the_entries_belong_to_the_group_of_what_they_open() {
    let snippets = sample_snippets();
    let snippet = &snippet_entries(&snippets, Lang::EnUs, None)[0];
    assert_eq!(snippet.group, PaletteGroup::Snippets);
    let keys = linux_keys(&[]);
    let launch = launch_entries(Lang::EnUs, &keys, &[], &[], |_| true);
    assert!(
        launch
            .iter()
            .all(|entry| entry.group == PaletteGroup::Launch)
    );
    let modes = mode_entries(Lang::EnUs, &keys);
    assert!(!modes.is_empty());
    assert!(modes.iter().all(|entry| entry.group == PaletteGroup::Modes));
    let startup = startup_entries(Lang::EnUs, true, &[]);
    assert!(
        startup
            .iter()
            .all(|entry| entry.group == PaletteGroup::Launch)
    );
}

#[test]
fn removing_the_tab_color_is_offered_to_a_colored_tab_only() {
    let default = Action::TabColor(TabColorChoice::Default);
    let mut workspace = single_pane();
    assert!(!actions(&workspace, &context()).contains(&default));
    workspace.set_tab_color(0, Some(TabColor::Named(NamedTabColor::Red)));
    assert!(actions(&workspace, &context()).contains(&default));
}

#[test]
fn the_automatic_icon_is_offered_to_a_tab_with_a_manual_one_only() {
    let automatic = Action::TabIcon(None);
    let mut workspace = single_pane();
    assert!(!actions(&workspace, &context()).contains(&automatic));
    workspace.set_tab_icon(0, Some(TabIcon::Git));
    assert!(actions(&workspace, &context()).contains(&automatic));
}

#[test]
fn a_grouped_tab_offers_the_actions_of_its_group() {
    let mut ws = single_pane();
    let id = ws.allocate_id();
    ws.new_tab(id, Fake(None));
    ws.create_group(0, "api").expect("a group");
    ws.select(0);
    let context = context();
    for action in [
        Action::RemoveTabFromGroup,
        Action::RenameTabGroup,
        Action::CollapseTabGroup,
        Action::UngroupTabs,
        Action::TabGroupColor(None),
        Action::MoveTabLeft,
    ] {
        assert!(available(action, &ws, geometry(), &context), "{action:?}");
    }
}

#[test]
fn pane_context_offers_to_select_all_blocks_and_to_deselect_them() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("one", &["1"], 0);
    session.command("two", &["2"], 0);
    session.feed("$ ");
    let read = |selection: &BlockSelection| {
        PaneContext::read(&session.timeline, &session.term, selection, false)
    };
    let none = read(&BlockSelection::default());
    assert!(none.select_all_blocks && !none.clear_block_selection);
    let one = read(&BlockSelection::single(BlockId(0)));
    assert!(one.select_all_blocks && one.clear_block_selection);
    let all = read(&BlockSelection::all(&session.timeline));
    assert!(!all.select_all_blocks && all.clear_block_selection);

    let empty = Session::sized(20, 10, 1000);
    let context = PaneContext::read(
        &empty.timeline,
        &empty.term,
        &BlockSelection::default(),
        false,
    );
    assert!(!context.select_all_blocks && !context.clear_block_selection);
}

#[test]
fn the_palette_offers_to_rerun_only_what_the_shell_can_run_now() {
    let mut session = Session::new(100);
    session.command("ls", &["out"], 0);
    session.feed("$ ");
    let read = |session: &Session| {
        PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        )
        .rerun
    };
    // The shell of this session cannot put the typed line aside.
    assert!(!read(&session));
    session.feed(&format!("\x1b[?2004h\x1b]6973;{TOKEN};prompt;run\x07$ "));
    assert!(read(&session));
}

#[test]
fn comparing_is_offered_for_two_selected_blocks_only() {
    let with = |compare| Context {
        pane: Some(PaneContext {
            compare,
            ..PaneContext::default()
        }),
        ..context()
    };
    let ws = single_pane();

    assert!(actions(&ws, &with(true)).contains(&Action::CompareBlocks));
    assert!(!actions(&ws, &with(false)).contains(&Action::CompareBlocks));
}

#[test]
fn a_comparison_leaves_the_actions_on_the_tabs_and_the_window() {
    let comparing = Context {
        comparing: true,
        comparisons: 1,
        pane: Some(PaneContext {
            compare: true,
            copy: true,
            ..PaneContext::default()
        }),
        ..context()
    };
    let ws = single_pane();

    let shown = actions(&ws, &comparing);

    for action in [Action::CloseTab, Action::NextTab, Action::PreviousTab] {
        assert!(shown.contains(&action), "{action:?}");
    }
    for action in [Action::SplitRight, Action::Copy, Action::CompareBlocks] {
        assert!(!shown.contains(&action), "{action:?}");
    }
}

#[test]
fn the_previous_run_and_the_mark_are_offered_when_they_apply() {
    let ws = single_pane();
    let all = [
        Action::ComparePrevious,
        Action::MarkForCompare,
        Action::CompareWithMarked,
    ];
    let with = Context {
        pane: Some(PaneContext {
            compare_previous: true,
            mark_for_compare: true,
            ..PaneContext::default()
        }),
        compare_with_marked: true,
        ..context()
    };
    let without = Context {
        pane: Some(PaneContext::default()),
        ..context()
    };
    let covered = Context {
        comparing: true,
        ..with
    };

    for action in all {
        assert!(actions(&ws, &with).contains(&action), "{action:?}");
        assert!(!actions(&ws, &without).contains(&action), "{action:?}");
        assert!(!actions(&ws, &covered).contains(&action), "{action:?}");
    }
}

#[test]
fn a_pane_offers_the_previous_run_of_its_last_block() {
    let read = |session: &Session| {
        PaneContext::read(
            &session.timeline,
            &session.term,
            &BlockSelection::default(),
            false,
        )
    };
    let mut session = Session::new(100);
    assert!(!read(&session).mark_for_compare);

    session.command("make", &[], 0);
    assert!(read(&session).mark_for_compare);
    assert!(!read(&session).compare_previous);

    session.command("make", &[], 0);
    assert!(read(&session).compare_previous);
}

fn host_palette(splits: HostSplits, recent: Vec<String>) -> CommandPalette {
    let mut entries = vec![entry("New tab", Action::NewTab)];
    entries.extend(host_entries(
        Lang::EnUs,
        vec!["prod-web".to_owned(), "prod".to_owned()],
    ));
    CommandPalette::new(Lang::EnUs, entries, recent)
        .grouped()
        .with_hosts(splits)
}

const ALL_SPLITS: HostSplits = HostSplits {
    right: true,
    down: true,
};

fn connect(host: &str, place: HostPlace) -> Option<Outcome> {
    Some(Outcome::Run(Command::Host(host.to_owned(), place)))
}

/// What `Enter` with `mods` does on the first match of `query`.
fn run_query(splits: HostSplits, query: &str, mods: ModifiersState) -> Option<Outcome> {
    let mut palette = host_palette(splits, Vec::new());
    palette.insert(query);
    palette.key(&Key::Named(NamedKey::Enter), None, mods)
}

#[test]
fn the_hosts_are_listed_in_their_order_and_found_by_ssh() {
    let mut palette = host_palette(ALL_SPLITS, Vec::new());
    assert_eq!(
        labels(&palette),
        ["New tab", "Connect to prod-web", "Connect to prod"]
    );
    assert_eq!(palette.matches()[1].section, Some(PaletteGroup::Hosts));
    palette.insert("ssh");
    assert_eq!(labels(&palette), ["Connect to prod-web", "Connect to prod"]);
}

#[test]
fn the_modifiers_of_enter_place_the_host() {
    for (mods, place) in [
        (ModifiersState::empty(), HostPlace::NewTab),
        (ModifiersState::SHIFT, HostPlace::SplitRight),
        (ModifiersState::ALT, HostPlace::SplitDown),
    ] {
        assert_eq!(
            run_query(ALL_SPLITS, "prod-web", mods),
            connect("prod-web", place)
        );
    }
    // A refused split, as in a tab of tmux, opens a tab.
    for mods in [ModifiersState::SHIFT, ModifiersState::ALT] {
        assert_eq!(
            run_query(HostSplits::default(), "prod-web", mods),
            connect("prod-web", HostPlace::NewTab)
        );
    }
}

#[test]
fn a_click_places_the_host_with_its_modifiers() {
    let palette = host_palette(ALL_SPLITS, Vec::new());
    assert_eq!(
        palette.choose(2, ModifiersState::ALT),
        connect("prod", HostPlace::SplitDown)
    );
}

#[test]
fn a_typed_destination_comes_first_and_connects() {
    for destination in [
        "user@server",
        "user@[fe80::1%eth0]",
        "ssh://me@server.example.org:2222/",
        "a+b_c",
    ] {
        assert_eq!(
            run_query(
                ALL_SPLITS,
                &format!("ssh {destination}"),
                ModifiersState::SHIFT
            ),
            connect(destination, HostPlace::SplitRight),
            "{destination}"
        );
    }
}

#[test]
fn a_listed_host_typed_in_full_is_listed_once_and_first() {
    let mut palette = host_palette(ALL_SPLITS, Vec::new());
    palette.insert("ssh prod");
    assert_eq!(labels(&palette), ["Connect to prod", "Connect to prod-web"]);
}

#[test]
fn an_unsafe_destination_gives_no_entry() {
    for query in [
        "ssh ",
        "ssh -oProxyCommand=id",
        "ssh a b",
        "ssh a;id",
        "ssh $(id)",
        "ssh a'b",
        "sshx",
    ] {
        assert_eq!(typed_destination(query), None, "{query}");
    }
}

#[test]
fn a_list_without_hosts_takes_no_typed_destination() {
    let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    palette.insert("ssh server");
    assert!(palette.matches().is_empty());
}

#[test]
fn the_foot_hint_follows_the_selected_host() {
    let mut palette = host_palette(ALL_SPLITS, Vec::new());
    assert_eq!(palette.host_hint(), None);
    palette.key(
        &Key::Named(NamedKey::ArrowDown),
        None,
        ModifiersState::empty(),
    );
    assert_eq!(palette.host_hint(), Some(ALL_SPLITS));
}

#[test]
fn a_recent_host_comes_first() {
    let recent = remember_host(&[], "prod");
    assert_eq!(recent, ["ssh_host:prod"]);
    let palette = host_palette(ALL_SPLITS, recent);
    assert_eq!(labels(&palette)[0], "Connect to prod");
    assert_eq!(palette.matches()[0].section, Some(PaletteGroup::Recent));
}
