//! An image attached to a question. It is re-encoded as PNG when added, which drops
//! the metadata of the original, and only kept in memory: it is lost with the pane.
//! No `Debug`: its content never goes to a log.

use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Most images of one question.
pub const MAX_PER_QUESTION: usize = 4;
/// Most images of one request, the earlier ones resent included. Above 20, some
/// servers refuse large images.
pub const MAX_PER_REQUEST: usize = 16;
/// Most bytes of the images of one request.
pub const MAX_REQUEST_BYTES: usize = 20 * 1024 * 1024;
/// Longest side kept: a larger image is scaled down.
pub const MAX_SIDE: u32 = 2576;
/// Most bytes of one image, once encoded.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// Largest file read.
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
/// Most pixels of an image decoded or scaled.
const MAX_SOURCE_PIXELS: u64 = 64_000_000;
/// Longest side of a thumbnail.
const THUMBNAIL_SIDE: u32 = 160;

/// Why an image is not attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageError {
    /// The model does not read images.
    NotAccepted,
    TooMany,
    TooLarge,
    /// Not a PNG file that can be read.
    Unreadable,
}

/// Pixels, four bytes each: red, green, blue, alpha.
#[derive(Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    id: u64,
    png: Arc<[u8]>,
    thumbnail: Arc<Pixels>,
}

impl Image {
    pub fn from_pixels(mut pixels: Pixels) -> Result<Self, ImageError> {
        let count = u64::from(pixels.width) * u64::from(pixels.height);
        if count > MAX_SOURCE_PIXELS {
            return Err(ImageError::TooLarge);
        }
        if count == 0 || pixels.rgba.len() as u64 != count * 4 {
            return Err(ImageError::Unreadable);
        }
        if pixels.width.max(pixels.height) > MAX_SIDE {
            pixels = scaled(&pixels, MAX_SIDE);
        }
        let mut png = encode(&pixels)?;
        // Noise compresses badly: halve it until it fits.
        while png.len() > MAX_BYTES {
            pixels = scaled(&pixels, pixels.width.max(pixels.height) / 2);
            png = encode(&pixels)?;
        }
        let thumbnail = if pixels.width.max(pixels.height) > THUMBNAIL_SIDE {
            scaled(&pixels, THUMBNAIL_SIDE)
        } else {
            pixels
        };
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Ok(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            png: png.into(),
            thumbnail: Arc::new(thumbnail),
        })
    }

    pub fn from_png(bytes: &[u8]) -> Result<Self, ImageError> {
        Self::from_pixels(decode(bytes)?)
    }

    /// Reads a PNG file, a regular one only: a pipe would block.
    pub fn from_file(path: &Path) -> Result<Self, ImageError> {
        let unreadable = |error: std::io::Error| {
            log::warn!("cannot read the dropped file: {error}");
            ImageError::Unreadable
        };
        let metadata = std::fs::metadata(path).map_err(unreadable)?;
        if !metadata.is_file() {
            return Err(ImageError::Unreadable);
        }
        if metadata.len() > MAX_FILE_BYTES {
            return Err(ImageError::TooLarge);
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| file.take(MAX_FILE_BYTES).read_to_end(&mut bytes))
            .map_err(unreadable)?;
        Self::from_png(&bytes)
    }

    /// Tells the images apart, for their textures.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The image as a PNG file.
    pub fn png(&self) -> &[u8] {
        &self.png
    }

    pub fn thumbnail(&self) -> &Pixels {
        &self.thumbnail
    }
}

fn encode(pixels: &Pixels) -> Result<Vec<u8>, ImageError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, pixels.width, pixels.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(&pixels.rgba)?;
            writer.finish()
        })
        .map_err(|error| {
            log::warn!("cannot encode the image: {error}");
            ImageError::Unreadable
        })?;
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    let unreadable = |_: png::DecodingError| ImageError::Unreadable;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(unreadable)?;
    let (width, height) = reader.info().size();
    if u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS {
        return Err(ImageError::TooLarge);
    }
    let size = reader.output_buffer_size().ok_or(ImageError::TooLarge)?;
    let mut buffer = vec![0; size];
    let info = reader.next_frame(&mut buffer).map_err(unreadable)?;
    buffer.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::GrayscaleAlpha => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
            .collect(),
        _ => return Err(ImageError::Unreadable),
    };
    Ok(Pixels {
        width: info.width,
        height: info.height,
        rgba,
    })
}

