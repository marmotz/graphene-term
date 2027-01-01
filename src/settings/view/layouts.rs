//! The layouts section: the default layout, the list of layouts, then a scaled preview of
//! the selected one, where its tabs and panes are edited.

use std::collections::BTreeMap;

use egui::{
    Align2, Button, ComboBox, CursorIcon, Grid, Painter, Pos2, Rect, Sense, StrokeKind, TextEdit,
    TextStyle, Ui, Vec2,
};

use super::marks::Marks;
use super::naming::{Choice, naming_row, remembered_field};
use super::profiles::{arrow_button, join_command, name_list, non_empty, split_command};
use super::trigger_editor::{color32, swatch};
use super::{Edits, FIELD_WIDTH, HINT_GAP, ROW_GAP, View, error_label, group, square_button};
use crate::config::edit::layouts::{self as edit, LayoutDraft, LayoutOp};
use crate::config::edit::profiles::ProfileValue;
use crate::config::layouts::{LayoutTab, LeafSpec};
use crate::i18n::{
    self, ActionMsg, Lang, LayoutMsg, Msg, ProfileMsg, SettingsGroup, SettingsMsg, TerminalMsg,
    UiText,
};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::SettingsModel;
use crate::terminal::layout::{CellSize, Rect as PaneRect};
use crate::theme::NameError;
use crate::theme::palette::Palette;
use crate::theme::tab_color::{NamedTabColor, TabColor, TabColorChoice};
use crate::workspace::tree::{Axis, Geometry, Node, NodePath};

/// Width of the list of layouts, beside the editor of the selected one.
const LIST_WIDTH: f32 = 160.0;
/// Space between the list and the editor.
const LIST_GAP: f32 = 20.0;
/// Largest size of the preview, in points.
const PREVIEW: Vec2 = Vec2::new(520.0, 280.0);
/// The cell of the preview, which gives the smallest pane it can hold.
const PREVIEW_CELL: CellSize = CellSize {
    width: 3.0,
    height: 6.0,
};
/// Thickness of a divider of the preview.
const PREVIEW_DIVIDER: f32 = 6.0;
/// Width of a field of an environment variable name.
const VARIABLE_WIDTH: f32 = 140.0;
/// Width of the field of a free `#rrggbb` color.
const COLOR_WIDTH: f32 = 80.0;

const REMOVE: &str = "\u{00d7}";

/// What is selected and pending in the section.
#[derive(Debug, Default)]
pub(super) struct LayoutsUi {
    /// The layout shown; the first one when unset or gone.
    selected: Option<String>,
    tab: usize,
    /// The selected pane of the tab, by rank, depth first.
    pane: usize,
    naming: Option<Naming>,
    confirm_delete: bool,
    /// Text of the fields being edited, until the files are read again.
    texts: BTreeMap<String, String>,
    /// The environment variable being added: name and value.
    new_variable: (String, String),
    /// The name of the group being added.
    new_group: String,
    /// The divider being dragged and the ratio it gives its split.
    dragging: Option<(NodePath, f32)>,
}

#[derive(Debug)]
struct Naming {
    action: NameAction,
    text: String,
    error: Option<NameError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameAction {
    New,
    /// The window open is saved under the name.
    Save,
    Rename,
}

/// A click of the editor, applied once the fields are read: they belong to the pane
/// selected before it.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    SelectTab(usize),
    SelectPane(usize),
    AddTab,
    RemoveTab,
    MoveTab { left: bool },
    ShowFirst(bool),
    Split(Axis),
    RemovePane,
    Ratio(NodePath, f32),
    Focus(bool),
    Profile(Option<String>),
    Color(Option<TabColor>),
    Icon(Option<TabIcon>),
    Group(Option<String>),
    NewGroup(String),
    RenameGroup { from: String, to: String },
    GroupColor(String, TabColor),
    CollapseGroup(String, bool),
    RemoveGroup(String),
}

impl LayoutsUi {
    /// Drops what is pending when the section is left; the selected layout stays.
    pub fn clear(&mut self) {
        *self = Self {
            selected: self.selected.take(),
            tab: self.tab,
            pane: self.pane,
            ..Self::default()
        };
    }

    /// Dismisses what is pending, for `Escape`; `false` when nothing was.
    pub fn escape(&mut self) -> bool {
        self.naming.take().is_some() || std::mem::take(&mut self.confirm_delete)
    }

    /// Shows the fields as the files have them again.
    pub fn reset_inputs(&mut self) {
        self.texts.clear();
    }

