//! egui drawing of the settings tab: the sections sidebar, the file problems at the
//! top and the selected section's fields.

mod assistant;
mod hint_patterns;
mod layouts;
mod marks;
mod modes;
mod open_rules;
mod profiles;
mod rows;
mod shortcuts;
mod snippets;
mod ssh;
mod theme_editor;
mod trigger_editor;
mod triggers;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Instant;

use alacritty_terminal::vte::ansi::Rgb;
use egui::style::ScrollAnimation;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{
    Align, Button, CentralPanel, Color32, ComboBox, FontFamily, FontId, Frame, Grid, Label, Layout,
    Margin, Panel, Pos2, Rect, RichText, ScrollArea, Sense, Slider, TextEdit, TextStyle,
    TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText,
};

use super::assistant::AssistantOp;
use super::model::{
    self, Change, FILE_CHOICE, Input, InputError, SettingsModel, ShortcutConflict,
    ShortcutGroup as Group, ThemeOp, Widget,
};
use super::search::{self, Matches, Query};
use super::snippets::SnippetOp;
use crate::config::edit::layouts::LayoutOp;
use crate::config::edit::profiles::ProfileOp;
use crate::config::edit::triggers::TriggerOp;
use crate::i18n::{self, Lang, Msg, SettingsField as Field, SettingsSection, SidebarGroup, UiText};
use crate::input::keybindings::{Binding, KeySequence, Shortcut, Target};
#[cfg(test)]
use crate::input::{Action, ActionGroup};
use crate::renderer::egui_layer::fonts;
use crate::renderer::egui_layer::search_box::{self, search_box};
use crate::renderer::egui_layer::text::{Shown, Style, Texts};
use crate::theme::{ColorKey, NameError, parse_color};
use marks::Marks;

/// Smallest width of the sections sidebar, in points: it widens for longer names.
const SIDEBAR_WIDTH: f32 = 220.0;
/// Size of the sidebar icons relative to the section names; also the width of their
/// column.
const ICON_SCALE: f32 = 2.0;
/// Space between the icon column and the section name, in points.
const ICON_GAP: f32 = 12.0;
/// Space above the title of a sidebar group, but the first, in points.
const SIDEBAR_GROUP_GAP: f32 = 12.0;
/// Horizontal margin of the settings area, in points.
const CONTENT_MARGIN: i8 = 24;
/// Space between a control of the settings grid and its hint, below it.
const ROW_GAP: f32 = 4.0;
/// Space added under a hint, before the next control: with [`ROW_GAP`], the space
/// between two fields.
const HINT_GAP: f32 = 6.0;
/// Width of the field widgets, in points.
const FIELD_WIDTH: f32 = 260.0;
/// Space between the action label and its shortcuts, in points.
const SHORTCUTS_GAP: f32 = 16.0;
/// Vertical margin of a shortcut row, in points.
const ROW_MARGIN: i8 = 3;
/// Largest share of the row width taken by the action labels, which wrap beyond it.
const LABEL_SHARE: f32 = 0.45;
/// Strength of the highlight of the shortcut row under the pointer or being edited.
const HIGHLIGHT: f32 = 0.45;
/// Width of the `#rrggbb` field of a theme color, in monospace digits: the 7
/// characters and room for the cursor and the frame.
const HEX_CHARS: f32 = 9.0;
/// Indent of the theme colors under their group heading, in points.
const COLOR_INDENT: f32 = 12.0;
/// Inner margin of the boxes of the settings, in points.
const BOX_MARGIN: i8 = 10;
/// Largest width of the content of a box, in points.
const BOX_WIDTH: f32 = 720.0;
/// Space kept above and under the text a search scrolls to, in points: its control and
/// its hint show with it.
const MATCH_MARGIN: f32 = 60.0;
/// Space under a box, in points.
const GROUP_GAP: f32 = 12.0;

/// Switches of the effects section, drawn under its lists.
const EFFECT_SWITCHES: [Field; 2] = [Field::EffectsAnimated, Field::EffectsReducedMotion];
/// Switches heading their section, above the rest and outside the boxes.
const HEAD_SWITCHES: [Field; 3] = [
    Field::QuickTerminalEnabled,
    Field::FilePaths,
    Field::AiEnabled,
];
/// Path shown in the empty field of a user shader.
const SHADER_EXAMPLE: &str = "shaders/effect.wgsl";

/// State of the view kept between frames.
#[derive(Debug, Default)]
pub struct View {
    /// Section shown in the right panel.
    pub section: SettingsSection,
    /// The text of the search field: the sidebar only shows the sections holding it.
    search: String,
    /// Whether the search field takes the focus on the next frame.
    focus_search: bool,
    /// Whether the search field had the focus at the last frame.
    search_focused: bool,
    /// What the search highlights in the frame being drawn.
    marks: Marks,
    /// The section and the search whose first match the page has scrolled to.
    scrolled_to: Option<(SettingsSection, Query)>,
    /// Text of the text and number fields being edited, until written.
    editing: BTreeMap<Field, String>,
    /// Typed values that were not written, by field.
    input_errors: BTreeMap<Field, InputError>,
    /// Effect lists switched to a user shader whose path is not written yet.
    shader_fields: BTreeSet<Field>,
    /// Slider value while it is dragged.
    sliding: BTreeMap<Field, f64>,
    /// What the next key press is captured for.
    capturing: Option<Capture>,
    /// A captured shortcut bound to another action, waiting for "Replace" or "Cancel".
    conflict: Option<Conflict>,
    /// What is pending in the modes list.
    modes_ui: modes::ModesUi,
    /// Shortcuts added in this window, oldest first, shown last in their row.
    added: Vec<KeySequence>,
    /// What the shortcuts list is narrowed to.
    filter: ShortcutFilter,
    /// Whether the shortcuts filter field takes the focus on the next frame.
    focus_filter: bool,
    /// Groups of the shortcuts list shown unfolded.
    unfolded: BTreeSet<Group>,
    /// The groups unfolded before a filter was set, given back when it is cleared.
    unfolded_before_filter: Option<BTreeSet<Group>>,
    /// The search the section was last adapted to, see [`Self::adapt`].
    adapted_to: Option<Query>,
    /// What the shortcuts list was narrowed to before the search narrowed it, given
    /// back when the search no longer does; `None` when the filter is the user's.
    filter_before_search: Option<ShortcutFilter>,
    /// The modes unfolded before a search unfolded those it finds, given back with it.
    modes_before_search: Option<BTreeSet<String>>,
    /// The color picker open in the theme editor, until it closes and its color is
    /// written.
    picking: Option<Picking>,
    /// The name of a copy or a rename of the edited theme, being typed.
    naming: Option<Naming>,
    /// Whether the deletion of the edited theme waits for its confirmation.
    confirm_delete: bool,
    /// The `#rrggbb` code of a theme color being typed, until its field loses focus.
    hex: Option<HexInput>,
    /// The recent clicks on the version label, oldest first.
    version_clicks: Vec<Instant>,
    /// What is pending in the snippets section: a name, a deletion, a snippet form.
    snippets: snippets::SnippetsUi,
    /// The rows of the open rules table of the links section.
    open_rules: open_rules::OpenRulesUi,
    /// The rows of the patterns table of the hints section.
    hint_patterns: hint_patterns::HintPatternsUi,
    /// The provider being edited in the assistant section.
    assistant: assistant::AssistantUi,
    /// The host exception being added in the SSH section.
    new_host: ssh::NewHost,
    /// What is selected and pending in the profiles section.
    profiles: profiles::ProfilesUi,
    layouts: layouts::LayoutsUi,
    /// What is pending in the triggers section.
    triggers: triggers::TriggersUi,
    /// Vertical scroll offset of the section, as drawn last.
    scroll: f32,
    /// Scroll offset to apply at the next frame.
    restore_scroll: Option<f32>,
}

/// Where the user was in the view, kept by the window while the tab is not shown.
/// Typed values and dialogs are left out, so they are dropped with the view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewMemory {
    section: SettingsSection,
    search: String,
    scroll: f32,
    filter: ShortcutFilter,
    unfolded: BTreeSet<Group>,
    unfolded_before_filter: Option<BTreeSet<Group>>,
    filter_before_search: Option<ShortcutFilter>,
    unfolded_modes: BTreeSet<String>,
    modes_before_search: Option<BTreeSet<String>>,
    /// The order of the shortcuts added, so the rows do not change.
    added: Vec<KeySequence>,
    /// The folders of the snippets section the user closed.
    closed_folders: BTreeSet<PathBuf>,
}

/// What one frame asks to write or change.
#[derive(Debug, Default, PartialEq)]
pub struct Edits {
    /// Changes to the configuration files.
    pub changes: Vec<Change>,
    /// Changes to the edited theme's file, each with the configuration changes it
    /// makes ([`SettingsModel::theme_op`]).
    pub theme_ops: Vec<(Vec<Change>, ThemeOp)>,
    /// Changes to the folders, files and snippets of the snippets section.
    pub snippet_ops: Vec<SnippetOp>,
    /// Changes to the profiles and the rules.
    pub profile_ops: Vec<ProfileOp>,
    /// Changes to the layout files.
    pub layout_ops: Vec<LayoutOp>,
    /// Changes to `triggers.toml`.
    pub trigger_ops: Vec<TriggerOp>,
    /// What the assistant section asks of the file, the keychain and the providers.
    pub assistant_ops: Vec<AssistantOp>,
    /// The name the window is to be saved under, as a layout.
    pub save_layout: Option<String>,
    /// The theme to show in the theme editor instead of the edited one.
    pub edit_theme: Option<String>,
    /// Whether to open the user themes folder.
    pub open_themes_dir: bool,
    /// The field whose help to show in the help panel.
    pub help: Option<Field>,
    /// Whether to open the version log in the help panel.
    pub open_changelog: bool,
    /// The section of the guide to show in the help panel: its page and its anchor.
    pub guide: Option<(&'static str, &'static str)>,
}

impl Edits {
    /// Whether there is nothing to write nor change.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
            && self.theme_ops.is_empty()
            && self.snippet_ops.is_empty()
            && self.profile_ops.is_empty()
            && self.layout_ops.is_empty()
            && self.trigger_ops.is_empty()
            && self.assistant_ops.is_empty()
            && self.save_layout.is_none()
            && self.edit_theme.is_none()
            && !self.open_themes_dir
    }

    /// Checks `op` on the edited theme and adds it.
    fn theme_op(&mut self, model: &SettingsModel, op: ThemeOp) -> Result<(), NameError> {
        self.theme_ops.push(model.theme_op(op)?);
        Ok(())
    }

    /// Adds `op`, which names no new theme: it cannot be refused, so an unexpected
    /// refusal is only logged.
    pub fn push_theme_op(&mut self, model: &SettingsModel, op: ThemeOp) {
        if let Err(error) = self.theme_op(model, op) {
            log::warn!("theme change refused: {error}");
        }
    }
}

/// A color picker open in the theme editor.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Picking {
    key: ColorKey,
    /// The color shown by the picker.
    color: Rgb,
    /// The color of the file when the picker opened.
    saved: Option<Rgb>,
}

/// The `#rrggbb` code of a theme color being typed, and whether it was refused.
#[derive(Debug, Clone, PartialEq)]
struct HexInput {
    key: ColorKey,
    text: String,
    invalid: bool,
}

/// Parses a typed color code, `#rrggbb` or `rrggbb`, around spaces.
fn parse_hex(text: &str) -> Option<Rgb> {
    let text = text.trim();
    if text.starts_with('#') {
        parse_color(text)
    } else {
        parse_color(&format!("#{text}"))
    }
}

/// What a typed theme name is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameAction {
    Duplicate,
    Rename,
}

/// A theme name being typed, and why the last one was refused.
#[derive(Debug, Clone, PartialEq)]
struct Naming {
    action: NameAction,
    text: String,
    error: Option<NameError>,
}

/// What the shortcuts list is narrowed to.
#[derive(Debug, Clone, Default, PartialEq)]
enum ShortcutFilter {
    #[default]
    None,
    /// Actions whose label contains this text.
    Text(String),
    /// The actions bound to `shortcut` when it was captured, frozen.
    Shortcut {
        shortcut: Shortcut,
        bindings: Vec<Binding>,
    },
}

/// What a captured key press is for.
#[derive(Debug, Clone, PartialEq)]
enum Capture {
    /// A new shortcut of this action or launch, with the keys typed so far.
    Bind(Binding, Vec<Shortcut>),
    /// The shortcut whose actions the list is narrowed to.
    Search,
    /// The value of a shortcut field.
    Field(Field),
    /// A key of this mode running this target.
    ModeKey(String, Target),
    /// A new shortcut entering this mode, with the keys typed so far.
    ModeShortcut(String, Vec<Shortcut>),
}

/// A captured shortcut that `other` keeps from being bound.
#[derive(Debug, Clone, PartialEq)]
struct Conflict {
    binding: Binding,
    shortcut: KeySequence,
    other: ShortcutConflict,
}

