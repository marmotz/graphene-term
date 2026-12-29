//! The egui drawing of the ASCII drawing of graphene, in the common modal box.

use egui::{Align2, Color32, Context, FontFamily, FontId, Sense, pos2, vec2};

use super::fonts;
use super::modal::{ModalBox, Placement};
use crate::easter_eggs::art::GRAPHENE_ART;
use crate::renderer::UiFont;
use crate::renderer::chrome::command_palette::MARGIN;
use crate::theme::palette::UiColors;

/// Space between the box edges and the drawing, in points.
const PADDING: f32 = 16.0;

/// Shows the drawing in the middle of the window, with the lines that fit its height.
/// Returns whether a mouse button was pressed, wherever it was: any press closes it.
pub fn art_box(ctx: &Context, colors: &UiColors) -> bool {
    let font = FontId::new(UiFont::Mono.size(), FontFamily::Name(fonts::GRID.into()));
    let text = colors.palette_text;
    let ink = Color32::from_rgb(text.r, text.g, text.b);
    let (line, content) = ctx.fonts_mut(|fonts| {
        let content = GRAPHENE_ART
            .iter()
            .map(|line| {
                fonts
                    .layout_no_wrap((*line).to_owned(), font.clone(), ink)
                    .size()
                    .x
            })
            .fold(0.0, f32::max);
        (fonts.row_height(&font).round().max(1.0), content.ceil())
    });
    let room = ctx.content_rect().height() - 2.0 * (MARGIN + PADDING);
    let shown = ((room / line).floor().max(0.0) as usize).min(GRAPHENE_ART.len());
    let modal = ModalBox {
        id: "art",
        width: content + 2.0 * PADDING,
        padding: PADDING as i8,
        placement: Placement::Center,
    };
    modal.show(ctx, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let size = vec2(ui.available_width(), shown as f32 * line);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter().with_clip_rect(rect);
        for (index, art) in GRAPHENE_ART.iter().take(shown).enumerate() {
            let at = pos2(rect.left(), rect.top() + index as f32 * line);
            painter.text(at, Align2::LEFT_TOP, art, font.clone(), ink);
        }
    });
    ctx.input(|input| input.pointer.any_pressed())
}

#[cfg(test)]
mod tests;
