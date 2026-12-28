use crate::i18n::ActionMsg;
use crate::input::platform::Platform;
use std::collections::BTreeMap;

use super::*;
use crate::i18n::Direction;
use crate::input::keybindings::ModeTables;
use crate::terminal::layout::CellSize;
use crate::timeline::BlockId;
use crate::timeline::testing::{Session, start};
use crate::workspace::DIVIDER_THICKNESS;

fn entry(label: &str, action: Action) -> Entry {
    Entry {
        command: Command::Action(action),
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
        palette.choose(1),
        Some(Outcome::Run(Command::Action(Action::NextTab)))
    );
    assert_eq!(palette.choose(5), None);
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
    palette.scroll_by(-100);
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
}

#[test]
fn highlighting_stays_on_the_label_with_non_ascii_text() {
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
    assert_eq!(palette.choose(0), Some(Outcome::Run(Command::Snippet(1))));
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
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(1000, 800),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert!(layout.placeholder);
    assert_eq!(layout.input_text, "Type a snippet");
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
    assert_eq!(palette.choose(0), Some(Outcome::Run(Command::Pane(second))));
}

#[test]
fn entries_offer_to_insert_a_snippet_after_the_actions_and_before_the_snippets() {
    let ws = Workspace::<Fake>::new();
    let snippets = sample_snippets();
    let entries = entries(
        &ws,
        geometry(),
        &context(),
        Lang::EnUs,
        &Keybindings::default(),
        &snippets,
        None,
    );
    let position = entries
        .iter()
        .position(|e| e.command == Command::Action(Action::Snippets))
        .expect("the palette offers to insert a snippet");
    assert_eq!(entries[position].label, "Insert a snippet");
    assert_eq!(
        entries[position].topic,
        Some(HelpTopic::Action(Action::Snippets))
    );
    assert!(
        entries[..position]
            .iter()
            .all(|e| matches!(e.command, Command::Action(_))),
        "only actions come before it"
    );
    assert_eq!(entries[position + 1].command, Command::Snippet(0));
}

