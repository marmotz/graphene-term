//! What the search field of the settings finds: the sections holding a match, and what
//! matches in each. Pure; the sidebar of `view` hides the others.

use std::ops::Range;

use nucleo_matcher::chars;

use super::model::{self, ModeRow, SettingsModel, ShortcutGroup, target_label};
use crate::i18n::{
    self, Lang, Msg, SettingsField as Field, SettingsGroup, SettingsSection, SidebarGroup,
};
use crate::input::keybindings::Binding;

/// `text` without accents and in lower case, to compare names loosely. Each character
/// gives one character, so a position in the result is the same in `text`.
pub fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{2019}' => '\'',
            // The no-break spaces of the French texts.
            c if c.is_whitespace() => ' ',
            c => chars::to_lower_case(chars::normalize(c)),
        })
        .collect()
}

/// A text searched, ready to be compared.
#[derive(Debug, Clone, PartialEq)]
pub struct Query(String);

impl Query {
    /// The search of `typed`, `None` when it is blank.
    pub fn new(typed: &str) -> Option<Self> {
        let text = fold(typed.trim());
        (!text.is_empty()).then_some(Self(text))
    }

    /// Whether `text` contains the search, case and accents aside.
    pub fn found_in(&self, text: &str) -> bool {
        fold(text).contains(&self.0)
    }

    /// The bytes of `text` holding the search, in order and apart.
    pub fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        let folded = fold(text);
        let length = self.0.chars().count();
        // Where each character of `text` starts, then its end: folding keeps the count
        // of characters, not their size.
        let starts: Vec<usize> = text
            .char_indices()
            .map(|(start, _)| start)
            .chain([text.len()])
            .collect();
        folded
            .match_indices(&self.0)
            .map(|(at, _)| {
                let first = folded[..at].chars().count();
                starts[first]..starts[first + length]
            })
            .collect()
    }
}

/// What matches in a section.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Its name.
    Section,
    /// The title of its group in the sidebar.
    Group,
    /// The title of a box of its page.
    Box(SettingsGroup),
    /// A fixed text of a box of its page, as shown, see [`SettingsModel::box_texts`].
    Text(String),
    /// The name of a profile, a layout, a snippet or a trigger of the user.
    Entry(String),
    /// The label, the hint or the key of a field.
    Field(Field),
    /// The title of the shortcuts list.
    Shortcuts,
    /// The name of an action, or of a layout or profile a shortcut opens.
    Action(Binding),
    /// The name of a group of the shortcuts list.
    ActionGroup(ShortcutGroup),
    /// The title of the modes list, or the line under it.
    Modes,
    /// This mode, see [`found_modes`].
    Mode(String),
}

/// The sections holding a match, in the order of the sidebar, with what matches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matches(Vec<(SettingsSection, Vec<Target>)>);

impl Matches {
    /// Whether something matches in `section`.
    pub fn contains(&self, section: SettingsSection) -> bool {
        self.0.iter().any(|(found, _)| *found == section)
    }