    fn select(&mut self, name: String) {
        if self.selected.as_ref() != Some(&name) {
            *self = Self {
                selected: Some(name),
                ..Self::default()
            };
        }
    }

    /// Selects the pane `pane` of the tab `tab`, dropping what was typed for another.
    fn show(&mut self, tab: usize, pane: usize) {
        if (tab, pane) != (self.tab, self.pane) {
            self.texts.clear();
            self.new_variable = Default::default();
            self.new_group.clear();
            (self.tab, self.pane) = (tab, pane);
        }
    }

    /// A single line field holding `current`; returns the typed text once the field
    /// loses focus, when it differs.
    fn text(
        &mut self,
        ui: &mut Ui,
        id: &str,
        current: &str,
        example: UiText,
        width: f32,
    ) -> Option<String> {
        let salt = ("layouts_text", &self.selected, self.tab, self.pane, id);
        remembered_field(ui, &mut self.texts, id, salt, current, example, width)
    }

    /// The name field of a new, saved or renamed layout; `Enter` confirms.
    fn naming_row(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel, edits: &mut Edits) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let error = naming.error.map(|error| match error {
            NameError::Taken => Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::NameTaken)),
            other => Msg::Settings(SettingsMsg::ProfileNameError(other)),
        });
        match naming_row(ui, lang, &mut naming.text, LIST_WIDTH, error) {
            Some(Choice::Cancel) => self.naming = None,
            Some(Choice::Confirm) => self.confirm_naming(model, edits),
            None => {}
        }
    }

    /// Takes the typed name: a valid one gives its operation and is selected, a refused
    /// one stays shown with its error.
    fn confirm_naming(&mut self, model: &SettingsModel, edits: &mut Edits) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let from = self.selected.clone().unwrap_or_default();
        if naming.action == NameAction::Rename && from == naming.text.trim() {
            self.naming = None;
            return;
        }
        let name = match model.new_layout_name(&naming.text) {
            Ok(name) => name,
            Err(error) => {
                naming.error = Some(error);
                return;
            }
        };
        match naming.action {
            NameAction::New => edits.layout_ops.push(LayoutOp::Create(name.clone())),
            NameAction::Save => edits.save_layout = Some(name.clone()),
            NameAction::Rename => edits.layout_ops.push(LayoutOp::Rename {
                from,
                to: name.clone(),
            }),
        }
        self.select(name);
        self.naming = None;
    }

    /// The confirmation of the deletion of the selected layout.
    fn delete_row(&mut self, ui: &mut Ui, lang: Lang, ops: &mut Vec<LayoutOp>) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let Some(name) = self.selected.clone().filter(|_| self.confirm_delete) else {
            return;
        };
        super::warn_label(
            ui,
            label(Msg::Settings(SettingsMsg::ConfirmDeleteLayout {
                name: name.clone(),
            })),
        );
        ui.horizontal(|ui| {
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                .clicked()
            {
                ops.push(LayoutOp::Delete(name));
                self.confirm_delete = false;
                self.selected = None;
                self.texts.clear();
            }
            if ui
                .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                .clicked()
            {
                self.confirm_delete = false;
            }
        });
        ui.add_space(HINT_GAP);
    }

    fn start_naming(&mut self, action: NameAction, text: String) {
        self.confirm_delete = false;
        self.naming = Some(Naming {
            action,
            text,
            error: None,
        });
    }

    /// The tabs of the layout, the selected one's title and order, the preview, then the
    /// fields of the selected pane.
    fn editor(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        marks: &Marks,
        draft: &mut LayoutDraft,
    ) {
        let label =
            |msg: LayoutMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::LayoutEditor(msg)));
        if draft.layout.tabs.is_empty() {
            // A file without tab: give it one to edit.
            draft.add_tab();
        }
        let tabs = draft.layout.tabs.len();
        let tab = self.tab.min(tabs - 1);
        let panes = edit::leaves(&draft.layout.tabs[tab].tree).len();
        self.show(tab, self.pane.min(panes - 1));
        let mut actions = Vec::new();

        tab_row(ui, lang, draft, tab, &mut actions);

        ui.horizontal(|ui| {
            marks.label(ui, marks.text(label(LayoutMsg::TabTitle)));
            let title = draft.layout.tabs[tab].title.clone().unwrap_or_default();
            if let Some(typed) = self.text(
                ui,
                "title",
                &title,
                label(LayoutMsg::TabTitleExample),
                LIST_WIDTH,
            ) {
                let typed = typed.trim();
                draft.layout.tabs[tab].title = (!typed.is_empty()).then(|| typed.to_owned());
            }
            for (left, enabled, hint) in [
                (true, tab > 0, LayoutMsg::MoveTabLeft),
                (false, tab + 1 < tabs, LayoutMsg::MoveTabRight),
            ] {
                let clicked = ui
                    .add_enabled_ui(enabled, |ui| {
                        arrow_button(ui, left).on_hover_text(label(hint)).clicked()
                    })
                    .inner;
                if clicked {
                    actions.push(Action::MoveTab { left });
                }
            }
            if ui
                .add_enabled(tabs > 1, Button::new(label(LayoutMsg::RemoveTab)))
                .clicked()
            {
                actions.push(Action::RemoveTab);
            }
        });
        let mut first = draft.layout.tabs[tab].active;
        if marks
            .checkbox(ui, &mut first, marks.text(label(LayoutMsg::TabShown)))
            .changed()
        {
            actions.push(Action::ShowFirst(first));
        }
        ui.add_space(HINT_GAP);
        self.tab_fields(ui, lang, model, marks, draft, &mut actions);
        ui.add_space(HINT_GAP);

        self.preview(ui, lang, &draft.layout.tabs[tab], &mut actions);
        marks.label(ui, marks.text(label(LayoutMsg::Hint)).weak().small());
        ui.add_space(HINT_GAP);

        let geometry = preview_geometry(preview_size(ui));
        let tree = edit::tree(&draft.layout.tabs[tab].tree);
        ui.horizontal(|ui| {
            for (axis, text) in [
                (Axis::Horizontal, LayoutMsg::SplitRight),
                (Axis::Vertical, LayoutMsg::SplitDown),
            ] {
                // Refused below the smallest pane, as in the terminal.
                let fits = tree.leaves().get(self.pane).is_some_and(|&id| {
                    let mut tried = tree.clone();
                    let new = crate::terminal::PaneId(u64::MAX);
                    tried.split(id, axis, new, geometry)
                });
                if ui.add_enabled(fits, Button::new(label(text))).clicked() {
                    actions.push(Action::Split(axis));
                }
            }
            let several = tree.leaves().len() > 1;
            if ui
                .add_enabled(several, Button::new(label(LayoutMsg::RemovePane)))
                .clicked()
            {
                actions.push(Action::RemovePane);
            }
        });
        ui.add_space(HINT_GAP);
        self.pane_fields(ui, lang, model, marks, draft, &mut actions);

        for action in actions {
            self.apply(draft, action);
        }
    }

    fn apply(&mut self, draft: &mut LayoutDraft, action: Action) {
        let (tab, pane) = (self.tab, self.pane);
        match action {
            Action::SelectTab(index) => self.show(index, 0),
            Action::SelectPane(rank) => self.show(tab, rank),
            Action::AddTab => {
                let added = draft.add_tab();
                self.show(added, 0);
            }
            Action::RemoveTab => {
                draft.remove_tab(tab);
                self.texts.clear();
                self.pane = 0;
                self.tab = tab.min(draft.layout.tabs.len() - 1);
            }
            Action::MoveTab { left } => {
                self.tab = draft.move_tab(tab, left);
                self.texts.clear();
            }
            Action::ShowFirst(true) => draft.set_active(tab),
            Action::ShowFirst(false) => draft.layout.tabs[tab].active = false,
            Action::Split(axis) => {
                edit::split(&mut draft.layout.tabs[tab].tree, pane, axis);
                // The new pane, after the split one.
                self.show(tab, pane + 1);
            }
            Action::RemovePane => {
                edit::remove_pane(&mut draft.layout.tabs[tab].tree, pane);
                self.texts.clear();
                self.pane = pane.saturating_sub(1);
            }
            Action::Ratio(path, ratio) => {
                edit::set_ratio(&mut draft.layout.tabs[tab].tree, &path, ratio);
            }
            Action::Focus(focused) => {
                edit::set_focus(&mut draft.layout.tabs[tab].tree, focused.then_some(pane))
            }
            Action::Profile(profile) => {
                if let Some(leaf) = edit::leaf_mut(&mut draft.layout.tabs[tab].tree, pane) {
                    leaf.profile = profile;
                }
            }
            Action::Color(color) => {
                draft.layout.tabs[tab].color = color;
                self.texts.remove("color");
            }
            Action::Icon(icon) => draft.layout.tabs[tab].icon = icon,
            Action::Group(name) => {
                draft.set_group(tab, name);
                self.forget_group_texts();
            }
            Action::NewGroup(name) => {
                if draft.new_group(tab, &name) {
                    self.new_group.clear();
                    self.forget_group_texts();
                }
            }
            Action::RenameGroup { from, to } => {
                draft.rename_group(&from, &to);
                self.forget_group_texts();
            }
            Action::GroupColor(name, color) => {
                if let Some(group) = draft.layout.groups.iter_mut().find(|g| g.name == name) {
                    group.color = Some(color);
                    self.texts.remove("group.color");
                }
            }
            Action::CollapseGroup(name, collapsed) => {
                if let Some(group) = draft.layout.groups.iter_mut().find(|g| g.name == name) {
                    group.collapsed = collapsed;
                }
            }
            Action::RemoveGroup(name) => {
                draft.remove_group(&name);
                self.forget_group_texts();
            }
        }
    }

    fn forget_group_texts(&mut self) {
        self.texts.remove("group.name");
        self.texts.remove("group.color");
    }

    /// The color, icon and group of the selected tab, then the settings of that group.
    fn tab_fields(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        marks: &Marks,
        draft: &LayoutDraft,
        actions: &mut Vec<Action>,
    ) {
        let action = |msg: ActionMsg| i18n::text(lang, &Msg::Action(msg));
        let label =
            |msg: LayoutMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::LayoutEditor(msg)));
        let palette = model.active_palette();
        let tab = &draft.layout.tabs[self.tab];
        let group = tab.group.as_ref().and_then(|name| {
            let mut groups = draft.layout.groups.iter().enumerate();
            groups.find(|(_, group)| &group.name == name)
        });
        Grid::new("layout_tab_fields")
            .num_columns(2)
            .spacing([16.0, ROW_GAP * 2.0])
            .show(ui, |ui| {
                marks.label(ui, marks.text(action(ActionMsg::TabColorMenu)));
                if let Some(color) = self.color_field(ui, lang, &palette, "color", tab.color, true)
                {
                    actions.push(Action::Color(color));
                }
                ui.end_row();

                marks.label(ui, marks.text(action(ActionMsg::TabIconMenu)));
                icon_list(ui, lang, tab.icon, actions);
                ui.end_row();

                marks.label(ui, marks.text(action(ActionMsg::TabGroupMenu)));
                ui.horizontal(|ui| {
                    let names: Vec<String> =
                        draft.layout.groups.iter().map(|g| g.name.clone()).collect();
                    let current = tab.group.clone().unwrap_or_default();
                    let unset = || label(LayoutMsg::NoGroup);
                    if let Some(picked) = name_list(ui, "layout_tab_group", &current, unset, &names)
                    {
                        actions.push(Action::Group((!picked.is_empty()).then_some(picked)));
                    }
                });
                ui.end_row();

                ui.show_label(UiText::default());
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.new_group)
                            .hint_text(label(LayoutMsg::NewGroupName))
                            .desired_width(VARIABLE_WIDTH),
                    );
                    let named = !self.new_group.trim().is_empty();
                    if ui
                        .add_enabled(named, Button::new(action(ActionMsg::NewTabGroup)))
                        .clicked()
                    {
                        actions.push(Action::NewGroup(self.new_group.clone()));
                    }
                });
                ui.end_row();

                let Some((rank, group)) = group else {
                    return;
                };
                marks.label(ui, marks.text(label(LayoutMsg::GroupName)));
                let example = UiText::default();
                if let Some(to) = self.text(ui, "group.name", &group.name, example, LIST_WIDTH) {
                    let from = group.name.clone();
                    actions.push(Action::RenameGroup { from, to });
                }
                ui.end_row();

                marks.label(ui, marks.text(label(LayoutMsg::GroupColor)));
                let shown = Some(group.shown_color(rank));
                if let Some(Some(color)) =
                    self.color_field(ui, lang, &palette, "group.color", shown, false)
                {
                    actions.push(Action::GroupColor(group.name.clone(), color));
                }
                ui.end_row();

                ui.show_label(UiText::default());
                ui.horizontal(|ui| {
                    let mut collapsed = group.collapsed;
                    let text = marks.text(label(LayoutMsg::GroupCollapsed));
                    if marks.checkbox(ui, &mut collapsed, text).changed() {
                        actions.push(Action::CollapseGroup(group.name.clone(), collapsed));
                    }
                    if ui.show_button(action(ActionMsg::UngroupTabs)).clicked() {
                        actions.push(Action::RemoveGroup(group.name.clone()));
                    }
                });
                ui.end_row();
            });
    }

    /// The list of the colors, with the field of a free one. `optional` adds the entry
    /// giving no color. Returns the color picked or typed.
    fn color_field(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        palette: &Palette,
        id: &str,
        current: Option<TabColor>,
        optional: bool,
    ) -> Option<Option<TabColor>> {
        let entry = |color: Option<TabColor>| {
            let choice = match color {
                None => TabColorChoice::Default,
                Some(TabColor::Named(named)) => TabColorChoice::Named(named),
                Some(TabColor::Custom(_)) => TabColorChoice::Custom,
            };
            i18n::text(lang, &Msg::Action(ActionMsg::TabColorName(choice)))
        };
        let custom = match current {
            Some(TabColor::Custom(rgb)) => rgb,
            // A free color starts from the one shown, else from the red of the theme.
            _ => current
                .unwrap_or(TabColor::Named(NamedTabColor::Red))
                .resolve(palette),
        };
        let choices = std::iter::once(None)
            .filter(|_| optional)
            .chain(NamedTabColor::ALL.map(|named| Some(TabColor::Named(named))))
            .chain([Some(TabColor::Custom(custom))]);
        let mut picked = None;
        ui.horizontal(|ui| {
            let fill = |color: TabColor| color32(color.resolve(palette));
            ComboBox::from_id_salt(("layout_color", id))
                .width(LIST_WIDTH)
                .selected_text(entry(current))
                .show_ui(ui, |ui| {
                    for choice in choices {
                        ui.horizontal(|ui| {
                            swatch(ui, choice.map(fill).unwrap_or_default());
                            if ui
                                .show_selectable(choice == current, entry(choice))
                                .clicked()
                                && choice != current
                            {
                                picked = Some(choice);
                            }
                        });
                    }
                });
            if let Some(TabColor::Custom(_)) = current {
                let written = current.map(|color| color.to_string()).unwrap_or_default();
                let example = UiText::user("#rrggbb".to_owned());
                if let Some(typed) = self.text(ui, id, &written, example, COLOR_WIDTH) {
                    picked = typed.trim().parse().ok().map(Some).or(picked);
                }
                if let Some(typed) = self.texts.get(id)
                    && typed.trim().parse::<TabColor>().is_err()
                {
                    error_label(
                        ui,
                        i18n::text(lang, &Msg::Action(ActionMsg::TabColorInvalid)),
                    );
                }
            }
            if let Some(color) = current {
                swatch(ui, fill(color));
            }
        });
        picked
    }

    /// The panes of `tab` at scale: a click selects one, a drag of a border moves it.
    fn preview(&mut self, ui: &mut Ui, lang: Lang, tab: &LayoutTab, actions: &mut Vec<Action>) {
        let (area, _) = ui.allocate_exact_size(preview_size(ui), Sense::hover());
        let geometry = preview_geometry(area.size());
        let offset = area.min.to_vec2();
        let mut tree = edit::tree(&tab.tree);
        if let Some((path, ratio)) = &self.dragging {
            with_ratio(&mut tree, path, *ratio);
        }
        let layout = tree.layout(geometry);
        let leaves = edit::leaves(&tab.tree);
        let id = ui.scope_id().with("layout_preview");
        let painter = ui.painter_at(area);
        for (rank, (_, rect)) in layout.panes.iter().enumerate() {
            let rect = to_egui(*rect).translate(offset);
            let response = ui.interact(rect, id.with(("pane", rank)), Sense::click());
            if response.clicked() {
                actions.push(Action::SelectPane(rank));
            }
            let selected = rank == self.pane;
            let visuals = ui.visuals();
            let fill = if selected {
                visuals.selection.bg_fill.gamma_multiply(0.35)
            } else {
                visuals.faint_bg_color
            };
            let stroke = if selected {
                visuals.selection.stroke
            } else if response.hovered() {
                visuals.widgets.hovered.bg_stroke
            } else {
                visuals.widgets.noninteractive.bg_stroke
            };
            painter.rect(rect, 3.0, fill, stroke, StrokeKind::Inside);
            if let Some(leaf) = leaves.get(rank) {
                pane_texts(ui, &painter.with_clip_rect(rect), lang, rect, leaf);
            }
        }
        for (index, divider) in layout.dividers.iter().enumerate() {
            let rect = to_egui(divider.rect).translate(offset);
            let response = ui.interact(rect, id.with(("divider", index)), Sense::drag());
            let axis = divider.axis;
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(match axis {
                    Axis::Horizontal => CursorIcon::ResizeHorizontal,
                    Axis::Vertical => CursorIcon::ResizeVertical,
                });
                painter.rect_filled(rect, 0.0, ui.visuals().selection.bg_fill);
            }
            if response.dragged()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let pointer: Pos2 = pointer - offset;
                let position = match axis {
                    Axis::Horizontal => pointer.x,
                    Axis::Vertical => pointer.y,
                };
                let mut moved = edit::tree(&tab.tree);
                moved.set_divider(&divider.node_path, position, geometry);
                if let Some(Node::Split { ratio, .. }) = moved.node(&divider.node_path) {
                    self.dragging = Some((divider.node_path.clone(), *ratio));
                }
            }
            if response.drag_stopped()
                && let Some((path, ratio)) = self.dragging.take()
            {
                actions.push(Action::Ratio(path, ratio));
            }
        }
    }

    /// The fields of the selected pane.
    fn pane_fields(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        marks: &Marks,
        draft: &mut LayoutDraft,
        actions: &mut Vec<Action>,
    ) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        let layout_label =
            |msg: LayoutMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::LayoutEditor(msg)));
        let (tab, pane) = (self.tab, self.pane);
        let Some(leaf) = edit::leaf_mut(&mut draft.layout.tabs[tab].tree, pane) else {
            return;
        };
        let mut focused = leaf.focus;
        Grid::new("layout_pane_fields")
            .num_columns(2)
            .spacing([16.0, ROW_GAP * 2.0])
            .show(ui, |ui| {
                marks.label(ui, marks.text(layout_label(LayoutMsg::PaneProfile)));
                let unset = || layout_label(LayoutMsg::DefaultPaneProfile);
                let current = leaf.profile.clone().unwrap_or_default();
                if let Some(picked) = name_list(
                    ui,
                    "layout_pane_profile",
                    &current,
                    unset,
                    model.profile_names(),
                ) {
                    actions.push(Action::Profile((!picked.is_empty()).then_some(picked)));
                }
                ui.end_row();

                marks.label(ui, marks.text(label(ProfileMsg::Command)));
                ui.vertical(|ui| {
                    let command = leaf.command.as_deref().map(join_command);
                    let command = command.unwrap_or_default();
                    let typed = self.text(
                        ui,
                        "command",
                        &command,
                        label(ProfileMsg::CommandExample),
                        FIELD_WIDTH,
                    );
                    if let Some(words) = typed.as_deref().and_then(split_command) {
                        leaf.command = (!words.is_empty()).then_some(words);
                    }
                    let shown = self.texts.get("command").unwrap_or(&command);
                    if split_command(shown).is_none() {
                        error_label(ui, label(ProfileMsg::CommandUnterminated));
                    }
                });
                ui.end_row();

                marks.label(ui, marks.text(label(ProfileMsg::Directory)));
                let cwd = leaf
                    .cwd
                    .as_ref()
                    .map(|cwd| cwd.display().to_string())
                    .unwrap_or_default();
                if let Some(typed) = self.text(
                    ui,
                    "cwd",
                    &cwd,
                    label(ProfileMsg::DirectoryExample),
                    FIELD_WIDTH,
                ) {
                    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
                    leaf.cwd = non_empty(typed).and_then(|value| match value {
                        ProfileValue::Text(text) => {
                            Some(crate::config::profiles::expand_home(&text, home.as_deref()))
                        }
                        _ => None,
                    });
                }
                ui.end_row();

                marks.label(ui, marks.text(label(ProfileMsg::Environment)));
                ui.vertical(|ui| self.variables(ui, lang, leaf));
                ui.end_row();
            });
        if marks
            .checkbox(
                ui,
                &mut focused,
                marks.text(layout_label(LayoutMsg::PaneActive)),
            )
            .changed()
        {
            actions.push(Action::Focus(focused));
        }
    }

    /// The environment variables of a pane: one row each, then the row adding one.
    fn variables(&mut self, ui: &mut Ui, lang: Lang, leaf: &mut LeafSpec) {
        let label =
            |msg: ProfileMsg| i18n::text(lang, &Msg::Settings(SettingsMsg::ProfileEditor(msg)));
        let mut removed = None;
        for (index, (variable, value)) in leaf.env.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.scope(|ui| {
                    ui.set_min_width(VARIABLE_WIDTH);
                    ui.show_label(UiText::user(variable.clone()));
                });
                let id = format!("env.{variable}");
                let width = FIELD_WIDTH - VARIABLE_WIDTH;
                if let Some(typed) = self.text(ui, &id, value, UiText::default(), width) {
                    *value = typed;
                }
                if square_button(ui, REMOVE)
                    .on_hover_text(label(ProfileMsg::RemoveValue))
                    .clicked()
                {
                    removed = Some(index);
                }
            });
        }
        if let Some(index) = removed {
            leaf.env.remove(index);
        }
        ui.horizontal(|ui| {
            let (variable, value) = &mut self.new_variable;
            ui.add(
                TextEdit::singleline(variable)
                    .hint_text(label(ProfileMsg::VariableName))
                    .desired_width(VARIABLE_WIDTH),
            );
            ui.add(
                TextEdit::singleline(value)
                    .hint_text(label(ProfileMsg::VariableValue))
                    .desired_width(FIELD_WIDTH - VARIABLE_WIDTH),
            );
            let valid = !variable.is_empty()
                && !variable.contains('=')
                && !leaf.env.iter().any(|(taken, _)| taken == variable);
            if ui
                .add_enabled(valid, Button::new(label(ProfileMsg::Add)))
                .clicked()
            {
                leaf.env
                    .push((std::mem::take(variable), std::mem::take(value)));
            }
        });
    }
}

