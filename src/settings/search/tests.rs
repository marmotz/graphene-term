use std::collections::BTreeSet;

use super::*;
use crate::config::Config;
use crate::input::platform::Platform;
use crate::settings::model::LoadErrors;
use crate::theme::appearance::Appearance;

fn model(text: &str) -> SettingsModel {
    let file = std::path::Path::new("/tmp/config.toml");
    let (config, errors) = Config::parse(text, &Config::default(), file);
    assert_eq!(errors, vec![]);
    SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
        .with_platform(Platform::Linux)
}

fn search(model: &SettingsModel, lang: Lang, typed: &str) -> Matches {
    matches(model, lang, &Query::new(typed).expect("a search"))
}

fn targets(matches: &Matches, section: SettingsSection) -> &[Target] {
    matches
        .0
        .iter()
        .find(|(found, _)| *found == section)
        .map_or(&[], |(_, targets)| targets)
}

#[test]
fn a_blank_text_is_no_search() {
    assert_eq!(Query::new(""), None);
    assert_eq!(Query::new("  \u{a0}"), None);
    assert_eq!(Query::new(" Thème "), Query::new("theme"));
}

#[test]
fn a_folded_text_keeps_its_positions() {
    for text in [
        "Écran d\u{2019}accueil",
        "Taille\u{a0}: 1\u{202f}280",
        "İstanbul ß",
    ] {
        assert_eq!(fold(text).chars().count(), text.chars().count(), "{text}");
    }
    assert_eq!(fold("L\u{2019}Été\u{a0}!"), "l'ete !");
}

#[test]
fn the_places_found_are_those_of_the_text_shown() {
    let found = |typed: &str, text: &'static str| -> Vec<&str> {
        let ranges = Query::new(typed).expect("a search").ranges(text);
        ranges.into_iter().map(|range| &text[range]).collect()
    };
    assert_eq!(found("theme", "Le thème, les THÈMES"), ["thème", "THÈME"]);
    assert_eq!(
        found("ete", "\u{c9}t\u{e9}\u{a0}: \u{1F600} été"),
        ["Été", "été"]
    );
    assert_eq!(found("l'e", "L\u{2019}écran"), ["L\u{2019}é"]);
    assert_eq!(found("aa", "aaa"), ["aa"]);
    assert_eq!(found("z", "Thème"), [""; 0]);
}

#[test]
fn every_box_title_finds_its_section() {
    let model = model("");
    // A language writing a title like another one would give the same answer again.
    let mut searched = BTreeSet::new();
    for lang in i18n::LANGS {
        for title in SettingsGroup::ALL {
            let text = i18n::text(lang, &Msg::Settings(SettingsMsg::SettingsGroup(title)));
            if !searched.insert((format!("{title:?}"), text.to_string())) {
                continue;
            }
            let found = search(&model, lang, &text);
            let of =
                |section: &SettingsSection| targets(&found, *section).contains(&Target::Box(title));
            assert!(
                SettingsSection::ALL.iter().any(of),
                "{lang:?} {title:?}: {found:?}"
            );
        }
    }
    let found = search(
        &model,
        Lang::Fr,
        &i18n::text(
            Lang::Fr,
            &Msg::Settings(SettingsMsg::SettingsGroup(SettingsGroup::Hosts)),
        ),
    );
    assert!(targets(&found, SettingsSection::Ssh).contains(&Target::Box(SettingsGroup::Hosts)));
    assert!(!targets(&found, SettingsSection::Links).contains(&Target::Box(SettingsGroup::Hosts)));
}

