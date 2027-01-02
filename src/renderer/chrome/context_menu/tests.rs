use super::*;
use crate::i18n::ActionMsg;
use crate::input::platform::Platform;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::renderer::frame::redact::{Redactor, ScreenMask};
use std::cell::RefCell;
use std::collections::BTreeMap;

fn context() -> MenuContext<'static> {
    MenuContext {
        copyable: true,
        create_trigger: false,
        last_pane: false,
        single_pane_tab: false,
        zoomed: false,
        only_tab: false,
        watching: false,
        block: None,
        blocks_selected: false,
        assistant: None,
        view: None,
        themes: Box::leak(vec!["Dark".into(), "Light".into()].into_boxed_slice()),
        theme_rows: 30,
        quick: false,
    }
}

#[test]
fn only_the_menus_of_the_quick_terminal_offer_to_quit_it() {
    let menus = |quick| {
        let context = MenuContext { quick, ..context() };
        let keybindings = Keybindings::default();
        [
            pane_menu(&context, &keybindings, Lang::EnUs),
            tab_menu(
                0,
                &context,
                &MoveTargets::default(),
                &GroupChoices::default(),
                &keybindings,
                Lang::EnUs,
            ),
        ]
    };
    let last = |items: &[Item]| match items.last() {
        Some(Item::Entry { command, .. }) => Some(command.clone()),
        _ => None,
    };
    for items in menus(true) {
        assert_eq!(
            last(&items),
            Some(Command::Action(Action::QuitQuickTerminal))
        );
    }
    for items in menus(false) {
        assert_eq!(last(&items), Some(Command::Action(Action::Quit)));
    }
}

fn entry_at<'a>(items: &'a [Item], label: &str) -> &'a Item {
    items
        .iter()
        .find(|item| match item {
            Item::Entry { label: found, .. } | Item::Submenu { label: found, .. } => found == label,
            Item::Unavailable { label: found, .. } => found == label,
            Item::Separator => false,
        })
        .expect("menu item")
}

fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 8.0
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

#[test]
fn no_label_is_cut_when_texts_measure_fractions_of_pixels() {
    let measure = |text: &str| text.chars().count() as f32 * 7.3;
    let entry = |label: &str| Item::Entry {
        label: UiText::user(label),
        shortcut: Some("Space".to_owned()),
        accelerator: None,
        enabled: true,
        command: Command::Hint(HintAction::Check),
    };
    for label in [
        "a",
        "Check / uncheck",
        "Cocher / décocher",
        "Markieren / aufheben",
    ] {
        let menu = ContextMenu::new((0.0, 0.0), vec![entry(label)]);
        let window = Rect::from_size(800, 600);
        let layout = MenuLayout::new(&menu, window, METRICS, measure);
        assert!(layout.rows[0].max_width >= measure(label), "{label}");
    }
}

#[test]
fn the_menu_of_an_open_filter_copies_its_result_or_its_command() {
    let keys = Keybindings::default();
    let mut ctx = context();
    let mut block = BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    };
    for (result, command) in [(true, true), (false, true), (true, false)] {
        block.filter = Some(FilterMenu::Open { result, command });
        ctx.block = Some(block);
        let items = block_menu(&ctx, &keys, Lang::EnUs);
        for (label, enabled, what) in [
            ("Copy result", result, FilterCopy::Result),
            ("Copy as command", command, FilterCopy::Command),
        ] {
            assert!(
                matches!(
                    entry_at(submenu(&items, "Block"), label),
                    Item::Entry {
                        command: Command::FilterCopy(BlockId(9), copied),
                        enabled: shown,
                        ..
                    } if *copied == what && *shown == enabled
                ),
                "{label}"
            );
        }
    }
    block.filter = Some(FilterMenu::Closed);
    ctx.block = Some(block);
    assert!(
        !submenu(&block_menu(&ctx, &keys, Lang::EnUs), "Block")
            .iter()
            .any(|item| matches!(
                item,
                Item::Entry {
                    command: Command::FilterCopy(..),
                    ..
                }
            ))
    );
}

#[test]
fn the_block_menu_marks_and_the_running_command_has_nothing_else() {
    let keys = Keybindings::default();
    let mut ctx = context();
    ctx.block = Some(BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: false,
        folded: false,
        exportable: 0,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: false,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    });
    let running = pane_menu(&ctx, &keys, Lang::EnUs);
    assert!(matches!(
        entry_at(submenu(&running, "Block"), "Bookmark block"),
        Item::Entry {
            command: Command::BlockBookmark(BlockTarget::One(BlockId(9))),
            enabled: true,
            ..
        }
    ));
    assert!(matches!(
        entry_at(submenu(&running, "Block"), "Name the bookmark"),
        Item::Entry {
            command: Command::BlockNameBookmark(BlockId(9)),
            enabled: true,
            ..
        }
    ));
    assert_eq!(
        tree(submenu(&running, "Block")),
        [
            "Bookmark block",
            "Name the bookmark",
            "---",
            "Select block",
            "Select up to here",
        ]
    );
    if let Some(block) = &mut ctx.block {
        block.bookmarked = true;
    }
    let marked = pane_menu(&ctx, &keys, Lang::EnUs);
    assert!(matches!(
        entry_at(submenu(&marked, "Block"), "Remove bookmark"),
        Item::Entry { enabled: true, .. }
    ));
}

#[test]
fn the_menu_of_the_header_bar_button_only_acts_on_its_block() {
    let mut ctx = context();
    ctx.block = Some(BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    });
    ctx.assistant = Some(AssistantState {
        clicked: Some(BlockId(9)),
        fix: true,
    });
    ctx.quick = true;
    let keys = Keybindings::default();
    let items = block_menu(&ctx, &keys, Lang::EnUs);
    let pane = pane_menu(&ctx, &keys, Lang::EnUs);

    assert_eq!(
        tree(&items),
        [
            "Copy block command",
            "Copy block output",
            "Copy block",
            "---",
            "Block >",
            "  Rerun block",
            "  Rerun block on each change",
            "  ---",
            "  Copy block command",
            "  Copy block output",
            "  Copy block",
            "  Export block…",
            "  Fold block",
            "  ---",
            "  Compare with previous run",
            "  Mark for comparison",
            "  Compare with marked block",
            "  ---",
            "  Bookmark block",
            "  Name the bookmark",
            "  ---",
            "  Select block",
            "  Select up to here",
            "Assistant >",
            "  Explain with the assistant",
            "  Fix with the assistant",
            "  Ask the assistant a question",
        ]
    );
    // The same entries as in the middle of the pane menu.
    assert!(pane.windows(items.len()).any(|part| part == items));
}

fn labels(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .take_while(|item| **item != Item::Separator)
        .filter_map(|item| match item {
            Item::Entry { label, .. } | Item::Submenu { label, .. } => Some(label.to_string()),
            Item::Unavailable { label, .. } => Some(label.to_string()),
            Item::Separator => None,
        })
        .collect()
}

fn view_items(menu: &ViewMenu) -> Vec<Item> {
    let ctx = MenuContext {
        view: Some((BlockId(9), menu)),
        ..context()
    };
    submenu(
        &pane_menu(&ctx, &Keybindings::default(), Lang::EnUs),
        "Data",
    )
    .to_vec()
}

