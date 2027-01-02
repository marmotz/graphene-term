//! egui drawing of the settings window: the sections sidebar, the file problems at the
//! top and the selected section's fields.

mod assistant;
mod font_list;
mod hint_patterns;
mod history;
mod layouts;
mod marks;
mod modes;
mod naming;
mod open_rules;
mod profiles;
mod rows;
mod secret_rules;
mod shortcuts;
mod snippets;
mod ssh;
mod theme_editor;
mod theme_import;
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

pub use history::HistoryOp;
pub use theme_import::{ImportRequest, Refusal};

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
use crate::i18n::{
    self, Lang, Msg, SettingsField as Field, SettingsMsg, SettingsSection, SidebarGroup,
    TerminalMsg, UiText,
};
use crate::input::keybindings::{Binding, KeySequence, Shortcut, Target};
#[cfg(test)]
use crate::input::{Action, ActionGroup};
use crate::renderer::egui_layer::fonts;
use crate::renderer::egui_layer::search_box::{self, search_box};
use crate::renderer::egui_layer::text::{Shown, Style, Texts};
use crate::settings::link::EFFECTS_GUIDE;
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

/// Width of the column of the mark of a modified setting, before its label, in points.
const MARK_WIDTH: f32 = 12.0;
/// Radius of the mark of a modified setting, in points.
const MARK_RADIUS: f32 = 3.0;
/// Glyph of the button giving a setting its default back, a counter-clockwise arrow of
/// the [`fonts::ICONS`] family, drawn by `scripts/subset-icon-font.py`.
const RESET_ICON: char = '\u{f002}';

