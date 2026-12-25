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

/// Share of the accent color in the background of an inactive pane bar, the rest being
/// the tab bar background: a muted version of the active bar's hue.
pub const INACTIVE_PANE_BAR: f32 = 0.15;

/// Same share for an inactive pane bar in the broadcast set: stronger, so that the
/// panes receiving the input stand out at a glance.
pub const INACTIVE_BROADCAST_BAR: f32 = 0.3;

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

/// Background and text colors of a pane bar. The active pane's bar is filled with the
/// accent color and labelled in the palette background, like the default dialog
/// button; an inactive one mixes a little accent into the tab bar background and is
/// labelled in the shown tab's text color. Built-in themes keep both readable.
/// A bar of a pane in the broadcast set uses `pane_broadcast` instead of the accent.
pub fn pane_bar_colors(colors: &UiColors, active: bool, broadcast: bool) -> (Rgb, Rgb) {
    let accent = if broadcast {
        colors.pane_broadcast
    } else {
        colors.palette_match
    };
    if active {
        (accent, colors.palette_background)
    } else {
        let share = if broadcast {
            INACTIVE_BROADCAST_BAR
        } else {
            INACTIVE_PANE_BAR
        };
        let background = blend(colors.tab_bar_background, accent, share);
        if broadcast {
            (background, readable_on(colors.tab_active_text, background))
        } else {
            (background, colors.tab_active_text)
        }
    }
}

/// Minimum WCAG contrast ratio for the text of a pane bar.
const BAR_TEXT_CONTRAST: f64 = 4.5;

/// `text`, pushed toward white on a dark `background` or toward black on a light one
/// until it reaches [`BAR_TEXT_CONTRAST`] (or the extreme): a strongly tinted bar must
/// stay readable whatever the theme's own text color is.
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

