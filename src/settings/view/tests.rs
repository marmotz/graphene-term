use super::*;
use crate::config::{MinimumContrast, OpenMode};
use crate::i18n::ActionMsg;
use crate::i18n::AiText;
use crate::input::platform::Platform;
use crate::platform::keychain::KeychainError;
use crate::settings::assistant::Reply;
use crate::terminal::copy_mode::CopyMotion;

use egui::Shape;
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use super::model::{LoadErrors, Value};
use crate::config::Config;
use crate::i18n::{SettingsGroup, SettingsMsg, SnippetHint, SnippetLabel, TerminalMsg};
use crate::renderer::egui_layer::visuals;
use crate::settings::trigger_editor::{Preview, Target, TriggerEditor, TriggerQuery};
use crate::theme::appearance::Appearance;
use crate::timeline::triggers::TriggerPreset;
use alacritty_terminal::sync::FairMutex;
use std::sync::Mutex;

fn model(text: &str) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/config.toml");
    let (config, errors) = Config::parse(text, &Config::default(), &file);
    SettingsModel::new(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    )
    .with_platform(Platform::Linux)
}

fn letter(c: &str, code: KeyCode) -> (Key, PhysicalKey) {
    (Key::Character(c.into()), PhysicalKey::Code(code))
}

/// A model whose `keybindings.toml` has these `[keybindings]` entries.
fn model_with_keys(entries: &str) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/keybindings.toml");
    let text = format!("[keybindings]\n{entries}");
    let (tables, errors, _) = Config::parse_keybindings(&text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    let config = Config {
        keybindings: tables.keybindings,
        ..Config::default()
    };
    SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
        .with_platform(Platform::Linux)
}

const CTRL_ALT: ModifiersState = ModifiersState::CONTROL.union(ModifiersState::ALT);

/// Confirms the keys captured so far.
fn enter(view: &mut View, model: &SettingsModel) -> Vec<Change> {
    view.captured_key(
        model,
        &Key::Named(NamedKey::Enter),
        PhysicalKey::Code(KeyCode::Enter),
        ModifiersState::empty(),
    )
}

fn keys_typed(binding: Action, keys: &[&str]) -> Capture {
    let keys = keys.iter().map(|key| Shortcut::parse(key).unwrap());
    Capture::Bind(binding.into(), keys.collect())
}

#[test]
fn a_captured_key_press_binds_the_shortcut() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::Bind(Action::DetachPane.into(), Vec::new())),
        ..View::default()
    };
    // A modifier alone keeps waiting.
    let (control, control_left) = (
        Key::Named(NamedKey::Control),
        PhysicalKey::Code(KeyCode::ControlLeft),
    );
    assert_eq!(
        view.captured_key(&model, &control, control_left, CTRL_ALT),
        vec![]
    );
    assert!(view.capturing());
    let (key, physical) = letter("d", KeyCode::KeyD);
    assert_eq!(view.captured_key(&model, &key, physical, CTRL_ALT), vec![]);
    assert_eq!(
        view.capturing,
        Some(keys_typed(Action::DetachPane, &["Ctrl+Alt+D"]))
    );
    assert_eq!(
        enter(&mut view, &model),
        vec![Change::Set(
            vec!["keybindings".into(), "Ctrl+Alt+D".into()],
            Value::Text("detach_pane".into())
        )]
    );
    assert!(!view.capturing());
    // Not capturing: the key is not taken.
    assert_eq!(view.captured_key(&model, &key, physical, CTRL_ALT), vec![]);
}

/// A view capturing a key of the mode `git` running `id`.
fn capturing_mode_key(id: &str) -> View {
    View {
        capturing: Some(Capture::ModeKey("git".into(), mode_target(id))),
        ..View::default()
    }
}

fn mode_target(id: &str) -> crate::input::keybindings::Target {
    crate::input::keybindings::parse_mode_binding("A", id)
        .unwrap()
        .1
        .unwrap()
        .0
}

#[test]
fn a_captured_key_is_bound_in_its_mode() {
    let model = model_with_keybindings("[modes.git]\n\"P\" = \"paste\"\n");
    let none = ModifiersState::empty();
    let mut view = capturing_mode_key("copy");
    // Escape cannot be a key of a mode, even with a modifier: still waiting.
    let escape = Key::Named(NamedKey::Escape);
    let physical = PhysicalKey::Code(KeyCode::Escape);
    view.captured_key(&model, &escape, physical, ModifiersState::SHIFT);
    assert!(view.capturing());
    let (c, c_key) = letter("c", KeyCode::KeyC);
    assert_eq!(
        view.captured_key(&model, &c, c_key, none),
        vec![Change::Set(
            vec!["modes".into(), "git".into(), "C".into()],
            Value::Text("copy".into())
        )]
    );
    assert!(!view.capturing());

    // A key already used in the mode waits for "Replace".
    let mut view = capturing_mode_key("copy");
    let (p, p_key) = letter("p", KeyCode::KeyP);
    assert_eq!(view.captured_key(&model, &p, p_key, none), vec![]);
    let conflict = view.modes_ui.conflict.clone().unwrap();
    assert_eq!(conflict.other, mode_target("paste"));
    assert!(view.escape());
    assert_eq!(view.modes_ui.conflict, None);
}

#[test]
fn a_mode_name_is_refused_or_creates_and_renames_the_mode() {
    let model = model_with_keybindings("[modes.git]\n");
    let naming = |from: Option<&str>, text: &str| {
        let mut view = View::default();
        view.modes_ui.naming = Some(modes::Naming {
            from: from.map(str::to_owned),
            text: text.into(),
            error: None,
        });
        let mut changes = Vec::new();
        view.confirm_mode_name(&model, &mut changes);
        (view.modes_ui, changes)
    };
    let (ui, changes) = naming(None, "resize");
    assert_eq!(ui.naming.unwrap().error, Some(NameError::Taken));
    assert_eq!(changes, vec![]);
    let (ui, changes) = naming(None, "work");
    assert_eq!(
        changes,
        vec![Change::AddTable(vec!["modes".into(), "work".into()])]
    );
    assert!(ui.naming.is_none() && ui.unfolded.contains("work"));
    let (_, changes) = naming(Some("git"), "vcs");
    assert_eq!(
        changes,
        vec![Change::RenameMode {
            from: "git".into(),
            to: "vcs".into()
        }]
    );
    let (ui, changes) = naming(Some("git"), "git");
    assert!(ui.naming.is_none() && changes.is_empty());
}

/// The texts of the keyboard section on a screen tall enough to draw it all.
fn mode_texts(ctx: &egui::Context, view: View, keybindings: &str) -> Vec<(String, Rect)> {
    forget(ctx);
    let mut view = view;
    view.section = SettingsSection::Keyboard;
    let model = model_with_keybindings(keybindings);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 6000.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, Lang::EnUs, &model);
    });
    output.textures_delta.clear();
    drawn_texts(&output)
}

#[test]
fn a_captured_sequence_enters_a_mode_after_enter() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::ModeShortcut("resize".into(), Vec::new())),
        ..View::default()
    };
    let (key, physical) = (Key::Character("r".into()), PhysicalKey::Code(KeyCode::KeyR));
    view.captured_key(&model, &key, physical, ModifiersState::CONTROL);
    assert_eq!(
        enter(&mut view, &model),
        vec![Change::Set(
            vec!["keybindings".into(), "Ctrl+R".into()],
            Value::Text("switch_mode:resize".into())
        )]
    );

    let mut view = View::default();
    view.modes_ui.unfolded.insert("resize".into());
    let texts = mode_texts(
        &context(),
        view,
        "[keybindings]\n\"Ctrl+A R\" = \"switch_mode:resize\"\n",
    );
    for text in ["Shortcuts entering this mode", "Ctrl+A R"] {
        assert!(count(&texts, text) >= 1, "{text}: {texts:?}");
    }
}

#[test]
fn the_actions_of_a_new_mode_key_are_filtered_by_name() {
    let mut view = View {
        section: SettingsSection::Keyboard,
        ..View::default()
    };
    view.modes_ui.unfolded.insert("git".into());
    let model = model_with_keybindings("[modes.git]\n");
    let ctx = context();
    let frame = |view: &mut View, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 6000.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::EnUs, &model);
        });
        output.textures_delta.clear();
        drawn_texts(&output)
    };
    frame(&mut view, Vec::new());
    let texts = frame(&mut view, Vec::new());
    let pos = rect_of(&texts, "Add a key for…").center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(
        &mut view,
        vec![egui::Event::PointerMoved(pos), button(true)],
    );
    frame(&mut view, vec![button(false)]);
    let all = frame(&mut view, Vec::new());
    assert_eq!(view.modes_ui.adding, Some(("git".into(), String::new())));

    frame(&mut view, vec![egui::Event::Text("split".into())]);
    let filtered = frame(&mut view, Vec::new());
    assert_eq!(view.modes_ui.adding, Some(("git".into(), "split".into())));
    assert!(count(&filtered, "Split right") > 0, "{filtered:?}");
    assert_eq!(count(&all, "New tab"), 1, "{all:?}");
    assert_eq!(count(&filtered, "New tab"), 0, "{filtered:?}");
}

#[test]
fn the_modes_are_listed_with_their_keys_once_unfolded() {
    let ctx = context();
    let folded = mode_texts(&ctx, View::default(), "");
    for title in [
        "Modes", "New mode", "Resize", "Panes", "Tabs", "Scroll", "Copy",
    ] {
        assert!(count(&folded, title) >= 1, "{title}: {folded:?}");
    }
    assert_eq!(count(&folded, "Leave after"), 0);

    let mut view = View::default();
    view.modes_ui.unfolded.insert("git".into());
    let texts = mode_texts(
        &ctx,
        view,
        "[modes.git]\n\"C\" = \"copy\"\n\"X\" = \"exit_mode\"\n",
    );
    // One checkbox: a key leaving the mode already has none.
    assert_eq!(count(&texts, "Leave after"), 1, "{texts:?}");
    for text in ["Rename", "Delete", "Add a key for…", "C", "X"] {
        assert!(count(&texts, text) >= 1, "{text}: {texts:?}");
    }
    assert_eq!(count(&texts, "Restore"), 0);
    // The checkbox stays right of its key, on the same line.
    let checkbox = rect_of(&texts, "Leave after");
    let key = rect_of(&texts, "C");
    assert!(checkbox.left() > key.right(), "{checkbox:?} {key:?}");
    assert!((checkbox.center().y - key.center().y).abs() < 2.0);

    let mut view = View::default();
    view.modes_ui.unfolded.insert("resize".into());
    let texts = mode_texts(&ctx, view, "[modes.resize]\n\"Q\" = \"exit_mode\"\n");
    assert_eq!(count(&texts, "Restore"), 1, "{texts:?}");
    assert_eq!(count(&texts, "Rename"), 0);
}

#[test]
fn escape_alone_cancels_the_capture() {
    let model = model("");
    let escape = Key::Named(NamedKey::Escape);
    let physical = PhysicalKey::Code(KeyCode::Escape);
    let mut view = View::default();
    for capture in [
        Capture::Bind(Action::DetachPane.into(), Vec::new()),
        // The keys typed are dropped.
        keys_typed(Action::DetachPane, &["Ctrl+Alt+A"]),
        Capture::Field(Field::QuickTerminalHotkey),
    ] {
        view.capturing = Some(capture.clone());
        let changes = view.captured_key(&model, &escape, physical, ModifiersState::empty());
        assert_eq!(changes, vec![], "{capture:?}");
        assert!(!view.capturing(), "{capture:?}");
    }
    // With a modifier, Escape is a shortcut.
    view.capturing = Some(Capture::Bind(Action::DetachPane.into(), Vec::new()));
    view.captured_key(&model, &escape, physical, ModifiersState::SHIFT);
    let changes = enter(&mut view, &model);
    assert_eq!(
        changes,
        vec![Change::Set(
            vec!["keybindings".into(), "Shift+Escape".into()],
            Value::Text("detach_pane".into())
        )]
    );
}

#[test]
fn the_keys_of_a_sequence_accumulate_until_enter() {
    let model = model("");
    let mut view = View {
        capturing: Some(keys_typed(Action::DetachPane, &[])),
        ..View::default()
    };
    let (a, a_key) = letter("a", KeyCode::KeyA);
    let (v, v_key) = letter("v", KeyCode::KeyV);
    assert_eq!(view.captured_key(&model, &a, a_key, CTRL_ALT), vec![]);
    assert_eq!(
        view.captured_key(&model, &v, v_key, ModifiersState::empty()),
        vec![]
    );
    // Escape cannot be part of a sequence, even with a modifier.
    let escape = Key::Named(NamedKey::Escape);
    let physical = PhysicalKey::Code(KeyCode::Escape);
    view.captured_key(&model, &escape, physical, ModifiersState::SHIFT);
    assert_eq!(
        view.capturing,
        Some(keys_typed(Action::DetachPane, &["Ctrl+Alt+A", "V"]))
    );
    assert_eq!(
        enter(&mut view, &model),
        vec![Change::Set(
            vec!["keybindings".into(), "Ctrl+Alt+A V".into()],
            Value::Text("detach_pane".into())
        )]
    );
    assert!(!view.capturing());
}

#[test]
fn a_sequence_starting_with_a_shortcut_is_a_conflict() {
    let model = model("");
    // "Ctrl+Shift+T" opens a tab.
    let mut view = View {
        capturing: Some(keys_typed(Action::DetachPane, &["Ctrl+Shift+T", "X"])),
        ..View::default()
    };
    assert_eq!(enter(&mut view, &model), vec![]);
    assert_eq!(
        view.conflict,
        Some(Conflict {
            binding: Action::DetachPane.into(),
            shortcut: KeySequence::parse("Ctrl+Shift+T X").unwrap(),
            other: ShortcutConflict::Prefix(KeySequence::parse("Ctrl+Shift+T").unwrap()),
        })
    );
}

#[test]
fn a_shortcut_starting_a_sequence_or_entering_a_mode_is_a_conflict() {
    let model = model_with_keys("\"Ctrl+Alt+A V\" = \"split_right\"\n");
    assert_eq!(
        model.add_shortcut(Action::DetachPane, Shortcut::parse("Ctrl+Alt+A").unwrap()),
        Err(ShortcutConflict::Prefix(
            KeySequence::parse("Ctrl+Alt+A V").unwrap()
        ))
    );

    let model = model_with_keys("\"Ctrl+Alt+A R\" = \"switch_mode:resize\"\n");
    let sequence = KeySequence::parse("Ctrl+Alt+A R").unwrap();
    assert!(matches!(
        model.add_shortcut(Action::DetachPane, sequence),
        Err(ShortcutConflict::Mode(_))
    ));
}

#[test]
fn only_a_replaceable_conflict_offers_replace() {
    let prefix = ShortcutConflict::Prefix(KeySequence::parse("Ctrl+Shift+T").unwrap());
    let used = ShortcutConflict::Binding(Action::NewTab.into());
    let replace = i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::Replace));
    for (other, buttons) in [(prefix, 0), (used, 1)] {
        let (texts, _) = shortcut_texts(View {
            filter: ShortcutFilter::Text("Déplacer le panneau dans un nouvel onglet".into()),
            unfolded: BTreeSet::from([Group::Actions(ActionGroup::Panes)]),
            conflict: Some(Conflict {
                binding: Action::DetachPane.into(),
                shortcut: KeySequence::parse("Ctrl+Shift+T X").unwrap(),
                other,
            }),
            ..View::default()
        });
        assert_eq!(count(&texts, &replace), buttons, "{texts:?}");
    }
}

#[test]
fn the_keys_typed_are_shown_as_chips() {
    let (texts, _) = shortcut_texts(View {
        filter: ShortcutFilter::Text("Déplacer le panneau dans un nouvel onglet".into()),
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Panes)]),
        capturing: Some(keys_typed(Action::DetachPane, &["Ctrl+Alt+A", "V"])),
        ..View::default()
    });
    assert_eq!(count(&texts, "Ctrl+Alt+A"), 1, "{texts:?}");
    assert_eq!(count(&texts, "V"), 1, "{texts:?}");
}

/// The actions of the rows kept by a text filter, in French.
fn filter_actions(model: &SettingsModel, text: &str) -> Vec<Action> {
    shortcuts::filtered(
        model.binding_rows(),
        &ShortcutFilter::Text(text.into()),
        Lang::Fr,
    )
    .into_iter()
    .filter_map(|(binding, _)| match binding {
        Binding::Action(action) => Some(action),
        Binding::Launch(_) => None,
    })
    .collect()
}

#[test]
fn the_text_filter_keeps_the_actions_whose_name_contains_it() {
    let model = model("");
    // In the middle of the name.
    assert_eq!(filter_actions(&model, "glet suiv"), vec![Action::NextTab]);
    // Whatever the case.
    let tabs = filter_actions(&model, "ONGLET");
    for action in [Action::NewTab, Action::NextTab, Action::PreviousTab] {
        assert!(tabs.contains(&action), "{action:?}");
    }
    assert!(!tabs.contains(&Action::Copy));
    // Whatever the accents, typed or in the name.
    assert_eq!(filter_actions(&model, "onglét"), tabs);
    assert!(filter_actions(&model, "precedent").contains(&Action::PreviousTab));
    // Nothing matches.
    assert_eq!(filter_actions(&model, "zzz"), vec![]);
    // An empty text or no filter keeps every row.
    let all = model.binding_rows();
    assert_eq!(
        filter_actions(&model, "").len(),
        model.shortcut_rows().len()
    );
    assert_eq!(
        shortcuts::filtered(all.clone(), &ShortcutFilter::None, Lang::Fr),
        all
    );
}

#[test]
fn changing_the_filter_cancels_the_shortcut_being_edited_or_searched() {
    let mut view = View {
        capturing: Some(Capture::Bind(Action::NextTab.into(), Vec::new())),
        conflict: Some(Conflict {
            binding: Action::NextTab.into(),
            shortcut: Shortcut::parse("Ctrl+Shift+T").unwrap().into(),
            other: ShortcutConflict::Binding(Action::NewTab.into()),
        }),
        ..View::default()
    };
    view.set_filter(ShortcutFilter::Text("tab".into()), [Action::NewTab.into()]);
    assert_eq!(view.filter, ShortcutFilter::Text("tab".into()));
    assert!(!view.capturing());
    assert_eq!(view.conflict, None);

    view.capturing = Some(Capture::Search);
    view.set_filter(ShortcutFilter::Text("tab".into()), [Action::NewTab.into()]);
    assert!(!view.capturing());
}

#[test]
fn changing_section_clears_the_filter_and_shows_the_shortcuts_folded_with_the_focus() {
    let mut view = View {
        filter: ShortcutFilter::Text("tab".into()),
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Tabs)]),
        unfolded_before_filter: Some(BTreeSet::from([Group::Actions(ActionGroup::Font)])),
        ..View::default()
    };
    view.select_section(SettingsSection::Keyboard);
    assert_eq!(view.filter, ShortcutFilter::None);
    assert!(view.focus_filter);
    assert!(view.unfolded.is_empty());
    assert_eq!(view.unfolded_before_filter, None);
    view.filter = ShortcutFilter::Text("tab".into());
    view.select_section(SettingsSection::Theme);
    assert_eq!(view.filter, ShortcutFilter::None);
    assert!(!view.focus_filter);
}

#[test]
fn a_section_asked_from_elsewhere_drops_the_search_but_keeps_the_page_shown_already() {
    let mut view = View {
        search: "font".into(),
        ..View::default()
    };
    assert_eq!(view.show_section(SettingsSection::Keyboard), None);
    assert_eq!(view.section, SettingsSection::Keyboard);
    assert_eq!(view.search, "");
    assert!(view.focus_filter);
    view.filter = ShortcutFilter::Text("tab".into());
    view.show_section(SettingsSection::Keyboard);
    assert_eq!(view.filter, ShortcutFilter::Text("tab".into()));
}

#[test]
fn a_filter_unfolds_its_groups_and_clearing_it_gives_back_the_previous_ones() {
    let mut view = View {
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Font)]),
        ..View::default()
    };
    view.set_filter(
        ShortcutFilter::Text("ta".into()),
        [
            Action::NewTab.into(),
            Action::NextPane.into(),
            Action::GoToTab(2).into(),
        ],
    );
    assert_eq!(
        view.unfolded,
        BTreeSet::from([
            Group::Actions(ActionGroup::Tabs),
            Group::Actions(ActionGroup::Panes)
        ])
    );
    // A narrower filter folds the groups it no longer finds anything in.
    view.set_filter(ShortcutFilter::Text("tab".into()), [Action::NewTab.into()]);
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Tabs)])
    );
    // The groups stay foldable by hand under a filter.
    view.toggle_group(Group::Actions(ActionGroup::Tabs));
    assert!(view.unfolded.is_empty());
    // Clearing the filter gives back the groups unfolded before the first one.
    view.set_filter(ShortcutFilter::None, []);
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Font)])
    );
    assert_eq!(view.unfolded_before_filter, None);
    // A searched shortcut unfolds the groups of its actions too.
    view.set_filter(
        ShortcutFilter::Shortcut {
            shortcut: Shortcut::parse("Ctrl+C").unwrap(),
            bindings: vec![Action::Copy.into()],
        },
        [Action::Copy.into()],
    );
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Clipboard)])
    );
}

#[test]
fn folding_the_group_of_an_edited_action_cancels_the_edit() {
    let conflict = Conflict {
        binding: Action::NextTab.into(),
        shortcut: Shortcut::parse("Ctrl+Shift+T").unwrap().into(),
        other: ShortcutConflict::Binding(Action::NewTab.into()),
    };
    let mut view = View {
        capturing: Some(Capture::Bind(Action::NextTab.into(), Vec::new())),
        conflict: Some(conflict.clone()),
        unfolded: BTreeSet::from([
            Group::Actions(ActionGroup::Tabs),
            Group::Actions(ActionGroup::Font),
        ]),
        ..View::default()
    };
    // Another group folds without touching the edit.
    view.toggle_group(Group::Actions(ActionGroup::Font));
    assert_eq!(
        view.capturing,
        Some(Capture::Bind(Action::NextTab.into(), Vec::new()))
    );
    assert_eq!(view.conflict, Some(conflict));
    view.toggle_group(Group::Actions(ActionGroup::Tabs));
    assert!(!view.capturing());
    assert_eq!(view.conflict, None);
    view.toggle_group(Group::Actions(ActionGroup::Tabs));
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Tabs)])
    );
}

#[test]
fn unfold_all_and_fold_all_change_every_group() {
    let mut view = View::default();
    view.unfold_all([
        Group::Actions(ActionGroup::Tabs),
        Group::Actions(ActionGroup::Font),
    ]);
    assert_eq!(
        view.unfolded,
        BTreeSet::from([
            Group::Actions(ActionGroup::Tabs),
            Group::Actions(ActionGroup::Font)
        ])
    );
    view.unfold_all(ActionGroup::ALL.map(Group::Actions));
    assert_eq!(
        view.unfolded,
        BTreeSet::from(ActionGroup::ALL.map(Group::Actions))
    );
    // Folding everything cancels the shortcut being added, not a search.
    view.capturing = Some(Capture::Bind(Action::Copy.into(), Vec::new()));
    view.fold_all();
    assert!(view.unfolded.is_empty());
    assert!(!view.capturing());
    view.unfold_all(ActionGroup::ALL.map(Group::Actions));
    view.capturing = Some(Capture::Search);
    view.fold_all();
    assert_eq!(view.capturing, Some(Capture::Search));
}

#[test]
fn grouped_rows_follow_the_groups_then_the_list_order() {
    let model = model("");
    let rows = model.binding_rows();
    let groups = shortcuts::grouped(rows.clone());
    assert_eq!(
        groups.iter().map(|(group, _)| *group).collect::<Vec<_>>(),
        ActionGroup::ALL
            .map(Group::Actions)
            .into_iter()
            .chain([Group::Launches])
            .collect::<Vec<_>>()
    );
    for (group, group_rows) in &groups {
        let expected: Vec<_> = rows
            .iter()
            .filter(|(binding, _)| Group::of(binding) == *group)
            // Listed with the modes.
            .filter(|(binding, _)| {
                !matches!(binding, Binding::Action(action) if action.is_copy_mode_key())
            })
            .cloned()
            .collect();
        assert!(!group_rows.is_empty(), "{group:?}");
        assert_eq!(*group_rows, expected, "{group:?}");
    }
    // A group without row is still listed.
    let font = rows
        .into_iter()
        .filter(|(binding, _)| *binding == Action::FontSizeIncrease.into())
        .collect();
    let groups = shortcuts::grouped(font);
    assert_eq!(groups.len(), ActionGroup::ALL.len() + 1);
    for (group, group_rows) in groups {
        assert_eq!(
            group_rows.len(),
            usize::from(group == Group::Actions(ActionGroup::Font))
        );
    }
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    ctx
}

/// Forgets what `ctx` remembers of the views drawn with it, as a new context would, but
/// keeps its fonts: rasterising their glyphs again is most of the cost of a frame.
fn forget(ctx: &egui::Context) {
    ctx.memory_mut(|memory| *memory = egui::Memory::default());
}

#[test]
fn each_section_has_its_own_glyph_in_the_icon_font() {
    let ctx = context();
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let font = FontId::new(14.0, FontFamily::Name(fonts::ICONS.into()));
    let icons: BTreeSet<char> = SettingsSection::ALL.into_iter().map(section_icon).collect();
    assert_eq!(icons.len(), SettingsSection::ALL.len());
    for icon in icons {
        assert!(ctx.fonts_mut(|f| f.has_glyph(&font, icon)), "{icon:?}");
    }
}

#[test]
fn the_sidebar_rows_show_an_icon_column_then_the_name() {
    let model = model("");
    let mut view = View::default();
    let ctx = context();
    let mut shapes = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    shapes.textures_delta.clear();
    let texts = drawn_texts(&shapes);
    let mut icon_centers = Vec::new();
    let mut name_lefts = Vec::new();
    for section in SettingsSection::ALL {
        let icon = ink_of(&shapes, &section_icon(section).to_string());
        let name = rect_of(
            &texts,
            &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Section(section))),
        );
        assert!(
            icon.right() <= name.left(),
            "{section:?}: {icon:?} vs {name:?}"
        );
        assert!(name.right() <= SIDEBAR_WIDTH, "{section:?}: {name:?}");
        icon_centers.push(icon.center().x);
        name_lefts.push(name.left());
    }
    for (center, left) in icon_centers.iter().zip(&name_lefts) {
        assert!((center - icon_centers[0]).abs() < 1.0, "{icon_centers:?}");
        assert!((left - name_lefts[0]).abs() < 0.1, "{name_lefts:?}");
    }
}

