//! The egui view of an [`Overlay`]: each box is shown in the common modal box, and
//! reports what the user asked with the mouse; the context menu is only painted. The keys
//! and the input method stay with the window, which edits the models.

use egui::{Rect, Ui};

use crate::app::export::view::Request;
use crate::app::history;
use crate::app::onboarding::view::Request as OnboardingRequest;
use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input::platform::Platform;
use crate::renderer::chrome::command_palette::{CommandPalette, MAX_WIDTH, PADDING};
use crate::renderer::chrome::dialog::DialogContent;
use crate::renderer::chrome::name_box::NameBox;
use crate::renderer::chrome::watch_box::{WatchBox, WatchField};
use crate::renderer::egui_layer::art_box::art_box;
use crate::renderer::egui_layer::command_palette::{PaletteClick, command_palette};
use crate::renderer::egui_layer::context_menu::context_menu;
use crate::renderer::egui_layer::dialog_box::{DialogClick, dialog_box};
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::snippet_box::{WIDTH, snippet_box};
use crate::renderer::egui_layer::text::{Shown, Style, Texts};
use crate::renderer::egui_layer::text_field::{
    ROW_PADDING, TEXT_PADDING, field_with_caret, text_area, text_field,
};
use crate::renderer::frame::redact::ScreenMask;
use crate::snippets::fill::SnippetFill;
use crate::theme::palette::{Palette, UiColors};

use super::super::Overlay;

/// What the user asked of an overlay during the frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum OverlayAsked {
    Export(Request),
    Onboarding(OnboardingRequest),
    History(history::view::Ask),
    Name(NameAsked),
    Watch(WatchAsked),
    Palette(PaletteAsked),
    Snippet(SnippetAsked),
    Dialog(DialogClick),
    /// A press while the ASCII drawing is shown.
    CloseArt,
}

/// What the user asked of the box filling a snippet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SnippetAsked {
    /// A click beside the box.
    Cancel,
    /// A click on a value, at this byte offset of it if any.
    Value { param: usize, offset: Option<usize> },
}

/// What the user asked of the command palette with the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaletteAsked {
    /// A click beside the box.
    Close,
    Click(PaletteClick),
    /// The wheel turned by these rows.
    Scroll(isize),
}

/// What the user asked of the name box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NameAsked {
    /// A click beside the box.
    Cancel,
    /// A click in the field, at this byte offset of its text.
    Caret(usize),
}

/// What the user asked of the box of a watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WatchAsked {
    /// A click beside the box.
    Cancel,
    /// A click in a field, at this byte offset of its text.
    Caret(WatchField, usize),
}

/// What a frame of an overlay gave.
#[derive(Debug, Default)]
pub(super) struct OverlayFrame {
    pub asked: Option<OverlayAsked>,
    /// Where the input method places its candidate window, in points, for an overlay
    /// with a text field.
    pub ime_area: Option<Rect>,
}

