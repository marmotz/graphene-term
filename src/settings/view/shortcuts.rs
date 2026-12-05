//! The shortcuts section: capture of a key press, conflicts and the list of bindings.

use egui::{
    Align, Color32, CursorIcon, FontId, Frame, Label, Layout, Margin, Pos2, Rect, RichText, Sense,
    Shape, TextEdit, TextStyle, Ui, UiBuilder, Vec2,
};
use nucleo_matcher::chars;
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use super::text::{Style, Texts};
use super::{
    ADD_MARK, CHIP_REMOVE, Capture, Conflict, FIELD_WIDTH, HIGHLIGHT, LABEL_SHARE, ROW_MARGIN,
    SHORTCUTS_GAP, ShortcutFilter, View, chip, chip_width, column, field_section, square_button,
    warn_label,
};
use crate::i18n::{self, Lang, Msg, SettingsSection, UiText};
use crate::input::keybindings::Shortcut;
use crate::input::{Action, ActionGroup};
use crate::settings::model::{Change, Input, SettingsModel};

/// An action of the shortcuts list and its shortcuts.
pub(super) type Row = (Action, Vec<Shortcut>);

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

/// The rows of `rows` by group, in the order of `ActionGroup::ALL`, each group keeping
/// the order of its rows; a group without row is still listed.
pub(super) fn grouped(rows: Vec<Row>) -> Vec<(ActionGroup, Vec<Row>)> {
    let mut groups: Vec<_> = ActionGroup::ALL.map(|group| (group, Vec::new())).into();
    for row in rows {
        // Every group is in `ActionGroup::ALL` (tested in `input`): no row is lost.
        if let Some((_, group_rows)) = groups.iter_mut().find(|(group, _)| *group == row.0.group())
        {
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
                .filter(|(action, _)| fold(&i18n::text(lang, &action.label())).contains(&text))
                .collect()
        }
        ShortcutFilter::Shortcut { actions, .. } => rows
            .into_iter()
            .filter(|(action, _)| actions.contains(action))
            .collect(),
    }
}

/// `text` without accents and in lower case, to compare names loosely.
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| chars::to_lower_case(chars::normalize(c)))
        .collect()
}

