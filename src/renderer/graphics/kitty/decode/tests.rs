use std::io::Write as _;

use super::*;
use crate::renderer::graphics::kitty::command::parse;

#[test]
fn raw_rgb_and_rgba_are_decoded() {
    let rgb = decode(&command("f=24,s=2,v=1"), vec![1, 2, 3, 4, 5, 6]).unwrap();
    assert_eq!((rgb.width, rgb.height), (2, 1));
    assert_eq!(rgb.rgba, [1, 2, 3, 255, 4, 5, 6, 255]);

    // Extra bytes are ignored.
    let rgba = decode(&command("f=32,s=1,v=2"), vec![9; 10]).unwrap();
    assert_eq!(rgba.rgba, [9; 8]);
}

#[test]
fn raw_data_needs_its_size_and_enough_bytes() {
    let err = decode(&command("f=32,s=2"), vec![0; 8]).unwrap_err();
    assert_eq!(err.code, "EINVAL");
    let err = decode(&command("f=32,s=2,v=2"), vec![0; 15]).unwrap_err();
    assert_eq!(err.code, "ENODATA");
    let err = decode(&command("f=32,s=100000,v=100000"), vec![0; 4]).unwrap_err();
    assert_eq!(err.code, "EFBIG");
    let err = decode(&command("f=42,s=1,v=1"), vec![0; 4]).unwrap_err();
    assert_eq!(err.code, "EINVAL");
}

#[test]
fn png_is_decoded_to_rgba_whatever_its_color_type() {
    let cases = [
        (
            png::ColorType::Rgba,
            vec![1, 2, 3, 4, 5, 6, 7, 8],
            vec![1, 2, 3, 4, 5, 6, 7, 8],
        ),
        (
            png::ColorType::Rgb,
            vec![1, 2, 3, 4, 5, 6],
            vec![1, 2, 3, 255, 4, 5, 6, 255],
        ),
        (
            png::ColorType::Grayscale,
            vec![7, 9],
            vec![7, 7, 7, 255, 9, 9, 9, 255],
        ),
        (
            png::ColorType::GrayscaleAlpha,
            vec![7, 1, 9, 2],
            vec![7, 7, 7, 1, 9, 9, 9, 2],
        ),
    ];
    for (color, data, expected) in cases {
        let pixels = decode(&command("f=100"), png_bytes(2, 1, color, &data)).unwrap();
        assert_eq!((pixels.width, pixels.height), (2, 1));
        assert_eq!(pixels.rgba, expected, "{color:?}");
    }

    let err = decode(&command("f=100"), b"not a png".to_vec()).unwrap_err();
    assert_eq!(err.code, "EINVAL");
}

#[test]
fn zlib_compressed_data_is_inflated_first() {
    let raw = decode(&command("f=24,s=1,v=1,o=z"), zlib(&[1, 2, 3])).unwrap();
    assert_eq!(raw.rgba, [1, 2, 3, 255]);

    let data = png_bytes(1, 1, png::ColorType::Rgba, &[4, 5, 6, 7]);
    let png = decode(&command("f=100,o=z"), zlib(&data)).unwrap();
    assert_eq!(png.rgba, [4, 5, 6, 7]);

    let err = decode(&command("f=24,s=1,v=1,o=z"), vec![1, 2, 3]).unwrap_err();
    assert_eq!(err.code, "EINVAL");
    let err = decode(&command("f=24,s=1,v=1,o=x"), vec![1, 2, 3]).unwrap_err();
    assert_eq!(err.code, "EINVAL");
}

fn png_bytes(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    out
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn command(control: &str) -> Command {
    parse(control.as_bytes()).unwrap().0
}
