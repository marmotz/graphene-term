//! Interface of the window (pure, no GPU access): the title bar of every pane, the tab
//! bar, the dividers between the panes of the shown tab and the border of its active
//! pane, and the confirmation dialog or the command palette over everything. Dividers
//! and border are only drawn while the tab shows several panes, the tab bar while there
//! are several tabs.

use super::badge::Pill;
use super::command_palette::PaletteLayout;
use super::context_menu::{MenuLayout, MenuRow};
use super::dialog::DialogLayout;
use super::key_hints::KeyHintsLayout;
use super::name_box::NameBoxLayout;
use super::pane_bar::PaneBarLayout;
use super::search_bar::SearchBarLayout;
use super::snippet_popup::{Line, PopupColors, RunStyle, SnippetPopupLayout};
use super::tab_bar::TabBarLayout;
use super::tab_bar::UiMetrics;
use super::tip::{CAP_RADIUS as TIP_CAP_RADIUS, RADIUS as TIP_RADIUS, TextLine, TipHit, TipLayout};
use super::tmux_card::{
    BUTTON_RADIUS as TMUX_BUTTON_RADIUS, RADIUS as TMUX_RADIUS, TmuxButton, TmuxCardLayout,
};
use super::toast::{RADIUS as TOAST_RADIUS, ToastLayout};
use super::tooltip::TooltipLayout;
use crate::easter_eggs::art::ArtLayout;
use crate::i18n::UiText;
use crate::renderer::progress_bar::progress_rects;
use crate::renderer::scene::gpu_color;
use crate::renderer::{RectInstance, UiFont, UiLayer, UiTextItem};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{ProgressBar, ProgressColors};
use crate::theme::palette::UiColors;
use crate::workspace::tree::Layout;
use alacritty_terminal::vte::ansi::Rgb;

/// Thickness of the active pane border, in physical pixels.
pub const ACTIVE_BORDER: f32 = 2.0;

/// Opacity of the inactive tab text color in the dividers, to keep them discreet yet
/// easy to find with the mouse. That color stands out from the background even through
/// a translucent window, where the pane border color blends into it.
pub const DIVIDER_OPACITY: f32 = 0.35;

/// Share of the broadcast color in the background of an inactive pane bar in the
/// broadcast set, the rest being the tab bar background: the panes receiving the input
/// stand out at a glance.
pub const INACTIVE_BROADCAST_BAR: f32 = 0.3;

/// Thickness of the line under a pane bar, in physical pixels.
const PANE_BAR_SEPARATOR: f32 = 1.0;

/// Opacity of the accent rectangle showing where a dragged pane would land.
pub const DROP_HIGHLIGHT: f32 = 0.3;

/// Character of the tab close buttons.
const CLOSE: &str = "×";

/// Thickness of the strokes of the `+` button, relative to the bar height.
const PLUS_STROKE: f32 = 1.0 / 15.0;
/// Side of the settings tab's sliders icon, as a fraction of the smaller side of its
/// slot.
const ICON_SIZE: f32 = 0.6;

/// Thickness of the dialog border, in physical pixels.
const DIALOG_BORDER: f32 = 1.0;

/// Opacity of the text color in the background of a hovered button.
pub const BUTTON_HOVER: f32 = 0.2;

/// Opacity of the hovered context-menu row, matching the shortcuts table in settings.
const MENU_HOVER_HIGHLIGHT: f32 = 0.45;