#[test]
fn each_sidebar_group_has_a_small_title_above_its_sections() {
    let model = model("");
    let mut view = View::default();
    let ctx = context();
    ctx.all_styles_mut(|style| style.text_styles = fonts::text_styles());
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1700.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, Lang::De, &model);
    });
    output.textures_delta.clear();
    let texts = drawn_texts(&output);
    let mut above = f32::NEG_INFINITY;
    for group in SidebarGroup::ALL {
        let title =
            i18n::text(Lang::De, &Msg::Settings(SettingsMsg::SidebarGroup(group))).into_string();
        let shape = text_shape(&output, &title);
        assert_eq!(shape.galley.rows.len(), 1, "{title:?}");
        let title = rect_of(&texts, &title);
        assert!(title.top() > above, "{group:?}: {title:?}");
        above = title.bottom();
        for &section in group.sections() {
            let name =
                i18n::text(Lang::De, &Msg::Settings(SettingsMsg::Section(section))).into_string();
            let name_shape = text_shape(&output, &name);
            let size =
                |text: &egui::epaint::TextShape| text.galley.job.sections[0].format.font_id.size;
            assert!(size(&shape) < size(&name_shape));
            let icon = ink_of(&output, &section_icon(section).to_string());
            assert!(title.left() <= icon.left(), "{title:?} vs {icon:?}");
            let name = rect_of(&texts, &name);
            assert!(name.top() >= above, "{section:?}: {name:?} vs {above}");
            above = name.bottom();
        }
    }
}

#[test]
fn a_click_on_a_group_title_changes_nothing() {
    let model = model("");
    let mut view = View {
        section: SettingsSection::Cursor,
        ..View::default()
    };
    let ctx = context();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let pos = rect_of(
        &drawn_texts(&output),
        &i18n::text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::SidebarGroup(SidebarGroup::Terminal)),
        ),
    )
    .center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::PointerMoved(pos), button(true)],
    );
    frame(&ctx, &mut view, &model, vec![button(false)]);
    assert_eq!(view.section, SettingsSection::Cursor);
}

#[test]
fn the_sidebar_icons_are_twice_the_text_and_centered_on_the_names() {
    let model = model("");
    let mut view = View::default();
    let ctx = context();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let name = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::Section(SettingsSection::Cursor)),
    )
    .into_string();
    let icon = section_icon(SettingsSection::Cursor).to_string();
    let (name, icon) = (text_shape(&output, &name), text_shape(&output, &icon));
    let size = |text: &egui::epaint::TextShape| text.galley.job.sections[0].format.font_id.size;
    assert!((size(&icon) - ICON_SCALE * size(&name)).abs() < 0.1);
    let drawn = ink_of(&output, icon.galley.text());
    let line = name.galley.rect.translate(name.pos.to_vec2());
    assert!(
        (drawn.center().y - line.center().y).abs() <= 1.0,
        "{drawn:?} vs {line:?}"
    );
}

#[test]
fn the_section_names_fit_one_line_in_every_language() {
    let model = model("");
    let ctx = context();
    for lang in i18n::LANGS {
        forget(&ctx);
        // The text sizes of the window, larger than those of egui.
        ctx.all_styles_mut(|style| style.text_styles = fonts::text_styles());
        let mut view = View::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            view.show(ui, lang, &model);
        });
        output.textures_delta.clear();
        for section in SettingsSection::ALL {
            let name =
                i18n::text(lang, &Msg::Settings(SettingsMsg::Section(section))).into_string();
            let rows = text_shape(&output, &name).galley.rows.len();
            assert_eq!(rows, 1, "{lang:?}: {name:?}");
        }
    }
}

#[test]
fn a_low_window_keeps_the_version_below_the_sections() {
    let model = model("");
    let mut view = View::default();
    let ctx = context();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let version = rect_of(&drawn_texts(&output), &version_text());
    assert!(version.bottom() <= 300.0, "{version:?}");
    for clipped in &output.shapes {
        if let Shape::Text(text) = &clipped.shape
            && text.pos.x < SIDEBAR_WIDTH
            && text.galley.text()
                == i18n::text(
                    Lang::Fr,
                    &Msg::Settings(SettingsMsg::Section(SettingsSection::Language)),
                )
                .into_string()
        {
            assert!(
                clipped.clip_rect.bottom() <= version.top(),
                "{:?} vs {version:?}",
                clipped.clip_rect
            );
        }
    }
}

#[test]
fn every_section_keeps_its_margins_and_only_the_updates_one_has_the_version_log_button() {
    let button = i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::WhatsNewTitle));
    let ctx = context();
    for section in SettingsSection::ALL {
        let (texts, width) = section_texts_in(&ctx, View::default(), section, "");
        let texts = in_section(&texts);
        let margin = f32::from(CONTENT_MARGIN);
        for (text, rect) in &texts {
            assert!(
                rect.left() >= SIDEBAR_WIDTH + margin && rect.right() <= width - margin,
                "{section:?}: {text:?} {rect:?}"
            );
        }
        let buttons = usize::from(section == SettingsSection::Updates);
        assert_eq!(count(&texts, &button), buttons, "{section:?}");
    }
}

#[test]
fn a_click_at_the_right_end_of_a_row_opens_its_section() {
    let model = model("");
    let mut view = View::default();
    let ctx = context();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let name = rect_of(
        &drawn_texts(&output),
        &i18n::text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::Section(SettingsSection::Cursor)),
        ),
    );
    let pos = Pos2::new(SIDEBAR_WIDTH - 12.0, name.center().y);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::PointerMoved(pos), button(true)],
    );
    frame(&ctx, &mut view, &model, vec![button(false)]);
    assert_eq!(view.section, SettingsSection::Cursor);
}

#[test]
fn the_sidebar_background_differs_from_the_settings_area() {
    let model = model("");
    let mut view = View::default();
    let ctx = context();
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(1, 2, 3);
    visuals.faint_bg_color = Color32::from_rgb(40, 50, 60);
    ctx.set_visuals(visuals);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    // The filled rectangles covering the height of a panel, by their fill.
    let panels: Vec<(Color32, Rect)> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(shape) => Some((shape.fill, shape.rect)),
            _ => None,
        })
        .collect();
    let width_of = |fill| {
        panels
            .iter()
            .find(|(color, _)| *color == fill)
            .map(|(_, rect)| (rect.left(), rect.width()))
    };
    let (left, width) = width_of(Color32::from_rgb(40, 50, 60)).expect("the sidebar");
    // The separator line takes the last point of the panel.
    assert!(
        left == 0.0 && width >= SIDEBAR_WIDTH - 1.0,
        "{left} {width}"
    );
    let (left, _) = width_of(Color32::from_rgb(1, 2, 3)).expect("the settings area");
    assert!(left >= SIDEBAR_WIDTH - 1.0, "{left}");
}

/// Draws one frame of `view` with `events`; returns what it writes.
fn frame(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    events: Vec<egui::Event>,
) -> Edits {
    let mut edits = Edits::default();
    let input = egui::RawInput {
        events,
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| edits = view.show(ui, Lang::Fr, model));
    output.textures_delta.clear();
    edits
}

fn press(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn the_filter_field_takes_the_typed_text_and_escape_clears_it() {
    let model = model("");
    let mut view = View::default();
    view.select_section(SettingsSection::Keyboard);
    let ctx = context();
    assert_eq!(frame(&ctx, &mut view, &model, vec![]), Edits::default());
    assert!(!view.focus_filter);
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::Text("zzz".into())],
    );
    assert_eq!(view.filter, ShortcutFilter::Text("zzz".into()));
    // No action matches: the list is replaced by a hint, nothing is written.
    assert_eq!(frame(&ctx, &mut view, &model, vec![]), Edits::default());
    // Escape clears the filter and keeps the focus.
    frame(&ctx, &mut view, &model, vec![press(egui::Key::Escape)]);
    assert_eq!(view.filter, ShortcutFilter::None);
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::Text("tab".into())],
    );
    assert_eq!(view.filter, ShortcutFilter::Text("tab".into()));
    // Without filter, Escape only takes the focus away.
    view.filter = ShortcutFilter::None;
    frame(&ctx, &mut view, &model, vec![press(egui::Key::Escape)]);
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::Text("tab".into())],
    );
    assert_eq!(view.filter, ShortcutFilter::None);
}

/// The model of `keybindings`, read as `keybindings.toml` over the defaults.
fn model_with_keybindings(keybindings: &str) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/keybindings.toml");
    let (bindings, errors, _) = Config::parse_keybindings(keybindings, &Config::default(), &file);
    assert_eq!(errors, vec![]);
    let config = Config {
        keybindings: bindings.keybindings,
        modes: bindings.modes,
        ..Config::default()
    };
    SettingsModel::new(
        &config,
        &LoadErrors {
            config: Vec::new(),
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    )
    .with_platform(Platform::Linux)
}

#[test]
fn a_searched_shortcut_narrows_the_list_to_its_actions() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::Search),
        filter: ShortcutFilter::Text("tab".into()),
        ..View::default()
    };
    // A modifier alone keeps waiting.
    let (control, control_left) = (
        Key::Named(NamedKey::Control),
        PhysicalKey::Code(KeyCode::ControlLeft),
    );
    let mods = ModifiersState::CONTROL | ModifiersState::SHIFT;
    assert_eq!(
        view.captured_key(&model, &control, control_left, mods),
        vec![]
    );
    assert!(view.capturing());
    // The shortcut replaces the text filter and writes nothing.
    let (key, physical) = letter("T", KeyCode::KeyT);
    assert_eq!(view.captured_key(&model, &key, physical, mods), vec![]);
    assert!(!view.capturing());
    let shortcut = Shortcut::parse("Ctrl+Shift+T").unwrap();
    assert_eq!(
        view.filter,
        ShortcutFilter::Shortcut {
            shortcut,
            bindings: vec![Action::NewTab.into()],
        }
    );
    assert!(view.added.is_empty());
    // A shortcut bound to nothing keeps no action.
    view.capturing = Some(Capture::Search);
    let (key, physical) = letter("q", KeyCode::KeyQ);
    assert_eq!(view.captured_key(&model, &key, physical, CTRL_ALT), vec![]);
    assert_eq!(
        view.filter,
        ShortcutFilter::Shortcut {
            shortcut: Shortcut::parse("Ctrl+Alt+Q").unwrap(),
            bindings: vec![],
        }
    );
    assert_eq!(
        shortcuts::filtered(model.binding_rows(), &view.filter, Lang::Fr),
        vec![]
    );
}

#[test]
fn escape_alone_cancels_the_shortcut_search() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::Search),
        filter: ShortcutFilter::Text("tab".into()),
        ..View::default()
    };
    let escape = Key::Named(NamedKey::Escape);
    let physical = PhysicalKey::Code(KeyCode::Escape);
    assert_eq!(
        view.captured_key(&model, &escape, physical, ModifiersState::empty()),
        vec![]
    );
    assert!(!view.capturing());
    // The filter is left as it was.
    assert_eq!(view.filter, ShortcutFilter::Text("tab".into()));
}

#[test]
fn the_actions_of_a_searched_shortcut_stay_frozen() {
    let shortcut = Shortcut::parse("Ctrl+Shift+T").unwrap();
    let filter = ShortcutFilter::Shortcut {
        shortcut,
        bindings: vec![Action::NewTab.into()],
    };
    // After "Replace", the shortcut belongs to another action: the list keeps the
    // action that lost it, with its current shortcuts, and does not add the other.
    let model = model_with_keybindings("[keybindings]\n\"Ctrl+Shift+T\" = \"next_tab\"\n");
    let rows = shortcuts::filtered(model.binding_rows(), &filter, Lang::Fr);
    assert_eq!(rows.len(), 1);
    let (action, shortcuts) = &rows[0];
    assert_eq!(*action, Action::NewTab.into());
    assert!(!shortcuts.contains(&shortcut.into()));
}

#[test]
fn typed_text_replaces_a_searched_shortcut() {
    let model = model("");
    let mut view = View::default();
    view.select_section(SettingsSection::Keyboard);
    let ctx = context();
    frame(&ctx, &mut view, &model, vec![]);
    // The search waits for a key press, then shows the actions found.
    view.capturing = Some(Capture::Search);
    assert_eq!(frame(&ctx, &mut view, &model, vec![]), Edits::default());
    view.capturing = None;
    view.filter = ShortcutFilter::Shortcut {
        shortcut: Shortcut::parse("Ctrl+Alt+Q").unwrap(),
        bindings: vec![],
    };
    // No action uses it: the list is replaced by a hint, nothing is written.
    assert_eq!(frame(&ctx, &mut view, &model, vec![]), Edits::default());
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::Text("tab".into())],
    );
    assert_eq!(view.filter, ShortcutFilter::Text("tab".into()));
}

#[test]
fn escape_dismisses_a_conflict_before_closing() {
    let mut view = View {
        conflict: Some(Conflict {
            binding: Action::NextTab.into(),
            shortcut: Shortcut::parse("Ctrl+Shift+T").unwrap().into(),
            other: ShortcutConflict::Binding(Action::NewTab.into()),
        }),
        ..View::default()
    };
    assert!(view.escape());
    assert_eq!(view.conflict, None);
    assert!(!view.escape());
}

#[test]
fn a_shortcut_of_another_action_waits_for_replace() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::Bind(Action::NextTab.into(), Vec::new())),
        ..View::default()
    };
    let (key, physical) = letter("T", KeyCode::KeyT);
    let mods = ModifiersState::CONTROL | ModifiersState::SHIFT;
    assert_eq!(view.captured_key(&model, &key, physical, mods), vec![]);
    assert_eq!(enter(&mut view, &model), vec![]);
    assert!(!view.capturing());
    assert_eq!(
        view.conflict,
        Some(Conflict {
            binding: Action::NextTab.into(),
            shortcut: Shortcut::parse("Ctrl+Shift+T").unwrap().into(),
            other: ShortcutConflict::Binding(Action::NewTab.into()),
        })
    );
    assert!(view.added.is_empty(), "nothing written before Replace");
}

#[test]
fn a_locked_shortcuts_file_cancels_the_capture() {
    let file = std::path::PathBuf::from("/tmp/keybindings.toml");
    let (_, errors, _) = Config::parse_keybindings("[keybindings\n", &Config::default(), &file);
    let model = SettingsModel::new(
        &Config::default(),
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    );
    assert!(model.shortcuts_locked().is_some());
    let mut view = View {
        capturing: Some(Capture::Bind(Action::DetachPane.into(), Vec::new())),
        ..View::default()
    };
    let (key, physical) = letter("d", KeyCode::KeyD);
    assert_eq!(view.captured_key(&model, &key, physical, CTRL_ALT), vec![]);
    assert!(!view.capturing());
}

#[test]
fn a_locked_config_file_keeps_the_shortcut_capture_and_cancels_the_hotkey_one() {
    let shortcuts = model("[font\n");
    assert!(shortcuts.locked().is_some());
    assert!(shortcuts.shortcuts_locked().is_none());
    let mut view = View {
        capturing: Some(Capture::Bind(Action::DetachPane.into(), Vec::new())),
        ..View::default()
    };
    let (key, physical) = letter("d", KeyCode::KeyD);
    view.captured_key(&shortcuts, &key, physical, CTRL_ALT);
    assert_eq!(enter(&mut view, &shortcuts).len(), 1);

    let hotkey = model("[quick_terminal\n");
    assert!(hotkey.locked().is_some());
    view.capturing = Some(Capture::Field(Field::QuickTerminalHotkey));
    assert_eq!(view.captured_key(&hotkey, &key, physical, CTRL_ALT), vec![]);
    assert!(!view.capturing());
}

#[test]
fn the_switches_heading_a_section_write_their_key() {
    let model = model("");
    for (field, on, key) in [
        (
            Field::QuickTerminalEnabled,
            true,
            ["quick_terminal", "enabled"],
        ),
        (Field::SnippetsProject, false, ["snippets", "project"]),
    ] {
        let mut changes = Vec::new();
        View::default().write_input(&model, field, Input::Toggle(on), &mut changes);
        assert_eq!(changes, vec![set(&key, Value::Bool(on))], "{field:?}");
    }
}

#[test]
fn the_file_paths_switch_heads_the_open_rules_which_stay_editable_when_off() {
    let french = |msg| i18n::text(Lang::Fr, &msg).into_string();
    let toml = "[links]\nfile_paths = false\n\
                    open = [{ extensions = [\"md\"], command = \"nvim {file}\" }]\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::Links, toml);
    let switch = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::Field(Field::FilePaths))),
    );
    let explained = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::FieldHint(Field::FilePaths))),
    );
    let title = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::SettingsGroup(
            SettingsGroup::OpenRules,
        ))),
    );
    let add = rect_of(&texts, &french(Msg::Settings(SettingsMsg::OpenRuleAdd)));
    assert!(switch.bottom() <= explained.top());
    assert!(explained.bottom() < title.top());
    for header in [
        Msg::Settings(SettingsMsg::OpenRuleExtensions),
        Msg::Settings(SettingsMsg::OpenRuleCommand),
        Msg::Settings(SettingsMsg::OpenRuleMode),
    ] {
        let header = rect_of(&texts, &french(header));
        assert!(title.bottom() <= header.top() && header.bottom() < add.top());
    }
    let extensions = rect_of(&texts, "md");
    let command = rect_of(&texts, "nvim {file}");
    let mode = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::Choice(OpenMode::Auto.into()))),
    );
    let remove = rect_of(&texts, "\u{d7}");
    for cell in [command, mode, remove] {
        assert!(
            (cell.center().y - extensions.center().y).abs() <= 2.0,
            "one line per rule: {extensions:?} vs {cell:?}"
        );
    }
    assert!(extensions.right() < command.left() && command.right() < mode.left());
    assert!(mode.right() < remove.left());
    assert_eq!(
        count(&texts, &french(Msg::Settings(SettingsMsg::OpenRulesEmpty))),
        0
    );
}

#[test]
fn the_open_rules_and_hint_patterns_fit_the_default_window_in_every_language() {
    let ctx = context();
    let size = Config::default().window;
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(size.width as f32, size.height as f32));
    for (section, toml) in [
        (
            SettingsSection::Links,
            "[links]\nopen = [{ extensions = [\"md\"], command = \"nvim {file}\" }]\n",
        ),
        (
            SettingsSection::Hints,
            "[hints]\npatterns = [{ name = \"ref\", regex = \"R[0-9]+\" }]\n",
        ),
    ] {
        let model = model(toml);
        for lang in i18n::LANGS {
            forget(&ctx);
            let mut view = View {
                section,
                ..View::default()
            };
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                view.show(ui, lang, &model);
            });
            output.textures_delta.clear();
            let remove = rect_of(&drawn_texts(&output), "\u{d7}");
            assert!(
                remove.right() < screen.right(),
                "{section:?} {lang:?}: {remove:?}"
            );
        }
    }
}

#[test]
fn the_minimum_contrast_list_follows_the_themes() {
    let french = |msg| i18n::text(Lang::Fr, &msg).into_string();
    let toml = "[theme]\nminimum_contrast = \"strong\"\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::Theme, toml);
    let label = |field| rect_of(&texts, &french(Msg::Settings(SettingsMsg::Field(field))));
    let theme = label(Field::ThemeName);
    let contrast = label(Field::ThemeMinimumContrast);
    assert!(theme.bottom() < contrast.top());
    let value = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::Choice(
            MinimumContrast::Strong.into(),
        ))),
    );
    assert!(contrast.right() < value.left());
}

#[test]
fn the_hint_patterns_table_has_one_line_per_pattern() {
    let french = |msg| i18n::text(Lang::Fr, &msg).into_string();
    let toml = "[hints]\npatterns = [{ name = \"ref\", regex = \"R[0-9]+\" }]\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::Hints, toml);
    let title = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::SettingsGroup(
            SettingsGroup::HintPatterns,
        ))),
    );
    let add = rect_of(&texts, &french(Msg::Settings(SettingsMsg::HintPatternAdd)));
    for header in [
        Msg::Settings(SettingsMsg::HintPatternName),
        Msg::Settings(SettingsMsg::HintPatternRegex),
    ] {
        let header = rect_of(&texts, &french(header));
        assert!(title.bottom() <= header.top() && header.bottom() < add.top());
    }
    let name = rect_of(&texts, "ref");
    let regex = rect_of(&texts, "R[0-9]+");
    let remove = rect_of(&texts, "\u{d7}");
    for cell in [regex, remove] {
        assert!(
            (cell.center().y - name.center().y).abs() <= 2.0,
            "one line per pattern: {name:?} vs {cell:?}"
        );
    }
    assert!(name.right() < regex.left() && regex.right() < remove.left());
    assert_eq!(
        count(
            &texts,
            &french(Msg::Settings(SettingsMsg::HintPatternsEmpty))
        ),
        0
    );

    let (texts, _) = section_texts(View::default(), SettingsSection::Hints, "");
    assert_eq!(
        count(
            &texts,
            &french(Msg::Settings(SettingsMsg::HintPatternsEmpty))
        ),
        1
    );
}

#[test]
fn a_links_section_without_rules_says_so() {
    let empty = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::OpenRulesEmpty)).into_string();
    let (texts, _) = section_texts(View::default(), SettingsSection::Links, "");
    assert_eq!(count(&texts, &empty), 1);
}

#[test]
fn the_quick_terminal_switch_heads_its_section_above_its_hint() {
    let switch = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::Field(Field::QuickTerminalEnabled)),
    );
    let hint = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::QuickTerminalDisabled));
    let next = model::section_fields(SettingsSection::QuickTerminal)
        .iter()
        .find(|&&field| field != Field::QuickTerminalEnabled)
        .unwrap();
    let next = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Field(*next)));
    let explained = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::FieldHint(Field::QuickTerminalEnabled)),
    );

    let (texts, _) = section_texts(View::default(), SettingsSection::QuickTerminal, "");
    assert_eq!(count(&texts, &switch), 1);
    assert_eq!(count(&texts, &hint), 1);
    let (switch_rect, hint_rect, next_rect) = (
        rect_of(&texts, &switch),
        rect_of(&texts, &hint),
        rect_of(&texts, &next),
    );
    assert!(
        switch_rect.bottom() <= hint_rect.top(),
        "{switch_rect:?} vs {hint_rect:?}"
    );
    assert!(
        hint_rect.bottom() < next_rect.top(),
        "{hint_rect:?} vs {next_rect:?}"
    );
    // The switch explains itself between it and the disabled hint.
    assert_eq!(count(&texts, &explained), 1);
    let explained = rect_of(&texts, &explained);
    assert!(
        switch_rect.bottom() <= explained.top(),
        "{switch_rect:?} vs {explained:?}"
    );
    assert!(
        explained.bottom() <= hint_rect.top(),
        "{explained:?} vs {hint_rect:?}"
    );

    let enabled = "[quick_terminal]\nenabled = true\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::QuickTerminal, enabled);
    assert_eq!(count(&texts, &hint), 0);
}

#[test]
fn each_field_explains_itself_under_its_control_above_the_next_field() {
    let more = i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::HelpLearnMore));
    let ctx = context();
    for toml in [
        "",
        "[theme]\nlight = \"graphene-day\"\ndark = \"graphene-night\"\n",
    ] {
        let model = model(toml);
        for section in SettingsSection::ALL {
            let fields: Vec<Field> = model::section_fields(section)
                .iter()
                .copied()
                .filter(|&field| {
                    model.visible(field)
                        && !HEAD_SWITCHES.contains(&field)
                        && field != Field::SnippetsProject
                        && !EFFECT_SWITCHES.contains(&field)
                })
                .collect();
            let (texts, _) = section_texts_in(&ctx, View::default(), section, toml);
            let texts = in_section(&texts);
            let links = count(&texts, &more);
            // The switch of the quick terminal and the switch of the snippets (the
            // link to their editor page is in the field adding a location, folded).
            let switch = match section {
                SettingsSection::QuickTerminal => 1,
                SettingsSection::Snippets => 1,
                SettingsSection::Links | SettingsSection::Assistant | SettingsSection::History => 1,
                SettingsSection::Effects => EFFECT_SWITCHES.len(),
                _ => 0,
            };
            assert_eq!(links, fields.len() + switch, "{section:?}");
            for (index, &field) in fields.iter().enumerate() {
                // The last text of the name: the heading of a one-field section
                // has it too.
                let label = last_rect_of(
                    &texts,
                    &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Field(field))),
                );
                let hint = rect_of(
                    &texts,
                    &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FieldHint(field))),
                );
                // In the right column, under the top of its row.
                assert!(
                    label.right() < hint.left(),
                    "{field:?}: {label:?} vs {hint:?}"
                );
                assert!(label.top() < hint.top(), "{field:?}: {label:?} vs {hint:?}");
                if let Some(&next) = fields.get(index + 1) {
                    let next = last_rect_of(
                        &texts,
                        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Field(next))),
                    );
                    assert!(
                        hint.bottom() < next.top(),
                        "{field:?}: {hint:?} vs {next:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_effects_section_stacks_its_lists_its_switches_and_the_guide_link() {
    let text = |msg: Msg| i18n::text(Lang::Fr, &msg);
    let (texts, width) = section_texts(View::default(), SettingsSection::Effects, "");
    let texts = in_section(&texts);
    let label = |field| last_rect_of(&texts, &text(Msg::Settings(SettingsMsg::Field(field))));
    let hint = |field| rect_of(&texts, &text(Msg::Settings(SettingsMsg::FieldHint(field))));
    let order = [
        label(Field::EffectsCursor),
        label(Field::EffectsWindow),
        label(Field::EffectsWindowScope),
        label(Field::EffectsAnimated),
        label(Field::EffectsReducedMotion),
        rect_of(&texts, &text(Msg::Settings(SettingsMsg::EffectsGuide))),
    ];
    for pair in order.windows(2) {
        assert!(pair[0].bottom() < pair[1].top(), "{pair:?}");
    }
    // A switch carries its label, with its hint under it.
    for field in EFFECT_SWITCHES {
        assert!(label(field).bottom() <= hint(field).top(), "{field:?}");
        assert!(label(field).left() < label(Field::EffectsCursor).left() + 40.0);
    }
    assert!(texts.iter().all(|(_, rect)| rect.right() <= width));
}

#[test]
fn the_cursor_and_window_sections_repeat_their_effects_in_a_titled_box() {
    let title = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::SettingsGroup(SettingsGroup::Effects)),
    );
    for (section, fields) in [
        (SettingsSection::Cursor, &[Field::EffectsCursor][..]),
        (
            SettingsSection::Window,
            &[Field::EffectsWindow, Field::EffectsWindowScope][..],
        ),
    ] {
        let (texts, frames) = boxes(section);
        let title = rect_of(&texts, &title);
        let frame = frames
            .iter()
            .find(|frame| frame.top() >= title.bottom())
            .expect("a box under the title");
        for &field in fields {
            let hint = rect_of(
                &texts,
                &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FieldHint(field))),
            );
            assert!(
                frame.contains_rect(hint),
                "{field:?}: {hint:?} vs {frame:?}"
            );
        }
    }
}

