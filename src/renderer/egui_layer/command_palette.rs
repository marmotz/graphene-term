//! The egui drawing of a [`CommandPalette`]: its search field, the shown rows with the
//! icon of their group and the matching characters in the accent color, the titles of
//! the groups, the description of the selected one and the
//! foot. The window handles the keys and the input method, and edits the model: this
//! view only reports the clicks and the wheel.

use std::borrow::Cow;

use alacritty_terminal::vte::ansi::Rgb;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, Event, FontFamily, FontId, Frame, Id, Margin, MouseWheelUnit,
    Rect, Sense, Stroke, StrokeKind, TextStyle, Ui, pos2, vec2,
};

use crate::i18n::{self, ActionMsg, Lang, Msg};
use crate::input::ActionGroup;
use crate::input::platform::Platform;
use crate::renderer::UiFont;
use crate::renderer::chrome::command_palette::{
    CommandPalette, HostSplits, MARGIN, PADDING, PaletteGroup, TOP, VISIBLE_ROWS,
};
use crate::renderer::frame::redact::ScreenMask;
use crate::theme::palette::UiColors;

use super::fonts;
use super::text_field::{ROW_PADDING, TEXT_PADDING, text_field};

/// Space between an entry label and its shortcut, in points.
const SHORTCUT_GAP: f32 = 16.0;
/// Width of the accent bar on the left edge of the selected row, in points: the width of
/// the active pane border.
const MARKER_WIDTH: f32 = 2.0;
/// Width of the column of the icons, left of the labels, in points.
const ICON_WIDTH: f32 = 26.0;
/// Space above a group title, the first one excepted, in points.
const TITLE_SPACE: f32 = 6.0;
/// Space above and below the text of the foot, in points.
const FOOTER_PADDING: f32 = 6.0;
/// Space left and right of the text of a key cap, in points.
const KEY_PADDING: f32 = 5.0;
/// How far a key cap reaches above and below its text, in points.
const KEY_INSET: f32 = 2.0;
/// Space between a key cap and what the key does, in points.
const KEY_GAP: f32 = 6.0;
/// The key opening the help of the selected entry.
const HELP_KEY: &str = "F1";

/// The keys opening the selected SSH host in a new tab, to the right and below.
const HOST_KEYS: [&str; 3] = ["Enter", "Shift+Enter", "Alt+Enter"];
/// [`HOST_KEYS`] as macOS names them.
const MAC_HOST_KEYS: [&str; 3] = ["Enter", "Shift+Enter", "Option+Enter"];

/// What a click in the palette asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteClick {
    /// The row of the match of this index.
    Row(usize),
    /// The `F1` key of the foot or what it does.
    Help,
    /// The field, at this byte offset of the query.
    Caret(usize),
}

/// What a frame of the palette gave.
#[derive(Debug)]
pub struct PaletteFrame {
    pub clicked: Option<PaletteClick>,
    /// Rows the wheel scrolls by, positive toward the end of the list.
    pub scroll: isize,
    /// Where the input method places its candidate window, in points.
    pub ime_area: Rect,
}

/// The colors of the palette, from the theme.
struct Colors {
    text: Color32,
    dim: Color32,
    accent: Color32,
    selected: Color32,
    border: Color32,
    cap: Color32,
}

impl Colors {
    fn new(colors: &UiColors) -> Self {
        let color = |rgb: Rgb| Color32::from_rgb(rgb.r, rgb.g, rgb.b);
        Self {
            text: color(colors.palette_text),
            dim: color(colors.tab_inactive_text),
            accent: color(colors.palette_match),
            selected: color(colors.palette_selection_background),
            border: color(colors.pane_border),
            cap: color(colors.tab_bar_background),
        }
    }
}