#[test]
fn every_shown_field_is_found_by_its_label_its_hint_and_its_key() {
    let models = [
        model(""),
        model("[theme]\nlight = \"gruvbox-light\"\ndark = \"gruvbox-dark\"\n"),
    ];
    // Texts already searched for a field: a language writing it like another one, and
    // the key, which no language changes, would give the same answer again.
    let mut searched = BTreeSet::new();
    for lang in i18n::LANGS {
        for field in Field::ALL {
            // The second model is only for the fields the first one hides.
            let model = models
                .iter()
                .find(|model| model.visible(field))
                .unwrap_or_else(|| panic!("{field:?} is never shown"));
            let texts = [
                Msg::Settings(SettingsMsg::Field(field)),
                Msg::Settings(SettingsMsg::FieldHint(field)),
            ]
            .map(|msg| i18n::text(lang, &msg).into_string())
            .into_iter()
            .chain(model::key(field));
            for text in texts {
                if !searched.insert((field, text.clone())) {
                    continue;
                }
                let found = search(model, lang, &text);
                for section in SettingsSection::ALL {
                    assert_eq!(
                        targets(&found, section).contains(&Target::Field(field)),
                        model::section_fields(section).contains(&field),
                        "{lang:?} {text:?} {section:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn every_action_group_and_title_of_the_keyboard_section_is_found_by_its_name() {
    let model = model("");
    // A language writing a name like another one would give the same answer again.
    let mut searched = BTreeSet::new();
    for lang in i18n::LANGS {
        let actions = model
            .binding_rows()
            .into_iter()
            .map(|(binding, _)| (binding.label(), Target::Action(binding)));
        let groups = ShortcutGroup::all().map(|group| (group.name(), Target::ActionGroup(group)));
        let titles = [
            (
                Msg::Settings(SettingsMsg::ShortcutsTitle),
                Target::Shortcuts,
            ),
            (Msg::Settings(SettingsMsg::ModesTitle), Target::Modes),
            (Msg::Settings(SettingsMsg::ModesHint), Target::Modes),
        ];
        for (name, target) in actions.chain(groups).chain(titles) {
            let text = i18n::text(lang, &name).into_string();
            if !searched.insert((format!("{target:?}"), text.clone())) {
                continue;
            }
            // The keyboard section alone: searching every section for each name
            // costs much more.
            let query = Query::new(&text).expect("a search");
            let found = keyboard_targets(&model, lang, &query);
            assert!(found.contains(&target), "{lang:?} {target:?}: {found:?}");
        }
    }
    // The shortcuts themselves are values, not names.
    let found = search(&model, Lang::EnUs, "Ctrl+Shift+T");
    assert!(!found.contains(SettingsSection::Keyboard), "{found:?}");
}

#[test]
fn a_mode_is_found_by_its_name_its_keys_and_what_they_run() {
    let file = std::path::Path::new("/tmp/keybindings.toml");
    let text = "[modes.git]\n\"F7\" = \"copy\"\n";
    let (tables, errors, _) = Config::parse_keybindings(text, &Config::default(), file);
    assert_eq!(errors, vec![]);
    let config = Config {
        modes: tables.modes,
        ..Config::default()
    };
    let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK);
    let copy = i18n::text(
        Lang::Fr,
        &Binding::Action(crate::input::Action::Copy).label(),
    );
    for typed in ["GIT", "f7", &copy] {
        let found = search(&model, Lang::Fr, typed);
        assert!(
            targets(&found, SettingsSection::Keyboard).contains(&Target::Mode("git".into())),
            "{typed}: {found:?}"
        );
    }
    for mode in model.mode_rows(Lang::Fr) {
        let found = search(&model, Lang::Fr, &mode.title);
        assert!(targets(&found, SettingsSection::Keyboard).contains(&Target::Mode(mode.name)));
    }
}

#[test]
fn the_fixed_texts_of_the_boxes_find_their_section() {
    let model = model("");
    // A language writing a text like another one would give the same answer again.
    let mut searched = BTreeSet::new();
    for lang in i18n::LANGS {
        for section in SettingsSection::ALL {
            for msg in model.box_texts(section) {
                let text = i18n::text(lang, &msg).into_string();
                if !searched.insert((format!("{section:?}"), text.clone())) {
                    continue;
                }
                let found = search(&model, lang, &text);
                assert!(
                    targets(&found, section).contains(&Target::Text(text.clone())),
                    "{lang:?} {section:?} {text:?}"
                );
            }
        }
    }
}

#[test]
fn the_columns_of_an_empty_table_are_not_found() {
    let rule = "[links]\nopen = [{ extensions = [\"md\"], command = \"vim {file}\" }]\n";
    let pattern = "[hints]\npatterns = [{ name = \"ticket\", regex = \"T-[0-9]+\" }]\n";
    for (section, text, column) in [
        (
            SettingsSection::Links,
            rule,
            Msg::Settings(SettingsMsg::OpenRuleExtensions),
        ),
        (
            SettingsSection::Hints,
            pattern,
            Msg::Settings(SettingsMsg::HintPatternRegex),
        ),
    ] {
        let column = i18n::text(Lang::Fr, &column).into_string();
        let target = Target::Text(column.clone());
        for (model, shown) in [(model(""), false), (model(text), true)] {
            let found = search(&model, Lang::Fr, &column);
            assert_eq!(targets(&found, section).contains(&target), shown);
        }
    }
}

#[test]
fn the_labels_of_a_profile_and_a_layout_are_found_once_there_is_one() {
    let dir = std::env::temp_dir().join(format!("graphene-labels-{}", std::process::id()));
    // A leftover of an earlier run, if any.
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        ("profiles/work.toml", ""),
        ("layouts/work.toml", "[[tab]]\n[tab.pane]\n"),
    ] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }
    let full = SettingsModel::new(
        &Config::default(),
        &LoadErrors::default(),
        Some(dir.clone()),
        Appearance::DARK,
    );
    std::fs::remove_dir_all(&dir).expect("removed");
    let label = Msg::Settings(SettingsMsg::ProfileEditor(
        crate::i18n::ProfileMsg::Environment,
    ));
    for lang in i18n::LANGS {
        let text = i18n::text(lang, &label).into_string();
        let target = Target::Text(text.clone());
        for (model, shown) in [(&model(""), false), (&full, true)] {
            let found = search(model, lang, &text);
            for section in [SettingsSection::Profiles, SettingsSection::Layouts] {
                assert_eq!(
                    targets(&found, section).contains(&target),
                    shown,
                    "{lang:?} {section:?}"
                );
            }
        }
    }
}

#[test]
fn the_entries_of_the_user_are_found_by_their_name_not_their_values() {
    let dir = std::env::temp_dir().join(format!("graphene-search-{}", std::process::id()));
    // A leftover of an earlier run, if any.
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        ("profiles/qzprofile.toml", "command = [\"qzvalue\"]\n"),
        (
            "layouts/qzlayout.toml",
            "[[tab]]\n[tab.pane]\ncommand = [\"qzvalue\"]\n",
        ),
        (
            "snippets/deep/qzsnippet.toml",
            "command = \"qzvalue\"\ndescription = \"qzvalue\"\n",
        ),
    ] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }
    let config = Config {
        triggers: crate::config::parse_triggers(
            "[[trigger]]\nname = \"Qztrigger\"\npattern = \"qzvalue\"\n",
        )
        .0,
        ..Config::default()
    };
    let mut model = SettingsModel::new(
        &config,
        &LoadErrors::default(),
        Some(dir.clone()),
        Appearance::DARK,
    );
    model.set_snippet_env(crate::settings::snippets::Env {
        global: Some(dir.join("snippets")),
        ..Default::default()
    });
    std::fs::remove_dir_all(&dir).expect("removed");
    for (section, name) in [
        (SettingsSection::Profiles, "qzprofile"),
        (SettingsSection::Layouts, "qzlayout"),
        (SettingsSection::Snippets, "qzsnippet"),
        (SettingsSection::Triggers, "Qztrigger"),
    ] {
        let found = search(&model, Lang::EnUs, &name.to_uppercase());
        assert!(
            targets(&found, section).contains(&Target::Entry(name.into())),
            "{section:?}: {found:?}"
        );
    }
    assert!(search(&model, Lang::EnUs, "qzvalue").is_empty());
}