#[test]
fn the_shader_path_field_shows_in_the_section_of_what_it_changes() {
    for (section, field, key) in [
        (SettingsSection::Cursor, Field::EffectsCursor, "cursor"),
        (SettingsSection::Window, Field::EffectsWindow, "window"),
    ] {
        let file = format!("[effects]\n{key} = \"shaders/glow.wgsl\"\n");
        let (texts, _) = section_texts(View::default(), section, &file);
        assert_eq!(count(&texts, "shaders/glow.wgsl"), 1, "{section:?}");
        let opened = View {
            shader_fields: BTreeSet::from([field]),
            ..View::default()
        };
        let (texts, _) = section_texts(opened, section, "");
        assert_eq!(count(&texts, SHADER_EXAMPLE), 1, "{section:?}");
    }
}

#[test]
fn the_shader_path_field_shows_for_a_user_shader_only() {
    let shown = |view: View, toml: &str| {
        let (texts, _) = section_texts(view, SettingsSection::Effects, toml);
        (
            count(&texts, SHADER_EXAMPLE),
            count(&texts, "shaders/glow.wgsl"),
        )
    };
    assert_eq!(shown(View::default(), ""), (0, 0));
    let file = "[effects]\ncursor = \"shaders/glow.wgsl\"\n";
    assert_eq!(shown(View::default(), file), (0, 1));
    let opened = View {
        shader_fields: BTreeSet::from([Field::EffectsWindow]),
        ..View::default()
    };
    assert_eq!(shown(opened, ""), (1, 0));
}

#[test]
fn a_click_on_learn_more_asks_for_the_help_of_its_field() {
    let model = model("");
    let mut view = View {
        section: SettingsSection::Font,
        ..View::default()
    };
    let ctx = context();
    // The grid lays its rows out from the sizes of the frame before.
    frame(&ctx, &mut view, &model, vec![]);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let more = i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::HelpLearnMore));
    let mut links: Vec<Rect> = drawn_texts(&output)
        .into_iter()
        .filter(|(text, _)| more == *text)
        .map(|(_, rect)| rect)
        .collect();
    links.sort_by(|a, b| a.top().total_cmp(&b.top()));
    // The second field of the section: its size. The link follows the hint on its
    // line: its text ends at the right of its rect, which starts at the line's.
    let pos = Pos2::new(links[1].right() - 8.0, links[1].center().y);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    assert_eq!(
        model::section_fields(SettingsSection::Font)[1],
        Field::FontSize
    );
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::PointerMoved(pos)],
    );
    frame(&ctx, &mut view, &model, vec![button(true)]);
    let edits = frame(&ctx, &mut view, &model, vec![button(false)]);
    assert_eq!(edits.help, Some(Field::FontSize));
    assert!(edits.is_empty());
}

#[test]
fn the_updates_section_ends_with_the_version_log_button_under_its_last_hint() {
    let button = i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::WhatsNewTitle));
    let (texts, _) = section_texts(View::default(), SettingsSection::Updates, "");
    let texts = in_section(&texts);
    assert_eq!(count(&texts, &button), 1);
    let last = *model::section_fields(SettingsSection::Updates)
        .last()
        .expect("the section has fields");
    let hint = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FieldHint(last))),
    );
    let button = rect_of(&texts, &button);
    // Apart from the grid, under every row, on the left edge of the content.
    assert!(hint.bottom() < button.top(), "{hint:?} vs {button:?}");
    let labels = rect_of(
        &texts,
        &i18n::text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::Field(Field::UpdatesCheck)),
        ),
    );
    assert!(
        button.left() - labels.left() < 20.0,
        "{labels:?} {button:?}"
    );
}

#[test]
fn a_click_on_the_version_log_button_asks_for_the_whole_log() {
    let model = model("");
    let mut view = View {
        section: SettingsSection::Updates,
        ..View::default()
    };
    let ctx = context();
    frame(&ctx, &mut view, &model, vec![]);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let rect = rect_of(
        &in_section(&drawn_texts(&output)),
        &i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::WhatsNewTitle)),
    );
    let pos = rect.center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::PointerMoved(pos)],
    );
    frame(&ctx, &mut view, &model, vec![button(true)]);
    let edits = frame(&ctx, &mut view, &model, vec![button(false)]);
    assert!(edits.open_changelog);
    assert_eq!(edits.help, None);
    assert!(edits.is_empty());
}

#[test]
fn the_close_setting_shows_its_choice_in_the_window_section_below_the_session_switch() {
    let label = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Field(Field::OnClose)));
    let session = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::Field(Field::WindowStartup)),
    );
    let keep = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::Choice(crate::config::OnClose::Keep.into())),
    );
    let config = "[window]\non_close = \"keep\"\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::Window, config);
    assert_eq!(count(&texts, &label), 1);
    assert_eq!(count(&texts, &keep), 1);
    let (session_rect, label_rect, value_rect) = (
        rect_of(&texts, &session),
        rect_of(&texts, &label),
        rect_of(&texts, &keep),
    );
    assert!(
        session_rect.bottom() <= label_rect.top(),
        "{session_rect:?} vs {label_rect:?}"
    );
    // The value sits on the label's row, right of it.
    assert!(
        label_rect.right() < value_rect.left(),
        "{label_rect:?} vs {value_rect:?}"
    );
    assert!(
        (label_rect.center().y - value_rect.center().y).abs() < label_rect.height(),
        "{label_rect:?} vs {value_rect:?}"
    );
}

#[test]
fn the_notification_limits_fit_the_default_window_in_every_language() {
    let defaults = Config::default().window;
    let screen = Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(defaults.width as f32, defaults.height as f32),
    );
    let model = model(
        "[notifications]\ncommand_threshold = 77\n[notifications.rate_limit]\nburst_count = 88\nper_second = 99\n",
    );
    let ctx = context();
    for lang in i18n::LANGS {
        forget(&ctx);
        ctx.all_styles_mut(|style| {
            style.text_styles = crate::renderer::egui_layer::fonts::text_styles();
        });
        let mut view = View {
            section: SettingsSection::Notifications,
            ..View::default()
        };
        let mut texts = Vec::new();
        // The grid knows its column widths from the second frame on.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                view.show(ui, lang, &model);
            });
            output.textures_delta.clear();
            texts = drawn_texts(&output);
        }
        let row = |field, value| {
            let label = rect_of(
                &texts,
                &i18n::text(lang, &Msg::Settings(SettingsMsg::Field(field))),
            );
            (label, rect_of(&texts, value))
        };
        let rows = [
            row(Field::NotificationsCommandThreshold, "77"),
            row(Field::NotificationsBurstCount, "88"),
            row(Field::NotificationsPerSecond, "99"),
        ];
        let (first_label, first_value) = rows[0];
        for (label, value) in rows {
            assert_eq!(label.height(), first_label.height(), "{lang:?}: one line");
            assert_eq!(label.left(), first_label.left(), "{lang:?}");
            assert_eq!(value.left(), first_value.left(), "{lang:?}");
            assert!(label.right() < value.left(), "{lang:?}");
            assert!(
                (label.center().y - value.center().y).abs() < label.height(),
                "{lang:?}"
            );
            assert!(
                value.left() + FIELD_WIDTH <= screen.right(),
                "{lang:?}: {value:?}"
            );
        }
        assert!(rows[1].0.bottom() < rows[2].0.top(), "{lang:?}");
    }
}

#[test]
fn a_captured_key_press_sets_the_quick_terminal_hotkey() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::Field(Field::QuickTerminalHotkey)),
        ..View::default()
    };
    // A modifier alone keeps waiting.
    let (control, control_left) = (
        Key::Named(NamedKey::Control),
        PhysicalKey::Code(KeyCode::ControlLeft),
    );
    assert_eq!(
        view.captured_key(&model, &control, control_left, CTRL_ALT),
        vec![]
    );
    assert!(view.capturing());
    let (key, physical) = letter("d", KeyCode::KeyD);
    assert_eq!(
        view.captured_key(&model, &key, physical, CTRL_ALT),
        vec![Change::Set(
            vec!["quick_terminal".into(), "hotkey".into()],
            Value::Text("Ctrl+Alt+D".into())
        )]
    );
    assert!(!view.capturing());
    assert_eq!(view.conflict, None);
}

#[test]
fn a_hotkey_already_set_is_replaced_and_the_same_one_writes_nothing() {
    let model = model("[quick_terminal]\nhotkey = \"Ctrl+Alt+D\"\n");
    let mut view = View {
        capturing: Some(Capture::Field(Field::QuickTerminalHotkey)),
        ..View::default()
    };
    let (key, physical) = letter("d", KeyCode::KeyD);
    assert_eq!(view.captured_key(&model, &key, physical, CTRL_ALT), vec![]);
    assert!(!view.capturing());
    view.capturing = Some(Capture::Field(Field::QuickTerminalHotkey));
    let (f12, f12_code) = (Key::Named(NamedKey::F12), PhysicalKey::Code(KeyCode::F12));
    assert_eq!(
        view.captured_key(&model, &f12, f12_code, ModifiersState::CONTROL),
        vec![Change::Set(
            vec!["quick_terminal".into(), "hotkey".into()],
            Value::Text("Ctrl+F12".into())
        )]
    );
}

#[test]
fn added_shortcuts_come_last_in_the_order_they_were_added() {
    let model = model("");
    let mut view = View {
        capturing: Some(Capture::Bind(Action::Copy.into(), Vec::new())),
        ..View::default()
    };
    let (key, physical) = letter("a", KeyCode::KeyA);
    view.captured_key(&model, &key, physical, CTRL_ALT);
    assert!(!enter(&mut view, &model).is_empty());
    let added = KeySequence::parse("Ctrl+Alt+A").unwrap();
    let (f7, copy, ctrl_shift_c) = (
        KeySequence::from(Shortcut::parse("F7").unwrap()),
        KeySequence::from(Shortcut::parse("Copy").unwrap()),
        KeySequence::from(Shortcut::parse("Ctrl+Shift+C").unwrap()),
    );
    // The file sorts its keys: "Ctrl+Alt+A" would come before "F7".
    let mut shortcuts = vec![
        ctrl_shift_c.clone(),
        copy.clone(),
        added.clone(),
        f7.clone(),
    ];
    view.added_last(&mut shortcuts);
    assert_eq!(
        shortcuts,
        [ctrl_shift_c, copy.clone(), f7.clone(), added.clone()]
    );
    // Added again, it moves after the newer ones.
    view.mark_added(f7.clone());
    view.mark_added(added.clone());
    let mut shortcuts = vec![added.clone(), f7.clone(), copy.clone()];
    view.added_last(&mut shortcuts);
    assert_eq!(shortcuts, [copy, f7, added]);
}

fn labels(names: &[&str]) -> Vec<UiText> {
    names.iter().map(|name| UiText::user(*name)).collect()
}

#[test]
fn typing_finds_the_first_choice_starting_with_the_text_until_a_pause() {
    let labels = labels(&["DejaVu Sans Mono", "Fira Code", "Fira Mono", "Hack"]);
    let mut search = Search::default();
    assert!(!search.type_text("", 10.0, &labels));
    assert_eq!(search.found, None);
    assert!(search.type_text("f", 10.0, &labels));
    assert_eq!(search.found, Some(1));
    assert!(search.type_text("IRA M", 10.5, &labels));
    assert_eq!(search.found, Some(2));
    // Nothing starts with the text: the last choice found stays.
    assert!(!search.type_text("x", 10.8, &labels));
    assert_eq!(search.found, Some(2));
    assert_eq!(search.text, "fIRA Mx");
    // After a pause, a new search starts.
    assert!(search.type_text("h", 10.8 + SEARCH_TIMEOUT + 0.1, &labels));
    assert_eq!(search.text, "h");
    assert_eq!(search.found, Some(3));
}

const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };
const GREEN: Rgb = Rgb { r: 0, g: 255, b: 0 };
const BLUE: Rgb = Rgb { r: 0, g: 0, b: 255 };

#[test]
fn a_color_is_written_once_when_its_picker_closes() {
    let mut view = View::default();
    let key = ColorKey::NormalRed;
    // Dragged while open: nothing written, the picker's color is shown.
    assert_eq!(view.picker_frame(key, Some(RED), RED, true), None);
    assert_eq!(view.picker_frame(key, Some(RED), GREEN, true), None);
    assert_eq!(view.picker_frame(key, Some(RED), BLUE, true), None);
    assert_eq!(view.shown_color(key, Some(RED)), Some(BLUE));
    // Closed (a click outside or Escape): written once.
    assert_eq!(
        view.picker_frame(key, Some(RED), BLUE, false),
        Some(ThemeOp::SetColor(key, Some(BLUE)))
    );
    assert_eq!(view.picker_frame(key, Some(RED), BLUE, false), None);
    assert_eq!(view.shown_color(key, Some(RED)), Some(RED));
    // Closed on the saved color: nothing to write.
    view.picker_frame(key, Some(RED), GREEN, true);
    view.picker_frame(key, Some(RED), RED, true);
    assert_eq!(view.picker_frame(key, Some(RED), RED, false), None);
}

fn typed(view: &mut View, key: ColorKey, text: &str) {
    view.hex = Some(HexInput {
        key,
        text: text.to_owned(),
        invalid: false,
    });
}

#[test]
fn a_typed_or_pasted_code_is_written_when_its_field_loses_focus() {
    let mut view = View::default();
    let key = ColorKey::NormalRed;
    for text in ["#00ff00", "00FF00", "  #00ff00 "] {
        typed(&mut view, key, text);
        assert_eq!(
            view.commit_hex(key, Some(RED)),
            Some(ThemeOp::SetColor(key, Some(GREEN)))
        );
        assert_eq!(view.hex, None);
    }
    // The code of the file writes nothing.
    typed(&mut view, ColorKey::Background, "#ff0000");
    assert_eq!(view.commit_hex(ColorKey::Background, Some(RED)), None);
    assert_eq!(view.hex, None);
}

#[test]
fn an_invalid_code_stays_shown_with_its_error() {
    let mut view = View::default();
    let key = ColorKey::Cursor;
    for text in ["", "#ff00", "red", "#gg0000", "#ff0000ff"] {
        typed(&mut view, key, text);
        assert_eq!(view.commit_hex(key, Some(RED)), None);
        let hex = view.hex.clone().unwrap();
        assert_eq!(hex.text, text);
        assert!(hex.invalid);
    }
    // Another key's field losing focus does not take it.
    assert_eq!(view.commit_hex(ColorKey::Foreground, Some(RED)), None);
    assert!(view.hex.is_some());
    // A reload drops it.
    view.reset_inputs();
    assert_eq!(view.hex, None);
}

#[test]
fn opening_another_picker_writes_the_first_one() {
    let mut view = View::default();
    view.picker_frame(ColorKey::Cursor, Some(RED), GREEN, true);
    assert_eq!(
        view.picker_frame(ColorKey::PaneBorder, Some(BLUE), BLUE, true),
        Some(ThemeOp::SetColor(ColorKey::Cursor, Some(GREEN)))
    );
    // A row whose picker is closed leaves the open one alone.
    assert_eq!(
        view.picker_frame(ColorKey::Cursor, Some(RED), RED, false),
        None
    );
    assert_eq!(
        view.shown_color(ColorKey::PaneBorder, Some(BLUE)),
        Some(BLUE)
    );
}

#[test]
fn the_picked_color_is_previewed_while_the_picker_is_open() {
    let mut view = View::default();
    assert_eq!(view.picked(), None);
    view.picker_frame(ColorKey::Background, Some(RED), RED, true);
    assert_eq!(view.picked(), Some((ColorKey::Background, RED)));
    view.picker_frame(ColorKey::Background, Some(RED), GREEN, true);
    assert_eq!(view.picked(), Some((ColorKey::Background, GREEN)));
    // Closing writes the color and ends the preview.
    assert_eq!(
        view.picker_frame(ColorKey::Background, Some(RED), GREEN, false),
        Some(ThemeOp::SetColor(ColorKey::Background, Some(GREEN)))
    );
    assert_eq!(view.picked(), None);
}

#[test]
fn closing_the_window_writes_the_open_picker() {
    let mut view = View::default();
    view.picker_frame(ColorKey::BannerText, Some(RED), GREEN, true);
    assert_eq!(
        view.finish_picking(),
        Some(ThemeOp::SetColor(ColorKey::BannerText, Some(GREEN)))
    );
    assert_eq!(view.finish_picking(), None);
}

fn theme_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-view-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::write(
        dir.join("themes/mine.toml"),
        "[colors]\nforeground = \"#ffffff\"\n",
    )
    .unwrap();
    dir
}

fn model_in(dir: &std::path::Path, text: &str) -> SettingsModel {
    let file = dir.join("config.toml");
    let (config, errors) = Config::parse(text, &Config::default(), &file);
    SettingsModel::new(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        Some(dir.to_owned()),
        Appearance::DARK,
    )
}

fn theme_name(name: &str) -> Change {
    Change::Set(
        vec!["theme".into(), "name".into()],
        Value::Text(name.into()),
    )
}

#[test]
fn a_built_in_theme_can_only_be_duplicated() {
    let model = model("");
    assert!(model.edited_is_built_in());
    let mut view = View::default();
    view.start_naming(&model, NameAction::Rename);
    assert_eq!(view.naming, None);
    view.request_delete(&model);
    assert!(!view.confirm_delete);
    // Even forced, no deletion comes out.
    view.confirm_delete = true;
    let mut edits = Edits::default();
    view.confirm_delete(&model, &mut edits);
    assert_eq!(edits, Edits::default());
    view.start_naming(&model, NameAction::Duplicate);
    assert_eq!(
        view.naming,
        Some(Naming {
            action: NameAction::Duplicate,
            text: format!("{}-copy", model.edited_theme()),
            error: None,
        })
    );
}

#[test]
fn a_pushed_theme_operation_is_added_unless_its_name_is_refused() {
    let model = model("");
    let mut edits = Edits::default();
    let color = ThemeOp::SetColor(ColorKey::BannerText, Some(GREEN));
    edits.push_theme_op(&model, color.clone());
    edits.push_theme_op(&model, ThemeOp::Delete);
    let added = vec![
        model.theme_op(color).unwrap(),
        model.theme_op(ThemeOp::Delete).unwrap(),
    ];
    assert_eq!(edits.theme_ops, added);
    edits.push_theme_op(&model, ThemeOp::Rename(String::new()));
    assert_eq!(edits.theme_ops, added);
}

#[test]
fn a_refused_name_stays_shown_with_its_error() {
    let model = model("");
    let mut view = View::default();
    view.start_naming(&model, NameAction::Duplicate);
    let mut edits = Edits::default();
    view.naming.as_mut().unwrap().text = model.edited_theme().to_owned();
    view.confirm_name(&model, &mut edits);
    assert_eq!(edits, Edits::default());
    assert_eq!(view.naming.as_ref().unwrap().error, Some(NameError::Taken));
    view.naming.as_mut().unwrap().text = "  new-theme ".into();
    view.confirm_name(&model, &mut edits);
    assert_eq!(view.naming, None);
    assert_eq!(
        edits.theme_ops,
        vec![(
            vec![theme_name("new-theme")],
            ThemeOp::Duplicate("new-theme".into())
        )]
    );
}

#[test]
fn a_user_theme_can_be_renamed_and_deleted_after_confirmation() {
    let dir = theme_dir("user");
    let model = model_in(&dir, "[theme]\nname = \"mine\"\n");
    assert!(!model.edited_is_built_in());
    let mut view = View::default();
    view.start_naming(&model, NameAction::Rename);
    assert_eq!(view.naming.as_ref().unwrap().text, "mine");
    view.naming.as_mut().unwrap().text = "ours".into();
    let mut edits = Edits::default();
    view.confirm_name(&model, &mut edits);
    assert_eq!(
        edits.theme_ops,
        vec![(vec![theme_name("ours")], ThemeOp::Rename("ours".into()))]
    );

    let mut edits = Edits::default();
    view.request_delete(&model);
    assert!(view.confirm_delete);
    // Escape dismisses the confirmation.
    assert!(view.escape());
    view.confirm_delete(&model, &mut edits);
    assert_eq!(edits, Edits::default());
    view.request_delete(&model);
    view.confirm_delete(&model, &mut edits);
    assert_eq!(
        edits.theme_ops,
        vec![(vec![theme_name("graphene-night")], ThemeOp::Delete)]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn switching_the_edited_theme_writes_the_open_picker_first() {
    let model = model("");
    let mut view = View::default();
    view.picker_frame(ColorKey::Cursor, Some(RED), GREEN, true);
    view.start_naming(&model, NameAction::Duplicate);
    let mut edits = Edits::default();
    view.switch_theme(&model, "gruvbox-dark".into(), &mut edits);
    assert_eq!(
        edits.theme_ops,
        vec![(vec![], ThemeOp::SetColor(ColorKey::Cursor, Some(GREEN)))]
    );
    assert_eq!(edits.edit_theme.as_deref(), Some("gruvbox-dark"));
    assert_eq!(view.naming, None);
    assert_eq!(view.picking, None);
}

#[test]
fn the_theme_section_draws_the_editor_without_writing() {
    let dir = theme_dir("draw");
    for text in ["", "[theme]\nname = \"mine\"\n"] {
        let model = model_in(&dir, text);
        let mut view = View {
            section: SettingsSection::Theme,
            ..View::default()
        };
        let ctx = context();
        for _ in 0..2 {
            let mut edits = None;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                edits = Some(view.show(ui, Lang::Fr, &model));
            });
            output.textures_delta.clear();
            assert_eq!(edits, Some(Edits::default()));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_chip_centers_its_shortcut_left_of_a_right_aligned_removal_mark() {
    let shortcut = Shortcut::parse("Ctrl+Shift+T").unwrap();
    let ctx = context();
    let mut rect = Rect::NOTHING;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        rect = ui
            .add(chip(shortcut.label()).min_size(Vec2::new(300.0, 0.0)))
            .rect;
    });
    output.textures_delta.clear();
    let texts: Vec<(String, Rect)> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect();
    let find = |wanted: &str| {
        texts
            .iter()
            .find(|(text, _)| text == wanted)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
    };
    let label = find(&shortcut.label());
    let mark = find(CHIP_REMOVE);
    let spacing = ctx.global_style().spacing.clone();
    let padding = spacing.button_padding.x;
    assert!((rect.right() - padding - mark.right()).abs() <= 1.0);
    let left_gap = label.left() - (rect.left() + padding);
    // The space before the mark ends at the atom gap egui keeps next to it.
    let right_gap = mark.left() - spacing.icon_spacing - label.right();
    assert!(left_gap > 10.0, "{left_gap}");
    assert!(
        (left_gap - right_gap).abs() <= 2.0,
        "{left_gap} vs {right_gap}"
    );
}

/// The texts drawn by one frame of the shortcuts section of `view`, with their
/// The texts and the bordered boxes of `section` once its grids know their
/// column widths.
fn boxes(section: SettingsSection) -> (Vec<(String, Rect)>, Vec<Rect>) {
    let model = model("");
    let mut view = View {
        section,
        ..View::default()
    };
    let ctx = context();
    frame(&ctx, &mut view, &model, vec![]);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let stroke = ctx.global_style().visuals.widgets.noninteractive.bg_stroke;
    let boxes = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect)
                if rect.stroke == stroke
                    && rect.fill == Color32::TRANSPARENT
                    && rect.rect.left() > SIDEBAR_WIDTH =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect();
    (in_section(&drawn_texts(&output)), boxes)
}

#[test]
fn each_group_is_a_titled_box_holding_its_fields_with_aligned_controls() {
    for section in [
        SettingsSection::Window,
        SettingsSection::Notifications,
        SettingsSection::QuickTerminal,
    ] {
        let (texts, boxes) = boxes(section);
        let groups: Vec<_> = model::section_groups(section)
            .iter()
            .filter_map(|&(title, fields)| title.map(|title| (title, fields)))
            .collect();
        assert_eq!(boxes.len(), groups.len(), "{section:?}: {boxes:?}");
        let mut hint_lefts = Vec::new();
        for (&(title, fields), &frame) in groups.iter().zip(&boxes) {
            let title = rect_of(
                &texts,
                &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::SettingsGroup(title))),
            );
            assert!(title.bottom() <= frame.top(), "{title:?} vs {frame:?}");
            for &field in fields {
                let hint = rect_of(
                    &texts,
                    &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FieldHint(field))),
                );
                assert!(
                    frame.contains_rect(hint),
                    "{field:?}: {hint:?} vs {frame:?}"
                );
                hint_lefts.push(hint.left());
            }
        }
        for pair in boxes.windows(2) {
            assert!(pair[0].bottom() < pair[1].top(), "{section:?}: {pair:?}");
            assert_eq!(pair[0].x_range(), pair[1].x_range(), "{section:?}");
        }
        assert!(
            hint_lefts.iter().all(|&left| left == hint_lefts[0]),
            "{section:?}: {hint_lefts:?}"
        );
    }
}

#[test]
fn a_section_with_one_group_is_one_box_without_a_title() {
    for section in [SettingsSection::Effects, SettingsSection::Keyboard] {
        let (texts, boxes) = boxes(section);
        assert!(!boxes.is_empty(), "{section:?}");
        let frame = boxes[0];
        for &field in model::section_fields(section) {
            let hint = rect_of(
                &texts,
                &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FieldHint(field))),
            );
            assert!(
                frame.contains_rect(hint),
                "{field:?}: {hint:?} vs {frame:?}"
            );
        }
    }
}

#[test]
fn the_quick_terminal_switch_and_the_effects_link_stay_outside_the_boxes() {
    let (texts, frames) = boxes(SettingsSection::QuickTerminal);
    let switch = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::Field(Field::QuickTerminalEnabled)),
    );
    assert!(rect_of(&texts, &switch).bottom() < frames[0].top());
    let (texts, frames) = boxes(SettingsSection::Effects);
    let link = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::EffectsGuide)),
    );
    assert!(frames[0].bottom() < link.top(), "{link:?} vs {frames:?}");
}

/// rects, and the screen width.
fn shortcut_texts(view: View) -> (Vec<(String, Rect)>, f32) {
    section_texts(view, SettingsSection::Keyboard, "")
}

/// The texts drawn by one frame of `section` in `view` with the config `toml`,
/// with their rects, and the screen width.
fn section_texts(view: View, section: SettingsSection, toml: &str) -> (Vec<(String, Rect)>, f32) {
    section_texts_in(&context(), view, section, toml)
}

/// Like [`section_texts`], reusing `ctx`.
fn section_texts_in(
    ctx: &egui::Context,
    mut view: View,
    section: SettingsSection,
    toml: &str,
) -> (Vec<(String, Rect)>, f32) {
    forget(ctx);
    view.section = section;
    let model = model(toml);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    (drawn_texts(&output), ctx.content_rect().width())
}

/// The first text shape of `output` drawing `wanted`.
fn text_shape(output: &egui::FullOutput, wanted: &str) -> egui::epaint::TextShape {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == wanted => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {wanted:?} text"))
}

