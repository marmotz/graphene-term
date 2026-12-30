//! The shortcuts list of the keyboard section: capture of a key press, conflicts and the list of bindings.

use crate::i18n::ActionMsg;
use egui::{
    Align, Button, Color32, CursorIcon, FontId, Frame, Label, Layout, Margin, Pos2, Rect, RichText,
    Sense, Shape, TextEdit, TextStyle, Ui, UiBuilder, Vec2,
};
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use super::marks::Marks;
use super::modes::ModeConflict;
use super::{
    ADD_MARK, CHIP_REMOVE, Capture, Conflict, FIELD_WIDTH, Group, HIGHLIGHT, LABEL_SHARE,
    ROW_MARGIN, SHORTCUTS_GAP, ShortcutFilter, View, chip, chip_width, column, square_button,
    warn_label,
};
use crate::i18n::{self, Lang, Msg, SettingsMsg, TerminalMsg, UiText};
use crate::input::Action;
use crate::input::keybindings::{Binding, KeySequence, Shortcut};
use crate::renderer::egui_layer::text::{Style, Texts, with_arrow};
use crate::settings::model::{Change, Input, SettingsModel, ShortcutConflict};
use crate::settings::search::fold;

/// An action or a launch of the shortcuts list and its shortcuts.
pub(super) type Row = (Binding, Vec<KeySequence>);

/// Widths shared by the rows of every group of the shortcuts list.
struct Columns {
    /// Width of the widest action label.
    label: f32,
    /// Width of the widest shortcut chip.
    slot: f32,
    /// Indent of the rows under their group heading, past its arrow: the actions line
    /// up with the group names.
    indent: f32,
    /// Vertical space between the parts of a row.
    row_gap: f32,
}

/// The rows of `rows` by group, in the order of `ActionGroup::ALL` then the launches,
/// each group keeping the order of its rows; a group without row is still listed.
pub(super) fn grouped(rows: Vec<Row>) -> Vec<(Group, Vec<Row>)> {
    let mut groups: Vec<_> = Group::all().map(|group| (group, Vec::new())).collect();
    for row in rows {
        // The movements of the copy mode are keys of the mode, listed with the modes.
        if matches!(row.0, Binding::Action(Action::CopyMove(_))) {
            continue;
        }
        // Every group is in `ActionGroup::ALL` (tested in `input`): no row is lost.
        let of_row = Group::of(&row.0);
        if let Some((_, group_rows)) = groups.iter_mut().find(|(group, _)| *group == of_row) {
            group_rows.push(row);
        }
    }
    groups
}

/// The rows of `rows` kept by `filter`, in their order.
pub(super) fn filtered(rows: Vec<Row>, filter: &ShortcutFilter, lang: Lang) -> Vec<Row> {
    match filter {
        ShortcutFilter::None => rows,
        ShortcutFilter::Text(text) => {
            let text = fold(text);
            rows.into_iter()
                .filter(|(binding, _)| fold(&i18n::text(lang, &binding.label())).contains(&text))
                .collect()
        }
        ShortcutFilter::Shortcut { bindings, .. } => rows
            .into_iter()
            .filter(|(binding, _)| bindings.contains(binding))
            .collect(),
    }
}

/// Adds `key` to the keys of a sequence; `Escape` cannot be part of one.
fn push_key(typed: &mut Vec<Shortcut>, key: Shortcut) {
    if typed.is_empty() || !(key.is_escape() || typed[0].is_escape()) {
        typed.push(key);
    }
}

/// A heading that folds or unfolds what is under it: the arrow, `name` and `counter`.
/// Returns whether it was clicked; without `enabled` it is weak, folded and cannot be.
pub(super) fn fold_heading(
    ui: &mut Ui,
    marks: &Marks,
    id: egui::Id,
    name: UiText,
    counter: UiText,
    unfolded: bool,
    enabled: bool,
) -> bool {
    let background = ui.painter().add(Shape::Noop);
    let heading = Frame::NONE
        .inner_margin(Margin::symmetric(6, ROW_MARGIN))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = ui.spacing().icon_spacing;
                let side = Vec2::splat(ui.spacing().icon_width);
                let (icon, _) = ui.allocate_exact_size(side, Sense::hover());
                ui.spacing_mut().item_spacing.x = 0.0;
                let name = marks.text(name);
                marks.label(ui, if enabled { name.strong() } else { name.weak() });
                ui.show_label(counter.weak());
                icon
            })
            .inner
        });
    let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), heading.response.rect.y_range());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, id, sense);
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let clicked = response.clicked();
    let unfolded = enabled && unfolded != clicked;
    let visuals = ui.visuals();
    let fill = if enabled && response.hovered() {
        visuals.selection.bg_fill.gamma_multiply(HIGHLIGHT)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().set(
        background,
        Shape::rect_filled(rect, visuals.widgets.noninteractive.corner_radius, fill),
    );
    response.rect = heading.inner;
    egui::collapsing_header::paint_default_icon(ui, if unfolded { 1.0 } else { 0.0 }, &response);
    clicked
}