/// A window with a pane allowing nothing, an empty clipboard and the default
/// font size.
fn context() -> Context {
    Context {
        pane: Some(PaneContext::default()),
        paste: false,
        font_size: 12.0,
        default_font_size: 12.0,
        any_pane_font_changed: false,
        quick: false,
        assistant: false,
        settings: false,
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
            Action::ClosePane,
            Action::SplitRight,
            Action::SplitDown,
            Action::Hints,
            Action::FontSizeIncrease,
            Action::FontSizeDecrease,
            Action::OpenSettings,
            Action::ToggleHelp,
            Action::ShowShortcuts,
            Action::ShowWelcome,
            Action::Changelog,
            Action::Restart,
            Action::NewWindow,
            Action::ToggleFullscreen,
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
fn reopening_is_offered_once_something_was_closed() {
    let closed = Context {
        reopen: true,
        ..context()
    };
    assert!(actions(&single_pane(), &closed).contains(&Action::ReopenClosed));
    assert!(!actions(&single_pane(), &context()).contains(&Action::ReopenClosed));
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
fn the_version_log_is_offered_in_every_window() {
    for quick in [false, true] {
        let context = Context { quick, ..context() };
        assert!(actions(&single_pane(), &context).contains(&Action::Changelog));
    }
}

#[test]
fn restarting_is_offered_in_every_window() {
    for quick in [false, true] {
        let context = Context { quick, ..context() };
        assert!(actions(&single_pane(), &context).contains(&Action::Restart));
    }
}

#[test]
fn from_the_settings_one_terminal_tab_is_enough_to_switch_and_none_moves() {
    let settings = Context {
        settings: true,
        ..context()
    };
    let mut ws = single_pane();
    let offered = actions(&ws, &settings);
    assert!(offered.contains(&Action::NextTab));
    assert!(offered.contains(&Action::PreviousTab));
    // From a terminal, a lone tab has no other one to show.
    assert!(!actions(&ws, &context()).contains(&Action::NextTab));
    assert!(!actions(&ws, &context()).contains(&Action::PreviousTab));

    let id = ws.allocate_id();
    ws.new_tab(id, Fake(None));
    let id = ws.allocate_id();
    ws.new_tab(id, Fake(None));
    assert!(ws.select(1));
    let from_terminal = actions(&ws, &context());
    let from_settings = actions(&ws, &settings);
    for action in [Action::MoveTabLeft, Action::MoveTabRight] {
        assert!(from_terminal.contains(&action), "{action:?}");
        assert!(!from_settings.contains(&action), "{action:?}");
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
fn font_size_actions_stop_at_their_limits() {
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
}

#[test]
fn reset_all_font_sizes_is_shown_when_a_pane_was_resized() {
    let ws = single_pane();
    assert!(!actions(&ws, &context()).contains(&Action::FontSizeResetAll));
    let resized = Context {
        any_pane_font_changed: true,
        ..context()
    };
    assert!(actions(&ws, &resized).contains(&Action::FontSizeResetAll));
}

#[test]
fn pane_and_clipboard_actions_follow_the_context() {
    let ws = single_pane();
    let everything = PaneContext {
        assistant_explain: true,
        assistant_fix: true,
        copy: true,
        copy_command: true,
        copy_output: true,
        export: true,
        previous_block: true,
        next_block: true,
        toggle_fold: true,
        toggle_fold_all: true,
        toggle_bookmark: true,
        structured_view: true,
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
                | Action::QuitQuickTerminal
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

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

/// Line height of the smaller font of the description and the foot.
const HINT_LINE: f32 = 16.0;

/// Each char 10 pixels wide in the palette font, 8 in the smaller one.
fn measure(font: UiFont, text: &str) -> f32 {
    let width = if font == UiFont::Palette { 10.0 } else { 8.0 };
    text.chars().count() as f32 * width
}

#[test]
fn inserted_text_filters_like_typed_text() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    palette.insert("cop");
    assert_eq!(palette.query(), "cop");
    assert_eq!(labels(&palette), ["Copy"]);
    palette.insert("\n");
    assert_eq!(palette.query(), "cop", "control characters are left out");
}

#[test]
fn composition_is_shown_after_the_query_without_filtering() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    palette.insert("c");
    let layout = |composition| {
        PaletteLayout::new(
            &palette,
            composition,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        )
    };
    let plain = layout(None);
    assert_eq!(plain.composition, None);
    assert_eq!(plain.ime_area(), plain.caret);

    let composing = layout(Some("ひら"));
    assert_eq!(composing.input_text, "cひら");
    assert!(!composing.placeholder);
    assert_eq!(
        composing.caret.x,
        composing.text_x + 30.0,
        "after the composition"
    );
    let line = composing.composition.expect("composition line");
    assert_eq!(line.x, composing.text_x + 10.0, "starts after the query");
    assert_eq!(line.width, 20.0);
    assert_eq!(
        line.y + line.height,
        composing.input_text_y + METRICS.line_height
    );
    assert_eq!(
        composing.ime_area(),
        Rect {
            x: line.x,
            ..composing.caret
        },
        "the candidate window stays at the composition start"
    );
    assert_eq!(
        composing.rows, plain.rows,
        "the composition does not filter"
    );
    assert_eq!(palette.query(), "c");

    let empty = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    let only = PaletteLayout::new(
        &empty,
        Some("か"),
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert!(!only.placeholder, "no hint under a composition");
    assert_eq!(only.input_text, "か");
    assert_eq!(only.composition.expect("line").x, only.text_x);
    let hint = PaletteLayout::new(
        &empty,
        Some(""),
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert!(hint.placeholder, "an empty composition is none");
    assert_eq!(hint.composition, None);
}

#[test]
fn composition_past_the_field_is_cut_at_its_width() {
    let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    palette.insert(&"x".repeat(200));
    let layout = PaletteLayout::new(
        &palette,
        Some("あ"),
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    let end = layout.text_x + layout.text_width;
    assert!(layout.caret.x <= end.round());
    assert!(layout.caret.x > end - 10.0, "scrolled to the caret");
    assert!(layout.input_text.ends_with('あ'));
    assert!(layout.input_text.chars().count() < 201);
    let line = layout.composition.expect("line");
    assert!(line.x + line.width <= end.round());
}

#[test]
fn layout_is_capped_in_width_and_placed_at_the_top() {
    let palette = CommandPalette::new(Lang::EnUs, vec![entry("Copy", Action::Copy)], Vec::new());
    let wide = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(2000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert_eq!(wide.rect.width, MAX_WIDTH);
    assert_eq!(wide.rect.x, 700.0);
    assert_eq!(wide.rect.y, 150.0);
    assert!(wide.placeholder);
    assert_eq!(wide.caret.x, wide.text_x);
    let narrow = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(300, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert_eq!(narrow.rect.width, 300.0 - 2.0 * MARGIN);
    assert_eq!(narrow.rect.x, MARGIN);
}

#[test]
fn layout_shows_at_most_the_visible_rows_from_the_scroll() {
    let entries: Vec<Entry> = Action::ALL
        .into_iter()
        .map(|action| entry(&action.id(), action))
        .collect();
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    palette.scroll_by(2);
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert_eq!(layout.rows.len(), VISIBLE_ROWS);
    assert_eq!(layout.rows[0].index, 2);
    assert!(layout.rows[0].selected, "the selection follows the scroll");
    assert!(layout.rows.windows(2).all(|w| w[0].rect.y < w[1].rect.y));
    let last = layout.rows.last().unwrap().rect;
    assert!(last.y + last.height <= layout.rect.y + layout.rect.height);

    let row = layout.rows[3].rect;
    assert_eq!(
        layout.hit(row.x + 1.0, row.y + 1.0),
        Some(PaletteHit::Row(5))
    );
    assert_eq!(
        layout.hit(layout.input.x + 1.0, layout.input.y + 1.0),
        Some(PaletteHit::Field)
    );
    assert_eq!(layout.hit(0.0, 0.0), None);
}

#[test]
fn layout_splits_labels_into_highlighted_runs_and_places_shortcuts() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![Entry {
            shortcut: Some("Ctrl+Shift+E".to_owned()),
            ..entry("Split right", Action::SplitRight)
        }],
        Vec::new(),
    );
    typed(&mut palette, "sr");
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert!(!layout.placeholder);
    assert_eq!(layout.input_text, "sr");
    assert_eq!(layout.caret.x, layout.text_x + 20.0);
    let row = &layout.rows[0];
    let runs: Vec<(&str, bool)> = row
        .runs
        .iter()
        .map(|run| (run.text.as_str(), run.highlighted))
        .collect();
    assert_eq!(
        runs,
        [("S", true), ("plit ", false), ("r", true), ("ight", false)]
    );
    let text_x = row.rect.x + TEXT_PADDING;
    assert_eq!(row.runs[0].x, text_x);
    assert_eq!(row.runs[2].x, text_x + 60.0);
    let (shortcut, x) = row.shortcut.clone().expect("shortcut");
    assert_eq!(shortcut, "Ctrl+Shift+E");
    assert_eq!(x, row.rect.x + row.rect.width - TEXT_PADDING - 120.0);
    assert!(row.runs.iter().all(|run| run.x + run.max_width <= x));
}

#[test]
fn marker_follows_the_selected_row_and_scales() {
    let entries: Vec<Entry> = Action::ALL
        .into_iter()
        .map(|action| entry(&action.id(), action))
        .collect();
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    let lay = |palette: &CommandPalette, scale: f32| {
        PaletteLayout::new(
            palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            UiMetrics { scale, ..METRICS },
            HINT_LINE,
            measure,
        )
    };

    let layout = lay(&palette, 1.0);
    let row = layout.rows[0].rect;
    assert_eq!(
        layout.marker,
        Some(Rect {
            x: row.x,
            y: row.y,
            width: MARKER_WIDTH,
            height: row.height,
        })
    );
    assert!(
        layout.rows[0].runs[0].x >= row.x + MARKER_WIDTH,
        "the marker does not cover the label"
    );

    assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
    let layout = lay(&palette, 1.0);
    let marker = layout.marker.expect("marker");
    assert_eq!(marker.y, layout.rows[1].rect.y, "it follows the selection");

    palette.scroll_by(2);
    let layout = lay(&palette, 1.0);
    let selected = layout.rows.iter().find(|row| row.selected).expect("row");
    assert_eq!(layout.marker.expect("marker").y, selected.rect.y);

    assert_eq!(lay(&palette, 2.0).marker.expect("marker").width, 4.0);
    assert_eq!(lay(&palette, 1.5).marker.expect("marker").width, 3.0);
    assert_eq!(
        lay(&palette, 0.25).marker.expect("marker").width,
        1.0,
        "at least one pixel"
    );
}

#[test]
fn marker_is_absent_without_a_match() {
    let mut palette =
        CommandPalette::new(Lang::EnUs, vec![entry("Copy", Action::Copy)], Vec::new());
    typed(&mut palette, "zzz");
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert!(layout.rows.is_empty());
    assert_eq!(layout.marker, None);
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
fn only_the_selected_row_shows_its_description_on_a_line_under_its_label() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            Entry {
                shortcut: Some("Ctrl+Shift+E".to_owned()),
                ..described("Split right", Action::SplitRight, "Splits the pane")
            },
            described("Split down", Action::SplitDown, "Splits it below"),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    let lay = |palette: &CommandPalette| {
        PaletteLayout::new(
            palette,
            None,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        )
    };
    let plain = METRICS.line_height + 2.0 * ROW_PADDING;
    let layout = lay(&palette);
    let [first, second, third] = &layout.rows[..] else {
        panic!("three rows");
    };
    assert_eq!(first.rect.height, plain + HINT_LINE, "a line taller");
    let description = first.description.clone().expect("description");
    assert_eq!(description.text, "Splits the pane");
    assert_eq!(description.x, first.runs[0].x, "under the label");
    assert_eq!(description.y, first.text_y + METRICS.line_height);
    assert_eq!(
        description.y + HINT_LINE + ROW_PADDING,
        first.rect.y + first.rect.height,
        "the padding of the row under it"
    );
    assert_eq!(
        description.x + description.max_width,
        first.rect.x + first.rect.width - TEXT_PADDING,
        "it may run under the shortcut, up to the edge of the text"
    );
    assert_eq!(second.description, None, "not selected");
    assert_eq!(second.rect.height, plain);
    assert_eq!(second.rect.y, first.rect.y + first.rect.height);
    assert_eq!(third.rect.y, second.rect.y + plain);
    assert_eq!(layout.marker.expect("marker").height, first.rect.height);
    assert_eq!(
        layout.hit(second.rect.x + 1.0, second.rect.y + 1.0),
        Some(PaletteHit::Row(1)),
        "the mouse finds the rows under the taller one"
    );
    assert_eq!(
        layout.hit(first.rect.x + 1.0, description.y + 1.0),
        Some(PaletteHit::Row(0)),
        "the description belongs to its row"
    );

    assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
    let moved = lay(&palette);
    assert_eq!(moved.rows[0].description, None);
    assert_eq!(moved.rows[1].rect.height, plain + HINT_LINE);
    assert_eq!(
        moved.rect.height, layout.rect.height,
        "the box keeps its height"
    );

    assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
    let copy = lay(&palette);
    assert!(copy.rows.iter().all(|row| row.rect.height == plain));
    assert_eq!(
        copy.rect.height,
        layout.rect.height - HINT_LINE,
        "an entry without description keeps one line"
    );
}

#[test]
fn a_scrolled_palette_keeps_its_rows_inside_the_box_above_the_foot() {
    let entries: Vec<Entry> = Action::ALL
        .into_iter()
        .map(|action| described(&action.id(), action, "What it does"))
        .collect();
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new());
    for _ in 0..VISIBLE_ROWS + 3 {
        assert_eq!(named(&mut palette, NamedKey::ArrowDown), None);
    }
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert_eq!(layout.rows.len(), VISIBLE_ROWS);
    let selected = layout.rows.iter().find(|row| row.selected).expect("shown");
    assert_eq!(selected.index, VISIBLE_ROWS + 3);
    assert!(selected.description.is_some());
    let last = layout.rows.last().expect("row").rect;
    assert!(last.y + last.height <= layout.footer.separator.y);
    assert!(
        layout
            .rows
            .windows(2)
            .all(|w| { w[0].rect.y + w[0].rect.height == w[1].rect.y })
    );
}

#[test]
fn the_foot_shows_the_help_key_at_the_right_edge_of_the_text() {
    let palette = CommandPalette::new(
        Lang::EnUs,
        vec![described("Split right", Action::SplitRight, "Splits")],
        Vec::new(),
    );
    for (scale, window) in [(1.0, 1000), (2.0, 2000), (1.0, 300)] {
        let metrics = UiMetrics {
            scale,
            line_height: METRICS.line_height * scale,
        };
        let hint_line = HINT_LINE * scale;
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            Rect::from_size(window, 1000),
            metrics,
            hint_line,
            measure,
        );
        let footer = &layout.footer;
        let row = &layout.rows[0];
        let bottom = layout.rect.y + layout.rect.height;
        let separator = footer.separator;
        assert_eq!(
            (separator.x, separator.width),
            (layout.rect.x, layout.rect.width),
            "the line goes across the box"
        );
        assert_eq!(separator.y, row.rect.y + row.rect.height + PADDING * scale);
        assert_eq!(footer.hit.y, separator.y + separator.height);
        assert_eq!(
            footer.hit.y + footer.hit.height,
            bottom,
            "the foot ends the box"
        );
        assert_eq!(
            footer.hit.height,
            (hint_line + 2.0 * FOOTER_PADDING * scale).round()
        );
        assert_eq!(footer.label, "Help");
        assert_eq!(
            footer.label_x + 4.0 * 8.0,
            row.rect.x + row.rect.width - TEXT_PADDING * scale,
            "the label ends where the shortcuts end"
        );
        let key = footer.key;
        assert_eq!(footer.key_text, "F1");
        assert_eq!(footer.key_x, key.x + KEY_PADDING * scale);
        assert_eq!(key.width, 2.0 * 8.0 + 2.0 * KEY_PADDING * scale);
        assert_eq!(key.x + key.width + KEY_GAP * scale, footer.label_x);
        assert!(key.y > separator.y + separator.height, "under the line");
        assert!(key.y + key.height < bottom, "inside the box");
        assert_eq!(
            (key.y + key.height / 2.0).round(),
            (footer.text_y + hint_line / 2.0).round(),
            "centered on the text"
        );
        assert!(key.x > layout.rect.x, "inside the box");
        assert_eq!(layout.hit(key.x + 1.0, key.y + 1.0), Some(PaletteHit::Help));
        assert_eq!(
            layout.hit(footer.label_x + 1.0, footer.text_y + 1.0),
            Some(PaletteHit::Help)
        );
        assert_eq!(
            layout.hit(layout.rect.x + 1.0, footer.text_y + 1.0),
            Some(PaletteHit::Box),
            "left of the key is the box"
        );
    }
    let empty = CommandPalette::new(Lang::Fr, Vec::new(), Vec::new());
    let layout = PaletteLayout::new(
        &empty,
        None,
        Lang::Fr,
        Rect::from_size(1000, 1000),
        METRICS,
        HINT_LINE,
        measure,
    );
    assert_eq!(layout.footer.label, "Aide", "in the language of the window");
    assert_eq!(
        layout.footer.separator.y,
        layout.input.y + layout.input.height + PADDING,
        "without rows, under the field"
    );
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
        palette.choose(0),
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
    assert_eq!(palette.choose(0), None);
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
fn layouts_and_profiles_have_their_entries_and_shortcuts() {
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
        palette.choose(0),
        Some(Outcome::Run(Command::Mode("resize".to_owned())))
    );
}

#[test]
fn a_recent_launch_comes_first() {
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
fn the_query_is_edited_at_the_caret_and_filters_again() {
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            entry("New tab", Action::NewTab),
            entry("Copy", Action::Copy),
        ],
        Vec::new(),
    );
    palette.insert("cpy");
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
fn a_click_in_the_query_gives_its_offset() {
    let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    let lay = |palette: &CommandPalette, composition| {
        PaletteLayout::new(
            palette,
            composition,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        )
    };
    let width = |text: &str| measure(UiFont::Palette, text);
    let empty = lay(&palette, None);
    assert_eq!(empty.caret_at(empty.input.x + 50.0, width), Some(0));

    palette.insert("hello");
    let layout = lay(&palette, None);
    assert_eq!(layout.caret_at(layout.text_x + width("he"), width), Some(2));
    assert_eq!(layout.caret_at(layout.input.x, width), Some(0));
    assert_eq!(layout.caret_at(layout.text_x + 1000.0, width), Some(5));
    assert_eq!(
        lay(&palette, Some("ひ")).caret_at(layout.text_x, width),
        None
    );
}

#[test]
fn layout_places_caret_selection_and_composition_inside_the_query() {
    let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    palette.insert("abcd");
    for (key, mods) in [
        (NamedKey::ArrowLeft, ModifiersState::empty()),
        (NamedKey::ArrowLeft, ModifiersState::SHIFT),
        (NamedKey::ArrowLeft, ModifiersState::SHIFT),
    ] {
        palette.key(&Key::Named(key), None, mods);
    }
    let layout = |composition| {
        PaletteLayout::new(
            &palette,
            composition,
            Lang::EnUs,
            Rect::from_size(1000, 1000),
            METRICS,
            HINT_LINE,
            measure,
        )
    };
    let plain = layout(None);
    assert_eq!(plain.caret.x, plain.text_x + 10.0);
    let selection = plain.selection.expect("selection");
    assert_eq!(selection.x, plain.text_x + 10.0);
    assert_eq!(selection.width, 20.0);

    // The composition takes the place of the selection.
    let composing = layout(Some("ひ"));
    assert_eq!(composing.input_text, "aひd");
    assert_eq!(composing.selection, None);
    assert_eq!(composing.caret.x, composing.text_x + 20.0);
    let line = composing.composition.expect("line");
    assert_eq!((line.x, line.width), (composing.text_x + 10.0, 10.0));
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
    let listed = |new_window, window, settings| {
        let context = Context {
            move_to_new_window: new_window,
            move_to_window: window,
            settings,
            ..context()
        };
        let shown = actions(&ws, &context);
        (
            shown.contains(&Action::MoveTabToNewWindow),
            shown.contains(&Action::MoveTabToWindow),
        )
    };
    assert_eq!(listed(false, false, false), (false, false));
    assert_eq!(listed(true, false, false), (true, false));
    assert_eq!(listed(false, true, false), (false, true));
    // The settings tab does not move.
    assert_eq!(listed(true, true, true), (false, false));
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