impl View {
    /// Takes a key press while a shortcut is captured; returns the changes to write.
    /// `Escape` alone cancels, a modifier alone keeps waiting. A shortcut captured for
    /// a shortcut field becomes its value; one captured for an action is bound to it, or waits for "Replace" or "Cancel" when bound to
    /// another one; a shortcut searched for narrows the list to its actions and writes
    /// nothing.
    pub fn captured_key(
        &mut self,
        model: &SettingsModel,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
    ) -> Vec<Change> {
        let Some(capture) = self.capturing else {
            return Vec::new();
        };
        let section = match capture {
            Capture::Field(field) => field_section(field),
            Capture::Bind(_) | Capture::Search => SettingsSection::KeyboardShortcuts,
        };
        if model.locked(section).is_some()
            || (mods.is_empty() && *key == Key::Named(NamedKey::Escape))
        {
            self.capturing = None;
            return Vec::new();
        }
        let Some(shortcut) = Shortcut::from_event(key, physical, mods) else {
            return Vec::new();
        };
        self.capturing = None;
        let action = match capture {
            Capture::Bind(action) => action,
            Capture::Field(field) => {
                let mut changes = Vec::new();
                self.write_input(model, field, Input::Text(shortcut.label()), &mut changes);
                return changes;
            }
            Capture::Search => {
                let actions: Vec<Action> = model
                    .shortcut_rows()
                    .into_iter()
                    .filter(|(_, shortcuts)| shortcuts.contains(&shortcut))
                    .map(|(action, _)| action)
                    .collect();
                let kept = actions.clone();
                self.set_filter(ShortcutFilter::Shortcut { shortcut, actions }, kept);
                return Vec::new();
            }
        };
        match model.add_shortcut(action, shortcut) {
            Ok(changes) => {
                self.mark_added(shortcut);
                changes
            }
            Err(other) => {
                self.conflict = Some(Conflict {
                    action,
                    shortcut,
                    other,
                });
                Vec::new()
            }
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
            filtered(model.shortcut_rows(), filter, lang)
                .into_iter()
                .map(|(action, _)| action)
        };
        let mut text = match &self.filter {
            ShortcutFilter::Text(text) => text.clone(),
            _ => String::new(),
        };
        let response = ui
            .horizontal(|ui| {
                let response = ui.add(
                    TextEdit::singleline(&mut text)
                        .hint_text(label(Msg::FilterActions))
                        .desired_width(FIELD_WIDTH),
                );
                if self.capturing == Some(Capture::Search) {
                    if ui.show_button(label(Msg::Cancel)).clicked() {
                        self.capturing = None;
                    }
                } else if let ShortcutFilter::Shortcut { shortcut, .. } = self.filter {
                    if ui.add(chip(&shortcut.label())).clicked() {
                        self.set_filter(ShortcutFilter::None, []);
                    }
                } else if ui.show_button(label(Msg::SearchShortcut)).clicked() {
                    self.capturing = Some(Capture::Search);
                    self.conflict = None;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.show_button(label(Msg::FoldAll)).clicked() {
                        self.fold_all();
                    }
                    if ui.show_button(label(Msg::UnfoldAll)).clicked() {
                        self.unfold_all(kept(&self.filter).map(Action::group));
                    }
                });
                response
            })
            .inner;
        if self.capturing == Some(Capture::Search) {
            ui.show_label(label(Msg::PressShortcut).weak());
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
            let kept: Vec<Action> = kept(&filter).collect();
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
        let rows = model.shortcut_rows();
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
                .map(|(action, _)| width(label(action.label()), &body))
                .fold(0.0, f32::max),
            slot: rows
                .iter()
                .flat_map(|(_, shortcuts)| shortcuts)
                .map(|shortcut| chip_width(ui, &shortcut.label()))
                .fold(0.0, f32::max),
            indent: ui.spacing().icon_width + ui.spacing().icon_spacing,
            row_gap: ui.spacing().item_spacing.y,
        };
        let rows = filtered(rows, &self.filter, lang);
        if rows.is_empty() {
            let empty = match self.filter {
                ShortcutFilter::Shortcut { .. } => Msg::NoActionForShortcut,
                _ => Msg::NoActionMatches,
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
    fn group_heading(&mut self, ui: &mut Ui, lang: Lang, group: ActionGroup, count: usize) {
        let name = i18n::text(lang, &Msg::ActionGroup(group));
        let heading = i18n::text(lang, &Msg::ActionGroupCount { group, count });
        // The count follows the name with the spacing and punctuation of the language:
        // the heading cut after the name, drawn weak.
        let (name, counter) = match heading.strip_prefix(name.as_str()) {
            Some(counter) => (name, UiText::user(counter)),
            None => (heading.clone(), UiText::default()),
        };
        let background = ui.painter().add(Shape::Noop);
        let heading = Frame::NONE
            .inner_margin(Margin::symmetric(6, ROW_MARGIN))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // The whole heading is one button: its texts show no text cursor.
                    ui.style_mut().interaction.selectable_labels = false;
                    ui.spacing_mut().item_spacing.x = ui.spacing().icon_spacing;
                    let side = Vec2::splat(ui.spacing().icon_width);
                    let (icon, _) = ui.allocate_exact_size(side, Sense::hover());
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if count == 0 {
                        ui.show_label(name.weak());
                    } else {
                        ui.show_label(name.strong());
                    }
                    ui.show_label(counter.weak());
                    icon
                })
                .inner
            });
        let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), heading.response.rect.y_range());
        let sense = if count == 0 {
            Sense::hover()
        } else {
            Sense::click()
        };
        let mut response = ui.interact(rect, ui.scope_id().with(("action_group", group)), sense);
        if count > 0 {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if response.clicked() {
            self.toggle_group(group);
        }
        let unfolded = count > 0 && self.unfolded.contains(&group);
        let visuals = ui.visuals();
        let fill = if count > 0 && response.hovered() {
            visuals.selection.bg_fill.gamma_multiply(HIGHLIGHT)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().set(
            background,
            Shape::rect_filled(rect, visuals.widgets.noninteractive.corner_radius, fill),
        );
        response.rect = heading.inner;
        egui::collapsing_header::paint_default_icon(
            ui,
            if unfolded { 1.0 } else { 0.0 },
            &response,
        );
    }

    /// The row of an action: its label, its shortcuts in aligned slots, each removable,
    /// and the button that captures a new one right after them. The row under the
    /// pointer, or being edited, is highlighted; otherwise an `odd` row has a faint
    /// background.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one row of the list"
    )]
    fn action_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        (action, mut shortcuts): (Action, Vec<Shortcut>),
        odd: bool,
        columns: &Columns,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let row_gap = columns.row_gap;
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
                    ui.add(Label::new(label(action.label())).wrap());
                });
                let slots = Layout::left_to_right(Align::Min).with_main_wrap(true);
                bottom = bottom.max(column(
                    ui,
                    left + name_width + SHORTCUTS_GAP,
                    slots_width,
                    slots,
                    |ui| {
                        for shortcut in shortcuts {
                            let chip = chip(&shortcut.label()).min_size(Vec2::new(slot_width, 0.0));
                            if ui
                                .add(chip)
                                .on_hover_text(label(Msg::RemoveShortcut))
                                .clicked()
                            {
                                self.conflict = None;
                                changes.extend(model.remove_shortcut(action, shortcut));
                            }
                        }
                        if self.capturing == Some(Capture::Bind(action)) {
                            if square_button(ui, CHIP_REMOVE)
                                .on_hover_text(label(Msg::Cancel))
                                .clicked()
                            {
                                self.capturing = None;
                            }
                        } else if square_button(ui, ADD_MARK)
                            .on_hover_text(label(Msg::AddShortcutHint))
                            .clicked()
                        {
                            self.capturing = Some(Capture::Bind(action));
                            self.conflict = None;
                        }
                    },
                ));
                if self.capturing == Some(Capture::Bind(action)) {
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
                    hint_ui.add(Label::new(RichText::new(label(Msg::PressShortcut)).weak()).wrap());
                    bottom = bottom.max(hint_ui.min_rect().bottom());
                }
                ui.advance_cursor_after_rect(Rect::from_min_max(
                    Pos2::new(left, top),
                    Pos2::new(left + total, bottom),
                ));
                if let Some(conflict) = self.conflict.filter(|c| c.action == action) {
                    ui.horizontal(|ui| {
                        ui.add_space(columns.indent);
                        ui.vertical(|ui| self.conflict_row(ui, lang, model, conflict, changes));
                    });
                }
            });
        let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), row.response.rect.y_range());
        let edited = self.capturing == Some(Capture::Bind(action))
            || self.conflict.is_some_and(|c| c.action == action);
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
    pub(super) fn added_last(&self, shortcuts: &mut [Shortcut]) {
        shortcuts.sort_by_key(|shortcut| {
            self.added
                .iter()
                .position(|added| added == shortcut)
                .map_or(0, |position| position + 1)
        });
    }

    /// Records `shortcut` as the last one added.
    pub(super) fn mark_added(&mut self, shortcut: Shortcut) {
        self.added.retain(|added| *added != shortcut);
        self.added.push(shortcut);
    }

    /// "Already used by <action>" with "Replace" and "Cancel".
    pub(super) fn conflict_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        conflict: Conflict,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        warn_label(
            ui,
            label(Msg::AlreadyUsedBy {
                shortcut: conflict.shortcut.label(),
                action: label(conflict.other.label()).into(),
            }),
        );
        ui.horizontal(|ui| {
            if ui.show_button(label(Msg::Replace)).clicked() {
                self.conflict = None;
                self.mark_added(conflict.shortcut);
                changes.extend(model.replace_shortcut(conflict.action, conflict.shortcut));
            }
            if ui.show_button(label(Msg::Cancel)).clicked() {
                self.conflict = None;
            }
        });
    }
}