/// The rect of the glyphs drawn for `wanted`, without the margins of its line.
fn ink_of(output: &egui::FullOutput, wanted: &str) -> Rect {
    let text = text_shape(output, wanted);
    text.galley.mesh_bounds.translate(text.pos.to_vec2())
}

/// The texts of `output`, with their rects.
fn drawn_texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

fn count(texts: &[(String, Rect)], wanted: &str) -> usize {
    texts.iter().filter(|(text, _)| text == wanted).count()
}

fn rect_of(texts: &[(String, Rect)], wanted: &str) -> Rect {
    texts
        .iter()
        .find(|(text, _)| text == wanted)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
}

fn last_rect_of(texts: &[(String, Rect)], wanted: &str) -> Rect {
    texts
        .iter()
        .rfind(|(text, _)| text == wanted)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
}

/// The texts of `texts` drawn right of the sections sidebar, whose names would
/// match the group names "Onglets" and "Police".
fn in_section(texts: &[(String, Rect)]) -> Vec<(String, Rect)> {
    texts
        .iter()
        .filter(|(_, rect)| rect.left() > SIDEBAR_WIDTH)
        .cloned()
        .collect()
}

/// The heading of `group` with `count` actions, in French: its name, then its
/// counter.
fn heading(group: ActionGroup, count: usize) -> (String, String) {
    let name = i18n::text(Lang::Fr, &Msg::Action(ActionMsg::ActionGroup(group))).into_string();
    let full = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::ActionGroupCount { group, count }),
    );
    let counter = full.strip_prefix(name.as_str()).unwrap().to_owned();
    (name, counter)
}

#[test]
fn folded_groups_show_their_heading_and_count_only() {
    let mut texts = in_section(&shortcut_texts(View::default()).0);
    // The modes follow, one of them named like a group.
    let modes = rect_of(&texts, "Modes").top();
    texts.retain(|(_, rect)| rect.top() < modes);
    let rows = shortcuts::grouped(model("").binding_rows());
    let mut last = f32::MIN;
    for (group, group_rows) in rows {
        let Group::Actions(group) = group else {
            continue;
        };
        let (name, counter) = heading(group, group_rows.len());
        assert_eq!(count(&texts, &name), 1, "{name} in {texts:?}");
        let name = rect_of(&texts, &name);
        assert!(name.top() > last, "the groups follow their order");
        // The counter follows the name on its line.
        assert!(
            texts.iter().any(|(text, rect)| *text == counter
                && (rect.center().y - name.center().y).abs() <= 1.0
                && (rect.left() - name.right()).abs() <= 1.0),
            "{counter} after {name:?} in {texts:?}"
        );
        last = name.top();
    }
    assert_eq!(heading(ActionGroup::Tabs, 14).1, " (14)");
    // No action row is drawn.
    assert_eq!(count(&texts, ADD_MARK), 0, "{texts:?}");
    assert_eq!(count(&texts, "Nouvel onglet"), 0, "{texts:?}");
}

#[test]
fn an_unfolded_group_shows_its_rows_under_its_heading() {
    let texts = in_section(
        &shortcut_texts(View {
            unfolded: BTreeSet::from([Group::Actions(ActionGroup::Font)]),
            ..View::default()
        })
        .0,
    );
    assert_eq!(count(&texts, ADD_MARK), 4, "{texts:?}");
    let font = rect_of(&texts, &heading(ActionGroup::Font, 4).0);
    let application = rect_of(&texts, &heading(ActionGroup::Application, 4).0);
    let row = rect_of(&texts, "Agrandir la police");
    assert!(row.top() > font.bottom() && row.bottom() < application.top());
    // The action lines up with the group name, past the arrow.
    assert!(
        (row.left() - font.left()).abs() <= 1.0,
        "{row:?} vs {font:?}"
    );
}

#[test]
fn a_filter_counts_its_results_and_keeps_the_empty_groups() {
    let (texts, _) = shortcut_texts(View {
        filter: ShortcutFilter::Text("Agrandir la police".into()),
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Font)]),
        ..View::default()
    });
    let (_, tabs) = heading(ActionGroup::Tabs, 0);
    assert_eq!(tabs, " (0)");
    assert_eq!(
        count(&texts, &tabs),
        // Every other group, the layouts and profiles included.
        ActionGroup::ALL.len(),
        "{texts:?}"
    );
    assert_eq!(count(&texts, &heading(ActionGroup::Font, 1).1), 1);
    let no_match = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::NoActionMatches));
    assert_eq!(count(&texts, &no_match), 0, "{texts:?}");
}

#[test]
fn without_result_the_hint_comes_above_the_empty_groups() {
    let texts = in_section(
        &shortcut_texts(View {
            filter: ShortcutFilter::Text("zzz".into()),
            ..View::default()
        })
        .0,
    );
    let no_match = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::NoActionMatches)),
    );
    let tabs = rect_of(&texts, &heading(ActionGroup::Tabs, 0).0);
    assert!(no_match.bottom() <= tabs.top(), "{no_match:?} vs {tabs:?}");
    assert_eq!(
        count(&texts, " (0)"),
        ActionGroup::ALL.len() + 1,
        "{texts:?}"
    );
}

#[test]
fn the_fold_buttons_sit_at_the_right_of_the_filter_bar() {
    let (texts, screen) = shortcut_texts(View::default());
    let search = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::SearchShortcut)),
    );
    let unfold = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::UnfoldAll)),
    );
    let fold = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FoldAll)),
    );
    for button in [unfold, fold] {
        assert!((button.center().y - search.center().y).abs() <= 1.0);
        assert!(button.left() > search.right(), "{button:?} vs {search:?}");
    }
    assert!(unfold.right() < fold.left(), "{unfold:?} vs {fold:?}");
    assert!(fold.right() > screen - 40.0, "{fold:?} on {screen}");
}

#[test]
fn the_keyboard_settings_sit_above_the_shortcuts_list() {
    let field = i18n::text(
        Lang::Fr,
        &Msg::Settings(SettingsMsg::Field(Field::KeyboardIme)),
    );
    let title = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::ShortcutsTitle));
    let filter = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FilterActions));
    let (texts, _) = section_texts(View::default(), SettingsSection::Keyboard, "");
    let texts = in_section(&texts);
    let (field, title, filter) = (
        rect_of(&texts, &field),
        rect_of(&texts, &title),
        rect_of(&texts, &filter),
    );
    assert!(field.bottom() < title.top(), "{field:?} vs {title:?}");
    assert!(title.bottom() < filter.top(), "{title:?} vs {filter:?}");
}

#[test]
fn a_broken_file_is_named_at_the_top_of_the_keyboard_section() {
    let file = PathBuf::from("/tmp/keybindings.toml");
    let (_, mut errors, _) = Config::parse_keybindings("[keybindings\n", &Config::default(), &file);
    let (_, config_errors) = Config::parse(
        "[font\n",
        &Config::default(),
        &PathBuf::from("/tmp/config.toml"),
    );
    errors.extend(config_errors);
    let model = SettingsModel::new(
        &Config::default(),
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    );
    let ctx = context();
    let mut view = View::default();
    view.select_section(SettingsSection::Keyboard);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let texts = drawn_texts(&output);
    assert_eq!(count(&texts, "/tmp/config.toml"), 1);
    assert_eq!(count(&texts, "/tmp/keybindings.toml"), 1);
}

#[test]
fn a_click_on_a_heading_folds_or_unfolds_its_group() {
    let model = model("");
    let mut view = View::default();
    view.select_section(SettingsSection::Keyboard);
    let ctx = context();
    let draw = |view: &mut View, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        in_section(&drawn_texts(&output))
    };
    let click = |pos: Pos2| {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        [
            vec![egui::Event::PointerMoved(pos)],
            vec![button(true)],
            vec![button(false)],
        ]
    };
    // The grid of the keyboard settings above the list is sized on its first frame.
    draw(&mut view, vec![]);
    let texts = draw(&mut view, vec![]);
    let font = rect_of(&texts, &heading(ActionGroup::Font, 4).0).center();
    for events in click(font) {
        draw(&mut view, events);
    }
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Font)])
    );
    // A group without result does not unfold.
    view.set_filter(ShortcutFilter::Text("zzz".into()), []);
    let texts = draw(&mut view, vec![]);
    let tabs = rect_of(&texts, &heading(ActionGroup::Tabs, 0).0).center();
    for events in click(tabs) {
        draw(&mut view, events);
    }
    assert!(view.unfolded.is_empty());
    // The buttons unfold the groups with a result, then fold them all.
    view.set_filter(
        ShortcutFilter::Text("police".into()),
        [Action::FontSizeReset.into()],
    );
    view.unfolded.clear();
    let texts = draw(&mut view, vec![]);
    let unfold = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::UnfoldAll)),
    )
    .center();
    for events in click(unfold) {
        draw(&mut view, events);
    }
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Font)])
    );
    let texts = draw(&mut view, vec![]);
    let fold = rect_of(
        &texts,
        &i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::FoldAll)),
    )
    .center();
    for events in click(fold) {
        draw(&mut view, events);
    }
    assert!(view.unfolded.is_empty());
}

#[test]
fn the_hand_shows_only_on_a_heading_that_can_be_clicked() {
    let model = model("");
    let mut view = View::default();
    view.select_section(SettingsSection::Keyboard);
    let ctx = context();
    let draw = |view: &mut View, pointer: Option<Pos2>| {
        let input = egui::RawInput {
            events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        (
            in_section(&drawn_texts(&output)),
            output.platform_output.cursor_icon,
        )
    };
    // The grid of the keyboard settings above the list is sized on its first frame.
    draw(&mut view, None);
    let (texts, _) = draw(&mut view, None);
    let font = rect_of(&texts, &heading(ActionGroup::Font, 4).0);
    // On the name, the counter and the empty end of the heading alike.
    for pos in [font.center(), font.right_center() + Vec2::new(40.0, 0.0)] {
        draw(&mut view, Some(pos));
        let (_, cursor) = draw(&mut view, Some(pos));
        assert_eq!(cursor, egui::CursorIcon::PointingHand, "at {pos:?}");
    }
    // The name of an action is only read: the plain arrow, not the text cursor.
    view.unfolded.insert(Group::Actions(ActionGroup::Tabs));
    let (texts, _) = draw(&mut view, None);
    let name = i18n::text(Lang::Fr, &Action::NewTab.label());
    let name = rect_of(&texts, &name).center();
    draw(&mut view, Some(name));
    let (_, cursor) = draw(&mut view, Some(name));
    assert_eq!(cursor, egui::CursorIcon::Default);
    // A group without result cannot be clicked: the plain arrow.
    view.set_filter(ShortcutFilter::Text("zzz".into()), []);
    let (texts, _) = draw(&mut view, None);
    let tabs = rect_of(&texts, &heading(ActionGroup::Tabs, 0).0).center();
    draw(&mut view, Some(tabs));
    let (_, cursor) = draw(&mut view, Some(tabs));
    assert_eq!(cursor, egui::CursorIcon::Default);
}

#[test]
fn the_titles_and_labels_keep_the_arrow() {
    let model = model("");
    let mut view = View {
        section: SettingsSection::Language,
        ..View::default()
    };
    let ctx = context();
    let mut draw = |pointer: Option<Pos2>| {
        let input = egui::RawInput {
            events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        (drawn_texts(&output), output.platform_output.cursor_icon)
    };
    let (texts, _) = draw(None);
    // The section title and the label of its field, both « Langue ».
    let langue: Vec<Rect> = in_section(&texts)
        .into_iter()
        .filter(|(text, _)| text == "Langue")
        .map(|(_, rect)| rect)
        .collect();
    assert_eq!(langue.len(), 2, "{texts:?}");
    for rect in langue {
        draw(Some(rect.center()));
        let (_, cursor) = draw(Some(rect.center()));
        assert_eq!(cursor, egui::CursorIcon::Default, "at {rect:?}");
    }
}

#[test]
fn the_add_button_follows_the_last_shortcut_of_its_row() {
    let (texts, _) = shortcut_texts(View::default());
    assert_eq!(count(&texts, "Ajouter"), 0, "{texts:?}");
    let (texts, screen) = shortcut_texts(View {
        filter: ShortcutFilter::Text("Agrandir la police".into()),
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Font)]),
        ..View::default()
    });
    assert_eq!(count(&texts, ADD_MARK), 1, "{texts:?}");
    let add = rect_of(&texts, ADD_MARK);
    let last = rect_of(&texts, "Ctrl++");
    assert!(add.left() > last.right(), "{add:?} vs {last:?}");
    assert!(
        (add.center().y - last.center().y).abs() <= 1.0,
        "{add:?} vs {last:?}"
    );
    assert!(add.right() < screen / 2.0, "{add:?} on {screen}");
}

#[test]
fn an_action_without_shortcut_shows_only_the_add_button() {
    let (texts, _) = shortcut_texts(View {
        filter: ShortcutFilter::Text("Déplacer le panneau dans un nouvel onglet".into()),
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Panes)]),
        ..View::default()
    });
    assert_eq!(count(&texts, "Aucun raccourci"), 0, "{texts:?}");
    assert_eq!(count(&texts, ADD_MARK), 1, "{texts:?}");
    assert_eq!(count(&texts, CHIP_REMOVE), 0, "{texts:?}");
}

#[test]
fn the_add_button_becomes_a_cancel_mark_while_capturing() {
    let (texts, _) = shortcut_texts(View {
        filter: ShortcutFilter::Text("Déplacer le panneau dans un nouvel onglet".into()),
        unfolded: BTreeSet::from([Group::Actions(ActionGroup::Panes)]),
        capturing: Some(Capture::Bind(Action::DetachPane.into(), Vec::new())),
        ..View::default()
    });
    assert_eq!(count(&texts, ADD_MARK), 0, "{texts:?}");
    assert_eq!(count(&texts, CHIP_REMOVE), 1, "{texts:?}");
    let hint = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::PressKeys));
    assert_eq!(count(&texts, &hint), 1, "{texts:?}");
}

#[test]
fn a_square_button_is_as_wide_as_it_is_tall_with_any_text_size() {
    for settings_sizes in [false, true] {
        let ctx = context();
        if settings_sizes {
            ctx.all_styles_mut(|style| {
                style.text_styles = crate::renderer::egui_layer::fonts::text_styles()
            });
        }
        let mut sizes = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let interact = ui.spacing().interact_size.y;
            for mark in [ADD_MARK, CHIP_REMOVE] {
                sizes.push((square_button(ui, mark).rect.size(), interact));
            }
        });
        output.textures_delta.clear();
        assert_eq!(sizes.len(), 2);
        for (size, interact) in sizes {
            assert_eq!(size.x, size.y, "{size:?}");
            if settings_sizes {
                assert!(size.y > interact, "font must drive the height: {size:?}");
            }
        }
    }
}

#[test]
fn a_chip_is_exactly_as_wide_as_its_measured_width() {
    let ctx = context();
    let mut widths = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for text in ["Ctrl+T", "Ctrl+Shift+Alt+PageDown"] {
            let drawn = ui.add(chip(text)).rect.width();
            widths.push((drawn, chip_width(ui, text)));
        }
    });
    output.textures_delta.clear();
    assert_eq!(widths.len(), 2);
    for (drawn, measured) in widths {
        assert!((drawn - measured).abs() <= 0.5, "{drawn} vs {measured}");
    }
}

#[test]
fn the_version_label_shows_the_build_version() {
    assert_eq!(version_text(), format!("Graphene {}", crate::VERSION));
    let ctx = context();
    let mut clicked = None;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        clicked = Some(version_label(ui).clicked());
    });
    output.textures_delta.clear();
    assert_eq!(clicked, Some(false));
}

/// The edits of clicks on the version at `start + offset` milliseconds.
fn version_clicks(view: &mut View, model: &SettingsModel, offsets: &[u64]) -> Edits {
    let start = Instant::now();
    let mut edits = Edits::default();
    for offset in offsets {
        let now = start + std::time::Duration::from_millis(*offset);
        view.version_click(model, now, &mut edits);
    }
    edits
}

fn set(path: &[&str], value: Value) -> Change {
    Change::Set(path.iter().map(|s| (*s).to_owned()).collect(), value)
}

const HIDDEN: &str = crate::easter_eggs::HIDDEN_THEME;

#[test]
fn clicks_on_the_version_too_few_or_too_spread_unlock_nothing() {
    let model = model("");
    for offsets in [
        &[0, 100, 200, 300, 400, 500][..],
        &[0, 400, 800, 1200, 1600, 2000, 2400],
    ] {
        let edits = version_clicks(&mut View::default(), &model, offsets);
        assert_eq!(edits, Edits::default(), "{offsets:?}");
    }
}

#[test]
fn seven_quick_clicks_unlock_and_activate_the_hidden_theme() {
    let model = model("[theme]\nname = \"gruvbox-dark\"\n");
    let mut view = View::default();
    let edits = version_clicks(&mut view, &model, &[0, 100, 200, 300, 400, 500, 600]);
    assert_eq!(
        edits.changes,
        vec![
            set(&["theme", "unlocked"], Value::List(vec![HIDDEN.into()])),
            set(&["theme", "name"], Value::Text(HIDDEN.into())),
        ]
    );
    assert!(view.version_clicks.is_empty());
}

#[test]
fn unlocking_replaces_the_current_appearance_theme_when_following_it() {
    // The test model is under the dark appearance.
    let model = model("[theme]\nlight = \"graphene-day\"\ndark = \"graphene-night\"\n");
    let mut view = View::default();
    let edits = version_clicks(&mut view, &model, &[0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(
        edits.changes,
        vec![
            set(&["theme", "unlocked"], Value::List(vec![HIDDEN.into()])),
            set(&["theme", "dark"], Value::Text(HIDDEN.into())),
        ]
    );
}

#[test]
fn an_unlocked_hidden_theme_is_only_made_active_again() {
    let model = model(&format!("[theme]\nunlocked = [\"{HIDDEN}\"]\n"));
    let mut view = View::default();
    let edits = version_clicks(&mut view, &model, &[0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(
        edits.changes,
        vec![set(&["theme", "name"], Value::Text(HIDDEN.into()))]
    );
}

#[test]
fn reset_drops_the_values_not_written() {
    let mut view = View::default();
    view.editing.insert(Field::FontSize, "abc".into());
    view.input_errors
        .insert(Field::FontSize, InputError::NotANumber);
    view.sliding.insert(Field::BackgroundOpacity, 0.5);
    view.section = SettingsSection::Cursor;
    view.capturing = Some(Capture::Bind(Action::Copy.into(), Vec::new()));
    view.reset_inputs();
    assert!(view.editing.is_empty());
    assert!(view.input_errors.is_empty());
    assert!(view.sliding.is_empty());
    assert_eq!(view.section, SettingsSection::Cursor);
    // A reload after a write does not stop a capture.
    assert!(view.capturing());
}
/// A temporary folder removed on drop, holding snippet files.
struct SnippetDir(std::path::PathBuf);

impl SnippetDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-view-snippets-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }

    fn write(&self, relative: &str, text: &str) -> std::path::PathBuf {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for SnippetDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The model of the snippets section: `global` is the global folder, `active` the
/// directory of the active pane.
fn snippets_model(
    toml: &str,
    global: &SnippetDir,
    active: Option<std::path::PathBuf>,
) -> SettingsModel {
    let mut model = model(toml);
    model.set_snippet_env(super::super::snippets::Env {
        global: Some(global.0.join("global")),
        home: Some(global.0.clone()),
        pane_dirs: Vec::new(),
        active_dir: active,
    });
    model
}

/// The texts of two frames of the snippets section (a grid knows its column widths
/// from the second frame on), in a window of the default width, with the screen width.
fn snippets_texts(
    view: &mut View,
    model: &SettingsModel,
    lang: Lang,
) -> (Vec<(String, Rect)>, f32) {
    snippets_texts_in(&context(), view, model, lang)
}

/// [`snippets_texts`] in the context `ctx`, which keeps what a click opened.
fn snippets_texts_in(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    lang: Lang,
) -> (Vec<(String, Rect)>, f32) {
    let defaults = Config::default().window;
    // Tall, so that the whole section is drawn: egui skips what is out of view.
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(defaults.width as f32, 2400.0));
    ctx.all_styles_mut(|style| {
        style.text_styles = crate::renderer::egui_layer::fonts::text_styles();
        // A folded block opens at once, not over a few frames.
        style.animation_time = 0.0;
    });
    view.section = SettingsSection::Snippets;
    let mut texts = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, lang, model);
        });
        output.textures_delta.clear();
        texts = drawn_texts(&output);
    }
    (in_section(&texts), screen.width())
}

/// Opens the `Advanced options` of the snippet form, by a click on its title.
fn open_advanced(ctx: &egui::Context, view: &mut View, model: &SettingsModel, lang: Lang) {
    let title = i18n::text(lang, &Msg::Settings(SettingsMsg::SnippetsAdvanced)).into_string();
    click_in_snippets(ctx, view, model, lang, &title);
}

/// Clicks the text `wanted` of the snippets section.
fn click_in_snippets(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    lang: Lang,
    wanted: &str,
) {
    let (texts, _) = snippets_texts_in(ctx, view, model, lang);
    let pos = rect_of(&texts, wanted).center();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 2400.0));
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![event],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, lang, model);
        });
        output.textures_delta.clear();
    }
}

fn fr(msg: Msg) -> String {
    i18n::text(Lang::Fr, &msg).into_string()
}

#[test]
fn the_snippets_section_stacks_the_switch_its_hint_the_location_the_search_and_the_tree() {
    let dir = SnippetDir::new("layout");
    dir.write(
        "global/git.toml",
        "command = \"git status\"\ndescription = \"State\"\n",
    );
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    let model = snippets_model("", &dir, None);
    let (texts, width) = snippets_texts(&mut View::default(), &model, Lang::Fr);

    let order = [
        fr(Msg::Settings(SettingsMsg::Field(Field::SnippetsProject))),
        fr(Msg::Settings(SettingsMsg::FieldHint(
            Field::SnippetsProject,
        ))),
        fr(Msg::Settings(SettingsMsg::SnippetsGlobalRoot)),
        fr(Msg::Settings(SettingsMsg::SnippetsNewCategory)),
        "docker".to_owned(),
        "up".to_owned(),
        fr(Msg::Settings(SettingsMsg::SnippetsNoCategory)),
        "git".to_owned(),
    ];
    let rects: Vec<Rect> = order.iter().map(|text| rect_of(&texts, text)).collect();
    for pair in rects.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{pair:?}");
    }
    // A snippet shows the start of its command, never the file it is in.
    for text in ["docker compose up", "git status"] {
        assert_eq!(count(&texts, text), 1, "{text:?} in {texts:?}");
    }
    assert!(texts.iter().all(|(text, _)| !text.contains(".toml")));
    assert_eq!(count(&texts, &fr(Msg::Settings(SettingsMsg::Edit))), 2);
    // The location selector and the button adding one share a row.
    let selector = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsGlobalRoot)));
    let add = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsAddFolder)));
    assert!((selector.center().y - add.center().y).abs() < 6.0);
    // The search and the buttons of the root share a row.
    let new_snippet = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewSnippet)));
    let new_category = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewCategory)));
    assert!((new_snippet.center().y - new_category.center().y).abs() < 6.0);
    // Nothing past the window.
    for (text, rect) in &texts {
        assert!(rect.right() <= width, "{text:?}: {rect:?}");
    }
}

#[test]
fn a_folder_the_user_added_can_be_removed_and_the_global_folder_cannot() {
    let dir = SnippetDir::new("remove");
    dir.write("extra/a.toml", "command = \"a\"\n");
    let toml = format!(
        "[snippets]\nfolders = [\"{}\"]\n",
        dir.0.join("extra").display()
    );
    let model = snippets_model(&toml, &dir, None);
    let mut view = View::default();
    view.snippets.selected = Some(dir.0.join("extra"));
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(count(&texts, &fr(Msg::Settings(SettingsMsg::Remove))), 1);
    assert_eq!(count(&texts, "extra"), 1);

    // The global location is the one shown first, and it has no such button.
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    assert_eq!(count(&texts, &fr(Msg::Settings(SettingsMsg::Remove))), 0);
}

#[test]
fn the_location_shown_is_the_one_selected_and_the_first_when_it_is_gone() {
    let dir = SnippetDir::new("selector");
    dir.write("global/g.toml", "command = \"echo global\"\n");
    dir.write("extra/e.toml", "command = \"echo extra\"\n");
    let toml = format!(
        "[snippets]\nfolders = [\"{}\"]\n",
        dir.0.join("extra").display()
    );
    let model = snippets_model(&toml, &dir, None);
    let shown = |selected: Option<std::path::PathBuf>| {
        let mut view = View::default();
        view.snippets.selected = selected;
        let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
        (count(&texts, "echo global"), count(&texts, "echo extra"))
    };
    assert_eq!(shown(None), (1, 0));
    assert_eq!(shown(Some(dir.0.join("extra"))), (0, 1));
    assert_eq!(shown(Some(dir.0.join("gone"))), (1, 0));
}

#[test]
fn an_added_folder_that_is_gone_says_so() {
    let dir = SnippetDir::new("gone");
    let toml = format!(
        "[snippets]\nfolders = [\"{}\"]\n",
        dir.0.join("gone").display()
    );
    let model = snippets_model(&toml, &dir, None);
    let mut view = View::default();
    view.snippets.selected = Some(dir.0.join("gone"));
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(
        count(
            &texts,
            &fr(Msg::Settings(SettingsMsg::SnippetsFolderMissing))
        ),
        1
    );
    // There is nothing to search or to create in it.
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewSnippet))),
        0
    );
}

fn current_entry(active: &str) -> String {
    fr(Msg::Settings(SettingsMsg::SnippetsCurrentRoot {
        path: format!("~/{active}"),
    }))
}

fn current_pending() -> String {
    fr(Msg::Settings(SettingsMsg::SnippetsCurrentPending))
}

#[test]
fn the_current_folder_is_picked_over_the_global_one_and_says_when_it_is_created() {
    let dir = SnippetDir::new("current");
    dir.write("global/g.toml", "command = \"echo global\"\n");
    dir.write("plain/x", "");
    dir.write(
        "with/.graphene/snippets/a.toml",
        "command = \"echo with\"\n",
    );
    let model = snippets_model("", &dir, Some(dir.0.join("plain")));

    // The global location stays the one shown when the section opens.
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    assert_eq!(count(&texts, "echo global"), 1);
    assert_eq!(count(&texts, &current_entry("plain")), 0);
    assert_eq!(count(&texts, &current_pending()), 0);

    let mut view = View::default();
    view.snippets.follow_current = true;
    let (texts, width) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(count(&texts, "echo global"), 0);
    let entry = rect_of(&texts, &current_entry("plain"));
    let add = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsAddFolder)));
    let path = rect_of(&texts, "~/plain");
    let hint = rect_of(&texts, &current_pending());
    let search = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewCategory)));
    assert!((entry.center().y - add.center().y).abs() < 6.0);
    assert!(entry.bottom() <= path.top() + 0.5, "{entry:?} vs {path:?}");
    assert!(path.bottom() <= hint.top() + 0.5, "{path:?} vs {hint:?}");
    assert!(hint.bottom() <= search.top(), "{hint:?} vs {search:?}");
    for (text, rect) in &texts {
        assert!(rect.right() <= width, "{text:?}: {rect:?}");
    }

    // It follows the active pane, and the hint goes where the folder exists.
    let model = snippets_model("", &dir, Some(dir.0.join("with")));
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(count(&texts, &current_entry("with")), 1);
    assert_eq!(count(&texts, "echo with"), 1);
    assert_eq!(count(&texts, &current_pending()), 0);

    // Without a local directory, the first location; the current one comes back after.
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(count(&texts, "echo global"), 1);
    let model = snippets_model("", &dir, Some(dir.0.join("plain")));
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(count(&texts, &current_entry("plain")), 1);
}