impl View {
    pub(super) fn layouts_section(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        for message in model.section_errors(self.section) {
            error_label(ui, message);
        }
        ui.add_space(4.0);
        // The default layout governs what opens at launch: above the list.
        self.field_groups(ui, lang, model, None, &mut edits.changes, &mut edits.help);
        self.marks.title(ui, lang, SettingsGroup::LayoutList);
        group(ui, None, |ui| {
            self.layouts.body(ui, lang, model, &self.marks, edits);
        });
    }
}

impl LayoutsUi {
    fn body(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        marks: &Marks,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let names = model.layout_names();
        if self
            .selected
            .as_ref()
            .is_none_or(|selected| !names.contains(selected))
            // A layout just created, saved or renamed is selected before it is read.
            && edits.layout_ops.is_empty()
            && edits.save_layout.is_none()
            && let Some(first) = names.first()
        {
            self.select(first.clone());
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(LIST_WIDTH);
                for name in names {
                    let selected = self.selected.as_ref() == Some(name);
                    let shown = marks.text(UiText::user(name.clone()));
                    if marks.selectable(ui, selected, shown).clicked() {
                        self.select(name.clone());
                    }
                }
                if !names.is_empty() {
                    ui.add_space(HINT_GAP);
                }
                let selected = self
                    .selected
                    .clone()
                    .filter(|selected| names.contains(selected));
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::LayoutEditor(
                        LayoutMsg::New,
                    ))))
                    .clicked()
                {
                    self.start_naming(NameAction::New, String::new());
                }
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::LayoutEditor(
                        LayoutMsg::SaveWindow,
                    ))))
                    .clicked()
                {
                    self.start_naming(NameAction::Save, String::new());
                }
                if ui
                    .add_enabled(
                        selected.is_some(),
                        Button::new(label(Msg::Settings(SettingsMsg::Rename))),
                    )
                    .clicked()
                    && let Some(name) = &selected
                {
                    self.start_naming(NameAction::Rename, name.clone());
                }
                if ui
                    .add_enabled(
                        selected.is_some(),
                        Button::new(label(Msg::Settings(SettingsMsg::Delete))),
                    )
                    .clicked()
                {
                    self.naming = None;
                    self.confirm_delete = true;
                }
            });
            ui.add_space(LIST_GAP);
            ui.vertical(|ui| {
                self.naming_row(ui, lang, model, edits);
                self.delete_row(ui, lang, &mut edits.layout_ops);
                let Some(name) = self.selected.clone() else {
                    if names.is_empty() {
                        let none = label(Msg::Settings(SettingsMsg::LayoutEditor(
                            LayoutMsg::NoLayouts,
                        )));
                        ui.show_label(none.weak());
                    }
                    return;
                };
                let Some((layout, errors)) = model.layout(&name) else {
                    return;
                };
                let mut draft = LayoutDraft::new(layout.clone());
                // A file with errors would lose what they are about when written.
                for error in errors {
                    error_label(ui, error.text(lang));
                }
                let editable = errors.is_empty();
                if !editable {
                    ui.show_label(
                        label(Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::Broken))).weak(),
                    );
                }
                ui.add_enabled_ui(editable, |ui| {
                    ui.push_id(&name, |ui| self.editor(ui, lang, model, marks, &mut draft));
                });
                if editable && draft.layout != *layout {
                    edits.layout_ops.push(LayoutOp::Write { name, draft });
                }
            });
        });
    }
}

