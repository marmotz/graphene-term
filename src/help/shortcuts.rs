//! The cheat sheet of the shortcuts: a page of the help panel generated from the
//! shortcuts in use, the changes of `keybindings.toml` included, rather than read from
//! the guide.
//!
//! The actions are listed by group ([`ActionGroup`]), in the order the shortcuts
//! section of the settings shows them too ([`Keybindings::rows`]); the keys of the
//! prompt and of the command palette, which cannot be changed, follow in groups of
//! their own. The groups are folded when the page opens; a filter unfolds those where
//! it finds a row.

use crate::i18n::ActionMsg;
use std::collections::BTreeSet;

use egui::{
    CornerRadius, CursorIcon, FontId, Galley, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2,
};
use std::sync::Arc;

use super::search::fold;
use super::theme::{self, BODY, Faces, RADIUS, SMALL, Theme};
use super::{Side, chevron};
use crate::i18n::{self, Lang, Msg, SettingsMsg, TerminalMsg};
use crate::input::keybindings::{KeySequence, Keybindings, MAC_MODIFIER_SYMBOLS, Shortcut};
use crate::input::platform::Platform;
use crate::input::{Action, ActionGroup};
use crate::renderer::egui_layer::search_box::search_box;

/// A group of the cheat sheet whose keys cannot be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FixedGroup {
    /// The keys of the input editor, at the prompt.
    Prompt,
    /// The keys of the command palette.
    Palette,
}

impl FixedGroup {
    /// Every group, in display order.
    pub const ALL: [FixedGroup; 2] = [FixedGroup::Prompt, FixedGroup::Palette];

    /// Selector key of the group in the Fluent files.
    pub fn key(self) -> &'static str {
        match self {
            FixedGroup::Prompt => "prompt",
            FixedGroup::Palette => "palette",
        }
    }

    /// The keys of the group on `platform`, each with what it does.
    fn rows(self, platform: Platform) -> &'static [(SheetKey, &'static [&'static str])] {
        match self {
            FixedGroup::Prompt => prompt_keys(platform),
            FixedGroup::Palette => PALETTE_KEYS,
        }
    }
}

/// What keys of the prompt or of the command palette do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetKey {
    Word,
    DeleteWord,
    Line,
    Buffer,
    SelectChar,
    SelectLine,
    SelectToLine,
    SelectWord,
    SelectAll,
    NewLine,
    PaletteChoose,
    PaletteRun,
    PaletteSplitHost,
    PaletteHelp,
    PaletteClose,
}

impl SheetKey {
    /// Every key, in display order.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "only the tests go through every text")
    )]
    pub const ALL: [SheetKey; 15] = [
        SheetKey::Word,
        SheetKey::DeleteWord,
        SheetKey::Line,
        SheetKey::Buffer,
        SheetKey::SelectChar,
        SheetKey::SelectLine,
        SheetKey::SelectToLine,
        SheetKey::SelectWord,
        SheetKey::SelectAll,
        SheetKey::NewLine,
        SheetKey::PaletteChoose,
        SheetKey::PaletteRun,
        SheetKey::PaletteSplitHost,
        SheetKey::PaletteHelp,
        SheetKey::PaletteClose,
    ];

    /// Selector key in the Fluent files.
    pub fn key(self) -> &'static str {
        match self {
            SheetKey::Word => "word",
            SheetKey::DeleteWord => "delete-word",
            SheetKey::Line => "line",
            SheetKey::Buffer => "buffer",
            SheetKey::SelectChar => "select-char",
            SheetKey::SelectLine => "select-line",
            SheetKey::SelectToLine => "select-to-line",
            SheetKey::SelectWord => "select-word",
            SheetKey::SelectAll => "select-all",
            SheetKey::NewLine => "new-line",
            SheetKey::PaletteChoose => "palette-choose",
            SheetKey::PaletteRun => "palette-run",
            SheetKey::PaletteSplitHost => "palette-split-host",
            SheetKey::PaletteHelp => "palette-help",
            SheetKey::PaletteClose => "palette-close",
        }
    }
}

/// The keys of the input editor (`input::input_editor::editor_command`) on `platform`,
/// each pair the two ways of one motion.
fn prompt_keys(platform: Platform) -> &'static [(SheetKey, &'static [&'static str])] {
    match platform {
        Platform::Linux => PROMPT_KEYS,
        Platform::Mac => MAC_PROMPT_KEYS,
    }
}