#[test]
fn a_view_menu_offers_what_the_clicked_zone_holds() {
    let mut menu = ViewMenu {
        spot: Spot::Node {
            path: vec![],
            container: true,
        },
        targets: vec![Target::Json, Target::Yaml],
        shown: None,
    };
    assert_eq!(
        labels(&view_items(&menu)),
        [
            "Copy value",
            "Copy subtree",
            "Copy path",
            "Copy all",
            "Export data"
        ]
    );
    menu.spot = Spot::Node {
        path: vec![],
        container: false,
    };
    assert_eq!(
        labels(&view_items(&menu)),
        ["Copy value", "Copy path", "Copy all", "Export data"]
    );
    menu.spot = Spot::Cell {
        row: 1,
        column: Some(0),
    };
    assert_eq!(
        labels(&view_items(&menu)),
        ["Copy value", "Copy row", "Copy all", "Export data"]
    );
    menu.spot = Spot::Cell {
        row: 1,
        column: None,
    };
    assert_eq!(
        labels(&view_items(&menu)),
        ["Copy row", "Copy all", "Export data"]
    );
    menu.spot = Spot::Other;
    let items = view_items(&menu);
    assert_eq!(labels(&items), ["Copy all", "Export data"]);
    let Some(Item::Submenu { entries, .. }) = items.get(1) else {
        panic!("the export submenu");
    };
    assert!(matches!(
        entry_at(entries, "YAML"),
        Item::Entry {
            command: Command::ViewCopy(BlockId(9), Extract::Export(Target::Yaml, Scope::All)),
            ..
        }
    ));
}

#[test]
fn a_narrowed_view_menu_doubles_the_whole_output_entries() {
    let mut menu = ViewMenu {
        spot: Spot::Other,
        targets: vec![Target::Json],
        shown: Some(vec![Target::Json]),
    };
    let items = view_items(&menu);
    assert_eq!(
        labels(&items),
        [
            "Copy all: as shown",
            "Copy all: everything",
            "Export: as shown",
            "Export: everything"
        ]
    );
    // The filter keeps nothing: nothing shown to copy.
    menu.shown = Some(Vec::new());
    let items = view_items(&menu);
    assert_eq!(
        labels(&items),
        [
            "Copy all: as shown",
            "Copy all: everything",
            "Export: everything"
        ]
    );
    assert!(matches!(
        entry_at(&items, "Copy all: as shown"),
        Item::Entry { enabled: false, .. }
    ));
}

#[test]
fn the_block_menu_switches_the_structured_view_of_a_detected_output() {
    let keys = Keybindings::default();
    let mut ctx = context();
    let mut block = BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: Some((Format::Json, false)),
        filter: None,
    };
    for (structured, label) in [
        (Some((Format::Json, false)), "Show as JSON"),
        (Some((Format::Aligned, false)), "Show as Table"),
        (Some((Format::Json, true)), "Show the text"),
    ] {
        block.structured = structured;
        ctx.block = Some(block);
        let items = pane_menu(&ctx, &keys, Lang::EnUs);
        assert!(matches!(
            entry_at(submenu(&items, "Block"), label),
            Item::Entry {
                command: Command::BlockStructured(BlockId(9)),
                enabled: true,
                shortcut: Some(_),
                ..
            }
        ));
    }
    block.structured = None;
    ctx.block = Some(block);
    assert!(
        !submenu(&pane_menu(&ctx, &keys, Lang::EnUs), "Block")
            .iter()
            .any(|item| matches!(
                item,
                Item::Entry {
                    command: Command::BlockStructured(_),
                    ..
                }
            ))
    );
}

#[test]
fn pane_menu_has_context_sensitive_block_zoom_and_close_entries() {
    let keys = Keybindings::default();
    let mut ctx = context();
    let normal = pane_menu(&ctx, &keys, Lang::EnUs);
    assert!(!normal.iter().any(|item| matches!(
        item,
        Item::Entry {
            command: Command::BlockCopy(..),
            ..
        }
    )));
    assert!(matches!(
        entry_at(&normal, "Zoom the pane"),
        Item::Entry { enabled: true, .. }
    ));

    ctx.block = Some(BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: false,
        output_copyable: true,
        folded: true,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    });
    ctx.last_pane = true;
    ctx.single_pane_tab = true;
    ctx.zoomed = true;
    ctx.only_tab = true;
    let items = pane_menu(&ctx, &keys, Lang::EnUs);
    assert!(matches!(
        entry_at(&items, "Copy block command"),
        Item::Entry { enabled: false, .. }
    ));
    assert!(matches!(
        entry_at(&items, "Copy block output"),
        Item::Entry { enabled: true, .. }
    ));
    assert!(matches!(
        entry_at(submenu(&items, "Block"), "Unfold block"),
        Item::Entry { enabled: true, .. }
    ));
    assert!(matches!(
        entry_at(&items, "Close pane"),
        Item::Entry { enabled: false, .. }
    ));
    assert!(matches!(
        entry_at(&items, "Unzoom the pane"),
        Item::Entry { enabled: false, .. }
    ));
    // The tabs are handled by their own menu.
    for label in ["New tab", "Close the tab"] {
        assert!(!rows(&items).iter().any(|row| row == label), "{label}");
    }
    assert!(matches!(
        entry_at(&items, "Paste"),
        Item::Entry { enabled: true, .. }
    ));
}

#[test]
fn tab_menu_keeps_clicked_index_and_respects_only_tab() {
    let mut ctx = context();
    ctx.only_tab = true;
    let items = tab_menu(
        4,
        &ctx,
        &MoveTargets::default(),
        &GroupChoices::default(),
        &Keybindings::default(),
        Lang::EnUs,
    );
    assert!(matches!(
        entry_at(&items, "Close the tab"),
        Item::Entry {
            enabled: false,
            command: Command::CloseTab(4),
            ..
        }
    ));
    assert!(matches!(
        entry_at(&items, "Rename the tab"),
        Item::Entry {
            enabled: true,
            shortcut: None,
            command: Command::RenameTab(4),
            ..
        }
    ));
}

#[test]
fn create_a_trigger_ends_the_pane_actions_only_with_a_selection() {
    let keys = Keybindings::default();
    let without = rows(&pane_menu(&context(), &keys, Lang::EnUs));
    assert!(!without.contains(&"Create a trigger".to_owned()));
    let selected = MenuContext {
        create_trigger: true,
        ..context()
    };
    let with = pane_menu(&selected, &keys, Lang::EnUs);
    let all = rows(&with);
    let close = all.iter().position(|label| label == "Close pane").unwrap();
    assert_eq!(all[close + 1], "Create a trigger");
    assert!(matches!(
        entry_at(&with, "Create a trigger"),
        Item::Entry {
            enabled: true,
            command: Command::Action(Action::CreateTrigger),
            ..
        }
    ));
}

#[test]
fn shortcut_labels_follow_rebinding() {
    let shortcuts = BTreeMap::from([("Ctrl+Shift+C".into(), "copy".into())]);
    let keys = Keybindings::for_platform(Platform::Linux, &shortcuts, &Default::default());
    let items = pane_menu(&context(), &keys, Lang::EnUs);
    assert!(matches!(entry_at(&items, "Copy"), Item::Entry {
            shortcut: Some(shortcut),
            ..
        } if shortcut == "Ctrl+Shift+C"));
}

#[test]
fn keyboard_navigation_skips_disabled_entries_and_separators() {
    let items = vec![
        Item::Entry {
            label: UiText::user("disabled"),
            shortcut: None,
            accelerator: None,
            enabled: false,
            command: Command::Action(Action::Copy),
        },
        Item::Separator,
        Item::Entry {
            label: UiText::user("enabled"),
            shortcut: None,
            accelerator: None,
            enabled: true,
            command: Command::Action(Action::Paste),
        },
    ];
    let mut menu = ContextMenu::new((0.0, 0.0), items);
    assert_eq!(menu.key(&Key::Named(NamedKey::ArrowDown), None), None);
    assert_eq!(
        menu.key(&Key::Named(NamedKey::Enter), None),
        Some(Outcome::Run(Command::Action(Action::Paste)))
    );
}