    /// The first section holding a match.
    pub fn first(&self) -> Option<SettingsSection> {
        self.0.first().map(|(section, _)| *section)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What `query` finds in the settings of `model`, in the texts shown in `lang` and the
/// keys of the configuration file.
pub fn matches(model: &SettingsModel, lang: Lang, query: &Query) -> Matches {
    let found = |msg: Msg| query.found_in(&i18n::text(lang, &msg));
    let mut matches = Vec::new();
    for group in SidebarGroup::ALL {
        let in_group = found(Msg::SidebarGroup(group));
        for &section in group.sections() {
            let mut targets = Vec::new();
            if in_group {
                targets.push(Target::Group);
            }
            if found(Msg::Section(section)) {
                targets.push(Target::Section);
            }
            targets.extend(
                model
                    .box_titles(section)
                    .filter(|&title| found(Msg::SettingsGroup(title)))
                    .map(Target::Box),
            );
            let fields = model::section_fields(section).iter().copied();
            targets.extend(
                fields
                    .filter(|&field| model.visible(field))
                    .filter(|&field| {
                        found(Msg::Field(field))
                            || found(Msg::FieldHint(field))
                            || model::key(field).is_some_and(|key| query.found_in(&key))
                    })
                    .map(Target::Field),
            );
            targets.extend(
                model
                    .box_texts(section)
                    .iter()
                    .map(|msg| i18n::text(lang, msg).into_string())
                    .filter(|text| query.found_in(text))
                    .map(Target::Text),
            );
            targets.extend(
                model
                    .entry_names(section)
                    .into_iter()
                    .filter(|name| query.found_in(name))
                    .map(Target::Entry),
            );
            if section == SettingsSection::Keyboard {
                targets.extend(keyboard_targets(model, lang, query));
            }
            if !targets.is_empty() {
                matches.push((section, targets));
            }
        }
    }
    Matches(matches)
}

/// What `query` finds in the shortcuts and the modes lists.
fn keyboard_targets(model: &SettingsModel, lang: Lang, query: &Query) -> Vec<Target> {
    let found = |msg: Msg| query.found_in(&i18n::text(lang, &msg));
    let mut targets = Vec::new();
    if found(Msg::ShortcutsTitle) {
        targets.push(Target::Shortcuts);
    }
    targets.extend(
        ShortcutGroup::all()
            .filter(|group| found(group.name()))
            .map(Target::ActionGroup),
    );
    targets.extend(
        model
            .binding_rows()
            .into_iter()
            .filter(|(binding, _)| found(binding.label()))
            .map(|(binding, _)| Target::Action(binding)),
    );
    if found(Msg::ModesTitle) || found(Msg::ModesHint) {
        targets.push(Target::Modes);
    }
    let modes = model.mode_rows(lang);
    targets.extend(found_modes(&modes, lang, query).map(Target::Mode));
    targets
}

/// The names of the `modes` holding the search in their title, in one of their keys or
/// in what a key runs.
pub fn found_modes<'a>(
    modes: &'a [ModeRow],
    lang: Lang,
    query: &'a Query,
) -> impl Iterator<Item = String> + 'a {
    modes
        .iter()
        .filter(move |mode| {
            query.found_in(&mode.title)
                || mode.keys.iter().any(|(key, target, _)| {
                    query.found_in(&key.label())
                        || query.found_in(&target_label(lang, modes, target))
                })
        })
        .map(|mode| mode.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::settings::model::LoadErrors;
    use crate::theme::appearance::Appearance;

    fn model(text: &str) -> SettingsModel {
        let file = std::path::Path::new("/tmp/config.toml");
        let (config, errors) = Config::parse(text, &Config::default(), file);
        assert_eq!(errors, vec![]);
        SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::Dark)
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
        for lang in i18n::LANGS {
            for title in SettingsGroup::ALL {
                let text = i18n::text(lang, &Msg::SettingsGroup(title));
                let found = search(&model, lang, &text);
                let of = |section: &SettingsSection| {
                    targets(&found, *section).contains(&Target::Box(title))
                };
                assert!(
                    SettingsSection::ALL.iter().any(of),
                    "{lang:?} {title:?}: {found:?}"
                );
            }
        }
        let found = search(
            &model,
            Lang::Fr,
            &i18n::text(Lang::Fr, &Msg::SettingsGroup(SettingsGroup::Hosts)),
        );
        assert!(targets(&found, SettingsSection::Ssh).contains(&Target::Box(SettingsGroup::Hosts)));
        assert!(
            !targets(&found, SettingsSection::Links).contains(&Target::Box(SettingsGroup::Hosts))
        );
    }

    #[test]
    fn every_shown_field_is_found_by_its_label_its_hint_and_its_key() {
        let models = [
            model(""),
            model("[theme]\nlight = \"gruvbox-light\"\ndark = \"gruvbox-dark\"\n"),
        ];
        for lang in i18n::LANGS {
            for field in Field::ALL {
                let shown: Vec<_> = models.iter().filter(|m| m.visible(field)).collect();
                assert!(!shown.is_empty(), "{field:?}");
                let texts = [Msg::Field(field), Msg::FieldHint(field)]
                    .map(|msg| i18n::text(lang, &msg).into_string())
                    .into_iter()
                    .chain(model::key(field));
                for text in texts {
                    for model in &shown {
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
    }

    #[test]
    fn every_action_group_and_title_of_the_keyboard_section_is_found_by_its_name() {
        let model = model("");
        for lang in i18n::LANGS {
            let actions = model
                .binding_rows()
                .into_iter()
                .map(|(binding, _)| (binding.label(), Target::Action(binding)));
            let groups =
                ShortcutGroup::all().map(|group| (group.name(), Target::ActionGroup(group)));
            let titles = [
                (Msg::ShortcutsTitle, Target::Shortcuts),
                (Msg::ModesTitle, Target::Modes),
                (Msg::ModesHint, Target::Modes),
            ];
            for (name, target) in actions.chain(groups).chain(titles) {
                let text = i18n::text(lang, &name);
                let found = search(&model, lang, &text);
                assert!(
                    targets(&found, SettingsSection::Keyboard).contains(&target),
                    "{lang:?} {target:?}: {found:?}"
                );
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
        let model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::Dark);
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
        for lang in i18n::LANGS {
            for section in SettingsSection::ALL {
                for msg in model.box_texts(section) {
                    let text = i18n::text(lang, &msg).into_string();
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
            (SettingsSection::Links, rule, Msg::OpenRuleExtensions),
            (SettingsSection::Hints, pattern, Msg::HintPatternRegex),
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
            Appearance::Dark,
        );
        std::fs::remove_dir_all(&dir).expect("removed");
        let label = Msg::ProfileEditor(crate::i18n::ProfileMsg::Environment);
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
            Appearance::Dark,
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
            let title = i18n::text(Lang::De, &Msg::SidebarGroup(group));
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
}