impl View {
    /// Where the user is, to come back to it with [`Self::restore`].
    pub fn memory(&self) -> ViewMemory {
        ViewMemory {
            section: self.section,
            search: self.search.clone(),
            scroll: self.scroll,
            filter: self.filter.clone(),
            unfolded: self.unfolded.clone(),
            unfolded_before_filter: self.unfolded_before_filter.clone(),
            filter_before_search: self.filter_before_search.clone(),
            unfolded_modes: self.modes_ui.unfolded.clone(),
            modes_before_search: self.modes_before_search.clone(),
            added: self.added.clone(),
            closed_folders: self.snippets.closed_by_user().clone(),
        }
    }

    /// A view showing what `memory` was taken from, with nothing pending. The search
    /// field takes the focus.
    pub fn restore(memory: ViewMemory) -> Self {
        let query = Query::new(&memory.search);
        let mut view = Self {
            section: memory.section,
            // The page comes back where it was, not at the first match.
            scrolled_to: query.clone().map(|query| (memory.section, query)),
            // The snippets are adapted again: only what the user closed is kept.
            adapted_to: query.filter(|_| memory.section == SettingsSection::Keyboard),
            search: memory.search,
            focus_search: true,
            scroll: memory.scroll,
            restore_scroll: Some(memory.scroll),
            filter: memory.filter,
            unfolded: memory.unfolded,
            unfolded_before_filter: memory.unfolded_before_filter,
            filter_before_search: memory.filter_before_search,
            modes_before_search: memory.modes_before_search,
            added: memory.added,
            ..Self::default()
        };
        view.modes_ui.unfolded = memory.unfolded_modes;
        view.snippets.closed = memory.closed_folders;
        view
    }

    /// Drops the typed values not written, so a reload shows the file's values.
    pub fn reset_inputs(&mut self) {
        self.editing.clear();
        self.input_errors.clear();
        self.sliding.clear();
        self.shader_fields.clear();
        self.hex = None;
        self.new_host = ssh::NewHost::default();
        self.profiles.reset_inputs();
        self.layouts.reset_inputs();
        self.triggers.clear();
    }

    /// Whether the next key press is captured as a shortcut, so it must not reach egui.
    pub fn capturing(&self) -> bool {
        self.capturing.is_some()
    }

    /// Takes an `Escape` press egui leaves alone: dismisses a pending shortcut conflict,
    /// theme name or theme deletion, or else empties the search, and returns `true`; or
    /// returns `false` when there is nothing to dismiss, so the tab is left.
    pub fn escape(&mut self) -> bool {
        self.conflict.take().is_some()
            || self.modes_ui.escape()
            || self.snippets.escape()
            || self.profiles.escape()
            || self.layouts.escape()
            || self.triggers.escape()
            || self.naming.take().is_some()
            || std::mem::take(&mut self.confirm_delete)
            || !std::mem::take(&mut self.search).is_empty()
    }

    /// Gives the focus to the search field, its text selected, on the next frame.
    pub fn focus_search(&mut self) {
        self.focus_search = true;
    }

    /// Whether the search field has the focus and is empty.
    pub fn in_empty_search(&self) -> bool {
        self.search_focused && self.search.is_empty()
    }

    /// The view previewing the triggers on the output of `source`.
    pub fn with_preview(mut self, source: Option<super::PreviewSource>) -> Self {
        self.triggers.source = source;
        self
    }