#[test]
fn keyboard_opens_and_closes_submenus_without_entering_them_on_navigation() {
    let mut menu = ContextMenu::new(
        (0.0, 0.0),
        vec![
            Item::Entry {
                label: UiText::user("Copy"),
                shortcut: None,
                accelerator: None,
                enabled: true,
                command: Command::Action(Action::Copy),
            },
            Item::Submenu {
                label: UiText::user("Themes"),
                entries: vec![Item::Entry {
                    label: UiText::user("Night"),
                    shortcut: None,
                    accelerator: None,
                    enabled: true,
                    command: Command::Theme("Night".into()),
                }],
            },
        ],
    );
    assert_eq!(menu.key(&Key::Named(NamedKey::ArrowDown), None), None);
    assert_eq!(menu.hovered, Some(0));
    assert_eq!(menu.depth(), 0);
    assert_eq!(menu.key(&Key::Named(NamedKey::ArrowDown), None), None);
    assert_eq!(menu.hovered, Some(1));
    assert_eq!(menu.depth(), 0);
    assert_eq!(menu.key(&Key::Named(NamedKey::ArrowRight), None), None);
    assert_eq!(menu.depth(), 1);
    assert_eq!(
        menu.key(&Key::Named(NamedKey::Escape), None),
        None,
        "first Escape closes only the submenu"
    );
    assert_eq!(menu.depth(), 0);
    assert_eq!(
        menu.key(&Key::Named(NamedKey::Escape), None),
        Some(Outcome::Close)
    );
}

#[test]
fn menu_flips_and_clamps_at_window_edges_and_hit_tests() {
    let menu = ContextMenu::new(
        (98.0, 98.0),
        vec![Item::Entry {
            label: UiText::user("Copy"),
            shortcut: None,
            accelerator: None,
            enabled: true,
            command: Command::Action(Action::Copy),
        }],
    );
    let layout = MenuLayout::new(&menu, Rect::from_size(100, 100), METRICS, width);
    assert!(layout.rect.x + layout.rect.width <= 100.0);
    assert!(layout.rect.y + layout.rect.height <= 100.0);
    assert!(layout.rect.x < menu.anchor.0, "menu flips left");
    assert!(layout.rect.y < menu.anchor.1, "menu flips up");
    let row = &layout.rows[0];
    assert_eq!(
        layout.hit(row.rect.x + 1.0, row.rect.y + 1.0),
        MenuHit::Entry {
            level: MenuLevel(0),
            index: 0
        }
    );
    assert_eq!(layout.hit(-1.0, -1.0), MenuHit::Outside);
}

fn themes_named(count: usize) -> Vec<String> {
    (0..count)
        .map(|number| format!("theme-{number:03}"))
        .collect()
}

/// The theme names of a page, then the page under its "More..." row.
fn page(items: &[Item]) -> (Vec<&str>, Option<&[Item]>) {
    let mut names = Vec::new();
    let mut more = None;
    for item in items {
        match item {
            Item::Entry {
                command: Command::Theme(name),
                ..
            } => names.push(name.as_str()),
            Item::Submenu { label, entries } => {
                assert_eq!(label, "More...");
                more = Some(entries.as_slice());
            }
            _ => panic!("unexpected row {item:?}"),
        }
    }
    (names, more)
}

#[test]
fn themes_that_do_not_fit_continue_under_more() {
    // Themes that fit are listed without "More...".
    let few = themes_named(5);
    let items = theme_pages(&few, 5, Lang::EnUs);
    let (names, more) = page(&items);
    assert_eq!(names.len(), 5);
    assert!(more.is_none());

    let themes = themes_named(100);
    let items = theme_pages(&themes, 30, Lang::EnUs);
    let mut all = Vec::new();
    let mut pages = Vec::new();
    let mut current = Some(items.as_slice());
    while let Some(items) = current {
        assert!(items.len() <= 30, "a page holds 30 rows at most");
        let (names, more) = page(items);
        pages.push(names.len());
        all.extend(names);
        current = more;
    }
    // 29 themes and "More..." per full page, the rest on the last one.
    assert_eq!(pages, [29, 29, 29, 13]);
    let expected = themes.iter().map(String::as_str).collect::<Vec<_>>();
    assert_eq!(all, expected);
    assert_eq!(
        theme_pages(&themes, 30, Lang::Fr)
            .last()
            .and_then(|item| match item {
                Item::Submenu { label, .. } => Some(label.as_str()),
                _ => None,
            }),
        Some("Plus...")
    );
}

#[test]
fn a_page_holds_as_many_rows_as_the_window_height() {
    // Rows of 20 + 2 * 4 = 28 px inside 6 px of padding.
    assert_eq!(rows_fitting(2.0 * 6.0 + 28.0 * 10.0, METRICS), 10);
    assert_eq!(rows_fitting(2.0 * 6.0 + 28.0 * 10.0 - 1.0, METRICS), 9);
    // Never fewer than a theme and "More...".
    assert_eq!(rows_fitting(10.0, METRICS), 2);
}

fn paged_menu(count: usize, rows: usize) -> ContextMenu {
    let themes = themes_named(count);
    ContextMenu::new(
        (10.0, 10.0),
        vec![Item::Submenu {
            label: UiText::user("Themes"),
            entries: theme_pages(&themes, rows, Lang::EnUs),
        }],
    )
}

fn rows_rect(rows: &[MenuRow], index: usize) -> Rect {
    rows.iter().find(|row| row.index == index).unwrap().rect
}

#[test]
fn more_opens_the_next_themes_beside_it() {
    let window = Rect::from_size(800, 2 * 6 + 28 * 10);
    let mut menu = paged_menu(25, rows_fitting(window.height, METRICS));
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index: 0,
    });
    let layout = MenuLayout::new(&menu, window, METRICS, width);
    assert_eq!(layout.submenus.len(), 1);
    let first = &layout.submenus[0];
    assert_eq!(first.rows.len(), 10);
    assert!(first.rect.y + first.rect.height <= window.height);

    // Pointing at "More..." (the 10th row) opens the next page beside it.
    let more = rows_rect(&first.rows, 9);
    menu.hover(layout.hit(more.x + 1.0, more.y + 1.0));
    assert_eq!(menu.depth(), 2);
    assert_eq!(menu.previewed_theme(), None);
    let layout = MenuLayout::new(&menu, window, METRICS, width);
    assert_eq!(layout.submenus.len(), 2);
    let second = &layout.submenus[1];
    assert!(second.rect.x >= first.rect.x + first.rect.width);

    // Its rows hit level 2; the pointer moving onto one previews and chooses it.
    let row = rows_rect(&second.rows, 0);
    let hit = layout.hit(row.x + 1.0, row.y + 1.0);
    assert_eq!(
        hit,
        MenuHit::Entry {
            level: MenuLevel(2),
            index: 0
        }
    );
    menu.hover(hit);
    assert_eq!(menu.depth(), 2, "the page stays open under the pointer");
    assert_eq!(menu.previewed_theme(), Some("theme-009"));
    assert_eq!(
        menu.choose(hit),
        Some(Outcome::Run(Command::Theme("theme-009".into())))
    );

    // Back on a theme of the first page: the next page closes.
    menu.hover(MenuHit::Entry {
        level: MenuLevel(1),
        index: 2,
    });
    assert_eq!(menu.depth(), 1);
    assert_eq!(menu.previewed_theme(), Some("theme-002"));
}

#[test]
fn the_arrows_reach_the_next_themes() {
    let mut menu = paged_menu(5, 3);
    menu.key(&Key::Named(NamedKey::ArrowDown), None);
    menu.key(&Key::Named(NamedKey::ArrowRight), None);
    assert_eq!(menu.depth(), 1);
    // theme-000, theme-001, More...
    menu.key(&Key::Named(NamedKey::ArrowUp), None);
    assert_eq!(menu.previewed_theme(), None);
    assert_eq!(menu.key(&Key::Named(NamedKey::Enter), None), None);
    assert_eq!(menu.depth(), 2);
    menu.key(&Key::Named(NamedKey::ArrowDown), None);
    assert_eq!(menu.previewed_theme(), Some("theme-003"));
    assert_eq!(
        menu.key(&Key::Named(NamedKey::Enter), None),
        Some(Outcome::Run(Command::Theme("theme-003".into())))
    );
    // Escape closes one menu at a time.
    assert_eq!(menu.key(&Key::Named(NamedKey::Escape), None), None);
    assert_eq!(menu.depth(), 1);
    assert_eq!(menu.key(&Key::Named(NamedKey::ArrowLeft), None), None);
    assert_eq!(menu.depth(), 0);
    assert_eq!(
        menu.key(&Key::Named(NamedKey::Escape), None),
        Some(Outcome::Close)
    );
}