const PROMPT_KEYS: &[(SheetKey, &[&str])] = &[
    (SheetKey::Word, &["Ctrl+Left", "Ctrl+Right"]),
    (SheetKey::DeleteWord, &["Ctrl+Backspace", "Ctrl+Delete"]),
    (SheetKey::Line, &["Home", "End"]),
    (SheetKey::Buffer, &["Ctrl+Home", "Ctrl+End"]),
    (SheetKey::SelectChar, &["Shift+Left", "Shift+Right"]),
    (SheetKey::SelectLine, &["Shift+Up", "Shift+Down"]),
    (SheetKey::SelectToLine, &["Shift+Home", "Shift+End"]),
    (
        SheetKey::SelectWord,
        &["Ctrl+Shift+Left", "Ctrl+Shift+Right"],
    ),
    (SheetKey::SelectAll, &["Ctrl+A"]),
    (SheetKey::NewLine, &["Shift+Enter"]),
];

/// [`PROMPT_KEYS`] on macOS. `Home` and `End`, with `Shift` or not, work too.
const MAC_PROMPT_KEYS: &[(SheetKey, &[&str])] = &[
    (SheetKey::Word, &["Alt+Left", "Alt+Right"]),
    (SheetKey::DeleteWord, &["Alt+Backspace", "Alt+Delete"]),
    (SheetKey::Line, &["Cmd+Left", "Cmd+Right"]),
    (SheetKey::Buffer, &["Cmd+Up", "Cmd+Down"]),
    (SheetKey::SelectChar, &["Shift+Left", "Shift+Right"]),
    (SheetKey::SelectLine, &["Shift+Up", "Shift+Down"]),
    (
        SheetKey::SelectToLine,
        &["Cmd+Shift+Left", "Cmd+Shift+Right"],
    ),
    (SheetKey::SelectWord, &["Alt+Shift+Left", "Alt+Shift+Right"]),
    (SheetKey::SelectAll, &["Cmd+A"]),
    (SheetKey::NewLine, &["Shift+Enter"]),
];

/// The keys of the command palette (`renderer::chrome::command_palette`).
const PALETTE_KEYS: &[(SheetKey, &[&str])] = &[
    (SheetKey::PaletteChoose, &["Up", "Down"]),
    (SheetKey::PaletteRun, &["Enter"]),
    (SheetKey::PaletteSplitHost, &["Shift+Enter", "Alt+Enter"]),
    (SheetKey::PaletteHelp, &["F1"]),
    (SheetKey::PaletteClose, &["Escape"]),
];

/// A group of the cheat sheet, in display order: the groups of actions, then the
/// fixed ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SheetGroup {
    Actions(ActionGroup),
    Fixed(FixedGroup),
}

/// How the shortcuts of a row read together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joiner {
    /// Either one does it: "or".
    Or,
    /// Each does one of the two ways the row names: "/".
    Pair,
}

/// A row of the cheat sheet: what it does and its shortcuts, as shown
/// (`Ctrl+Shift+T`, `⇧⌘T` on macOS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRow {
    pub name: String,
    pub shortcuts: Vec<String>,
    /// The same shortcuts as `keybindings.toml` writes them (`Cmd+Shift+T`), which the
    /// filter finds too.
    pub labels: Vec<String>,
    pub joiner: Joiner,
}