/// The dialog, in the overlay: its box and border, its title and message, its "Don't
/// ask again" box (a bordered square, filled in the accent color when checked, then its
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
    for (line, y, line_color) in [
        (&dialog.title, dialog.title_y, text),
        (&dialog.message, dialog.message_y, message),
    ] {
        ui.overlay_texts.push(UiTextItem {
            text: line.to_string(),
            x: dialog.text_x,
            y,
            color: line_color,
            max_width: dialog.text_width,
            font: UiFont::Chrome,
        });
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
    for layer in (1..=TIP_SHADOW_LAYERS).rev() {
        let spread = px(layer as f32);
        let shadow = Rect {
            x: card.x - spread,
            y: card.y - spread + px(TIP_SHADOW_DROP),
            width: card.width + 2.0 * spread,
            height: card.height + 2.0 * spread,
        };
        ui.overlay_rects
            .push(rect(shadow, [0.0, 0.0, 0.0, TIP_SHADOW_OPACITY]).with_radius(radius + spread));
    }
    let border_width = px(1.0).max(1.0);
    ui.overlay_rects
        .push(rect(card, color(colors.pane_border)).with_radius(radius));
    ui.overlay_rects.push(
        rect(inset(card, border_width), color(colors.palette_background))
            .with_radius((radius - border_width).max(0.0)),
    );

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
    for tab in &bar.tabs {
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
    let (background, text_rgb) = pane_bar_colors(colors, bar.active, bar.broadcast.is_some());
    let text = gpu_color(text_rgb, srgb_target);
    ui.rects
        .push(rect(bar.rect, gpu_color(background, srgb_target)));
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
/// indeterminate progress takes the bar's text color on a bar already filled with it
/// (the active pane's bar), where it would not show.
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

/// Fill of the badge of a pane bar: the accent color, unless the bar is already
/// filled with it (the active pane's bar), where the pill takes the bar's text color.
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
mod tests {
    use crate::renderer::chrome::pane_bar;
    use alacritty_terminal::vte::ansi::Rgb;

    use super::*;
    use crate::renderer::chrome::tab_bar::UiMetrics;
    use crate::renderer::chrome::tip::CLOSE_GLYPH;
    use crate::terminal::progress::{ProgressState, ProgressView};
    use crate::theme::palette::Palette;
    use crate::workspace::TabBarPosition;
    use crate::workspace::tree::{Axis, Branch, Divider};

    const BORDER: Rgb = Rgb { r: 1, g: 2, b: 3 };
    const MUTED: Rgb = Rgb { r: 4, g: 5, b: 6 };
    const ACCENT: Rgb = Rgb {
        r: 200,
        g: 100,
        b: 50,
    };

    fn colors() -> UiColors {
        UiColors {
            pane_border: BORDER,
            tab_inactive_text: MUTED,
            palette_match: ACCENT,
            ..UiColors::uniform(Rgb { r: 0, g: 0, b: 0 })
        }
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// Two panes side by side in a 201 x 100 area, split by a 1 px divider.
    fn two_columns() -> Layout {
        Layout {
            panes: vec![
                (PaneId(1), area(0.0, 0.0, 100.0, 100.0)),
                (PaneId(2), area(101.0, 0.0, 100.0, 100.0)),
            ],
            dividers: vec![Divider {
                node_path: Vec::<Branch>::new(),
                axis: Axis::Horizontal,
                rect: area(100.0, 0.0, 1.0, 100.0),
            }],
            divider: 1.0,
            title_bar: None,
        }
    }

    /// Rectangles of the pane chrome alone.
    fn pane_rects(
        layout: &Layout,
        active: Option<PaneId>,
        bars: &[PaneBarLayout],
        colors: &UiColors,
        srgb_target: bool,
    ) -> Vec<RectInstance> {
        let mut ui = UiLayer::default();
        panes(layout, active, bars, colors, srgb_target, &mut ui);
        ui.rects
    }

    /// (position, size, color) of each rect.
    fn drawn(rects: &[RectInstance]) -> Vec<([f32; 2], [f32; 2], [f32; 4])> {
        rects
            .iter()
            .map(|r| (r.position, r.size, r.color))
            .collect()
    }

    #[test]
    fn a_single_pane_without_bar_draws_nothing() {
        let layout = Layout {
            panes: vec![(PaneId(1), area(0.0, 0.0, 200.0, 100.0))],
            dividers: Vec::new(),
            divider: 1.0,
            title_bar: None,
        };
        assert!(pane_rects(&layout, Some(PaneId(1)), &[], &colors(), false).is_empty());
        assert_eq!(
            build(&layout, Some(PaneId(1)), &[], None, None, &colors(), false),
            UiLayer::default()
        );
    }

    #[test]
    fn several_panes_draw_the_dividers_then_the_active_border() {
        let rects = pane_rects(&two_columns(), Some(PaneId(2)), &[], &colors(), false);
        let [r, g, b, _] = gpu_color(MUTED, false);
        let accent = gpu_color(ACCENT, false);
        assert_eq!(
            drawn(&rects),
            vec![
                // A single 1 px line, in the translucent inactive text color.
                ([100.0, 0.0], [1.0, 100.0], [r, g, b, DIVIDER_OPACITY]),
                // Inside the active pane, 2 px thick: top, bottom, left, right.
                ([101.0, 0.0], [100.0, 2.0], accent),
                ([101.0, 98.0], [100.0, 2.0], accent),
                ([101.0, 2.0], [2.0, 96.0], accent),
                ([199.0, 2.0], [2.0, 96.0], accent),
            ]
        );
    }

    #[test]
    fn unknown_active_pane_draws_only_the_dividers() {
        for active in [Some(PaneId(9)), None] {
            let rects = pane_rects(&two_columns(), active, &[], &colors(), false);
            assert_eq!(rects.len(), 1);
            assert_eq!(rects[0].color[3], DIVIDER_OPACITY);
        }
    }

    #[test]
    fn colors_follow_the_target_encoding() {
        let rects = pane_rects(&two_columns(), Some(PaneId(1)), &[], &colors(), true);
        let [r, g, b, _] = gpu_color(MUTED, true);
        assert_eq!(rects[0].color, [r, g, b, DIVIDER_OPACITY]);
        assert_eq!(rects[1].color, gpu_color(ACCENT, true));
    }

    const BAR: Rgb = Rgb { r: 10, g: 0, b: 0 };

    const ACTIVE_TAB: Rgb = Rgb { r: 20, g: 0, b: 0 };
    const ACTIVE_TEXT: Rgb = Rgb { r: 30, g: 0, b: 0 };
    const INACTIVE_TEXT: Rgb = Rgb { r: 40, g: 0, b: 0 };

    fn tab_colors() -> UiColors {
        UiColors {
            tab_bar_background: BAR,
            tab_active_background: ACTIVE_TAB,
            tab_active_text: ACTIVE_TEXT,
            tab_inactive_text: INACTIVE_TEXT,
            ..colors()
        }
    }

    fn bar() -> TabBarLayout {
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let titles = ["one".to_owned(), "two".to_owned()];
        let window = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 600.0,
        };
        TabBarLayout::new(window, TabBarPosition::Top, &titles, 1, metrics)
    }

    #[test]
    fn tab_bar_draws_its_background_the_shown_tab_and_the_titles() {
        let single = Layout {
            panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
            dividers: Vec::new(),
            divider: 1.0,
            title_bar: None,
        };
        let bar = bar();
        let ui = build(
            &single,
            Some(PaneId(1)),
            &[],
            Some(&bar),
            None,
            &tab_colors(),
            false,
        );
        let color = |c| gpu_color(c, false);
        assert_eq!(ui.rects[0].position, [0.0, 0.0]);
        assert_eq!(ui.rects[0].size, [1000.0, bar.rect.height]);
        assert_eq!(ui.rects[0].color, color(BAR));
        // The settings icon, inside its slot.
        let icon = ui.rects[1];
        assert!(bar.settings.contains(icon.position[0], icon.position[1]));
        assert_eq!(icon.color, color(INACTIVE_TEXT));
        // Only the shown tab (the second) gets a background.
        assert_eq!(ui.rects[2].position, [bar.tabs[1].rect.x, 0.0]);
        assert_eq!(ui.rects[2].color, color(ACTIVE_TAB));
        // Then the two strokes of the `+` button, inside it, and the two rows of the
        // chevron, inside it.
        assert_eq!(ui.rects.len(), 7);
        assert!(
            ui.rects[3..5]
                .iter()
                .all(|r| bar.new_tab.contains(r.position[0], r.position[1]))
        );
        assert!(
            ui.rects[5..]
                .iter()
                .all(|r| bar.new_tab_menu.contains(r.position[0], r.position[1]))
        );

        let titles: Vec<(&str, [f32; 4])> = ui
            .texts
            .iter()
            .map(|t| (t.text.as_str(), t.color))
            .collect();
        assert_eq!(
            titles,
            [
                ("one", color(INACTIVE_TEXT)),
                (CLOSE, color(INACTIVE_TEXT)),
                ("two", color(ACTIVE_TEXT)),
                (CLOSE, color(ACTIVE_TEXT)),
            ]
        );
        assert_eq!(ui.texts[2].x, bar.tabs[1].title_x);
        assert_eq!(ui.texts[2].max_width, bar.tabs[1].title_width);
        assert!(ui.texts.iter().all(|t| t.y == bar.tabs[0].title_y));
    }

    #[test]
    fn a_tab_badge_is_an_accent_pill_with_its_count_after_the_title() {
        let single = Layout {
            panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
            dividers: Vec::new(),
            divider: 1.0,
            title_bar: None,
        };
        let colors = UiColors {
            palette_background: LABEL,
            ..tab_colors()
        };
        let mut bar = bar();
        bar.set_badges(&[0, 150]);
        let ui = build(
            &single,
            Some(PaneId(1)),
            &[],
            Some(&bar),
            None,
            &colors,
            false,
        );
        let pill = bar.tabs[1].pill.as_ref().unwrap();
        let drawn_pill = ui
            .rects
            .iter()
            .find(|r| r.position == [pill.rect.x, pill.rect.y])
            .unwrap();
        assert_eq!(drawn_pill.color, gpu_color(ACCENT, false));
        assert_eq!(drawn_pill.radius, pill.rect.height / 2.0);
        let label = ui.texts.iter().find(|t| t.text == "99+").unwrap();
        assert_eq!(label.x, pill.label_x);
        assert_eq!(label.color, gpu_color(readable_on(LABEL, ACCENT), false));
        // The tab without unseen notifications has no pill.
        assert!(bar.tabs[0].pill.is_none());
        assert_eq!(ui.texts.len(), 5);
    }

    #[test]
    fn tab_bar_comes_after_the_pane_rects() {
        let bar = bar();
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            Some(&bar),
            None,
            &tab_colors(),
            false,
        );
        let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
        assert_eq!(ui.rects[0].color, [r, g, b, DIVIDER_OPACITY]);
        assert_eq!(ui.rects[1 + 4].color, gpu_color(BAR, false));
        assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
    }

    #[test]
    fn drop_highlight_is_a_translucent_accent_rect_after_the_tab_bar() {
        let bar = bar();
        let mut ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            Some(&bar),
            None,
            &colors(),
            false,
        );
        let drawn_before = ui.rects.len();
        let target = area(101.0, 0.0, 50.0, 100.0);
        drop_highlight(target, &colors(), false, &mut ui);
        assert_eq!(ui.rects.len(), drawn_before + 1);
        let [r, g, b, _] = gpu_color(ACCENT, false);
        assert_eq!(
            drawn(&ui.rects[drawn_before..]),
            vec![([101.0, 0.0], [50.0, 100.0], [r, g, b, DROP_HIGHLIGHT])]
        );
        assert!(ui.overlay_rects.is_empty());
    }

    const LABEL: Rgb = Rgb { r: 70, g: 0, b: 0 };

    #[test]
    fn a_tmux_window_draws_its_dividers_but_no_active_border() {
        let layout = Layout {
            title_bar: Some(18.0),
            ..two_columns()
        };
        let colors = tab_colors();
        let bars = pane_bars_of(&layout, Some(PaneId(2)));
        let rects = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
        // The two bars, the active one in the accent color, then the divider.
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[1].color, gpu_color(ACCENT, false));
    }

    #[test]
    fn a_tmux_tab_shows_a_split_window_before_its_title() {
        let titles = ["one".to_owned(), "two".to_owned()];
        let window = area(0.0, 0.0, 1000.0, 600.0);
        let metrics = pane_bar_metrics();
        let mut bar = TabBarLayout::new(window, TabBarPosition::Top, &titles, 0, metrics);
        let plain = bar_rects(&bar);
        bar.set_tmux(&[true, false]);
        let icon = bar.tabs[0].tmux_icon.unwrap();
        let rects: Vec<_> = bar_rects(&bar)
            .into_iter()
            .filter(|rect| !plain.contains(rect))
            .collect();
        // The frame, the border between the panes and the status line, all in the icon.
        assert_eq!(rects.len(), 4 + 2);
        for (position, size) in &rects {
            assert!(position[0] >= icon.x && position[1] >= icon.y);
            assert!(position[0] + size[0] <= icon.x + icon.width);
            assert!(position[1] + size[1] <= icon.y + icon.height);
            assert!(size.iter().all(|side| *side >= 1.0));
        }
        let (split, status) = (rects[4], rects[5]);
        assert_eq!(split.0[1] + split.1[1], status.0[1], "they touch");
        assert!(icon.x + icon.width < bar.tabs[0].title_x);
    }

    /// Position and size of the rectangles of a tab bar.
    fn bar_rects(bar: &TabBarLayout) -> Vec<([f32; 2], [f32; 2])> {
        let mut ui = UiLayer::default();
        tabs(bar, &tab_colors(), false, &mut ui);
        ui.rects.iter().map(|r| (r.position, r.size)).collect()
    }

    fn pane_bar_metrics() -> UiMetrics {
        UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        }
    }

    fn pane_bars_of(layout: &Layout, active: Option<PaneId>) -> Vec<PaneBarLayout> {
        layout
            .panes
            .iter()
            .map(|&(id, rect)| {
                let title = format!("pane {}", id.0);
                PaneBarLayout::new(
                    id,
                    rect,
                    title,
                    Some(id) == active,
                    pane_bar::height(pane_bar_metrics()),
                    pane_bar_metrics(),
                )
            })
            .collect()
    }

    #[test]
    fn a_single_pane_draws_its_title_bar_but_no_border() {
        let layout = Layout {
            panes: vec![(PaneId(1), area(0.0, 0.0, 200.0, 100.0))],
            dividers: Vec::new(),
            divider: 1.0,
            title_bar: None,
        };
        let colors = UiColors {
            palette_background: LABEL,
            ..tab_colors()
        };
        let bars = pane_bars_of(&layout, Some(PaneId(1)));
        let ui = build(&layout, Some(PaneId(1)), &bars, None, None, &colors, false);
        let color = |c| gpu_color(c, false);
        assert_eq!(
            drawn(&ui.rects),
            vec![([0.0, 0.0], [200.0, bars[0].rect.height], color(ACCENT))]
        );
        let texts: Vec<(&str, [f32; 4], f32)> = ui
            .texts
            .iter()
            .map(|t| (t.text.as_str(), t.color, t.max_width))
            .collect();
        assert_eq!(
            texts,
            [
                ("pane 1", color(LABEL), bars[0].title_width),
                (CLOSE, color(LABEL), bars[0].close.width),
            ]
        );
        assert!(ui.texts.iter().all(|t| t.font == UiFont::Chrome));
        assert_eq!(ui.texts[0].x, bars[0].title_x);
        assert!(ui.texts.iter().all(|t| t.y == bars[0].title_y));
    }

    #[test]
    fn pane_bars_come_before_the_dividers_and_the_active_border() {
        let layout = two_columns();
        let colors = tab_colors();
        let bars = pane_bars_of(&layout, Some(PaneId(2)));
        let rects = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
        let color = |c| gpu_color(c, false);
        let inactive = color(blend(BAR, ACCENT, INACTIVE_PANE_BAR));
        assert_eq!(rects.len(), 2 + 1 + 4);
        assert_eq!(rects[0].position, [0.0, 0.0]);
        assert_eq!(rects[0].color, inactive);
        assert_eq!(rects[1].position, [101.0, 0.0]);
        assert_eq!(rects[1].color, color(ACCENT));
        let [r, g, b, _] = color(INACTIVE_TEXT);
        assert_eq!(rects[2].color, [r, g, b, DIVIDER_OPACITY]);
        assert!(rects[3..].iter().all(|r| r.color == color(ACCENT)));
    }

    #[test]
    fn a_pane_badge_is_an_accent_pill_or_the_text_color_on_the_active_bar() {
        let layout = two_columns();
        let colors = UiColors {
            palette_background: LABEL,
            ..tab_colors()
        };
        let bars: Vec<PaneBarLayout> = pane_bars_of(&layout, Some(PaneId(2)))
            .into_iter()
            .map(|bar| bar.with_badge(3, pane_bar_metrics()))
            .collect();
        let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
        let fill_of = |bar: &PaneBarLayout| {
            let pill = bar.pill.as_ref().unwrap();
            ui.rects
                .iter()
                .find(|r| r.position == [pill.rect.x, pill.rect.y] && r.radius > 0.0)
                .unwrap()
                .color
        };
        // Inactive bar: the accent. Active bar, already the accent: its text color.
        assert_eq!(fill_of(&bars[0]), gpu_color(ACCENT, false));
        assert_eq!(fill_of(&bars[1]), gpu_color(LABEL, false));
        let labels: Vec<[f32; 4]> = ui
            .texts
            .iter()
            .filter(|t| t.text == "3")
            .map(|t| t.color)
            .collect();
        assert_eq!(
            labels,
            [
                gpu_color(readable_on(LABEL, ACCENT), false),
                gpu_color(readable_on(LABEL, LABEL), false),
            ]
        );
    }

    #[test]
    fn active_pane_bar_is_the_accent_and_an_inactive_one_a_muted_accent() {
        let colors = UiColors {
            palette_background: LABEL,
            ..tab_colors()
        };
        assert_eq!(pane_bar_colors(&colors, true, false), (ACCENT, LABEL));
        let (background, text) = pane_bar_colors(&colors, false, false);
        assert_eq!(text, ACTIVE_TEXT);
        assert_eq!(background, blend(BAR, ACCENT, INACTIVE_PANE_BAR));
        assert_ne!(background, ACCENT);
        assert_ne!(background, BAR);
    }

    const WARM: Rgb = Rgb {
        r: 200,
        g: 100,
        b: 0,
    };

    #[test]
    fn a_pane_bar_of_a_profile_takes_its_own_colors() {
        let layout = two_columns();
        let colors = tab_colors();
        let mut palette = Palette::blank();
        palette.ui = UiColors {
            palette_match: WARM,
            ..tab_colors()
        };
        let mut bars = pane_bars_of(&layout, Some(PaneId(2)));
        bars[1] = bars[1].clone().with_palette(
            &palette,
            ProgressColors::resolve(&palette, &Default::default()),
        );

        let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);

        let color = |c| gpu_color(c, false);
        assert_eq!(
            ui.rects[0].color,
            color(blend(BAR, ACCENT, INACTIVE_PANE_BAR))
        );
        assert_eq!(ui.rects[1].color, color(WARM));
        // The active border stays in the colors of the window.
        assert_eq!(ui.rects.last().unwrap().color, color(ACCENT));
    }

    #[test]
    fn a_broadcast_pane_bar_uses_the_broadcast_color() {
        let colors = UiColors {
            palette_background: LABEL,
            pane_broadcast: WARM,
            ..tab_colors()
        };
        assert_eq!(pane_bar_colors(&colors, true, true), (WARM, LABEL));
        let (background, text) = pane_bar_colors(&colors, false, true);
        assert_eq!(background, blend(BAR, WARM, INACTIVE_BROADCAST_BAR));
        assert!(contrast_ratio(text, background) >= BAR_TEXT_CONTRAST);
        assert_ne!(background, blend(BAR, ACCENT, INACTIVE_PANE_BAR));
    }

    #[test]
    fn readable_on_keeps_a_readable_text_and_fixes_a_dim_one() {
        let dark = Rgb {
            r: 10,
            g: 40,
            b: 45,
        };
        let good = Rgb {
            r: 240,
            g: 240,
            b: 240,
        };
        assert_eq!(readable_on(good, dark), good);
        let dim = Rgb {
            r: 90,
            g: 110,
            b: 110,
        };
        let fixed = readable_on(dim, dark);
        assert!(contrast_ratio(fixed, dark) >= BAR_TEXT_CONTRAST);
        let light = Rgb {
            r: 235,
            g: 230,
            b: 215,
        };
        let pale = Rgb {
            r: 170,
            g: 165,
            b: 150,
        };
        let fixed = readable_on(pale, light);
        assert!(contrast_ratio(fixed, light) >= BAR_TEXT_CONTRAST);
        assert!(luminance(fixed) < luminance(pale));
    }

    const RED: Rgb = Rgb { r: 200, g: 0, b: 0 };

    fn progress_colors() -> ProgressColors {
        ProgressColors {
            normal: ACCENT,
            error: RED,
            paused: WARM,
            track: INACTIVE_TEXT,
        }
    }

    fn progress_view(state: ProgressState, value: u8) -> ProgressView {
        ProgressView {
            state,
            value,
            offset: 0.0,
        }
    }

    /// Color of the filled part of the progress bar drawn on `band`.
    fn progress_fill(ui: &UiLayer, band: Rect) -> [f32; 4] {
        let pair = ui
            .rects
            .windows(2)
            .find(|pair| pair[0].position == [band.x, band.y] && pair[0].size[1] == band.height)
            .expect("a progress bar");
        pair[1].color
    }

    #[test]
    fn a_tab_shows_its_progress_on_its_bottom_edge() {
        let mut tabs = bar();
        tabs.set_progress(
            &[Some(progress_view(ProgressState::Paused, 50)), None],
            progress_colors(),
        );
        let band = tabs.tabs[0].progress.unwrap().rect;
        let ui = build(
            &two_columns(),
            None,
            &[],
            Some(&tabs),
            None,
            &tab_colors(),
            false,
        );
        let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
        let track = ui
            .rects
            .iter()
            .find(|rect| rect.position == [band.x, band.y])
            .expect("the track");
        assert_eq!(track.size, [band.width, band.height]);
        assert_eq!(
            track.color,
            [r, g, b, crate::terminal::progress::PROGRESS_TRACK_OPACITY]
        );
        assert_eq!(progress_fill(&ui, band), gpu_color(WARM, false));
        let bars = ui
            .rects
            .iter()
            .filter(|rect| rect.size[1] == band.height && rect.position[1] == band.y)
            .count();
        assert_eq!(bars, 2, "only the first tab has a progress bar");
    }

    #[test]
    fn a_pane_bar_shows_its_progress_readable_on_the_accent() {
        let layout = two_columns();
        let colors = UiColors {
            palette_background: LABEL,
            ..tab_colors()
        };
        let metrics = pane_bar_metrics();
        let bars: Vec<_> = pane_bars_of(&layout, Some(PaneId(2)))
            .into_iter()
            .map(|bar| {
                bar.with_progress(
                    Some(progress_view(ProgressState::Normal, 30)),
                    progress_colors(),
                    metrics,
                )
            })
            .collect();
        let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
        let inactive = bars[0].progress.unwrap().rect;
        let active = bars[1].progress.unwrap().rect;
        assert_eq!(
            inactive.y + inactive.height,
            bars[0].rect.y + bars[0].rect.height
        );
        // The inactive bar is barely tinted: the accent shows on it.
        assert_eq!(progress_fill(&ui, inactive), gpu_color(ACCENT, false));
        // The active bar is filled with the accent: its label color instead.
        assert_eq!(progress_fill(&ui, active), gpu_color(LABEL, false));
    }

    #[test]
    fn an_error_keeps_its_color_on_the_active_pane_bar() {
        let colors = pane_progress_colors(progress_colors(), ACCENT, LABEL);
        assert_eq!(colors.bar(ProgressState::Error), RED);
        assert_eq!(colors.bar(ProgressState::Normal), LABEL);
        assert_eq!(colors.bar(ProgressState::Indeterminate), LABEL);
        assert_eq!(
            pane_progress_colors(progress_colors(), BAR, LABEL),
            progress_colors()
        );
    }

    #[test]
    fn a_broadcast_pane_bar_shows_the_set_size_before_the_title() {
        let layout = two_columns();
        let colors = UiColors {
            pane_broadcast: WARM,
            ..tab_colors()
        };
        let mut bars = pane_bars_of(&layout, Some(PaneId(2)));
        let plain = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
        assert_eq!(plain.texts[0].text, "pane 1");
        bars[0].broadcast = Some(2);
        bars[1].broadcast = Some(2);
        let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
        assert_eq!(ui.texts[0].text, "»2 pane 1");
        assert_eq!(ui.texts[0].max_width, bars[0].title_width);
        assert_eq!(
            ui.rects[1].color,
            gpu_color(WARM, false),
            "the active bar of the set"
        );
    }

    #[test]
    fn a_hovered_pane_close_button_gets_a_translucent_text_background() {
        let layout = two_columns();
        let colors = UiColors {
            palette_background: LABEL,
            ..tab_colors()
        };
        let mut bars = pane_bars_of(&layout, Some(PaneId(2)));
        let plain = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
        bars[1].close_hovered = true;
        let rects = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
        assert_eq!(rects.len(), plain.len() + 1);
        // Right after the background of the hovered bar, in its text color.
        let [r, g, b, _] = gpu_color(LABEL, false);
        assert_eq!(
            drawn(&rects[2..3]),
            vec![(
                [bars[1].close.x, bars[1].close.y],
                [bars[1].close.width, bars[1].close.height],
                [r, g, b, BUTTON_HOVER]
            )]
        );
        assert_eq!(rects[3..], plain[2..]);
    }

    #[test]
    fn a_hovered_tab_close_button_gets_a_translucent_text_background() {
        let single = Layout {
            panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
            dividers: Vec::new(),
            divider: 1.0,
            title_bar: None,
        };
        let mut bar = bar();
        bar.tabs[0].close_hovered = true;
        let ui = build(&single, None, &[], Some(&bar), None, &tab_colors(), false);
        // Bar background, settings icon, hover of the first tab's button (the first tab
        // is not shown: inactive text color), shown tab background, then the `+` strokes.
        let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
        let close = bar.tabs[0].close;
        assert_eq!(ui.rects.len(), 8);
        assert_eq!(
            drawn(&ui.rects[2..3]),
            vec![(
                [close.x, close.y],
                [close.width, close.height],
                [r, g, b, BUTTON_HOVER]
            )]
        );
    }

    #[test]
    fn a_hovered_new_tab_button_gets_a_translucent_text_background() {
        let single = Layout {
            panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
            dividers: Vec::new(),
            divider: 1.0,
            title_bar: None,
        };
        let mut bar = bar();
        bar.new_tab_hovered = true;
        let ui = build(&single, None, &[], Some(&bar), None, &tab_colors(), false);
        // Bar background, settings icon, shown tab background, hover of the `+` button,
        // its strokes.
        let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
        let plus = bar.new_tab;
        assert_eq!(ui.rects.len(), 8);
        assert_eq!(
            drawn(&ui.rects[3..4]),
            vec![(
                [plus.x, plus.y],
                [plus.width, plus.height],
                [r, g, b, BUTTON_HOVER]
            )]
        );
    }

    #[test]
    fn the_shown_settings_tab_gets_the_shown_tab_background() {
        let mut bar = bar();
        bar.set_settings_active(true);
        let ui = build(
            &Layout::default(),
            None,
            &[],
            Some(&bar),
            None,
            &tab_colors(),
            false,
        );
        let color = |c| gpu_color(c, false);
        let slot = bar.settings;
        assert_eq!(
            drawn(&ui.rects[1..2]),
            vec![(
                [slot.x, slot.y],
                [slot.width, slot.height],
                color(ACTIVE_TAB)
            )]
        );
        // The icon in the shown tab's text color, centered in the slot; no tab
        // background after it.
        let icon = ui.rects[2];
        assert_eq!(
            (icon.shape, icon.color),
            (
                RectInstance::new([0.0; 2], [0.0; 2], [0.0; 4])
                    .sliders()
                    .shape,
                color(ACTIVE_TEXT)
            )
        );
        let side = (slot.width.min(slot.height) * ICON_SIZE).round();
        assert_eq!(icon.size, [side, side]);
        assert!((icon.position[0] + side / 2.0 - (slot.x + slot.width / 2.0)).abs() <= 0.5);
        assert_eq!(ui.rects.len(), 7);
    }

    #[test]
    fn a_hovered_settings_tab_gets_a_translucent_text_background() {
        let mut bar = bar();
        bar.settings_hovered = true;
        let ui = build(
            &Layout::default(),
            None,
            &[],
            Some(&bar),
            None,
            &tab_colors(),
            false,
        );
        let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
        let slot = bar.settings;
        assert_eq!(
            drawn(&ui.rects[1..2]),
            vec![(
                [slot.x, slot.y],
                [slot.width, slot.height],
                [r, g, b, BUTTON_HOVER]
            )]
        );
    }

    const DIALOG_BACKGROUND: Rgb = Rgb { r: 50, g: 0, b: 0 };
    const DIALOG_TEXT: Rgb = Rgb { r: 60, g: 0, b: 0 };

    #[test]
    fn art_is_drawn_in_the_overlay_with_the_mono_font() {
        use crate::easter_eggs::art::GRAPHENE_ART;
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..tab_colors()
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let art = ArtLayout::new(area(0.0, 0.0, 1000.0, 600.0), metrics, |t| {
            t.chars().count() as f32 * 8.0
        });
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Art(&art)),
            &colors,
            false,
        );
        let background = gpu_color(DIALOG_BACKGROUND, false);
        assert_eq!(
            drawn(&ui.overlay_rects[..1]),
            vec![(
                [art.rect.x, art.rect.y],
                [art.rect.width, art.rect.height],
                background
            )]
        );
        let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, GRAPHENE_ART);
        assert!(ui.overlay_texts.iter().all(|t| t.font == UiFont::Mono
            && t.color == gpu_color(DIALOG_TEXT, false)
            && t.x == art.text_x));
    }

    #[test]
    fn dialog_is_drawn_in_the_overlay() {
        use crate::i18n::Lang;
        use crate::renderer::chrome::dialog::{ConfirmClose, Target};
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..tab_colors()
        };
        let confirm = ConfirmClose {
            target: Target::Window,
            programs: vec!["vim".to_owned()],
            background: false,
            dont_ask: false,
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let dialog = DialogLayout::new(
            &confirm,
            Lang::EnUs,
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            |t| t.chars().count() as f32 * 8.0,
        );
        let bar = bar();
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            Some(&bar),
            Some(Overlay::Dialog(&dialog)),
            &colors,
            false,
        );
        let color = |c| gpu_color(c, false);
        // The interface is unchanged: the dialog only adds to the overlay.
        let without = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            Some(&bar),
            None,
            &colors,
            false,
        );
        assert_eq!((&ui.rects, &ui.texts), (&without.rects, &without.texts));
        // Box, its 4 border sides, then the two buttons.
        assert_eq!(ui.overlay_rects.len(), 7);
        assert_eq!(ui.overlay_rects[0].position, [dialog.rect.x, dialog.rect.y]);
        assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
        assert!(
            ui.overlay_rects[1..5]
                .iter()
                .all(|r| r.color == color(BORDER))
        );
        assert_eq!(ui.overlay_rects[5].color, color(BAR));
        assert_eq!(ui.overlay_rects[6].color, color(ACCENT));
        let texts: Vec<(&str, [f32; 4])> = ui
            .overlay_texts
            .iter()
            .map(|t| (t.text.as_str(), t.color))
            .collect();
        assert_eq!(
            texts,
            [
                ("Close the window?", color(DIALOG_TEXT)),
                ("vim is still running", color(DIALOG_TEXT)),
                ("Cancel", color(DIALOG_TEXT)),
                ("Close", color(DIALOG_BACKGROUND)),
            ]
        );
    }

    #[test]
    fn the_ssh_dialog_dims_its_explanation_and_highlights_the_default() {
        use crate::i18n::Lang;
        use crate::renderer::chrome::dialog::SshModeRequest;
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..tab_colors()
        };
        let request = SshModeRequest {
            pane: PaneId(1),
            id: 1,
            host: "deploy@prod".to_owned(),
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let dialog = DialogLayout::ssh(
            &request,
            Lang::EnUs,
            area(0.0, 0.0, 1400.0, 600.0),
            metrics,
            |t| t.chars().count() as f32 * 8.0,
        );
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Dialog(&dialog)),
            &colors,
            false,
        );
        let color = |c| gpu_color(c, false);
        // Box and border, then the three buttons, the last one the default.
        assert_eq!(ui.overlay_rects.len(), 5 + 3);
        assert_eq!(ui.overlay_rects[5].color, color(BAR));
        assert_eq!(ui.overlay_rects[7].color, color(ACCENT));
        assert_eq!(ui.overlay_texts[0].color, color(DIALOG_TEXT));
        assert_eq!(ui.overlay_texts[1].color, color(colors.tab_inactive_text));
        assert_eq!(ui.overlay_texts.len(), 5);
    }

    #[test]
    fn the_keep_dialog_draws_its_box_to_check_then_three_buttons() {
        use crate::i18n::Lang;
        use crate::renderer::chrome::dialog::{ConfirmClose, Target};
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..tab_colors()
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let draw = |dont_ask: bool| {
            let confirm = ConfirmClose {
                target: Target::Window,
                programs: vec!["vim".to_owned()],
                background: true,
                dont_ask,
            };
            let dialog = DialogLayout::new(
                &confirm,
                Lang::EnUs,
                area(0.0, 0.0, 1000.0, 600.0),
                metrics,
                |t| t.chars().count() as f32 * 8.0,
            );
            let ui = build(
                &two_columns(),
                Some(PaneId(1)),
                &[],
                None,
                Some(Overlay::Dialog(&dialog)),
                &colors,
                false,
            );
            (dialog, ui)
        };
        let color = |c| gpu_color(c, false);
        let (dialog, ui) = draw(false);
        let check = dialog.check.as_ref().expect("the box is offered");
        // Box and border, the square's 4 sides, then the three buttons.
        assert_eq!(ui.overlay_rects.len(), 5 + 4 + 3);
        assert!(
            ui.overlay_rects[5..9]
                .iter()
                .all(|r| r.color == color(BORDER))
        );
        assert_eq!(
            ui.overlay_rects[5].position,
            [check.square.x, check.square.y]
        );
        assert_eq!(ui.overlay_rects[11].color, color(ACCENT));
        let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Close the window?",
                "vim is still running",
                "Don't ask again",
                "Cancel",
                "Stop all",
                "Keep in background",
            ]
        );
        // The label sits on the square's line, right of it.
        let label = &ui.overlay_texts[2];
        assert_eq!(label.y, check.square.y);
        assert!(label.x > check.square.x + check.square.width);

        // Checked: the square is filled in the accent color, inside its border.
        let (dialog, ui) = draw(true);
        let check = dialog.check.as_ref().unwrap();
        assert_eq!(ui.overlay_rects.len(), 5 + 4 + 1 + 3);
        let fill = &ui.overlay_rects[9];
        assert_eq!(fill.color, color(ACCENT));
        assert!(fill.position[0] > check.square.x && fill.position[1] > check.square.y);
    }

    #[test]
    fn rename_box_is_drawn_in_the_overlay() {
        use crate::i18n::Lang;
        use crate::renderer::chrome::name_box::{NameBox, NameBoxLayout};
        const SELECTION: Rgb = Rgb { r: 70, g: 0, b: 0 };
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            palette_selection_background: SELECTION,
            ..tab_colors()
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let draw = |rename: &NameBox| {
            let layout = NameBoxLayout::new(
                rename,
                Lang::EnUs,
                area(0.0, 0.0, 1000.0, 600.0),
                metrics,
                |t| t.chars().count() as f32 * 8.0,
            );
            build(
                &two_columns(),
                Some(PaneId(1)),
                &[],
                None,
                Some(Overlay::Name(&layout)),
                &colors,
                false,
            )
        };
        let color = |c| gpu_color(c, false);
        let mut rename = NameBox::new(PaneId(1), "~/dev");
        let ui = draw(&rename);
        // Box, its 4 border sides, the field, the selection and the text cursor.
        assert_eq!(ui.overlay_rects.len(), 8);
        assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
        assert_eq!(ui.overlay_rects[5].color, color(BAR));
        assert_eq!(ui.overlay_rects[6].color, color(SELECTION));
        assert_eq!(ui.overlay_rects[7].color, color(DIALOG_TEXT));
        let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["Rename the tab", "~/dev"]);
        assert!(ui.overlay_texts.iter().all(|t| t.font == UiFont::Palette));
        // Once edited, the selection is gone.
        rename.key(
            &winit::keyboard::Key::Character("x".into()),
            Some("x"),
            winit::keyboard::ModifiersState::empty(),
        );
        assert_eq!(draw(&rename).overlay_rects.len(), 7);
    }

    #[test]
    fn snippet_popup_is_drawn_in_the_overlay() {
        use crate::renderer::chrome::snippet_popup::{LineHeights, PopupText, SnippetPopupLayout};
        use crate::snippets::fill::SnippetFill;
        use crate::snippets::{Origin, Param, Snippet};
        const SELECTION: Rgb = Rgb { r: 70, g: 0, b: 0 };
        const TERMINAL_BACKGROUND: Rgb = Rgb { r: 1, g: 2, b: 3 };
        const TERMINAL_TEXT: Rgb = Rgb { r: 4, g: 5, b: 6 };
        const TERMINAL_SELECTION: Rgb = Rgb { r: 7, g: 8, b: 9 };
        const TERMINAL_SELECTED_TEXT: Rgb = Rgb {
            r: 10,
            g: 11,
            b: 12,
        };
        const MATCH: Rgb = Rgb {
            r: 90,
            g: 91,
            b: 92,
        };
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            palette_selection_background: SELECTION,
            palette_match: MATCH,
            ..tab_colors()
        };
        let terminal = PopupColors {
            background: TERMINAL_BACKGROUND,
            text: TERMINAL_TEXT,
            selection: TERMINAL_SELECTION,
            selected_text: TERMINAL_SELECTED_TEXT,
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let snippet = Snippet {
            name: "Checkout".into(),
            command: "git checkout {{branch}} {{remote}}".into(),
            description: "Switch".into(),
            tags: Vec::new(),
            author: None,
            url: None,
            mail: None,
            updated: None,
            params: vec![Param {
                name: "branch".into(),
                default: "main".into(),
                description: "Where to".into(),
            }],
            origin: Origin::Global,
        };
        let mut fill = SnippetFill::new(&snippet);
        let draw = |fill: &SnippetFill| {
            let layout = SnippetPopupLayout::new(
                fill,
                PopupText {
                    composition: None,
                    keys: "Enter: insert",
                },
                area(0.0, 0.0, 1000.0, 600.0),
                metrics,
                LineHeights {
                    mono: 16.0,
                    hint: 14.0,
                },
                |_, t| t.chars().count() as f32 * 8.0,
            );
            let ui = build(
                &two_columns(),
                Some(PaneId(1)),
                &[],
                None,
                Some(Overlay::SnippetPopup(&layout, terminal)),
                &colors,
                false,
            );
            (layout, ui)
        };
        let (layout, ui) = draw(&fill);
        let color = |c| gpu_color(c, false);
        // Box and its 4 border sides, the command and its 4 sides, a tag per value (2)
        // with the frame of the active one (4), the selection, the text cursor.
        assert_eq!(ui.overlay_rects.len(), 18);
        assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
        assert_eq!(ui.overlay_rects[5].color, color(TERMINAL_BACKGROUND));
        // The tags are one color, the active value framed in the accent.
        assert_eq!(ui.overlay_rects[10].color, color(SELECTION));
        assert_eq!(ui.overlay_rects[11].color, color(MATCH));
        assert_eq!(ui.overlay_rects[15].color, color(SELECTION));
        assert_eq!(ui.overlay_rects[16].color, color(TERMINAL_SELECTION));
        assert_eq!(ui.overlay_rects[17].color, color(TERMINAL_TEXT));
        let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Checkout",
                "Switch",
                "git checkout ",
                "main",
                " ",
                "{{remote}}",
                "branch",
                "1/2",
                "Where to",
                "Enter: insert"
            ]
        );
        // The command is in the fixed-width font and in the terminal colors, the values
        // in the accent, the rest of the popup in the interface font.
        let by_text = |text: &str| ui.overlay_texts.iter().find(|t| t.text == text).unwrap();
        assert_eq!(by_text("git checkout ").color, color(TERMINAL_TEXT));
        assert_eq!(by_text("git checkout ").font, UiFont::Mono);
        assert_eq!(by_text("main").color, color(TERMINAL_SELECTED_TEXT));
        assert_eq!(by_text("{{remote}}").color, color(INACTIVE_TEXT));
        assert_eq!(by_text("branch").color, color(MATCH));
        assert_eq!(by_text("Checkout").font, UiFont::Palette);
        // Every text starts inside the box.
        let inside = |x: f32, y: f32| layout.rect.contains(x, y);
        assert!(ui.overlay_texts.iter().all(|t| inside(t.x, t.y)));

        // Once the selection is dropped the value is in the accent, and nothing is
        // highlighted any more.
        fill.key(
            &winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowRight),
            None,
            winit::keyboard::ModifiersState::empty(),
        );
        let (_, ui) = draw(&fill);
        assert_eq!(ui.overlay_rects.len(), 17);
        let main = ui.overlay_texts.iter().find(|t| t.text == "main").unwrap();
        assert_eq!(main.color, color(MATCH));
    }

    #[test]
    fn palette_is_drawn_in_the_overlay() {
        use crate::i18n::Lang;
        use crate::input::Action;
        use crate::renderer::chrome::command_palette::{
            Command, CommandPalette, Entry, PaletteLayout,
        };
        use winit::keyboard::Key;
        const SELECTED_ROW: Rgb = Rgb { r: 50, g: 0, b: 0 };
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            palette_selection_background: SELECTED_ROW,
            ..tab_colors()
        };
        let entry = |label: &str, action, shortcut: Option<&str>| Entry {
            command: Command::Action(action),
            label: UiText::user(label),
            shortcut: shortcut.map(str::to_owned),
            keywords: String::new(),
            description: None,
            topic: None,
        };
        let mut palette = CommandPalette::new(
            Lang::EnUs,
            vec![
                Entry {
                    description: Some(UiText::user("Splits the pane in two")),
                    ..entry("Split right", Action::SplitRight, Some("Ctrl+Shift+E"))
                },
                Entry {
                    description: Some(UiText::user("Not selected: not shown")),
                    ..entry("Split down", Action::SplitDown, None)
                },
            ],
            Vec::new(),
        );
        palette.key(
            &Key::Character("s".into()),
            Some("s"),
            winit::keyboard::ModifiersState::empty(),
        );
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            16.0,
            |_, t| t.chars().count() as f32 * 8.0,
        );
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Palette(&layout)),
            &colors,
            false,
        );
        let color = |c| gpu_color(c, false);
        // Box, its 4 border sides, the search field, the text cursor, the selected row
        // and its accent bar, then the line above the foot, the key cap and its 4 sides.
        assert_eq!(ui.overlay_rects.len(), 15);
        assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
        assert_eq!(ui.overlay_rects[5].color, color(BAR));
        assert_eq!(ui.overlay_rects[6].color, color(DIALOG_TEXT));
        assert_eq!(ui.overlay_rects[7].color, color(SELECTED_ROW));
        assert_ne!(
            ui.overlay_rects[7].color,
            color(ACTIVE_TAB),
            "the selection does not reuse the active tab color"
        );
        assert_eq!(
            ui.overlay_rects[7].position,
            [layout.rows[0].rect.x, layout.rows[0].rect.y]
        );
        let marker = layout.marker.expect("marker");
        assert_eq!(ui.overlay_rects[8].color, color(ACCENT));
        assert_eq!(
            ui.overlay_rects[8].position,
            [layout.rows[0].rect.x, layout.rows[0].rect.y]
        );
        assert_eq!(ui.overlay_rects[8].size, [marker.width, marker.height]);
        let footer = &layout.footer;
        assert_eq!(
            ui.overlay_rects[9].position,
            [footer.separator.x, footer.separator.y]
        );
        assert_eq!(ui.overlay_rects[9].color, color(BORDER));
        assert_eq!(ui.overlay_rects[10].position, [footer.key.x, footer.key.y]);
        assert_eq!(ui.overlay_rects[10].color, color(BAR));
        assert!(
            ui.overlay_rects[11..]
                .iter()
                .all(|r| r.color == color(BORDER))
        );
        let texts: Vec<(&str, [f32; 4])> = ui
            .overlay_texts
            .iter()
            .map(|t| (t.text.as_str(), t.color))
            .collect();
        assert_eq!(
            texts,
            [
                ("s", color(DIALOG_TEXT)),
                ("S", color(ACCENT)),
                ("plit right", color(DIALOG_TEXT)),
                ("Ctrl+Shift+E", color(INACTIVE_TEXT)),
                ("Splits the pane in two", color(INACTIVE_TEXT)),
                ("S", color(ACCENT)),
                ("plit down", color(DIALOG_TEXT)),
                ("F1", color(DIALOG_TEXT)),
                ("Help", color(INACTIVE_TEXT)),
            ]
        );
        let fonts: Vec<UiFont> = ui.overlay_texts.iter().map(|t| t.font).collect();
        assert_eq!(fonts[4], UiFont::Chrome, "the description is smaller");
        assert_eq!(fonts[7..], [UiFont::Chrome, UiFont::Chrome]);
        assert!(fonts[..4].iter().all(|font| *font == UiFont::Palette));
    }

    #[test]
    fn empty_palette_query_shows_its_hint_dimmed() {
        use crate::i18n::Lang;
        use crate::renderer::chrome::command_palette::{CommandPalette, PaletteLayout};
        let palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        let layout = PaletteLayout::new(
            &palette,
            None,
            Lang::EnUs,
            area(0.0, 0.0, 1000.0, 600.0),
            UiMetrics {
                line_height: 18.0,
                scale: 1.0,
            },
            16.0,
            |_, t| t.chars().count() as f32 * 8.0,
        );
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Palette(&layout)),
            &tab_colors(),
            false,
        );
        // The hint, then the key of the foot and what it does.
        assert_eq!(ui.overlay_texts.len(), 3);
        assert_eq!(ui.overlay_texts[0].text, "Type a command, a tab or a pane");
        assert_eq!(ui.overlay_texts[0].color, gpu_color(INACTIVE_TEXT, false));
        assert_eq!(ui.overlay_texts[1].text, "F1");
        assert_eq!(ui.overlay_texts[2].text, "Help");
        // No row, so no selected row: box, border, field and cursor, then the line
        // above the foot, the key cap and its border.
        assert_eq!(ui.overlay_rects.len(), 13);
    }

    #[test]
    fn palette_composition_is_underlined_after_the_query() {
        use crate::i18n::Lang;
        use crate::renderer::chrome::command_palette::{CommandPalette, PaletteLayout};
        let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
        palette.insert("ab");
        let layout = PaletteLayout::new(
            &palette,
            Some("にほ"),
            Lang::EnUs,
            area(0.0, 0.0, 1000.0, 600.0),
            UiMetrics {
                line_height: 18.0,
                scale: 1.0,
            },
            16.0,
            |_, t| t.chars().count() as f32 * 8.0,
        );
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Palette(&layout)),
            &tab_colors(),
            false,
        );
        // Box, border, field, cursor, the line under the composition, then the foot.
        assert_eq!(ui.overlay_rects.len(), 14);
        let line = layout.composition.expect("composition line");
        let drawn = &ui.overlay_rects[7];
        assert_eq!(drawn.position, [line.x, line.y]);
        assert_eq!(drawn.size, [16.0, 1.0]);
        assert_eq!(
            drawn.color, ui.overlay_rects[6].color,
            "in the text cursor color"
        );
        assert_eq!(line.x, layout.text_x + 16.0, "after the query");
        assert_eq!(
            line.y + line.height,
            layout.input_text_y + 18.0,
            "at the text bottom"
        );
        assert_eq!(ui.overlay_texts[0].text, "abにほ");
        assert_ne!(ui.overlay_texts[0].color, gpu_color(INACTIVE_TEXT, false));
    }

    #[test]
    fn context_menu_uses_chrome_colors_and_palette_font() {
        use crate::input::Action;
        use crate::renderer::chrome::context_menu::{
            Command, ContextMenu, Item, MenuHit, MenuLayout, MenuLevel,
        };
        const HOVER_SELECTION: Rgb = Rgb {
            r: 150,
            g: 100,
            b: 50,
        };
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_selection_background: HOVER_SELECTION,
            palette_text: DIALOG_TEXT,
            tab_active_background: ACTIVE_TAB,
            tab_inactive_text: INACTIVE_TEXT,
            ..colors()
        };
        let mut menu = ContextMenu::new(
            (20.0, 20.0),
            vec![Item::Entry {
                label: UiText::user("Copy"),
                shortcut: Some("Ctrl+C".into()),
                accelerator: None,
                enabled: true,
                command: Command::Action(Action::Copy),
            }],
        );
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let layout = MenuLayout::new(&menu, area(0.0, 0.0, 300.0, 200.0), metrics, |text| {
            text.chars().count() as f32 * 8.0
        });
        menu.hover(MenuHit::Entry {
            level: MenuLevel(0),
            index: layout.rows[0].index,
        });
        let layout = MenuLayout::new(&menu, area(0.0, 0.0, 300.0, 200.0), metrics, |text| {
            text.chars().count() as f32 * 8.0
        });
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Menu(&layout)),
            &colors,
            false,
        );
        let color = |c| gpu_color(c, false);
        assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
        assert_eq!(ui.overlay_rects[1].color, color(BORDER));
        assert_eq!(
            ui.overlay_rects[5].color,
            color(Rgb {
                r: 95,
                g: 45,
                b: 23,
            })
        );
        let texts: Vec<_> = ui
            .overlay_texts
            .iter()
            .map(|text| (text.text.as_str(), text.color, text.font))
            .collect();
        assert_eq!(
            texts,
            [
                ("Copy", color(DIALOG_TEXT), UiFont::Palette),
                ("Ctrl+C", color(INACTIVE_TEXT), UiFont::Palette)
            ]
        );
    }

    #[test]
    fn tooltip_is_drawn_last_in_the_overlay() {
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..colors()
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let layout = TooltipLayout::new(
            "https://example.com",
            (10.0, 10.0),
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            |t| t.chars().count() as f32 * 8.0,
        )
        .unwrap();
        let mut ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            None,
            &colors,
            false,
        );
        let before = ui.clone();
        tooltip(&layout, &colors, false, &mut ui);
        assert_eq!((&ui.rects, &ui.texts), (&before.rects, &before.texts));
        // Box then its border, then the URI.
        assert_eq!(ui.overlay_rects.len(), 5);
        assert_eq!(ui.overlay_rects[0].position, [layout.rect.x, layout.rect.y]);
        assert_eq!(
            ui.overlay_rects[0].color,
            gpu_color(DIALOG_BACKGROUND, false)
        );
        assert!(
            ui.overlay_rects[1..]
                .iter()
                .all(|r| r.color == gpu_color(BORDER, false))
        );
        assert_eq!(
            ui.overlay_texts,
            vec![UiTextItem {
                text: "https://example.com".to_owned(),
                x: layout.text_x,
                y: layout.text_y,
                color: gpu_color(DIALOG_TEXT, false),
                max_width: layout.text_width,
                font: UiFont::Chrome,
            }]
        );
    }

    fn tip_layout() -> TipLayout {
        use crate::renderer::chrome::tip::{TipContent, TipRow};
        let content = TipContent {
            badge: "Tip".to_owned(),
            title: "Split the pane".to_owned(),
            text: "Run two programs side by side.".to_owned(),
            rows: vec![TipRow {
                label: "Split right".to_owned(),
                note: None,
                keys: vec!["Ctrl".to_owned(), "E".to_owned()],
            }],
            learn_more: "Learn more".to_owned(),
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        TipLayout::new(
            &content,
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            metrics,
            |_, t| t.chars().count() as f32 * 8.0,
        )
        .unwrap()
    }

    #[test]
    fn a_tip_is_a_rounded_card_over_a_soft_shadow_in_the_overlay() {
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..colors()
        };
        let layout = tip_layout();
        let mut ui = UiLayer::default();
        tip(&layout, &colors, false, &mut ui);
        assert!(ui.rects.is_empty() && ui.texts.is_empty());
        let shadows = &ui.overlay_rects[..TIP_SHADOW_LAYERS];
        assert!(
            shadows
                .iter()
                .all(|r| r.color[..3] == [0.0; 3] && r.color[3] < 0.1 && r.radius > 0.0)
        );
        // Each layer of the shadow is wider than the card and falls below it.
        let card = layout.rect;
        assert!(shadows.iter().all(|r| r.size[0] > card.width
            && r.position[1] + r.size[1] > card.y + card.height));
        let (border, face) = (
            &ui.overlay_rects[TIP_SHADOW_LAYERS],
            &ui.overlay_rects[TIP_SHADOW_LAYERS + 1],
        );
        assert_eq!(border.position, [card.x, card.y]);
        assert_eq!(border.color, gpu_color(BORDER, false));
        assert_eq!(face.color, gpu_color(DIALOG_BACKGROUND, false));
        assert_eq!(border.radius, TIP_RADIUS);
        // The badge and the link in the accent, the title in the palette font.
        let text = |s: &str| ui.overlay_texts.iter().find(|t| t.text == s).unwrap();
        assert_eq!(text("Tip").color, gpu_color(ACCENT, false));
        assert_eq!(text("Learn more").color, gpu_color(ACCENT, false));
        assert_eq!(text("Split the pane").font, UiFont::Palette);
        assert_eq!(text("Split the pane").color, gpu_color(DIALOG_TEXT, false));
        assert_eq!(text("Ctrl").color, gpu_color(DIALOG_TEXT, false));
        assert_eq!(text(CLOSE_GLYPH).color, gpu_color(MUTED, false));
        // Each key cap is a rounded border and a face.
        let caps = ui
            .overlay_rects
            .iter()
            .filter(|r| r.radius == TIP_CAP_RADIUS && r.color == gpu_color(BORDER, false))
            .count();
        assert_eq!(caps, 2);
    }

    #[test]
    fn a_tmux_card_is_drawn_over_its_faded_pane_under_the_overlay() {
        use crate::renderer::chrome::tmux_card::TmuxCardContent;
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..colors()
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let drawn = |detaching, hovered| {
            let content = TmuxCardContent {
                title: "work".to_owned(),
                rows: vec![("Host".to_owned(), "prod".to_owned())],
                hint: "Leaves the programs running.".to_owned(),
                detach: "Detach".to_owned(),
                detaching,
                force_exit: "Force exit".to_owned(),
            };
            let pane = area(0.0, 0.0, 800.0, 600.0);
            let card =
                TmuxCardLayout::new(PaneId(1), pane, &content, metrics, metrics, |_, text| {
                    text.chars().count() as f32 * 8.0
                });
            let mut ui = UiLayer::default();
            tmux_card(&card, hovered, &colors, false, &mut ui);
            assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
            (card, ui)
        };
        let (card, ui) = drawn(false, None);
        let backdrop = &ui.rects[0];
        assert_eq!(backdrop.size, [800.0, 600.0]);
        assert_eq!(backdrop.color[3], TMUX_BACKDROP);
        assert_eq!(ui.rects[1].position, [card.rect.x, card.rect.y]);
        assert_eq!(ui.rects[1].radius, TMUX_RADIUS);
        let background = gpu_color(DIALOG_BACKGROUND, false);
        assert_eq!(ui.rects[2].color, background);
        let text = |ui: &UiLayer, s: &str| {
            ui.texts
                .iter()
                .find(|t| t.text == s)
                .map(|t| (t.color, t.font))
                .unwrap()
        };
        let (strong, dim) = (gpu_color(DIALOG_TEXT, false), gpu_color(MUTED, false));
        assert_eq!(text(&ui, "work"), (strong, UiFont::Palette));
        assert_eq!(text(&ui, "Host"), (dim, UiFont::Chrome));
        assert_eq!(text(&ui, "prod"), (strong, UiFont::Chrome));
        // The face of each button is the second of its two rectangles.
        let face = |ui: &UiLayer, button: usize| ui.rects[4 + 2 * button].color;
        assert_eq!(face(&ui, 1), gpu_color(ACCENT, false));
        assert_ne!(face(&ui, 0), face(&ui, 1));

        let (_, hovered) = drawn(false, Some(TmuxButton::ForceExit));
        assert_ne!(face(&hovered, 0), face(&ui, 0));
        assert_eq!(face(&hovered, 1), face(&ui, 1));

        let (_, waiting) = drawn(true, Some(TmuxButton::Detach));
        assert_eq!(text(&waiting, "Detach").0, dim);
        assert_eq!(face(&waiting, 1), face(&ui, 0));
    }

    #[test]
    fn a_hovered_tip_control_is_highlighted() {
        let colors = UiColors {
            palette_text: DIALOG_TEXT,
            ..colors()
        };
        let mut layout = tip_layout();
        let mut plain = UiLayer::default();
        tip(&layout, &colors, false, &mut plain);

        layout.hovered = Some(TipHit::LearnMore);
        let mut link = UiLayer::default();
        tip(&layout, &colors, false, &mut link);
        let underline = link.overlay_rects.last().unwrap();
        assert_eq!(link.overlay_rects.len(), plain.overlay_rects.len() + 1);
        assert_eq!(underline.color, gpu_color(ACCENT, false));
        assert_eq!(underline.position[0], layout.link_text.x);

        layout.hovered = Some(TipHit::Close);
        let mut close = UiLayer::default();
        tip(&layout, &colors, false, &mut close);
        assert_eq!(close.overlay_rects.len(), plain.overlay_rects.len() + 1);
        let glyph = close
            .overlay_texts
            .iter()
            .find(|t| t.text == CLOSE_GLYPH)
            .unwrap();
        assert_eq!(glyph.color, gpu_color(DIALOG_TEXT, false));
    }

    #[test]
    fn the_hint_bar_covers_a_horizontal_tab_bar_and_the_bottom_of_a_side_one() {
        let metrics = UiMetrics {
            line_height: 20.0,
            scale: 1.0,
        };
        let colors = UiColors::uniform(Rgb { r: 0, g: 0, b: 0 });
        let drawn = |bar: Rect, lines: &[String]| {
            let mut ui = UiLayer::default();
            hint_bar(bar, lines, 1.0, metrics, &colors, false, &mut ui);
            assert!(
                ui.rects.is_empty() && ui.texts.is_empty(),
                "under the tab titles"
            );
            let strip = &ui.overlay_rects[0];
            (strip.position, strip.size, ui.overlay_texts.len())
        };
        let top = Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 30.0,
        };
        assert_eq!(drawn(top, &["help".into()]), ([0.0, 0.0], [800.0, 30.0], 1));
        let side = Rect {
            x: 0.0,
            y: 0.0,
            width: 150.0,
            height: 600.0,
        };
        let (position, size, texts) = drawn(side, &["a".into(), "b".into()]);
        assert_eq!(position[1] + size[1], side.height);
        assert!(size[1] >= 2.0 * metrics.line_height && size[1] < side.height);
        assert_eq!(texts, 2);
    }

    #[test]
    fn the_hint_bar_flashes_in_the_label_color_before_its_text_appears() {
        let mut colors = UiColors::uniform(Rgb { r: 0, g: 0, b: 0 });
        colors.hint_label_background = Rgb { r: 255, g: 0, b: 0 };
        colors.palette_text = Rgb { r: 0, g: 255, b: 0 };
        let bar = Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 30.0,
        };
        let metrics = UiMetrics {
            line_height: 20.0,
            scale: 1.0,
        };
        let drawn = |fade| {
            let mut ui = UiLayer::default();
            let lines = ["help".to_owned()];
            hint_bar(bar, &lines, fade, metrics, &colors, false, &mut ui);
            (ui.overlay_rects[0].color, ui.overlay_texts[0].color)
        };
        let black = gpu_color(Rgb { r: 0, g: 0, b: 0 }, false);
        let red = gpu_color(colors.hint_label_background, false);
        assert_eq!(drawn(0.0), (black, black));
        assert_eq!(drawn(HINT_FLASH), (red, red));
        assert_eq!(drawn(1.0), (black, gpu_color(colors.palette_text, false)));
    }

    #[test]
    fn a_search_bar_draws_its_box_field_and_controls_with_an_error_border() {
        use crate::renderer::chrome::search_bar::{SearchBarHit, SearchBarView};
        const ERROR: Rgb = Rgb { r: 90, g: 0, b: 0 };
        let colors = UiColors {
            palette_background: DIALOG_BACKGROUND,
            palette_text: DIALOG_TEXT,
            ..tab_colors()
        };
        let view = |invalid| SearchBarView {
            text: "foo(".to_owned(),
            caret: 4,
            selection: None,
            focused: true,
            placeholder: UiText::user("Search"),
            counter: UiText::user(if invalid { "Invalid regex" } else { "1/2" }),
            invalid,
            case_sensitive: false,
            regex: true,
            whole_word: false,
            zone: UiText::user("All"),
            status: UiText::user("Any"),
            filters: false,
            zone_active: false,
            status_active: false,
        };
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let layout = |invalid| {
            SearchBarLayout::new(
                PaneId(1),
                area(0.0, 30.0, 1000.0, 400.0),
                &view(invalid),
                metrics,
                |t| t.chars().count() as f32 * 8.0,
            )
        };
        let color = |c| gpu_color(c, false);
        let bar = layout(true);
        let mut ui = UiLayer::default();
        search_bar(&bar, &colors, ERROR, false, &mut ui);
        assert_eq!(ui.rects[0].position, [bar.rect.x, bar.rect.y]);
        assert_eq!(ui.rects[0].color, color(DIALOG_BACKGROUND));
        assert_eq!(ui.rects[1].position, [bar.field.x, bar.field.y]);
        // Caret, the active regex toggle, then the four border sides in the error color.
        assert_eq!(ui.rects[2].color, color(DIALOG_TEXT));
        let regex = bar
            .buttons
            .iter()
            .find(|b| b.hit == SearchBarHit::Regex)
            .expect("regex toggle");
        assert_eq!(ui.rects[3].position, [regex.rect.x, regex.rect.y]);
        assert_eq!(ui.rects[3].color, color(ACCENT));
        assert_eq!(ui.rects.len(), 8);
        assert!(ui.rects[4..].iter().all(|r| r.color == color(ERROR)));
        let text_color = |text: &str| {
            ui.texts
                .iter()
                .find(|t| t.text == text)
                .map(|t| t.color)
                .expect(text)
        };
        assert_eq!(text_color("foo("), color(DIALOG_TEXT));
        assert_eq!(text_color("Invalid regex"), color(ERROR));
        // Greyed out selectors without blocks.
        assert_eq!(text_color("All"), color(INACTIVE_TEXT));

        // A valid query has the accent border while the bar has the keyboard.
        let bar = layout(false);
        let mut ui = UiLayer::default();
        search_bar(&bar, &colors, ERROR, false, &mut ui);
        assert!(
            ui.rects[ui.rects.len() - 4..]
                .iter()
                .all(|r| r.color == color(ACCENT))
        );
        assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
    }
}