#[test]
fn a_long_current_folder_leaves_the_button_in_the_window() {
    let dir = SnippetDir::new("current-long");
    let name = "a-very-long-folder-name/".repeat(8);
    dir.write(&format!("{name}x"), "");
    let model = snippets_model("", &dir, Some(dir.0.join(&name)));
    let mut view = View::default();
    view.snippets.follow_current = true;
    let (texts, width) = snippets_texts(&mut view, &model, Lang::Fr);
    let add = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsAddFolder)));
    assert!(add.right() <= width, "{add:?}");
    // The selector drops the start of the path, not the name of the folder.
    let selected = texts
        .iter()
        .map(|(text, _)| text)
        .find(|text| text.contains('\u{2026}'))
        .expect("a cut path");
    assert!(selected.ends_with("/a-very-long-folder-name"), "{selected}");
}

#[test]
fn the_field_adding_a_location_opens_under_its_button() {
    let dir = SnippetDir::new("adding");
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    assert_eq!(
        count(
            &texts,
            &fr(Msg::Settings(SettingsMsg::SnippetsAddFolderHint))
        ),
        0
    );
    let mut view = View::default();
    view.snippets.adding = true;
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    let add = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsAddFolder)));
    let field = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::Add)));
    let hint = rect_of(
        &texts,
        &fr(Msg::Settings(SettingsMsg::SnippetsAddFolderHint)),
    );
    assert!(add.bottom() <= field.top(), "{add:?} vs {field:?}");
    assert!(field.bottom() <= hint.top() + 0.5, "{field:?} vs {hint:?}");
}

#[test]
fn what_is_wrong_in_a_file_is_listed_with_its_path_under_the_tree() {
    let dir = SnippetDir::new("notices");
    dir.write("global/a.toml", "name = \"up\"\ncommand = \"1\"\n");
    dir.write("global/b.toml", "name = \"up\"\ncommand = \"2\"\n");
    dir.write(
        "global/c.toml",
        "command = \"echo {{x}}\"\n[params.y]\ndefault = \"\"\n",
    );
    dir.write("global/d.toml", "command = [");
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    let duplicate = fr(Msg::Settings(SettingsMsg::SnippetNoticeDuplicate {
        name: "up".into(),
    }));
    let unused = fr(Msg::Settings(SettingsMsg::SnippetNoticeUnused {
        snippet: "c".into(),
        param: "y".into(),
    }));
    let heading = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsWarnings)));
    let duplicate_rect = rect_of(&texts, &format!("b.toml: {duplicate}"));
    let unused_rect = rect_of(&texts, &format!("c.toml: {unused}"));
    // Under the tree: after the last snippet, and after the title of the block.
    let last_snippet = last_rect_of(&texts, &fr(Msg::Settings(SettingsMsg::Edit)));
    assert!(last_snippet.bottom() <= heading.top(), "{last_snippet:?}");
    assert!(heading.bottom() <= duplicate_rect.top());
    assert!(duplicate_rect.bottom() <= unused_rect.top());
    // The file that is not TOML shows the reader's message.
    assert!(
        texts
            .iter()
            .any(|(text, _)| text.starts_with("d.toml: invalid TOML"))
    );
    // A location without any shows no title.
    let clean = SnippetDir::new("no-notice");
    clean.write("global/a.toml", "command = \"1\"\n");
    let model = snippets_model("", &clean, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsWarnings))),
        0
    );
}

#[test]
fn a_snippet_form_lists_its_fields_and_the_parameters_of_its_command() {
    let dir = SnippetDir::new("form");
    let file = dir.write(
        "global/git.toml",
        "command = \"git checkout {{branch}}\"\n[params.branch]\ndefault = \"main\"\n",
    );
    let model = snippets_model("", &dir, None);
    let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
    let mut view = View::default();
    view.snippets.draft = Some(super::super::snippets::Draft::of(
        file,
        dir.0.join("global"),
        &snippet,
    ));
    let (texts, width) = snippets_texts(&mut view, &model, Lang::Fr);

    let labels: Vec<Rect> = [
        SnippetLabel::Name,
        SnippetLabel::Category,
        SnippetLabel::Command,
        SnippetLabel::Description,
        SnippetLabel::Params,
    ]
    .map(|kind| last_rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetLabel(kind)))))
    .to_vec();
    for pair in labels.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{pair:?}");
    }
    // The labels share a column; the parameter is listed under its heading.
    assert!(
        labels[..4]
            .windows(2)
            .all(|p| (p[0].left() - p[1].left()).abs() < 0.5)
    );
    assert!(labels[4].bottom() <= rect_of(&texts, "branch").top());
    // The category is the one the snippet is in: none, here.
    assert!(count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNoCategory))) >= 1);
    // The optional fields are folded, under the parameters, above the buttons.
    let advanced = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsAdvanced)));
    let save = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetSave)));
    assert!(labels[4].bottom() <= advanced.top());
    assert!(advanced.bottom() <= save.top());
    for kind in [
        SnippetLabel::Tags,
        SnippetLabel::Author,
        SnippetLabel::Url,
        SnippetLabel::Mail,
    ] {
        assert_eq!(
            count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetLabel(kind)))),
            0,
            "{kind:?}"
        );
    }
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetSave))),
        1
    );
    // The snippet being edited has no row of its own beside the form.
    assert_eq!(count(&texts, &fr(Msg::Settings(SettingsMsg::Edit))), 0);
    for (text, rect) in &texts {
        assert!(rect.right() <= width, "{text:?}: {rect:?}");
    }
}

#[test]
fn the_advanced_options_open_under_the_form_in_the_column_of_its_fields() {
    let dir = SnippetDir::new("advanced");
    let file = dir.write(
        "global/git.toml",
        "command = \"git status\"\ntags = [\"vcs\"]\n",
    );
    let model = snippets_model("", &dir, None);
    let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
    let mut view = View::default();
    view.snippets.draft = Some(super::super::snippets::Draft::of(
        file,
        dir.0.join("global"),
        &snippet,
    ));
    let ctx = context();
    open_advanced(&ctx, &mut view, &model, Lang::Fr);
    let (texts, width) = snippets_texts_in(&ctx, &mut view, &model, Lang::Fr);
    let name = last_rect_of(
        &texts,
        &fr(Msg::Settings(SettingsMsg::SnippetLabel(SnippetLabel::Name))),
    );
    let advanced = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsAdvanced)));
    let labels: Vec<Rect> = [
        SnippetLabel::Tags,
        SnippetLabel::Author,
        SnippetLabel::Url,
        SnippetLabel::Mail,
    ]
    .map(|kind| last_rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetLabel(kind)))))
    .to_vec();
    assert!(advanced.bottom() <= labels[0].top());
    for pair in labels.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{pair:?}");
    }
    // The labels of the two grids line up.
    assert!(
        labels
            .iter()
            .all(|label| (label.left() - name.left()).abs() < 0.5)
    );
    let save = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetSave)));
    assert!(labels[3].bottom() <= save.top());
    for (text, rect) in &texts {
        assert!(rect.right() <= width, "{text:?}: {rect:?}");
    }
}

#[test]
fn a_command_without_parameter_explains_where_they_come_from() {
    let dir = SnippetDir::new("form-hint");
    dir.write("global/a.toml", "command = \"ls\"\n");
    let model = snippets_model("", &dir, None);
    let mut view = View::default();
    view.snippets.start_snippet(dir.0.join("global"));
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetParamsHint))),
        1
    );
}

#[test]
fn a_new_snippet_is_typed_in_the_category_of_the_button_that_opened_it() {
    let dir = SnippetDir::new("new-form");
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    dir.write("global/git/log.toml", "command = \"git log\"\n");
    let model = snippets_model("", &dir, None);
    let in_docker = |anchor: &str| {
        let mut view = View::default();
        view.snippets
            .start_snippet(dir.0.join("global").join(anchor));
        let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
        assert_eq!(
            count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetSave))),
            1
        );
        let save = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetSave)));
        (save, rect_of(&texts, "docker"), rect_of(&texts, "git"))
    };
    let (save, docker, git) = in_docker("docker");
    assert!(docker.bottom() <= save.top() && save.top() < git.top());
    let (save, docker, git) = in_docker("git");
    assert!(git.bottom() <= save.top() && docker.top() < git.top());
    // At the root, the form is under the snippets that are in no category.
    let mut view = View::default();
    view.snippets.start_snippet(dir.0.join("global"));
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    let none = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNoCategory)));
    let save = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetSave)));
    assert!(none.bottom() <= save.top());
    assert!(rect_of(&texts, "git").bottom() <= none.top());
}

#[test]
fn a_refused_snippet_name_is_shown_in_the_form() {
    let dir = SnippetDir::new("form-error");
    dir.write("global/a.toml", "command = \"ls\"\n");
    let model = snippets_model("", &dir, None);
    let mut view = View::default();
    view.snippets.start_snippet(dir.0.join("global"));
    view.snippets.draft_error = Some(super::super::snippets::NameProblem::Taken);
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNameTaken))),
        1
    );
}

#[test]
fn the_snippets_section_fits_the_default_window_in_every_language() {
    let dir = SnippetDir::new("languages");
    let file = dir.write(
        "global/deploy.toml",
        "command = \"deploy {{env}}\"\ndescription = \"Ships it\"\n",
    );
    dir.write("global/a/b.toml", "command = [");
    let ctx = context();
    for lang in i18n::LANGS {
        forget(&ctx);
        let model = snippets_model("", &dir, Some(dir.0.join("global")));
        let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
        let mut view = View::default();
        view.snippets.adding = true;
        view.snippets.draft = Some(super::super::snippets::Draft::of(
            file.clone(),
            dir.0.join("global"),
            &snippet,
        ));
        open_advanced(&ctx, &mut view, &model, lang);
        let (texts, width) = snippets_texts_in(&ctx, &mut view, &model, lang);
        for (text, rect) in &texts {
            assert!(rect.right() <= width, "{lang:?} {text:?}: {rect:?}");
        }
    }
}

#[test]
fn the_search_takes_the_focus_when_the_settings_open_not_the_shortcuts_filter() {
    let model = model("");
    for section in [SettingsSection::Keyboard, SettingsSection::Font] {
        let mut view = View {
            section,
            search: "font".into(),
            ..View::opened()
        };
        assert!(!view.focus_filter);
        let ctx = context();
        frame(&ctx, &mut view, &model, vec![]);
        assert!(view.search_focused);
        // The previous search is selected: typing replaces it.
        type_text(&ctx, &mut view, &model, "zz");
        assert_eq!(view.search, "zz");
        assert_eq!(view.filter, ShortcutFilter::None);
    }
}

fn type_text(ctx: &egui::Context, view: &mut View, model: &SettingsModel, text: &str) {
    frame(ctx, view, model, vec![egui::Event::Text(text.into())]);
}

/// A view whose search field has the focus, on `section`.
fn searching(ctx: &egui::Context, model: &SettingsModel, section: SettingsSection) -> View {
    let mut view = View {
        section,
        ..View::default()
    };
    view.focus_search();
    frame(ctx, &mut view, model, vec![]);
    assert!(view.in_empty_search());
    view
}

/// The texts of the sidebar of `view`, in French, on a screen showing all of it.
fn sidebar_texts(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
) -> Vec<(String, Rect)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1600.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, Lang::Fr, model);
    });
    output.textures_delta.clear();
    let mut texts = drawn_texts(&output);
    texts.retain(|(_, rect)| rect.left() < SIDEBAR_WIDTH);
    texts
}

fn french(msg: Msg) -> String {
    i18n::text(Lang::Fr, &msg).into_string()
}

#[test]
fn the_search_hides_the_sections_and_the_groups_without_a_match() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    let whole = sidebar_texts(&ctx, &mut view, &model);
    let first_title = rect_of(
        &whole,
        &french(Msg::Settings(SettingsMsg::SidebarGroup(
            SidebarGroup::Appearance,
        ))),
    );
    type_text(&ctx, &mut view, &model, "scrollback.lines");
    let texts = sidebar_texts(&ctx, &mut view, &model);
    for section in SettingsSection::ALL {
        assert_eq!(
            count(
                &texts,
                &french(Msg::Settings(SettingsMsg::Section(section)))
            ),
            usize::from(section == SettingsSection::Scrollback),
            "{section:?}"
        );
    }
    for group in SidebarGroup::ALL {
        assert_eq!(
            count(
                &texts,
                &french(Msg::Settings(SettingsMsg::SidebarGroup(group)))
            ),
            usize::from(group == SidebarGroup::Terminal),
            "{group:?}"
        );
    }
    // The first title shown takes the place of the first group's, without a gap.
    let title = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::SidebarGroup(
            SidebarGroup::Terminal,
        ))),
    );
    assert!((title.top() - first_title.top()).abs() < 0.1);
}

#[test]
fn the_first_section_found_is_shown_unless_the_shown_one_matches() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Updates);
    view.scroll = 50.0;
    type_text(&ctx, &mut view, &model, "effects.window");
    assert_eq!(view.section, SettingsSection::Effects);
    assert_eq!(view.scroll, 0.0);
    // The window section holds the same field: it stays once shown.
    view.section = SettingsSection::Window;
    type_text(&ctx, &mut view, &model, "_scope");
    assert_eq!(view.search, "effects.window_scope");
    assert_eq!(view.section, SettingsSection::Window);
}

#[test]
fn a_search_without_result_says_so_and_keeps_the_page() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    type_text(&ctx, &mut view, &model, "zzzz");
    assert_eq!(view.section, SettingsSection::Font);
    let texts = sidebar_texts(&ctx, &mut view, &model);
    let message = rect_of(&texts, &french(Msg::Terminal(TerminalMsg::HelpNoResults)));
    let search = rect_of(&texts, "zzzz");
    assert!(message.top() > search.bottom());
    for group in SidebarGroup::ALL {
        assert_eq!(
            count(
                &texts,
                &french(Msg::Settings(SettingsMsg::SidebarGroup(group)))
            ),
            0
        );
    }
}

#[test]
fn a_search_finding_the_keyboard_section_keeps_the_focus() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    type_text(&ctx, &mut view, &model, "keyboard.im");
    assert_eq!(view.section, SettingsSection::Keyboard);
    type_text(&ctx, &mut view, &model, "e");
    assert_eq!(view.search, "keyboard.ime");
    assert_eq!(view.filter, ShortcutFilter::None);
}

/// `view` in the keyboard section after a frame searching for `text`.
fn search_keyboard(ctx: &egui::Context, view: &mut View, model: &SettingsModel, text: &str) {
    forget(ctx);
    view.section = SettingsSection::Keyboard;
    view.search = text.into();
    drawn(ctx, view, model, 1600.0);
}

#[test]
fn a_search_finding_actions_narrows_the_shortcuts_and_keeps_the_focus() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    let name = french(Binding::Action(Action::NextTab).label());
    type_text(&ctx, &mut view, &model, &name);
    assert_eq!(view.section, SettingsSection::Keyboard);
    assert_eq!(view.filter, ShortcutFilter::Text(name.clone()));
    assert_eq!(
        view.unfolded,
        BTreeSet::from([Group::Actions(ActionGroup::Tabs)])
    );
    // The next letter goes to the search, which finds nothing: the list is whole.
    type_text(&ctx, &mut view, &model, "zz");
    assert_eq!(view.search, format!("{name}zz"));
    assert_eq!(view.filter, ShortcutFilter::None);
    assert!(view.unfolded.is_empty());
}

#[test]
fn a_search_finding_only_settings_leaves_the_shortcuts_whole() {
    let ctx = context();
    let model = model("");
    let mut view = View::default();
    search_keyboard(&ctx, &mut view, &model, "keyboard.ime");
    assert_eq!(view.filter, ShortcutFilter::None);
    // Nor does it touch the filter of the user.
    let typed = ShortcutFilter::Text("police".into());
    view.set_filter(typed.clone(), []);
    search_keyboard(&ctx, &mut view, &model, "keyboard.im");
    assert_eq!(view.filter, typed);
}

#[test]
fn clearing_the_search_gives_back_the_filter_of_the_user() {
    let ctx = context();
    let model = model("");
    let font = BTreeSet::from([Group::Actions(ActionGroup::Font)]);
    let typed = ShortcutFilter::Text("police".into());
    let mut view = View::default();
    view.set_filter(typed.clone(), [Action::FontSizeIncrease.into()]);
    for text in ["onglet", "onglet suivant"] {
        search_keyboard(&ctx, &mut view, &model, text);
        assert_eq!(view.filter, ShortcutFilter::Text(text.into()));
    }
    search_keyboard(&ctx, &mut view, &model, "");
    assert_eq!(view.filter, typed);
    assert_eq!(view.unfolded, font);
    // Then clearing that filter folds the list as it was.
    view.set_filter(ShortcutFilter::None, []);
    assert!(view.unfolded.is_empty());

    // Without a filter before, none stays.
    search_keyboard(&ctx, &mut view, &model, "onglet");
    view.show_section(SettingsSection::Keyboard);
    search_keyboard(&ctx, &mut view, &model, "");
    assert_eq!(view.filter, ShortcutFilter::None);
    assert!(view.unfolded.is_empty());
}

#[test]
fn a_filter_changed_during_a_search_stays_after_it() {
    let ctx = context();
    let model = model("");
    let mut view = View::default();
    search_keyboard(&ctx, &mut view, &model, "onglet");
    let typed = ShortcutFilter::Text("police".into());
    view.set_filter(typed.clone(), []);
    search_keyboard(&ctx, &mut view, &model, "onglet");
    assert_eq!(view.filter, typed);
    search_keyboard(&ctx, &mut view, &model, "");
    assert_eq!(view.filter, typed);
}

#[test]
fn a_search_unfolds_the_modes_it_finds_until_it_changes() {
    let ctx = context();
    let model = model_with_keybindings(
        "[modes.git]\n\"F7\" = \"copy\"\n[modes.work]\n\"F8\" = \"paste\"\n",
    );
    let mut view = View::default();
    view.modes_ui.unfolded.insert("work".into());
    search_keyboard(&ctx, &mut view, &model, "f7");
    let both = BTreeSet::from(["git".to_owned(), "work".to_owned()]);
    assert_eq!(view.modes_ui.unfolded, both);
    assert_eq!(view.filter, ShortcutFilter::None);
    view.capturing = Some(Capture::ModeKey("git".into(), mode_target("copy")));
    search_keyboard(&ctx, &mut view, &model, "keyboard.ime");
    assert_eq!(view.modes_ui.unfolded, BTreeSet::from(["work".to_owned()]));
    // No key is captured for a mode no longer shown.
    assert!(!view.capturing());
}

#[test]
fn the_keyboard_section_highlights_what_the_search_finds() {
    let model = model_with_keybindings("[modes.git]\n\"F7\" = \"copy\"\n");
    let ctx = marking_context();
    let copy = french(Binding::Action(Action::Copy).label());
    for text in [
        copy,
        french(Msg::Action(ActionMsg::ActionGroup(ActionGroup::Clipboard))),
        french(Msg::Settings(SettingsMsg::LayoutsAndProfiles)),
        french(Msg::Settings(SettingsMsg::ShortcutsTitle)),
        french(Msg::Settings(SettingsMsg::ModesTitle)),
        french(Msg::Settings(SettingsMsg::ModesHint)),
        "git".into(),
        "F7".into(),
    ] {
        let mut view = view_searching(SettingsSection::Keyboard, &text);
        let parts = highlighted(&drawn(&ctx, &mut view, &model, 6000.0));
        assert!(parts.contains(&(text.clone(), text.clone())), "{parts:?}");
    }
}

#[test]
fn the_keyboard_section_scrolls_to_the_first_action_found() {
    let model = model("");
    let name = french(Binding::Action(Action::FontSizeIncrease).label());
    let mut view = view_searching(SettingsSection::Keyboard, &name);
    let output = drawn(&context(), &mut view, &model, LOW);
    let row = last_rect_of(&drawn_texts(&output), &name);
    assert!(view.scroll > 0.0);
    assert!(row.top() > 0.0 && row.bottom() < LOW, "{row:?}");
}

#[test]
fn the_section_shown_changes_only_with_the_search() {
    // The theme name is hidden once the theme follows the system.
    let follows = model("[theme]\nlight = \"gruvbox-light\"\ndark = \"gruvbox-dark\"\n");
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    type_text(&ctx, &mut view, &model, "theme.name");
    assert_eq!(view.section, SettingsSection::Theme);
    frame(&ctx, &mut view, &follows, vec![]);
    assert_eq!(view.section, SettingsSection::Theme);
    // A section picked in the sidebar keeps the search.
    view.select_section(SettingsSection::Theme);
    assert_eq!(view.search, "theme.name");
}

#[test]
fn escape_empties_the_search_and_keeps_the_focus() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    type_text(&ctx, &mut view, &model, "font");
    assert!(!view.in_empty_search());
    frame(&ctx, &mut view, &model, vec![press(egui::Key::Escape)]);
    assert_eq!(view.search, "");
    type_text(&ctx, &mut view, &model, "a");
    assert_eq!(view.search, "a");
}

#[test]
fn escape_without_focus_dismisses_what_is_pending_then_the_search() {
    let mut view = View {
        search: "font".into(),
        confirm_delete: true,
        ..View::default()
    };
    assert!(view.escape());
    assert_eq!(view.search, "font");
    assert!(view.escape());
    assert_eq!(view.search, "");
    assert!(!view.escape());
}

#[test]
fn the_button_of_the_search_field_empties_it() {
    let model = model("");
    let ctx = context();
    let mut view = searching(&ctx, &model, SettingsSection::Font);
    type_text(&ctx, &mut view, &model, "font");
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    // The cross is made of the last two short lines of the sidebar's top.
    let cross = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::LineSegment { points, .. } => Some(Rect::from_two_pos(points[0], points[1])),
            _ => None,
        })
        .rfind(|rect| rect.width() == 9.0 && rect.height() == 9.0)
        .expect("the cross");
    assert!(cross.right() < SIDEBAR_WIDTH, "{cross:?}");
    let button = |pressed| egui::Event::PointerButton {
        pos: cross.center(),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let moved = egui::Event::PointerMoved(cross.center());
    frame(&ctx, &mut view, &model, vec![moved, button(true)]);
    frame(&ctx, &mut view, &model, vec![button(false)]);
    assert_eq!(view.search, "");
    frame(&ctx, &mut view, &model, vec![]);
    assert!(view.in_empty_search());
}

const FOUND: Color32 = Color32::from_rgb(1, 2, 3);

/// A context whose texts found by a search are on [`FOUND`].
fn marking_context() -> egui::Context {
    let ctx = context();
    let mut palette = crate::theme::default_palette().clone();
    palette.ui.search_match_background = Rgb { r: 1, g: 2, b: 3 };
    visuals::set_match_background(&ctx, &palette);
    ctx
}

/// Two frames of `view`, in French, in a window of `height`; the second one is given.
fn drawn(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    height: f32,
) -> egui::FullOutput {
    let mut draw = || {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, height))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::Fr, model);
        });
        output.textures_delta.clear();
        output
    };
    draw();
    draw()
}

/// The highlighted parts of the texts drawn, each with the text holding it.
fn highlighted(output: &egui::FullOutput) -> Vec<(String, String)> {
    let mut parts = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Text(text) = &clipped.shape {
            let job = &text.galley.job;
            for section in &job.sections {
                if section.format.background == FOUND {
                    let range = section.byte_range.start.0..section.byte_range.end.0;
                    parts.push((job.text[range].to_owned(), job.text.clone()));
                }
            }
        }
    }
    parts
}

fn view_searching(section: SettingsSection, search: &str) -> View {
    View {
        section,
        search: search.into(),
        ..View::default()
    }
}

#[test]
fn the_search_is_highlighted_in_the_names_labels_and_hints() {
    let model = model("");
    let ctx = marking_context();
    let mut view = view_searching(SettingsSection::Theme, "THEME");
    let output = drawn(&ctx, &mut view, &model, 1600.0);
    let parts = highlighted(&output);
    for msg in [
        Msg::Settings(SettingsMsg::Section(SettingsSection::Theme)),
        Msg::Settings(SettingsMsg::Field(Field::ThemeName)),
        Msg::Settings(SettingsMsg::FieldHint(Field::ThemeName)),
    ] {
        let text = french(msg);
        let found: Vec<_> = parts.iter().filter(|(_, whole)| *whole == text).collect();
        assert!(!found.is_empty(), "{text:?} in {parts:?}");
        for (part, _) in found {
            assert_eq!(search::fold(part), "theme");
        }
    }
    // The settings without a match stay.
    let texts = drawn_texts(&output);
    for &field in model::section_fields(SettingsSection::Theme) {
        if model.visible(field) {
            rect_of(&texts, &french(Msg::Settings(SettingsMsg::Field(field))));
        }
    }
    view.search.clear();
    assert_eq!(highlighted(&drawn(&ctx, &mut view, &model, 1600.0)), []);
}

#[test]
fn a_faint_text_is_plain_where_it_is_highlighted() {
    let ctx = marking_context();
    let mut view = view_searching(SettingsSection::Scrollback, "a");
    let output = drawn(&ctx, &mut view, &model(""), 1600.0);
    let hint = french(Msg::Settings(SettingsMsg::FieldHint(
        Field::ScrollbackLines,
    )));
    let visuals = ctx.global_style().visuals.clone();
    let sections = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == hint => {
                Some(text.galley.job.sections.clone())
            }
            _ => None,
        })
        .expect("the hint");
    assert!(sections.len() > 1);
    for section in sections {
        let color = if section.format.background == FOUND {
            visuals.text_color()
        } else {
            visuals.weak_text_color()
        };
        assert_eq!(section.format.color, color);
    }
}

#[test]
fn a_setting_found_by_its_key_only_has_its_whole_label_highlighted() {
    let ctx = marking_context();
    for (section, key, field) in [
        (
            SettingsSection::Scrollback,
            "scrollback.lines",
            Field::ScrollbackLines,
        ),
        (SettingsSection::Links, "links.file_paths", Field::FilePaths),
        (
            SettingsSection::Snippets,
            "snippets.project",
            Field::SnippetsProject,
        ),
    ] {
        let mut view = view_searching(section, key);
        let label = french(Msg::Settings(SettingsMsg::Field(field)));
        assert_eq!(
            highlighted(&drawn(&ctx, &mut view, &model(""), 1600.0)),
            [(label.clone(), label)]
        );
    }
}