    /// Draws one frame; returns what to write.
    pub fn show(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel) -> Edits {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let mut edits = Edits::default();
        let frame = Frame::side_top_panel(ui.style()).fill(ui.visuals().faint_bg_color);
        let width = sidebar_width(ui, lang) + frame.total_margin().sum().x;
        Panel::left("settings_sections")
            .resizable(false)
            .exact_size(width.max(SIDEBAR_WIDTH))
            .frame(frame)
            .show(ui, |ui| {
                // The version stays at the bottom: the sections scroll above it in a
                // window too low for all of them.
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(8.0);
                    if version_label(ui).clicked() {
                        self.version_click(model, Instant::now(), &mut edits);
                    }
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.add_space(8.0);
                        let changed = self.search_field(ui, lang);
                        self.marks = Marks::new(Query::new(&self.search));
                        let matches = self
                            .marks
                            .query()
                            .map(|query| search::matches(model, lang, query));
                        // Only when the text changes: a setting that hides itself once
                        // changed must not take the user to another section.
                        if changed
                            && let Some(first) = matches.as_ref().and_then(Matches::first)
                            && !matches
                                .as_ref()
                                .is_some_and(|matches| matches.contains(self.section))
                            && let Some(op) = self.open_section(first)
                        {
                            edits.push_theme_op(model, op);
                        }
                        ScrollArea::vertical().show(ui, |ui| {
                            ui.add_space(8.0);
                            self.sections(ui, lang, model, matches.as_ref(), &mut edits);
                        });
                    });
                });
            });
        self.adapt(lang, model);
        let mut frame = Frame::central_panel(ui.style());
        frame.inner_margin.left = CONTENT_MARGIN;
        frame.inner_margin.right = CONTENT_MARGIN;
        CentralPanel::default().frame(frame).show(ui, |ui| {
            // An animated area keeps the target of a discarded pass and adds the next one to
            // it, past the match.
            let mut area = ScrollArea::vertical().animated(!self.must_show_match());
            if let Some(offset) = self.restore_scroll {
                area = area.vertical_scroll_offset(offset);
            }
            let output = area.show(ui, |ui| {
                file_problems(ui, lang, model, self.section);
                ui.show_heading(label(Msg::Section(self.section)));
                ui.separator();
                // The keyboard section covers two files: each block locks on its own.
                // The triggers have a file of their own.
                let locked = match self.section {
                    SettingsSection::Keyboard => None,
                    SettingsSection::Triggers => model.triggers_locked(),
                    _ => model.locked(),
                };
                let enabled = locked.is_none() && model.unavailable(self.section).is_none();
                ui.add_enabled_ui(enabled, |ui| {
                    self.section_body(ui, lang, model, &mut edits);
                });
                if let Some(rect) = self.match_to_show() {
                    let around = rect.expand2(Vec2::new(0.0, MATCH_MARGIN));
                    ui.scroll_to_rect_animation(around, None, ScrollAnimation::none());
                }
            });
            // A discarded pass has not laid out the content yet: its offset does not
            // count, and the restored one is applied again.
            if !ui.ctx().will_discard() {
                self.scroll = output.state.clamped_offset().y;
                self.restore_scroll = None;
                // A folder unfolding moves the match: scrolled to again until it is open.
                if !self.marks.is_moving() {
                    self.scrolled_to = self
                        .marks
                        .query()
                        .map(|query| (self.section, query.clone()));
                }
            }
        });
        // The sidebar, drawn first, may have left the section of the open picker.
        // A discarded pass is drawn again, and its edits with it.
        if self.section != SettingsSection::Profiles && !ui.ctx().will_discard() {
            edits.profile_ops.extend(self.finish_profile_color());
        }
        edits
    }

    /// Whether the page has yet to scroll to its first match: once per section and per
    /// search.
    fn must_show_match(&self) -> bool {
        self.marks.query().is_some_and(|query| {
            !self
                .scrolled_to
                .as_ref()
                .is_some_and(|(section, scrolled)| *section == self.section && scrolled == query)
        })
    }

    /// Where the first match of the page is, until the page has scrolled to it.
    fn match_to_show(&self) -> Option<Rect> {
        if self.must_show_match() {
            self.marks.first()
        } else {
            None
        }
    }

    /// The search field, over the sections; returns whether its text changed. `Escape`
    /// empties it and keeps the focus.
    fn search_field(&mut self, ui: &mut Ui, lang: Lang) -> bool {
        let visuals = ui.visuals();
        let colors = search_box::Colors {
            icon: visuals.weak_text_color(),
            hovered: visuals.strong_text_color(),
            hover: visuals.widgets.hovered.weak_bg_fill,
        };
        let hint = Msg::SearchPlaceholder;
        let field = search_box(ui, &mut self.search, "settings_search", lang, hint, colors);
        let response = field.response;
        let mut changed = field.cleared || response.changed();
        if std::mem::take(&mut self.focus_search) {
            response.request_focus();
            // Typing replaces the previous search.
            let mut state = TextEditState::load(ui.ctx(), response.id).unwrap_or_default();
            let end = CCursor::new(self.search.chars().count());
            let all = CCursorRange::two(CCursor::default(), end);
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), response.id);
        }
        if field.cleared {
            response.request_focus();
        }
        if response.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Escape))
            && !self.search.is_empty()
        {
            self.search.clear();
            changed = true;
            response.request_focus();
        }
        self.search_focused = response.has_focus();
        changed
    }

    /// The sections of the sidebar under the titles of their groups, or those holding a
    /// match of the search; a click shows one.
    fn sections(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        matches: Option<&Matches>,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        if matches.is_some_and(Matches::is_empty) {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(ui.spacing().button_padding.x);
                ui.show_label(label(Msg::HelpNoResults).weak());
            });
            return;
        }
        let mut first = true;
        for group in SidebarGroup::ALL {
            let mut shown = group
                .sections()
                .iter()
                .copied()
                .filter(|&section| matches.is_none_or(|matches| matches.contains(section)))
                .peekable();
            if shown.peek().is_none() {
                continue;
            }
            if !std::mem::take(&mut first) {
                ui.add_space(SIDEBAR_GROUP_GAP);
            }
            group_title(ui, self.marks.text(label(Msg::SidebarGroup(group))));
            for section in shown {
                let selected = self.section == section;
                let name = label(Msg::Section(section));
                let shown = self.marks.text(name.clone());
                let row = section_row(ui, selected, section_icon(section), &name, shown);
                if !row.clicked() || selected {
                    continue;
                }
                let op = if matches.is_some() {
                    // From the top, to scroll down to the first match.
                    self.open_section(section)
                } else {
                    self.select_section(section)
                };
                if let Some(op) = op {
                    edits.push_theme_op(model, op);
                }
            }
        }
    }

    /// Shows `section` from its top, unless shown already, without the search, which may
    /// hide it; returns the color of the open picker to write.
    pub fn show_section(&mut self, section: SettingsSection) -> Option<ThemeOp> {
        self.search.clear();
        if self.section == section {
            return None;
        }
        self.open_section(section)
    }

    /// Shows `section` from its top, see [`Self::select_section`].
    fn open_section(&mut self, section: SettingsSection) -> Option<ThemeOp> {
        self.scroll = 0.0;
        self.restore_scroll = Some(0.0);
        self.select_section(section)
    }

    /// Shows `section` and drops what was being edited in the previous one; returns
    /// the color of the open picker to write. Entering the keyboard section gives the
    /// focus to the shortcuts filter, unless a search is under way, and shows every group
    /// folded.
    fn select_section(&mut self, section: SettingsSection) -> Option<ThemeOp> {
        let op = self.finish_picking();
        self.section = section;
        self.capturing = None;
        self.conflict = None;
        self.modes_ui = modes::ModesUi::default();
        self.naming = None;
        self.confirm_delete = false;
        self.hex = None;
        self.snippets.clear();
        self.profiles.clear();
        self.layouts.clear();
        self.triggers.close();
        self.filter = ShortcutFilter::None;
        self.adapted_to = None;
        self.filter_before_search = None;
        self.modes_before_search = None;
        self.focus_filter = section == SettingsSection::Keyboard && self.search.is_empty();
        self.unfolded.clear();
        self.unfolded_before_filter = None;
        op
    }

    /// Narrows the shortcuts list to `filter`, which keeps the actions `kept`, and
    /// cancels the shortcut being edited. A filter unfolds the groups where it keeps an
    /// action, the others fold; clearing it gives back the groups unfolded before.
    fn set_filter(&mut self, filter: ShortcutFilter, kept: impl IntoIterator<Item = Binding>) {
        if filter == ShortcutFilter::None {
            if let Some(unfolded) = self.unfolded_before_filter.take() {
                self.unfolded = unfolded;
            }
        } else {
            let unfolded = kept
                .into_iter()
                .map(|binding| Group::of(&binding))
                .collect();
            let before = std::mem::replace(&mut self.unfolded, unfolded);
            self.unfolded_before_filter.get_or_insert(before);
        }
        self.filter = filter;
        self.filter_before_search = None;
        self.capturing = None;
        self.conflict = None;
    }

    /// When the search changed, makes what it finds in the section visible. What it no
    /// longer finds comes back as the user left it.
    fn adapt(&mut self, lang: Lang, model: &SettingsModel) {
        let query = self.marks.query();
        if self.adapted_to.as_ref() == query {
            return;
        }
        let query = query.cloned();
        match self.section {
            SettingsSection::Keyboard => self.adapt_shortcuts(lang, model, query.as_ref()),
            // Another location would drop what the user is typing.
            SettingsSection::Snippets if self.snippets.pending() => return,
            SettingsSection::Snippets => {
                self.snippets.adapt(model.snippet_roots(), query.as_ref());
            }
            _ => {}
        }
        self.adapted_to = query;
    }

    /// Narrows the shortcuts list to the actions `query` finds, if any, and unfolds the
    /// modes it finds.
    fn adapt_shortcuts(&mut self, lang: Lang, model: &SettingsModel, query: Option<&Query>) {
        // The row or the mode waiting for a key may no longer be shown.
        self.capturing = None;
        let kept = |filter: &ShortcutFilter| -> Vec<Binding> {
            shortcuts::filtered(model.binding_rows(), filter, lang)
                .into_iter()
                .map(|(binding, _)| binding)
                .collect()
        };
        let search = ShortcutFilter::Text(self.search.trim().to_owned());
        let found = query.map(|_| kept(&search)).unwrap_or_default();
        if !found.is_empty() {
            let before = self
                .filter_before_search
                .take()
                .unwrap_or_else(|| self.filter.clone());
            self.set_filter(search, found);
            self.filter_before_search = Some(before);
        } else if let Some(before) = self.filter_before_search.take() {
            let kept = kept(&before);
            self.set_filter(before, kept);
        }

        let modes = model.mode_rows(lang);
        let found: BTreeSet<String> = query
            .iter()
            .flat_map(|query| search::found_modes(&modes, lang, query))
            .collect();
        if !found.is_empty() {
            let before = self
                .modes_before_search
                .get_or_insert_with(|| self.modes_ui.unfolded.clone());
            self.modes_ui
                .unfold_only(before.union(&found).cloned().collect());
        } else if let Some(before) = self.modes_before_search.take() {
            self.modes_ui.unfold_only(before);
        }
    }

    /// Folds `group` when unfolded, unfolds it otherwise.
    fn toggle_group(&mut self, group: Group) {
        if self.unfolded.remove(&group) {
            self.hidden(&BTreeSet::from([group]));
        } else {
            self.unfolded.insert(group);
        }
    }

    /// Unfolds the groups `shown`: those with an action in the list.
    fn unfold_all(&mut self, shown: impl IntoIterator<Item = Group>) {
        self.unfolded = shown.into_iter().collect();
    }

    /// Folds every group.
    fn fold_all(&mut self) {
        let folded = std::mem::take(&mut self.unfolded);
        self.hidden(&folded);
    }

    /// Cancels the capture of a shortcut and the conflict of an action of the groups
    /// `folded`, which are no longer shown.
    fn hidden(&mut self, folded: &BTreeSet<Group>) {
        if let Some(Capture::Bind(binding, _)) = &self.capturing
            && folded.contains(&Group::of(binding))
        {
            self.capturing = None;
        }
        if self
            .conflict
            .as_ref()
            .is_some_and(|conflict| folded.contains(&Group::of(&conflict.binding)))
        {
            self.conflict = None;
        }
    }

    /// A click on the version label at `now`: the 7th within 2 seconds unlocks the
    /// hidden theme, makes it the active one and starts the count again.
    fn version_click(&mut self, model: &SettingsModel, now: Instant, edits: &mut Edits) {
        self.version_clicks.push(now);
        if crate::easter_eggs::rapid_clicks(&mut self.version_clicks, now) {
            edits.changes.extend(model.unlock_hidden_theme());
            self.version_clicks.clear();
        }
    }

    fn section_body(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel, edits: &mut Edits) {
        if self.section == SettingsSection::Layouts {
            self.layouts_section(ui, lang, model, edits);
            return;
        }
        if self.section == SettingsSection::Profiles {
            self.profiles_section(ui, lang, model, edits);
            return;
        }
        if self.section == SettingsSection::Snippets {
            for message in model.section_errors(self.section) {
                error_label(ui, message);
            }
            self.snippets_section(ui, lang, model, edits);
            return;
        }
        if self.section == SettingsSection::Triggers {
            for message in model.section_errors(self.section) {
                error_label(ui, message);
            }
            self.triggers_section(ui, lang, model, edits);
            return;
        }
        let Edits {
            changes,
            help,
            guide,
            ..
        } = edits;
        for message in model.section_errors(self.section) {
            error_label(ui, message);
        }
        if self.section == SettingsSection::Theme {
            for message in model.theme_errors() {
                error_label(ui, message);
            }
        }
        ui.add_space(4.0);
        if self.section == SettingsSection::Keyboard {
            ui.add_enabled_ui(model.locked().is_none(), |ui| {
                self.field_groups(ui, lang, model, changes, help);
            });
            let title = self.marks.text(i18n::text(lang, &Msg::ShortcutsTitle));
            self.marks.heading(ui, title);
            ui.separator();
            ui.add_enabled_ui(model.shortcuts_locked().is_none(), |ui| {
                self.shortcuts(ui, lang, model, changes);
                self.modes(ui, lang, model, changes);
            });
            return;
        }
        self.field_groups(ui, lang, model, changes, help);
        if self.section == SettingsSection::Links {
            self.open_rules(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Hints {
            self.hint_patterns(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Ssh {
            self.ssh_hosts(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Assistant {
            self.assistant_providers(ui, lang, model, &mut edits.assistant_ops);
            return;
        }
        if self.section == SettingsSection::Effects {
            ui.add_space(4.0);
            let link = i18n::text(lang, &Msg::EffectsGuide).small();
            if ui.show_link(link).clicked() {
                *guide = Some(("effects.md", "visual-effects"));
            }
        }
        if self.section == SettingsSection::Theme {
            self.theme_editor(ui, lang, model, edits);
        }
        if self.section == SettingsSection::Updates {
            // Under the grid: it opens a page, it is not a setting.
            ui.add_space(4.0);
            if ui
                .show_button(i18n::text(lang, &Msg::WhatsNewTitle))
                .clicked()
            {
                edits.open_changelog = true;
            }
        }
    }

    /// The boxes of the section, their labels in a column of the same width.
    fn field_groups(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
        help: &mut Option<Field>,
    ) {
        let label_width = label_width(ui, lang, model, self.section);
        for (index, &(title, fields)) in model::section_groups(self.section).iter().enumerate() {
            if let [field] = *fields
                && HEAD_SWITCHES.contains(&field)
            {
                // It governs what is under it: above, outside the boxes.
                self.switch(ui, lang, model, field, changes, help);
                ui.add_space(GROUP_GAP);
                continue;
            }
            if !fields.iter().any(|&field| model.visible(field)) {
                continue;
            }
            if let Some(title) = title {
                self.marks.title(ui, lang, title);
            }
            group(ui, None, |ui| {
                Grid::new(("settings_fields", self.section, index))
                    .num_columns(2)
                    .spacing([16.0, ROW_GAP])
                    .show(ui, |ui| {
                        for &field in fields {
                            if model.visible(field) && !EFFECT_SWITCHES.contains(&field) {
                                self.field_rows(ui, lang, model, field, label_width, changes, help);
                            }
                        }
                    });
                // Under the lists, each with its label next to it.
                for &field in fields {
                    if EFFECT_SWITCHES.contains(&field) {
                        self.switch(ui, lang, model, field, changes, help);
                        ui.add_space(ROW_GAP);
                    }
                }
            });
        }
    }

    /// The two rows of a field in a grid: its label, control and errors, then its hint.
    #[expect(clippy::too_many_arguments, reason = "the outputs of a frame")]
    fn field_rows(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
        label_width: f32,
        changes: &mut Vec<Change>,
        help: &mut Option<Field>,
    ) {
        self.marks.label(ui, self.marks.field(lang, field));
        ui.vertical(|ui| {
            ui.add_enabled_ui(model.field_enabled(field), |ui| {
                self.field(ui, lang, model, field, changes);
            });
            if let Some(error) = self.input_errors.get(&field) {
                error_label(ui, i18n::text(lang, &error.msg()));
            }
            for message in model.field_errors(field) {
                error_label(ui, message);
            }
        });
        ui.end_row();
        // Its own row, so that the label stays level with the control. Its empty cell
        // gives the label column the same width in every box.
        ui.allocate_space(egui::vec2(label_width, 0.0));
        ui.vertical(|ui| {
            field_hint(ui, &self.marks, lang, field, help);
            ui.add_space(HINT_GAP);
        });
        ui.end_row();
    }

    /// A switch outside the grid, with its hint, and for the quick terminal the reason
    /// the fields under it are disabled while it is off.
    fn switch(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
        changes: &mut Vec<Change>,
        help: &mut Option<Field>,
    ) {
        let mut on = model.on(field);
        let text = self.marks.field(lang, field).strong();
        if self.marks.checkbox(ui, &mut on, text).changed() {
            self.write_input(model, field, Input::Toggle(on), changes);
        }
        ui.indent((field, "hint"), |ui| {
            field_hint(ui, &self.marks, lang, field, help);
        });
        if field == Field::QuickTerminalEnabled && model.quick_terminal_disabled(self.section) {
            ui.indent((field, "disabled"), |ui| {
                ui.show_label(i18n::text(lang, &Msg::QuickTerminalDisabled).weak().small());
            });
        }
        for message in model.field_errors(field) {
            error_label(ui, message);
        }
    }

    /// An effect list and, for a user shader, the field of its path.
    fn effect_field(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
        changes: &mut Vec<Change>,
    ) {
        let written = model.selected(field);
        let current = if self.shader_fields.contains(&field) {
            FILE_CHOICE.to_owned()
        } else {
            written.clone()
        };
        let mut shown = current.clone();
        if let Some(picked) = choice(ui, lang, model, field, current) {
            self.editing.remove(&field);
            self.input_errors.remove(&field);
            if picked == FILE_CHOICE {
                self.shader_fields.insert(field);
            } else {
                self.shader_fields.remove(&field);
            }
            shown.clone_from(&picked);
            self.write_input(model, field, Input::Choice(picked), changes);
        }
        if shown != FILE_CHOICE {
            return;
        }
        let path = if written == FILE_CHOICE {
            model.text(field)
        } else {
            String::new()
        };
        if let Some(input) = self.text_field(ui, field, path, SHADER_EXAMPLE) {
            self.write_input(model, field, input, changes);
        }
    }

    fn field(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
        changes: &mut Vec<Change>,
    ) {
        if matches!(field, Field::EffectsCursor | Field::EffectsWindow) {
            self.effect_field(ui, lang, model, field, changes);
            return;
        }
        let input = match model::widget(field) {
            Widget::Choice => {
                choice(ui, lang, model, field, model.selected(field)).map(Input::Choice)
            }
            Widget::Toggle => {
                let mut on = model.on(field);
                ui.checkbox(&mut on, "")
                    .changed()
                    .then_some(Input::Toggle(on))
            }
            Widget::Text | Widget::Number(_) => self.text_field(ui, field, model.text(field), ""),
            Widget::Shortcut => self.shortcut_field(ui, lang, model, field),
            Widget::Slider { min, max, step } => {
                let mut value = self
                    .sliding
                    .get(&field)
                    .copied()
                    .unwrap_or_else(|| model.number(field));
                let response = ui.add(
                    Slider::new(&mut value, min..=max)
                        .step_by(step)
                        .fixed_decimals(2),
                );
                if response.dragged() {
                    self.sliding.insert(field, value);
                }
                // Written when the drag ends, and on each click or keyboard step.
                let done = response.drag_stopped() || (response.changed() && !response.dragged());
                done.then(|| {
                    self.sliding.remove(&field);
                    Input::Number(value)
                })
            }
        };
        if let Some(input) = input {
            self.write_input(model, field, input, changes);
        }
    }

    /// Adds the changes `input` makes to `field`, or keeps why it was refused.
    fn write_input(
        &mut self,
        model: &SettingsModel,
        field: Field,
        input: Input,
        changes: &mut Vec<Change>,
    ) {
        match model.edit(field, input) {
            Ok(edit) => {
                self.input_errors.remove(&field);
                self.editing.remove(&field);
                changes.extend(edit);
            }
            Err(error) => {
                self.input_errors.insert(field, error);
            }
        }
    }

    /// A text field showing `value`, with `example` while empty. The text is kept
    /// while edited and returned when `Enter` is pressed or the field loses focus.
    fn text_field(
        &mut self,
        ui: &mut Ui,
        field: Field,
        value: String,
        example: &str,
    ) -> Option<Input> {
        let mut text = self.editing.get(&field).cloned().unwrap_or(value);
        let response = ui.add(
            TextEdit::singleline(&mut text)
                .hint_text(example)
                .desired_width(FIELD_WIDTH),
        );
        if response.has_focus() || response.changed() {
            self.editing.insert(field, text.clone());
        }
        response.lost_focus().then_some(Input::Text(text))
    }

    /// A shortcut field: its shortcut, removed on click, or "No shortcut", then the
    /// button capturing the next key press as its new value, as in the shortcuts
    /// section. Returns the cleared value when the shortcut is removed.
    fn shortcut_field(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
    ) -> Option<Input> {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let text = model.text(field);
        let capturing = self.capturing == Some(Capture::Field(field));
        let mut input = None;
        ui.horizontal(|ui| {
            if text.is_empty() {
                if !capturing {
                    ui.show_label(label(Msg::NoShortcut).weak());
                }
            } else {
                let shortcut =
                    Shortcut::parse(&text).map_or_else(|_| text.clone(), Shortcut::label);
                if ui
                    .add(chip(&shortcut))
                    .on_hover_text(label(Msg::RemoveShortcut))
                    .clicked()
                {
                    self.capturing = None;
                    input = Some(Input::Text(String::new()));
                }
            }
            if capturing {
                if ui.show_button(label(Msg::Cancel)).clicked() {
                    self.capturing = None;
                }
            } else {
                let start = if text.is_empty() {
                    Msg::AddShortcut
                } else {
                    Msg::ChangeShortcut
                };
                if ui.show_button(label(start)).clicked() {
                    self.capturing = Some(Capture::Field(field));
                    self.conflict = None;
                }
            }
        });
        if capturing {
            ui.show_label(label(Msg::PressShortcut).weak());
        }
        input
    }
}

/// A column of `width` at `x` on the cursor's line, laid out with `layout` and as tall
/// as its contents; returns its bottom. The cursor does not move.
fn column(ui: &mut Ui, x: f32, width: f32, layout: Layout, add: impl FnOnce(&mut Ui)) -> f32 {
    let rect = Rect::from_min_size(Pos2::new(x, ui.cursor().top()), Vec2::new(width, 0.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    child.set_width(width);
    add(&mut child);
    child.min_rect().bottom()
}

/// Removal mark shown at the right edge of a shortcut chip.
const CHIP_REMOVE: &str = "\u{00d7}";

/// A shortcut's removal button: the removal mark sits at the right edge and the
/// shortcut is centered in the space left of it.
fn chip(shortcut: impl Into<WidgetText>) -> Button<'static> {
    Button::new((
        egui::Atom::grow(),
        shortcut.into(),
        egui::Atom::grow(),
        CHIP_REMOVE,
    ))
}

/// Mark of the button adding a shortcut to an action.
const ADD_MARK: &str = "+";

/// Adds a square button showing `mark`, as tall as a chip: its horizontal padding
/// shrinks so the mark fits in the square.
fn square_button(ui: &mut Ui, mark: &str) -> egui::Response {
    let font = TextStyle::Button.resolve(ui.style());
    let mark_size = ui
        .painter()
        .layout_no_wrap(mark.to_owned(), font, Color32::PLACEHOLDER)
        .size();
    let mark_width = mark_size.x;
    // A button is as tall as its text plus the vertical padding, or as the
    // interaction height when that is larger: the side must follow the font.
    let side = ui
        .spacing()
        .interact_size
        .y
        .max(mark_size.y + 2.0 * ui.spacing().button_padding.y);
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = ((side - mark_width) / 2.0).max(0.0);
        ui.add(Button::new(mark.to_owned()).min_size(Vec2::splat(side)))
    })
    .inner
}

/// Smallest width of the `chip` of `shortcut`: its two texts, the gaps egui keeps
/// between its four atoms, and the button padding.
fn chip_width(ui: &Ui, shortcut: &str) -> f32 {
    let font = TextStyle::Button.resolve(ui.style());
    let width = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER)
            .size()
            .x
    };
    let spacing = ui.spacing();
    width(shortcut)
        + width(CHIP_REMOVE)
        + 3.0 * spacing.icon_spacing
        + 2.0 * spacing.button_padding.x
}

/// A bordered box of settings under its bold title, if it has one. Not filled, so the
/// controls keep their contrast.
fn group(ui: &mut Ui, title: Option<UiText>, add: impl FnOnce(&mut Ui)) {
    if let Some(title) = title {
        ui.show_label(title.strong());
    }
    let style = ui.visuals().widgets.noninteractive;
    Frame::new()
        .stroke(style.bg_stroke)
        .corner_radius(style.corner_radius)
        .inner_margin(Margin::same(BOX_MARGIN))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(BOX_WIDTH));
            add(ui);
        });
    ui.add_space(GROUP_GAP);
}