/// The tabs of the layout, then the button adding one.
fn tab_row(ui: &mut Ui, lang: Lang, draft: &LayoutDraft, tab: usize, actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        for (index, shown) in draft.layout.tabs.iter().enumerate() {
            let mut name = match &shown.title {
                Some(title) => format!("{}. {title}", index + 1),
                None => (index + 1).to_string(),
            };
            if let Some(group) = &shown.group {
                name = format!("{name} [{group}]");
            }
            if ui
                .show_selectable(index == tab, UiText::user(name))
                .clicked()
            {
                actions.push(Action::SelectTab(index));
            }
        }
        if ui
            .show_button(i18n::text(
                lang,
                &Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::AddTab)),
            ))
            .clicked()
        {
            actions.push(Action::AddTab);
        }
    });
}

/// The list of the icons of a tab, the automatic one first.
fn icon_list(ui: &mut Ui, lang: Lang, current: Option<TabIcon>, actions: &mut Vec<Action>) {
    let entry = |icon| i18n::text(lang, &Msg::Action(ActionMsg::TabIconName(icon)));
    ComboBox::from_id_salt("layout_tab_icon")
        .width(LIST_WIDTH)
        .selected_text(entry(current))
        .show_ui(ui, |ui| {
            for icon in std::iter::once(None).chain(TabIcon::ALL.map(Some)) {
                if ui.show_selectable(icon == current, entry(icon)).clicked() && icon != current {
                    actions.push(Action::Icon(icon));
                }
            }
        });
}