#[test]
fn a_submenu_opens_left_when_needed() {
    let mut menu = paged_menu(3, 10);
    menu.anchor = (145.0, 20.0);
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index: 0,
    });
    let layout = MenuLayout::new(&menu, Rect::from_size(150, 200), METRICS, width);
    assert!(layout.submenus[0].rect.x < layout.rect.x);
}

fn theme_menu() -> ContextMenu {
    let theme = |name: &str| Item::Entry {
        label: UiText::user(name),
        shortcut: None,
        accelerator: None,
        enabled: true,
        command: Command::Theme(name.into()),
    };
    ContextMenu::new(
        (0.0, 0.0),
        vec![
            entry(
                Msg::Action(ActionMsg::Quit),
                None,
                true,
                Command::Action(Action::Quit),
                Lang::EnUs,
            ),
            Item::Submenu {
                label: UiText::user("Themes"),
                entries: vec![theme("Dark"), theme("Light")],
            },
        ],
    )
}

const THEMES_ROW: MenuHit = MenuHit::Entry {
    level: MenuLevel(0),
    index: 1,
};

fn theme_row(index: usize) -> MenuHit {
    MenuHit::Entry {
        level: MenuLevel(1),
        index,
    }
}

#[test]
fn the_theme_under_the_pointer_is_previewed() {
    let mut menu = theme_menu();
    // Opening the submenu selects its first theme without previewing it.
    menu.hover(THEMES_ROW);
    assert_eq!(menu.depth(), 1);
    assert_eq!(menu.previewed_theme(), None);

    menu.hover(theme_row(1));
    assert_eq!(menu.previewed_theme(), Some("Light"));
    menu.hover(theme_row(0));
    assert_eq!(menu.previewed_theme(), Some("Dark"));
    // Blank space of the submenu keeps the last theme.
    menu.hover(MenuHit::Box);
    assert_eq!(menu.previewed_theme(), Some("Dark"));

    // Back on the main menu, or outside it: no preview.
    menu.hover(THEMES_ROW);
    assert_eq!(menu.previewed_theme(), None);
    menu.hover(theme_row(1));
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index: 0,
    });
    assert_eq!(menu.previewed_theme(), None);
    menu.hover(theme_row(1));
    menu.hover(MenuHit::Outside);
    assert_eq!(menu.previewed_theme(), None);
}

#[test]
fn the_theme_reached_with_the_arrows_is_previewed() {
    let mut menu = theme_menu();
    menu.key(&Key::Named(NamedKey::ArrowDown), None);
    menu.key(&Key::Named(NamedKey::ArrowDown), None);
    menu.key(&Key::Named(NamedKey::ArrowRight), None);
    assert_eq!(menu.depth(), 1);
    assert_eq!(menu.previewed_theme(), None);
    menu.key(&Key::Named(NamedKey::ArrowDown), None);
    assert_eq!(menu.previewed_theme(), Some("Light"));
    // Escape closes the submenu and ends the preview.
    menu.key(&Key::Named(NamedKey::Escape), None);
    assert_eq!(menu.previewed_theme(), None);
}

#[test]
fn active_theme_is_marked_and_hits_can_be_chosen() {
    let mut menu = ContextMenu::new(
        (0.0, 0.0),
        vec![Item::Submenu {
            label: UiText::user("Themes"),
            entries: vec![Item::Entry {
                label: UiText::user("Dark"),
                shortcut: None,
                accelerator: None,
                enabled: true,
                command: Command::Theme("Dark".into()),
            }],
        }],
    )
    .with_active_theme("Dark");
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index: 0,
    });
    assert_eq!(menu.depth(), 1);
    let layout = MenuLayout::new(&menu, Rect::from_size(400, 200), METRICS, width);
    let submenu = &layout.submenus[0];
    assert!(submenu.rows[0].current);
    assert_eq!(
        menu.choose(MenuHit::Entry {
            level: MenuLevel(1),
            index: 0,
        }),
        Some(Outcome::Run(Command::Theme("Dark".into())))
    );
}

#[test]
fn the_new_tab_menu_lists_profiles_then_layouts_then_saving() {
    let profiles = ["home".to_owned(), "work".to_owned()];
    let layouts = ["dev".to_owned()];
    let keys = Keybindings::default();
    let commands = |items: Vec<Item>| {
        items
            .into_iter()
            .map(|item| match item {
                Item::Entry { command, .. } => Some(command),
                Item::Separator | Item::Submenu { .. } | Item::Unavailable { .. } => None,
            })
            .collect::<Vec<_>>()
    };
    let launch = |launch| Some(Command::Launch(launch));
    let items = new_tab_menu(&profiles, Some("work"), &layouts, &keys, Lang::EnUs);
    assert!(matches!(
        &items[0],
        Item::Entry { label, .. } if label.contains("(default)")
    ));
    assert_eq!(
        commands(items),
        [
            launch(Launch::NewTab("work".into())),
            launch(Launch::NewTab("home".into())),
            None,
            launch(Launch::OpenLayout("dev".into())),
            None,
            launch(Launch::SaveLayout),
        ]
    );
    // Without any file, only saving is offered.
    let items = new_tab_menu(&[], None, &[], &keys, Lang::EnUs);
    assert_eq!(commands(items), [launch(Launch::SaveLayout)]);
}

fn accelerated(label: &str, accelerator: Option<char>, enabled: bool, action: Action) -> Item {
    Item::Entry {
        label: UiText::user(label),
        shortcut: None,
        accelerator,
        enabled,
        command: Command::Action(action),
    }
}

fn typed(menu: &mut ContextMenu, text: &str) -> Option<Outcome> {
    menu.key(&Key::Character(text.into()), Some(text))
}

#[test]
fn an_accelerator_chooses_its_entry_whatever_the_case() {
    let mut menu = ContextMenu::new(
        (0.0, 0.0),
        vec![
            accelerated("Copy", Some('c'), true, Action::Copy),
            accelerated("Paste", Some('P'), true, Action::Paste),
        ],
    );
    let run = |action| Some(Outcome::Run(Command::Action(action)));
    assert_eq!(typed(&mut menu, "c"), run(Action::Copy));
    assert_eq!(typed(&mut menu, "C"), run(Action::Copy));
    assert_eq!(typed(&mut menu, "p"), run(Action::Paste));
    assert_eq!(typed(&mut menu, "x"), None);
    assert_eq!(typed(&mut menu, "cp"), None);
    assert_eq!(menu.key(&Key::Named(NamedKey::Shift), None), None);
}

#[test]
fn an_accelerator_ignores_disabled_entries_and_menus_without_accelerators() {
    let mut menu = ContextMenu::new(
        (0.0, 0.0),
        vec![accelerated("Copy", Some('c'), false, Action::Copy)],
    );
    assert_eq!(typed(&mut menu, "c"), None);
    let mut menu = ContextMenu::new(
        (0.0, 0.0),
        pane_menu(&context(), &Keybindings::default(), Lang::EnUs),
    );
    assert_eq!(typed(&mut menu, "c"), None);
    assert_eq!(menu.hovered, None);
}

#[test]
fn an_accelerator_acts_in_the_innermost_open_menu() {
    let mut menu = ContextMenu::new(
        (0.0, 0.0),
        vec![
            Item::Submenu {
                label: UiText::user("more"),
                entries: vec![accelerated("Paste", Some('v'), true, Action::Paste)],
            },
            accelerated("Copy", Some('c'), true, Action::Copy),
        ],
    );
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index: 0,
    });
    assert_eq!(typed(&mut menu, "c"), None);
    assert_eq!(
        typed(&mut menu, "v"),
        Some(Outcome::Run(Command::Action(Action::Paste)))
    );
}

