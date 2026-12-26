//! Clipboard offers holding an image: `arboard` sets one format at a time, so a copy
//! with an image offers its PNG and its text itself, through `wl-clipboard-rs` on
//! Wayland and an `x11rb` selection owner on X11. Text-only copies stay on `arboard`.

use anyhow::Result;

use crate::renderer::graphics::{Pixels, SourceRect};

/// MIME type of the image offer.
#[cfg(target_os = "linux")]
const PNG_MIME: &str = "image/png";

/// What a copy puts in the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Text only, through `arboard`.
    Text(String),
    /// A PNG, with the text when the selection holds any.
    Image { text: Option<String>, png: Vec<u8> },
}

/// Chooses what a copy offers: exactly one image in `images` → its PNG from `encode`,
/// with the non-empty `text`; no image, several images, or an image that cannot be
/// encoded → the text only. `None` when there is nothing to copy.
pub fn content(
    text: Option<String>,
    images: &[(u32, u32)],
    encode: impl FnOnce(u32, u32) -> Option<Vec<u8>>,
) -> Option<Content> {
    let text = text.filter(|text| !text.is_empty());
    if let [(image, placement)] = images
        && let Some(png) = encode(*image, *placement)
    {
        return Some(Content::Image { text, png });
    }
    text.map(Content::Text)
}

/// The text read from the clipboard. An empty clipboard, or one without text, is not a
/// failure; any other error is logged at `level`.
pub fn text_or_log(result: Result<String, arboard::Error>, level: log::Level) -> Option<String> {
    match result {
        Ok(text) => Some(text),
        Err(error) => {
            if is_read_failure(&error) {
                log::log!(level, "clipboard read failed: {error}");
            }
            None
        }
    }
}

/// Whether `error` is a failure to read the clipboard, not just the absence of text.
fn is_read_failure(error: &arboard::Error) -> bool {
    !matches!(error, arboard::Error::ContentNotAvailable)
}

/// PNG of the part `source` (the whole image when `None`) of `pixels`. `None` when the
/// part is empty or the encoder fails.
pub fn encode_png(pixels: &Pixels, source: Option<SourceRect>) -> Option<Vec<u8>> {
    let rect = SourceRect::resolve(source, pixels.width, pixels.height)?;
    let stride = pixels.width as usize * 4;
    let mut rgba = Vec::with_capacity(rect.width as usize * rect.height as usize * 4);
    for row in rect.y..rect.y + rect.height {
        let start = row as usize * stride + rect.x as usize * 4;
        rgba.extend_from_slice(&pixels.rgba[start..start + rect.width as usize * 4]);
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, rect.width, rect.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let result = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&rgba).and(writer.finish()));
    if let Err(error) = result {
        log::warn!("PNG encoding failed: {error}");
        return None;
    }
    Some(png)
}

#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod x11;

/// Offers `png` as `image/png` in the clipboard, with `text` as UTF-8 text when given.
/// Wayland is tried first when `WAYLAND_DISPLAY` is set (compositors without the data
/// control protocol fall back to X11 through XWayland).
#[cfg(target_os = "linux")]
pub fn set_text_and_image(text: Option<String>, png: Vec<u8>) -> Result<()> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match wayland::set(text.clone(), png.clone()) {
            Ok(()) => return Ok(()),
            Err(error) => log::debug!("Wayland clipboard unavailable, trying X11: {error}"),
        }
    }
    x11::set(text, png)
}

/// Copies a PNG image through the platform clipboard API.
#[cfg(target_os = "macos")]
pub fn set_image(clipboard: &mut arboard::Clipboard, png: &[u8]) -> Result<()> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info()?;
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| anyhow::anyhow!("clipboard image is too large"))?;
    let mut buffer = vec![0; buffer_size];
    let info = reader.next_frame(&mut buffer)?;
    anyhow::ensure!(
        info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight,
        "clipboard image is not RGBA8"
    );
    buffer.truncate(info.buffer_size());
    clipboard.set_image(arboard::ImageData {
        width: usize::try_from(info.width)?,
        height: usize::try_from(info.height)?,
        bytes: buffer.into(),
    })?;
    Ok(())
}

#[cfg(test)]
mod tests;
