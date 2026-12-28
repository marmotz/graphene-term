//! The textures of the images shown in the panel, freed once they are no longer drawn.

use std::collections::HashMap;

use egui::{ColorImage, TextureHandle, TextureOptions, Ui, vec2};

use crate::assistant::image::Image;

/// Largest size of a thumbnail on screen, in points.
const WIDTH: f32 = 112.0;
const HEIGHT: f32 = 56.0;

#[derive(Default)]
pub struct Thumbnails {
    /// By image, with whether it was drawn in this frame.
    textures: HashMap<u64, (TextureHandle, bool)>,
}

impl Thumbnails {
    pub fn show(&mut self, ui: &mut Ui, image: &Image) {
        let (texture, shown) = self.textures.entry(image.id()).or_insert_with(|| {
            let pixels = image.thumbnail();
            let size = [pixels.width as usize, pixels.height as usize];
            let color = ColorImage::from_rgba_unmultiplied(size, &pixels.rgba);
            let name = format!("assistant_image_{}", image.id());
            let texture = ui.ctx().load_texture(name, color, TextureOptions::LINEAR);
            (texture, false)
        });
        *shown = true;
        let size = texture.size_vec2();
        let scale = (WIDTH / size.x).min(HEIGHT / size.y).min(1.0);
        ui.add(egui::Image::new((texture.id(), vec2(size.x, size.y) * scale)).corner_radius(4));
    }

    /// The images of a message, side by side.
    pub fn row(&mut self, ui: &mut Ui, images: &[Image]) {
        if !images.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for image in images {
                    self.show(ui, image);
                }
            });
        }
    }

    /// Ends a frame.
    pub fn keep_shown(&mut self) {
        self.textures.retain(|_, (_, shown)| std::mem::take(shown));
    }
}