#[test]
fn the_accelerator_is_drawn_in_the_shortcut_column() {
    let menu = ContextMenu::new(
        (0.0, 0.0),
        vec![
            accelerated("Copy the targets", Some('c'), true, Action::Copy),
            accelerated("Paste", None, true, Action::Paste),
        ],
    );
    let layout = MenuLayout::new(&menu, Rect::from_size(800, 600), METRICS, width);
    let (letter, x) = layout.rows[0].shortcut.clone().expect("accelerator");
    assert_eq!(letter, "C");
    assert!(x >= layout.rows[0].text_x + width("Copy the targets") + SHORTCUT_GAP);
    assert!(x + width(&letter) <= layout.rect.x + layout.rect.width);
    assert_eq!(layout.rows[1].shortcut, None);
}

#[test]
fn the_assistant_entries_only_show_with_a_target() {
    let labels = |assistant| {
        let context = MenuContext {
            assistant,
            ..context()
        };
        let items = pane_menu(&context, &Keybindings::default(), Lang::EnUs);
        items
            .iter()
            .filter_map(|item| match item {
                Item::Submenu { label, entries } if label == "Assistant" => Some(entries),
                _ => None,
            })
            .flatten()
            .filter_map(|item| match item {
                Item::Entry {
                    command: Command::Assistant(action, clicked),
                    ..
                } => Some((*action, *clicked)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let clicked = Some(BlockId(3));
    assert_eq!(labels(None), []);
    assert_eq!(
        labels(Some(AssistantState {
            clicked,
            fix: false
        })),
        [(Asked::Explain, clicked), (Asked::Ask, clicked)]
    );
    assert_eq!(
        labels(Some(AssistantState { clicked, fix: true })),
        [
            (Asked::Explain, clicked),
            (Asked::Fix, clicked),
            (Asked::Ask, clicked)
        ]
    );
}

/// The commands of the submenu moving the tab 2 to `moves`, `None` without submenu.
fn move_entries(moves: &MoveTargets) -> Option<Vec<Option<Command>>> {
    let items = tab_menu(
        2,
        &context(),
        moves,
        &GroupChoices::default(),
        &Keybindings::default(),
        Lang::EnUs,
    );
    items.iter().find_map(|item| match item {
        Item::Submenu { label, entries } if label.as_str() == "Move to window" => Some(
            entries
                .iter()
                .map(|entry| match entry {
                    Item::Entry { command, .. } => Some(command.clone()),
                    Item::Submenu { .. } | Item::Separator | Item::Unavailable { .. } => None,
                })
                .collect(),
        ),
        _ => None,
    })
}

#[test]
fn the_tab_menu_moves_the_clicked_tab_to_the_offered_windows() {
    let window = OtherWindow {
        window: WindowId(5),
        title: "~/dev".into(),
        tabs: 2,
    };
    let to = |to| Some(Command::MoveTab { tab: 2, to });
    assert_eq!(move_entries(&MoveTargets::default()), None);
    let alone = MoveTargets {
        new_window: false,
        windows: vec![window.clone()],
    };
    assert_eq!(move_entries(&alone), Some(vec![to(Some(WindowId(5)))]));
    let both = MoveTargets {
        new_window: true,
        windows: vec![window],
    };
    assert_eq!(
        move_entries(&both),
        Some(vec![to(None), None, to(Some(WindowId(5)))])
    );
    let new_only = MoveTargets {
        new_window: true,
        windows: Vec::new(),
    };
    assert_eq!(move_entries(&new_only), Some(vec![to(None)]));
}

#[test]
fn the_pointer_hits_the_menu_as_laid_out_last() {
    let mut menu = ContextMenu::new((10.0, 10.0), two_items()).with_line_height(20.0);
    assert_eq!(menu.hit_at(0.0, 0.0), MenuHit::Box);
    menu.hover_at(12.0, 20.0);
    assert_eq!(menu.hovered, None);
    let layout = menu.lay_out(Rect::from_size(400, 300), width).clone();
    let row = layout.rows[1].rect;
    assert!((row.height - 28.0).abs() < f32::EPSILON);
    menu.hover_at(row.x + 1.0, row.y + 1.0);
    assert_eq!(menu.hovered, Some(1));
    assert_eq!(menu.hit_at(399.0, 299.0), MenuHit::Outside);
}

fn two_items() -> Vec<Item> {
    vec![
        accelerated("Copy", None, true, Action::Copy),
        accelerated("Paste", None, true, Action::Paste),
    ]
}

/// The tab menu of tab 2, colored `current`, with its color submenu open.
fn color_menu(current: Option<TabColor>) -> ContextMenu {
    let items = tab_menu(
        2,
        &context(),
        &MoveTargets::default(),
        &GroupChoices::default(),
        &Keybindings::default(),
        Lang::EnUs,
    );
    let index = items
        .iter()
        .position(|item| matches!(item, Item::Submenu { label, .. } if label == "Color"))
        .expect("color submenu");
    let mut menu = ContextMenu::new((0.0, 0.0), items);
    menu.set_tab_colors(TabColors::new(&Palette::default(), current));
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index,
    });
    menu
}

fn color_rows(menu: &ContextMenu) -> Vec<MenuRow> {
    let layout = MenuLayout::new(menu, Rect::from_size(800, 800), METRICS, width);
    layout.submenus[0]
        .rows
        .iter()
        .filter(|row| !row.separator)
        .cloned()
        .collect()
}

#[test]
fn the_color_submenu_offers_the_named_colors_another_one_and_the_default() {
    let palette = Palette::default();
    let rows = color_rows(&color_menu(None));
    let labels: Vec<String> = rows
        .iter()
        .map(|row| row.label.as_ref().unwrap().to_string())
        .collect();
    assert_eq!(
        labels,
        [
            "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "Other...", "Default"
        ]
    );
    for (row, named) in rows.iter().zip(NamedTabColor::ALL) {
        let (color, square) = row.swatch.expect("swatch");
        assert_eq!(color, palette.indexed[named.ansi_index()]);
        assert!(square.x + square.width < row.text_x, "before the label");
    }
    assert!(rows[6].swatch.is_none() && rows[7].swatch.is_none());
    // Every label of the submenu starts at the same place.
    assert!(rows.iter().all(|row| row.text_x == rows[0].text_x));
    // Without a color, the default is the current one.
    let current: Vec<bool> = rows.iter().map(|row| row.current).collect();
    assert_eq!(
        current,
        [false, false, false, false, false, false, false, true]
    );
}

#[test]
fn the_color_submenu_marks_the_color_of_the_tab() {
    let green = TabColor::Named(NamedTabColor::Green);
    let rows = color_rows(&color_menu(Some(green)));
    assert!(rows[1].current);
    assert_eq!(rows.iter().filter(|row| row.current).count(), 1);

    let custom = Rgb { r: 1, g: 2, b: 3 };
    let rows = color_rows(&color_menu(Some(TabColor::Custom(custom))));
    assert!(rows[6].current);
    assert_eq!(rows[6].swatch.map(|(color, _)| color), Some(custom));
    assert_eq!(rows.iter().filter(|row| row.current).count(), 1);
}

#[test]
fn the_color_entries_color_the_clicked_tab() {
    let choose = |index| {
        let menu = color_menu(None);
        menu.choose(MenuHit::Entry {
            level: MenuLevel(1),
            index,
        })
    };
    assert_eq!(
        choose(0),
        Some(Outcome::Run(Command::SetTabColor {
            tab: 2,
            color: Some(TabColor::Named(NamedTabColor::Red)),
        }))
    );
    assert_eq!(choose(6), Some(Outcome::Run(Command::CustomTabColor(2))));
    assert_eq!(
        choose(8),
        Some(Outcome::Run(Command::SetTabColor {
            tab: 2,
            color: None
        }))
    );
}

/// The tab menu of tab 2, of manual icon `current`, with its icon submenu open.
fn icon_menu(current: Option<TabIcon>, theme_rows: usize) -> ContextMenu {
    let context = MenuContext {
        theme_rows,
        ..context()
    };
    let items = tab_menu(
        2,
        &context,
        &MoveTargets::default(),
        &GroupChoices::default(),
        &Keybindings::default(),
        Lang::EnUs,
    );
    let index = items
        .iter()
        .position(|item| matches!(item, Item::Submenu { label, .. } if label == "Icon"))
        .expect("icon submenu");
    let mut menu = ContextMenu::new((0.0, 0.0), items);
    menu.set_tab_icon(current);
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index,
    });
    menu
}