#[test]
fn the_box_titles_are_highlighted() {
    let ctx = marking_context();
    for (section, title) in [
        (SettingsSection::Window, SettingsGroup::Closing),
        (SettingsSection::Window, SettingsGroup::RemoteControl),
        (SettingsSection::Selection, SettingsGroup::Clipboard),
        (SettingsSection::Links, SettingsGroup::OpenRules),
        (SettingsSection::Hints, SettingsGroup::HintPatterns),
        (SettingsSection::Ssh, SettingsGroup::Hosts),
        (SettingsSection::Profiles, SettingsGroup::ProfileList),
        (SettingsSection::Profiles, SettingsGroup::Rules),
        (SettingsSection::Layouts, SettingsGroup::LayoutList),
        (SettingsSection::Triggers, SettingsGroup::BuiltInTriggers),
        (SettingsSection::Triggers, SettingsGroup::OwnTriggers),
    ] {
        let title = french(Msg::Settings(SettingsMsg::SettingsGroup(title)));
        let mut view = view_searching(section, &title);
        let parts = highlighted(&drawn(&ctx, &mut view, &model(""), 1600.0));
        assert!(parts.contains(&(title.clone(), title.clone())), "{parts:?}");
    }
}

#[test]
fn the_fixed_texts_of_the_own_boxes_are_highlighted() {
    let ctx = marking_context();
    let full = model(
        "[links]\nopen = [{ extensions = [\"md\"], command = \"vim {file}\" }]\n\
             [hints]\npatterns = [{ name = \"ticket\", regex = \"T-[0-9]+\" }]\n",
    );
    // The labels of a profile and of a layout only show with one to edit.
    let dir = SnippetDir::new("labels");
    dir.write("profiles/work.toml", "");
    dir.write("layouts/work.toml", "[[tab]]\n[tab.pane]\n");
    let lists = model_in(&dir.0, "");
    for section in [SettingsSection::Profiles, SettingsSection::Layouts] {
        assert!(lists.box_texts(section).len() > model("").box_texts(section).len());
    }
    // The last two models only add texts to the first one.
    let mut searched = BTreeSet::new();
    for model in [model(""), full, lists] {
        for section in SettingsSection::ALL {
            for msg in model.box_texts(section) {
                let text = french(msg);
                if !searched.insert((format!("{section:?}"), text.clone())) {
                    continue;
                }
                let mut view = view_searching(section, &text);
                let parts = highlighted(&drawn(&ctx, &mut view, &model, 4000.0));
                assert!(
                    parts.contains(&(text.clone(), text.clone())),
                    "{section:?} {text:?}: {parts:?}"
                );
            }
        }
    }
}

#[test]
fn the_names_the_user_gave_are_highlighted_in_their_lists() {
    let dir = SnippetDir::new("entries");
    dir.write("profiles/production.toml", "");
    dir.write("profiles/work.toml", "");
    dir.write("layouts/production.toml", "[[tab]]\n[tab.pane]\n");
    let lists = model_in(&dir.0, "");
    let triggers = triggers_model("[[trigger]]\nname = \"Production down\"\npattern = \"ko\"\n");
    dir.write("global/production.toml", "command = \"ls\"\n");
    let snippets = snippets_model("", &dir, None);
    let ctx = marking_context();
    for (section, model) in [
        (SettingsSection::Profiles, &lists),
        (SettingsSection::Layouts, &lists),
        (SettingsSection::Triggers, &triggers),
        (SettingsSection::Snippets, &snippets),
    ] {
        let mut view = view_searching(section, "PRODUCTION");
        let parts = highlighted(&drawn(&ctx, &mut view, model, 1600.0));
        assert_eq!(parts.len(), 1, "{section:?}: {parts:?}");
        assert_eq!(search::fold(&parts[0].0), "production");
    }
}

#[test]
fn the_theme_editor_scrolls_to_the_color_found() {
    let name = french(Msg::Settings(SettingsMsg::ThemeColor(
        ColorKey::SelectionForeground,
    )));
    let mut view = view_searching(SettingsSection::Theme, &name);
    let output = drawn(&context(), &mut view, &model(""), LOW);
    let row = last_rect_of(&drawn_texts(&output), &name);
    assert!(view.scroll > 0.0);
    assert!(row.top() > 0.0 && row.bottom() < LOW, "{row:?}");
}

/// A global location with `docker / compose / up` and a project with `ship`.
fn two_locations(name: &str) -> (SnippetDir, SettingsModel) {
    let dir = SnippetDir::new(name);
    dir.write("global/docker/compose/up.toml", "command = \"ls\"\n");
    dir.write("global/git/log.toml", "command = \"git log\"\n");
    dir.write(
        "app/.graphene/snippets/ship.toml",
        "command = \"deploy up\"\n",
    );
    let folders = format!("[snippets]\nfolders = [{:?}]\n", dir.0.join("app"));
    let model = snippets_model(&folders, &dir, None);
    assert_eq!(model.snippet_roots().len(), 2);
    (dir, model)
}

/// Draws the snippets section of `view` searching `text`; returns the texts of the
/// page.
fn search_snippets(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    text: &str,
) -> Vec<(String, Rect)> {
    view.section = SettingsSection::Snippets;
    view.search = text.into();
    let mut texts = drawn_texts(&drawn(ctx, view, model, 1600.0));
    texts.retain(|(_, rect)| rect.left() > SIDEBAR_WIDTH);
    texts
}

#[test]
fn a_search_opens_the_folders_of_the_snippets_it_finds_until_it_changes() {
    let (dir, model) = two_locations("found-folders");
    let folders = ["docker", "docker/compose", "git"].map(|f| dir.0.join("global").join(f));
    let closed = BTreeSet::from(folders.clone());
    let mut view = View::default();
    view.snippets.closed = closed.clone();
    view.snippets.search = "zzz".into();
    let ctx = context();
    search_snippets(&ctx, &mut view, &model, "");
    // The command of `ship` holds the text too, but it is not searched.
    search_snippets(&ctx, &mut view, &model, "up");
    assert_eq!(view.snippets.closed, BTreeSet::from([folders[2].clone()]));
    assert_eq!(view.snippets.search, "");
    // What the user opens meanwhile stays open.
    view.snippets.toggle(&folders[2]);
    search_snippets(&ctx, &mut view, &model, "");
    assert_eq!(
        view.snippets.closed,
        BTreeSet::from([folders[0].clone(), folders[1].clone()])
    );
    assert_eq!(view.snippets.search, "zzz");
}

#[test]
fn a_search_shows_the_location_holding_the_snippet_found_then_gives_back_the_other() {
    let (_dir, model) = two_locations("found-location");
    let ctx = context();
    let mut view = View::default();
    let texts = search_snippets(&ctx, &mut view, &model, "");
    assert_eq!(count(&texts, "ship"), 0);
    let texts = search_snippets(&ctx, &mut view, &model, "ship");
    assert_eq!(count(&texts, "ship"), 1);
    // Found in the location of the user again.
    search_snippets(&ctx, &mut view, &model, "log");
    assert_eq!(
        view.snippets.selected.as_ref(),
        Some(&model.snippet_roots()[0].dir)
    );
    search_snippets(&ctx, &mut view, &model, "ship");
    view.select_section(SettingsSection::Font);
    assert_eq!(view.snippets.selected, None);
}

#[test]
fn a_search_leaves_a_snippet_being_typed_in_its_location() {
    let (_dir, model) = two_locations("found-typing");
    let ctx = context();
    let mut view = View::default();
    view.snippets
        .start_snippet(model.snippet_roots()[0].tree.path.clone());
    search_snippets(&ctx, &mut view, &model, "ship");
    assert_eq!(view.snippets.selected, None);
    assert!(view.snippets.draft.is_some());
    // Once the form is closed, the snippet found shows.
    view.snippets.escape();
    let texts = search_snippets(&ctx, &mut view, &model, "ship");
    assert_eq!(count(&texts, "ship"), 1);
}

#[test]
fn a_search_leaves_the_current_folder_and_gives_it_back() {
    let dir = SnippetDir::new("found-current");
    dir.write("global/ship.toml", "command = \"ls\"\n");
    dir.write("plain/x", "");
    let model = snippets_model("", &dir, Some(dir.0.join("plain")));
    let ctx = context();
    let mut view = View::default();
    view.snippets.follow_current = true;
    let texts = search_snippets(&ctx, &mut view, &model, "ship");
    assert_eq!(count(&texts, "ship"), 1);
    assert!(!view.snippets.follow_current);
    search_snippets(&ctx, &mut view, &model, "");
    assert!(view.snippets.follow_current);
    // Kept when the section is left, as the location shown is.
    view.select_section(SettingsSection::Font);
    assert!(view.snippets.follow_current);
}

#[test]
fn the_pane_directories_are_left_aside_while_an_input_is_pending() {
    let dir = SnippetDir::new("frozen");
    // A category without snippets has one button of each kind.
    dir.write("global/docker/readme", "");
    let model = snippets_model("", &dir, None);
    let docker = model.snippet_roots()[0].tree.folders[0].path.clone();
    let mut view = View::default();
    assert!(!view.follows_pane_dirs(), "another section");
    view.section = SettingsSection::Snippets;
    assert!(view.follows_pane_dirs());

    view.snippets.start_snippet(docker);
    assert!(!view.follows_pane_dirs(), "form");
    view.escape();
    // A name being typed and a deletion waiting for its confirmation.
    for button in [SettingsMsg::SnippetsSubcategory, SettingsMsg::Delete] {
        let ctx = context();
        let text = fr(Msg::Settings(button.clone()));
        click_in_snippets(&ctx, &mut view, &model, Lang::Fr, &text);
        assert!(!view.follows_pane_dirs(), "{button:?}");
        view.escape();
        assert!(view.follows_pane_dirs(), "{button:?}");
    }

    dir.write("global/git/readme", "");
    let model = snippets_model("", &dir, None);
    let root = &model.snippet_roots()[0];
    view.snippets
        .start_moving(root, &root.tree.folders[0].path.clone());
    assert!(!view.follows_pane_dirs(), "move");
}

#[test]
fn the_page_scrolls_to_a_snippet_once_its_folder_is_unfolded() {
    let dir = SnippetDir::new("found-scroll");
    for index in 0..20 {
        dir.write(&format!("global/a/s{index:02}.toml"), "command = \"ls\"\n");
    }
    dir.write("global/z/target.toml", "command = \"ls\"\n");
    let model = snippets_model("", &dir, None);
    let ctx = context();
    let mut view = View::default();
    view.snippets.closed.insert(dir.0.join("global/z"));
    view.section = SettingsSection::Snippets;
    let mut time = 1.0;
    let mut draw = |view: &mut View| {
        time += 0.02;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, LOW))),
            time: Some(time),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        output
    };
    // Drawn folded first, so that it unfolds.
    for _ in 0..3 {
        draw(&mut view);
    }
    view.search = "target".into();
    draw(&mut view);
    assert_eq!(view.scrolled_to, None, "still unfolding");
    for _ in 0..30 {
        draw(&mut view);
    }
    assert!(view.scrolled_to.is_some());
    let row = last_rect_of(&drawn_texts(&draw(&mut view)), "target");
    assert!(row.top() > 0.0 && row.bottom() < LOW, "{row:?}");
}

/// Height of a window too low for the window section.
const LOW: f32 = 300.0;

#[test]
fn the_page_scrolls_to_the_first_match_once_per_search() {
    let model = model("");
    let ctx = context();
    let mut view = view_searching(SettingsSection::Window, "window.on_close");
    let output = drawn(&ctx, &mut view, &model, LOW);
    let label = french(Msg::Settings(SettingsMsg::Field(Field::OnClose)));
    let shown = |output: &egui::FullOutput| {
        // egui does not draw the texts out of the page.
        drawn_texts(output)
            .iter()
            .any(|(text, rect)| *text == label && rect.top() > 0.0 && rect.bottom() < LOW)
    };
    assert!(view.scroll > 0.0);
    assert!(shown(&output));
    // The user scrolls away: the page stays there.
    view.restore_scroll = Some(0.0);
    let output = drawn(&ctx, &mut view, &model, LOW);
    assert_eq!(view.scroll, 0.0);
    assert!(!shown(&output));
    // Until the search changes.
    view.search = label.clone();
    assert!(shown(&drawn(&ctx, &mut view, &model, LOW)));
}

#[test]
fn a_match_already_shown_does_not_move_the_page() {
    let model = model("");
    let mut view = view_searching(SettingsSection::Window, "window.startup_mode");
    drawn(&context(), &mut view, &model, 800.0);
    assert_eq!(view.scroll, 0.0);
}

#[test]
fn a_section_clicked_during_a_search_scrolls_to_its_first_match() {
    // Far down the window section, but not at its end.
    for (path, field) in [
        ("window.progress", Field::WindowProgress),
        ("effects.window_scope", Field::EffectsWindowScope),
    ] {
        clicking_the_window_section_shows(path, field);
    }
}

/// Searches `path` from the effects section, clicks the window section in the sidebar
/// and checks that the label of `field` is shown.
fn clicking_the_window_section_shows(path: &str, field: Field) {
    let model = model("");
    let ctx = context();
    let mut view = view_searching(SettingsSection::Effects, path);
    let output = drawn(&ctx, &mut view, &model, LOW);
    let row = rect_of(
        &drawn_texts(&output),
        &french(Msg::Settings(SettingsMsg::Section(SettingsSection::Window))),
    );
    let button = |pressed| egui::Event::PointerButton {
        pos: row.center(),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for events in [
        vec![egui::Event::PointerMoved(row.center()), button(true)],
        vec![button(false)],
    ] {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, LOW))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
    }
    assert_eq!(view.section, SettingsSection::Window);
    let output = drawn(&ctx, &mut view, &model, LOW);
    let label = last_rect_of(
        &drawn_texts(&output),
        &french(Msg::Settings(SettingsMsg::Field(field))),
    );
    assert!(view.scroll > 0.0);
    assert!(
        label.top() > 0.0 && label.bottom() < LOW,
        "{path} {label:?}"
    );
}

#[test]
fn a_click_on_a_folder_header_remembers_whether_it_is_closed() {
    let dir = SnippetDir::new("toggle");
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    let model = snippets_model("", &dir, None);
    let folder = model.snippet_roots()[0].tree.folders[0].path.clone();
    let mut view = View {
        section: SettingsSection::Snippets,
        ..View::default()
    };
    let ctx = context();
    let mut click = || {
        frame(&ctx, &mut view, &model, vec![]);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        let pos = rect_of(&drawn_texts(&output), "docker").center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut view,
            &model,
            vec![egui::Event::PointerMoved(pos)],
        );
        frame(&ctx, &mut view, &model, vec![button(true)]);
        frame(&ctx, &mut view, &model, vec![button(false)]);
        view.snippets.closed.contains(&folder)
    };
    assert!(click());
    assert!(!click());
}

#[test]
fn entering_another_section_drops_the_pending_snippet_form() {
    let mut view = View::default();
    view.show_section(SettingsSection::Snippets);
    view.snippets.draft = Some(super::super::snippets::Draft::default());
    assert!(view.escape());
    assert!(view.snippets.draft.is_none());
    view.snippets.draft = Some(super::super::snippets::Draft::default());
    view.show_section(SettingsSection::Font);
    assert!(view.snippets.draft.is_none());
    assert!(!view.escape());
}

const SHIP_FILE: &str =
    "[[snippets]]\nname = \"Ship\"\ncommand = \"deploy {{env}}\"\ndescription = \"Ships it\"\n";

#[test]
fn a_snippet_shows_its_name_and_its_command_with_its_buttons_on_the_right_of_its_row() {
    let dir = SnippetDir::new("rows");
    dir.write("global/ship.toml", SHIP_FILE);
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    let model = snippets_model("", &dir, Some(dir.0.join("global")));
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    let none = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNoCategory)));
    let name = rect_of(&texts, "Ship");
    let command = rect_of(&texts, "deploy {{env}}");
    let edit = last_rect_of(&texts, &fr(Msg::Settings(SettingsMsg::Edit)));
    // Under the header of the snippets that are in no category, in its body; the
    // command under the name.
    assert!(none.bottom() <= name.top(), "{none:?} vs {name:?}");
    assert!(name.left() >= none.left() - 0.5, "{none:?} vs {name:?}");
    assert!(name.bottom() <= command.top() + 1.0);
    assert!(name.right() < edit.left(), "{name:?} vs {edit:?}");
    assert!((name.top() - edit.top()).abs() < 12.0);
    // The buttons of two snippets of different depth end in the same column.
    let rights: Vec<f32> = texts
        .iter()
        .filter(|(text, _)| *text == fr(Msg::Settings(SettingsMsg::Edit)))
        .map(|(_, rect)| rect.right())
        .collect();
    assert_eq!(rights.len(), 2);
    assert!((rights[0] - rights[1]).abs() < 1.0, "{rights:?}");
}

#[test]
fn a_category_has_its_buttons_and_the_one_that_cannot_move_has_no_move_button() {
    let dir = SnippetDir::new("category-buttons");
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    // One category, the root as its parent: it has nowhere to go.
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsMove))),
        0
    );
    for msg in [
        Msg::Settings(SettingsMsg::SnippetsSubcategory),
        Msg::Settings(SettingsMsg::Rename),
    ] {
        assert_eq!(count(&texts, &fr(msg.clone())), 1, "{msg:?}");
    }
    // Delete: the category and its snippet.
    assert_eq!(count(&texts, &fr(Msg::Settings(SettingsMsg::Delete))), 2);

    dir.write("global/git/log.toml", "command = \"git log\"\n");
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsMove))),
        2
    );
}

#[test]
fn moving_a_category_asks_where_with_its_buttons_under_the_category_buttons() {
    let dir = SnippetDir::new("moving");
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    dir.write("global/git/log.toml", "command = \"git log\"\n");
    let model = snippets_model("", &dir, None);
    let mut view = View::default();
    let docker = dir.0.join("global/docker");
    view.snippets
        .start_moving(&model.snippet_roots()[0], &docker);
    let (texts, width) = snippets_texts(&mut view, &model, Lang::Fr);
    // The picked destination is the other category, shown in the selector.
    assert_eq!(count(&texts, &fr(Msg::Settings(SettingsMsg::Confirm))), 1);
    // The label of the move row is the "Move" at the left, the buttons are further.
    let ask = texts
        .iter()
        .filter(|(text, rect)| {
            *text == fr(Msg::Settings(SettingsMsg::SnippetsMove)) && rect.left() < 300.0
        })
        .map(|(_, rect)| *rect)
        .next()
        .unwrap();
    let picked = texts
        .iter()
        .filter(|(text, _)| text == "git")
        .map(|(_, rect)| *rect)
        .find(|rect| (rect.center().y - ask.center().y).abs() < 6.0);
    assert!(picked.is_some(), "{texts:?}");
    let rename = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::Rename)));
    assert!(rename.bottom() <= ask.top());
    for (text, rect) in &texts {
        assert!(rect.right() <= width, "{text:?}: {rect:?}");
    }
}

#[test]
fn the_search_keeps_the_matching_snippets_in_open_categories() {
    let dir = SnippetDir::new("search");
    dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
    dir.write("global/git/log.toml", "command = \"git log\"\n");
    dir.write("global/top.toml", "command = \"ls\"\ntags = [\"Files\"]\n");
    let model = snippets_model("", &dir, None);
    let shown = |search: &str, closed: bool| {
        let mut view = View::default();
        view.snippets.search = search.into();
        if closed {
            view.snippets.closed.insert(dir.0.join("global/docker"));
        }
        let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
        ["docker", "up", "git", "log", "top"].map(|name| count(&texts, name))
    };
    assert_eq!(shown("", false), [1, 1, 1, 1, 1]);
    // The category without result is hidden, the one with is open even if closed.
    assert_eq!(shown("COMPOSE", true), [1, 1, 0, 0, 0]);
    assert_eq!(shown("files", false), [0, 0, 0, 0, 1]);
    // Nothing found: the empty text.
    let mut view = View::default();
    view.snippets.search = "zzz".into();
    let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsEmpty))),
        1
    );
}

#[test]
fn a_location_without_snippet_says_so_and_still_offers_to_create_some() {
    let dir = SnippetDir::new("empty");
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsEmpty))),
        1
    );
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewCategory))),
        1
    );
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewSnippet))),
        1
    );
}

#[test]
fn each_field_of_the_snippet_form_is_explained_under_its_control() {
    let dir = SnippetDir::new("hints");
    let file = dir.write("global/deploy.toml", SHIP_FILE);
    let ctx = context();
    for lang in i18n::LANGS {
        forget(&ctx);
        let model = snippets_model("", &dir, Some(dir.0.join("global")));
        let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
        let mut view = View::default();
        view.snippets.draft = Some(super::super::snippets::Draft::of(
            file.clone(),
            dir.0.join("global"),
            &snippet,
        ));
        open_advanced(&ctx, &mut view, &model, lang);
        let (texts, _) = snippets_texts_in(&ctx, &mut view, &model, lang);
        let text = |msg: Msg| i18n::text(lang, &msg).into_string();
        let mut above = f32::MIN;
        for (label, hint) in [
            (SnippetLabel::Name, SnippetHint::Name),
            (SnippetLabel::Command, SnippetHint::Command),
            (SnippetLabel::Description, SnippetHint::Description),
            (SnippetLabel::Params, SnippetHint::Params),
            (SnippetLabel::Tags, SnippetHint::Tags),
            (SnippetLabel::Mail, SnippetHint::Credits),
        ] {
            let label_rect = last_rect_of(
                &texts,
                &text(Msg::Settings(SettingsMsg::SnippetLabel(label))),
            );
            let hint_rect = rect_of(&texts, &text(Msg::Settings(SettingsMsg::SnippetHint(hint))));
            assert!(
                label_rect.top() <= hint_rect.top(),
                "{lang:?} {hint:?}: {label_rect:?} vs {hint_rect:?}"
            );
            assert!(hint_rect.top() > above, "{lang:?} {hint:?} out of order");
            above = hint_rect.top();
        }
    }
}

/// Clicks a `Learn more` link of the snippets section, the last one when `last`,
/// else the second, and gives back what it asks of the help panel.
fn snippets_guide_click(view: &mut View, model: &SettingsModel, last: bool) -> Edits {
    view.section = SettingsSection::Snippets;
    let ctx = context();
    frame(&ctx, view, model, vec![]);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, model);
    });
    output.textures_delta.clear();
    let more = i18n::text(Lang::Fr, &Msg::Terminal(TerminalMsg::HelpLearnMore));
    let mut links: Vec<Rect> = drawn_texts(&output)
        .into_iter()
        .filter(|(text, _)| more == *text)
        .map(|(_, rect)| rect)
        .collect();
    links.sort_by(|a, b| a.top().total_cmp(&b.top()));
    let link = if last {
        links[links.len() - 1]
    } else {
        links[1]
    };
    let pos = Pos2::new(link.right() - 8.0, link.center().y);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&ctx, view, model, vec![egui::Event::PointerMoved(pos)]);
    frame(&ctx, view, model, vec![button(true)]);
    frame(&ctx, view, model, vec![button(false)])
}

#[test]
fn the_links_of_the_snippets_section_open_the_snippet_editor_page() {
    let dir = SnippetDir::new("guide");
    let file = dir.write("global/deploy.toml", SHIP_FILE);
    let model = snippets_model("", &dir, Some(dir.0.join("global")));
    // The link under the field adding a location: the page.
    let mut view = View::default();
    view.snippets.adding = true;
    let edits = snippets_guide_click(&mut view, &model, false);
    assert_eq!(edits.guide, Some(("snippet-editor.md", "snippet-editor")));
    assert_eq!(edits.help, None);
    // The link of the form: the section on the form.
    let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
    let mut view = View::default();
    view.snippets.draft = Some(super::super::snippets::Draft::of(
        file,
        dir.0.join("global"),
        &snippet,
    ));
    let edits = snippets_guide_click(&mut view, &model, true);
    assert_eq!(edits.guide, Some(("snippet-editor.md", "the-snippet-form")));
}

#[test]
fn the_path_of_the_location_is_small_and_leaves_a_gap_before_the_search() {
    let dir = SnippetDir::new("indent");
    dir.write("global/deploy.toml", SHIP_FILE);
    let model = snippets_model("", &dir, Some(dir.0.join("global")));
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    let selector = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsGlobalRoot)));
    let path = rect_of(&texts, "~/global");
    let buttons = rect_of(&texts, &fr(Msg::Settings(SettingsMsg::SnippetsNewCategory)));
    assert!(selector.bottom() <= path.top(), "{selector:?} vs {path:?}");
    assert!(
        buttons.top() - path.bottom() >= 8.0,
        "{path:?} vs {buttons:?}"
    );
}

#[test]
fn the_ssh_section_lists_its_hosts_between_the_mode_and_the_new_host() {
    let toml = "[ssh.hosts]\n\"deploy@prod\" = \"off\"\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::Ssh, toml);
    let french = |msg: Msg| i18n::text(Lang::Fr, &msg).into_string();
    let mode = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::Field(Field::SshIntegration))),
    );
    let host = rect_of(&texts, "deploy@prod");
    let add = rect_of(&texts, &french(Msg::Settings(SettingsMsg::SshHostAdd)));
    assert!(mode.bottom() < host.top(), "{mode:?} vs {host:?}");
    assert!(host.bottom() < add.top(), "{host:?} vs {add:?}");
    assert_eq!(
        count(&texts, &french(Msg::Settings(SettingsMsg::SshHostsEmpty))),
        0
    );

    let (texts, _) = section_texts(View::default(), SettingsSection::Ssh, "");
    assert_eq!(
        count(&texts, &french(Msg::Settings(SettingsMsg::SshHostsEmpty))),
        1
    );
}

#[test]
fn the_profiles_section_shows_the_default_profile_and_none() {
    let (texts, _) = section_texts(View::default(), SettingsSection::Profiles, "");
    let french = |msg: Msg| i18n::text(Lang::Fr, &msg).into_string();
    let label = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::Field(Field::DefaultProfile))),
    );
    let none = rect_of(&texts, &french(Msg::Settings(SettingsMsg::NoProfile)));
    assert!(label.left() < none.left(), "{label:?} vs {none:?}");
}

