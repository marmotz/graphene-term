//! The modes list under the shortcuts of the keyboard section: the keys of each mode,
//! and the creation, renaming, deletion and restoring of modes.

use std::collections::BTreeSet;

use egui::{
    Align, Button, ComboBox, Frame, Layout, Margin, PopupCloseBehavior, Pos2, Rect, ScrollArea,
    Sense, TextEdit, Ui, Vec2,
};

use super::shortcuts::fold_heading;
use super::{
    ADD_MARK, Capture, FIELD_WIDTH, HINT_GAP, LABEL_SHARE, ROW_MARGIN, SHORTCUTS_GAP, View, chip,
    chip_width, column, error_label, square_button, warn_label,
};
use crate::i18n::{self, Lang, Msg, SettingsMsg, TerminalMsg, UiText};
use crate::input::keybindings::{KeySequence, Shortcut, Target};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, ModeRow, SettingsModel, ShortcutConflict, target_label};
use crate::settings::search::fold;
use crate::theme::NameError;

const NAME_WIDTH: f32 = 160.0;
/// Height of the list of what a new key can run.
const LIST_HEIGHT: f32 = 240.0;

/// What is pending in the modes list.
#[derive(Debug, Default)]
pub(super) struct ModesUi {
    /// Names of the modes shown unfolded.
    pub(super) unfolded: BTreeSet<String>,
    /// The name of a new or renamed mode, being typed.
    pub(super) naming: Option<Naming>,
    /// The mode whose deletion waits for its confirmation.
    pub(super) confirm_delete: Option<String>,
    /// A captured key that already runs something else in its mode.
    pub(super) conflict: Option<ModeConflict>,
    /// A captured shortcut entering a mode that something else keeps from it.
    pub(super) shortcut_conflict: Option<(String, KeySequence, ShortcutConflict)>,
    /// The mode whose choice of a new key's action is open, and what filters it.
    pub(super) adding: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Naming {
    /// The mode renamed; `None` for a new one.
    pub(super) from: Option<String>,
    pub(super) text: String,
    pub(super) error: Option<NameError>,
}

/// A captured key that `other` keeps from running `target` in `mode`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ModeConflict {
    pub(super) mode: String,
    pub(super) shortcut: Shortcut,
    pub(super) target: Target,
    pub(super) other: Target,
}

impl ModesUi {
    /// Unfolds the modes `names` and folds the others, dropping what was pending in the
    /// list when one of them folds.
    pub(super) fn unfold_only(&mut self, names: BTreeSet<String>) {
        if !self.unfolded.is_subset(&names) {
            self.escape();
        }
        self.unfolded = names;
    }

    /// Dismisses what is pending; returns whether there was something.
    pub(super) fn escape(&mut self) -> bool {
        self.conflict.take().is_some()
            || self.shortcut_conflict.take().is_some()
            || self.naming.take().is_some()
            || self.confirm_delete.take().is_some()
    }
}

/// The keys of a mode by what they run, in the order of their first key.
fn by_target(keys: &[(Shortcut, Target, bool)]) -> Vec<(Target, Vec<(Shortcut, bool)>)> {
    let mut rows: Vec<(Target, Vec<(Shortcut, bool)>)> = Vec::new();
    for (key, target, exit) in keys {
        match rows.iter_mut().find(|(of, _)| of == target) {
            Some((_, keys)) => keys.push((*key, *exit)),
            None => rows.push((target.clone(), vec![(*key, *exit)])),
        }
    }
    rows
}