fn icon_rows(menu: &ContextMenu) -> Vec<MenuRow> {
    let layout = MenuLayout::new(menu, Rect::from_size(800, 2000), METRICS, width);
    layout.submenus[0]
        .rows
        .iter()
        .filter(|row| !row.separator)
        .cloned()
        .collect()
}

#[test]
fn the_icon_submenu_offers_automatic_then_every_icon_with_its_glyph() {
    let rows = icon_rows(&icon_menu(None, 30));
    assert_eq!(rows.len(), 1 + TabIcon::ALL.len());
    assert_eq!(rows[0].label.as_ref().unwrap().to_string(), "Automatic");
    assert!(rows[0].icon.is_none() && rows[0].current);
    for (row, icon) in rows[1..].iter().zip(TabIcon::ALL) {
        let (shown, square) = row.icon.expect("icon");
        assert_eq!(shown, icon);
        assert!(square.x + square.width <= row.text_x);
        assert!(!row.current);
    }
    assert!(rows.iter().all(|row| row.text_x == rows[0].text_x));
}

#[test]
fn the_icon_submenu_marks_the_icon_of_the_tab_and_sets_the_clicked_one() {
    let menu = icon_menu(Some(TabIcon::Editor), 30);
    let rows = icon_rows(&menu);
    let current: Vec<_> = rows.iter().filter(|row| row.current).collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].icon.map(|(icon, _)| icon), Some(TabIcon::Editor));
    let choose = |index| {
        menu.choose(MenuHit::Entry {
            level: MenuLevel(1),
            index,
        })
    };
    assert_eq!(
        choose(0),
        Some(Outcome::Run(Command::SetTabIcon { tab: 2, icon: None }))
    );
    assert_eq!(
        choose(2),
        Some(Outcome::Run(Command::SetTabIcon {
            tab: 2,
            icon: Some(TabIcon::Shell)
        }))
    );
}

#[test]
fn a_long_icon_submenu_goes_on_behind_more() {
    let rows = icon_rows(&icon_menu(None, 8));
    assert_eq!(rows.len(), 7, "{rows:?}");
    let more = rows.last().unwrap();
    assert!(more.submenu_arrow);
}

fn tab_group(id: u128, name: &str, collapsed: bool) -> TabGroup {
    TabGroup {
        id: Uuid::from_u128(id),
        name: name.to_owned(),
        color: TabColor::Named(NamedTabColor::Green),
        collapsed,
    }
}

/// Every row of `items`, separators as `---`.
fn rows(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            Item::Entry { label, .. } | Item::Submenu { label, .. } => label.to_string(),
            Item::Unavailable { label, .. } => label.to_string(),
            Item::Separator => "---".to_owned(),
        })
        .collect()
}

fn submenu<'a>(items: &'a [Item], name: &str) -> &'a [Item] {
    items
        .iter()
        .find_map(|item| match item {
            Item::Submenu { label, entries } if &**label == name => Some(entries.as_slice()),
            _ => None,
        })
        .unwrap()
}

/// The tab menu of tab 3, offered `groups` and a window to move to.
fn tab_menu_in(groups: &[TabGroup], current: Option<u128>) -> Vec<Item> {
    tab_menu(
        3,
        &context(),
        &MoveTargets {
            new_window: true,
            windows: Vec::new(),
        },
        &GroupChoices {
            groups,
            current: current.map(Uuid::from_u128),
        },
        &Keybindings::default(),
        Lang::EnUs,
    )
}

#[test]
fn the_tab_menu_of_a_tab_off_a_group_is_grouped_into_sections() {
    let groups = [tab_group(1, "api", false), tab_group(2, "web", false)];
    let items = tab_menu_in(&groups, None);

    assert_eq!(
        rows(&items),
        [
            "New tab",
            "Close the tab",
            "---",
            "Move to window",
            "---",
            "Add to group",
            "---",
            "Rename the tab",
            "Color",
            "Icon",
            "---",
            "Toggle presentation mode",
            "Settings",
            "Themes",
            "Quit Graphene"
        ]
    );
    let entries = submenu(&items, "Add to group");
    assert_eq!(rows(entries), ["New tab group", "---", "api", "web"]);
    assert!(matches!(
        &entries[2],
        Item::Entry {
            command: Command::AddTabToGroup { tab: 3, group, .. },
            ..
        } if *group == Uuid::from_u128(1)
    ));
}

#[test]
fn the_tab_menu_of_a_tab_in_a_group_leaves_it_or_moves_to_another() {
    let groups = [tab_group(1, "api", false), tab_group(2, "web", false)];
    let items = tab_menu_in(&groups, Some(2));

    assert_eq!(
        rows(&items),
        [
            "New tab",
            "Close the tab",
            "---",
            "Move to window",
            "---",
            "Remove from the group",
            "Move to group",
            "---",
            "Rename the tab",
            "Color",
            "Icon",
            "---",
            "Toggle presentation mode",
            "Settings",
            "Themes",
            "Quit Graphene"
        ]
    );
    assert!(matches!(
        entry_at(&items, "Remove from the group"),
        Item::Entry {
            command: Command::RemoveTabFromGroup(3),
            ..
        }
    ));
    assert_eq!(
        rows(submenu(&items, "Move to group")),
        ["New tab group", "---", "api"]
    );
}

#[test]
fn a_group_submenu_without_other_group_only_offers_a_new_one() {
    let own = [tab_group(1, "api", false)];
    for (groups, current, name) in [
        (&own[..], Some(1), "Move to group"),
        (&[], None, "Add to group"),
    ] {
        let items = tab_menu_in(groups, current);
        assert_eq!(rows(submenu(&items, name)), ["New tab group"]);
    }
}

#[test]
fn the_group_submenu_draws_the_color_of_each_other_group() {
    let groups = [tab_group(1, "api", false), tab_group(2, "web", false)];
    let items = tab_menu_in(&groups, Some(2));
    let index = items
        .iter()
        .position(|item| matches!(item, Item::Submenu { label, .. } if label == "Move to group"))
        .expect("group submenu");
    let mut menu = ContextMenu::new((0.0, 0.0), items);
    let palette = Palette::default();
    menu.set_tab_colors(TabColors::new(&palette, None));
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index,
    });
    let rows = color_rows(&menu);

    assert!(rows[0].swatch.is_none());
    let (color, square) = rows[1].swatch.expect("swatch");
    assert_eq!(color, palette.indexed[NamedTabColor::Green.ansi_index()]);
    assert!(square.x + square.width < rows[1].text_x, "before the label");
    assert_eq!(rows[0].text_x, rows[1].text_x);
    assert!(rows.iter().all(|row| !row.current));
}

#[test]
fn the_tab_menu_has_no_move_section_without_a_target() {
    let items = tab_menu(
        0,
        &context(),
        &MoveTargets::default(),
        &GroupChoices::default(),
        &Keybindings::default(),
        Lang::EnUs,
    );
    assert_eq!(
        rows(&items)[..4],
        ["New tab", "Close the tab", "---", "Add to group"]
    );
}