#[test]
fn the_new_ssh_host_field_is_titled_and_shows_its_placeholder() {
    use crate::config::SshMode;
    use crate::i18n::ChoiceMsg;

    let french = |msg: Msg| i18n::text(Lang::Fr, &msg).into_string();
    for toml in ["", "[ssh.hosts]\n\"a@b\" = \"off\"\n"] {
        let mut view = View {
            section: SettingsSection::Ssh,
            ..View::default()
        };
        let model = model(toml);
        let ctx = context();
        let mut texts = Vec::new();
        // A grid settles its columns from the frame before.
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                view.show(ui, Lang::Fr, &model);
            });
            output.textures_delta.clear();
            texts = drawn_texts(&output);
        }
        let title = rect_of(&texts, &french(Msg::Settings(SettingsMsg::SshHostNew)));
        let placeholder = rect_of(
            &texts,
            &french(Msg::Settings(SettingsMsg::SshHostPlaceholder)),
        );
        let add = rect_of(&texts, &french(Msg::Settings(SettingsMsg::SshHostAdd)));
        assert!(
            title.bottom() <= placeholder.top(),
            "{title:?} {placeholder:?}"
        );
        // Cut short, the placeholder would be a few points wide.
        assert!(placeholder.width() > 100.0, "{placeholder:?}");
        assert!(add.left() > placeholder.left() + FIELD_WIDTH, "{add:?}");
        // The mode of a listed host is above the one of the new host.
        let lists: Vec<f32> = texts
            .iter()
            .filter(|(text, rect)| {
                [SshMode::Off, SshMode::Cache].into_iter().any(|mode| {
                    *text == french(Msg::Settings(SettingsMsg::Choice(ChoiceMsg::SshMode(mode))))
                }) && rect.top() > title.top() - 40.0
            })
            .map(|(_, rect)| rect.left())
            .collect();
        assert_eq!(
            lists.len(),
            if toml.is_empty() { 1 } else { 2 },
            "{lists:?}"
        );
        assert!(
            lists.iter().all(|x| (x - lists[0]).abs() < 1.0),
            "{lists:?}"
        );
    }
}

#[test]
fn the_layouts_and_profiles_are_listed_under_the_actions() {
    let model = model_with_keybindings("[keybindings]\n\"F9\" = \"new_tab_profile:work\"\n");
    let (group, rows) = shortcuts::grouped(model.binding_rows())
        .pop()
        .expect("a last group");
    assert_eq!(group, Group::Launches);
    let launches: Vec<Binding> = rows.into_iter().map(|(binding, _)| binding).collect();
    assert_eq!(
        launches,
        [
            Binding::from_id("save_layout").expect("id"),
            Binding::from_id("new_tab_profile:work").expect("id"),
        ]
    );
}

const TRIGGERS: &str = concat!(
    "[[trigger]]\npreset = \"errors\"\n",
    "[[trigger]]\nname = \"Deploy\"\npattern = \"deployed\"\n",
    "highlight = \"line\"\ncolor = \"green\"\nnotify = true\nbookmark = true\n",
    "[[trigger]]\nname = \"Idle\"\npattern = \"idle\"\nenabled = false\n",
);

/// The model of a `triggers.toml` holding `text`.
fn triggers_model(text: &str) -> SettingsModel {
    let (triggers, errors) = crate::config::parse_triggers(text);
    let config = Config {
        triggers,
        ..Config::default()
    };
    SettingsModel::new(
        &config,
        &LoadErrors {
            config: errors,
            theme: Vec::new(),
            ..Default::default()
        },
        None,
        Appearance::DARK,
    )
}

fn triggers_texts(mut view: View, model: &SettingsModel) -> Vec<(String, Rect)> {
    view.section = SettingsSection::Triggers;
    let ctx = context();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, model);
    });
    output.textures_delta.clear();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, model);
    });
    output.textures_delta.clear();
    in_section(&drawn_texts(&output))
}

#[test]
fn the_triggers_section_lists_the_built_in_ones_then_those_of_the_user() {
    let model = triggers_model(TRIGGERS);
    assert!(model.preset_on(TriggerPreset::Errors));
    assert!(!model.preset_on(TriggerPreset::Password));
    let texts = triggers_texts(View::default(), &model);

    let errors = rect_of(&texts, &TriggerPreset::Errors.name(Lang::Fr));
    let description = rect_of(&texts, "Surligne en rouge les lignes d’erreur.");
    assert!(description.top() >= errors.bottom(), "{texts:?}");
    let mut last = errors.top();
    for preset in &TriggerPreset::ALL[1..] {
        let rect = rect_of(&texts, &preset.name(Lang::Fr));
        assert!(rect.top() > last);
        last = rect.top();
    }
    let deploy = rect_of(&texts, "Deploy");
    assert!(deploy.top() > last, "{texts:?}");
    let delete = rect_of(&texts, "Supprimer");
    assert!(delete.left() > deploy.right(), "{texts:?}");
    assert!((delete.center().y - deploy.center().y).abs() <= 2.0);
    assert_eq!(count(&texts, "Supprimer"), 2, "no button on a built-in one");
    let actions = rect_of(
        &texts,
        "Surligne la ligne (vert) \u{b7} Notifie \u{b7} Pose un signet sur le bloc",
    );
    assert!(actions.top() >= deploy.bottom());
    assert_eq!(count(&texts, "Ne fait rien"), 1);
}

#[test]
fn deleting_a_trigger_is_confirmed_and_escape_cancels() {
    let model = triggers_model(TRIGGERS);
    let mut view = View::default();
    view.triggers.deleting = Some(1);
    let texts = triggers_texts(view, &model);
    assert_eq!(count(&texts, "Annuler"), 1, "{texts:?}");
    let mut view = View::default();
    view.triggers.deleting = Some(1);
    assert!(view.escape());
    assert!(!view.escape());
}

#[test]
fn a_broken_triggers_file_locks_its_section_only() {
    let model = triggers_model("[[trigger]\n");
    assert!(model.triggers_locked().is_some());
    assert!(model.locked().is_none());
    assert!(model.shortcuts_locked().is_none());
    let texts = triggers_texts(View::default(), &model);
    assert!(
        texts.iter().any(|(text, _)| text.contains("triggers.toml")),
        "{texts:?}"
    );
}

#[test]
fn the_errors_of_the_triggers_file_show_in_their_section() {
    let model = triggers_model("[[trigger]]\nname = \"x\"\n");
    assert_eq!(model.section_errors(SettingsSection::Triggers).len(), 1);
    assert!(model.other_errors().is_empty());
    assert!(model.triggers_locked().is_none());
}

/// The view and the changes made by a click on `wanted`, drawn in the triggers
/// section.
fn click_trigger(mut view: View, model: &SettingsModel, wanted: &str) -> (View, Vec<TriggerOp>) {
    view.section = SettingsSection::Triggers;
    let ctx = context();
    let mut frame = |events: Vec<egui::Event>| {
        let mut ops = Vec::new();
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ops.extend(view.show(ui, Lang::Fr, model).trigger_ops);
        });
        output.textures_delta.clear();
        (output, ops)
    };
    // A grid places its cells from the second frame.
    frame(Vec::new());
    let (output, _) = frame(Vec::new());
    let pos = rect_of(&in_section(&drawn_texts(&output)), wanted).center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(vec![egui::Event::PointerMoved(pos), button(true)]);
    let ops = frame(vec![button(false)]).1;
    (view, ops)
}

fn click_trigger_text(model: &SettingsModel, wanted: &str) -> Vec<TriggerOp> {
    click_trigger(View::default(), model, wanted).1
}

#[test]
fn the_switches_of_the_triggers_section_write_their_file() {
    let model = triggers_model(TRIGGERS);
    let name = |preset: TriggerPreset| preset.name(Lang::Fr);
    assert_eq!(
        click_trigger_text(&model, &name(TriggerPreset::Errors)),
        [TriggerOp::DisablePreset(TriggerPreset::Errors)]
    );
    assert_eq!(
        click_trigger_text(&model, &name(TriggerPreset::Password)),
        [TriggerOp::EnablePreset(TriggerPreset::Password)]
    );
    assert_eq!(
        click_trigger_text(&model, "Idle"),
        [TriggerOp::SetEnabled {
            index: 2,
            enabled: true
        }]
    );
}

fn editor_view(editor: TriggerEditor) -> View {
    let mut view = View {
        section: SettingsSection::Triggers,
        ..View::default()
    };
    view.triggers.editor = Some(editor);
    view
}

/// What a pane whose last command printed `output` answers for `pattern`.
fn preview_of(output: &str, pattern: &str) -> Preview {
    let mut session = crate::timeline::testing::Session::new(100);
    session.command("make", &[output], 0);
    let query = TriggerQuery {
        pattern: pattern.to_owned(),
        ..TriggerQuery::default()
    };
    query.search(&FairMutex::new(session.term), &Mutex::new(session.timeline))
}

#[test]
fn the_buttons_of_the_triggers_section_open_the_editor() {
    let model = triggers_model(TRIGGERS);
    let target = |wanted: &str| {
        let view = click_trigger(View::default(), &model, wanted).0;
        view.triggers.editor.map(|editor| editor.target)
    };
    assert_eq!(target("Ajouter un trigger"), Some(Target::New));
    assert_eq!(
        target("Personnaliser"),
        Some(Target::Customize(TriggerPreset::Errors))
    );
    assert_eq!(
        target("Modifier"),
        Some(Target::Replace(Box::new(model.triggers()[1].clone())))
    );
}

#[test]
fn the_editor_shows_its_fields_actions_and_preview_in_order() {
    let mut editor = TriggerEditor::edit(&triggers_model(TRIGGERS).triggers()[1]);
    editor.pattern = "deployed".to_owned();
    let mut view = editor_view(editor);
    assert!(view.take_trigger_query().is_some());
    view.show_trigger_preview(preview_of("app deployed", "deployed"));
    let texts = triggers_texts(view, &triggers_model(TRIGGERS));

    let name = rect_of(&texts, "Nom");
    let pattern = rect_of(&texts, "Motif");
    let regex = rect_of(&texts, "Regex");
    let case = rect_of(&texts, "Casse");
    assert!(pattern.top() > name.bottom(), "{texts:?}");
    assert!(regex.top() > pattern.bottom() && regex.left() > pattern.right());
    assert!(case.left() > regex.right());
    let highlight = rect_of(&texts, "Surligner");
    let line = rect_of(&texts, "Ligne");
    assert!(line.top() > highlight.bottom() - 1.0, "{texts:?}");
    let green = rect_of(&texts, "Vert");
    assert!(green.left() > line.right());
    let save = rect_of(&texts, "Enregistrer");
    assert!(save.top() > rect_of(&texts, "Poser un signet").bottom());
    let count = rect_of(&texts, "1 correspondance dans les blocs récents");
    assert!(count.top() > save.bottom());
    assert!(rect_of(&texts, "app deployed").top() > count.bottom());
}

#[test]
fn a_long_pattern_fits_in_its_field() {
    let pattern = "a long pattern ".repeat(4);
    let editor = TriggerEditor::new(pattern.clone());
    let texts = triggers_texts(editor_view(editor), &triggers_model(""));
    let width = rect_of(&texts, &pattern).width();
    assert!(width > FIELD_WIDTH, "{width}");
}

#[test]
fn pasted_line_breaks_leave_the_pattern() {
    let editor = TriggerEditor::new("one\r\ntwo".to_owned());
    let texts = triggers_texts(editor_view(editor), &triggers_model(""));
    assert_eq!(count(&texts, "onetwo"), 1, "{texts:?}");
}

#[test]
fn highlight_choices_hide_while_off_and_errors_show() {
    let mut editor = TriggerEditor::new("(".to_owned());
    editor.regex = true;
    editor.show_preview(Preview::default());
    let texts = triggers_texts(editor_view(editor), &triggers_model(""));
    assert_eq!(count(&texts, "Ligne"), 0, "{texts:?}");
    assert_eq!(count(&texts, "Expression régulière invalide"), 1);
    assert_eq!(count(&texts, "Aucune sortie à prévisualiser"), 1);
}

#[test]
fn saving_writes_the_trigger_and_cancel_or_escape_close_the_editor() {
    let model = triggers_model("");
    let mut editor = TriggerEditor::new("deployed".to_owned());
    editor.name = "Deploy".to_owned();
    let (view, ops) = click_trigger(editor_view(editor), &model, "Enregistrer");
    assert!(matches!(&ops[..], [TriggerOp::Add(t)] if t.name == "Deploy"));
    assert!(view.triggers.editor.is_none());

    let editor = TriggerEditor::new(String::new());
    let (view, ops) = click_trigger(editor_view(editor), &model, "Enregistrer");
    assert!(ops.is_empty() && view.triggers.editor.is_some(), "disabled");
    let (view, ops) = click_trigger(view, &model, "Annuler");
    assert!(ops.is_empty() && view.triggers.editor.is_none());

    let mut view = editor_view(TriggerEditor::new(String::new()));
    view.reset_inputs();
    assert!(view.triggers.editor.is_some(), "kept across a reload");
    assert!(view.escape());
    assert!(view.triggers.editor.is_none() && !view.escape());
}

#[test]
fn a_trigger_from_a_selection_opens_the_editor_prefilled_and_literal() {
    let model = triggers_model("");
    let mut view = View::default();
    assert!(view.show_section(SettingsSection::Triggers).is_none());
    view.new_trigger("error (1)".to_owned());
    let editor = view.triggers.editor.as_ref().unwrap();
    assert_eq!(editor.name, "");
    assert_eq!(editor.pattern, "error (1)");
    assert!(!editor.regex);
    let texts = triggers_texts(view, &model);
    assert!(texts.iter().any(|(text, _)| text.contains("error (1)")));
}

#[test]
fn the_guide_link_of_the_triggers_section_points_to_a_heading() {
    let page = include_str!("../../../docs/en/triggers.md");
    assert!(crate::help::guide::with_anchors(page).contains("the-triggers-file"));
}

const PROVIDERS: &str = "[ai.providers.cli]\ntype = \"claude-code\"\n\
        [ai.providers.web]\ntype = \"anthropic\"\nmodel = \"m\"\n";

fn assistant_text(text: AiText) -> String {
    french(Msg::Settings(SettingsMsg::AiSettings(text)))
}

#[test]
fn the_assistant_section_lists_the_providers_above_the_form_of_one() {
    let (texts, width) = section_texts(View::default(), SettingsSection::Assistant, PROVIDERS);
    let texts = in_section(&texts);
    let enabled = rect_of(
        &texts,
        &french(Msg::Settings(SettingsMsg::Field(Field::AiEnabled))),
    );
    let listed = rect_of(&texts, "web");
    let kind = rect_of(&texts, &assistant_text(AiText::Type));
    let save = rect_of(&texts, &assistant_text(AiText::Save));
    assert!(enabled.bottom() <= listed.top() && listed.bottom() <= kind.top());
    assert!(kind.bottom() <= save.top() && save.right() <= width);
    // The first provider is open: a command, without the keys of an API.
    assert_eq!(count(&texts, &assistant_text(AiText::Command)), 1);
    assert_eq!(count(&texts, &assistant_text(AiText::Key)), 0);
    for shown in [AiText::Test, AiText::Delete, AiText::NewProvider] {
        assert_eq!(count(&texts, &assistant_text(shown)), 1, "{shown:?}");
    }
    assert_eq!(count(&texts, &assistant_text(AiText::NoProviders)), 0);
}

#[test]
fn an_api_provider_has_its_address_and_key_fields() {
    let toml = format!("[ai]\nprovider = \"web\"\n{PROVIDERS}");
    let (texts, _) = section_texts(View::default(), SettingsSection::Assistant, &toml);
    let texts = in_section(&texts);
    for shown in [
        AiText::Address,
        AiText::KeyVariable,
        AiText::Auth,
        AiText::Headers,
        AiText::HeaderAdd,
        AiText::Key,
        AiText::KeyRemove,
        AiText::KeyPlaceholder,
    ] {
        assert_eq!(count(&texts, &assistant_text(shown)), 1, "{shown:?}");
    }
    assert_eq!(count(&texts, &assistant_text(AiText::Command)), 0);
    // The usual header of the format is chosen, without being written.
    assert_eq!(count(&texts, "x-api-key"), 1);
}

#[test]
fn a_secret_header_is_drawn_without_any_value() {
    let toml = "[ai.providers.web]\ntype = \"openai\"\nmodel = \"m\"\n\
                    secret_headers = [\"x-team\"]\n";
    let (texts, _) = section_texts(View::default(), SettingsSection::Assistant, toml);
    let texts = in_section(&texts);
    for shown in [AiText::HeaderSecret, AiText::HeaderStored] {
        assert_eq!(count(&texts, &assistant_text(shown)), 1, "{shown:?}");
    }
    assert_eq!(count(&texts, "x-team"), 1);
    let name = rect_of(&texts, "x-team");
    let secret = rect_of(&texts, &assistant_text(AiText::HeaderSecret));
    let remove = rect_of(&texts, &assistant_text(AiText::HeaderRemove));
    assert!(name.right() < secret.left() && secret.right() < remove.left());
    assert!((name.center().y - secret.center().y).abs() < 4.0);
}

#[test]
fn the_models_are_loaded_from_an_api_and_not_from_a_command() {
    let toml = format!("[ai]\nprovider = \"web\"\n{PROVIDERS}");
    let (texts, _) = section_texts(View::default(), SettingsSection::Assistant, &toml);
    let texts = in_section(&texts);
    let load = rect_of(&texts, &assistant_text(AiText::ModelsLoad));
    let hint = |text| count(&texts, &assistant_text(text));
    assert_eq!(hint(AiText::ModelHint), 1);
    // Everything that reaches the server comes before what it is asked to list.
    let top = |text| rect_of(&texts, &assistant_text(text)).top();
    let order = [
        AiText::Address,
        AiText::Key,
        AiText::KeyVariable,
        AiText::Auth,
        AiText::Headers,
        AiText::Model,
        AiText::Preview,
    ];
    assert!(order.windows(2).all(|pair| top(pair[0]) < top(pair[1])));
    assert!(load.top() > rect_of(&texts, &assistant_text(AiText::HeaderAdd)).bottom());

    let (texts, _) = section_texts(View::default(), SettingsSection::Assistant, PROVIDERS);
    let texts = in_section(&texts);
    assert_eq!(count(&texts, &assistant_text(AiText::ModelsLoad)), 0);
    assert_eq!(count(&texts, &assistant_text(AiText::ModelHint)), 0);
}

#[test]
fn without_provider_the_assistant_section_offers_to_add_one() {
    let (texts, _) = section_texts(View::default(), SettingsSection::Assistant, "");
    let texts = in_section(&texts);
    assert_eq!(count(&texts, &assistant_text(AiText::NoProviders)), 1);
    assert_eq!(count(&texts, &assistant_text(AiText::NewProvider)), 1);
    assert_eq!(count(&texts, &assistant_text(AiText::Save)), 0);
}

#[test]
fn a_click_on_test_asks_it_once_and_shows_it_running_then_its_result() {
    let model = model(PROVIDERS);
    let ctx = context();
    let mut view = View {
        section: SettingsSection::Assistant,
        ..View::default()
    };
    let run = |view: &mut View, events: Vec<egui::Event>| {
        let mut edits = Edits::default();
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            edits = view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        (edits, drawn_texts(&output))
    };
    run(&mut view, Vec::new());
    let (_, texts) = run(&mut view, Vec::new());
    let at = rect_of(&texts, &assistant_text(AiText::Test)).center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    run(&mut view, vec![egui::Event::PointerMoved(at), button(true)]);
    let (edits, _) = run(&mut view, vec![button(false)]);
    let [AssistantOp::Test { id, name, key, .. }] = edits.assistant_ops.as_slice() else {
        panic!("{:?}", edits.assistant_ops);
    };
    assert_eq!((name.as_str(), key), ("cli", &None));
    let id = *id;
    let cancel = view.test_cancel(id).unwrap();
    let (_, texts) = run(&mut view, Vec::new());
    assert_eq!(count(&texts, &assistant_text(AiText::Testing)), 1);
    // The reply of another test is not this one's.
    view.assistant_reply(Reply::Test {
        id: id + 1,
        result: Ok(()),
    });
    assert!(view.test_cancel(id).is_some());
    view.assistant_reply(Reply::Test { id, result: Ok(()) });
    let (_, texts) = run(&mut view, Vec::new());
    assert_eq!(count(&texts, &assistant_text(AiText::TestOk)), 1);
    assert!(!cancel.is_cancelled());
}

#[test]
fn a_model_chosen_in_the_loaded_list_fills_the_field() {
    let toml = format!("[ai]\nprovider = \"web\"\n{PROVIDERS}");
    let model = model(&toml);
    let ctx = context();
    let mut view = View {
        section: SettingsSection::Assistant,
        ..View::default()
    };
    let run = |view: &mut View, events: Vec<egui::Event>| {
        let mut edits = Edits::default();
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            edits = view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        (edits, drawn_texts(&output))
    };
    let click = |view: &mut View, text: &str| {
        let (_, texts) = run(view, Vec::new());
        let at = rect_of(&texts, text).center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        run(view, vec![egui::Event::PointerMoved(at), button(true)]);
        run(view, vec![button(false)]).0
    };
    run(&mut view, Vec::new());
    let edits = click(&mut view, &assistant_text(AiText::ModelsLoad));
    let [AssistantOp::Models { id, name, .. }] = edits.assistant_ops.as_slice() else {
        panic!("{:?}", edits.assistant_ops);
    };
    assert_eq!(name, "web");
    let id = *id;
    let (_, texts) = run(&mut view, Vec::new());
    assert_eq!(count(&texts, &assistant_text(AiText::ModelsLoading)), 1);
    view.assistant_reply(Reply::Models {
        id,
        result: Ok(vec!["model-a".into(), "model-b".into()]),
    });
    let (_, texts) = run(&mut view, Vec::new());
    assert!(rect_of(&texts, "model-a").bottom() <= rect_of(&texts, "model-b").top());
    // Chosen for the model: in the field, without the list.
    click(&mut view, "model-b");
    let (_, texts) = run(&mut view, Vec::new());
    assert_eq!(count(&texts, "model-b"), 1);
    assert_eq!(count(&texts, "model-a"), 0);

    // Asked from the offered models: ticking a name offers it, and the list stays.
    let load_offered = |view: &mut View| {
        let (_, texts) = run(view, Vec::new());
        let at = texts
            .iter()
            .filter(|(text, _)| *text == assistant_text(AiText::ModelsLoad))
            .map(|(_, rect)| rect.center())
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .expect("a button");
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        run(view, vec![egui::Event::PointerMoved(at), button(true)]);
        run(view, vec![button(false)]).0
    };
    let edits = load_offered(&mut view);
    let [AssistantOp::Models { id, .. }] = edits.assistant_ops.as_slice() else {
        panic!("{:?}", edits.assistant_ops);
    };
    view.assistant_reply(Reply::Models {
        id: *id,
        result: Ok(vec!["model-a".into(), "model-c".into()]),
    });
    run(&mut view, Vec::new());
    let (_, texts) = run(&mut view, Vec::new());
    let add = rect_of(&texts, &assistant_text(AiText::OfferedAdd));
    assert!(add.bottom() <= rect_of(&texts, "model-a").top());
    click(&mut view, "model-a");
    let (_, texts) = run(&mut view, Vec::new());
    assert_eq!(count(&texts, &assistant_text(AiText::OfferedImages)), 1);
    // Its line, then the list still there.
    assert_eq!(count(&texts, "model-a"), 2);
    assert_eq!(count(&texts, "model-c"), 1);

    // A list which is no longer waited for is cancelled.
    let (_, cancel) = view.start_models_for_tests();
    drop(view);
    assert!(cancel.is_cancelled());
}

#[test]
fn each_offered_model_has_its_line_with_the_images_box() {
    let toml = "[ai.providers.cli]\ntype = \"claude-code\"\n\
                    models = [{ name = \"opus\", images = true }, { name = \"sonnet\" }]\n";
    let (texts, width) = section_texts(View::default(), SettingsSection::Assistant, toml);
    let texts = in_section(&texts);
    let offered = rect_of(&texts, &assistant_text(AiText::Offered));
    let add = rect_of(&texts, &assistant_text(AiText::OfferedAdd));
    let (opus, sonnet) = (rect_of(&texts, "opus"), rect_of(&texts, "sonnet"));
    // The lines are beside their label, above the button adding one.
    assert!(offered.right() < opus.left() && opus.bottom() <= sonnet.top());
    assert!(sonnet.bottom() <= add.top());
    assert_eq!(count(&texts, &assistant_text(AiText::OfferedImages)), 2);
    assert!(texts.iter().all(|(_, rect)| rect.right() <= width));
}

#[test]
fn leaving_the_view_cancels_the_running_test() {
    let model = model(PROVIDERS);
    let ctx = context();
    let mut view = View {
        section: SettingsSection::Assistant,
        ..View::default()
    };
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let cancel = view.start_test_for_tests();
    drop(view);
    assert!(cancel.is_cancelled());
}

#[test]
fn a_keychain_without_service_proposes_the_variable() {
    let toml = "[ai.providers.web]\ntype = \"anthropic\"\nmodel = \"m\"\n";
    let model = model(toml);
    let ctx = context();
    let mut view = View {
        section: SettingsSection::Assistant,
        ..View::default()
    };
    let run = |view: &mut View| {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        drawn_texts(&output)
    };
    run(&mut view);
    view.assistant_reply(Reply::Key {
        name: "web".into(),
        result: Err(KeychainError::Unavailable),
    });
    let texts = run(&mut view);
    assert_eq!(count(&texts, &assistant_text(AiText::UseVariable)), 1);
}

#[test]
fn a_provider_is_removed_only_once_confirmed() {
    let model = model(PROVIDERS);
    let ctx = context();
    let mut view = View {
        section: SettingsSection::Assistant,
        ..View::default()
    };
    let mut run = |events: Vec<egui::Event>| {
        let mut edits = Edits::default();
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            edits = view.show(ui, Lang::Fr, &model);
        });
        output.textures_delta.clear();
        (edits, drawn_texts(&output))
    };
    let mut click = |at: Pos2| {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        run(vec![egui::Event::PointerMoved(at), button(true)]);
        let asked = run(vec![button(false)]).0.assistant_ops;
        (asked, run(Vec::new()).1)
    };
    let delete = assistant_text(AiText::Delete);
    let (_, texts) = click(Pos2::ZERO);
    let (asked, texts) = click(rect_of(&texts, &delete).center());
    assert_eq!(asked, []);
    assert_eq!(count(&texts, &assistant_text(AiText::DeleteConfirm)), 1);
    let (asked, _) = click(last_rect_of(&texts, &delete).center());
    assert_eq!(
        asked,
        [AssistantOp::Remove {
            name: "cli".into(),
            kind: crate::config::AiProviderType::ClaudeCode,
            headers: Vec::new(),
        }]
    );
}