/// The groups of the cheat sheet, each with its rows, the names in `lang`: the actions
/// with the shortcuts of `keys`, then the keys of the prompt and of the palette.
pub fn sheet(keys: &Keybindings, lang: Lang) -> Vec<(SheetGroup, Vec<SheetRow>)> {
    let platform = keys.platform();
    let row = |name: String, keys: &[Shortcut], joiner: Joiner| SheetRow {
        name,
        shortcuts: keys.iter().map(|key| key.display_on(platform)).collect(),
        labels: keys.iter().map(|key| key.label_on(platform)).collect(),
        joiner,
    };
    let action_row = |action: Action, shortcuts: &[KeySequence]| SheetRow {
        name: i18n::text(lang, &action.label()).into(),
        shortcuts: shortcuts.iter().map(|s| s.display_on(platform)).collect(),
        labels: shortcuts.iter().map(|s| s.label_on(platform)).collect(),
        joiner: Joiner::Or,
    };
    let rows = keys.rows();
    let mut groups: Vec<(SheetGroup, Vec<SheetRow>)> = ActionGroup::ALL
        .into_iter()
        .map(|group| {
            let rows = rows
                .iter()
                // The movements of the copy mode are keys of the mode, not shortcuts.
                .filter(|(action, _)| action.group() == group && !action.is_copy_mode_key())
                .map(|(action, shortcuts)| action_row(*action, shortcuts))
                .collect();
            (SheetGroup::Actions(group), rows)
        })
        .collect();
    for group in FixedGroup::ALL {
        let rows = group
            .rows(platform)
            .iter()
            .map(|&(key, shortcuts)| {
                let name = i18n::text(lang, &Msg::Terminal(TerminalMsg::HelpSheetKey(key)));
                // Every fixed key is a shortcut label (tested).
                let parsed: Vec<Shortcut> = shortcuts
                    .iter()
                    .filter_map(|label| Shortcut::parse(label).ok())
                    .collect();
                row(name.into(), &parsed, Joiner::Pair)
            })
            .collect();
        groups.push((SheetGroup::Fixed(group), rows));
    }
    groups
}

/// `groups` with only the rows whose name or a shortcut contains `query`, case and
/// accents aside; every group stays, even without row.
pub fn filtered(
    groups: Vec<(SheetGroup, Vec<SheetRow>)>,
    query: &str,
) -> Vec<(SheetGroup, Vec<SheetRow>)> {
    let query = fold(query.trim());
    if query.is_empty() {
        return groups;
    }
    groups
        .into_iter()
        .map(|(group, rows)| {
            let rows = rows
                .into_iter()
                .filter(|row| {
                    fold(&row.name).contains(&query)
                        || row
                            .shortcuts
                            .iter()
                            .chain(&row.labels)
                            .any(|s| fold(s).contains(&query))
                })
                .collect();
            (group, rows)
        })
        .collect()
}

/// The keys of a shown shortcut, each drawn as a key cap: `Ctrl++` is `Ctrl` and `+`,
/// `⇧⌘T` is `⇧`, `⌘` and `T`.
pub fn key_caps(shown: &str) -> Vec<&str> {
    let mut caps = Vec::new();
    let mut rest = shown;
    while let Some(symbol) = rest.chars().next()
        && MAC_MODIFIER_SYMBOLS
            .iter()
            .any(|&(_, known)| known == symbol)
        && rest.len() > symbol.len_utf8()
    {
        let (cap, after) = rest.split_at(symbol.len_utf8());
        caps.push(cap);
        rest = after;
    }
    let (mods, key) = if rest == "+" {
        ("", "+")
    } else if let Some(mods) = rest.strip_suffix("++") {
        (mods, "+")
    } else {
        rest.rsplit_once('+').unwrap_or(("", rest))
    };
    caps.extend(mods.split('+').filter(|part| !part.is_empty()));
    caps.push(key);
    caps
}

/// Height of the heading of a group, in points.
const HEADER_HEIGHT: f32 = 40.0;
/// Space before the name of a group and its rows: past the chevron.
const INDENT: f32 = 32.0;
/// Space on the right of a row and of the count of a group.
const RIGHT_PAD: f32 = 10.0;
/// Space above and below the text of a row.
const ROW_PAD: f32 = 7.0;
/// Height of a key cap.
const CAP_HEIGHT: f32 = 22.0;
/// Space inside a key cap, on its sides.
const CAP_PAD: f32 = 7.0;
/// Space between two key caps of one shortcut.
const CAP_GAP: f32 = 4.0;
/// Space around the word between two shortcuts.
const JOIN_GAP: f32 = 7.0;
/// Space between the name of a row and its shortcuts on one line.
const NAME_GAP: f32 = 16.0;
/// Space between two lines of key caps, and between a name and the keys below it.
const LINE_GAP: f32 = 6.0;
/// Height of the buttons of the toolbar.
const BUTTON_HEIGHT: f32 = 30.0;

/// What the user asked of the cheat sheet in a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SheetOutcome {
    /// "Edit": the shortcuts section of the settings.
    pub edit: bool,
    /// The link to the page of the guide on the shortcuts.
    pub guide: bool,
}

