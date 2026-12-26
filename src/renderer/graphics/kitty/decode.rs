//! Decoding of the transmitted data into RGBA pixels: raw RGB(A) or PNG, optionally zlib-compressed.

use std::io::{Cursor, Read};
use std::sync::Arc;

use super::MAX_DATA;
use super::command::{Command, Error};
use crate::renderer::graphics::store::Pixels;

/// Decodes the bytes of an image, as [`load`](super::load) returns them, to RGBA pixels.
pub fn decode(command: &Command, bytes: Vec<u8>) -> Result<Arc<Pixels>, Error> {
    let bytes = match command.compression {
        0 => bytes,
        b'z' => inflate(&bytes)?,
        other => {
            return Err(Error::invalid(format!(
                "unknown compression: {}",
                other as char
            )));
        }
    };
    match command.format {
        100 => decode_png(&bytes),
        24 | 32 => decode_raw(command, &bytes),
        other => Err(Error::invalid(format!("unknown format: {other}"))),
    }
}

pub(super) fn inflate(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(bytes)
        .take(MAX_DATA as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|err| Error::invalid(format!("bad zlib data: {err}")))?;
    if out.len() > MAX_DATA {
        return Err(Error::too_big());
    }
    Ok(out)
}

pub(super) fn decode_png(bytes: &[u8]) -> Result<Arc<Pixels>, Error> {
    let bad = |err: png::DecodingError| Error::invalid(format!("bad PNG data: {err}"));
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: MAX_DATA });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = reader.output_buffer_size().ok_or_else(Error::too_big)?;
    if size > MAX_DATA {
        return Err(Error::too_big());
    }
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(bad)?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => rgb_to_rgba(&buf),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Indexed => return Err(Error::invalid("unexpanded PNG palette")),
    };
    Pixels::new(info.width, info.height, rgba).ok_or_else(|| Error::invalid("empty PNG image"))
}

pub(super) fn rgb_to_rgba(rgb: &[u8]) -> Vec<u8> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect()
}

pub(super) fn decode_raw(command: &Command, bytes: &[u8]) -> Result<Arc<Pixels>, Error> {
    let (width, height) = (command.width, command.height);
    if width == 0 || height == 0 {
        return Err(Error::invalid(
            "the image width and height (s, v) are required",
        ));
    }
    let channels = if command.format == 24 { 3 } else { 4 };
    let needed = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(channels))
        .filter(|&needed| needed <= MAX_DATA)
        .ok_or_else(Error::too_big)?;
    if bytes.len() < needed {
        return Err(Error::new(
            "ENODATA",
            format!(
                "insufficient image data: {} bytes, {needed} needed",
                bytes.len()
            ),
        ));
    }
    let bytes = &bytes[..needed];
    let rgba = if channels == 4 {
        bytes.to_vec()
    } else {
        rgb_to_rgba(bytes)
    };
    Pixels::new(width, height, rgba).ok_or_else(|| Error::invalid("empty image"))
}

#[cfg(test)]
mod tests;