/// The size of the preview, narrower in a narrow window.
fn preview_size(ui: &Ui) -> Vec2 {
    Vec2::new(PREVIEW.x.min(ui.available_width()), PREVIEW.y)
}

fn preview_geometry(size: Vec2) -> Geometry {
    Geometry {
        area: PaneRect {
            x: 0.0,
            y: 0.0,
            width: size.x,
            height: size.y,
        },
        cell: PREVIEW_CELL,
        divider: PREVIEW_DIVIDER,
        title_bar: 0.0,
    }
}

fn to_egui(rect: PaneRect) -> Rect {
    Rect::from_min_size(
        Pos2::new(rect.x, rect.y),
        Vec2::new(rect.width, rect.height),
    )
}

/// Gives the split at `path` of `tree` the ratio being dragged.
fn with_ratio(tree: &mut Node, path: &[crate::workspace::tree::Branch], share: f32) {
    use crate::workspace::tree::Branch;
    let Node::Split {
        ratio,
        first,
        second,
        ..
    } = tree
    else {
        return;
    };
    match path.split_first() {
        None => *ratio = share,
        Some((Branch::First, rest)) => with_ratio(first, rest, share),
        Some((Branch::Second, rest)) => with_ratio(second, rest, share),
    }
}

/// What a pane of the preview starts: its command or profile, then its directory.
fn pane_texts(ui: &Ui, painter: &Painter, lang: Lang, rect: Rect, leaf: &LeafSpec) {
    let font = TextStyle::Small.resolve(ui.style());
    let runs = leaf
        .command
        .as_deref()
        .map(join_command)
        .or_else(|| leaf.profile.clone())
        .unwrap_or_else(|| {
            i18n::text(
                lang,
                &Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::Shell)),
            )
            .into_string()
        });
    let cwd = leaf.cwd.as_ref().map(|cwd| cwd.display().to_string());
    let active = leaf.focus.then(|| {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::LayoutEditor(LayoutMsg::PaneActive)),
        )
        .into_string()
    });
    let lines: Vec<String> = [Some(runs), cwd, active].into_iter().flatten().collect();
    let height = font.size + 4.0;
    let top = rect.center().y - height * (lines.len() as f32 - 1.0) / 2.0;
    for (index, line) in lines.into_iter().enumerate() {
        let color = if index == 0 {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        painter.text(
            Pos2::new(rect.center().x, top + index as f32 * height),
            Align2::CENTER_CENTER,
            line,
            font.clone(),
            color,
        );
    }
}

#[cfg(test)]
mod tests;