/// Draws `palette` over the whole width of `ui`, with the text being composed by the
/// input method. The labels and descriptions of the entries are shown through `mask`.
pub fn command_palette(
    ui: &mut Ui,
    palette: &CommandPalette,
    preedit: Option<&str>,
    lang: Lang,
    colors: &UiColors,
    mask: ScreenMask<'_>,
) -> PaletteFrame {
    let colors = Colors::new(colors);
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let font = TextStyle::Body.resolve(ui.style());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let mut clicked = None;
    let top = ui.cursor().top();
    let field = Frame::NONE
        .inner_margin(Margin::same(PADDING as i8))
        .show(ui, |ui| {
            let hint = i18n::text(lang, palette.placeholder());
            let field = text_field(ui, palette.field(), preedit, &hint);
            // What the window leaves under the field, over the foot and the margin.
            let window = ui.ctx().content_rect().height();
            let room = window
                - (window * TOP).round()
                - (ui.cursor().top() - top)
                - 2.0 * PADDING
                - footer_height(ui)
                - MARGIN;
            let (start, end) = fitting(ui, palette, room);
            palette.set_shown(start, end - start);
            for index in start..end {
                let first = index == start;
                if first {
                    ui.add_space(PADDING);
                }
                if let Some(section) = heading(palette, start, index) {
                    if !first {
                        ui.add_space(TITLE_SPACE);
                    }
                    title(ui, lang, section, &colors);
                }
                if row(ui, palette, index, &colors, mask) {
                    clicked = Some(PaletteClick::Row(index));
                }
            }
            field
        })
        .inner;
    if footer(ui, lang, palette.host_hint(), &colors) {
        clicked = Some(PaletteClick::Help);
    }
    PaletteFrame {
        clicked: clicked.or(field.clicked.map(PaletteClick::Caret)),
        scroll: wheel_rows(ui, line),
        ime_area: field.ime_area,
    }
}

/// The group whose title is over the row of match `index`, the first shown row being
/// `start`: a group scrolled into keeps its title above that row.
fn heading(palette: &CommandPalette, start: usize, index: usize) -> Option<PaletteGroup> {
    let section = palette.matches()[index].section?;
    (index == start || palette.matches()[index - 1].section != Some(section)).then_some(section)
}

/// The matches `start..end` drawn in `room` points: from the scroll of `palette`, or
/// further so the selected one is among them.
fn fitting(ui: &mut Ui, palette: &CommandPalette, room: f32) -> (usize, usize) {
    let body = TextStyle::Body.resolve(ui.style());
    let small = FontId::proportional(UiFont::Chrome.size());
    let (line, small_line) =
        ui.fonts_mut(|fonts| (fonts.row_height(&body), fonts.row_height(&small)));
    let height = |start: usize, end: usize| -> f32 {
        (start..end)
            .map(|index| {
                let entry = palette.entry(&palette.matches()[index]);
                let described = index == palette.selected() && entry.description.is_some();
                let row = line + 2.0 * ROW_PADDING + if described { small_line } else { 0.0 };
                let title = heading(palette, start, index).map_or(0.0, |_| {
                    let space = if index == start { 0.0 } else { TITLE_SPACE };
                    space + small_line + ROW_PADDING
                });
                title + row
            })
            .sum()
    };
    let len = palette.matches().len();
    let selected = palette.selected();
    let mut start = palette.scroll().min(selected);
    let end_from = |start: usize| {
        let most = (start + VISIBLE_ROWS).min(len);
        let mut end = (start + 1).min(len);
        while end < most && height(start, end + 1) <= room {
            end += 1;
        }
        end
    };
    let mut end = end_from(start);
    if selected >= end && selected < len {
        start = selected;
        end = selected + 1;
        while start > 0 && end - start < VISIBLE_ROWS && height(start - 1, end) <= room {
            start -= 1;
        }
    }
    (start, end)
}

/// Height of the foot, its separator included.
fn footer_height(ui: &mut Ui) -> f32 {
    let small = FontId::proportional(UiFont::Chrome.size());
    1.0 + ui.fonts_mut(|fonts| fonts.row_height(&small)) + 2.0 * FOOTER_PADDING
}

/// The rows the wheel events of the frame scroll by, a row being `line` points of a
/// touchpad.
fn wheel_rows(ui: &Ui, line: f32) -> isize {
    ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => {
                    let rows = match unit {
                        MouseWheelUnit::Line => delta.y,
                        MouseWheelUnit::Point => delta.y / line,
                        MouseWheelUnit::Page => delta.y * VISIBLE_ROWS as f32,
                    };
                    // Wheel up shows the rows above.
                    Some(-rows.round() as isize)
                }
                _ => None,
            })
            .sum()
    })
}