impl View {
    /// The title, the button creating a mode, then every mode under a heading that
    /// folds or unfolds it.
    pub(super) fn modes(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        // The shortcuts list above packs its rows.
        ui.spacing_mut().item_spacing.y = ui.ctx().global_style().spacing.item_spacing.y;
        ui.add_space(ui.spacing().item_spacing.y * 2.0);
        ui.horizontal(|ui| {
            let title = self
                .marks
                .text(label(Msg::Settings(SettingsMsg::ModesTitle)))
                .strong();
            self.marks.label(ui, title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::NewMode)))
                    .clicked()
                {
                    self.start_naming_mode(None);
                }
            });
        });
        let hint = self
            .marks
            .text(label(Msg::Settings(SettingsMsg::ModesHint)))
            .weak()
            .small();
        self.marks.label(ui, hint);
        if self
            .modes_ui
            .naming
            .as_ref()
            .is_some_and(|naming| naming.from.is_none())
        {
            self.mode_naming_row(ui, lang, model, changes);
        }
        let modes = model.mode_rows(lang);
        for mode in &modes {
            let unfolded = self.modes_ui.unfolded.contains(&mode.name);
            let counter = UiText::user(format!(" ({})", mode.keys.len()));
            let id = ui.scope_id().with(("mode", &mode.name));
            let title = mode.title.clone();
            if fold_heading(ui, &self.marks, id, title, counter, unfolded, true) {
                self.toggle_mode(&mode.name);
            }
            if unfolded {
                ui.indent(("mode_body", &mode.name), |ui| {
                    self.mode_body(ui, lang, model, &modes, mode, changes);
                });
            }
        }
    }

    /// Folds or unfolds the mode `name`, dropping what was pending in it.
    fn toggle_mode(&mut self, name: &str) {
        if !self.modes_ui.unfolded.remove(name) {
            self.modes_ui.unfolded.insert(name.to_owned());
            return;
        }
        if matches!(
            &self.capturing,
            Some(Capture::ModeKey(mode, _) | Capture::ModeShortcut(mode, _)) if mode == name
        ) {
            self.capturing = None;
        }
        self.modes_ui.escape();
    }

    fn start_naming_mode(&mut self, from: Option<String>) {
        self.capturing = None;
        self.modes_ui.conflict = None;
        self.modes_ui.confirm_delete = None;
        self.modes_ui.naming = Some(Naming {
            text: from.clone().unwrap_or_default(),
            from,
            error: None,
        });
    }

    /// The keys of a mode: what renames, deletes or restores it, one row per thing its
    /// keys run, then the choice of what a new key runs.
    #[expect(clippy::too_many_lines, reason = "egui layout of one form")]
    fn mode_body(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        modes: &[ModeRow],
        mode: &ModeRow,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.horizontal(|ui| {
            if !mode.builtin {
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::Rename)))
                    .clicked()
                {
                    self.start_naming_mode(Some(mode.name.clone()));
                }
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                    .clicked()
                {
                    self.modes_ui.naming = None;
                    self.modes_ui.confirm_delete = Some(mode.name.clone());
                }
            } else if mode.modified
                && ui
                    .show_button(label(Msg::Settings(SettingsMsg::Restore)))
                    .clicked()
            {
                self.modes_ui.conflict = None;
                changes.push(SettingsModel::restore_mode(&mode.name));
            }
        });
        if self
            .modes_ui
            .naming
            .as_ref()
            .is_some_and(|naming| naming.from.as_ref() == Some(&mode.name))
        {
            self.mode_naming_row(ui, lang, model, changes);
        }
        if self.modes_ui.confirm_delete.as_ref() == Some(&mode.name) {
            warn_label(
                ui,
                label(Msg::Settings(SettingsMsg::ConfirmDeleteMode {
                    name: mode.name.clone(),
                })),
            );
            ui.horizontal(|ui| {
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                    .clicked()
                {
                    changes.extend(model.delete_mode(&mode.name));
                    self.modes_ui.confirm_delete = None;
                    self.modes_ui.unfolded.remove(&mode.name);
                }
                if ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked()
                {
                    self.modes_ui.confirm_delete = None;
                }
            });
        }

        self.mode_shortcut_row(ui, lang, model, &mode.name, changes);
        let mut rows = by_target(&mode.keys);
        let captured = match &self.capturing {
            Some(Capture::ModeKey(name, target)) if *name == mode.name => Some(target.clone()),
            _ => None,
        };
        if let Some(target) = &captured
            && !rows.iter().any(|(of, _)| of == target)
        {
            rows.push((target.clone(), Vec::new()));
        }
        let names: Vec<UiText> = rows
            .iter()
            .map(|(target, _)| target_label(lang, modes, target))
            .collect();
        let body = egui::TextStyle::Body.resolve(ui.style());
        let name_width = names
            .iter()
            .map(|name| {
                ui.painter()
                    .layout_no_wrap(name.to_string(), body.clone(), egui::Color32::PLACEHOLDER)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
            .min(ui.available_width() * LABEL_SHARE);
        let slot_width = mode
            .keys
            .iter()
            .map(|(key, ..)| chip_width(ui, &key.display_on(model.platform())))
            .fold(0.0, f32::max);
        for ((target, keys), name) in rows.into_iter().zip(names) {
            let capturing = captured.as_ref() == Some(&target);
            Frame::NONE
                .inner_margin(Margin::symmetric(6, ROW_MARGIN))
                .show(ui, |ui| {
                    let total = ui.available_width();
                    let slots_width = (total - name_width - SHORTCUTS_GAP).max(0.0);
                    let top = ui.cursor().top();
                    let left = ui.max_rect().left();
                    let offset = ui.spacing().button_padding.y;
                    let top_down = Layout::top_down(Align::Min);
                    let mut bottom = column(ui, left, name_width, top_down, |ui| {
                        ui.add_space(offset);
                        self.marks.wrapped(ui, self.marks.text(name));
                    });
                    let slots_left = left + name_width + SHORTCUTS_GAP;
                    bottom = bottom.max(column(ui, slots_left, slots_width, top_down, |ui| {
                        let add = |view: &mut Self, ui: &mut Ui| {
                            if capturing {
                                if ui
                                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                                    .clicked()
                                {
                                    view.capturing = None;
                                }
                            } else if square_button(ui, ADD_MARK)
                                .on_hover_text(label(Msg::Settings(SettingsMsg::AddShortcutHint)))
                                .clicked()
                            {
                                view.capture_mode_key(&mode.name, target.clone());
                            }
                        };
                        let last = keys.len().checked_sub(1);
                        for (index, (key, mut exit)) in keys.iter().copied().enumerate() {
                            ui.horizontal(|ui| {
                                let chip = self.marks.chip(ui, &key.display_on(model.platform()));
                                if ui
                                    .add(chip.min_size(Vec2::new(slot_width, 0.0)))
                                    .on_hover_text(label(Msg::Settings(
                                        SettingsMsg::RemoveShortcut,
                                    )))
                                    .clicked()
                                {
                                    self.modes_ui.conflict = None;
                                    changes.extend(model.remove_mode_key(&mode.name, key));
                                }
                                if target != Target::ExitMode
                                    && ui
                                        .checkbox(
                                            &mut exit,
                                            label(Msg::Settings(SettingsMsg::LeaveAfter)),
                                        )
                                        .changed()
                                {
                                    changes
                                        .extend(model.set_mode_key(&mode.name, key, &target, exit));
                                }
                                if Some(index) == last {
                                    add(self, ui);
                                }
                            });
                        }
                        if last.is_none() {
                            ui.horizontal(|ui| add(self, ui));
                        }
                        if capturing {
                            ui.show_label(label(Msg::Settings(SettingsMsg::PressShortcut)).weak());
                        }
                    }));
                    ui.advance_cursor_after_rect(Rect::from_min_max(
                        Pos2::new(left, top),
                        Pos2::new(left + total, bottom),
                    ));
                });
            self.mode_conflict_row(ui, lang, model, modes, &mode.name, &target, changes);
        }
        self.add_mode_target(ui, lang, model, modes, mode);
    }

    /// The shortcuts entering the mode `name`, as chips removed by a click, and the
    /// button capturing a new shortcut or sequence.
    fn mode_shortcut_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        name: &str,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let typed = match &self.capturing {
            Some(Capture::ModeShortcut(mode, typed)) if mode == name => Some(typed.clone()),
            _ => None,
        };
        let mut shortcuts = model.mode_shortcuts(name);
        self.added_last(&mut shortcuts);
        ui.horizontal_wrapped(|ui| {
            ui.show_label(label(Msg::Settings(SettingsMsg::ModeShortcut)));
            for shortcut in shortcuts {
                if ui
                    .add(chip(shortcut.display_on(model.platform())))
                    .on_hover_text(label(Msg::Settings(SettingsMsg::RemoveShortcut)))
                    .clicked()
                {
                    self.modes_ui.shortcut_conflict = None;
                    changes.extend(model.remove_mode_shortcut(name, &shortcut));
                }
            }
            for key in typed.iter().flatten() {
                ui.add(
                    Button::new(key.display_on(model.platform()))
                        .selected(true)
                        .sense(Sense::hover()),
                );
            }
            if typed.is_some() {
                if ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked()
                {
                    self.capturing = None;
                }
            } else if square_button(ui, ADD_MARK)
                .on_hover_text(label(Msg::Settings(SettingsMsg::AddShortcutHint)))
                .clicked()
            {
                self.conflict = None;
                self.modes_ui.conflict = None;
                self.modes_ui.shortcut_conflict = None;
                self.capturing = Some(Capture::ModeShortcut(name.to_owned(), Vec::new()));
            }
        });
        if typed.is_some() {
            ui.show_label(label(Msg::Settings(SettingsMsg::PressKeys)).weak());
        }
        let Some((_, shortcut, conflict)) = self
            .modes_ui
            .shortcut_conflict
            .clone()
            .filter(|(mode, ..)| mode == name)
        else {
            return;
        };
        let (message, replaceable) = Self::conflict_message(lang, model, &shortcut, &conflict);
        warn_label(ui, label(message));
        ui.horizontal(|ui| {
            if replaceable
                && ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Replace)))
                    .clicked()
            {
                self.modes_ui.shortcut_conflict = None;
                self.mark_added(shortcut.clone());
                changes.extend(model.replace_mode_shortcut(name, &shortcut));
            }
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked()
            {
                self.modes_ui.shortcut_conflict = None;
            }
        });
    }

    /// Makes the captured `shortcut` enter the mode `name`, or records what it
    /// conflicts with.
    pub(super) fn bind_mode(
        &mut self,
        model: &SettingsModel,
        name: &str,
        shortcut: KeySequence,
    ) -> Vec<Change> {
        match model.add_mode_shortcut(name, &shortcut) {
            Ok(changes) => {
                self.mark_added(shortcut);
                changes
            }
            Err(conflict) => {
                self.modes_ui.shortcut_conflict = Some((name.to_owned(), shortcut, conflict));
                Vec::new()
            }
        }
    }

    fn capture_mode_key(&mut self, mode: &str, target: Target) {
        self.conflict = None;
        self.modes_ui.conflict = None;
        self.capturing = Some(Capture::ModeKey(mode.to_owned(), target));
    }

    /// The choice of what a key not listed yet runs: picking it captures the key.
    fn add_mode_target(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        modes: &[ModeRow],
        mode: &ModeRow,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let mut picked = None;
        let shown = ComboBox::from_id_salt(("mode_add", &mode.name))
            .width(FIELD_WIDTH)
            // The list scrolls under the field, which stays in place.
            .height(f32::INFINITY)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(label(Msg::Settings(SettingsMsg::AddModeKey)).to_string())
            .show_ui(ui, |ui| {
                let opened = !matches!(&self.modes_ui.adding, Some((of, _)) if *of == mode.name);
                if opened {
                    self.modes_ui.adding = Some((mode.name.clone(), String::new()));
                }
                let Some((_, filter)) = &mut self.modes_ui.adding else {
                    return;
                };
                let field = ui.add(
                    TextEdit::singleline(filter)
                        .hint_text(label(Msg::Settings(SettingsMsg::FilterActions)))
                        .desired_width(f32::INFINITY),
                );
                if opened {
                    field.request_focus();
                }
                let wanted = fold(filter);
                ScrollArea::vertical()
                    .max_height(LIST_HEIGHT)
                    .show(ui, |ui| {
                        for target in model.mode_targets() {
                            if mode.keys.iter().any(|(_, of, _)| *of == target) {
                                continue;
                            }
                            let name = target_label(lang, modes, &target);
                            if fold(&name).contains(&wanted)
                                && ui.show_selectable(false, name).clicked()
                            {
                                picked = Some(target);
                                ui.close();
                            }
                        }
                    });
            });
        if shown.inner.is_none()
            && matches!(&self.modes_ui.adding, Some((of, _)) if *of == mode.name)
        {
            self.modes_ui.adding = None;
        }
        if let Some(target) = picked {
            self.capture_mode_key(&mode.name, target);
        }
    }

    /// "Already used by <action>" with "Replace" and "Cancel", under the row of the
    /// captured key.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one row of the list"
    )]
    fn mode_conflict_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        modes: &[ModeRow],
        mode: &str,
        target: &Target,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        // Under the row of `other` when the captured target has no row yet.
        let Some(conflict) = self
            .modes_ui
            .conflict
            .clone()
            .filter(|conflict| conflict.mode == mode && conflict.other == *target)
        else {
            return;
        };
        warn_label(
            ui,
            label(Msg::Settings(SettingsMsg::AlreadyUsedBy {
                shortcut: conflict.shortcut.display_on(model.platform()),
                action: target_label(lang, modes, &conflict.other).to_string(),
            })),
        );
        ui.horizontal(|ui| {
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Replace)))
                .clicked()
            {
                self.modes_ui.conflict = None;
                changes.extend(model.set_mode_key(
                    mode,
                    conflict.shortcut,
                    &conflict.target,
                    false,
                ));
            }
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked()
            {
                self.modes_ui.conflict = None;
            }
        });
    }

    /// The field naming a new or renamed mode, with "Confirm" and "Cancel".
    fn mode_naming_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let Some(naming) = &mut self.modes_ui.naming else {
            return;
        };
        let (mut confirm, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.show_label(label(Msg::Settings(SettingsMsg::ModeName)));
            let response = ui.add(TextEdit::singleline(&mut naming.text).desired_width(NAME_WIDTH));
            confirm =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            confirm |= ui
                .show_button(label(Msg::Settings(SettingsMsg::Confirm)))
                .clicked();
            cancel = ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked();
        });
        if let Some(error) = naming.error {
            error_label(ui, label(Msg::Settings(SettingsMsg::ModeNameError(error))));
        }
        ui.add_space(HINT_GAP);
        if cancel {
            self.modes_ui.naming = None;
        } else if confirm {
            self.confirm_mode_name(model, changes);
        }
    }

    /// Takes the typed name: a valid one creates or renames the mode, shown unfolded;
    /// a refused one stays shown with its error.
    pub(super) fn confirm_mode_name(&mut self, model: &SettingsModel, changes: &mut Vec<Change>) {
        let Some(naming) = &mut self.modes_ui.naming else {
            return;
        };
        if naming.from.as_deref() == Some(naming.text.trim()) {
            self.modes_ui.naming = None;
            return;
        }
        let name = match model.new_mode_name(&naming.text, naming.from.as_deref()) {
            Ok(name) => name,
            Err(error) => {
                naming.error = Some(error);
                return;
            }
        };
        match naming.from.take() {
            Some(from) => {
                self.modes_ui.unfolded.remove(&from);
                changes.push(Change::RenameMode {
                    from,
                    to: name.clone(),
                });
            }
            None => changes.push(SettingsModel::add_mode(&name)),
        }
        self.modes_ui.unfolded.insert(name);
        self.modes_ui.naming = None;
    }
}