/// Draws `overlay` when egui draws it, `preedit` being the text composed by the input
/// method.
pub(super) fn show(
    ui: &mut Ui,
    overlay: &mut Overlay,
    lang: Lang,
    preedit: Option<&str>,
    colors: &Palette,
    mask: ScreenMask<'_>,
) -> OverlayFrame {
    match overlay {
        Overlay::Export(window) => OverlayFrame {
            asked: window.show(ui, lang).map(OverlayAsked::Export),
            ime_area: None,
        },
        Overlay::Onboarding(window) => OverlayFrame {
            asked: window.show(ui, lang, colors).map(OverlayAsked::Onboarding),
            ime_area: None,
        },
        Overlay::History(window) => {
            let frame = history::view::show(ui, window, lang, preedit);
            OverlayFrame {
                asked: frame.asked.map(OverlayAsked::History),
                ime_area: frame.ime_area,
            }
        }
        Overlay::Name(rename) => name_box(ui, rename, lang, preedit),
        Overlay::Watch(watch) => watch_box(ui, watch, lang, preedit),
        Overlay::Palette { palette, .. } => {
            palette_box(ui, palette, lang, preedit, &colors.ui, mask)
        }
        Overlay::SnippetPopup(fill) => snippet_popup(ui, fill, lang, preedit, colors),
        Overlay::Confirm(confirm) => {
            dialog(ui, &DialogContent::confirm(confirm, lang), lang, &colors.ui)
        }
        Overlay::SshMode(request) => {
            dialog(ui, &DialogContent::ssh(request, lang), lang, &colors.ui)
        }
        Overlay::Guard(request) => {
            dialog(ui, &DialogContent::guard(request, lang), lang, &colors.ui)
        }
        Overlay::RerunDirectory(request) => dialog(
            ui,
            &DialogContent::rerun_directory(request, lang),
            lang,
            &colors.ui,
        ),
        Overlay::ReplaceLayout(name) => dialog(
            ui,
            &DialogContent::replace_layout(name, lang),
            lang,
            &colors.ui,
        ),
        Overlay::Art => OverlayFrame {
            asked: art_box(ui.ctx(), &colors.ui).then_some(OverlayAsked::CloseArt),
            ime_area: None,
        },
        // The window handles its keys and its pointer: nothing is asked.
        Overlay::Menu(menu) => {
            context_menu(ui.ctx(), menu, &colors.ui);
            OverlayFrame::default()
        }
    }
}

/// A dialog in the middle of the window.
fn dialog(ui: &mut Ui, content: &DialogContent, lang: Lang, colors: &UiColors) -> OverlayFrame {
    OverlayFrame {
        asked: dialog_box(ui.ctx(), content, lang, colors).map(OverlayAsked::Dialog),
        ime_area: None,
    }
}

/// The box asking for a name: its heading above its field.
fn name_box(ui: &mut Ui, rename: &NameBox, lang: Lang, preedit: Option<&str>) -> OverlayFrame {
    let modal = ModalBox {
        id: "name",
        width: MAX_WIDTH,
        padding: PADDING as i8,
        placement: Placement::Top,
    };
    let shown = modal.show(ui.ctx(), |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.add_space(ROW_PADDING);
        ui.horizontal(|ui| {
            ui.add_space(TEXT_PADDING);
            ui.show_label(i18n::text(lang, &rename.heading()).weak());
        });
        ui.add_space(2.0 * ROW_PADDING);
        let field = text_field(ui, rename.field(), preedit, rename.placeholder());
        if let Some((hint, refused)) = rename.hint() {
            ui.add_space(2.0 * ROW_PADDING);
            ui.horizontal(|ui| {
                ui.add_space(TEXT_PADDING);
                let text = i18n::text(lang, &hint).small();
                ui.show_label(if refused {
                    text.color(ui.visuals().error_fg_color)
                } else {
                    text.weak()
                });
            });
            ui.add_space(ROW_PADDING);
        }
        field
    });
    let asked = if shown.closed {
        Some(NameAsked::Cancel)
    } else {
        shown.inner.clicked.map(NameAsked::Caret)
    };
    OverlayFrame {
        asked: asked.map(OverlayAsked::Name),
        ime_area: Some(shown.inner.ime_area),
    }
}