#[test]
fn the_menu_of_a_group_label_renames_colors_collapses_and_ungroups() {
    let open = group_menu(&tab_group(1, "api", false), false, Lang::EnUs);
    assert_eq!(
        labels(&open),
        [
            "Rename the group",
            "Color",
            "Collapse the group",
            "Ungroup the tabs"
        ]
    );
    // Collapsing it would hide every tab.
    assert!(matches!(&open[2], Item::Entry { enabled: false, .. }));
    assert_eq!(submenu(&open, "Color").len(), 7);

    let collapsed = group_menu(&tab_group(1, "api", true), false, Lang::EnUs);
    assert!(matches!(
        &collapsed[2],
        Item::Entry {
            enabled: true,
            command: Command::SetGroupCollapsed {
                collapsed: false,
                ..
            },
            ..
        }
    ));
}

#[test]
fn the_block_menu_opens_and_closes_the_filter_of_an_output() {
    let keys = Keybindings::default();
    let mut ctx = context();
    let mut block = BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    };
    let open = FilterMenu::Open {
        result: true,
        command: true,
    };
    for (filter, label) in [
        (FilterMenu::Closed, "Filter the output"),
        (open, "Show the text"),
    ] {
        block.filter = Some(filter);
        ctx.block = Some(block);
        let items = pane_menu(&ctx, &keys, Lang::EnUs);
        assert!(matches!(
            entry_at(submenu(&items, "Block"), label),
            Item::Entry {
                command: Command::BlockFilter(BlockId(9)),
                enabled: true,
                shortcut: Some(_),
                ..
            }
        ));
    }
    block.filter = None;
    ctx.block = Some(block);
    assert!(
        !submenu(&pane_menu(&ctx, &keys, Lang::EnUs), "Block")
            .iter()
            .any(|item| matches!(
                item,
                Item::Entry {
                    command: Command::BlockFilter(_),
                    ..
                }
            ))
    );
}

#[test]
fn the_block_menus_select_and_deselect_blocks() {
    let keys = Keybindings::default();
    let mut ctx = context();
    let mut block = BlockState {
        watch_unavailable: None,
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    };
    let command_of = |items: &[Item], label: &str| match entry_at(items, label) {
        Item::Entry {
            command, enabled, ..
        } => (command.clone(), *enabled),
        item => panic!("not an entry: {item:?}"),
    };
    let has = |items: &[Item], wanted: &str| {
        items
            .iter()
            .any(|item| matches!(item, Item::Entry { label, .. } if label.as_str() == wanted))
    };
    let clear = Command::Action(Action::ClearBlockSelection);

    ctx.block = Some(block);
    for menu in [pane_menu, block_menu] {
        let items = submenu(&menu(&ctx, &keys, Lang::EnUs), "Block").to_vec();
        assert_eq!(
            command_of(&items, "Select block"),
            (Command::BlockSelect(BlockId(9)), true)
        );
        assert_eq!(
            command_of(&items, "Select up to here"),
            (Command::BlockSelectUntil(BlockId(9)), false)
        );
        assert!(!has(&items, "Deselect all"));
    }

    block.target = BlockTarget::Selection;
    block.extendable = true;
    ctx.block = Some(block);
    ctx.blocks_selected = true;
    let items = submenu(&block_menu(&ctx, &keys, Lang::EnUs), "Block").to_vec();
    assert_eq!(
        command_of(&items, "Deselect block"),
        (Command::BlockSelect(BlockId(9)), true)
    );
    assert!(!has(&items, "Select block"));
    assert!(command_of(&items, "Select up to here").1);
    assert_eq!(command_of(&items, "Deselect all"), (clear.clone(), true));
    assert!(!matches!(items.last(), Some(Item::Separator)));

    // Off the blocks, a selection can still be dropped.
    ctx.block = None;
    let items = pane_menu(&ctx, &keys, Lang::EnUs);
    assert_eq!(command_of(&items, "Deselect all"), (clear, true));
    assert!(!has(&items, "Select up to here"));
}

#[test]
fn the_export_entry_names_how_many_blocks_when_there_are_several() {
    let label = |count| i18n::text(Lang::EnUs, &export_label(count)).into_string();
    assert_eq!(label(0), "Export block…");
    assert_eq!(label(1), "Export block…");
    assert_eq!(label(2), "Export 2 blocks…");
}

#[test]
fn the_block_menu_reruns_its_block_or_tells_why_not() {
    let keys = Keybindings::default();
    let mut ctx = context();
    let mut block = BlockState {
        watch_unavailable: None,
        target: BlockTarget::Selection,
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 2,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(8),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    };
    ctx.block = Some(block);
    assert!(matches!(
        entry_at(
            submenu(&block_menu(&ctx, &keys, Lang::EnUs), "Block"),
            "Rerun block"
        ),
        Item::Entry {
            command: Command::BlockRerun(BlockId(9)),
            enabled: true,
            shortcut: None,
            ..
        }
    ));

    block.rerun_unavailable = Some(Unavailable::OtherHost);
    ctx.block = Some(block);
    let items = block_menu(&ctx, &keys, Lang::EnUs);
    assert!(matches!(
        entry_at(submenu(&items, "Block"), "Rerun block"),
        Item::Unavailable { reason, .. }
            if reason.as_str() == "The prompt is not on the host this command ran on."
    ));

    // Its reason shows on the row of the submenu, which cannot be chosen.
    let index = items
        .iter()
        .position(|item| matches!(item, Item::Submenu { label, .. } if label == "Block"))
        .expect("block submenu");
    let mut menu = ContextMenu::new((0.0, 0.0), items);
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index,
    });
    let window = Rect::from_size(800, 600);
    let row = menu.lay_out(window, width).submenus[0].rows[0].clone();
    assert!(!row.enabled);
    assert!(row.reason.is_some());
}

#[test]
fn a_block_is_watched_or_says_why_not_and_a_watch_can_be_stopped() {
    let mut ctx = context();
    ctx.block = Some(BlockState {
        watch_unavailable: Some(Unavailable::Remote),
        target: BlockTarget::One(BlockId(9)),
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    });
    let keys = Keybindings::default();
    let items = block_menu(&ctx, &keys, Lang::EnUs);
    assert!(matches!(
        entry_at(submenu(&items, "Block"), "Rerun block on each change"),
        Item::Unavailable { .. }
    ));
    let stop = |items: &[Item]| {
        items.iter().any(|item| {
            matches!(
                item,
                Item::Entry {
                    command: Command::StopWatch,
                    ..
                }
            )
        })
    };
    assert!(!stop(&items));
    // A running command can still be stopped from watching.
    ctx.watching = true;
    if let Some(block) = &mut ctx.block {
        block.finished = false;
    }
    assert!(stop(&block_menu(&ctx, &keys, Lang::EnUs)));
    // Wherever the pane is clicked.
    ctx.block = None;
    assert!(stop(&pane_menu(&ctx, &keys, Lang::EnUs)));
}

/// Every row of `items` and of its submenus, indented under theirs.
fn tree(items: &[Item]) -> Vec<String> {
    let mut lines = Vec::new();
    for item in items {
        match item {
            Item::Submenu { label, entries } if &**label != "Themes" => {
                lines.push(format!("{label} >"));
                lines.extend(tree(entries).iter().map(|line| format!("  {line}")));
            }
            item => lines.extend(rows(std::slice::from_ref(item))),
        }
    }
    lines
}

fn finished_block() -> BlockState {
    BlockState {
        target: BlockTarget::One(BlockId(9)),
        rerun_target: BlockId(9),
        rerun_unavailable: None,
        watch_unavailable: None,
        command_copyable: true,
        output_copyable: true,
        folded: false,
        exportable: 1,
        comparable: false,
        markable: true,
        previous_run: false,
        compare_marked: false,
        finished: true,
        bookmarkable: true,
        bookmarked: false,
        clicked: BlockId(9),
        extendable: false,
        nameable: true,
        structured: None,
        filter: None,
    }
}