/// `text` on one line in `font` and `color`, cut with an ellipsis past `width`.
fn one_line(text: &str, font: FontId, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// The label of an entry, the characters at the indices `found` in `accent`, cut past
/// `width`.
fn label_job(
    label: &str,
    found: &[usize],
    font: &FontId,
    colors: &Colors,
    width: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut piece = String::new();
    let mut matching = false;
    let mut push = |piece: &mut String, matching: bool| {
        if !piece.is_empty() {
            let color = if matching { colors.accent } else { colors.text };
            job.append(piece, 0.0, TextFormat::simple(font.clone(), color));
            piece.clear();
        }
    };
    for (index, c) in label.chars().enumerate() {
        let now = found.binary_search(&index).is_ok();
        if now != matching {
            push(&mut piece, matching);
            matching = now;
        }
        piece.push(c);
    }
    push(&mut piece, matching);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    job
}

/// Icon of the rows of `group`, a Phosphor glyph of the [`fonts::ICONS`] family.
fn group_icon(group: PaletteGroup) -> char {
    match group {
        PaletteGroup::Recent => '\u{e1a0}', // clock-counter-clockwise
        PaletteGroup::Actions(ActionGroup::Tabs) => '\u{e778}', // tabs
        PaletteGroup::Actions(ActionGroup::Panes) => '\u{e546}', // columns
        PaletteGroup::Actions(ActionGroup::Clipboard) => '\u{e196}', // clipboard
        PaletteGroup::Actions(ActionGroup::Blocks) => '\u{f001}', // command block
        PaletteGroup::Actions(ActionGroup::Scroll) => '\u{eb7a}', // scroll
        PaletteGroup::Actions(ActionGroup::Font) => '\u{e6ee}', // text-aa
        PaletteGroup::Actions(ActionGroup::Application) => '\u{e5da}', // app-window
        PaletteGroup::Snippets => '\u{e1bc}', // code
        PaletteGroup::Launch => '\u{e3fe}', // rocket-launch
        PaletteGroup::Hosts => '\u{eae8}',  // terminal-window
        PaletteGroup::Modes => '\u{e2d8}',  // keyboard
        PaletteGroup::Bookmarks => '\u{e0ea}', // bookmark-simple
    }
}

/// Title of `group` in a grouped list.
fn group_title(group: PaletteGroup) -> Msg {
    Msg::Action(match group {
        PaletteGroup::Recent => ActionMsg::PaletteRecent,
        PaletteGroup::Actions(group) => ActionMsg::ActionGroup(group),
        PaletteGroup::Snippets => ActionMsg::PaletteSnippets,
        PaletteGroup::Launch => ActionMsg::PaletteLaunch,
        PaletteGroup::Hosts => ActionMsg::PaletteHosts,
        PaletteGroup::Modes => ActionMsg::PaletteModes,
        PaletteGroup::Bookmarks => ActionMsg::PaletteBookmarks,
    })
}

/// The title of a group, which cannot be selected: its name, small and dimmed, above
/// the icons of its rows.
fn title(ui: &mut Ui, lang: Lang, group: PaletteGroup, colors: &Colors) {
    let small = FontId::proportional(UiFont::Chrome.size());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&small));
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, line + ROW_PADDING), Sense::hover());
    let job = one_line(
        &i18n::text(lang, &group_title(group)),
        small,
        colors.dim,
        width - 2.0 * TEXT_PADDING,
    );
    let painter = ui.painter();
    painter.galley(
        pos2(rect.left() + TEXT_PADDING, rect.top()),
        painter.layout_job(job),
        colors.dim,
    );
}

/// The row of match `index`: the icon of its group, its label, its shortcut at the right edge, and when it is
/// selected the description of its entry on a line under them. Returns whether it was
/// clicked.
fn row(
    ui: &mut Ui,
    palette: &CommandPalette,
    index: usize,
    colors: &Colors,
    mask: ScreenMask<'_>,
) -> bool {
    let found = &palette.matches()[index];
    let entry = palette.entry(found);
    let selected = index == palette.selected();
    let description = entry.description.as_ref().filter(|_| selected);
    let font = TextStyle::Body.resolve(ui.style());
    let small = FontId::proportional(UiFont::Chrome.size());
    let (line, small_line) =
        ui.fonts_mut(|fonts| (fonts.row_height(&font), fonts.row_height(&small)));
    let height = line + 2.0 * ROW_PADDING + description.map_or(0.0, |_| small_line);
    // Not focusable: egui must not take the keyboard from the window.
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), height),
        Sense::click() - Sense::FOCUSABLE,
    );
    let painter = ui.painter().clone();
    if selected {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.selected);
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(MARKER_WIDTH, rect.height())),
            CornerRadius::ZERO,
            colors.accent,
        );
    }
    let icon_left = rect.left() + TEXT_PADDING;
    let left = icon_left + ICON_WIDTH;
    let right = rect.right() - TEXT_PADDING;
    let top = rect.top() + ROW_PADDING;
    let icon_font = FontId::new(font.size, FontFamily::Name(fonts::ICONS.into()));
    painter.text(
        pos2(icon_left, top + line / 2.0),
        Align2::LEFT_CENTER,
        group_icon(found.section.unwrap_or(entry.group)),
        icon_font,
        colors.dim,
    );
    let label_right = match &entry.shortcut {
        Some(shortcut) => {
            let drawn = painter.text(
                pos2(right, top),
                Align2::RIGHT_TOP,
                shortcut,
                font.clone(),
                colors.dim,
            );
            drawn.left() - SHORTCUT_GAP
        }
        None => right,
    };
    let label = mask.text(&entry.label);
    // A wide character takes two bullets: the indices of the matches would not fit.
    let matched: &[usize] = match label {
        Cow::Borrowed(_) => &found.indices,
        Cow::Owned(_) => &[],
    };
    let job = label_job(&label, matched, &font, colors, label_right - left);
    painter.galley(pos2(left, top), painter.layout_job(job), colors.text);
    if let Some(description) = description {
        let description = mask.text(description.as_str());
        let job = one_line(&description, small, colors.dim, right - left);
        painter.galley(pos2(left, top + line), painter.layout_job(job), colors.dim);
    }
    response.clicked()
}