/// A part of the cheat sheet drawn, for the tests of its layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Title,
    Control,
    Header,
    Name,
    Cap,
    Join,
}

/// The state of the cheat sheet: its filter and the groups unfolded.
#[derive(Debug, Default)]
pub struct ShortcutSheet {
    /// The text of the filter field.
    pub filter: String,
    /// The groups unfolded.
    unfolded: BTreeSet<SheetGroup>,
    /// The groups unfolded before the filter was typed, given back when it is cleared.
    before_filter: Option<BTreeSet<SheetGroup>>,
    /// Where each part was drawn in the last frame.
    #[cfg(test)]
    pub drawn: Vec<(Part, Rect)>,
}

/// One thing of the line of the shortcuts of a row.
#[derive(Debug, Clone)]
enum Item {
    /// A key, in a cap.
    Cap(Arc<Galley>),
    /// A word between two shortcuts, or that there is none.
    Word(Arc<Galley>),
}

impl Item {
    fn width(&self) -> f32 {
        match self {
            Item::Cap(galley) => cap_width(galley),
            Item::Word(galley) => galley.size().x,
        }
    }
}

/// Width of the cap of the key written `galley`: at least square.
fn cap_width(galley: &Galley) -> f32 {
    (galley.size().x + 2.0 * CAP_PAD).max(CAP_HEIGHT)
}

impl ShortcutSheet {
    /// Every group folded and the filter cleared: the page as it opens.
    pub fn reset(&mut self) {
        self.filter.clear();
        self.unfolded.clear();
        self.before_filter = None;
    }

    /// Whether `group` is unfolded.
    pub fn is_unfolded(&self, group: SheetGroup) -> bool {
        self.unfolded.contains(&group)
    }

    /// Folds `group`, or unfolds it.
    pub fn toggle(&mut self, group: SheetGroup) {
        if !self.unfolded.remove(&group) {
            self.unfolded.insert(group);
        }
    }

    /// Unfolds `groups`, the others folded.
    pub fn unfold_all(&mut self, groups: impl IntoIterator<Item = SheetGroup>) {
        self.unfolded = groups.into_iter().collect();
    }

    /// Folds every group.
    pub fn fold_all(&mut self) {
        self.unfolded.clear();
    }

    /// Takes the text of the filter just changed, which keeps rows in `found`: the
    /// groups found unfold, the others fold; clearing it gives back the groups unfolded
    /// before.
    pub fn filter_changed(&mut self, found: impl IntoIterator<Item = SheetGroup>) {
        if self.filter.trim().is_empty() {
            if let Some(before) = self.before_filter.take() {
                self.unfolded = before;
            }
        } else {
            if self.before_filter.is_none() {
                self.before_filter = Some(self.unfolded.clone());
            }
            self.unfolded = found.into_iter().collect();
        }
    }