const PANE_ROWS: [&str; 7] = [
    "Copy",
    "Paste",
    "---",
    "Split vertically",
    "Split horizontally",
    "Zoom the pane",
    "Close pane",
];

const APPLICATION_ROWS: [&str; 5] = [
    "---",
    "Toggle presentation mode",
    "Settings",
    "Themes",
    "Quit Graphene",
];

/// The pane menu of `context`, which holds `before`, the clipboard and pane actions,
/// `middle`, then the application entries.
fn assert_pane_tree(context: &MenuContext<'_>, before: &[&str], middle: &[&str]) {
    let items = pane_menu(context, &Keybindings::default(), Lang::EnUs);
    let expected = [before, &PANE_ROWS, middle, &APPLICATION_ROWS].concat();
    assert_eq!(tree(&items), expected);
}

#[test]
fn the_pane_menu_on_a_block_groups_its_actions_in_submenus() {
    let mut block = finished_block();
    block.structured = Some((Format::Json, false));
    block.filter = Some(FilterMenu::Closed);
    let context = MenuContext {
        block: Some(block),
        ..context()
    };
    assert_pane_tree(
        &context,
        &[],
        &[
            "---",
            "Copy block command",
            "Copy block output",
            "Copy block",
            "---",
            "Block >",
            "  Rerun block",
            "  Rerun block on each change",
            "  ---",
            "  Copy block command",
            "  Copy block output",
            "  Copy block",
            "  Export block…",
            "  Fold block",
            "  ---",
            "  Compare with previous run",
            "  Mark for comparison",
            "  Compare with marked block",
            "  ---",
            "  Show as JSON",
            "  Filter the output",
            "  ---",
            "  Bookmark block",
            "  Name the bookmark",
            "  ---",
            "  Select block",
            "  Select up to here",
        ],
    );
}

#[test]
fn the_pane_menu_off_a_block_keeps_what_acts_on_a_selection() {
    assert_pane_tree(&context(), &[], &[]);
    let selected = MenuContext {
        watching: true,
        blocks_selected: true,
        assistant: Some(AssistantState {
            clicked: None,
            fix: false,
        }),
        ..context()
    };
    assert_pane_tree(
        &selected,
        &["Stop watching", "---"],
        &[
            "---",
            "Assistant >",
            "  Explain with the assistant",
            "  Ask the assistant a question",
            "Deselect all",
        ],
    );
}

#[test]
fn the_pane_menu_of_a_structured_view_puts_its_copies_under_data() {
    let view = ViewMenu {
        spot: Spot::Other,
        targets: vec![Target::Json],
        shown: None,
    };
    let mut block = finished_block();
    block.structured = Some((Format::Json, true));
    block.target = BlockTarget::Selection;
    let context = MenuContext {
        block: Some(block),
        blocks_selected: true,
        view: Some((BlockId(9), &view)),
        ..context()
    };
    assert_pane_tree(
        &context,
        &[],
        &[
            "---",
            "Copy block command",
            "Copy block output",
            "Copy block",
            "---",
            "Block >",
            "  Rerun block",
            "  Rerun block on each change",
            "  ---",
            "  Copy block command",
            "  Copy block output",
            "  Copy block",
            "  Export block…",
            "  Fold block",
            "  ---",
            "  Compare with previous run",
            "  Mark for comparison",
            "  Compare with marked block",
            "  ---",
            "  Show the text",
            "  ---",
            "  Bookmark block",
            "  Name the bookmark",
            "  ---",
            "  Deselect block",
            "  Select up to here",
            "  Deselect all",
            "Data >",
            "  Copy all",
            "  Export data >",
            "    JSON",
        ],
    );
}

#[test]
fn the_pane_menu_on_the_running_command_only_marks_and_selects_it() {
    let mut block = finished_block();
    block.finished = false;
    let context = MenuContext {
        block: Some(block),
        watching: true,
        ..context()
    };
    assert_pane_tree(
        &context,
        &["Stop watching", "---"],
        &[
            "---",
            "Block >",
            "  Bookmark block",
            "  Name the bookmark",
            "  ---",
            "  Select block",
            "  Select up to here",
        ],
    );
}

#[test]
fn sections_are_separated_once_and_the_empty_ones_dropped() {
    let item = |label: &str| accelerated(label, None, true, Action::Copy);
    let items = sections(vec![
        Vec::new(),
        vec![item("a")],
        Vec::new(),
        Vec::new(),
        vec![item("b"), item("c")],
        Vec::new(),
    ]);
    assert_eq!(rows(&items), ["a", "---", "b", "c"]);
    assert!(sections(vec![Vec::new()]).is_empty());
}

#[test]
fn copy_block_follows_the_output_copy_and_needs_a_command_or_an_output() {
    let keys = Keybindings::default();
    let mut ctx = context();
    for (command_copyable, output_copyable) in [(true, false), (false, true), (false, false)] {
        ctx.block = Some(BlockState {
            command_copyable,
            output_copyable,
            ..finished_block()
        });
        let items = pane_menu(&ctx, &keys, Lang::EnUs);
        for menu in [&items[..], submenu(&items, "Block")] {
            let Item::Entry {
                command, enabled, ..
            } = entry_at(menu, "Copy block")
            else {
                panic!("Copy block is an entry");
            };
            assert_eq!(
                *command,
                Command::BlockCopyWhole(BlockTarget::One(BlockId(9)))
            );
            assert_eq!(*enabled, command_copyable || output_copyable);
        }
    }
}

#[test]
fn two_selected_finished_blocks_can_be_compared_from_the_block_submenu() {
    let keys = Keybindings::default();
    let menu = |comparable| {
        let mut ctx = context();
        ctx.block = Some(BlockState {
            comparable,
            ..finished_block()
        });
        tree(&pane_menu(&ctx, &keys, Lang::EnUs))
    };
    let offered = |lines: Vec<String>| lines.iter().any(|line| line.contains("Compare outputs"));

    assert!(offered(menu(true)));
    assert!(!offered(menu(false)));
}

#[test]
fn the_block_submenu_greys_out_the_comparisons_which_do_not_apply() {
    let keys = Keybindings::default();
    let entries = |block: BlockState| {
        let mut ctx = context();
        ctx.block = Some(block);
        let menu = pane_menu(&ctx, &keys, Lang::EnUs);
        submenu(&menu, "Block")
            .iter()
            .filter_map(|item| match item {
                Item::Entry {
                    enabled, command, ..
                } => Some((command.clone(), *enabled)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let clicked = BlockId(9);
    let commands = [
        Command::BlockComparePrevious(clicked),
        Command::BlockMarkForCompare(clicked),
        Command::BlockCompareMarked(clicked),
    ];

    for applies in [true, false] {
        let shown = entries(BlockState {
            previous_run: applies,
            markable: applies,
            compare_marked: applies,
            ..finished_block()
        });
        for command in &commands {
            assert!(shown.contains(&(command.clone(), applies)), "{command:?}");
        }
    }
}

#[test]
fn the_secrets_of_the_labels_are_masked_in_the_menus_and_their_submenus() {
    let token = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";
    let named = |label: &str| Item::Entry {
        label: UiText::user(label.to_owned()),
        shortcut: None,
        accelerator: None,
        enabled: true,
        command: Command::CloseTab(0),
    };
    let mut items = vec![
        named(token),
        Item::Separator,
        Item::Submenu {
            label: UiText::user("Groups".to_owned()),
            entries: vec![named(token)],
        },
    ];
    let redactor = RefCell::new(Redactor::default());

    mask_labels(&mut items, ScreenMask::new(Some(&redactor)));

    let bullets = "•".repeat(token.len());
    let Item::Submenu { label, entries } = &items[2] else {
        panic!("a submenu");
    };
    assert_eq!(label.as_str(), "Groups");
    assert_eq!(labels(&items[..1]), std::slice::from_ref(&bullets));
    assert_eq!(labels(entries), [bullets]);
}
