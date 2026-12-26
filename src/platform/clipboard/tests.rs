use std::sync::Arc;

use super::*;

fn pixels(width: u32, height: u32) -> Arc<Pixels> {
    let rgba = (0..width * height)
        .flat_map(|i| [i as u8, 0, 0, 255])
        .collect();
    Pixels::new(width, height, rgba).unwrap()
}

fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    buffer.truncate(info.buffer_size());
    (info.width, info.height, buffer)
}

#[test]
fn text_alone_takes_the_text_path() {
    let content = content(Some("hello".into()), &[], |_, _| panic!("no image"));
    assert_eq!(content, Some(Content::Text("hello".into())));
}

#[test]
fn one_image_is_offered_with_the_text() {
    let content = content(Some("hello".into()), &[(7, 3)], |image, placement| {
        assert_eq!((image, placement), (7, 3));
        Some(vec![1, 2])
    });
    assert_eq!(
        content,
        Some(Content::Image {
            text: Some("hello".into()),
            png: vec![1, 2]
        })
    );
}

#[test]
fn an_image_alone_offers_no_text() {
    let content = content(Some(String::new()), &[(7, 3)], |_, _| Some(vec![1]));
    assert_eq!(
        content,
        Some(Content::Image {
            text: None,
            png: vec![1]
        })
    );
}

#[test]
fn several_images_copy_the_text_only() {
    let content = content(Some("hi".into()), &[(7, 3), (9, 1)], |_, _| {
        panic!("no image")
    });
    assert_eq!(content, Some(Content::Text("hi".into())));
}

#[test]
fn an_image_that_cannot_be_encoded_falls_back_to_the_text() {
    let content = content(Some("hi".into()), &[(7, 3)], |_, _| None);
    assert_eq!(content, Some(Content::Text("hi".into())));
}

#[test]
fn nothing_to_copy_is_none() {
    assert_eq!(content(Some(String::new()), &[], |_, _| None), None);
    assert_eq!(content(None, &[(7, 3), (9, 1)], |_, _| None), None);
}

#[test]
fn the_text_read_is_returned() {
    let text = text_or_log(Ok("hello".into()), log::Level::Warn);
    assert_eq!(text.as_deref(), Some("hello"));
}

#[test]
fn a_read_error_gives_no_text() {
    for error in [
        arboard::Error::ContentNotAvailable,
        arboard::Error::ClipboardOccupied,
    ] {
        assert_eq!(text_or_log(Err(error), log::Level::Warn), None);
    }
}

#[test]
fn only_a_missing_text_is_not_a_read_failure() {
    assert!(!is_read_failure(&arboard::Error::ContentNotAvailable));
    assert!(is_read_failure(&arboard::Error::ClipboardOccupied));
    assert!(is_read_failure(&arboard::Error::ClipboardNotSupported));
    assert!(is_read_failure(&arboard::Error::Unknown {
        description: "lost connection".into()
    }));
}

#[test]
fn png_holds_the_whole_frame() {
    let png = encode_png(&pixels(3, 2), None).unwrap();
    let (width, height, rgba) = decode(&png);
    assert_eq!((width, height), (3, 2));
    assert_eq!(rgba, pixels(3, 2).rgba);
}

#[test]
fn png_holds_only_the_shown_part() {
    let source = SourceRect {
        x: 1,
        y: 1,
        width: 2,
        height: 1,
    };
    let png = encode_png(&pixels(3, 2), Some(source)).unwrap();
    let (width, height, rgba) = decode(&png);
    assert_eq!((width, height), (2, 1));
    assert_eq!(rgba, [4, 0, 0, 255, 5, 0, 0, 255]);
}

#[test]
fn png_of_an_empty_part_is_none() {
    let source = SourceRect {
        x: 5,
        y: 0,
        width: 2,
        height: 1,
    };
    assert_eq!(encode_png(&pixels(3, 2), Some(source)), None);
}