#[test]
fn each_unknown_key_has_its_delete_button_on_its_line() {
    let model = model("colour = 1\n[font]\nweight = 3\n");
    let mut view = View {
        section: SettingsSection::Font,
        ..View::default()
    };
    let ctx = context();
    // The grid lays its rows out from the sizes of the frame before.
    frame(&ctx, &mut view, &model, vec![]);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show(ui, Lang::Fr, &model);
    });
    output.textures_delta.clear();
    let texts = in_section(&drawn_texts(&output));
    let delete = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Delete));
    let buttons: Vec<Rect> = texts
        .iter()
        .filter(|(text, _)| delete == *text)
        .map(|(_, rect)| *rect)
        .collect();
    assert_eq!(buttons.len(), 2, "{texts:?}");
    assert!((buttons[0].left() - buttons[1].left()).abs() < 1.0);
    for ((key, line), button) in [("colour", 1), ("font.weight", 3)]
        .into_iter()
        .zip(&buttons)
    {
        let entry = i18n::text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::KeyAtLine {
                key: key.to_owned(),
                line,
            }),
        )
        .after("config.toml: ");
        let entry = rect_of(&texts, &entry);
        assert!(entry.right() < button.left(), "{entry:?} vs {button:?}");
        assert!((entry.center().y - button.center().y).abs() <= 2.0);
    }

    let pos = buttons[1].center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(
        &ctx,
        &mut view,
        &model,
        vec![egui::Event::PointerMoved(pos)],
    );
    frame(&ctx, &mut view, &model, vec![button(true)]);
    let edits = frame(&ctx, &mut view, &model, vec![button(false)]);
    assert_eq!(
        edits.key_removals,
        [(
            std::path::PathBuf::from("/tmp/config.toml"),
            "font.weight".to_owned()
        )]
    );
    assert!(!edits.is_empty());
}

#[test]
fn the_shortcuts_list_shows_the_mac_symbols() {
    let model = model("").with_platform(Platform::Mac);
    let mut view = View {
        section: SettingsSection::Keyboard,
        ..View::default()
    };
    view.unfold_all(ActionGroup::ALL.map(Group::Actions));
    let ctx = context();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 4000.0))),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        view.show(ui, Lang::EnUs, &model);
    });
    output.textures_delta.clear();
    let texts = drawn_texts(&output);
    assert_eq!(count(&texts, "\u{2318}T"), 1, "{texts:?}");
    assert!(count(&texts, "Cmd+T") == 0);
}

/// `scripts/screenshots.mjs` captures the theme choices by opening the settings of a new
/// window, without looking for a translated text.
#[test]
fn a_new_view_shows_the_theme_section() {
    assert_eq!(View::default().section, SettingsSection::Theme);
}

#[test]
fn the_movements_of_the_copy_mode_are_listed_with_the_modes_only() {
    let model = model("");
    let listed: Vec<Binding> = shortcuts::grouped(model.binding_rows())
        .into_iter()
        .flat_map(|(_, rows)| rows)
        .map(|(binding, _)| binding)
        .collect();
    let left = Binding::Action(Action::CopyMove(CopyMotion::Left));
    assert!(listed.contains(&Action::CopyMode.into()));
    assert!(!listed.contains(&left));
    // Still offered to the keys of a mode.
    assert!(
        model
            .mode_targets()
            .contains(&crate::input::keybindings::Target::Binding(left))
    );
}

#[test]
fn the_snippets_of_a_location_are_listed_by_name_not_by_file() {
    let dir = SnippetDir::new("order");
    dir.write("global/a.toml", "name = \"10 last\"\ncommand = \"a\"\n");
    dir.write("global/b.toml", "name = \"2 first\"\ncommand = \"b\"\n");
    let model = snippets_model("", &dir, None);
    let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
    let first = rect_of(&texts, "2 first");
    let last = rect_of(&texts, "10 last");
    assert!(first.bottom() <= last.top(), "{first:?} vs {last:?}");
}

/// The centers of the marks of the modified settings drawn in `output`.
fn mark_centers(output: &egui::FullOutput) -> Vec<Pos2> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Circle(circle) if circle.radius == MARK_RADIUS => Some(circle.center),
            _ => None,
        })
        .collect()
}

/// A screen tall enough to draw a whole section.
fn tall() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 3000.0))
}

/// One frame of `view` on a tall screen, in French.
fn tall_frame(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    events: Vec<egui::Event>,
) -> (egui::FullOutput, Vec<Change>) {
    let mut changes = Vec::new();
    let input = egui::RawInput {
        screen_rect: Some(tall()),
        events,
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        let edits = view.show(ui, Lang::Fr, model);
        changes.extend(edits.changes);
    });
    output.textures_delta.clear();
    (output, changes)
}

/// The section `section` of the configuration `toml`, drawn.
fn section_drawn(section: SettingsSection, toml: &str) -> egui::FullOutput {
    let mut view = View {
        section,
        ..View::default()
    };
    let (model, ctx) = (model(toml), context());
    tall_frame(&ctx, &mut view, &model, Vec::new());
    tall_frame(&ctx, &mut view, &model, Vec::new()).0
}

fn reset_glyphs(output: &egui::FullOutput) -> Vec<Rect> {
    drawn_texts(output)
        .into_iter()
        .filter(|(text, _)| *text == RESET_ICON.to_string())
        .map(|(_, rect)| rect)
        .collect()
}

/// Clicks at `pos`; returns what is written.
fn click_at(ctx: &egui::Context, view: &mut View, model: &SettingsModel, pos: Pos2) -> Vec<Change> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    [egui::Event::PointerMoved(pos), button(true), button(false)]
        .into_iter()
        .flat_map(|event| tall_frame(ctx, view, model, vec![event]).1)
        .collect()
}

/// Clicks the only reset button of `section`; returns the view and what is written.
fn click_reset(section: SettingsSection, toml: &str, mut view: View) -> (View, Vec<Change>) {
    view.section = section;
    let (model, ctx) = (model(toml), context());
    tall_frame(&ctx, &mut view, &model, Vec::new());
    let (output, _) = tall_frame(&ctx, &mut view, &model, Vec::new());
    let glyphs = reset_glyphs(&output);
    assert_eq!(glyphs.len(), 1, "{toml}: {glyphs:?}");
    let changes = click_at(&ctx, &mut view, &model, glyphs[0].center());
    (view, changes)
}

fn removal(path: &[&str]) -> Change {
    Change::Remove(path.iter().map(|&segment| segment.to_owned()).collect())
}

#[test]
fn the_reset_glyph_is_in_the_icon_font() {
    let ctx = context();
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let font = FontId::new(14.0, FontFamily::Name(fonts::ICONS.into()));
    assert!(ctx.fonts_mut(|f| f.has_glyph(&font, RESET_ICON)));
}

#[test]
fn only_a_modified_setting_has_a_mark_before_its_label_and_a_button_after_its_control() {
    let label = fr(Msg::Settings(SettingsMsg::Field(Field::FontSize)));
    let plain = section_drawn(SettingsSection::Font, "");
    assert_eq!(mark_centers(&plain), vec![]);
    assert_eq!(reset_glyphs(&plain), vec![]);

    let modified = section_drawn(SettingsSection::Font, "font.size = 20\n");
    let marks = mark_centers(&modified);
    let glyphs = reset_glyphs(&modified);
    assert_eq!((marks.len(), glyphs.len()), (1, 1), "{marks:?} {glyphs:?}");
    let label_rect = rect_of(&drawn_texts(&modified), &label);
    let value = rect_of(&drawn_texts(&modified), "20");
    assert!(marks[0].x < label_rect.left(), "{marks:?} {label_rect:?}");
    assert!(
        (marks[0].y - label_rect.center().y).abs() < 3.0,
        "{marks:?}"
    );
    assert!(glyphs[0].left() > value.right(), "{glyphs:?} {value:?}");
    assert!((glyphs[0].center().y - value.center().y).abs() < 4.0);
    // The column of the mark is kept: the labels do not move.
    let unmarked = rect_of(&drawn_texts(&plain), &label);
    assert_eq!(unmarked.left(), label_rect.left());
}

#[test]
fn a_switch_heading_its_section_is_marked_without_moving() {
    let label = fr(Msg::Settings(SettingsMsg::Field(Field::HistoryEnabled)));
    let plain = section_drawn(SettingsSection::History, "");
    let modified = section_drawn(SettingsSection::History, "history.enabled = true\n");
    let (before, after) = (
        rect_of(&drawn_texts(&plain), &label),
        rect_of(&drawn_texts(&modified), &label),
    );
    assert_eq!(before.left(), after.left());
    let marks = mark_centers(&modified);
    assert_eq!(marks.len(), 1);
    assert!(marks[0].x < after.left() && (marks[0].y - after.center().y).abs() < 3.0);
    assert!(reset_glyphs(&modified)[0].left() > after.right());
}

#[test]
fn the_button_of_every_kind_of_control_removes_the_key() {
    use SettingsSection as Section;
    let cases: [(Section, &str, &[&str]); 7] = [
        (Section::Font, "font.size = 20\n", &["font", "size"]),
        (
            Section::Window,
            "window.background_opacity = 0.5\n",
            &["window", "background_opacity"],
        ),
        (
            Section::Cursor,
            "cursor.shape = \"beam\"\n",
            &["cursor", "shape"],
        ),
        (
            Section::Cursor,
            "effects.cursor = \"/tmp/a.wgsl\"\n",
            &["effects", "cursor"],
        ),
        (
            Section::Effects,
            "effects.animated = true\n",
            &["effects", "animated"],
        ),
        (
            Section::History,
            "history.enabled = true\n",
            &["history", "enabled"],
        ),
        (
            Section::Snippets,
            "snippets.project = false\n",
            &["snippets", "project"],
        ),
    ];
    for (section, toml, path) in cases {
        let (_, changes) = click_reset(section, toml, View::default());
        assert_eq!(changes, vec![removal(path)], "{toml}");
    }
}

#[test]
fn the_button_of_a_shortcut_field_is_disabled_with_its_field() {
    let hotkey = "hotkey = \"Ctrl+Alt+Z\"\n";
    let (_, changes) = click_reset(
        SettingsSection::QuickTerminal,
        &format!("[quick_terminal]\n{hotkey}"),
        View::default(),
    );
    assert_eq!(changes, vec![]);

    let model = model(&format!("[quick_terminal]\nenabled = true\n{hotkey}"));
    let mut view = View {
        section: SettingsSection::QuickTerminal,
        capturing: Some(Capture::Field(Field::QuickTerminalHotkey)),
        ..View::default()
    };
    let ctx = context();
    tall_frame(&ctx, &mut view, &model, Vec::new());
    let (output, _) = tall_frame(&ctx, &mut view, &model, Vec::new());
    // The switch first, then the hotkey.
    let glyphs = reset_glyphs(&output);
    assert_eq!(glyphs.len(), 2, "{glyphs:?}");
    let changes = click_at(&ctx, &mut view, &model, glyphs[1].center());
    assert_eq!(changes, vec![removal(&["quick_terminal", "hotkey"])]);
    assert_eq!(view.capturing, None);
}

#[test]
fn the_button_of_the_appearance_toggle_removes_both_themes() {
    let toml = "theme.light = \"graphene-day\"\ntheme.dark = \"graphene-night\"\n";
    let (_, changes) = click_reset(SettingsSection::Theme, toml, View::default());
    assert_eq!(
        changes,
        vec![removal(&["theme", "light"]), removal(&["theme", "dark"])]
    );
}

#[test]
fn a_reset_drops_what_was_being_typed_for_the_field() {
    let mut view = View::default();
    view.editing.insert(Field::FontSize, "abc".into());
    view.input_errors
        .insert(Field::FontSize, InputError::NotANumber);
    view.sliding.insert(Field::FontSize, 3.0);
    view.shader_fields.insert(Field::FontSize);
    let (view, changes) = click_reset(SettingsSection::Font, "font.size = 20\n", view);
    assert_eq!(changes, vec![removal(&["font", "size"])]);
    assert!(view.editing.is_empty() && view.input_errors.is_empty());
    assert!(view.sliding.is_empty() && view.shader_fields.is_empty());
}

#[test]
fn the_button_names_the_default_as_its_control_shows_it() {
    let model = model("");
    let text = |field| default_text(Lang::EnUs, &model, field);
    assert_eq!(text(Field::FontSize), "14");
    assert_eq!(text(Field::FontLigatures), "on");
    assert_eq!(text(Field::HistoryEnabled), "off");
    assert_eq!(text(Field::ThemeFollow), "off");
    assert_eq!(
        text(Field::FontFamily),
        i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::SystemMonospace)).into_string()
    );
    for field in Field::ALL {
        assert!(!text(field).is_empty(), "{field:?}");
    }
}

#[test]
fn the_fields_shown_outside_the_settings_window_are_not_marked() {
    let model = model("font.size = 20\n");
    let ctx = context();
    let mut view = View::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        view.show_fields(
            ui,
            Lang::Fr,
            &model,
            SettingsSection::Font,
            &[Field::FontSize],
        );
    });
    output.textures_delta.clear();
    assert_eq!(mark_centers(&output), vec![]);
    assert_eq!(reset_glyphs(&output), vec![]);
}

/// The text of `message` on the button or the label drawn in `output`, clicked at its
/// center; returns what is written.
fn click_text(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    output: &egui::FullOutput,
    message: Msg,
) -> Vec<Change> {
    let rect = rect_of(&drawn_texts(output), &fr(message));
    click_at(ctx, view, model, rect.center())
}

fn redrawn(ctx: &egui::Context, view: &mut View, model: &SettingsModel) -> egui::FullOutput {
    tall_frame(ctx, view, model, Vec::new());
    tall_frame(ctx, view, model, Vec::new()).0
}

const TWO_FONT_SETTINGS: &str = "font.size = 20\nfont.ligatures = false\n";

/// The font section of `toml` with the reset of the section asked for.
fn reset_asked(toml: &str) -> (egui::Context, View, SettingsModel, egui::FullOutput) {
    let mut view = View {
        section: SettingsSection::Font,
        ..View::default()
    };
    let (model, ctx) = (model(toml), context());
    let output = redrawn(&ctx, &mut view, &model);
    let reset = Msg::Settings(SettingsMsg::ResetSection);
    assert_eq!(click_text(&ctx, &mut view, &model, &output, reset), vec![]);
    let output = redrawn(&ctx, &mut view, &model);
    (ctx, view, model, output)
}

fn confirmation(fields: &[Field]) -> String {
    let names: Vec<String> = fields
        .iter()
        .map(|&field| fr(Msg::Settings(SettingsMsg::Field(field))))
        .collect();
    fr(Msg::Settings(SettingsMsg::ConfirmResetSection {
        names: names.join(", "),
    }))
}

#[test]
fn only_a_modified_section_offers_its_reset_on_the_right_of_its_title() {
    let button = fr(Msg::Settings(SettingsMsg::ResetSection));
    let title = fr(Msg::Settings(SettingsMsg::Section(SettingsSection::Font)));
    let plain = drawn_texts(&section_drawn(SettingsSection::Font, ""));
    assert_eq!(count(&plain, &button), 0);

    let modified = drawn_texts(&section_drawn(SettingsSection::Font, TWO_FONT_SETTINGS));
    assert_eq!(count(&modified, &button), 1);
    // The title is the last of the two texts: the first one is the sidebar row.
    let heading = |texts: &[(String, Rect)]| {
        texts
            .iter()
            .filter(|(text, _)| *text == title)
            .map(|(_, rect)| *rect)
            .max_by(|a, b| a.left().total_cmp(&b.left()))
            .expect("a title")
    };
    let (before, after) = (heading(&plain), heading(&modified));
    assert_eq!(before, after, "the button moves the title");
    let button = rect_of(&modified, &button);
    assert!(button.left() > after.right(), "{button:?} {after:?}");
    assert!(
        (button.center().y - after.center().y).abs() < 3.0,
        "{button:?} {after:?}"
    );
    // On the right edge of the boxes, not of the window.
    assert!(button.right() < after.left() + BOX_WIDTH + 2.0 * f32::from(BOX_MARGIN));
    assert!(
        button.right() > after.left() + BOX_WIDTH - 20.0,
        "{button:?}"
    );
}

#[test]
fn the_reset_of_a_section_is_confirmed_by_naming_its_modified_settings() {
    let (ctx, mut view, model, output) = reset_asked(TWO_FONT_SETTINGS);
    let texts = drawn_texts(&output);
    rect_of(
        &texts,
        &confirmation(&[Field::FontSize, Field::FontLigatures]),
    );
    assert_eq!(
        count(&texts, &fr(Msg::Settings(SettingsMsg::ResetSection))),
        0
    );

    view.editing.insert(Field::FontLineHeight, "abc".into());
    view.input_errors
        .insert(Field::FontLineHeight, InputError::NotANumber);
    let output = redrawn(&ctx, &mut view, &model);
    let confirm = Msg::Settings(SettingsMsg::ResetSectionConfirm);
    let changes = click_text(&ctx, &mut view, &model, &output, confirm);
    assert_eq!(
        changes,
        vec![removal(&["font", "size"]), removal(&["font", "ligatures"])]
    );
    assert!(!view.confirm_reset);
    assert!(view.editing.is_empty() && view.input_errors.is_empty());
}

#[test]
fn a_cancelled_section_reset_writes_nothing() {
    let (ctx, mut view, model, output) = reset_asked(TWO_FONT_SETTINGS);
    let cancel = Msg::Terminal(TerminalMsg::Cancel);
    assert_eq!(click_text(&ctx, &mut view, &model, &output, cancel), vec![]);
    assert!(!view.confirm_reset);

    view.confirm_reset = true;
    assert!(view.escape());
    assert!(!view.confirm_reset);

    view.confirm_reset = true;
    view.show_section(SettingsSection::Cursor);
    assert!(!view.confirm_reset);
}

#[test]
fn a_section_left_without_modified_settings_drops_its_confirmation() {
    let (ctx, mut view, _, _) = reset_asked(TWO_FONT_SETTINGS);
    redrawn(&ctx, &mut view, &model(""));
    assert!(!view.confirm_reset);
}

#[test]
fn the_reset_of_the_effects_section_covers_the_settings_of_other_sections() {
    let toml = "effects.animated = true\neffects.cursor = \"/tmp/a.wgsl\"\n";
    let mut view = View {
        section: SettingsSection::Effects,
        confirm_reset: true,
        ..View::default()
    };
    let (model, ctx) = (model(toml), context());
    let output = redrawn(&ctx, &mut view, &model);
    let confirm = Msg::Settings(SettingsMsg::ResetSectionConfirm);
    assert_eq!(
        click_text(&ctx, &mut view, &model, &output, confirm),
        vec![
            removal(&["effects", "cursor"]),
            removal(&["effects", "animated"])
        ]
    );
}

fn filter_label() -> String {
    fr(Msg::Settings(SettingsMsg::ModifiedOnly))
}

fn field_label(field: Field) -> String {
    fr(Msg::Settings(SettingsMsg::Field(field)))
}

/// `section` of `toml` drawn, then the "Modified only" checkbox clicked.
fn filtered(
    section: SettingsSection,
    toml: &str,
) -> (egui::Context, View, SettingsModel, egui::FullOutput) {
    let mut view = View {
        section,
        ..View::default()
    };
    let (model, ctx) = (model(toml), context());
    let output = redrawn(&ctx, &mut view, &model);
    let filter = Msg::Settings(SettingsMsg::ModifiedOnly);
    assert_eq!(click_text(&ctx, &mut view, &model, &output, filter), vec![]);
    let output = redrawn(&ctx, &mut view, &model);
    (ctx, view, model, output)
}

/// The names of the sections listed in the sidebar of `output`.
fn listed(output: &egui::FullOutput) -> Vec<SettingsSection> {
    let texts = drawn_texts(output);
    SettingsSection::ALL
        .into_iter()
        .filter(|&section| {
            let name = fr(Msg::Settings(SettingsMsg::Section(section)));
            texts
                .iter()
                .any(|(text, rect)| *text == name && rect.left() < SIDEBAR_WIDTH)
        })
        .collect()
}

#[test]
fn the_modified_filter_is_a_checkbox_between_the_search_field_and_the_sections() {
    let texts = drawn_texts(&section_drawn(SettingsSection::Font, ""));
    let hint = fr(Msg::Terminal(TerminalMsg::SearchPlaceholder));
    let filter = rect_of(&texts, &filter_label());
    let first_group = fr(Msg::Settings(SettingsMsg::SidebarGroup(
        SidebarGroup::ALL[0],
    )));
    assert!(filter.top() > rect_of(&texts, &hint).bottom());
    assert!(filter.bottom() < rect_of(&texts, &first_group).top());
    assert!(filter.right() < SIDEBAR_WIDTH);
}

#[test]
fn the_modified_filter_shows_the_modified_settings_and_their_sections_alone() {
    let toml = "font.size = 20\nscrollback.lines = 500\n";
    let (_, view, _, output) = filtered(SettingsSection::Window, toml);
    // The section shown had nothing modified: the first one with something is.
    assert_eq!(view.section, SettingsSection::Font);
    assert_eq!(
        listed(&output),
        [SettingsSection::Font, SettingsSection::Scrollback]
    );
    let texts = drawn_texts(&output);
    assert_eq!(count(&texts, &field_label(Field::FontSize)), 1);
    assert_eq!(count(&texts, &field_label(Field::FontFamily)), 0);
    assert_eq!(count(&texts, &field_label(Field::FontLigatures)), 0);
    assert_eq!(mark_centers(&output).len(), 1);
    assert_eq!(reset_glyphs(&output).len(), 1);
    // The box of the fallback fonts is not a setting.
    let fallback = fr(Msg::Settings(SettingsMsg::SettingsGroup(
        SettingsGroup::FontFallback,
    )));
    assert_eq!(count(&texts, &fallback), 0);
}

#[test]
fn the_modified_filter_draws_the_settings_of_the_sections_with_a_page_of_their_own() {
    use SettingsSection as Section;
    for (section, toml, field) in [
        (
            Section::Snippets,
            "snippets.project = false\n",
            Field::SnippetsProject,
        ),
        (
            Section::Profiles,
            "profiles.default = \"work\"\n",
            Field::DefaultProfile,
        ),
        (
            Section::Layouts,
            "layouts.default = \"work\"\n",
            Field::DefaultLayout,
        ),
        (
            Section::Effects,
            "effects.animated = true\n",
            Field::EffectsAnimated,
        ),
        (
            Section::Keyboard,
            "keyboard.sequence_timeout_ms = 900\n",
            Field::KeyboardSequenceTimeout,
        ),
    ] {
        let (_, _, _, output) = filtered(section, toml);
        let texts = drawn_texts(&output);
        assert_eq!(count(&texts, &field_label(field)), 1, "{toml}");
        assert_eq!(reset_glyphs(&output).len(), 1, "{toml}");
        for own in [
            SettingsMsg::ShortcutsTitle,
            SettingsMsg::ModesTitle,
            SettingsMsg::SettingsGroup(SettingsGroup::Rules),
        ] {
            assert_eq!(count(&texts, &fr(Msg::Settings(own))), 0, "{toml}");
        }
    }
}

#[test]
fn the_modified_filter_hides_the_theme_editor() {
    let (_, _, _, output) = filtered(
        SettingsSection::Theme,
        "theme.minimum_contrast = \"strong\"\n",
    );
    let texts = drawn_texts(&output);
    assert_eq!(count(&texts, &field_label(Field::ThemeMinimumContrast)), 1);
    let editor = fr(Msg::Settings(SettingsMsg::ThemeEditor));
    assert_eq!(count(&texts, &editor), 0);
}

#[test]
fn the_modified_filter_says_why_the_quick_terminal_settings_are_disabled() {
    let (_, _, _, output) = filtered(
        SettingsSection::QuickTerminal,
        "quick_terminal.edge = \"left\"\n",
    );
    let texts = drawn_texts(&output);
    let off = fr(Msg::Settings(SettingsMsg::QuickTerminalDisabled));
    assert_eq!(count(&texts, &off), 1);
}

#[test]
fn without_any_modified_setting_the_filtered_page_says_so_in_one_line() {
    let (_, _, _, output) = filtered(SettingsSection::Font, "");
    let texts = drawn_texts(&output);
    let none = fr(Msg::Settings(SettingsMsg::NoModifiedSettings));
    assert_eq!(count(&texts, &none), 1);
    assert_eq!(count(&texts, &field_label(Field::FontSize)), 0);
    assert_eq!(listed(&output), []);
}

#[test]
fn a_setting_reset_under_the_filter_leaves_the_page_then_its_section_the_sidebar() {
    let (ctx, mut view, _, output) = filtered(
        SettingsSection::Font,
        "font.size = 20\nscrollback.lines = 500\n",
    );
    let glyph = reset_glyphs(&output)[0];
    let (before, reset) = (model("font.size = 20\n"), model("scrollback.lines = 500\n"));
    assert_eq!(
        click_at(&ctx, &mut view, &before, glyph.center()),
        vec![removal(&["font", "size"])]
    );
    // The file is reloaded without the key: the page stays, and says it is empty.
    let output = redrawn(&ctx, &mut view, &reset);
    assert_eq!(view.section, SettingsSection::Font);
    assert_eq!(listed(&output), [SettingsSection::Scrollback]);
    let texts = drawn_texts(&output);
    let shown = fr(Msg::Settings(SettingsMsg::NoModifiedShown));
    assert_eq!(count(&texts, &shown), 1);
    assert_eq!(count(&texts, &field_label(Field::FontSize)), 0);
}

#[test]
fn a_search_narrows_the_modified_settings() {
    let (ctx, mut view, model, _) = filtered(SettingsSection::Font, TWO_FONT_SETTINGS);
    view.search = "ligatures".to_owned();
    let output = redrawn(&ctx, &mut view, &model);
    let texts = drawn_texts(&output);
    assert_eq!(count(&texts, &field_label(Field::FontLigatures)), 1);
    assert_eq!(count(&texts, &field_label(Field::FontSize)), 0);
}

#[test]
fn the_filter_drops_the_confirmation_of_a_section_reset() {
    let (ctx, mut view, model, output) = reset_asked(TWO_FONT_SETTINGS);
    assert!(view.confirm_reset);
    let filter = Msg::Settings(SettingsMsg::ModifiedOnly);
    click_text(&ctx, &mut view, &model, &output, filter);
    assert!(view.modified_only && !view.confirm_reset);
}

#[test]
fn showing_a_section_clears_the_modified_filter() {
    let (_, mut view, _, _) = filtered(SettingsSection::Font, TWO_FONT_SETTINGS);
    view.show_section(SettingsSection::Triggers);
    assert!(!view.modified_only);
}

#[test]
fn the_presentation_section_shows_its_controls_and_default() {
    let (texts, _) = section_texts(View::default(), SettingsSection::Presentation, "");
    let field = Field::PresentationTextSize;
    let label = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Field(field)));

    assert_eq!(count(&texts, &label), 1);
    assert_eq!(count(&texts, "150"), 1);
    for toggle in [
        Field::PresentationShowKeys,
        Field::PresentationMuteNotifications,
        Field::PresentationMaskSecrets,
    ] {
        let label = i18n::text(Lang::Fr, &Msg::Settings(SettingsMsg::Field(toggle)));
        assert_eq!(count(&texts, &label), 1);
    }
}