/// `pixels` with `side` as its longest side, each new pixel the mean of those it covers.
fn scaled(pixels: &Pixels, side: u32) -> Pixels {
    let longest = u64::from(pixels.width.max(pixels.height));
    let fit = |length: u32| (u64::from(length) * u64::from(side) / longest).max(1) as u32;
    let (width, height) = (fit(pixels.width), fit(pixels.height));
    let span = |index: u32, to: u32, from: u32| {
        let at = |index: u32| (u64::from(index) * u64::from(from) / u64::from(to)) as usize;
        at(index)..at(index + 1).max(at(index) + 1)
    };
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        let rows = span(y, height, pixels.height);
        for x in 0..width {
            let columns = span(x, width, pixels.width);
            let (mut sum, mut count) = ([0u64; 4], 0u64);
            for row in rows.clone() {
                let start = (row * pixels.width as usize + columns.start) * 4;
                let (covered, _) = pixels.rgba[start..start + columns.len() * 4].as_chunks::<4>();
                for pixel in covered {
                    // Weighted by alpha: a transparent pixel has no color.
                    let alpha = u64::from(pixel[3]);
                    for channel in 0..3 {
                        sum[channel] += u64::from(pixel[channel]) * alpha;
                    }
                    sum[3] += alpha;
                    count += 1;
                }
            }
            for channel in 0..3 {
                rgba.push((sum[channel] / sum[3].max(1)) as u8);
            }
            rgba.push((sum[3] / count) as u8);
        }
    }
    Pixels {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A small image, a new one at each call.
    pub fn image() -> Image {
        Image::from_pixels(flat(4, 2)).expect("an image")
    }

    fn flat(width: u32, height: u32) -> Pixels {
        Pixels {
            width,
            height,
            rgba: [10, 20, 30, 255].repeat((width * height) as usize),
        }
    }

    fn size(image: &Image) -> (u32, u32) {
        let pixels = decode(image.png()).expect("a PNG");
        (pixels.width, pixels.height)
    }

    #[test]
    fn an_image_is_kept_as_png_and_a_large_one_is_scaled_down() {
        let small = image();
        assert_eq!(size(&small), (4, 2));
        assert_ne!(small.id(), image().id());
        let large = Image::from_pixels(flat(MAX_SIDE * 2, 100)).expect("scaled");
        assert_eq!(size(&large), (MAX_SIDE, 50));
        let thumbnail = large.thumbnail();
        assert_eq!((thumbnail.width, thumbnail.height), (160, 3));
        assert_eq!(&thumbnail.rgba[..4], [10, 20, 30, 255]);
        assert!(Image::from_png(large.png()).is_ok());
    }

    #[test]
    fn what_cannot_be_read_or_is_too_large_is_refused() {
        let error = |result: Result<Image, ImageError>| result.err();
        assert_eq!(
            error(Image::from_png(b"GIF89a")),
            Some(ImageError::Unreadable)
        );
        let empty = Pixels {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert_eq!(
            error(Image::from_pixels(empty)),
            Some(ImageError::Unreadable)
        );
        let huge = Pixels {
            width: 10_000,
            height: 10_000,
            rgba: Vec::new(),
        };
        assert_eq!(error(Image::from_pixels(huge)), Some(ImageError::TooLarge));
        assert_eq!(
            error(Image::from_file(Path::new("/dev/null"))),
            Some(ImageError::Unreadable)
        );
    }

    #[test]
    fn a_png_file_is_read() {
        let path = std::env::temp_dir().join(format!("graphene-image-{}.png", std::process::id()));
        std::fs::write(&path, image().png()).expect("write");
        let read = Image::from_file(&path);
        std::fs::remove_file(&path).expect("remove");
        assert_eq!(size(&read.expect("read")), (4, 2));
    }

    #[test]
    fn a_gray_png_is_read_as_rgba() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer.write_image_data(&[7]).expect("data");
        writer.finish().expect("end");
        assert_eq!(decode(&bytes).expect("read").rgba, [7, 7, 7, 255]);
    }
}