#[test]
fn a_hidden_field_is_not_found() {
    let found = search(&model(""), Lang::EnUs, "theme.light");
    assert!(found.is_empty(), "{found:?}");
    let found = search(&model(""), Lang::EnUs, "theme.name");
    assert_eq!(found.first(), Some(SettingsSection::Theme));
}

#[test]
fn a_section_is_found_by_its_name_without_case_nor_accents() {
    let found = search(&model(""), Lang::Fr, "THEME");
    assert!(targets(&found, SettingsSection::Theme).contains(&Target::Section));
    assert_eq!(found.first(), Some(SettingsSection::Theme));
}

#[test]
fn a_group_name_finds_all_its_sections() {
    for group in SidebarGroup::ALL {
        let title = i18n::text(Lang::De, &Msg::Settings(SettingsMsg::SidebarGroup(group)));
        let found = search(&model(""), Lang::De, &title);
        for &section in group.sections() {
            assert!(targets(&found, section).contains(&Target::Group));
        }
    }
}

#[test]
fn the_sections_found_follow_the_sidebar() {
    let found = search(&model(""), Lang::EnUs, "e");
    let order: Vec<_> = found.0.iter().map(|(section, _)| *section).collect();
    let expected: Vec<_> = SettingsSection::ALL
        .into_iter()
        .filter(|&section| found.contains(section))
        .collect();
    assert_eq!(order, expected);
    assert!(order.len() > 1);
}

