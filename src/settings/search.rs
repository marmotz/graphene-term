//! What the search field of the settings finds: the sections holding a match, and what
//! matches in each. Pure; the sidebar of `view` hides the others.

use std::ops::Range;

use nucleo_matcher::chars;

use super::model::{self, ModeRow, SettingsModel, ShortcutGroup, target_label};
use crate::i18n::{
    self, Lang, Msg, SettingsField as Field, SettingsGroup, SettingsMsg, SettingsSection,
    SidebarGroup,
};
use crate::input::keybindings::Binding;
use crate::input::platform::Platform;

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
        let in_group = found(Msg::Settings(SettingsMsg::SidebarGroup(group)));
        for &section in group.sections() {
            let mut targets = Vec::new();
            if in_group {
                targets.push(Target::Group);
            }
            if found(Msg::Settings(SettingsMsg::Section(section))) {
                targets.push(Target::Section);
            }
            targets.extend(
                model
                    .box_titles(section)
                    .filter(|&title| found(Msg::Settings(SettingsMsg::SettingsGroup(title))))
                    .map(Target::Box),
            );
            let fields = model::section_fields(section).iter().copied();
            targets.extend(
                fields
                    .filter(|&field| model.visible(field))
                    .filter(|&field| field_found(lang, query, field))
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

/// Whether the label, the hint or the key of `field` holds the search.
fn field_found(lang: Lang, query: &Query, field: Field) -> bool {
    let found = |msg: Msg| query.found_in(&i18n::text(lang, &msg));
    found(Msg::Settings(SettingsMsg::Field(field)))
        || found(Msg::Settings(SettingsMsg::FieldHint(field)))
        || model::key(field).is_some_and(|key| query.found_in(&key))
}

/// The settings of `section` the "Modified only" filter keeps: those shown whose value
/// is not the default and, with a `query`, answering it by their own texts or by the
/// name of their section, of its group or of their box.
pub fn modified_shown(
    model: &SettingsModel,
    lang: Lang,
    section: SettingsSection,
    query: Option<&Query>,
) -> Vec<Field> {
    let found =
        |query: &Query, msg: SettingsMsg| query.found_in(&i18n::text(lang, &Msg::Settings(msg)));
    let named = query.is_some_and(|query| {
        found(query, SettingsMsg::Section(section))
            || SidebarGroup::ALL.iter().any(|&group| {
                group.sections().contains(&section)
                    && found(query, SettingsMsg::SidebarGroup(group))
            })
    });
    model::section_groups(section)
        .iter()
        .flat_map(|&(title, fields)| {
            let boxed = query.is_some_and(|query| {
                title.is_some_and(|title| found(query, SettingsMsg::SettingsGroup(title)))
            });
            fields.iter().copied().filter(move |&field| {
                model.visible(field)
                    && model.is_modified(field)
                    && query.is_none_or(|query| named || boxed || field_found(lang, query, field))
            })
        })
        .collect()
}

/// The sections holding a setting the "Modified only" filter keeps, see
/// [`modified_shown`], in the order of the sidebar.
pub fn modified_matches(model: &SettingsModel, lang: Lang, query: Option<&Query>) -> Matches {
    let sections = SidebarGroup::ALL.iter().flat_map(|group| group.sections());
    let matches = sections
        .filter_map(|&section| {
            let fields = modified_shown(model, lang, section, query);
            (!fields.is_empty()).then(|| (section, fields.into_iter().map(Target::Field).collect()))
        })
        .collect();
    Matches(matches)
}

/// What `query` finds in the shortcuts and the modes lists.
fn keyboard_targets(model: &SettingsModel, lang: Lang, query: &Query) -> Vec<Target> {
    let found = |msg: Msg| query.found_in(&i18n::text(lang, &msg));
    let mut targets = Vec::new();
    if found(Msg::Settings(SettingsMsg::ShortcutsTitle)) {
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
    if found(Msg::Settings(SettingsMsg::ModesTitle)) || found(Msg::Settings(SettingsMsg::ModesHint))
    {
        targets.push(Target::Modes);
    }
    let modes = model.mode_rows(lang);
    targets.extend(found_modes(&modes, model.platform(), lang, query).map(Target::Mode));
    targets
}

/// The names of the `modes` holding the search in their title, in one of their keys or
/// in what a key runs.
pub fn found_modes<'a>(
    modes: &'a [ModeRow],
    platform: Platform,
    lang: Lang,
    query: &'a Query,
) -> impl Iterator<Item = String> + 'a {
    modes
        .iter()
        .filter(move |mode| {
            query.found_in(&mode.title)
                || mode.keys.iter().any(|(key, target, _)| {
                    query.found_in(&key.label_on(platform))
                        || query.found_in(&key.display_on(platform))
                        || query.found_in(&target_label(lang, modes, target))
                })
        })
        .map(|mode| mode.name.clone())
}

#[cfg(test)]
mod tests;
