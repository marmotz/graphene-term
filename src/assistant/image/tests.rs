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
