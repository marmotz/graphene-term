//! The egui view of an [`Overlay`]: each one drawn by egui is shown in the common modal
//! box, and reports what the user asked with the mouse. The keys and the input method stay
//! with the window, which edits the models.

use egui::{Rect, Ui};

use crate::app::export::view::Request;
use crate::i18n::{self, Lang};
use crate::renderer::chrome::command_palette::{CommandPalette, MAX_WIDTH, PADDING};
use crate::renderer::chrome::name_box::NameBox;
use crate::renderer::egui_layer::command_palette::{PaletteClick, command_palette};
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::snippet_box::{WIDTH, snippet_box};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::renderer::egui_layer::text_field::{ROW_PADDING, TEXT_PADDING, text_field};
use crate::snippets::fill::SnippetFill;
use crate::theme::palette::{Palette, UiColors};

use super::super::Overlay;

/// What the user asked of an overlay during the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OverlayAsked {
    Export(Request),
    Name(NameAsked),
    Palette(PaletteAsked),
    Snippet(SnippetAsked),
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
) -> OverlayFrame {
    match overlay {
        Overlay::Export(window) => OverlayFrame {
            asked: window.show(ui, lang).map(OverlayAsked::Export),
            ime_area: None,
        },
        Overlay::Name(rename) => name_box(ui, rename, lang, preedit),
        Overlay::Palette { palette, .. } => palette_box(ui, palette, lang, preedit, &colors.ui),
        Overlay::SnippetPopup(fill) => snippet_popup(ui, fill, lang, preedit, colors),
        _ => OverlayFrame::default(),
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
        text_field(ui, rename.field(), preedit, "")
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
) -> OverlayFrame {
    let modal = ModalBox {
        id: "palette",
        width: MAX_WIDTH,
        // The line above the foot goes across the box: the view pads its own parts.
        padding: 0,
        placement: Placement::Top,
    };
    let shown = modal.show(ui.ctx(), |ui| {
        command_palette(ui, palette, preedit, lang, colors)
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