    /// Notes where a part was drawn, for the tests.
    #[cfg_attr(
        not(test),
        expect(clippy::unused_self, reason = "notes only in the tests")
    )]
    fn note(&mut self, part: Part, rect: Rect) {
        #[cfg(test)]
        self.drawn.push((part, rect));
        #[cfg(not(test))]
        let _ = (part, rect);
    }

    /// Lays the page out in `ui`, the column of the page: the title, the filter, the
    /// toolbar, then the groups with the shortcuts of `keys`, the texts in `lang`.
    #[expect(clippy::too_many_lines, reason = "egui layout of the whole view")]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        keys: &Keybindings,
        theme: &Theme,
        faces: &Faces,
    ) -> SheetOutcome {
        #[cfg(test)]
        self.drawn.clear();
        let mut outcome = SheetOutcome::default();
        let width = ui.available_width();
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let text = |msg: Msg| -> String { i18n::text(lang, &msg).into() };

        let h1 = theme::heading(1).text;
        let title = ui.painter().layout(
            text(Msg::Action(ActionMsg::ShowShortcuts)),
            faces.font(h1.size, true, false),
            theme.heading,
            width,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(width, title.size().y), Sense::hover());
        self.note(Part::Title, rect);
        ui.painter().galley(rect.min, title, theme.heading);
        ui.add_space(6.0);
        let intro = ui.painter().layout(
            text(Msg::Terminal(TerminalMsg::HelpShortcutsIntro)),
            FontId::proportional(BODY.size),
            theme.muted,
            width,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(width, intro.size().y), Sense::hover());
        ui.painter().galley(rect.min, intro, theme.muted);
        ui.add_space(20.0);

        let field = search_box(
            ui,
            &mut self.filter,
            "help_shortcuts_filter",
            lang,
            Msg::Terminal(TerminalMsg::HelpFilterShortcuts),
            theme.search_box(),
        );
        self.note(Part::Control, field.response.rect);
        let groups = filtered(sheet(keys, lang), &self.filter);
        if field.cleared || field.response.changed() {
            let found: Vec<SheetGroup> = groups
                .iter()
                .filter(|(_, rows)| !rows.is_empty())
                .map(|(group, _)| *group)
                .collect();
            self.filter_changed(found);
        }
        ui.add_space(10.0);
        self.toolbar(ui, lang, theme, faces, &groups, &mut outcome);
        ui.add_space(16.0);

        if groups.iter().all(|(_, rows)| rows.is_empty()) {
            let none = ui.painter().layout(
                text(Msg::Terminal(TerminalMsg::HelpNoResults)),
                FontId::proportional(BODY.size),
                theme.muted,
                width,
            );
            let (rect, _) =
                ui.allocate_exact_size(vec2(width, none.size().y + 12.0), Sense::hover());
            ui.painter().galley(rect.min, none, theme.muted);
        }
        let or = ui.painter().layout_no_wrap(
            text(Msg::Terminal(TerminalMsg::HelpOr)),
            FontId::proportional(SMALL.size),
            theme.muted,
        );
        let slash = ui.painter().layout_no_wrap(
            "/".to_owned(),
            FontId::proportional(SMALL.size),
            theme.muted,
        );
        let no_shortcut = ui.painter().layout_no_wrap(
            text(Msg::Terminal(TerminalMsg::HelpNoShortcut)),
            faces.font(SMALL.size, false, true),
            theme.muted,
        );
        let top = ui.cursor().top();
        ui.painter()
            .hline(ui.max_rect().x_range(), top, Stroke::new(1.0, theme.border));
        for (group, rows) in &groups {
            let name = match group {
                SheetGroup::Actions(group) => text(Msg::Action(ActionMsg::ActionGroup(*group))),
                SheetGroup::Fixed(group) => {
                    text(Msg::Terminal(TerminalMsg::HelpSheetGroup(*group)))
                }
            };
            self.header(ui, *group, name, rows.len(), theme, faces);
            if !rows.is_empty() && self.is_unfolded(*group) {
                ui.add_space(2.0);
                for row in rows {
                    let joiner = match row.joiner {
                        Joiner::Or => &or,
                        Joiner::Pair => &slash,
                    };
                    self.row(ui, row, joiner, &no_shortcut, theme);
                }
                ui.add_space(10.0);
            }
            let bottom = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                bottom,
                Stroke::new(1.0, theme.border),
            );
        }
        ui.add_space(20.0);
        if link(
            ui,
            &text(Msg::Terminal(TerminalMsg::HelpShortcutsGuide)),
            theme,
        )
        .clicked()
        {
            outcome.guide = true;
        }
        outcome
    }

    /// "Unfold all" and "Fold all" on the left, "Edit" on the right; "Edit" goes under
    /// them when the column is too narrow for the three.
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        theme: &Theme,
        faces: &Faces,
        groups: &[(SheetGroup, Vec<SheetRow>)],
        outcome: &mut SheetOutcome,
    ) {
        let width = ui.available_width();
        let label = |msg: Msg| -> String { i18n::text(lang, &msg).into() };
        let font = faces.font(SMALL.size + 0.5, true, false);
        let galley = |text: String| ui.painter().layout_no_wrap(text, font.clone(), theme.text);
        let unfold = galley(label(Msg::Settings(SettingsMsg::UnfoldAll)));
        let fold = galley(label(Msg::Settings(SettingsMsg::FoldAll)));
        let edit = galley(label(Msg::Terminal(TerminalMsg::HelpEditShortcuts)));
        let button_width = |galley: &Galley| galley.size().x + 24.0;
        let gap = 6.0;
        let left = button_width(&unfold) + gap + button_width(&fold);
        let one_line = left + 16.0 + button_width(&edit) <= width;
        let height = if one_line {
            BUTTON_HEIGHT
        } else {
            2.0 * BUTTON_HEIGHT + 8.0
        };
        let (bar, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let place = |x: f32, y: f32, galley: &Galley| {
            Rect::from_min_size(pos2(x, y), vec2(button_width(galley), BUTTON_HEIGHT))
        };
        let unfold_rect = place(bar.left(), bar.top(), &unfold);
        let fold_rect = place(unfold_rect.right() + gap, bar.top(), &fold);
        let edit_rect = if one_line {
            place(bar.right() - button_width(&edit), bar.top(), &edit)
        } else {
            place(
                bar.right() - button_width(&edit),
                bar.top() + BUTTON_HEIGHT + 8.0,
                &edit,
            )
        };
        let any = groups.iter().any(|(_, rows)| !rows.is_empty());
        if ghost_button(ui, unfold_rect, "help_unfold_all", unfold, any, theme).clicked() {
            self.unfold_all(
                groups
                    .iter()
                    .filter(|(_, rows)| !rows.is_empty())
                    .map(|(group, _)| *group),
            );
        }
        if ghost_button(ui, fold_rect, "help_fold_all", fold, any, theme).clicked() {
            self.fold_all();
        }
        if accent_button(ui, edit_rect, "help_edit_shortcuts", edit, theme).clicked() {
            outcome.edit = true;
        }
        for rect in [unfold_rect, fold_rect, edit_rect] {
            self.note(Part::Control, rect);
        }
    }

    /// The heading of `group`, named `name`, with `count` rows: a chevron, the name,
    /// the count in a pill. A click folds or unfolds it; a group without row is faded
    /// and cannot be clicked.
    fn header(
        &mut self,
        ui: &mut Ui,
        group: SheetGroup,
        name: String,
        count: usize,
        theme: &Theme,
        faces: &Faces,
    ) {
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, HEADER_HEIGHT),
            if count > 0 {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let response = ui.interact(
            rect,
            Id::unique(("help_sheet_group", group)),
            response.sense,
        );
        self.note(Part::Header, rect);
        let hovered = count > 0 && response.hovered();
        if hovered {
            ui.painter().rect_filled(
                rect.shrink2(vec2(0.0, 3.0)),
                CornerRadius::same(RADIUS),
                theme.hover,
            );
        }
        let response = if count > 0 {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        if response.clicked() {
            self.toggle(group);
        }
        let unfolded = count > 0 && self.is_unfolded(group);
        let (name_color, mark_color) = match (count, hovered) {
            (0, _) => (theme.muted, theme.muted),
            (_, true) => (theme.heading, theme.heading),
            _ => (theme.heading, theme.muted),
        };
        let center = pos2(rect.left() + 15.0, rect.center().y);
        let points = if unfolded {
            chevron_down(center, 4.0)
        } else {
            chevron(center, 4.0, Side::Right)
        };
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(1.6, mark_color)));

        let badge_text = ui.painter().layout_no_wrap(
            count.to_string(),
            faces.font(SMALL.size, true, false),
            theme.muted,
        );
        let badge = Rect::from_min_size(
            pos2(
                rect.right() - RIGHT_PAD - badge_text.size().x - 16.0,
                rect.center().y - 10.0,
            ),
            vec2(badge_text.size().x + 16.0, 20.0),
        );
        let name_galley = ui.painter().layout(
            name,
            faces.font(BODY.size, true, false),
            name_color,
            (badge.left() - 10.0 - rect.left() - INDENT).max(0.0),
        );
        let name_pos = pos2(
            rect.left() + INDENT,
            rect.center().y - name_galley.size().y / 2.0,
        );
        self.note(
            Part::Name,
            Rect::from_min_size(name_pos, name_galley.size()),
        );
        ui.painter().galley(name_pos, name_galley, name_color);
        ui.painter()
            .rect_filled(badge, CornerRadius::same(10), theme.surface);
        let text_pos = badge.center() - badge_text.size() / 2.0;
        ui.painter().galley(text_pos, badge_text, theme.muted);
    }

    /// A row: what it does, and its shortcuts in key caps on the right when both fit on
    /// one line, under it otherwise.
    #[expect(
        clippy::too_many_lines,
        reason = "egui layout of one row and its interactions"
    )]
    fn row(
        &mut self,
        ui: &mut Ui,
        row: &SheetRow,
        joiner: &Arc<Galley>,
        no_shortcut: &Arc<Galley>,
        theme: &Theme,
    ) {
        let width = ui.available_width();
        let inner = (width - INDENT - RIGHT_PAD).max(0.0);
        let cap_font = FontId::proportional(SMALL.size);
        // Each shortcut as its caps, the word to the next one after them: a shortcut is
        // kept on one line when it fits.
        let mut units: Vec<Vec<Item>> = Vec::new();
        for (index, shortcut) in row.shortcuts.iter().enumerate() {
            let mut unit: Vec<Item> = key_caps(shortcut)
                .into_iter()
                .map(|key| {
                    Item::Cap(ui.painter().layout_no_wrap(
                        key.to_owned(),
                        cap_font.clone(),
                        theme.heading,
                    ))
                })
                .collect();
            if index + 1 < row.shortcuts.len() {
                unit.push(Item::Word(joiner.clone()));
            }
            units.push(unit);
        }
        if units.is_empty() {
            units.push(vec![Item::Word(no_shortcut.clone())]);
        }
        let keys_width: f32 = units.iter().map(|unit| unit_width(unit)).sum::<f32>()
            + JOIN_GAP * (units.len() - 1) as f32;
        let name_font = FontId::proportional(BODY.size);
        let natural = ui
            .painter()
            .layout_no_wrap(row.name.clone(), name_font.clone(), theme.text)
            .size()
            .x;
        let one_line = natural + NAME_GAP + keys_width <= inner;
        let name = ui.painter().layout(
            row.name.clone(),
            name_font,
            theme.text,
            if one_line { natural + 1.0 } else { inner },
        );
        let top = ui.cursor().top();
        let left = ui.max_rect().left() + INDENT;
        let right = left + inner;
        let mut placed: Vec<(Item, Pos2)> = Vec::new();
        let (name_pos, height) = if one_line {
            let line = name.size().y.max(CAP_HEIGHT);
            let mut x = right - keys_width;
            let y = top + ROW_PAD + (line - CAP_HEIGHT) / 2.0;
            for (index, unit) in units.iter().enumerate() {
                if index > 0 {
                    x += JOIN_GAP;
                }
                for (i, item) in unit.iter().enumerate() {
                    placed.push((item.clone(), pos2(x, y)));
                    x += item.width();
                    if i + 1 < unit.len() {
                        x += item_gap(item, &unit[i + 1]);
                    }
                }
            }
            (
                pos2(left, top + ROW_PAD + (line - name.size().y) / 2.0),
                line + 2.0 * ROW_PAD,
            )
        } else {
            let keys_top = top + ROW_PAD + name.size().y + LINE_GAP;
            let mut x = left;
            let mut y = keys_top;
            let mut line_start = true;
            for (index, unit) in units.iter().enumerate() {
                let need = unit_width(unit);
                let lead = if index > 0 && !line_start {
                    JOIN_GAP
                } else {
                    0.0
                };
                if !line_start && x + lead + need > right {
                    x = left;
                    y += CAP_HEIGHT + LINE_GAP;
                    line_start = true;
                } else {
                    x += lead;
                }
                for (i, item) in unit.iter().enumerate() {
                    let gap = if i > 0 {
                        item_gap(&unit[i - 1], item)
                    } else {
                        0.0
                    };
                    if !line_start && x + gap + item.width() > right {
                        // A shortcut wider than the column breaks between its keys.
                        x = left;
                        y += CAP_HEIGHT + LINE_GAP;
                    } else {
                        x += gap;
                    }
                    placed.push((item.clone(), pos2(x, y)));
                    x += item.width();
                    line_start = false;
                }
            }
            // Each line ends on the right edge, as the keys of the rows on one line do.
            let mut start = 0;
            while start < placed.len() {
                let line_y = placed[start].1.y;
                let end = placed[start..]
                    .iter()
                    .position(|(_, pos)| pos.y != line_y)
                    .map_or(placed.len(), |offset| start + offset);
                let line_right = placed[start..end]
                    .iter()
                    .map(|(item, pos)| pos.x + item.width())
                    .fold(left, f32::max);
                let shift = (right - line_right).max(0.0);
                for (_, pos) in &mut placed[start..end] {
                    pos.x += shift;
                }
                start = end;
            }
            (pos2(left, top + ROW_PAD), y + CAP_HEIGHT + ROW_PAD - top)
        };
        ui.allocate_exact_size(vec2(width, height), Sense::hover());
        self.note(Part::Name, Rect::from_min_size(name_pos, name.size()));
        ui.painter().galley(name_pos, name, theme.text);
        for (item, pos) in placed {
            match item {
                Item::Cap(galley) => {
                    let rect = Rect::from_min_size(pos, vec2(cap_width(&galley), CAP_HEIGHT));
                    self.note(Part::Cap, rect);
                    key_cap(ui, rect, galley, theme);
                }
                Item::Word(galley) => {
                    let rect = Rect::from_min_size(
                        pos2(pos.x, pos.y + (CAP_HEIGHT - galley.size().y) / 2.0),
                        galley.size(),
                    );
                    self.note(Part::Join, rect);
                    ui.painter().galley(rect.min, galley, theme.muted);
                }
            }
        }
    }
}

