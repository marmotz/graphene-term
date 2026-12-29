//! The lists of the history section: the remote hosts recorded, the excluded commands
//! and directories, one box each with one row per entry.

use std::marker::PhantomData;

use egui::{Align, Layout, TextEdit, Ui, Vec2};

use super::super::rows::{Rows, TableRow};
use super::super::{HINT_GAP, ROW_GAP, View, error_label, group, square_button};
use crate::i18n::{self, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, HistoryList, SettingsModel};

/// Mark of the button removing an entry.
const REMOVE: &str = "\u{00d7}";

/// One of the lists of the section.
pub(super) trait ListKind {
    const LIST: HistoryList;
    const GROUP: SettingsGroup;
    const EMPTY: SettingsMsg;
    const ADD: SettingsMsg;
    /// Shown in an empty field.
    const EXAMPLE: &'static str;

    /// Why `entry`, neither blank nor padded, cannot be written.
    fn check(_entry: &str) -> Result<(), SettingsMsg> {
        Ok(())
    }
}

#[derive(Debug, Default)]
pub(super) struct Hosts;

impl ListKind for Hosts {
    const LIST: HistoryList = HistoryList::Hosts;
    const GROUP: SettingsGroup = SettingsGroup::HistoryHosts;
    const EMPTY: SettingsMsg = SettingsMsg::HistoryHostsEmpty;
    const ADD: SettingsMsg = SettingsMsg::HistoryHostAdd;
    const EXAMPLE: &'static str = "user@host";

    fn check(entry: &str) -> Result<(), SettingsMsg> {
        let valid = !entry.contains(char::is_whitespace)
            && entry
                .split_once('@')
                .is_some_and(|(user, host)| !user.is_empty() && !host.is_empty());
        valid.then_some(()).ok_or(SettingsMsg::HistoryHostInvalid)
    }
}

#[derive(Debug, Default)]
pub(super) struct Commands;

impl ListKind for Commands {
    const LIST: HistoryList = HistoryList::Commands;
    const GROUP: SettingsGroup = SettingsGroup::HistoryCommands;
    const EMPTY: SettingsMsg = SettingsMsg::HistoryCommandsEmpty;
    const ADD: SettingsMsg = SettingsMsg::HistoryCommandAdd;
    const EXAMPLE: &'static str = "ssh *";
}

#[derive(Debug, Default)]
pub(super) struct Directories;

impl ListKind for Directories {
    const LIST: HistoryList = HistoryList::Directories;
    const GROUP: SettingsGroup = SettingsGroup::HistoryDirectories;
    const EMPTY: SettingsMsg = SettingsMsg::HistoryDirectoriesEmpty;
    const ADD: SettingsMsg = SettingsMsg::HistoryDirectoryAdd;
    const EXAMPLE: &'static str = "~/private";

    /// A relative path would match no directory: the commands would be recorded.
    fn check(entry: &str) -> Result<(), SettingsMsg> {
        let valid = entry.starts_with('/') || entry == "~" || entry.starts_with("~/");
        valid
            .then_some(())
            .ok_or(SettingsMsg::HistoryDirectoryInvalid)
    }
}

#[derive(Debug, Default)]
pub(super) struct EntryRow<K> {
    text: String,
    kind: PhantomData<K>,
}

impl<K: ListKind + Default> TableRow for EntryRow<K> {
    type Item = String;

    fn from_item(entry: &String) -> Self {
        Self {
            text: entry.clone(),
            kind: PhantomData,
        }
    }

    fn parse(&self) -> Result<String, Msg> {
        let entry = self.text.trim();
        if entry.is_empty() {
            // Never shown: a blank row has no error and keeps its entry of the file.
            return Err(Msg::Settings(K::EMPTY));
        }
        K::check(entry).map_err(Msg::Settings)?;
        Ok(entry.to_owned())
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    fn write(model: &SettingsModel, entries: &[String]) -> Option<Change> {
        model.set_history_list(K::LIST, entries)
    }
}

/// The rows of the three lists, as typed.
#[derive(Debug, Default)]
pub(in super::super) struct HistoryListsUi {
    hosts: Rows<EntryRow<Hosts>>,
    commands: Rows<EntryRow<Commands>>,
    directories: Rows<EntryRow<Directories>>,
}

impl View {
    pub(in super::super) fn history_lists(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let mut lists = std::mem::take(&mut self.history_lists);
        self.history_list(ui, lang, model, &mut lists.hosts, changes);
        self.history_list(ui, lang, model, &mut lists.commands, changes);
        self.history_list(ui, lang, model, &mut lists.directories, changes);
        self.history_lists = lists;
    }

    /// The box of one list: what it does, its entries and the button adding one.
    fn history_list<K: ListKind + Default>(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        table: &mut Rows<EntryRow<K>>,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: SettingsMsg| -> UiText { i18n::text(lang, &Msg::Settings(msg)) };
        table.sync(model.history_list(K::LIST));
        self.marks.title(ui, lang, K::GROUP);
        group(ui, None, |ui| {
            let hint = self.marks.text(label(K::LIST.hint()));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(HINT_GAP);
            let mut commit = false;
            let mut removed = None;
            if table.rows.is_empty() {
                ui.show_label(label(K::EMPTY).weak());
                ui.add_space(ROW_GAP);
            }
            let height = ui.spacing().interact_size.y;
            for (index, row) in table.rows.iter_mut().enumerate() {
                let id = row.id;
                ui.horizontal(|ui| {
                    // The button first, so that the field takes what it leaves.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if square_button(ui, REMOVE)
                            .on_hover_text(label(SettingsMsg::HistoryEntryRemove))
                            .clicked()
                        {
                            removed = Some(index);
                        }
                        let field = ui.add_sized(
                            Vec2::new(ui.available_width(), height),
                            TextEdit::singleline(&mut row.text)
                                .id_salt((K::EXAMPLE, id))
                                .hint_text(UiText::user(K::EXAMPLE.to_owned())),
                        );
                        commit |= field.lost_focus();
                    });
                });
                if !row.is_blank()
                    && let Err(reason) = row.parse()
                {
                    error_label(ui, i18n::text(lang, &reason));
                }
            }
            ui.add_space(HINT_GAP);
            if ui.show_button(label(K::ADD)).clicked() {
                table.add();
            }
            if let Some(index) = removed {
                table.rows.remove(index);
                commit = true;
            }
            if commit {
                changes.extend(table.commit(model));
            }
        });
    }
}

#[cfg(test)]
mod tests;