impl View {
    /// Takes a key press while a shortcut is captured; returns the changes to write.
    /// `Escape` alone cancels, a modifier alone keeps waiting. The keys captured for an
    /// action accumulate until `Enter` binds them, as one shortcut or a sequence; a
    /// conflict waits for "Replace" or "Cancel". A shortcut captured for a shortcut
    /// field becomes its value; a shortcut searched for narrows the list to its actions
    /// and writes nothing.
    pub fn captured_key(
        &mut self,
        model: &SettingsModel,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
    ) -> Vec<Change> {
        let Some(capture) = self.capturing.clone() else {
            return Vec::new();
        };
        let locked = match capture {
            Capture::Field(_) => model.locked(),
            Capture::Bind(..)
            | Capture::Search
            | Capture::ModeKey(..)
            | Capture::ModeShortcut(..) => model.shortcuts_locked(),
        };
        if locked.is_some() || (mods.is_empty() && *key == Key::Named(NamedKey::Escape)) {
            self.capturing = None;
            return Vec::new();
        }
        if let Capture::Bind(binding, typed) = &capture
            && mods.is_empty()
            && *key == Key::Named(NamedKey::Enter)
            && let Some(sequence) = KeySequence::from_keys(typed.clone())
        {
            self.capturing = None;
            return self.bind(model, binding.clone(), sequence);
        }
        if let Capture::ModeShortcut(mode, typed) = &capture
            && mods.is_empty()
            && *key == Key::Named(NamedKey::Enter)
            && let Some(sequence) = KeySequence::from_keys(typed.clone())
        {
            self.capturing = None;
            return self.bind_mode(model, mode, sequence);
        }
        let Some(shortcut) = Shortcut::from_event(key, physical, mods) else {
            return Vec::new();
        };
        self.capturing = None;
        match capture {
            Capture::Bind(binding, mut typed) => {
                push_key(&mut typed, shortcut);
                self.capturing = Some(Capture::Bind(binding, typed));
                Vec::new()
            }
            Capture::ModeShortcut(mode, mut typed) => {
                push_key(&mut typed, shortcut);
                self.capturing = Some(Capture::ModeShortcut(mode, typed));
                Vec::new()
            }
            Capture::ModeKey(mode, target) => {
                // `Escape` cannot be bound in a mode: keep waiting.
                if shortcut.is_escape() {
                    self.capturing = Some(Capture::ModeKey(mode, target));
                    return Vec::new();
                }
                match model.add_mode_key(&mode, shortcut, &target) {
                    Ok(changes) => changes,
                    Err(other) => {
                        self.modes_ui.conflict = Some(ModeConflict {
                            mode,
                            shortcut,
                            target,
                            other,
                        });
                        Vec::new()
                    }
                }
            }
            Capture::Field(field) => {
                let mut changes = Vec::new();
                self.write_input(model, field, Input::Text(shortcut.label()), &mut changes);
                changes
            }
            Capture::Search => {
                let bindings: Vec<Binding> = model
                    .binding_rows()
                    .into_iter()
                    .filter(|(_, shortcuts)| shortcuts.contains(&KeySequence::from(shortcut)))
                    .map(|(binding, _)| binding)
                    .collect();
                let kept = bindings.clone();
                self.set_filter(ShortcutFilter::Shortcut { shortcut, bindings }, kept);
                Vec::new()
            }
        }
    }