/// Space between two things of a line of shortcuts: a word keeps more room.
fn item_gap(before: &Item, after: &Item) -> f32 {
    match (before, after) {
        (Item::Cap(_), Item::Cap(_)) => CAP_GAP,
        _ => JOIN_GAP,
    }
}

/// Width of `unit`, its things side by side.
fn unit_width(unit: &[Item]) -> f32 {
    let gaps: f32 = unit
        .windows(2)
        .map(|pair| item_gap(&pair[0], &pair[1]))
        .sum();
    unit.iter().map(Item::width).sum::<f32>() + gaps
}

/// The three points of a chevron pointing down, centered on `center`, `half` points
/// from its middle to its ends.
pub fn chevron_down(center: Pos2, half: f32) -> Vec<Pos2> {
    vec![
        pos2(center.x - half, center.y - half / 2.0),
        pos2(center.x, center.y + half / 2.0),
        pos2(center.x + half, center.y - half / 2.0),
    ]
}

/// A key cap in `rect` with the key written `galley`: a raised key, its lower edge
/// darker.
fn key_cap(ui: &Ui, rect: Rect, galley: Arc<Galley>, theme: &Theme) {
    let radius = CornerRadius::same(5);
    let face = if theme.dark { theme.hover } else { theme.field };
    let painter = ui.painter();
    painter.rect_filled(rect.translate(vec2(0.0, 1.5)), radius, theme.border);
    painter.rect(
        rect,
        radius,
        face,
        Stroke::new(1.0, theme.border),
        egui::StrokeKind::Inside,
    );
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, theme.heading);
}