/// Width of the longest label of the grids of `section`.
fn label_width(ui: &Ui, lang: Lang, model: &SettingsModel, section: SettingsSection) -> f32 {
    let font = TextStyle::Body.resolve(ui.style());
    model::section_fields(section)
        .iter()
        .filter(|&&field| {
            model.visible(field)
                && !HEAD_SWITCHES.contains(&field)
                && !EFFECT_SWITCHES.contains(&field)
        })
        .map(|&field| {
            let text = i18n::text(lang, &Msg::Field(field)).into_string();
            ui.painter()
                .layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max)
}

/// A combo box of the field's choices; returns the picked value when it changed.
/// While it is open, typing the start of a choice highlights it and scrolls to it, and
/// `Enter` picks it.
fn choice(
    ui: &mut Ui,
    lang: Lang,
    model: &SettingsModel,
    field: Field,
    current: String,
) -> Option<String> {
    let choices = model.choices(field);
    let label_of = |choice: &model::Choice| match &choice.label {
        Some(msg) => i18n::text(lang, msg),
        // A font, theme or screen name.
        None => UiText::user(choice.value.clone()),
    };
    let labels: Vec<UiText> = choices.iter().map(label_of).collect();
    let selected = choices
        .iter()
        .position(|choice| choice.value == current)
        .map(|index| labels[index].clone())
        .unwrap_or_default();
    let search_id = ui.make_persistent_id(("settings_choice_search", field));
    let mut picked = None;
    let popup = ComboBox::from_id_salt(("settings_choice", field))
        .width(FIELD_WIDTH)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            let mut search: Search = ui.data(|data| data.get_temp(search_id)).unwrap_or_default();
            let (typed, now, enter) = ui.input(|input| {
                let typed: String = input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::Text(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                (typed, input.time, input.key_pressed(egui::Key::Enter))
            });
            let moved = search.type_text(&typed, now, &labels);
            for (index, choice) in choices.iter().enumerate() {
                let found = search.found == Some(index);
                let response =
                    ui.show_selectable(choice.value == current || found, labels[index].clone());
                if found && moved {
                    response.scroll_to_me(Some(Align::Center));
                }
                if (response.clicked() || (found && enter)) && choice.value != current {
                    picked = Some(choice.value.clone());
                }
                if found && enter {
                    ui.close();
                }
            }
            ui.data_mut(|data| data.insert_temp(search_id, search));
        });
    if popup.inner.is_none() || picked.is_some() {
        ui.data_mut(|data| data.remove::<Search>(search_id));
    }
    picked
}

/// A combo box of the themes; returns the one picked when it is not the edited theme.
fn theme_selector(ui: &mut Ui, model: &SettingsModel) -> Option<String> {
    let edited = model.edited_theme();
    let mut picked = None;
    ComboBox::from_id_salt("theme_editor_theme")
        .width(FIELD_WIDTH)
        .selected_text(edited)
        .show_ui(ui, |ui| {
            for name in model.theme_choices() {
                if ui
                    .show_selectable(name == edited, UiText::user(name.clone()))
                    .clicked()
                    && name != edited
                {
                    picked = Some(name.clone());
                }
            }
        });
    picked
}

/// Seconds without typing after which the next character starts a new search.
const SEARCH_TIMEOUT: f64 = 1.0;

/// Text typed in an open combo box and the choice it found.
#[derive(Debug, Clone, Default, PartialEq)]
struct Search {
    text: String,
    /// When the last character was typed, in egui's input time.
    at: f64,
    /// Index of the first choice starting with `text`.
    found: Option<usize>,
}

impl Search {
    /// Adds `typed` at `now` to the search, after a pause starting over; returns
    /// whether a choice was found by it. A search finding nothing keeps the last
    /// found choice.
    fn type_text(&mut self, typed: &str, now: f64, labels: &[UiText]) -> bool {
        if typed.is_empty() {
            return false;
        }
        if now - self.at > SEARCH_TIMEOUT {
            self.text.clear();
        }
        self.text.push_str(typed);
        self.at = now;
        let text = self.text.to_lowercase();
        let found = labels
            .iter()
            .position(|label| label.to_lowercase().starts_with(&text));
        if found.is_some() {
            self.found = found;
        }
        found.is_some()
    }
}

/// The problems of the files: why `section` or a part of it is locked, a failed write, unknown keys and
/// errors tied to no section.
fn file_problems(ui: &mut Ui, lang: Lang, model: &SettingsModel, section: SettingsSection) {
    let label = |msg: Msg| i18n::text(lang, &msg);
    let mut shown = false;
    let shortcuts = (section == SettingsSection::Keyboard)
        .then(|| model.shortcuts_locked())
        .flatten();
    let locked = if section == SettingsSection::Triggers {
        model.triggers_locked()
    } else {
        model.locked()
    };
    for error in locked.into_iter().chain(shortcuts) {
        error_label(ui, error.text(lang));
        ui.show_label(UiText::user(error.file.display().to_string()));
        ui.show_label(label(Msg::FixFileByHand));
        shown = true;
    }
    if let Some(reason) = model.unavailable(section) {
        warn_label(ui, label(reason));
        shown = true;
    }
    if let Some(error) = model.write_error() {
        error_label(ui, label(Msg::CannotSave(error.into())));
        shown = true;
    }
    let unknown = model.unknown_keys();
    if !unknown.is_empty() {
        ui.show_label(label(Msg::UnknownKeys).strong());
        for (key, line) in unknown {
            let text = match line {
                Some(line) => label(Msg::KeyAtLine {
                    key: key.to_owned(),
                    line,
                }),
                None => UiText::user(key),
            };
            warn_label(ui, text);
        }
        shown = true;
    }
    for message in model.other_errors() {
        error_label(ui, message);
        shown = true;
    }
    if shown {
        ui.separator();
    }
}

/// The line under the control of `field`: what it does and its default, then the link
/// asking for its help in `help`.
fn field_hint(ui: &mut Ui, marks: &Marks, lang: Lang, field: Field, help: &mut Option<Field>) {
    ui.horizontal_wrapped(|ui| {
        let hint = marks.text(i18n::text(lang, &Msg::FieldHint(field)));
        marks.label(ui, hint.weak().small());
        let more = i18n::text(lang, &Msg::HelpLearnMore).small();
        if ui.show_link(more).clicked() {
            *help = Some(field);
        }
    });
}

fn error_label(ui: &mut Ui, text: UiText) {
    let color = ui.visuals().error_fg_color;
    ui.show_label(text.color(color));
}

fn warn_label(ui: &mut Ui, text: UiText) {
    let color = ui.visuals().warn_fg_color;
    ui.show_label(text.color(color));
}

/// The `Graphene <version>` text shown at the bottom of the sections sidebar.
fn version_text() -> String {
    format!("Graphene {}", crate::VERSION)
}

/// Icon of `section` in the sidebar, a Phosphor glyph of the [`fonts::ICONS`] family.
/// A new one is also added to `scripts/subset-icon-font.py`.
fn section_icon(section: SettingsSection) -> char {
    match section {
        SettingsSection::Language => '\u{e4a2}',      // translate
        SettingsSection::Font => '\u{e6ee}',          // text-aa
        SettingsSection::Window => '\u{e5da}',        // app-window
        SettingsSection::Scrollback => '\u{eb7a}',    // scroll
        SettingsSection::Cursor => '\u{e7d8}',        // cursor-text
        SettingsSection::Effects => '\u{e6a2}',       // sparkle
        SettingsSection::Selection => '\u{e69a}',     // selection
        SettingsSection::Links => '\u{e2e2}',         // link
        SettingsSection::Hints => '\u{e478}',         // tag
        SettingsSection::Tabs => '\u{e778}',          // tabs
        SettingsSection::Theme => '\u{e6c8}',         // palette
        SettingsSection::Profiles => '\u{e4c2}',      // user
        SettingsSection::Layouts => '\u{e6d6}',       // layout
        SettingsSection::Keyboard => '\u{e2d8}',      // keyboard
        SettingsSection::Notifications => '\u{e0ce}', // bell
        SettingsSection::Triggers => '\u{e1d6}',      // crosshair
        SettingsSection::QuickTerminal => '\u{e2de}', // lightning
        SettingsSection::Snippets => '\u{e1bc}',      // code
        SettingsSection::Ssh => '\u{eae8}',           // terminal-window
        SettingsSection::Assistant => '\u{f000}',     // robot, drawn by the subset script
        SettingsSection::Updates => '\u{e094}',       // arrows-clockwise
        SettingsSection::Help => '\u{e3e8}',          // question
    }
}