/// The box drawn over everything, laid out.
#[derive(Debug, Clone, Copy)]
pub enum Overlay<'a> {
    Dialog(&'a DialogLayout),
    Palette(&'a PaletteLayout),
    Name(&'a NameBoxLayout),
    /// The snippet popup, with the colors of the terminal it borrows.
    SnippetPopup(&'a SnippetPopupLayout, PopupColors),
    Menu(&'a MenuLayout),
    Art(&'a ArtLayout),
}

/// The interface over the panes of `layout`: the pane chrome (see [`panes`]), then the
/// tab bar when `tab_bar` is given, and the `overlay`.
pub fn build(
    layout: &Layout,
    active: Option<PaneId>,
    pane_bars: &[PaneBarLayout],
    tab_bar: Option<&TabBarLayout>,
    overlay: Option<Overlay<'_>>,
    colors: &UiColors,
    srgb_target: bool,
) -> UiLayer {
    let mut ui = UiLayer::default();
    panes(layout, active, pane_bars, colors, srgb_target, &mut ui);
    if let Some(bar) = tab_bar {
        tabs(bar, colors, srgb_target, &mut ui);
    }
    match overlay {
        Some(Overlay::Dialog(layout)) => dialog(layout, colors, srgb_target, &mut ui),
        Some(Overlay::Palette(layout)) => palette(layout, colors, srgb_target, &mut ui),
        Some(Overlay::Name(layout)) => rename_tab(layout, colors, srgb_target, &mut ui),
        Some(Overlay::SnippetPopup(layout, terminal)) => {
            snippet_popup(layout, terminal, colors, srgb_target, &mut ui);
        }
        Some(Overlay::Menu(layout)) => menu(layout, colors, srgb_target, &mut ui),
        Some(Overlay::Art(layout)) => art(layout, colors, srgb_target, &mut ui),
        None => {}
    }
    ui
}

/// A context menu: its box and border, hovered rows, separators, labels and shortcuts.
fn menu(layout: &MenuLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let background = color(colors.palette_background);
    let border_color = color(colors.pane_border);
    ui.overlay_rects.push(rect(layout.rect, background));
    ui.overlay_rects
        .extend(border(layout.rect, DIALOG_BORDER, border_color));
    draw_menu_rows(&layout.rows, colors, srgb_target, ui);
    for submenu in &layout.submenus {
        ui.overlay_rects.push(rect(submenu.rect, background));
        ui.overlay_rects
            .extend(border(submenu.rect, DIALOG_BORDER, border_color));
        draw_menu_rows(&submenu.rows, colors, srgb_target, ui);
    }
}

fn draw_menu_rows(rows: &[MenuRow], colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    for row in rows {
        if row.separator {
            let line = Rect {
                x: row.rect.x + 1.0,
                y: row.rect.y + row.rect.height / 2.0,
                width: (row.rect.width - 2.0).max(0.0),
                height: 1.0,
            };
            ui.overlay_rects.push(rect(line, color(colors.pane_border)));
            continue;
        }
        if row.hovered {
            ui.overlay_rects.push(rect(
                row.rect,
                color(blend(
                    colors.palette_background,
                    colors.palette_selection_background,
                    MENU_HOVER_HIGHLIGHT,
                )),
            ));
        }
        if let Some(label) = &row.label {
            ui.overlay_texts.push(UiTextItem {
                text: label.to_string(),
                x: row.text_x,
                y: row.text_y,
                color: if row.active_theme {
                    color(colors.palette_match)
                } else if row.enabled {
                    color(colors.palette_text)
                } else {
                    color(colors.tab_inactive_text)
                },
                max_width: row.max_width,
                font: UiFont::Palette,
            });
        }
        if let Some((shortcut, x)) = &row.shortcut {
            ui.overlay_texts.push(UiTextItem {
                text: shortcut.clone(),
                x: *x,
                y: row.text_y,
                color: color(colors.tab_inactive_text),
                max_width: (row.rect.x + row.rect.width - x).max(0.0),
                font: UiFont::Palette,
            });
        }
        if row.submenu_arrow {
            ui.overlay_texts.push(UiTextItem {
                text: "›".to_owned(),
                x: row.rect.x + row.rect.width - 14.0,
                y: row.text_y,
                color: color(colors.tab_inactive_text),
                max_width: 12.0,
                font: UiFont::Palette,
            });
        }
    }
}

/// Background and text colors of a pane bar over the terminal background `terminal`.
/// It takes that background, so that it reads as part of the pane: the title of the
/// active pane takes the shown tab's text color, the others the hidden tabs' one, both
/// pushed further from the background when a theme makes them too faint to read. In the
/// broadcast set, the active pane's bar is filled with `pane_broadcast` and labelled in
/// the palette background, and an inactive one mixes some of it into the tab bar
/// background. Built-in themes keep them all readable.
pub fn pane_bar_colors(
    colors: &UiColors,
    terminal: Rgb,
    active: bool,
    broadcast: bool,
) -> (Rgb, Rgb) {
    match (broadcast, active) {
        (false, true) => (terminal, readable_on(colors.tab_active_text, terminal)),
        (false, false) => (terminal, readable_on(colors.tab_inactive_text, terminal)),
        (true, true) => (colors.pane_broadcast, colors.palette_background),
        (true, false) => {
            let background = blend(
                colors.tab_bar_background,
                colors.pane_broadcast,
                INACTIVE_BROADCAST_BAR,
            );
            (background, readable_on(colors.tab_active_text, background))
        }
    }
}

/// Minimum WCAG contrast ratio for the text of a pane bar.
const BAR_TEXT_CONTRAST: f64 = 4.5;

/// `text`, pushed toward white on a dark `background` or toward black on a light one
/// until it reaches [`BAR_TEXT_CONTRAST`] (or the extreme): a pane bar must stay
/// readable whatever the theme's own text color is.
fn readable_on(text: Rgb, background: Rgb) -> Rgb {
    let target = if luminance(background) < 0.18 { 255 } else { 0 };
    let target = Rgb {
        r: target,
        g: target,
        b: target,
    };
    (0..=10)
        .map(|step| blend(text, target, step as f32 / 10.0))
        .find(|candidate| contrast_ratio(*candidate, background) >= BAR_TEXT_CONTRAST)
        .unwrap_or(target)
}

fn luminance(color: Rgb) -> f64 {
    let channel = |value: u8| {
        let c = f64::from(value) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Glyph announcing the broadcast set, followed by its size, before the title.
const BROADCAST_GLYPH: &str = "»";

/// The text of a pane bar: the broadcast badge, when the pane is in the set, then the title.
pub fn pane_bar_text(bar: &PaneBarLayout) -> String {
    match bar.broadcast {
        Some(count) => format!("{BROADCAST_GLYPH}{count} {}", bar.title),
        None => bar.title.clone(),
    }
}

fn blend(background: Rgb, highlight: Rgb, opacity: f32) -> Rgb {
    let channel = |background: u8, highlight: u8| {
        (f32::from(background) * (1.0 - opacity) + f32::from(highlight) * opacity).round() as u8
    };
    Rgb {
        r: channel(background.r, highlight.r),
        g: channel(background.g, highlight.g),
        b: channel(background.b, highlight.b),
    }
}

/// The command palette, in the overlay: its box and border, the search field, the
/// highlight of its selection, its
/// text cursor and the line under the composition of the input method, the selected row
/// and its accent bar, the line above the foot and the cap of its key, then the texts:
/// the query or its hint, each row's label (matching characters in the accent color),
/// shortcut and, for the selected one, description, then the key of the foot and what
/// it does.
fn palette(palette: &PaletteLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    ui.overlay_rects
        .push(rect(palette.rect, color(colors.palette_background)));
    ui.overlay_rects.extend(border(
        palette.rect,
        DIALOG_BORDER,
        color(colors.pane_border),
    ));
    ui.overlay_rects
        .push(rect(palette.input, color(colors.tab_bar_background)));
    if let Some(selection) = palette.selection {
        ui.overlay_rects
            .push(rect(selection, color(colors.palette_selection_background)));
    }
    ui.overlay_rects.push(rect(palette.caret, text));
    if let Some(line) = palette.composition {
        ui.overlay_rects.push(rect(line, text));
    }
    if let Some(row) = palette.rows.iter().find(|row| row.selected) {
        ui.overlay_rects
            .push(rect(row.rect, color(colors.palette_selection_background)));
    }
    let matching = color(colors.palette_match);
    if let Some(marker) = palette.marker {
        ui.overlay_rects.push(rect(marker, matching));
    }
    ui.overlay_texts.push(UiTextItem {
        text: palette.input_text.clone(),
        x: palette.text_x,
        y: palette.input_text_y,
        color: if palette.placeholder { dim } else { text },
        max_width: palette.text_width,
        font: UiFont::Palette,
    });
    for row in &palette.rows {
        for run in &row.runs {
            ui.overlay_texts.push(UiTextItem {
                text: run.text.clone(),
                x: run.x,
                y: row.text_y,
                color: if run.highlighted { matching } else { text },
                max_width: run.max_width,
                font: UiFont::Palette,
            });
        }
        if let Some((shortcut, x)) = &row.shortcut {
            ui.overlay_texts.push(UiTextItem {
                text: shortcut.clone(),
                x: *x,
                y: row.text_y,
                color: dim,
                max_width: row.rect.x + row.rect.width - x,
                font: UiFont::Palette,
            });
        }
        if let Some(description) = &row.description {
            ui.overlay_texts.push(UiTextItem {
                text: description.text.clone(),
                x: description.x,
                y: description.y,
                color: dim,
                max_width: description.max_width,
                font: UiFont::Chrome,
            });
        }
    }
    let footer = &palette.footer;
    let line = color(colors.pane_border);
    ui.overlay_rects.push(rect(footer.separator, line));
    ui.overlay_rects
        .push(rect(footer.key, color(colors.tab_bar_background)));
    ui.overlay_rects
        .extend(border(footer.key, DIALOG_BORDER, line));
    ui.overlay_texts.push(UiTextItem {
        text: footer.key_text.to_owned(),
        x: footer.key_x,
        y: footer.text_y,
        color: text,
        max_width: footer.key.x + footer.key.width - footer.key_x,
        font: UiFont::Chrome,
    });
    ui.overlay_texts.push(UiTextItem {
        text: footer.label.clone(),
        x: footer.label_x,
        y: footer.text_y,
        color: dim,
        // Up to the edge of the box: the label ends at the edge of the rows' text,
        // rounded.
        max_width: palette.rect.x + palette.rect.width - footer.label_x,
        font: UiFont::Chrome,
    });
}

/// The name box, in the overlay, drawn like the palette's search field: its box
/// and border, its heading, the field, the highlight of a selected text, the text
/// cursor and the text.
fn rename_tab(rename: &NameBoxLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let text = color(colors.palette_text);
    ui.overlay_rects
        .push(rect(rename.rect, color(colors.palette_background)));
    ui.overlay_rects.extend(border(
        rename.rect,
        DIALOG_BORDER,
        color(colors.pane_border),
    ));
    ui.overlay_rects
        .push(rect(rename.input, color(colors.tab_bar_background)));
    if let Some(selection) = rename.selection {
        ui.overlay_rects
            .push(rect(selection, color(colors.palette_selection_background)));
    }
    ui.overlay_rects.push(rect(rename.caret, text));
    ui.overlay_texts.push(UiTextItem {
        text: rename.heading.to_string(),
        x: rename.heading_x,
        y: rename.heading_y,
        color: color(colors.tab_inactive_text),
        max_width: rename.text_width,
        font: UiFont::Palette,
    });
    ui.overlay_texts.push(UiTextItem {
        text: rename.input_text.clone(),
        x: rename.text_x,
        y: rename.input_text_y,
        color: text,
        max_width: rename.text_width,
        font: UiFont::Palette,
    });
}

/// The snippet popup, in the overlay: its box and border, the name and description of the
/// snippet, the command on the background of the terminal with its values on tags (the
/// active one framed, selected on the selection of the terminal), the text cursor and
/// composition line, then the active parameter with its position and help, and the keys.
fn snippet_popup(
    popup: &SnippetPopupLayout,
    terminal: PopupColors,
    colors: &UiColors,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    let color = |c| gpu_color(c, srgb_target);
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let line = |line: &Line, color, font| UiTextItem {
        text: line.text.clone(),
        x: line.x,
        y: line.y,
        color,
        max_width: line.max_width,
        font,
    };
    let border_color = color(colors.pane_border);
    ui.overlay_rects
        .push(rect(popup.rect, color(colors.palette_background)));
    ui.overlay_rects
        .extend(border(popup.rect, DIALOG_BORDER, border_color));
    ui.overlay_texts
        .push(line(&popup.title, text, UiFont::Palette));
    if let Some(description) = &popup.description {
        ui.overlay_texts
            .push(line(description, dim, UiFont::Chrome));
    }
    ui.overlay_rects
        .push(rect(popup.command, color(terminal.background)));
    ui.overlay_rects
        .extend(border(popup.command, DIALOG_BORDER, border_color));
    for chip in &popup.chips {
        ui.overlay_rects
            .push(rect(chip.rect, color(colors.palette_selection_background)));
        if chip.active {
            ui.overlay_rects.extend(border(
                chip.rect,
                DIALOG_BORDER,
                color(colors.palette_match),
            ));
        }
    }
    for selection in &popup.selection {
        ui.overlay_rects
            .push(rect(*selection, color(terminal.selection)));
    }
    for run in &popup.runs {
        let ink = match run.style {
            RunStyle::Plain => color(terminal.text),
            // Selected, the text is drawn as the terminal draws selected text.
            RunStyle::Value { selected: true, .. } => color(terminal.selected_text),
            RunStyle::Value {
                placeholder: true, ..
            } => dim,
            RunStyle::Value { .. } => color(colors.palette_match),
        };
        ui.overlay_texts.push(UiTextItem {
            text: run.text.clone(),
            x: run.x,
            y: run.y,
            color: ink,
            max_width: run.max_width,
            font: UiFont::Mono,
        });
    }
    ui.overlay_rects
        .push(rect(popup.caret, color(terminal.text)));
    if let Some(composition) = popup.composition {
        ui.overlay_rects
            .push(rect(composition, color(terminal.text)));
    }
    if let Some(param) = &popup.param {
        ui.overlay_texts
            .push(line(param, color(colors.palette_match), UiFont::Palette));
    }
    if let Some(position) = &popup.position {
        ui.overlay_texts.push(line(position, dim, UiFont::Chrome));
    }
    if let Some(help) = &popup.help {
        ui.overlay_texts.push(line(help, text, UiFont::Chrome));
    }
    ui.overlay_texts
        .push(line(&popup.keys, dim, UiFont::Chrome));
}

/// Share of the appearance of the help of the hint mode spent reaching its color.
const HINT_FLASH: f32 = 1.0 / 3.0;

/// The help of the hint mode, over the tab bar, which the mode leaves unused: one line
/// over a horizontal bar; over a side bar, `lines` wrapped to its width, at its bottom.
/// The terminal rows are never covered. `fade` goes from 0 to 1 as it appears.
pub fn hint_bar(
    bar: Rect,
    lines: &[String],
    fade: f32,
    metrics: UiMetrics,
    colors: &UiColors,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    let color = |c| gpu_color(c, srgb_target);
    let padding = metrics.padding();
    let needed = lines.len() as f32 * metrics.line_height + 2.0 * padding;
    let strip = if bar.width >= bar.height {
        bar
    } else {
        let height = needed.min(bar.height);
        Rect {
            y: bar.y + bar.height - height,
            height,
            ..bar
        }
    };
    // The first third turns the strip to the label color, the rest back, the text
    // appearing: the eye is drawn to it.
    let flash = if fade < HINT_FLASH {
        fade / HINT_FLASH
    } else {
        (1.0 - fade) / (1.0 - HINT_FLASH)
    }
    .clamp(0.0, 1.0);
    let background = blend(
        colors.palette_background,
        colors.hint_label_background,
        flash,
    );
    let shown = ((fade - HINT_FLASH) / (1.0 - HINT_FLASH)).clamp(0.0, 1.0);
    ui.overlay_rects.push(rect(strip, color(background)));
    ui.overlay_rects.extend(border(
        strip,
        ACTIVE_BORDER,
        color(colors.hint_label_background),
    ));
    let top = ((strip.height - lines.len() as f32 * metrics.line_height) / 2.0).round();
    for (index, line) in lines.iter().enumerate() {
        ui.overlay_texts.push(UiTextItem {
            text: line.clone(),
            x: strip.x + padding,
            y: strip.y + top + index as f32 * metrics.line_height,
            color: color(blend(background, colors.palette_text, shown)),
            max_width: (strip.width - 2.0 * padding).max(0.0),
            font: UiFont::Chrome,
        });
    }
}

/// The search bar of a pane, over its rows and under the overlay: its box and border
/// (in `error`, the terminal red, while the regex is invalid), the field with its
/// selection, caret and text or placeholder, the counter, then the toggles, selectors
/// and buttons, an active one filled with the accent and a greyed out one in the
/// inactive tab text color.
pub fn search_bar(
    bar: &SearchBarLayout,
    colors: &UiColors,
    error: Rgb,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    let color = |c| gpu_color(c, srgb_target);
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    ui.rects
        .push(rect(bar.rect, color(colors.palette_background)));
    let edge = if bar.invalid {
        error
    } else if bar.focused {
        colors.palette_match
    } else {
        colors.pane_border
    };
    ui.rects
        .push(rect(bar.field, color(colors.tab_bar_background)));
    if let Some(selection) = bar.selection {
        ui.rects
            .push(rect(selection, color(colors.palette_selection_background)));
    }
    if let Some(caret) = bar.caret {
        ui.rects.push(rect(caret, text));
    }
    ui.texts.push(UiTextItem {
        text: bar.text.clone(),
        x: bar.text_x,
        y: bar.text_y,
        color: if bar.placeholder { dim } else { text },
        max_width: bar.text_width,
        font: UiFont::Chrome,
    });
    if !bar.counter.is_empty() {
        let first_button = bar
            .buttons
            .first()
            .map_or(bar.rect.x + bar.rect.width, |button| button.rect.x);
        ui.texts.push(UiTextItem {
            text: bar.counter.clone(),
            x: bar.counter_x,
            y: bar.text_y,
            color: if bar.invalid { color(error) } else { dim },
            max_width: (first_button - bar.counter_x).max(0.0),
            font: UiFont::Chrome,
        });
    }
    for button in &bar.buttons {
        let label = if button.active {
            ui.rects
                .push(rect(button.rect, color(colors.palette_match)));
            color(readable_on(colors.palette_background, colors.palette_match))
        } else if button.enabled {
            text
        } else {
            dim
        };
        ui.texts.push(UiTextItem {
            text: button.label.clone(),
            x: button.label_x,
            y: bar.text_y,
            color: label,
            max_width: button.rect.width,
            font: UiFont::Chrome,
        });
    }
    ui.rects
        .extend(border(bar.rect, DIALOG_BORDER, color(edge)));
}

/// The dialog, in the overlay: its box and border, its title and message, its framed
/// preview, its "Don't ask again" box (a bordered square, filled in the accent color when checked, then its
/// label), then its buttons, the default one in the accent color.
fn dialog(dialog: &DialogLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let (background, text) = (color(colors.palette_background), color(colors.palette_text));
    ui.overlay_rects.push(rect(dialog.rect, background));
    ui.overlay_rects.extend(border(
        dialog.rect,
        DIALOG_BORDER,
        color(colors.pane_border),
    ));
    let message = if dialog.secondary_message {
        color(colors.tab_inactive_text)
    } else {
        text
    };
    let origin = dialog
        .origin
        .as_ref()
        .map(|origin| (origin, dialog.origin_y, text));
    for (line, y, line_color) in [(&dialog.title, dialog.title_y, text)]
        .into_iter()
        .chain(origin)
        .chain([(&dialog.message, dialog.message_y, message)])
    {
        ui.overlay_texts.push(UiTextItem {
            text: line.to_string(),
            x: dialog.text_x,
            y,
            color: line_color,
            max_width: dialog.text_width,
            font: UiFont::Chrome,
        });
    }
    if let Some(preview) = &dialog.preview {
        ui.overlay_rects
            .push(rect(preview.rect, color(colors.tab_bar_background)));
        ui.overlay_rects.extend(border(
            preview.rect,
            DIALOG_BORDER,
            color(colors.pane_border),
        ));
        let mut item = |line: String, y, line_color, font| {
            ui.overlay_texts.push(UiTextItem {
                text: line,
                x: preview.text_x,
                y,
                color: line_color,
                max_width: preview.text_width,
                font,
            });
        };
        for (line, y) in &preview.lines {
            item(line.clone(), *y, text, UiFont::Mono);
        }
        if let Some((notice, y)) = &preview.more {
            let dimmed = color(colors.tab_inactive_text);
            item(notice.to_string(), *y, dimmed, UiFont::Chrome);
        }
    }
    if let Some(check) = &dialog.check {
        ui.overlay_rects.extend(border(
            check.square,
            DIALOG_BORDER,
            color(colors.pane_border),
        ));
        if check.checked {
            let inset = (check.square.width / 4.0).round();
            ui.overlay_rects.push(rect(
                Rect {
                    x: check.square.x + inset,
                    y: check.square.y + inset,
                    width: check.square.width - 2.0 * inset,
                    height: check.square.height - 2.0 * inset,
                },
                color(colors.palette_match),
            ));
        }
        ui.overlay_texts.push(UiTextItem {
            text: check.label.to_string(),
            x: check.label_x,
            y: check.label_y,
            color: text,
            max_width: (dialog.text_x + dialog.text_width - check.label_x).max(0.0),
            font: UiFont::Chrome,
        });
    }
    for button in &dialog.buttons {
        let (fill, label) = if button.default {
            (color(colors.palette_match), background)
        } else {
            (color(colors.tab_bar_background), text)
        };
        ui.overlay_rects.push(rect(button.rect, fill));
        ui.overlay_texts.push(UiTextItem {
            text: button.label.to_string(),
            x: button.label_x,
            y: dialog.label_y,
            color: label,
            max_width: button.rect.width,
            font: UiFont::Chrome,
        });
    }
}

/// The ASCII drawing, in the overlay: its box and border, then each line in the
/// fixed-width interface font.
fn art(art: &ArtLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    ui.overlay_rects
        .push(rect(art.rect, color(colors.palette_background)));
    ui.overlay_rects
        .extend(border(art.rect, DIALOG_BORDER, color(colors.pane_border)));
    let text = color(colors.palette_text);
    ui.overlay_texts
        .extend(art.lines.iter().map(|line| UiTextItem {
            text: line.text.to_owned(),
            x: art.text_x,
            y: line.y,
            color: text,
            max_width: art.text_width,
            font: UiFont::Mono,
        }));
}

/// The translucent accent rectangle `area` showing where a dragged pane would land:
/// pushed after [`build`], it covers the pane chrome and the tab bar, under the overlay.
pub fn drop_highlight(area: Rect, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let mut color = gpu_color(colors.palette_match, srgb_target);
    color[3] = DROP_HIGHLIGHT;
    ui.rects.push(rect(area, color));
}

/// The link tooltip, last in the overlay so it shows over the dialog or palette: its
/// box and border, then the URI.
pub fn tooltip(tooltip: &TooltipLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    ui.overlay_rects
        .push(rect(tooltip.rect, color(colors.palette_background)));
    ui.overlay_rects.extend(border(
        tooltip.rect,
        DIALOG_BORDER,
        color(colors.pane_border),
    ));
    ui.overlay_texts.push(UiTextItem {
        text: tooltip.text.clone(),
        x: tooltip.text_x,
        y: tooltip.text_y,
        color: color(colors.palette_text),
        max_width: tooltip.text_width,
        font: UiFont::Chrome,
    });
}

/// The badge of the mode or of the keys typed, and the list of the next keys.
pub fn key_hints(hints: &KeyHintsLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let boxes = [
        Some(hints.badge.rect),
        hints.help.as_ref().map(|help| help.rect),
    ];
    for area in boxes.into_iter().flatten() {
        ui.rects.push(rect(area, color(colors.tab_bar_background)));
        ui.rects
            .extend(border(area, DIALOG_BORDER, color(colors.pane_border)));
    }
    let mut text = |text: &str, x, y, max_width, tone| {
        ui.texts.push(UiTextItem {
            text: text.to_owned(),
            x,
            y,
            color: color(tone),
            max_width,
            font: UiFont::Chrome,
        });
    };
    let badge = &hints.badge;
    text(
        &badge.text,
        badge.text_x,
        badge.text_y,
        badge.text_width,
        colors.tab_active_text,
    );
    let Some(help) = &hints.help else {
        return;
    };
    for line in &help.lines {
        let accent = colors.palette_match;
        text(&line.key, line.key_x, line.y, line.key_width, accent);
        let tone = colors.tab_active_text;
        text(&line.label, line.label_x, line.y, line.label_width, tone);
    }
    if let Some((x, y)) = help.more {
        let width = help.rect.x + help.rect.width - x;
        text("…", x, y, width, colors.tab_inactive_text);
    }
}

/// Layers of the soft shadow under the bubble of a tip, each one logical pixel wider.
const TIP_SHADOW_LAYERS: usize = 6;
/// Opacity of each layer of that shadow.
const TIP_SHADOW_OPACITY: f32 = 0.045;
/// How far down the shadow falls, in logical pixels.
const TIP_SHADOW_DROP: f32 = 3.0;
/// Opacity of the accent in the pill of the "Tip" label.
const TIP_BADGE_FILL: f32 = 0.16;
/// Share of the dimmed text color in the text of a tip, the rest being the palette text:
/// softer than the title, still well readable.
const TIP_TEXT_SOFTEN: f32 = 0.25;

/// The bubble of a contextual tip, in the overlay: a soft shadow, the card and its
/// border, both rounded, the "Tip" label in an accent pill, the close button, the title,
/// the text, the line over the shortcuts, each shortcut's name and key caps, then the
/// "Learn more" link, underlined while hovered.
pub fn tip(tip: &TipLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let with_alpha = |c, alpha: f32| {
        let mut c = color(c);
        c[3] = alpha;
        c
    };
    let scale = tip.scale;
    let px = |logical: f32| (logical * scale).round();
    let radius = px(TIP_RADIUS);
    let card = tip.rect;
    floating_card(
        card,
        radius,
        scale,
        color(colors.pane_border),
        color(colors.palette_background),
        &mut ui.overlay_rects,
    );
    let border_width = px(1.0).max(1.0);

    let accent = colors.palette_match;
    ui.overlay_rects.push(
        rect(tip.badge, with_alpha(accent, TIP_BADGE_FILL)).with_radius(tip.badge.height / 2.0),
    );
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let close_hovered = tip.hovered == Some(TipHit::Close);
    if close_hovered {
        let [r, g, b, _] = text;
        ui.overlay_rects
            .push(rect(tip.close, [r, g, b, BUTTON_HOVER]).with_radius(tip.close.height / 2.0));
    }
    let mut line = |line: &TextLine, color: [f32; 4], font: UiFont| {
        ui.overlay_texts.push(UiTextItem {
            text: line.text.clone(),
            x: line.x,
            y: line.y,
            color,
            max_width: line.width,
            font,
        });
    };
    line(&tip.badge_text, color(accent), UiFont::Chrome);
    line(
        &tip.close_text,
        if close_hovered { text } else { dim },
        UiFont::Palette,
    );
    for title in &tip.title {
        line(title, text, UiFont::Palette);
    }
    let body = color(blend(
        colors.palette_text,
        colors.tab_inactive_text,
        TIP_TEXT_SOFTEN,
    ));
    for body_line in &tip.text {
        line(body_line, body, UiFont::Chrome);
    }
    for row in &tip.rows {
        for label in &row.label {
            line(label, text, UiFont::Chrome);
        }
        if let Some(note) = &row.note {
            line(note, dim, UiFont::Chrome);
        }
        for cap in &row.caps {
            line(&cap.text, text, UiFont::Chrome);
        }
    }
    let link_hovered = tip.hovered == Some(TipHit::LearnMore);
    line(&tip.link_text, color(accent), UiFont::Chrome);

    if let Some(separator) = tip.separator {
        ui.overlay_rects
            .push(rect(separator, color(colors.pane_border)));
    }
    // A key cap: its border, a little thicker at the bottom, then its face.
    let cap_radius = px(TIP_CAP_RADIUS);
    for cap in tip.rows.iter().flat_map(|row| &row.caps) {
        ui.overlay_rects
            .push(rect(cap.rect, color(colors.pane_border)).with_radius(cap_radius));
        let face = Rect {
            x: cap.rect.x + border_width,
            y: cap.rect.y + border_width,
            width: cap.rect.width - 2.0 * border_width,
            height: cap.rect.height - 3.0 * border_width,
        };
        ui.overlay_rects.push(
            rect(face, color(colors.tab_bar_background))
                .with_radius((cap_radius - border_width).max(0.0)),
        );
    }
    if link_hovered {
        let underline = Rect {
            x: tip.link_text.x,
            y: tip.link.y + tip.link.height - px(TIP_UNDERLINE_LIFT),
            width: tip.link_text.width,
            height: border_width,
        };
        ui.overlay_rects.push(rect(underline, color(accent)));
    }
}

/// A toast, over the panes: a soft shadow, the rounded card and its border, in the
/// accent color while hovered, then the message.
pub fn toast(toast: &ToastLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let border_color = if toast.hovered {
        colors.palette_match
    } else {
        colors.pane_border
    };
    floating_card(
        toast.rect,
        (TOAST_RADIUS * toast.scale).round(),
        toast.scale,
        color(border_color),
        color(colors.palette_background),
        &mut ui.rects,
    );
    ui.texts.extend(toast.lines.iter().map(|line| UiTextItem {
        text: line.text.clone(),
        x: line.x,
        y: line.y,
        color: color(colors.palette_text),
        max_width: line.width,
        font: UiFont::Chrome,
    }));
}

/// A card floating over the panes: a soft shadow, then its border and its face, both
/// rounded.
fn floating_card(
    card: Rect,
    radius: f32,
    scale: f32,
    border_color: [f32; 4],
    face_color: [f32; 4],
    rects: &mut Vec<RectInstance>,
) {
    let px = |logical: f32| (logical * scale).round();
    for layer in (1..=TIP_SHADOW_LAYERS).rev() {
        let spread = px(layer as f32);
        let shadow = Rect {
            x: card.x - spread,
            y: card.y - spread + px(TIP_SHADOW_DROP),
            width: card.width + 2.0 * spread,
            height: card.height + 2.0 * spread,
        };
        rects.push(rect(shadow, [0.0, 0.0, 0.0, TIP_SHADOW_OPACITY]).with_radius(radius + spread));
    }
    let border_width = px(1.0).max(1.0);
    rects.push(rect(card, border_color).with_radius(radius));
    rects.push(
        rect(inset(card, border_width), face_color).with_radius((radius - border_width).max(0.0)),
    );
}

/// Opacity of the background over the frozen screen of a tmux control pane.
const TMUX_BACKDROP: f32 = 0.6;

/// The card of a tmux control pane, over its frozen screen and under the overlay: the
/// screen faded, the rounded card and its border, the title, the rows with their labels
/// dimmed, the hint dimmed, then the buttons, **Detach** in the accent color. A disabled
/// button is dimmed, the `hovered` one lightened.
pub fn tmux_card(
    card: &TmuxCardLayout,
    hovered: Option<TmuxButton>,
    colors: &UiColors,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    let color = |c| gpu_color(c, srgb_target);
    let px = |logical: f32| (logical * card.scale).round();
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let [r, g, b, _] = color(colors.palette_background);
    ui.rects.push(rect(card.backdrop, [r, g, b, TMUX_BACKDROP]));
    let edge = px(1.0).max(1.0);
    let radius = px(TMUX_RADIUS);
    ui.rects
        .push(rect(card.rect, color(colors.pane_border)).with_radius(radius));
    ui.rects.push(
        rect(inset(card.rect, edge), color(colors.palette_background))
            .with_radius((radius - edge).max(0.0)),
    );
    let mut line = |line: &TextLine, color: [f32; 4], font: UiFont| {
        ui.texts.push(UiTextItem {
            text: line.text.clone(),
            x: line.x,
            y: line.y,
            color,
            max_width: line.width,
            font,
        });
    };
    if !card.title.text.is_empty() {
        line(&card.title, text, UiFont::Palette);
    }
    for label in card.labels.iter().chain(&card.hint) {
        line(label, dim, UiFont::Chrome);
    }
    for value in &card.values {
        line(value, text, UiFont::Chrome);
    }
    for button in &card.buttons {
        let (fill, label) = match (button.button, button.enabled) {
            (TmuxButton::Detach, true) => (
                colors.palette_match,
                color(readable_on(colors.palette_background, colors.palette_match)),
            ),
            (_, true) => (colors.tab_bar_background, text),
            (_, false) => (colors.tab_bar_background, dim),
        };
        line(&button.label, label, UiFont::Chrome);
        let fill = if hovered == Some(button.button) && button.enabled {
            blend(fill, colors.palette_text, BUTTON_HOVER)
        } else {
            fill
        };
        let radius = px(TMUX_BUTTON_RADIUS);
        ui.rects
            .push(rect(button.rect, color(colors.pane_border)).with_radius(radius));
        ui.rects.push(
            rect(inset(button.rect, edge), color(fill)).with_radius((radius - edge).max(0.0)),
        );
    }
}

/// How far above the bottom of the link's area its underline is, in logical pixels.
const TIP_UNDERLINE_LIFT: f32 = 5.0;

/// `r` shrunk by `by` on every side.
fn inset(r: Rect, by: f32) -> Rect {
    Rect {
        x: r.x + by,
        y: r.y + by,
        width: (r.width - 2.0 * by).max(0.0),
        height: (r.height - 2.0 * by).max(0.0),
    }
}

/// The tab bar: its background, the settings tab, the shown tab's background, each
/// title and close button, then the `+` button.
fn tabs(bar: &TabBarLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    ui.rects
        .push(rect(bar.rect, color(colors.tab_bar_background)));
    settings_tab(bar, colors, srgb_target, ui);
    let lifted = bar.tabs.len().checked_sub(1).filter(|_| bar.lifted);
    for (index, tab) in bar.tabs.iter().enumerate() {
        let below = (ui.rects.len(), ui.texts.len());
        if lifted == Some(index) && !tab.active {
            ui.rects
                .push(rect(tab.rect, color(colors.tab_bar_background)));
        }
        let text = if tab.active {
            ui.rects
                .push(rect(tab.rect, color(colors.tab_active_background)));
            color(colors.tab_active_text)
        } else {
            color(colors.tab_inactive_text)
        };
        if tab.close_hovered {
            button_hover(tab.close, text, ui);
        }
        if let Some(icon) = tab.tmux_icon {
            tmux_icon(icon, text, ui);
        }
        if let Some(pill) = &tab.pill {
            let (fill, label) = badge_colors(colors, colors.palette_match);
            badge(pill, fill, label, srgb_target, ui);
        }
        if let Some(bar) = &tab.progress {
            progress_bar(bar, bar.colors, srgb_target, ui);
        }
        ui.texts.push(UiTextItem {
            text: tab.title.clone(),
            x: tab.title_x,
            y: tab.title_y,
            color: text,
            max_width: tab.title_width,
            font: UiFont::Chrome,
        });
        // The glyph is about half the line height wide: centered in its square.
        ui.texts.push(UiTextItem {
            text: UiText::symbol(CLOSE).into(),
            x: (tab.close.x + tab.close.width / 4.0).round(),
            y: tab.title_y,
            color: text,
            max_width: tab.close.width,
            font: UiFont::Chrome,
        });
        // Every rect is drawn before every text: only the overlay hides the titles under
        // the dragged tab.
        if lifted == Some(index) {
            ui.overlay_rects.extend(ui.rects.drain(below.0..));
            ui.overlay_texts.extend(ui.texts.drain(below.1..));
        }
    }
    let plus = bar.new_tab;
    let stroke = (plus.height * PLUS_STROKE).round().max(1.0);
    let arm = (plus.height / 3.0).round();
    let (cx, cy) = (
        (plus.x + plus.width / 2.0).round(),
        (plus.y + plus.height / 2.0).round(),
    );
    let text = color(colors.tab_inactive_text);
    if bar.new_tab_hovered {
        button_hover(plus, text, ui);
    }
    ui.rects.push(RectInstance::new(
        [cx - arm / 2.0, cy - stroke / 2.0],
        [arm, stroke],
        text,
    ));
    ui.rects.push(RectInstance::new(
        [cx - stroke / 2.0, cy - arm / 2.0],
        [stroke, arm],
        text,
    ));
    chevron(bar, text, ui);
}

/// The icon of a tmux tab: a window split in two panes, over its status line.
fn tmux_icon(icon: Rect, color: [f32; 4], ui: &mut UiLayer) {
    let stroke = (icon.width * PLUS_STROKE).round().max(1.0);
    ui.rects.extend(border(icon, stroke, color));
    let status = (icon.height / 4.0).round().max(stroke);
    let inner = Rect {
        x: icon.x + stroke,
        y: icon.y + stroke,
        width: icon.width - 2.0 * stroke,
        height: icon.height - 2.0 * stroke - status,
    };
    ui.rects.push(rect(
        Rect {
            x: (icon.x + (icon.width - stroke) / 2.0).round(),
            width: stroke,
            ..inner
        },
        color,
    ));
    ui.rects.push(rect(
        Rect {
            y: inner.y + inner.height,
            height: status,
            ..inner
        },
        color,
    ));
}

/// The chevron opening the new tab menu: a small triangle pointing down, its rows
/// narrowing by a stroke on each side.
fn chevron(bar: &TabBarLayout, text: [f32; 4], ui: &mut UiLayer) {
    let slot = bar.new_tab_menu;
    if bar.new_tab_menu_hovered {
        button_hover(slot, text, ui);
    }
    let stroke = (bar.new_tab.height * PLUS_STROKE).round().max(1.0);
    let rows = (slot.width.min(slot.height) / (4.0 * stroke))
        .floor()
        .max(2.0);
    let (cx, cy) = (
        (slot.x + slot.width / 2.0).round(),
        (slot.y + slot.height / 2.0).round(),
    );
    let top = cy - (rows * stroke / 2.0).round();
    for row in 0..rows as u8 {
        let half = (rows - f32::from(row)) * stroke;
        ui.rects.push(RectInstance::new(
            [cx - half, top + f32::from(row) * stroke],
            [2.0 * half, stroke],
            text,
        ));
    }
}

/// The settings tab, first in the bar: a sliders icon, on the shown tab's background when
/// it is the one shown.
fn settings_tab(bar: &TabBarLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let slot = bar.settings;
    let text = if bar.settings_active {
        ui.rects
            .push(rect(slot, color(colors.tab_active_background)));
        color(colors.tab_active_text)
    } else {
        color(colors.tab_inactive_text)
    };
    if bar.settings_hovered && !bar.settings_active {
        button_hover(slot, text, ui);
    }
    let side = (slot.width.min(slot.height) * ICON_SIZE).round();
    ui.rects.push(
        RectInstance::new(
            [
                (slot.x + (slot.width - side) / 2.0).round(),
                (slot.y + (slot.height - side) / 2.0).round(),
            ],
            [side, side],
            text,
        )
        .sliders(),
    );
}

/// The chrome over the panes of `layout`: the title bar of every pane (see
/// [`pane_bar`]), then, while it shows several panes, its dividers, in the translucent
/// inactive tab text color, and the border of the `active` pane, inside its rectangle, in the accent
/// color (the one highlighting command palette matches).
pub fn panes(
    layout: &Layout,
    active: Option<PaneId>,
    pane_bars: &[PaneBarLayout],
    colors: &UiColors,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    for bar in pane_bars {
        pane_bar(bar, bar.colors.as_ref().unwrap_or(colors), srgb_target, ui);
    }
    if layout.panes.len() < 2 {
        return;
    }
    // In a tmux window the grids touch their edges: the bar alone tells the active pane.
    let active = active.filter(|_| layout.title_bar.is_none());
    let [r, g, b, _] = gpu_color(colors.tab_inactive_text, srgb_target);
    let divider = [r, g, b, DIVIDER_OPACITY];
    ui.rects
        .extend(layout.dividers.iter().map(|d| rect(d.rect, divider)));
    if let Some(pane) = active.and_then(|id| layout.rect_of(id)) {
        let accent = gpu_color(colors.palette_match, srgb_target);
        ui.rects.extend(border(pane, ACTIVE_BORDER, accent));
    }
}

/// One pane title bar: its background, then its title and close button.
fn pane_bar(bar: &PaneBarLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let broadcast = bar.broadcast.is_some();
    let (background, text_rgb) = pane_bar_colors(colors, bar.background, bar.active, broadcast);
    let text = gpu_color(text_rgb, srgb_target);
    if broadcast {
        ui.rects
            .push(rect(bar.rect, gpu_color(background, srgb_target)));
    } else {
        // The pane's own background shows through: a line alone closes the bar.
        let line = Rect {
            y: bar.rect.y + bar.rect.height - PANE_BAR_SEPARATOR,
            height: PANE_BAR_SEPARATOR,
            ..bar.rect
        };
        ui.rects
            .push(rect(line, gpu_color(colors.pane_border, srgb_target)));
    }
    if bar.close_hovered {
        button_hover(bar.close, text, ui);
    }
    if let Some(pill) = &bar.pill {
        let (fill, label) = badge_colors(colors, pane_badge_fill(colors, background, text_rgb));
        badge(pill, fill, label, srgb_target, ui);
    }
    if let Some(progress) = &bar.progress {
        progress_bar(
            progress,
            pane_progress_colors(progress.colors, background, text_rgb),
            srgb_target,
            ui,
        );
    }
    ui.texts.push(UiTextItem {
        text: pane_bar_text(bar),
        x: bar.title_x,
        y: bar.title_y,
        color: text,
        max_width: bar.title_width,
        font: UiFont::Chrome,
    });
    // The glyph is about half the line height wide: centered in its square.
    ui.texts.push(UiTextItem {
        text: UiText::symbol(CLOSE).into(),
        x: (bar.close.x + bar.close.width / 4.0).round(),
        y: bar.title_y,
        color: text,
        max_width: bar.close.width,
        font: UiFont::Chrome,
    });
}

/// Colors of the progress bar of a pane bar: the accent of a percentage or of an
/// indeterminate progress takes the bar's text color on a bar filled with that same
/// color (a theme whose bar background is the accent), where it would not show.
pub fn pane_progress_colors(colors: ProgressColors, background: Rgb, text: Rgb) -> ProgressColors {
    if colors.normal == background {
        ProgressColors {
            normal: text,
            ..colors
        }
    } else {
        colors
    }
}

/// A progress bar of the interface, in `colors`.
fn progress_bar(bar: &ProgressBar, colors: ProgressColors, srgb_target: bool, ui: &mut UiLayer) {
    ui.rects
        .extend(progress_rects(bar.rect, bar.view, &colors, srgb_target));
}

/// Fill of the badge of a pane bar: the accent color, unless the bar is filled with that
/// same color (a theme whose bar background is the accent), where the pill takes the
/// bar's text color.
fn pane_badge_fill(colors: &UiColors, background: Rgb, text: Rgb) -> Rgb {
    if background == colors.palette_match {
        text
    } else {
        colors.palette_match
    }
}

/// Fill and label colors of a badge filled with `fill`: the label is the palette
/// background, made readable on the fill.
pub fn badge_colors(colors: &UiColors, fill: Rgb) -> (Rgb, Rgb) {
    (fill, readable_on(colors.palette_background, fill))
}

/// A counter badge: its rounded pill in `fill`, then its label in `label`.
fn badge(pill: &Pill, fill: Rgb, label: Rgb, srgb_target: bool, ui: &mut UiLayer) {
    ui.rects
        .push(rect(pill.rect, gpu_color(fill, srgb_target)).with_radius(pill.rect.height / 2.0));
    ui.texts.push(UiTextItem {
        text: pill.label.clone(),
        x: pill.label_x,
        y: pill.rect.y,
        color: gpu_color(label, srgb_target),
        max_width: pill.rect.width,
        font: UiFont::Chrome,
    });
}

/// The background of a hovered button: its rectangle in the translucent `text` color
/// of its glyph.
fn button_hover(button: Rect, text: [f32; 4], ui: &mut UiLayer) {
    let [r, g, b, _] = text;
    ui.rects.push(rect(button, [r, g, b, BUTTON_HOVER]));
}

fn rect(r: Rect, color: [f32; 4]) -> RectInstance {
    RectInstance::new([r.x, r.y], [r.width, r.height], color)
}

/// The four sides of a `thickness` pixels border inside `r`: top, bottom, left, right.
fn border(r: Rect, thickness: f32, color: [f32; 4]) -> [RectInstance; 4] {
    let side = |x: f32, y: f32, width: f32, height: f32| {
        rect(
            Rect {
                x,
                y,
                width,
                height,
            },
            color,
        )
    };
    let inner = (r.height - 2.0 * thickness).max(0.0);
    [
        side(r.x, r.y, r.width, thickness),
        side(r.x, r.y + r.height - thickness, r.width, thickness),
        side(r.x, r.y + thickness, thickness, inner),
        side(r.x + r.width - thickness, r.y + thickness, thickness, inner),
    ]
}

#[cfg(test)]
mod tests;