/// The foot, under a line across the box: the `F1` key in its cap and what it does, at
/// the right edge, and while an SSH host is selected, with its `hosts` splits, the keys
/// opening it at the left one. Returns whether `F1` was clicked.
fn footer(ui: &mut Ui, lang: Lang, hosts: Option<HostSplits>, colors: &Colors) -> bool {
    let small = FontId::proportional(UiFont::Chrome.size());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&small));
    let width = ui.available_width();
    let (separator, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    let (rect, _) =
        ui.allocate_exact_size(vec2(width, line + 2.0 * FOOTER_PADDING), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(separator, CornerRadius::ZERO, colors.border);
    let top = rect.top() + FOOTER_PADDING;
    let right = rect.right() - PADDING - TEXT_PADDING;
    let label = painter.text(
        pos2(right, top),
        Align2::RIGHT_TOP,
        i18n::text(lang, &Msg::Action(ActionMsg::PaletteHelp)),
        small.clone(),
        colors.dim,
    );
    let key = painter.layout_no_wrap(HELP_KEY.to_owned(), small.clone(), colors.text);
    let cap_left = label.left() - KEY_GAP - key.size().x - 2.0 * KEY_PADDING;
    let cap = key_cap(&painter, pos2(cap_left, top), key, line, colors);
    if let Some(splits) = hosts {
        let keys = match Platform::current() {
            Platform::Mac => MAC_HOST_KEYS,
            Platform::Linux => HOST_KEYS,
        };
        let places = [
            (true, ActionMsg::PaletteHostTab),
            (splits.right, ActionMsg::PaletteHostRight),
            (splits.down, ActionMsg::PaletteHostDown),
        ];
        let mut left = rect.left() + PADDING + TEXT_PADDING;
        for (name, (_, place)) in keys.into_iter().zip(places).filter(|(_, (on, _))| *on) {
            let key = painter.layout_no_wrap(name.to_owned(), small.clone(), colors.text);
            let text = painter.layout_no_wrap(
                i18n::text(lang, &Msg::Action(place)).into_string(),
                small.clone(),
                colors.dim,
            );
            let text_left = left + key.size().x + 2.0 * KEY_PADDING + KEY_GAP;
            let end = text_left + text.size().x;
            // A narrow window leaves the last ones out rather than covering the help.
            if end + SHORTCUT_GAP > cap.left() {
                break;
            }
            key_cap(&painter, pos2(left, top), key, line, colors);
            painter.galley(pos2(text_left, top), text, colors.dim);
            left = end + SHORTCUT_GAP;
        }
    }
    let hit = Rect::from_min_max(pos2(cap.left(), rect.top()), pos2(right, rect.bottom()));
    ui.interact(
        hit,
        Id::unique("palette_help"),
        Sense::click() - Sense::FOCUSABLE,
    )
    .clicked()
}

/// The cap of the key named by `key`, whose left and text top are at `at`, the text
/// being `line` points high. Returns the rectangle of the cap.
fn key_cap(
    painter: &egui::Painter,
    at: egui::Pos2,
    key: std::sync::Arc<egui::Galley>,
    line: f32,
    colors: &Colors,
) -> Rect {
    let cap = Rect::from_min_size(
        pos2(at.x, at.y - KEY_INSET),
        vec2(key.size().x + 2.0 * KEY_PADDING, line + 2.0 * KEY_INSET),
    );
    painter.rect(
        cap,
        CornerRadius::same(2),
        colors.cap,
        Stroke::new(1.0, colors.border),
        StrokeKind::Inside,
    );
    painter.galley(pos2(cap.left() + KEY_PADDING, at.y), key, colors.text);
    cap
}

#[cfg(test)]
mod tests;