/// Switches of the effects section, drawn under its lists.
const EFFECT_SWITCHES: [Field; 2] = [Field::EffectsAnimated, Field::EffectsReducedMotion];
/// Switches heading their section, above the rest and outside the boxes.
const HEAD_SWITCHES: [Field; 5] = [
    // Drawn as a switch by `snippets_section`, so by the filter too.
    Field::SnippetsProject,
    Field::QuickTerminalEnabled,
    Field::FilePaths,
    Field::AiEnabled,
    Field::HistoryEnabled,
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
    /// Whether only the modified settings are shown, see [`search::modified_shown`].
    modified_only: bool,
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
    secret_rules: secret_rules::SecretRulesUi,
    /// The row of the secret rule shown, `None` for the first of the list.
    secret_selected: Option<u64>,
    /// The provider being edited in the assistant section.
    assistant: assistant::AssistantUi,
    /// Whether "Erase all" of the history section waits for its confirmation.
    confirm_erase: bool,
    /// Whether the reset of the whole section waits for its confirmation.
    confirm_reset: bool,
    history_lists: history::lists::HistoryListsUi,
    /// The host exception being added in the SSH section.
    new_host: ssh::NewHost,
    /// What is selected and pending in the profiles section.
    profiles: profiles::ProfilesUi,
    layouts: layouts::LayoutsUi,
    /// The theme import of the theme editor.
    import: theme_import::ImportUi,
    /// What is pending in the triggers section.
    triggers: triggers::TriggersUi,
    /// Whether the fields are drawn outside the settings window, in the first steps
    /// window: without their links to the help panel, which it covers, nor the marks and
    /// reset buttons of the modified settings.
    outside_settings: bool,
    /// Vertical scroll offset of the section as drawn last, which the tests read.
    #[cfg(test)]
    scroll: f32,
    /// Scroll offset to apply at the next frame.
    restore_scroll: Option<f32>,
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
    /// What the history section asks of the recorded blocks.
    pub history_ops: Vec<HistoryOp>,
    /// Unknown keys to delete, each with the file holding it.
    pub key_removals: Vec<(PathBuf, String)>,
    /// What the assistant section asks of the file, the keychain and the providers.
    pub assistant_ops: Vec<AssistantOp>,
    /// The name the window is to be saved under, as a layout.
    pub save_layout: Option<String>,
    /// The theme to show in the theme editor instead of the edited one.
    pub edit_theme: Option<String>,
    /// Whether to open the user themes folder.
    pub open_themes_dir: bool,
    /// What the theme editor asks about a theme import.
    pub theme_import: Option<ImportRequest>,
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
            && self.history_ops.is_empty()
            && self.key_removals.is_empty()
            && self.assistant_ops.is_empty()
            && self.save_layout.is_none()
            && self.edit_theme.is_none()
            && !self.open_themes_dir
            && self.theme_import.is_none()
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
    /// The view as the settings open: the search field takes the focus.
    pub fn opened() -> Self {
        Self {
            focus_search: true,
            ..Self::default()
        }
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

    /// Whether an input of the snippets section waits for the user.
    pub fn snippets_pending(&self) -> bool {
        self.snippets.pending()
    }

    /// Whether the directories of the panes are to be taken: in the snippets section,
    /// unless an input is pending, which stays in the folder it was started in.
    pub fn follows_pane_dirs(&self) -> bool {
        self.section == SettingsSection::Snippets && !self.snippets_pending()
    }

    /// Takes an `Escape` press egui leaves alone: dismisses a pending shortcut conflict,
    /// theme name, theme deletion or section reset, or else empties the search, and
    /// returns `true`; or returns `false` when there is nothing to dismiss, so the settings
    /// close.
    pub fn escape(&mut self) -> bool {
        std::mem::take(&mut self.confirm_erase)
            || std::mem::take(&mut self.confirm_reset)
            || self.import.escape()
            || self.conflict.take().is_some()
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

    /// Draws one frame; returns what to write.
    pub fn show(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel) -> Edits {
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
                        let toggled = self.modified_switch(ui, lang, model, &mut edits);
                        let query = self.marks.query();
                        let matches = if self.modified_only {
                            Some(search::modified_matches(model, lang, query))
                        } else {
                            query.map(|query| search::matches(model, lang, query))
                        };
                        // Only when the user changes the search or the filter: a setting
                        // that hides itself once changed or reset must not take them to
                        // another section.
                        if (changed || toggled)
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
            let _output = area.show(ui, |ui| {
                file_problems(ui, lang, model, self.section, &mut edits);
                // With the filter and nothing it could show anywhere, the page only
                // says so.
                if self.modified_only && search::modified_matches(model, lang, None).is_empty() {
                    self.confirm_reset = false;
                    let none = Msg::Settings(SettingsMsg::NoModifiedSettings);
                    ui.show_label(i18n::text(lang, &none).weak());
                    return;
                }
                // The reset writes in the configuration, whatever else the section holds.
                let modified = model.modified_fields(self.section);
                let writable =
                    model.locked().is_none() && model.unavailable(self.section).is_none();
                self.section_title(ui, lang, !modified.is_empty(), writable);
                ui.separator();
                self.reset_confirmation(ui, lang, model, &modified, writable, &mut edits.changes);
                // The keyboard section covers two files: each block locks on its own.
                // The triggers have a file of their own.
                let locked = match self.section {
                    SettingsSection::Keyboard => None,
                    SettingsSection::Triggers => model.triggers_locked(),
                    _ => model.locked(),
                };
                let enabled = locked.is_none() && model.unavailable(self.section).is_none();
                ui.add_enabled_ui(enabled, |ui| {
                    if self.modified_only {
                        self.modified_body(ui, lang, model, &mut edits);
                    } else {
                        self.section_body(ui, lang, model, &mut edits);
                    }
                });
                if let Some(rect) = self.match_to_show() {
                    let around = rect.expand2(Vec2::new(0.0, MATCH_MARGIN));
                    ui.scroll_to_rect_animation(around, None, ScrollAnimation::none());
                }
            });
            // A discarded pass has not laid out the content yet: the offset asked for
            // is applied again.
            if !ui.ctx().will_discard() {
                #[cfg(test)]
                {
                    self.scroll = _output.state.clamped_offset().y;
                }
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

    /// The title of the section and, when it has `modified` settings, the button asking
    /// to reset them all, on the right edge of the boxes.
    fn section_title(&mut self, ui: &mut Ui, lang: Lang, modified: bool, writable: bool) {
        let label = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke.width;
        let width = BOX_WIDTH + 2.0 * (f32::from(BOX_MARGIN) + stroke);
        // As tall with as without the button, so that nothing moves when it shows.
        let height = ui
            .text_style_height(&TextStyle::Heading)
            .max(ui.spacing().interact_size.y);
        let size = Vec2::new(ui.available_width().min(width), height);
        let row = Layout::left_to_right(Align::Center);
        ui.allocate_ui_with_layout(size, row, |ui| {
            ui.set_min_size(size);
            ui.show_heading(label(SettingsMsg::Section(self.section)));
            if !modified || self.confirm_reset {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = Button::new(label(SettingsMsg::ResetSection).to_string());
                if ui.add_enabled(writable, button).clicked() {
                    self.confirm_reset = true;
                }
            });
        });
    }

    /// The confirmation of the reset of the section, naming its `modified` settings.
    fn reset_confirmation(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        modified: &[Field],
        writable: bool,
        changes: &mut Vec<Change>,
    ) {
        // Nothing left to reset: a later change must not bring the question back.
        self.confirm_reset &= !modified.is_empty();
        if !self.confirm_reset {
            return;
        }
        let label = |msg: Msg| i18n::text(lang, &msg);
        let names = modified
            .iter()
            .map(|&field| label(Msg::Settings(SettingsMsg::Field(field))).into_string())
            .collect::<Vec<_>>()
            .join(", ");
        ui.add_space(4.0);
        group(ui, None, |ui| {
            warn_label(
                ui,
                label(Msg::Settings(SettingsMsg::ConfirmResetSection { names })),
            );
            ui.add_space(ROW_GAP);
            ui.horizontal(|ui| {
                let reset = label(Msg::Settings(SettingsMsg::ResetSectionConfirm));
                if ui
                    .add_enabled(writable, Button::new(reset.to_string()))
                    .clicked()
                {
                    self.confirm_reset = false;
                    for &field in model::section_fields(self.section) {
                        self.forget_input(field);
                        changes.extend(model.reset(field));
                    }
                }
                if ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked()
                {
                    self.confirm_reset = false;
                }
            });
        });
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
        let hint = Msg::Terminal(TerminalMsg::SearchPlaceholder);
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

    /// The checkbox of the "Modified only" filter, under the search field; returns
    /// whether it was clicked, after dropping what the page it leaves was editing.
    fn modified_switch(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) -> bool {
        ui.add_space(ROW_GAP + 2.0);
        let label = i18n::text(lang, &Msg::Settings(SettingsMsg::ModifiedOnly));
        let clicked = ui
            .horizontal(|ui| {
                ui.add_space(ui.spacing().button_padding.x);
                self.marks
                    .checkbox(ui, &mut self.modified_only, Shown::from(label))
                    .changed()
            })
            .inner;
        if clicked {
            if let Some(op) = self.open_section(self.section) {
                edits.push_theme_op(model, op);
            }
            // The filter was clicked, not the section: the focus stays where it is.
            self.focus_filter = false;
            self.scrolled_to = None;
        }
        clicked
    }

    /// The page of the section under the "Modified only" filter: its modified settings,
    /// without its lists, its theme editor or its shortcuts.
    fn modified_body(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel, edits: &mut Edits) {
        for message in model.section_errors(self.section) {
            error_label(ui, message);
        }
        if self.section == SettingsSection::Theme {
            for message in model.theme_errors() {
                error_label(ui, message);
            }
        }
        ui.add_space(4.0);
        let shown = search::modified_shown(model, lang, self.section, self.marks.query());
        if shown.is_empty() {
            let none = Msg::Settings(SettingsMsg::NoModifiedShown);
            ui.show_label(i18n::text(lang, &none).weak());
            return;
        }
        // Without its switch above them, disabled fields would not say why.
        if model.quick_terminal_disabled(self.section)
            && !shown.contains(&Field::QuickTerminalEnabled)
        {
            let off = Msg::Settings(SettingsMsg::QuickTerminalDisabled);
            ui.show_label(i18n::text(lang, &off).weak().small());
            ui.add_space(ROW_GAP);
        }
        // The keyboard section leaves its two files to lock their own blocks.
        ui.add_enabled_ui(model.locked().is_none(), |ui| {
            let (changes, help) = (&mut edits.changes, &mut edits.help);
            self.field_groups(ui, lang, model, Some(&shown), changes, help);
        });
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
                ui.show_label(label(Msg::Terminal(TerminalMsg::HelpNoResults)).weak());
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
            group_title(
                ui,
                self.marks
                    .text(label(Msg::Settings(SettingsMsg::SidebarGroup(group)))),
            );
            for section in shown {
                let selected = self.section == section;
                let name = label(Msg::Settings(SettingsMsg::Section(section)));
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
        self.modified_only = false;
        if self.section == section {
            return None;
        }
        self.open_section(section)
    }

    /// Shows `section` from its top, see [`Self::select_section`].
    fn open_section(&mut self, section: SettingsSection) -> Option<ThemeOp> {
        #[cfg(test)]
        {
            self.scroll = 0.0;
        }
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
        self.confirm_erase = false;
        self.confirm_reset = false;
        self.hex = None;
        self.snippets.clear();
        self.profiles.clear();
        self.layouts.clear();
        self.triggers.close();
        self.filter = ShortcutFilter::None;
        self.adapted_to = None;
        self.filter_before_search = None;
        self.modes_before_search = None;
        self.focus_filter =
            section == SettingsSection::Keyboard && self.search.is_empty() && !self.modified_only;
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
            .flat_map(|query| search::found_modes(&modes, model.platform(), lang, query))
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
                self.field_groups(ui, lang, model, None, changes, help);
            });
            let title = self.marks.text(i18n::text(
                lang,
                &Msg::Settings(SettingsMsg::ShortcutsTitle),
            ));
            self.marks.heading(ui, title);
            ui.separator();
            ui.add_enabled_ui(model.shortcuts_locked().is_none(), |ui| {
                self.shortcuts(ui, lang, model, changes);
                self.modes(ui, lang, model, changes);
            });
            return;
        }
        self.field_groups(ui, lang, model, None, changes, help);
        if self.section == SettingsSection::Font {
            self.font_fallback(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Links {
            self.open_rules(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Hints {
            self.hint_patterns(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Secrets {
            self.secret_rules(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Ssh {
            self.ssh_hosts(ui, lang, model, changes);
        }
        if self.section == SettingsSection::History {
            self.history_state(ui, lang, model, &mut edits.history_ops);
            self.history_lists(ui, lang, model, changes);
        }
        if self.section == SettingsSection::Assistant {
            self.assistant_providers(ui, lang, model, &mut edits.assistant_ops);
            return;
        }
        if self.section == SettingsSection::Effects {
            ui.add_space(4.0);
            let link = i18n::text(lang, &Msg::Settings(SettingsMsg::EffectsGuide)).small();
            if ui.show_link(link).clicked() {
                *guide = Some(EFFECTS_GUIDE);
            }
        }
        if self.section == SettingsSection::Theme {
            self.theme_editor(ui, lang, model, edits);
        }
        if self.section == SettingsSection::Updates {
            // Under the grid: it opens a page, it is not a setting.
            ui.add_space(4.0);
            if ui
                .show_button(i18n::text(lang, &Msg::Terminal(TerminalMsg::WhatsNewTitle)))
                .clicked()
            {
                edits.open_changelog = true;
            }
        }
    }

    /// One box of the `fields` of `section`, outside the settings window (the first steps
    /// window): the problems of the files, then the fields, without the links to the help
    /// panel. Returns what to write.
    pub fn show_fields(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        section: SettingsSection,
        fields: &[Field],
    ) -> Edits {
        let mut edits = Edits::default();
        file_problems(ui, lang, model, section, &mut edits);
        for message in model.section_errors(section) {
            error_label(ui, message);
        }
        if section == SettingsSection::Theme {
            for message in model.theme_errors() {
                error_label(ui, message);
            }
        }
        self.outside_settings = true;
        let label_width = label_width(ui, lang, model, fields);
        ui.add_enabled_ui(model.locked().is_none(), |ui| {
            group(ui, None, |ui| {
                Grid::new(("settings_shown_fields", section))
                    .num_columns(2)
                    .spacing([16.0, ROW_GAP])
                    .show(ui, |ui| {
                        for &field in fields {
                            if model.visible(field) {
                                self.field_rows(
                                    ui,
                                    lang,
                                    model,
                                    field,
                                    label_width,
                                    &mut edits.changes,
                                    &mut edits.help,
                                );
                            }
                        }
                    });
            });
        });
        edits
    }

    /// The help of the first steps window: the problems of the files, the switch of the
    /// tips and explanations, what `intro` says of the assistant, then its providers,
    /// without the links to the help panel. Returns what to do.
    pub fn show_providers(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        intro: impl FnOnce(&mut Ui),
    ) -> Edits {
        let section = SettingsSection::Assistant;
        let mut edits = Edits::default();
        file_problems(ui, lang, model, section, &mut edits);
        for message in model.section_errors(section) {
            error_label(ui, message);
        }
        self.outside_settings = true;
        ui.add_enabled_ui(model.locked().is_none(), |ui| {
            let (changes, help) = (&mut edits.changes, &mut edits.help);
            self.switch(ui, lang, model, Field::HelpTips, changes, help);
            ui.add_space(2.0 * GROUP_GAP);
            intro(ui);
            self.assistant_providers(ui, lang, model, &mut edits.assistant_ops);
        });
        edits
    }

    /// The boxes of the section, their labels in a column of the same width; with `only`,
    /// of those fields alone.
    fn field_groups(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        only: Option<&[Field]>,
        changes: &mut Vec<Change>,
        help: &mut Option<Field>,
    ) {
        let label_width =
            MARK_WIDTH + label_width(ui, lang, model, model::section_fields(self.section));
        let shown =
            |field: Field| model.visible(field) && only.is_none_or(|only| only.contains(&field));
        for (index, &(title, fields)) in model::section_groups(self.section).iter().enumerate() {
            if let [field] = *fields
                && HEAD_SWITCHES.contains(&field)
            {
                if !shown(field) {
                    continue;
                }
                // It governs what is under it: above, outside the boxes.
                self.switch(ui, lang, model, field, changes, help);
                ui.add_space(GROUP_GAP);
                continue;
            }
            if !fields.iter().any(|&field| shown(field)) {
                continue;
            }
            if let Some(title) = title {
                self.marks.title(ui, lang, title);
            }
            group(ui, None, |ui| {
                let rows = |field: &Field| shown(*field) && !EFFECT_SWITCHES.contains(field);
                if fields.iter().any(rows) {
                    Grid::new(("settings_fields", self.section, index))
                        .num_columns(2)
                        .spacing([16.0, ROW_GAP])
                        .show(ui, |ui| {
                            for &field in fields.iter().filter(|field| rows(field)) {
                                self.field_rows(ui, lang, model, field, label_width, changes, help);
                            }
                        });
                }
                // Under the lists, each with its label next to it.
                for &field in fields {
                    if EFFECT_SWITCHES.contains(&field) && shown(field) {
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
        ui.horizontal(|ui| {
            if !self.outside_settings {
                modified_mark(ui, model.is_modified(field));
            }
            self.marks.label(ui, self.marks.field(lang, field));
        });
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
            let linked = !self.outside_settings;
            field_hint(ui, &self.marks, lang, field, linked.then_some(help));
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
        ui.horizontal(|ui| {
            if !self.outside_settings {
                modified_mark(ui, model.is_modified(field));
            }
            if self.marks.checkbox(ui, &mut on, text).changed() {
                self.write_input(model, field, Input::Toggle(on), changes);
            }
            self.reset_button(ui, lang, model, field, changes);
        });
        // Under the checkbox, past the column of the mark.
        let mark = if self.outside_settings {
            0.0
        } else {
            MARK_WIDTH
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(mark);
            ui.vertical(|ui| {
                ui.indent((field, "hint"), |ui| {
                    let linked = !self.outside_settings;
                    field_hint(ui, &self.marks, lang, field, linked.then_some(help));
                });
                if field == Field::QuickTerminalEnabled
                    && model.quick_terminal_disabled(self.section)
                {
                    ui.indent((field, "disabled"), |ui| {
                        ui.show_label(
                            i18n::text(lang, &Msg::Settings(SettingsMsg::QuickTerminalDisabled))
                                .weak()
                                .small(),
                        );
                    });
                }
                for message in model.field_errors(field) {
                    error_label(ui, message);
                }
            });
        });
    }

    /// The button giving the modified `field` its default back, after its control;
    /// returns whether it was clicked.
    fn reset_button(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
        changes: &mut Vec<Change>,
    ) -> bool {
        if self.outside_settings || !model.is_modified(field) {
            return false;
        }
        let value = default_text(lang, model, field);
        let hint = i18n::text(lang, &Msg::Settings(SettingsMsg::ResetToDefault { value }));
        let side = ui.spacing().interact_size.y;
        let font = FontId::new(
            TextStyle::Button.resolve(ui.style()).size,
            FontFamily::Name(fonts::ICONS.into()),
        );
        let icon = RichText::new(RESET_ICON).font(font);
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = Vec2::ZERO;
                ui.add(
                    Button::new(icon)
                        .frame_when_inactive(false)
                        .min_size(Vec2::splat(side)),
                )
            })
            .inner;
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &*hint));
        let clicked = response.on_hover_text(hint).clicked();
        if clicked {
            self.forget_input(field);
            changes.extend(model.reset(field));
        }
        clicked
    }

    /// Drops what is being typed or captured for `field`.
    fn forget_input(&mut self, field: Field) {
        self.editing.remove(&field);
        self.input_errors.remove(&field);
        self.sliding.remove(&field);
        self.shader_fields.remove(&field);
        if self.capturing == Some(Capture::Field(field)) {
            self.capturing = None;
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
        let reset = ui
            .horizontal(|ui| {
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
                self.reset_button(ui, lang, model, field, changes)
            })
            .inner;
        if reset || shown != FILE_CHOICE {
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
        if model::widget(field) == Widget::Shortcut {
            if let Some(input) = self.shortcut_field(ui, lang, model, field, changes) {
                self.write_input(model, field, input, changes);
            }
            return;
        }
        ui.horizontal(|ui| {
            if let Some(input) = self.control(ui, lang, model, field) {
                self.write_input(model, field, input, changes);
            }
            self.reset_button(ui, lang, model, field, changes);
        });
    }

    /// The control of a field shown on one line; returns what the user did to it.
    fn control(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        field: Field,
    ) -> Option<Input> {
        match model::widget(field) {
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
            // Drawn by `shortcut_field`, which takes more than one line.
            Widget::Shortcut => None,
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
        }
    }

    /// Adds the changes `input` makes to `field`, or keeps why it was refused.
    /// The changes turning on the switch `field`.
    pub fn turn_on(&mut self, model: &SettingsModel, field: Field) -> Vec<Change> {
        let mut changes = Vec::new();
        self.write_input(model, field, Input::Toggle(true), &mut changes);
        changes
    }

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
        changes: &mut Vec<Change>,
    ) -> Option<Input> {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let text = model.text(field);
        let capturing = self.capturing == Some(Capture::Field(field));
        let mut input = None;
        ui.horizontal(|ui| {
            if text.is_empty() {
                if !capturing {
                    ui.show_label(label(Msg::Settings(SettingsMsg::NoShortcut)).weak());
                }
            } else {
                let shortcut = Shortcut::parse(&text).map_or_else(
                    |_| text.clone(),
                    |shortcut| shortcut.display_on(model.platform()),
                );
                if ui
                    .add(chip(&shortcut))
                    .on_hover_text(label(Msg::Settings(SettingsMsg::RemoveShortcut)))
                    .clicked()
                {
                    self.capturing = None;
                    input = Some(Input::Text(String::new()));
                }
            }
            if capturing {
                if ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked()
                {
                    self.capturing = None;
                }
            } else {
                let start = if text.is_empty() {
                    Msg::Settings(SettingsMsg::AddShortcut)
                } else {
                    Msg::Settings(SettingsMsg::ChangeShortcut)
                };
                if ui.show_button(label(start)).clicked() {
                    self.capturing = Some(Capture::Field(field));
                    self.conflict = None;
                }
            }
            self.reset_button(ui, lang, model, field, changes);
        });
        if capturing {
            ui.show_label(label(Msg::Settings(SettingsMsg::PressShortcut)).weak());
        }
        input
    }
}

/// The column of the mark of a modified setting: a dot in the accent color when
/// `modified`, its width kept otherwise so that the labels do not move.
fn modified_mark(ui: &mut Ui, modified: bool) {
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
    let size = Vec2::new(MARK_WIDTH, 2.0 * MARK_RADIUS);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.spacing_mut().item_spacing.x = spacing;
    if modified {
        let center = Pos2::new(rect.left() + MARK_RADIUS, rect.center().y);
        let color = ui.visuals().hyperlink_color;
        ui.painter().circle_filled(center, MARK_RADIUS, color);
    }
}

/// The default of `field` as its control would show it.
fn default_text(lang: Lang, model: &SettingsModel, field: Field) -> String {
    let message = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg)).into_string();
    let value = model.default_value(field);
    match value {
        model::Value::Bool(true) => message(SettingsMsg::DefaultOn),
        model::Value::Bool(false) => message(SettingsMsg::DefaultOff),
        _ => {
            let value = model.value_text(value);
            if model::widget(field) == Widget::Shortcut {
                return match Shortcut::parse(&value) {
                    Ok(shortcut) => shortcut.display_on(model.platform()),
                    Err(_) if value.is_empty() => message(SettingsMsg::NoShortcut),
                    Err(_) => value,
                };
            }
            let choice = model
                .choices(field)
                .into_iter()
                .find(|choice| choice.value == value);
            match choice.and_then(|choice| choice.label) {
                Some(label) => i18n::text(lang, &label).into_string(),
                None if value.is_empty() => message(SettingsMsg::DefaultEmpty),
                None => value,
            }
        }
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

/// Width of the longest label of the grids of `fields`.
fn label_width(ui: &Ui, lang: Lang, model: &SettingsModel, fields: &[Field]) -> f32 {
    let font = TextStyle::Body.resolve(ui.style());
    fields
        .iter()
        .filter(|&&field| {
            model.visible(field)
                && !HEAD_SWITCHES.contains(&field)
                && !EFFECT_SWITCHES.contains(&field)
        })
        .map(|&field| {
            let text = i18n::text(lang, &Msg::Settings(SettingsMsg::Field(field))).into_string();
            ui.painter()
                .layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max)
}

/// A combo box of the field's choices; returns the picked value when it changed.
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
    let index = choices.iter().position(|choice| choice.value == current);
    let selected = index.map(|index| labels[index].clone()).unwrap_or_default();
    search_combo(ui, ("settings_choice", field), selected, &labels, index)
        .map(|index| choices[index].value.clone())
}

/// A combo box of `labels` showing `selected`, `current` being its entry; returns the
/// entry picked when it is another one. While it is open, typing the start of an entry
/// highlights it and scrolls to it, and `Enter` picks it.
fn search_combo(
    ui: &mut Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    selected: UiText,
    labels: &[UiText],
    current: Option<usize>,
) -> Option<usize> {
    let search_id = ui.make_persistent_id((salt, "search"));
    let mut picked = None;
    let popup = ComboBox::from_id_salt(salt)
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
            let moved = search.type_text(&typed, now, labels);
            for (index, label) in labels.iter().enumerate() {
                let found = search.found == Some(index);
                let is_current = current == Some(index);
                let response = ui.show_selectable(is_current || found, label.clone());
                if found && moved {
                    response.scroll_to_me(Some(Align::Center));
                }
                if (response.clicked() || (found && enter)) && !is_current {
                    picked = Some(index);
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
fn file_problems(
    ui: &mut Ui,
    lang: Lang,
    model: &SettingsModel,
    section: SettingsSection,
    edits: &mut Edits,
) {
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
        ui.show_label(label(Msg::Settings(SettingsMsg::FixFileByHand)));
        shown = true;
    }
    if let Some(reason) = model.unavailable(section) {
        warn_label(ui, label(reason));
        shown = true;
    }
    if let Some(error) = model.write_error() {
        error_label(
            ui,
            label(Msg::Settings(SettingsMsg::CannotSave {
                error: error.into(),
            })),
        );
        shown = true;
    }
    let unknown = model.unknown_keys();
    if !unknown.is_empty() {
        ui.show_label(label(Msg::Settings(SettingsMsg::UnknownKeys)).strong());
        Grid::new("settings_unknown_keys")
            .num_columns(2)
            .spacing([16.0, ROW_GAP])
            .show(ui, |ui| {
                for entry in unknown {
                    let text = match entry.line {
                        Some(line) => label(Msg::Settings(SettingsMsg::KeyAtLine {
                            key: entry.key.to_owned(),
                            line,
                        })),
                        None => UiText::user(entry.key),
                    };
                    warn_label(ui, text.after(format!("{}: ", model.file_name(entry.file))));
                    if ui
                        .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                        .clicked()
                    {
                        edits
                            .key_removals
                            .push((entry.file.to_owned(), entry.key.to_owned()));
                    }
                    ui.end_row();
                }
            });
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

/// The line under the control of `field`: what it does and its default, then, with
/// `help`, the link asking for its help in it.
fn field_hint(
    ui: &mut Ui,
    marks: &Marks,
    lang: Lang,
    field: Field,
    help: Option<&mut Option<Field>>,
) {
    ui.horizontal_wrapped(|ui| {
        let hint = marks.text(i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::FieldHint(field)),
        ));
        marks.label(ui, hint.weak().small());
        let Some(help) = help else {
            return;
        };
        let more = i18n::text(lang, &Msg::Terminal(TerminalMsg::HelpLearnMore)).small();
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
        SettingsSection::History => '\u{e1a0}',       // clock-counter-clockwise
        SettingsSection::Blocks => '\u{f001}',        // block, drawn by the subset script
        SettingsSection::Cursor => '\u{e7d8}',        // cursor-text
        SettingsSection::Effects => '\u{e6a2}',       // sparkle
        SettingsSection::Selection => '\u{e69a}',     // selection
        SettingsSection::Links => '\u{e2e2}',         // link
        SettingsSection::Hints => '\u{e478}',         // tag
        SettingsSection::Secrets => '\u{e4e2}',       // warning-circle
        SettingsSection::Tabs => '\u{e778}',          // tabs
        SettingsSection::Presentation => '\u{f003}', // projection screen, drawn by the subset script
        SettingsSection::Theme => '\u{e6c8}',        // palette
        SettingsSection::Profiles => '\u{e4c2}',     // user
        SettingsSection::Layouts => '\u{e6d6}',      // layout
        SettingsSection::Keyboard => '\u{e2d8}',     // keyboard
        SettingsSection::Notifications => '\u{e0ce}', // bell
        SettingsSection::Triggers => '\u{e1d6}',     // crosshair
        SettingsSection::QuickTerminal => '\u{e2de}', // lightning
        SettingsSection::Snippets => '\u{e1bc}',     // code
        SettingsSection::Ssh => '\u{eae8}',          // terminal-window
        SettingsSection::Assistant => '\u{f000}',    // robot, drawn by the subset script
        SettingsSection::Updates => '\u{e094}',      // arrows-clockwise
        SettingsSection::Help => '\u{e3e8}',         // question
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
    let names = SettingsSection::ALL
        .map(|section| i18n::text(lang, &Msg::Settings(SettingsMsg::Section(section))));
    let titles = SidebarGroup::ALL
        .map(|group| i18n::text(lang, &Msg::Settings(SettingsMsg::SidebarGroup(group))));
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
mod tests;