    /// Binds the captured `shortcut` to `binding`, or records what it conflicts with.
    fn bind(
        &mut self,
        model: &SettingsModel,
        binding: Binding,
        shortcut: KeySequence,
    ) -> Vec<Change> {
        match model.add_shortcut(binding.clone(), shortcut.clone()) {
            Ok(changes) => {
                self.mark_added(shortcut);
                changes
            }
            Err(other) => {
                self.conflict = Some(Conflict {
                    binding,
                    shortcut,
                    other,
                });
                Vec::new()
            }
        }
    }

    /// What `conflict` says about `shortcut`, and whether it can be replaced.
    pub(super) fn conflict_message(
        lang: Lang,
        model: &SettingsModel,
        shortcut: &KeySequence,
        conflict: &ShortcutConflict,
    ) -> (Msg, bool) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let shortcut = shortcut.display_on(model.platform());
        let used_by = |action: UiText| {
            Msg::Settings(SettingsMsg::AlreadyUsedBy {
                shortcut: shortcut.clone(),
                action: action.into(),
            })
        };
        match conflict {
            ShortcutConflict::Binding(other) => (used_by(label(other.label())), true),
            ShortcutConflict::Mode(mode) => {
                let title = model.mode_title(*mode, lang).unwrap_or_default();
                (
                    used_by(label(Msg::Action(ActionMsg::SwitchToMode {
                        name: title.into(),
                    }))),
                    true,
                )
            }
            ShortcutConflict::Prefix(other) => (
                Msg::Settings(SettingsMsg::SequenceConflict {
                    shortcut: shortcut.clone(),
                    other: other.display_on(model.platform()),
                }),
                false,
            ),
        }
    }

    /// The field filtering the actions by name, then the button searching them by
    /// shortcut: it starts the capture, cancels it, or shows the shortcut found and
    /// clears the filter. `Escape` in the field clears an active filter and keeps the
    /// focus; without filter, the field only loses the focus. "Unfold all" and "Fold
    /// all" sit at the right end of the bar.
    fn filter_bar(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let kept = |filter: &ShortcutFilter| {
            filtered(model.binding_rows(), filter, lang)
                .into_iter()
                .map(|(binding, _)| binding)
        };
        let mut text = match &self.filter {
            ShortcutFilter::Text(text) => text.clone(),
            _ => String::new(),
        };
        let response = ui
            .horizontal(|ui| {
                let response = ui.add(
                    TextEdit::singleline(&mut text)
                        .hint_text(label(Msg::Settings(SettingsMsg::FilterActions)))
                        .desired_width(FIELD_WIDTH),
                );
                if self.capturing == Some(Capture::Search) {
                    if ui
                        .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                        .clicked()
                    {
                        self.capturing = None;
                    }
                } else if let ShortcutFilter::Shortcut { shortcut, .. } = self.filter {
                    if ui
                        .add(chip(shortcut.display_on(model.platform())))
                        .clicked()
                    {
                        self.set_filter(ShortcutFilter::None, []);
                    }
                } else if ui
                    .show_button(label(Msg::Settings(SettingsMsg::SearchShortcut)))
                    .clicked()
                {
                    self.capturing = Some(Capture::Search);
                    self.conflict = None;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .show_button(label(Msg::Settings(SettingsMsg::FoldAll)))
                        .clicked()
                    {
                        self.fold_all();
                    }
                    if ui
                        .show_button(label(Msg::Settings(SettingsMsg::UnfoldAll)))
                        .clicked()
                    {
                        self.unfold_all(kept(&self.filter).map(|binding| Group::of(&binding)));
                    }
                });
                response
            })
            .inner;
        if self.capturing == Some(Capture::Search) {
            ui.show_label(label(Msg::Settings(SettingsMsg::PressShortcut)).weak());
        }
        if std::mem::take(&mut self.focus_filter) {
            response.request_focus();
        }
        if response.changed() {
            let filter = if text.is_empty() {
                ShortcutFilter::None
            } else {
                ShortcutFilter::Text(text)
            };
            let kept: Vec<Binding> = kept(&filter).collect();
            self.set_filter(filter, kept);
        }
        if response.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Escape))
            && self.filter != ShortcutFilter::None
        {
            self.set_filter(ShortcutFilter::None, []);
            response.request_focus();
        }
    }

    /// The filter bar, then the groups of actions, each under a heading that folds or
    /// unfolds it. An unfolded group shows one row per action kept by the filter. The
    /// columns are as wide for every group, folded or not.
    pub(super) fn shortcuts(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        self.filter_bar(ui, lang, model);
        ui.add_space(ui.spacing().item_spacing.y);
        let rows = model.binding_rows();
        let body = TextStyle::Body.resolve(ui.style());
        let width = |text: UiText, font: &FontId| {
            ui.painter()
                .layout_no_wrap(text.into(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        };
        let columns = Columns {
            label: rows
                .iter()
                .map(|(binding, _)| width(label(binding.label()), &body))
                .fold(0.0, f32::max),
            slot: rows
                .iter()
                .flat_map(|(_, shortcuts)| shortcuts)
                .map(|shortcut| chip_width(ui, &shortcut.display_on(model.platform())))
                .fold(0.0, f32::max),
            indent: ui.spacing().icon_width + ui.spacing().icon_spacing,
            row_gap: ui.spacing().item_spacing.y,
        };
        let rows = filtered(rows, &self.filter, lang);
        if rows.is_empty() {
            let empty = match self.filter {
                ShortcutFilter::Shortcut { .. } => Msg::Settings(SettingsMsg::NoActionForShortcut),
                _ => Msg::Settings(SettingsMsg::NoActionMatches),
            };
            ui.show_label(label(empty).weak());
            ui.add_space(columns.row_gap);
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        for (group, rows) in grouped(rows) {
            self.group_heading(ui, lang, group, rows.len());
            if !self.unfolded.contains(&group) {
                continue;
            }
            for (index, row) in rows.into_iter().enumerate() {
                self.action_row(ui, lang, model, row, index % 2 == 1, &columns, changes);
            }
        }
    }

    /// The heading of `group`, which shows `count` actions: the arrow, the name and the
    /// count. A click folds or unfolds the group; a group without action is weak and
    /// cannot be clicked.
    fn group_heading(&mut self, ui: &mut Ui, lang: Lang, group: Group, count: usize) {
        let name = i18n::text(lang, &group.name());
        let heading = match group {
            Group::Actions(group) => i18n::text(
                lang,
                &Msg::Settings(SettingsMsg::ActionGroupCount { group, count }),
            ),
            Group::Launches => UiText::user(format!("{} ({count})", &*name)),
        };
        // The count follows the name with the spacing and punctuation of the language:
        // the heading cut after the name, drawn weak.
        let (name, counter) = match heading.strip_prefix(name.as_str()) {
            Some(counter) => (name, UiText::user(counter)),
            None => (heading.clone(), UiText::default()),
        };
        let id = ui.scope_id().with(("action_group", group));
        let unfolded = self.unfolded.contains(&group);
        if fold_heading(ui, &self.marks, id, name, counter, unfolded, count > 0) {
            self.toggle_group(group);
        }
    }

    /// The row of an action: its label, its shortcuts in aligned slots, each removable,
    /// and the button that captures a new one right after them. The row under the
    /// pointer, or being edited, is highlighted; otherwise an `odd` row has a faint
    /// background.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one row of the list"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "egui layout of one row and its interactions"
    )]
    fn action_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        (binding, mut shortcuts): Row,
        odd: bool,
        columns: &Columns,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let row_gap = columns.row_gap;
        // The keys typed so far when this row is capturing.
        let typed = match &self.capturing {
            Some(Capture::Bind(captured, typed)) if *captured == binding => Some(typed.clone()),
            _ => None,
        };
        self.added_last(&mut shortcuts);
        let background = ui.painter().add(Shape::Noop);
        let row = Frame::NONE
            .inner_margin(Margin::symmetric(6, ROW_MARGIN))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = row_gap;
                let total = (ui.available_width() - columns.indent).max(0.0);
                let name_width = columns.label.min(total * LABEL_SHARE);
                let slots_width = (total - name_width - SHORTCUTS_GAP).max(0.0);
                let slot_width = columns.slot.min(slots_width);
                let text_offset = ui.spacing().button_padding.y;
                let top = ui.cursor().top();
                let left = ui.max_rect().left() + columns.indent;
                let mut bottom = column(ui, left, name_width, Layout::top_down(Align::Min), |ui| {
                    ui.add_space(text_offset);
                    let name = self.marks.text(label(binding.label()));
                    self.marks.wrapped(ui, name);
                });
                let slots = Layout::left_to_right(Align::Min).with_main_wrap(true);
                bottom = bottom.max(column(
                    ui,
                    left + name_width + SHORTCUTS_GAP,
                    slots_width,
                    slots,
                    |ui| {
                        for shortcut in shortcuts {
                            let chip = chip(shortcut.display_on(model.platform()))
                                .min_size(Vec2::new(slot_width, 0.0));
                            if ui
                                .add(chip)
                                .on_hover_text(label(Msg::Settings(SettingsMsg::RemoveShortcut)))
                                .clicked()
                            {
                                self.conflict = None;
                                changes.extend(model.remove_shortcut(binding.clone(), shortcut));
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
                            if square_button(ui, CHIP_REMOVE)
                                .on_hover_text(label(Msg::Terminal(TerminalMsg::Cancel)))
                                .clicked()
                            {
                                self.capturing = None;
                            }
                        } else if square_button(ui, ADD_MARK)
                            .on_hover_text(label(Msg::Settings(SettingsMsg::AddShortcutHint)))
                            .clicked()
                        {
                            self.capturing = Some(Capture::Bind(binding.clone(), Vec::new()));
                            self.conflict = None;
                        }
                    },
                ));
                if typed.is_some() {
                    let hint_top = bottom + row_gap;
                    let hint_rect = Rect::from_min_size(
                        Pos2::new(left + name_width + SHORTCUTS_GAP, hint_top),
                        Vec2::new(slots_width, 0.0),
                    );
                    let mut hint_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(hint_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    hint_ui.set_width(slots_width);
                    with_arrow(
                        hint_ui.add(
                            Label::new(
                                RichText::new(label(Msg::Settings(SettingsMsg::PressKeys))).weak(),
                            )
                            .wrap(),
                        ),
                    );
                    bottom = bottom.max(hint_ui.min_rect().bottom());
                }
                ui.advance_cursor_after_rect(Rect::from_min_max(
                    Pos2::new(left, top),
                    Pos2::new(left + total, bottom),
                ));
                let conflict = self.conflict.clone();
                if let Some(conflict) = conflict.filter(|c| c.binding == binding) {
                    ui.horizontal(|ui| {
                        ui.add_space(columns.indent);
                        ui.vertical(|ui| self.conflict_row(ui, lang, model, conflict, changes));
                    });
                }
            });
        let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), row.response.rect.y_range());
        let edited = matches!(&self.capturing, Some(Capture::Bind(captured, _)) if *captured == binding)
            || self.conflict.as_ref().is_some_and(|c| c.binding == binding);
        let visuals = ui.visuals();
        let fill = if edited || ui.rect_contains_pointer(rect) {
            visuals.selection.bg_fill.gamma_multiply(HIGHLIGHT)
        } else if odd {
            visuals.faint_bg_color
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().set(
            background,
            Shape::rect_filled(rect, visuals.widgets.noninteractive.corner_radius, fill),
        );
    }

    /// Moves the shortcuts added in this window to the end, in the order they were
    /// added.
    pub(super) fn added_last(&self, shortcuts: &mut [KeySequence]) {
        shortcuts.sort_by_key(|shortcut| {
            self.added
                .iter()
                .position(|added| added == shortcut)
                .map_or(0, |position| position + 1)
        });
    }

    /// Records `shortcut` as the last one added.
    pub(super) fn mark_added(&mut self, shortcut: impl Into<KeySequence>) {
        let shortcut = shortcut.into();
        self.added.retain(|added| *added != shortcut);
        self.added.push(shortcut);
    }

    /// "Already used by <action>" with "Replace" and "Cancel"; a sequence that starts
    /// another one is only cancelled.
    pub(super) fn conflict_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        conflict: Conflict,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let (message, replaceable) =
            Self::conflict_message(lang, model, &conflict.shortcut, &conflict.other);
        warn_label(ui, label(message));
        ui.horizontal(|ui| {
            if replaceable
                && ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Replace)))
                    .clicked()
            {
                self.conflict = None;
                self.mark_added(conflict.shortcut.clone());
                changes.extend(model.replace_shortcut(conflict.binding, conflict.shortcut));
            }
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked()
            {
                self.conflict = None;
            }
        });
    }
}
