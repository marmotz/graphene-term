//! The egui view of an [`Overlay`]: each one drawn by egui is shown in the common modal
//! box, and reports what the user asked with the mouse. The keys and the input method stay
//! with the window, which edits the models.

use egui::{Rect, Ui};

use crate::app::export::view::Request;
use crate::i18n::{self, Lang};
use crate::renderer::chrome::command_palette::{MAX_WIDTH, PADDING};
use crate::renderer::chrome::name_box::NameBox;
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::renderer::egui_layer::text_field::{ROW_PADDING, TEXT_PADDING, text_field};

use super::super::Overlay;

/// What the user asked of an overlay during the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OverlayAsked {
    Export(Request),
    Name(NameAsked),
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
) -> OverlayFrame {
    match overlay {
        Overlay::Export(window) => OverlayFrame {
            asked: window.show(ui, lang).map(OverlayAsked::Export),
            ime_area: None,
        },
        Overlay::Name(rename) => name_box(ui, rename, lang, preedit),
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
        text_field(ui, rename.field(), preedit)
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

#[cfg(test)]
mod tests;