/// Width of the rows of the sections sidebar showing every section name and group title
/// on one line, with the fonts of the window.
fn sidebar_width(ui: &Ui, lang: Lang) -> f32 {
    let widest = |texts: &[UiText], font: &FontId| {
        texts
            .iter()
            .map(|text| {
                ui.painter()
                    .layout_no_wrap(text.to_string(), font.clone(), Color32::PLACEHOLDER)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
    };
    let font = TextStyle::Body.resolve(ui.style());
    let names = SettingsSection::ALL.map(|section| i18n::text(lang, &Msg::Section(section)));
    let titles = SidebarGroup::ALL.map(|group| i18n::text(lang, &Msg::SidebarGroup(group)));
    let row = font.size * ICON_SCALE + ICON_GAP + widest(&names, &font);
    let title = widest(&titles, &TextStyle::Small.resolve(ui.style()));
    (2.0 * ui.spacing().button_padding.x + row.max(title)).ceil()
}

/// The title of a group of the sections sidebar, on the left edge of the icons. It
/// takes no click.
fn group_title(ui: &mut Ui, title: Shown) {
    ui.horizontal(|ui| {
        ui.add_space(ui.spacing().button_padding.x);
        let title = title.weak().small().into_widget_text(ui, TextStyle::Small);
        ui.add(Label::new(title).selectable(false));
    });
}

/// A row of the sections sidebar: the icon in its own column, then the name, which
/// wraps when too long, drawn as `shown`. The whole width of the panel takes the click.
fn section_row(
    ui: &mut Ui,
    selected: bool,
    icon: char,
    name: &UiText,
    shown: Shown,
) -> egui::Response {
    let padding = ui.spacing().button_padding;
    let width = ui.available_width();
    let font = TextStyle::Body.resolve(ui.style());
    let icon_size = font.size * ICON_SCALE;
    let icon_font = FontId::new(icon_size, FontFamily::Name(fonts::ICONS.into()));
    let name_width = width - 2.0 * padding.x - icon_size - ICON_GAP;
    let galley = shown.into_widget_text(ui, TextStyle::Body).into_galley(
        ui,
        Some(TextWrapMode::Wrap),
        name_width,
        TextStyle::Body,
    );
    let height =
        (galley.size().y.max(icon_size) + 2.0 * padding.y).max(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &**name)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.visuals();
    let fill = if selected {
        Some(visuals.selection.bg_fill)
    } else if response.hovered() || response.has_focus() {
        Some(visuals.widgets.hovered.weak_bg_fill)
    } else {
        None
    };
    let color = ui
        .style()
        .interact_selectable(&response, selected)
        .text_color();
    let rounding = visuals.widgets.hovered.corner_radius;
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, rounding, fill);
    }
    // The drawn glyph is centered, not its line: the metrics of the icon font would
    // otherwise shift it against the name.
    let icon_center = Pos2::new(rect.left() + padding.x + icon_size / 2.0, rect.center().y);
    let glyph = ui
        .painter()
        .layout_no_wrap(icon.to_string(), icon_font, color);
    let icon_pos = icon_center - glyph.mesh_bounds.center().to_vec2();
    ui.painter().galley(icon_pos, glyph, color);
    let name_pos = Pos2::new(
        rect.left() + padding.x + icon_size + ICON_GAP,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(name_pos, galley, color);
    response
}

/// Draws the build version, faint and clickable without looking like it: no text
/// selection, so the pointer keeps its arrow.
fn version_label(ui: &mut Ui) -> egui::Response {
    ui.add(
        Label::new(RichText::new(version_text()).weak())
            .selectable(false)
            .sense(egui::Sense::click()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OpenMode;
    use crate::i18n::AiText;
    use crate::platform::keychain::KeychainError;
    use crate::settings::assistant::Reply;

    use egui::Shape;
    use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

    use super::model::{LoadErrors, Value};
    use crate::config::Config;
    use crate::i18n::{SettingsGroup, SnippetHint, SnippetLabel};
    use crate::renderer::egui_layer::visuals;
    use crate::settings::trigger_editor::{PreviewSource, Target, TriggerEditor};
    use crate::theme::appearance::Appearance;
    use crate::timeline::triggers::TriggerPreset;
    use alacritty_terminal::sync::FairMutex;
    use std::sync::{Arc, Mutex};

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
            Appearance::Dark,
        )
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
        SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::Dark)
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
    fn mode_texts(view: View, keybindings: &str) -> Vec<(String, Rect)> {
        let mut view = view;
        view.section = SettingsSection::Keyboard;
        let model = model_with_keybindings(keybindings);
        let ctx = context();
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
        let folded = mode_texts(View::default(), "");
        for title in ["Modes", "New mode", "Resize", "Panes", "Tabs", "Scroll"] {
            assert!(count(&folded, title) >= 1, "{title}: {folded:?}");
        }
        assert_eq!(count(&folded, "Leave after"), 0);

        let mut view = View::default();
        view.modes_ui.unfolded.insert("git".into());
        let texts = mode_texts(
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
        let texts = mode_texts(view, "[modes.resize]\n\"Q\" = \"exit_mode\"\n");
        assert_eq!(count(&texts, "Restore"), 1, "{texts:?}");
        assert_eq!(count(&texts, "Rename"), 0);
    }

    #[test]
    fn escape_alone_cancels_the_capture() {
        let model = model("");
        let mut view = View {
            capturing: Some(Capture::Bind(Action::DetachPane.into(), Vec::new())),
            ..View::default()
        };
        let escape = Key::Named(NamedKey::Escape);
        let physical = PhysicalKey::Code(KeyCode::Escape);
        assert_eq!(
            view.captured_key(&model, &escape, physical, ModifiersState::empty()),
            vec![]
        );
        assert!(!view.capturing());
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
    fn escape_drops_the_keys_typed() {
        let model = model("");
        let mut view = View {
            capturing: Some(keys_typed(Action::DetachPane, &["Ctrl+Alt+A"])),
            ..View::default()
        };
        let escape = Key::Named(NamedKey::Escape);
        let physical = PhysicalKey::Code(KeyCode::Escape);
        let changes = view.captured_key(&model, &escape, physical, ModifiersState::empty());
        assert_eq!(changes, vec![]);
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
    fn a_shortcut_starting_a_sequence_is_a_conflict() {
        let model = model_with_keys("\"Ctrl+Alt+A V\" = \"split_right\"\n");
        assert_eq!(
            model.add_shortcut(Action::DetachPane, Shortcut::parse("Ctrl+Alt+A").unwrap()),
            Err(ShortcutConflict::Prefix(
                KeySequence::parse("Ctrl+Alt+A V").unwrap()
            ))
        );
    }

    #[test]
    fn a_sequence_entering_a_mode_waits_for_replace() {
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
        let replace = i18n::text(Lang::Fr, &Msg::Replace);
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
    fn changing_the_filter_cancels_the_shortcut_being_edited() {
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
    }

    #[test]
    fn changing_section_clears_the_filter_and_focuses_it_in_shortcuts() {
        let mut view = View {
            filter: ShortcutFilter::Text("tab".into()),
            ..View::default()
        };
        view.select_section(SettingsSection::Keyboard);
        assert_eq!(view.filter, ShortcutFilter::None);
        assert!(view.focus_filter);
        view.filter = ShortcutFilter::Text("tab".into());
        view.select_section(SettingsSection::Theme);
        assert_eq!(view.filter, ShortcutFilter::None);
        assert!(!view.focus_filter);
    }

    #[test]
    fn the_help_shows_the_shortcuts_section_but_keeps_it_when_shown_already() {
        let mut view = View::default();
        assert_eq!(view.show_section(SettingsSection::Keyboard), None);
        assert_eq!(view.section, SettingsSection::Keyboard);
        assert!(view.focus_filter);
        view.filter = ShortcutFilter::Text("tab".into());
        view.show_section(SettingsSection::Keyboard);
        assert_eq!(view.filter, ShortcutFilter::Text("tab".into()));
    }

    #[test]
    fn the_shortcuts_section_opens_with_every_group_folded() {
        let mut view = View {
            unfolded: BTreeSet::from([Group::Actions(ActionGroup::Tabs)]),
            unfolded_before_filter: Some(BTreeSet::from([Group::Actions(ActionGroup::Font)])),
            ..View::default()
        };
        view.select_section(SettingsSection::Keyboard);
        assert!(view.unfolded.is_empty());
        assert_eq!(view.unfolded_before_filter, None);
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

    /// An egui context with the fonts of the layer, without the system faces.
    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
        ctx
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
            let name = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::Section(section)));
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
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1600.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            view.show(ui, Lang::De, &model);
        });
        output.textures_delta.clear();
        let texts = drawn_texts(&output);
        let mut above = f32::NEG_INFINITY;
        for group in SidebarGroup::ALL {
            let title = i18n::text(Lang::De, &Msg::SidebarGroup(group)).into_string();
            let shape = text_shape(&output, &title);
            assert_eq!(shape.galley.rows.len(), 1, "{title:?}");
            let title = rect_of(&texts, &title);
            assert!(title.top() > above, "{group:?}: {title:?}");
            above = title.bottom();
            for &section in group.sections() {
                let name = i18n::text(Lang::De, &Msg::Section(section)).into_string();
                let name_shape = text_shape(&output, &name);
                let size = |text: &egui::epaint::TextShape| {
                    text.galley.job.sections[0].format.font_id.size
                };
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
            &i18n::text(Lang::Fr, &Msg::SidebarGroup(SidebarGroup::Terminal)),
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
        let name = i18n::text(Lang::Fr, &Msg::Section(SettingsSection::Cursor)).into_string();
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
        for lang in [
            Lang::EnUs,
            Lang::EnGb,
            Lang::Fr,
            Lang::FrCa,
            Lang::Es,
            Lang::De,
            Lang::It,
        ] {
            let model = model("");
            let mut view = View::default();
            let ctx = context();
            // The text sizes of the window, larger than those of egui.
            ctx.all_styles_mut(|style| style.text_styles = fonts::text_styles());
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                view.show(ui, lang, &model);
            });
            output.textures_delta.clear();
            for section in SettingsSection::ALL {
                let name = i18n::text(lang, &Msg::Section(section)).into_string();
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
                    == i18n::text(Lang::Fr, &Msg::Section(SettingsSection::Language)).into_string()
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
    fn the_settings_area_keeps_a_margin_on_both_sides() {
        for section in SettingsSection::ALL {
            let (texts, width) = section_texts(View::default(), section, "");
            let margin = f32::from(CONTENT_MARGIN);
            for (text, rect) in in_section(&texts) {
                assert!(
                    rect.left() >= SIDEBAR_WIDTH + margin && rect.right() <= width - margin,
                    "{section:?}: {text:?} {rect:?}"
                );
            }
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
            &i18n::text(Lang::Fr, &Msg::Section(SettingsSection::Cursor)),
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
        let (bindings, errors, _) =
            Config::parse_keybindings(keybindings, &Config::default(), &file);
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
            Appearance::Dark,
        )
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
    fn a_new_filter_stops_the_shortcut_search() {
        let mut view = View {
            capturing: Some(Capture::Search),
            ..View::default()
        };
        view.set_filter(ShortcutFilter::Text("tab".into()), [Action::NewTab.into()]);
        assert!(!view.capturing());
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
            Appearance::Dark,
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
    fn a_locked_config_file_keeps_the_capture() {
        let model = model("[font\n");
        assert!(model.locked().is_some());
        assert!(model.shortcuts_locked().is_none());
        let mut view = View {
            capturing: Some(Capture::Bind(Action::DetachPane.into(), Vec::new())),
            ..View::default()
        };
        let (key, physical) = letter("d", KeyCode::KeyD);
        view.captured_key(&model, &key, physical, CTRL_ALT);
        assert_eq!(enter(&mut view, &model).len(), 1);
    }

    #[test]
    fn the_quick_terminal_switch_writes_its_key() {
        let model = model("");
        let mut view = View::default();
        let mut changes = Vec::new();
        view.write_input(
            &model,
            Field::QuickTerminalEnabled,
            Input::Toggle(true),
            &mut changes,
        );
        assert_eq!(
            changes,
            vec![set(&["quick_terminal", "enabled"], Value::Bool(true))]
        );
    }

    #[test]
    fn the_file_paths_switch_heads_the_open_rules_which_stay_editable_when_off() {
        let french = |msg| i18n::text(Lang::Fr, &msg).into_string();
        let toml = "[links]\nfile_paths = false\n\
                    open = [{ extensions = [\"md\"], command = \"nvim {file}\" }]\n";
        let (texts, _) = section_texts(View::default(), SettingsSection::Links, toml);
        let switch = rect_of(&texts, &french(Msg::Field(Field::FilePaths)));
        let explained = rect_of(&texts, &french(Msg::FieldHint(Field::FilePaths)));
        let title = rect_of(
            &texts,
            &french(Msg::SettingsGroup(SettingsGroup::OpenRules)),
        );
        let add = rect_of(&texts, &french(Msg::OpenRuleAdd));
        assert!(switch.bottom() <= explained.top());
        assert!(explained.bottom() < title.top());
        for header in [
            Msg::OpenRuleExtensions,
            Msg::OpenRuleCommand,
            Msg::OpenRuleMode,
        ] {
            let header = rect_of(&texts, &french(header));
            assert!(title.bottom() <= header.top() && header.bottom() < add.top());
        }
        let extensions = rect_of(&texts, "md");
        let command = rect_of(&texts, "nvim {file}");
        let mode = rect_of(&texts, &french(Msg::Choice(OpenMode::Auto.into())));
        let remove = rect_of(&texts, "\u{d7}");
        for cell in [command, mode, remove] {
            assert!(
                (cell.center().y - extensions.center().y).abs() <= 2.0,
                "one line per rule: {extensions:?} vs {cell:?}"
            );
        }
        assert!(extensions.right() < command.left() && command.right() < mode.left());
        assert!(mode.right() < remove.left());
        assert_eq!(count(&texts, &french(Msg::OpenRulesEmpty)), 0);
    }

    #[test]
    fn the_open_rules_fit_the_default_window_in_every_language() {
        let toml = "[links]\n\
                    open = [{ extensions = [\"md\"], command = \"nvim {file}\" }]\n";
        for lang in i18n::LANGS {
            let model = model(toml);
            let mut view = View {
                section: SettingsSection::Links,
                ..View::default()
            };
            let ctx = context();
            let size = Config::default().window;
            let screen =
                Rect::from_min_size(Pos2::ZERO, Vec2::new(size.width as f32, size.height as f32));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                view.show(ui, lang, &model);
            });
            output.textures_delta.clear();
            let remove = rect_of(&drawn_texts(&output), "\u{d7}");
            assert!(remove.right() < screen.right(), "{lang:?}: {remove:?}");
        }
    }

    #[test]
    fn the_hint_patterns_table_has_one_line_per_pattern() {
        let french = |msg| i18n::text(Lang::Fr, &msg).into_string();
        let toml = "[hints]\npatterns = [{ name = \"ref\", regex = \"R[0-9]+\" }]\n";
        let (texts, _) = section_texts(View::default(), SettingsSection::Hints, toml);
        let title = rect_of(
            &texts,
            &french(Msg::SettingsGroup(SettingsGroup::HintPatterns)),
        );
        let add = rect_of(&texts, &french(Msg::HintPatternAdd));
        for header in [Msg::HintPatternName, Msg::HintPatternRegex] {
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
        assert_eq!(count(&texts, &french(Msg::HintPatternsEmpty)), 0);

        let (texts, _) = section_texts(View::default(), SettingsSection::Hints, "");
        assert_eq!(count(&texts, &french(Msg::HintPatternsEmpty)), 1);
    }

    #[test]
    fn the_hint_patterns_fit_the_default_window_in_every_language() {
        let toml = "[hints]\npatterns = [{ name = \"ref\", regex = \"R[0-9]+\" }]\n";
        for lang in i18n::LANGS {
            let model = model(toml);
            let mut view = View {
                section: SettingsSection::Hints,
                ..View::default()
            };
            let ctx = context();
            let size = Config::default().window;
            let screen =
                Rect::from_min_size(Pos2::ZERO, Vec2::new(size.width as f32, size.height as f32));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                view.show(ui, lang, &model);
            });
            output.textures_delta.clear();
            let remove = rect_of(&drawn_texts(&output), "\u{d7}");
            assert!(remove.right() < screen.right(), "{lang:?}: {remove:?}");
        }
    }

    #[test]
    fn a_links_section_without_rules_says_so() {
        let empty = i18n::text(Lang::Fr, &Msg::OpenRulesEmpty).into_string();
        let (texts, _) = section_texts(View::default(), SettingsSection::Links, "");
        assert_eq!(count(&texts, &empty), 1);
    }

    #[test]
    fn the_quick_terminal_switch_heads_its_section_above_its_hint() {
        let switch = i18n::text(Lang::Fr, &Msg::Field(Field::QuickTerminalEnabled));
        let hint = i18n::text(Lang::Fr, &Msg::QuickTerminalDisabled);
        let next = model::section_fields(SettingsSection::QuickTerminal)
            .iter()
            .find(|&&field| field != Field::QuickTerminalEnabled)
            .unwrap();
        let next = i18n::text(Lang::Fr, &Msg::Field(*next));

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

        let enabled = "[quick_terminal]\nenabled = true\n";
        let (texts, _) = section_texts(View::default(), SettingsSection::QuickTerminal, enabled);
        assert_eq!(count(&texts, &hint), 0);
    }

    #[test]
    fn the_quick_terminal_switch_explains_itself_between_it_and_the_disabled_hint() {
        let field = Field::QuickTerminalEnabled;
        let switch = i18n::text(Lang::Fr, &Msg::Field(field));
        let explained = i18n::text(Lang::Fr, &Msg::FieldHint(field));
        let disabled = i18n::text(Lang::Fr, &Msg::QuickTerminalDisabled);
        let (texts, _) = section_texts(View::default(), SettingsSection::QuickTerminal, "");
        assert_eq!(count(&texts, &explained), 1);
        let (switch, explained, disabled) = (
            rect_of(&texts, &switch),
            rect_of(&texts, &explained),
            rect_of(&texts, &disabled),
        );
        assert!(
            switch.bottom() <= explained.top(),
            "{switch:?} vs {explained:?}"
        );
        assert!(
            explained.bottom() <= disabled.top(),
            "{explained:?} vs {disabled:?}"
        );
    }

    #[test]
    fn each_field_explains_itself_under_its_control_above_the_next_field() {
        let more = i18n::text(Lang::Fr, &Msg::HelpLearnMore);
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
                let (texts, _) = section_texts(View::default(), section, toml);
                let texts = in_section(&texts);
                let links = count(&texts, &more);
                // The switch of the quick terminal and the switch of the snippets (the
                // link to their editor page is in the field adding a location, folded).
                let switch = match section {
                    SettingsSection::QuickTerminal => 1,
                    SettingsSection::Snippets => 1,
                    SettingsSection::Links | SettingsSection::Assistant => 1,
                    SettingsSection::Effects => EFFECT_SWITCHES.len(),
                    _ => 0,
                };
                assert_eq!(links, fields.len() + switch, "{section:?}");
                for (index, &field) in fields.iter().enumerate() {
                    // The last text of the name: the heading of a one-field section
                    // has it too.
                    let label = last_rect_of(&texts, &i18n::text(Lang::Fr, &Msg::Field(field)));
                    let hint = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FieldHint(field)));
                    // In the right column, under the top of its row.
                    assert!(
                        label.right() < hint.left(),
                        "{field:?}: {label:?} vs {hint:?}"
                    );
                    assert!(label.top() < hint.top(), "{field:?}: {label:?} vs {hint:?}");
                    if let Some(&next) = fields.get(index + 1) {
                        let next = last_rect_of(&texts, &i18n::text(Lang::Fr, &Msg::Field(next)));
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
        let label = |field| last_rect_of(&texts, &text(Msg::Field(field)));
        let hint = |field| rect_of(&texts, &text(Msg::FieldHint(field)));
        let order = [
            label(Field::EffectsCursor),
            label(Field::EffectsWindow),
            label(Field::EffectsWindowScope),
            label(Field::EffectsAnimated),
            label(Field::EffectsReducedMotion),
            rect_of(&texts, &text(Msg::EffectsGuide)),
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
        let title = i18n::text(Lang::Fr, &Msg::SettingsGroup(SettingsGroup::Effects));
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
                let hint = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FieldHint(field)));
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
        let more = i18n::text(Lang::Fr, &Msg::HelpLearnMore);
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
        let button = i18n::text(Lang::Fr, &Msg::WhatsNewTitle);
        let (texts, _) = section_texts(View::default(), SettingsSection::Updates, "");
        let texts = in_section(&texts);
        assert_eq!(count(&texts, &button), 1);
        let last = *model::section_fields(SettingsSection::Updates)
            .last()
            .expect("the section has fields");
        let hint = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FieldHint(last)));
        let button = rect_of(&texts, &button);
        // Apart from the grid, under every row, on the left edge of the content.
        assert!(hint.bottom() < button.top(), "{hint:?} vs {button:?}");
        let labels = rect_of(
            &texts,
            &i18n::text(Lang::Fr, &Msg::Field(Field::UpdatesCheck)),
        );
        assert!(
            button.left() - labels.left() < 20.0,
            "{labels:?} {button:?}"
        );
    }

    #[test]
    fn the_version_log_button_is_only_in_the_updates_section() {
        let button = i18n::text(Lang::Fr, &Msg::WhatsNewTitle);
        for section in SettingsSection::ALL {
            if section == SettingsSection::Updates {
                continue;
            }
            let (texts, _) = section_texts(View::default(), section, "");
            assert_eq!(count(&in_section(&texts), &button), 0, "{section:?}");
        }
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
            &i18n::text(Lang::Fr, &Msg::WhatsNewTitle),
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
        let label = i18n::text(Lang::Fr, &Msg::Field(Field::OnClose));
        let session = i18n::text(Lang::Fr, &Msg::Field(Field::WindowStartup));
        let keep = i18n::text(Lang::Fr, &Msg::Choice(crate::config::OnClose::Keep.into()));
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
        for lang in i18n::LANGS {
            let ctx = context();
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
                let label = rect_of(&texts, &i18n::text(lang, &Msg::Field(field)));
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
    fn escape_alone_cancels_the_hotkey_capture() {
        let model = model("");
        let mut view = View {
            capturing: Some(Capture::Field(Field::QuickTerminalHotkey)),
            ..View::default()
        };
        let (escape, physical) = (
            Key::Named(NamedKey::Escape),
            PhysicalKey::Code(KeyCode::Escape),
        );
        assert_eq!(
            view.captured_key(&model, &escape, physical, ModifiersState::empty()),
            vec![]
        );
        assert!(!view.capturing());
    }

    #[test]
    fn a_locked_config_file_cancels_the_hotkey_capture() {
        let model = model("[quick_terminal\n");
        assert!(model.locked().is_some());
        let mut view = View {
            capturing: Some(Capture::Field(Field::QuickTerminalHotkey)),
            ..View::default()
        };
        let (key, physical) = letter("d", KeyCode::KeyD);
        assert_eq!(view.captured_key(&model, &key, physical, CTRL_ALT), vec![]);
        assert!(!view.capturing());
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

    #[test]
    fn a_conflict_marks_nothing_added_before_replace() {
        let model = model("");
        let mut view = View {
            capturing: Some(Capture::Bind(Action::NextTab.into(), Vec::new())),
            ..View::default()
        };
        let (key, physical) = letter("T", KeyCode::KeyT);
        let mods = ModifiersState::CONTROL | ModifiersState::SHIFT;
        view.captured_key(&model, &key, physical, mods);
        enter(&mut view, &model);
        assert!(view.conflict.is_some());
        assert!(view.added.is_empty(), "nothing written before Replace");
    }

    fn labels(names: &[&str]) -> Vec<UiText> {
        names.iter().map(|name| UiText::user(*name)).collect()
    }

    #[test]
    fn typing_finds_the_first_choice_starting_with_the_text() {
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
    }

    #[test]
    fn typing_after_a_pause_starts_a_new_search() {
        let labels = labels(&["Fira Code", "Hack"]);
        let mut search = Search::default();
        search.type_text("f", 1.0, &labels);
        assert!(search.type_text("h", 1.0 + SEARCH_TIMEOUT + 0.1, &labels));
        assert_eq!(search.text, "h");
        assert_eq!(search.found, Some(1));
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
    }

    #[test]
    fn a_typed_code_equal_to_the_file_writes_nothing() {
        let mut view = View::default();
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
    fn a_picker_closed_on_the_saved_color_writes_nothing() {
        let mut view = View::default();
        let key = ColorKey::Background;
        view.picker_frame(key, Some(RED), GREEN, true);
        view.picker_frame(key, Some(RED), RED, true);
        assert_eq!(view.picker_frame(key, Some(RED), RED, false), None);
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
            Appearance::Dark,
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
                let title = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::SettingsGroup(title)));
                assert!(title.bottom() <= frame.top(), "{title:?} vs {frame:?}");
                for &field in fields {
                    let hint = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FieldHint(field)));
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
        for section in [
            SettingsSection::Font,
            SettingsSection::Effects,
            SettingsSection::Keyboard,
        ] {
            let (_, boxes) = boxes(section);
            assert!(!boxes.is_empty(), "{section:?}");
            let (texts, frame) = (self::boxes(section).0, boxes[0]);
            for &field in model::section_fields(section) {
                let hint = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FieldHint(field)));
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
        let switch = i18n::text(Lang::Fr, &Msg::Field(Field::QuickTerminalEnabled));
        assert!(rect_of(&texts, &switch).bottom() < frames[0].top());
        let (texts, frames) = boxes(SettingsSection::Effects);
        let link = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::EffectsGuide));
        assert!(frames[0].bottom() < link.top(), "{link:?} vs {frames:?}");
    }

    /// rects, and the screen width.
    fn shortcut_texts(view: View) -> (Vec<(String, Rect)>, f32) {
        section_texts(view, SettingsSection::Keyboard, "")
    }

    /// The texts drawn by one frame of `section` in `view` with the config `toml`,
    /// with their rects, and the screen width.
    fn section_texts(
        mut view: View,
        section: SettingsSection,
        toml: &str,
    ) -> (Vec<(String, Rect)>, f32) {
        view.section = section;
        let model = model(toml);
        let ctx = context();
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
        let name = i18n::text(Lang::Fr, &Msg::ActionGroup(group)).into_string();
        let full = i18n::text(Lang::Fr, &Msg::ActionGroupCount { group, count });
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
        let no_match = i18n::text(Lang::Fr, &Msg::NoActionMatches);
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
        let no_match = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::NoActionMatches));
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
        let search = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::SearchShortcut));
        let unfold = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::UnfoldAll));
        let fold = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FoldAll));
        for button in [unfold, fold] {
            assert!((button.center().y - search.center().y).abs() <= 1.0);
            assert!(button.left() > search.right(), "{button:?} vs {search:?}");
        }
        assert!(unfold.right() < fold.left(), "{unfold:?} vs {fold:?}");
        assert!(fold.right() > screen - 40.0, "{fold:?} on {screen}");
    }

    #[test]
    fn the_keyboard_settings_sit_above_the_shortcuts_list() {
        let field = i18n::text(Lang::Fr, &Msg::Field(Field::KeyboardIme));
        let title = i18n::text(Lang::Fr, &Msg::ShortcutsTitle);
        let filter = i18n::text(Lang::Fr, &Msg::FilterActions);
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
        let (_, mut errors, _) =
            Config::parse_keybindings("[keybindings\n", &Config::default(), &file);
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
            Appearance::Dark,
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
        let unfold = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::UnfoldAll)).center();
        for events in click(unfold) {
            draw(&mut view, events);
        }
        assert_eq!(
            view.unfolded,
            BTreeSet::from([Group::Actions(ActionGroup::Font)])
        );
        let texts = draw(&mut view, vec![]);
        let fold = rect_of(&texts, &i18n::text(Lang::Fr, &Msg::FoldAll)).center();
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
        let hint = i18n::text(Lang::Fr, &Msg::PressKeys);
        assert_eq!(count(&texts, &hint), 1, "{texts:?}");
    }

    #[test]
    fn a_square_button_is_as_wide_as_it_is_tall() {
        let ctx = context();
        let mut sizes = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for mark in [ADD_MARK, CHIP_REMOVE] {
                sizes.push(square_button(ui, mark).rect.size());
            }
        });
        output.textures_delta.clear();
        assert_eq!(sizes.len(), 2);
        for size in sizes {
            assert_eq!(size.x, size.y, "{size:?}");
        }
    }

    #[test]
    fn a_square_button_stays_square_with_the_settings_text_size() {
        let ctx = context();
        ctx.all_styles_mut(|style| {
            style.text_styles = crate::renderer::egui_layer::fonts::text_styles()
        });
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
            assert!(size.y > interact, "font must drive the height: {size:?}");
            assert_eq!(size.x, size.y, "{size:?}");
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
    fn six_clicks_on_the_version_unlock_nothing() {
        let model = model("");
        let mut view = View::default();
        let edits = version_clicks(&mut view, &model, &[0, 100, 200, 300, 400, 500]);
        assert_eq!(edits, Edits::default());
    }

    #[test]
    fn seven_spread_clicks_on_the_version_unlock_nothing() {
        let model = model("");
        let mut view = View::default();
        let offsets = [0, 400, 800, 1200, 1600, 2000, 2400];
        assert_eq!(
            version_clicks(&mut view, &model, &offsets),
            Edits::default()
        );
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
        let (texts, _) = snippets_texts_in(ctx, view, model, lang);
        let title = rect_of(
            &texts,
            &i18n::text(lang, &Msg::SnippetsAdvanced).into_string(),
        );
        let pos = title.center();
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
    fn the_snippets_switch_writes_its_key() {
        let model = model("");
        let mut view = View::default();
        let mut changes = Vec::new();
        view.write_input(
            &model,
            Field::SnippetsProject,
            Input::Toggle(false),
            &mut changes,
        );
        assert_eq!(
            changes,
            vec![set(&["snippets", "project"], Value::Bool(false))]
        );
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
            fr(Msg::Field(Field::SnippetsProject)),
            fr(Msg::FieldHint(Field::SnippetsProject)),
            fr(Msg::SnippetsGlobalRoot),
            fr(Msg::SnippetsNewCategory),
            "docker".to_owned(),
            "up".to_owned(),
            fr(Msg::SnippetsNoCategory),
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
        assert_eq!(count(&texts, &fr(Msg::Edit)), 2);
        // The location selector and the button adding one share a row.
        let selector = rect_of(&texts, &fr(Msg::SnippetsGlobalRoot));
        let add = rect_of(&texts, &fr(Msg::SnippetsAddFolder));
        assert!((selector.center().y - add.center().y).abs() < 6.0);
        // The search and the buttons of the root share a row.
        let new_snippet = rect_of(&texts, &fr(Msg::SnippetsNewSnippet));
        let new_category = rect_of(&texts, &fr(Msg::SnippetsNewCategory));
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
        assert_eq!(count(&texts, &fr(Msg::Remove)), 1);
        assert_eq!(count(&texts, "extra"), 1);

        // The global location is the one shown first, and it has no such button.
        let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
        assert_eq!(count(&texts, &fr(Msg::Remove)), 0);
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
        assert_eq!(count(&texts, &fr(Msg::SnippetsFolderMissing)), 1);
        // There is nothing to search or to create in it.
        assert_eq!(count(&texts, &fr(Msg::SnippetsNewSnippet)), 0);
    }

    #[test]
    fn the_project_folder_is_offered_only_where_the_active_pane_has_none() {
        let dir = SnippetDir::new("create");
        dir.write("plain/x", "");
        dir.write("with/.graphene/snippets/a.toml", "command = \"a\"\n");
        let button = fr(Msg::SnippetsCreateProjectDir);
        let shown = |active: &str, adding: bool| {
            let model = snippets_model("", &dir, Some(dir.0.join(active)));
            let mut view = View::default();
            view.snippets.adding = adding;
            let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
            count(&texts, &button)
        };
        assert_eq!(shown("plain", true), 1);
        assert_eq!(shown("with", true), 0);
        assert_eq!(shown("absent", true), 0);
        // It comes with the field adding a location, not before.
        assert_eq!(shown("plain", false), 0);
    }

    #[test]
    fn the_field_adding_a_location_opens_under_its_button() {
        let dir = SnippetDir::new("adding");
        let model = snippets_model("", &dir, None);
        let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
        assert_eq!(count(&texts, &fr(Msg::SnippetsAddFolderHint)), 0);
        let mut view = View::default();
        view.snippets.adding = true;
        let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
        let add = rect_of(&texts, &fr(Msg::SnippetsAddFolder));
        let field = rect_of(&texts, &fr(Msg::Add));
        let hint = rect_of(&texts, &fr(Msg::SnippetsAddFolderHint));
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
        let duplicate = fr(Msg::SnippetNoticeDuplicate("up".into()));
        let unused = fr(Msg::SnippetNoticeUnused {
            snippet: "c".into(),
            param: "y".into(),
        });
        let heading = rect_of(&texts, &fr(Msg::SnippetsWarnings));
        let duplicate_rect = rect_of(&texts, &format!("b.toml: {duplicate}"));
        let unused_rect = rect_of(&texts, &format!("c.toml: {unused}"));
        // Under the tree: after the last snippet, and after the title of the block.
        let last_snippet = last_rect_of(&texts, &fr(Msg::Edit));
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
        assert_eq!(count(&texts, &fr(Msg::SnippetsWarnings)), 0);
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
        .map(|kind| last_rect_of(&texts, &fr(Msg::SnippetLabel(kind))))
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
        assert!(count(&texts, &fr(Msg::SnippetsNoCategory)) >= 1);
        // The optional fields are folded, under the parameters, above the buttons.
        let advanced = rect_of(&texts, &fr(Msg::SnippetsAdvanced));
        let save = rect_of(&texts, &fr(Msg::SnippetSave));
        assert!(labels[4].bottom() <= advanced.top());
        assert!(advanced.bottom() <= save.top());
        for kind in [
            SnippetLabel::Tags,
            SnippetLabel::Author,
            SnippetLabel::Url,
            SnippetLabel::Mail,
        ] {
            assert_eq!(count(&texts, &fr(Msg::SnippetLabel(kind))), 0, "{kind:?}");
        }
        assert_eq!(count(&texts, &fr(Msg::SnippetSave)), 1);
        // The snippet being edited has no row of its own beside the form.
        assert_eq!(count(&texts, &fr(Msg::Edit)), 0);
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
        let name = last_rect_of(&texts, &fr(Msg::SnippetLabel(SnippetLabel::Name)));
        let advanced = rect_of(&texts, &fr(Msg::SnippetsAdvanced));
        let labels: Vec<Rect> = [
            SnippetLabel::Tags,
            SnippetLabel::Author,
            SnippetLabel::Url,
            SnippetLabel::Mail,
        ]
        .map(|kind| last_rect_of(&texts, &fr(Msg::SnippetLabel(kind))))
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
        let save = rect_of(&texts, &fr(Msg::SnippetSave));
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
        assert_eq!(count(&texts, &fr(Msg::SnippetParamsHint)), 1);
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
            assert_eq!(count(&texts, &fr(Msg::SnippetSave)), 1);
            let save = rect_of(&texts, &fr(Msg::SnippetSave));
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
        let none = rect_of(&texts, &fr(Msg::SnippetsNoCategory));
        let save = rect_of(&texts, &fr(Msg::SnippetSave));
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
        assert_eq!(count(&texts, &fr(Msg::SnippetsNameTaken)), 1);
    }

    #[test]
    fn the_snippets_section_fits_the_default_window_in_every_language() {
        let dir = SnippetDir::new("languages");
        let file = dir.write(
            "global/deploy.toml",
            "command = \"deploy {{env}}\"\ndescription = \"Ships it\"\n",
        );
        dir.write("global/a/b.toml", "command = [");
        for lang in i18n::LANGS {
            let model = snippets_model("", &dir, Some(dir.0.join("global")));
            let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
            let mut view = View::default();
            view.snippets.adding = true;
            view.snippets.draft = Some(super::super::snippets::Draft::of(
                file.clone(),
                dir.0.join("global"),
                &snippet,
            ));
            let ctx = context();
            open_advanced(&ctx, &mut view, &model, lang);
            let (texts, width) = snippets_texts_in(&ctx, &mut view, &model, lang);
            for (text, rect) in &texts {
                assert!(rect.right() <= width, "{lang:?} {text:?}: {rect:?}");
            }
        }
    }

    #[test]
    fn the_memory_gives_back_where_the_user_was() {
        let mut view = View {
            section: SettingsSection::Keyboard,
            search: "tab".into(),
            scroll: 120.0,
            filter: ShortcutFilter::Text("tab".into()),
            unfolded: BTreeSet::from([Group::Actions(Action::NewTab.group())]),
            unfolded_before_filter: Some(BTreeSet::from([Group::Actions(
                Action::DetachPane.group(),
            )])),
            filter_before_search: Some(ShortcutFilter::Text("pane".into())),
            modes_before_search: Some(BTreeSet::from(["tabs".into()])),
            added: vec![Shortcut::parse("Ctrl+Alt+D").expect("shortcut").into()],
            ..View::default()
        };
        view.modes_ui.unfolded.insert("resize".into());
        view.snippets
            .closed
            .insert(PathBuf::from("/snippets/docker"));
        let restored = View::restore(view.memory());
        assert_eq!(restored.memory(), view.memory());
        assert_eq!(restored.restore_scroll, Some(120.0));
    }

    #[test]
    fn the_memory_drops_what_was_pending() {
        let mut view = View {
            capturing: Some(Capture::Bind(Action::NewTab.into(), Vec::new())),
            confirm_delete: true,
            naming: Some(Naming {
                action: NameAction::Rename,
                text: "x".into(),
                error: None,
            }),
            ..View::default()
        };
        view.snippets.draft = Some(super::super::snippets::Draft::default());
        let mut restored = View::restore(view.memory());
        assert!(!restored.capturing());
        assert!(!restored.escape());
        assert!(restored.conflict.is_none() && restored.picking.is_none());
        assert!(restored.snippets.draft.is_none());
    }

    #[test]
    fn the_search_takes_the_focus_when_the_settings_open_not_the_shortcuts_filter() {
        let model = model("");
        for section in [SettingsSection::Keyboard, SettingsSection::Font] {
            let view = View {
                section,
                search: "font".into(),
                ..View::default()
            };
            let mut view = View::restore(view.memory());
            assert_eq!(view.search, "font");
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
        let first_title = rect_of(&whole, &french(Msg::SidebarGroup(SidebarGroup::Appearance)));
        type_text(&ctx, &mut view, &model, "scrollback.lines");
        let texts = sidebar_texts(&ctx, &mut view, &model);
        for section in SettingsSection::ALL {
            assert_eq!(
                count(&texts, &french(Msg::Section(section))),
                usize::from(section == SettingsSection::Scrollback),
                "{section:?}"
            );
        }
        for group in SidebarGroup::ALL {
            assert_eq!(
                count(&texts, &french(Msg::SidebarGroup(group))),
                usize::from(group == SidebarGroup::Terminal),
                "{group:?}"
            );
        }
        // The first title shown takes the place of the first group's, without a gap.
        let title = rect_of(&texts, &french(Msg::SidebarGroup(SidebarGroup::Terminal)));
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
        let message = rect_of(&texts, &french(Msg::HelpNoResults));
        let search = rect_of(&texts, "zzzz");
        assert!(message.top() > search.bottom());
        for group in SidebarGroup::ALL {
            assert_eq!(count(&texts, &french(Msg::SidebarGroup(group))), 0);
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
    fn search_keyboard(view: &mut View, model: &SettingsModel, text: &str) {
        view.section = SettingsSection::Keyboard;
        view.search = text.into();
        drawn(&context(), view, model, 1600.0);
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
        let model = model("");
        let mut view = View::default();
        search_keyboard(&mut view, &model, "keyboard.ime");
        assert_eq!(view.filter, ShortcutFilter::None);
        // Nor does it touch the filter of the user.
        let typed = ShortcutFilter::Text("police".into());
        view.set_filter(typed.clone(), []);
        search_keyboard(&mut view, &model, "keyboard.im");
        assert_eq!(view.filter, typed);
    }

    #[test]
    fn clearing_the_search_gives_back_the_filter_of_the_user() {
        let model = model("");
        let font = BTreeSet::from([Group::Actions(ActionGroup::Font)]);
        let typed = ShortcutFilter::Text("police".into());
        let mut view = View::default();
        view.set_filter(typed.clone(), [Action::FontSizeIncrease.into()]);
        for text in ["onglet", "onglet suivant"] {
            search_keyboard(&mut view, &model, text);
            assert_eq!(view.filter, ShortcutFilter::Text(text.into()));
        }
        // Coming back to the tab does not lose it.
        let mut view = View::restore(view.memory());
        search_keyboard(&mut view, &model, "");
        assert_eq!(view.filter, typed);
        assert_eq!(view.unfolded, font);
        // Then clearing that filter folds the list as it was.
        view.set_filter(ShortcutFilter::None, []);
        assert!(view.unfolded.is_empty());

        // Without a filter before, none stays.
        search_keyboard(&mut view, &model, "onglet");
        view.show_section(SettingsSection::Keyboard);
        search_keyboard(&mut view, &model, "");
        assert_eq!(view.filter, ShortcutFilter::None);
        assert!(view.unfolded.is_empty());
    }

    #[test]
    fn a_filter_changed_during_a_search_stays_after_it() {
        let model = model("");
        let mut view = View::default();
        search_keyboard(&mut view, &model, "onglet");
        let typed = ShortcutFilter::Text("police".into());
        view.set_filter(typed.clone(), []);
        search_keyboard(&mut view, &model, "onglet");
        assert_eq!(view.filter, typed);
        search_keyboard(&mut view, &model, "");
        assert_eq!(view.filter, typed);
    }

    #[test]
    fn a_search_unfolds_the_modes_it_finds_until_it_changes() {
        let model = model_with_keybindings(
            "[modes.git]\n\"F7\" = \"copy\"\n[modes.work]\n\"F8\" = \"paste\"\n",
        );
        let mut view = View::default();
        view.modes_ui.unfolded.insert("work".into());
        search_keyboard(&mut view, &model, "f7");
        let both = BTreeSet::from(["git".to_owned(), "work".to_owned()]);
        assert_eq!(view.modes_ui.unfolded, both);
        assert_eq!(view.filter, ShortcutFilter::None);
        let mut view = View::restore(view.memory());
        assert_eq!(view.modes_ui.unfolded, both);
        view.capturing = Some(Capture::ModeKey("git".into(), mode_target("copy")));
        search_keyboard(&mut view, &model, "keyboard.ime");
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
            french(Msg::ActionGroup(ActionGroup::Clipboard)),
            french(Msg::LayoutsAndProfiles),
            french(Msg::ShortcutsTitle),
            french(Msg::ModesTitle),
            french(Msg::ModesHint),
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

    #[test]
    fn a_section_asked_from_elsewhere_is_shown_without_the_search() {
        let mut view = View {
            search: "font".into(),
            ..View::default()
        };
        view.show_section(SettingsSection::Keyboard);
        assert_eq!(view.section, SettingsSection::Keyboard);
        assert_eq!(view.search, "");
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
            Msg::Section(SettingsSection::Theme),
            Msg::Field(Field::ThemeName),
            Msg::FieldHint(Field::ThemeName),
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
                rect_of(&texts, &french(Msg::Field(field)));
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
        let hint = french(Msg::FieldHint(Field::ScrollbackLines));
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
            let label = french(Msg::Field(field));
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
            (SettingsSection::Links, SettingsGroup::OpenRules),
            (SettingsSection::Hints, SettingsGroup::HintPatterns),
            (SettingsSection::Ssh, SettingsGroup::Hosts),
            (SettingsSection::Profiles, SettingsGroup::ProfileList),
            (SettingsSection::Profiles, SettingsGroup::Rules),
            (SettingsSection::Layouts, SettingsGroup::LayoutList),
            (SettingsSection::Triggers, SettingsGroup::BuiltInTriggers),
            (SettingsSection::Triggers, SettingsGroup::OwnTriggers),
        ] {
            let title = french(Msg::SettingsGroup(title));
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
        for model in [model(""), full, lists] {
            for section in SettingsSection::ALL {
                for msg in model.box_texts(section) {
                    let text = french(msg);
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
        let triggers =
            triggers_model("[[trigger]]\nname = \"Production down\"\npattern = \"ko\"\n");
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
        let name = french(Msg::ThemeColor(ColorKey::SelectionForeground));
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
        // Folders closed by the search only are not kept with the tab.
        assert_eq!(view.memory().closed_folders, closed);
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
        let label = french(Msg::Field(Field::OnClose));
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
            &french(Msg::Section(SettingsSection::Window)),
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
        let label = last_rect_of(&drawn_texts(&output), &french(Msg::Field(field)));
        assert!(view.scroll > 0.0);
        assert!(
            label.top() > 0.0 && label.bottom() < LOW,
            "{path} {label:?}"
        );
    }

    #[test]
    fn coming_back_to_a_search_keeps_the_scroll_position() {
        let model = model("");
        let mut view = view_searching(SettingsSection::Window, "window.on_close");
        view.scroll = 20.0;
        let mut view = View::restore(view.memory());
        drawn(&context(), &mut view, &model, LOW);
        assert_eq!(view.scroll, 20.0);
    }

    #[test]
    fn the_restored_scroll_offset_is_applied_and_kept() {
        let model = model("");
        let ctx = context();
        let mut view = View::restore(
            View {
                section: SettingsSection::Window,
                scroll: 80.0,
                ..View::default()
            }
            .memory(),
        );
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 200.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                view.show(ui, Lang::Fr, &model);
            });
            output.textures_delta.clear();
            assert_eq!(view.memory().scroll, 80.0);
        }
        assert_eq!(view.restore_scroll, None);
    }

    #[test]
    fn another_section_requested_after_a_restore_starts_at_the_top() {
        let memory = View {
            section: SettingsSection::Window,
            scroll: 80.0,
            ..View::default()
        }
        .memory();
        let mut view = View::restore(memory.clone());
        view.show_section(SettingsSection::Window);
        assert_eq!(view.restore_scroll, Some(80.0));
        view.show_section(SettingsSection::Font);
        assert_eq!(view.restore_scroll, Some(0.0));
        assert_eq!(view.memory().scroll, 0.0);
    }

    #[test]
    fn a_closed_snippet_folder_stays_closed() {
        let dir = SnippetDir::new("closed");
        dir.write("global/docker/up.toml", "command = \"docker compose up\"\n");
        let model = snippets_model("", &dir, None);
        let folder = model.snippet_roots()[0].tree.folders[0].path.clone();
        let mut view = View::default();
        view.snippets.closed.insert(folder.clone());
        view.snippets.clear();
        let mut view = View::restore(view.memory());
        assert!(view.snippets.closed.contains(&folder));
        let (texts, _) = snippets_texts(&mut view, &model, Lang::Fr);
        assert_eq!(count(&texts, "docker"), 1);
        assert_eq!(count(&texts, "up"), 0);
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
        let none = rect_of(&texts, &fr(Msg::SnippetsNoCategory));
        let name = rect_of(&texts, "Ship");
        let command = rect_of(&texts, "deploy {{env}}");
        let edit = last_rect_of(&texts, &fr(Msg::Edit));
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
            .filter(|(text, _)| *text == fr(Msg::Edit))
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
        assert_eq!(count(&texts, &fr(Msg::SnippetsMove)), 0);
        for msg in [Msg::SnippetsSubcategory, Msg::Rename] {
            assert_eq!(count(&texts, &fr(msg.clone())), 1, "{msg:?}");
        }
        // Delete: the category and its snippet.
        assert_eq!(count(&texts, &fr(Msg::Delete)), 2);

        dir.write("global/git/log.toml", "command = \"git log\"\n");
        let model = snippets_model("", &dir, None);
        let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
        assert_eq!(count(&texts, &fr(Msg::SnippetsMove)), 2);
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
        assert_eq!(count(&texts, &fr(Msg::Confirm)), 1);
        // The label of the move row is the "Move" at the left, the buttons are further.
        let ask = texts
            .iter()
            .filter(|(text, rect)| *text == fr(Msg::SnippetsMove) && rect.left() < 300.0)
            .map(|(_, rect)| *rect)
            .next()
            .unwrap();
        let picked = texts
            .iter()
            .filter(|(text, _)| text == "git")
            .map(|(_, rect)| *rect)
            .find(|rect| (rect.center().y - ask.center().y).abs() < 6.0);
        assert!(picked.is_some(), "{texts:?}");
        let rename = rect_of(&texts, &fr(Msg::Rename));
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
        assert_eq!(count(&texts, &fr(Msg::SnippetsEmpty)), 1);
    }

    #[test]
    fn a_location_without_snippet_says_so_and_still_offers_to_create_some() {
        let dir = SnippetDir::new("empty");
        let model = snippets_model("", &dir, None);
        let (texts, _) = snippets_texts(&mut View::default(), &model, Lang::Fr);
        assert_eq!(count(&texts, &fr(Msg::SnippetsEmpty)), 1);
        assert_eq!(count(&texts, &fr(Msg::SnippetsNewCategory)), 1);
        assert_eq!(count(&texts, &fr(Msg::SnippetsNewSnippet)), 1);
    }

    #[test]
    fn each_field_of_the_snippet_form_is_explained_under_its_control() {
        let dir = SnippetDir::new("hints");
        let file = dir.write("global/deploy.toml", SHIP_FILE);
        for lang in i18n::LANGS {
            let model = snippets_model("", &dir, Some(dir.0.join("global")));
            let snippet = model.snippet_roots()[0].tree.files[0].snippets[0].clone();
            let mut view = View::default();
            view.snippets.draft = Some(super::super::snippets::Draft::of(
                file.clone(),
                dir.0.join("global"),
                &snippet,
            ));
            let ctx = context();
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
                let label_rect = last_rect_of(&texts, &text(Msg::SnippetLabel(label)));
                let hint_rect = rect_of(&texts, &text(Msg::SnippetHint(hint)));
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
        let more = i18n::text(Lang::Fr, &Msg::HelpLearnMore);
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
        let selector = rect_of(&texts, &fr(Msg::SnippetsGlobalRoot));
        let path = rect_of(&texts, "~/global");
        let buttons = rect_of(&texts, &fr(Msg::SnippetsNewCategory));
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
        let mode = rect_of(&texts, &french(Msg::Field(Field::SshIntegration)));
        let host = rect_of(&texts, "deploy@prod");
        let add = rect_of(&texts, &french(Msg::SshHostAdd));
        assert!(mode.bottom() < host.top(), "{mode:?} vs {host:?}");
        assert!(host.bottom() < add.top(), "{host:?} vs {add:?}");
        assert_eq!(count(&texts, &french(Msg::SshHostsEmpty)), 0);

        let (texts, _) = section_texts(View::default(), SettingsSection::Ssh, "");
        assert_eq!(count(&texts, &french(Msg::SshHostsEmpty)), 1);
    }

    #[test]
    fn the_profiles_section_shows_the_default_profile_and_none() {
        let (texts, _) = section_texts(View::default(), SettingsSection::Profiles, "");
        let french = |msg: Msg| i18n::text(Lang::Fr, &msg).into_string();
        let label = rect_of(&texts, &french(Msg::Field(Field::DefaultProfile)));
        let none = rect_of(&texts, &french(Msg::NoProfile));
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
            let title = rect_of(&texts, &french(Msg::SshHostNew));
            let placeholder = rect_of(&texts, &french(Msg::SshHostPlaceholder));
            let add = rect_of(&texts, &french(Msg::SshHostAdd));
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
                    [SshMode::Off, SshMode::Cache]
                        .into_iter()
                        .any(|mode| *text == french(Msg::Choice(ChoiceMsg::SshMode(mode))))
                        && rect.top() > title.top() - 40.0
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
            Appearance::Dark,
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
    fn click_trigger(
        mut view: View,
        model: &SettingsModel,
        wanted: &str,
    ) -> (View, Vec<TriggerOp>) {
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

    /// A pane whose last command printed `output`.
    fn preview_source(output: &str) -> PreviewSource {
        let mut session = crate::timeline::testing::Session::new(100);
        session.command("make", &[output], 0);
        PreviewSource::new(
            Arc::new(FairMutex::new(session.term)),
            Arc::new(Mutex::new(session.timeline)),
        )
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
        view.triggers.source = Some(preview_source("app deployed"));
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
        french(Msg::AiSettings(text))
    }

    #[test]
    fn the_assistant_section_lists_the_providers_above_the_form_of_one() {
        let (texts, width) = section_texts(View::default(), SettingsSection::Assistant, PROVIDERS);
        let texts = in_section(&texts);
        let enabled = rect_of(&texts, &french(Msg::Field(Field::AiEnabled)));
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
}