/// The box asking what to watch: two labelled fields, the help of the patterns, why it
/// refused and the keys.
fn watch_box(ui: &mut Ui, watch: &WatchBox, lang: Lang, preedit: Option<&str>) -> OverlayFrame {
    let modal = ModalBox {
        id: "watch",
        width: MAX_WIDTH,
        padding: PADDING as i8,
        placement: Placement::Top,
    };
    let shown = modal.show(ui.ctx(), |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let line = |ui: &mut Ui, text: Shown| {
            ui.horizontal(|ui| {
                ui.add_space(TEXT_PADDING);
                ui.show_label(text);
            });
        };
        let message = |msg: TerminalMsg| i18n::text(lang, &Msg::Terminal(msg));
        ui.add_space(ROW_PADDING);
        line(ui, message(TerminalMsg::WatchBoxTitle).strong());
        let mut clicked = None;
        let mut ime_area = None;
        for (field, label) in [
            (WatchField::Directory, TerminalMsg::WatchBoxDirectory),
            (WatchField::Patterns, TerminalMsg::WatchBoxPatterns),
        ] {
            ui.add_space(3.0 * ROW_PADDING);
            line(ui, message(label).weak());
            ui.add_space(ROW_PADDING);
            let active = watch.active() == field;
            let model = watch.field(field);
            let preedit = preedit.filter(|_| active);
            let drawn = match field {
                WatchField::Directory => field_with_caret(ui, model, preedit, "", active),
                WatchField::Patterns => text_area(ui, model, preedit, active),
            };
            if let Some(at) = drawn.clicked {
                clicked = Some((field, at));
            }
            if active {
                ime_area = Some(drawn.ime_area);
            }
        }
        ui.add_space(ROW_PADDING);
        line(
            ui,
            message(TerminalMsg::WatchBoxPatternsHint).small().weak(),
        );
        if let Some(error) = watch.error() {
            ui.add_space(2.0 * ROW_PADDING);
            let text = i18n::text(lang, &error).small();
            line(ui, text.color(ui.visuals().error_fg_color));
        }
        ui.add_space(3.0 * ROW_PADDING);
        let modifier = match Platform::current() {
            Platform::Linux => "Ctrl",
            Platform::Mac => "Cmd",
        };
        let keys = TerminalMsg::WatchBoxKeys {
            modifier: modifier.to_owned(),
        };
        line(ui, message(keys).small().weak());
        ui.add_space(ROW_PADDING);
        (clicked, ime_area)
    });
    let (clicked, ime_area) = shown.inner;
    let asked = if shown.closed {
        Some(WatchAsked::Cancel)
    } else {
        clicked.map(|(field, at)| WatchAsked::Caret(field, at))
    };
    OverlayFrame {
        asked: asked.map(OverlayAsked::Watch),
        ime_area,
    }
}

/// The box filling the parameters of a snippet, near the top of the window.
fn snippet_popup(
    ui: &mut Ui,
    fill: &SnippetFill,
    lang: Lang,
    preedit: Option<&str>,
    palette: &Palette,
) -> OverlayFrame {
    let modal = ModalBox {
        id: "snippet",
        width: WIDTH,
        padding: PADDING as i8,
        placement: Placement::Top,
    };
    let shown = modal.show(ui.ctx(), |ui| snippet_box(ui, fill, preedit, lang, palette));
    let asked = if shown.closed {
        Some(SnippetAsked::Cancel)
    } else {
        shown
            .inner
            .clicked
            .map(|(param, offset)| SnippetAsked::Value { param, offset })
    };
    OverlayFrame {
        asked: asked.map(OverlayAsked::Snippet),
        ime_area: Some(shown.inner.ime_area),
    }
}

/// The command palette, near the top of the window.
fn palette_box(
    ui: &mut Ui,
    palette: &CommandPalette,
    lang: Lang,
    preedit: Option<&str>,
    colors: &UiColors,
    mask: ScreenMask<'_>,
) -> OverlayFrame {
    let modal = ModalBox {
        id: "palette",
        width: MAX_WIDTH,
        // The line above the foot goes across the box: the view pads its own parts.
        padding: 0,
        placement: Placement::Top,
    };
    let shown = modal.show(ui.ctx(), |ui| {
        command_palette(ui, palette, preedit, lang, colors, mask)
    });
    let frame = shown.inner;
    let asked = if shown.closed {
        Some(PaletteAsked::Close)
    } else if let Some(click) = frame.clicked {
        Some(PaletteAsked::Click(click))
    } else {
        (frame.scroll != 0).then_some(PaletteAsked::Scroll(frame.scroll))
    };
    OverlayFrame {
        asked: asked.map(OverlayAsked::Palette),
        ime_area: Some(frame.ime_area),
    }
}

#[cfg(test)]
mod tests;