#[test]
fn english_is_not_searched_in_another_language() {
    assert!(search(&model(""), Lang::Fr, "ligatures").contains(SettingsSection::Font));
    assert!(search(&model(""), Lang::EnUs, "blinking").contains(SettingsSection::Cursor));
    let french = search(&model(""), Lang::Fr, "Scrollback and");
    assert!(french.is_empty(), "{french:?}");
}

#[test]
fn a_text_found_nowhere_gives_nothing() {
    let found = search(&model(""), Lang::EnUs, "zzzz");
    assert!(found.is_empty());
    assert_eq!(found.first(), None);
}

#[test]
fn a_mac_mode_key_is_found_by_its_symbols_and_by_its_file_form() {
    let file = std::path::Path::new("/tmp/keybindings.toml");
    let text = "[modes.git]\n\"Cmd+K\" = \"new_tab\"\n";
    let (tables, errors, _) = Config::parse_keybindings(text, &Config::default(), file);
    assert!(errors.is_empty(), "{errors:?}");
    let config = Config {
        modes: tables.modes,
        ..Config::default()
    };
    let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
        .with_platform(Platform::Mac);
    for typed in ["\u{2318}K", "cmd+k"] {
        let found = search(&model, Lang::EnUs, typed);
        assert!(
            targets(&found, SettingsSection::Keyboard).contains(&Target::Mode("git".to_owned())),
            "{typed}"
        );
    }
}

#[test]
fn the_modified_filter_keeps_the_sections_of_the_modified_settings() {
    let none = model("");
    assert!(modified_matches(&none, Lang::EnUs, None).is_empty());

    let some = model("font.size = 20\nscrollback.lines = 500\n");
    let matches = modified_matches(&some, Lang::EnUs, None);
    assert_eq!(matches.first(), Some(SettingsSection::Font));
    assert_eq!(
        targets(&matches, SettingsSection::Font),
        [Target::Field(Field::FontSize)]
    );
    assert!(matches.contains(SettingsSection::Scrollback));
    assert!(!matches.contains(SettingsSection::Window));
}

#[test]
fn the_modified_filter_leaves_out_the_hidden_settings() {
    let model = model(concat!(
        "theme.light = \"graphene-day\"\n",
        "theme.dark = \"graphene-night\"\n",
        "theme.name = \"gruvbox-dark\"\n",
    ));
    assert_eq!(
        modified_shown(&model, Lang::EnUs, SettingsSection::Theme, None),
        [Field::ThemeFollow]
    );
}

#[test]
fn with_a_search_the_modified_filter_keeps_the_settings_answering_it() {
    let model = model("font.size = 20\nfont.ligatures = false\n");
    let shown = |typed: &str| {
        let query = Query::new(typed).expect("a search");
        modified_shown(&model, Lang::EnUs, SettingsSection::Font, Some(&query))
    };
    assert_eq!(shown("ligatures"), [Field::FontLigatures]);
    // By its key, and by the name of its section.
    assert_eq!(shown("font.size"), [Field::FontSize]);
    assert_eq!(shown("font"), [Field::FontSize, Field::FontLigatures]);
    assert_eq!(shown("scrollback"), []);
}