/// A quiet button of the toolbar in `rect`, `galley` its text: tinted under the
/// mouse; faded while not `enabled`.
fn ghost_button(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    galley: Arc<Galley>,
    enabled: bool,
    theme: &Theme,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, Id::unique(id), sense);
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    let fill = if hovered { theme.hover } else { theme.surface };
    painter.rect_filled(rect, CornerRadius::same(RADIUS), fill);
    let color = match (enabled, hovered) {
        (false, _) => theme.muted,
        (true, true) => theme.heading,
        (true, false) => theme.text,
    };
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley_with_override_text_color(pos, galley, color);
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The main button of the toolbar in `rect`, `galley` its text: filled with the
/// accent color.
fn accent_button(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    galley: Arc<Galley>,
    theme: &Theme,
) -> egui::Response {
    let response = ui
        .interact(rect, Id::unique(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let fill = if response.hovered() {
        theme.accent_hover
    } else {
        theme.accent
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS), fill);
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley_with_override_text_color(pos, galley, theme.background);
    response
}

/// A link written `text`, in the accent color, underlined under the mouse.
fn link(ui: &mut Ui, text: &str, theme: &Theme) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::proportional(BODY.size),
        theme.accent,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let color = if response.hovered() {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(1.0, theme.accent_hover),
        );
        theme.accent_hover
    } else {
        theme.accent
    };
    ui.painter()
        .galley_with_override_text_color(rect.min, galley, color);
    response
}

#[cfg(test)]
mod tests;
