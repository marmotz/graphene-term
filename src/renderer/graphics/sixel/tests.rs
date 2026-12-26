use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn pixel(bitmap: &Bitmap, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * bitmap.width + x) * 4) as usize;
    bitmap.rgba[at..at + 4].try_into().unwrap()
}

#[test]
fn rgb_register_paints_the_set_bits_top_down() {
    // `A` = 0b000010: second row only; `~` = all six rows.
    let image = decode(b"0;1;0q#1;2;100;0;0#1A~").unwrap();
    assert_eq!((image.width, image.height), (2, 6));
    assert_eq!(pixel(&image, 0, 0), CLEAR);
    assert_eq!(pixel(&image, 0, 1), RED);
    assert_eq!(pixel(&image, 0, 2), CLEAR);
    for y in 0..6 {
        assert_eq!(pixel(&image, 1, y), RED);
    }
}

#[test]
fn hls_register_uses_the_dec_hue_origin() {
    // DEC hue 120 is red, 240 green, 0 blue.
    assert_eq!(hls_to_rgb(120, 50, 100), [255, 0, 0]);
    assert_eq!(hls_to_rgb(240, 50, 100), [0, 255, 0]);
    assert_eq!(hls_to_rgb(0, 50, 100), [0, 0, 255]);
    assert_eq!(hls_to_rgb(0, 100, 0), [255, 255, 255]);
    let image = decode(b"0;1q#3;1;240;50;100#3@").unwrap();
    assert_eq!(pixel(&image, 0, 0), GREEN);
}

#[test]
fn selecting_a_register_keeps_its_color_and_defaults_follow_the_vt340() {
    let image = decode(b"0;1q#2;2;0;100;0#5@#2@").unwrap();
    // Register 5 keeps its VT340 default (20%, 80%, 80%).
    assert_eq!(pixel(&image, 0, 0), [51, 204, 204, 255]);
    assert_eq!(pixel(&image, 1, 0), GREEN);
}

#[test]
fn repeat_draws_count_columns_and_zero_means_one() {
    let image = decode(b"0;1q#1;2;100;0;0!3@!0@").unwrap();
    assert_eq!(image.width, 4);
    for x in 0..4 {
        assert_eq!(pixel(&image, x, 0), RED);
    }
}

#[test]
fn carriage_return_and_next_line_move_the_cursor() {
    // Red top row, then `$` back over it in green on the second row, then `-` to
    // the next band.
    let image = decode(b"0;1q#1;2;100;0;0#2;2;0;100;0#1@@$#2AA-#1@").unwrap();
    assert_eq!((image.width, image.height), (2, 7));
    assert_eq!(pixel(&image, 0, 0), RED);
    assert_eq!(pixel(&image, 1, 1), GREEN);
    assert_eq!(pixel(&image, 0, 6), RED);
    assert_eq!(pixel(&image, 1, 6), CLEAR);
}

#[test]
fn raster_attributes_size_the_image() {
    // 4 x 3 raster, one painted pixel: the raster sets the size.
    let image = decode(b"0;1q\"1;1;4;3#1;2;100;0;0@").unwrap();
    assert_eq!((image.width, image.height), (4, 3));
    assert_eq!(pixel(&image, 0, 0), RED);
    assert_eq!(pixel(&image, 3, 2), CLEAR);
}

#[test]
fn raster_height_trims_the_last_band_and_drawing_beyond_extends_it() {
    // Filled background: a 2 x 4 raster trims the 6-row band to 4 rows.
    let image = decode(b"q\"1;1;2;4#1;2;100;0;0@@").unwrap();
    assert_eq!((image.width, image.height), (2, 4));
    // Pixels drawn past the raster grow the image.
    let image = decode(b"q\"1;1;1;1#1;2;100;0;0~~").unwrap();
    assert_eq!((image.width, image.height), (2, 6));
}

#[test]
fn filled_background_uses_register_zero_and_whole_bands() {
    let image = decode(b"0;0q#0;2;0;0;100#1;2;100;0;0#1@").unwrap();
    assert_eq!((image.width, image.height), (1, 6));
    assert_eq!(pixel(&image, 0, 0), RED);
    assert_eq!(pixel(&image, 0, 5), [0, 0, 255, 255]);
    // No parameter at all is the filled mode too.
    let image = decode(b"q#1;2;100;0;0@").unwrap();
    assert_eq!(pixel(&image, 0, 1), [0, 0, 0, 255]);
}

#[test]
fn transparent_background_keeps_unset_pixels_clear() {
    let image = decode(b"0;1q#1;2;100;0;0@-@").unwrap();
    assert_eq!((image.width, image.height), (1, 7));
    assert_eq!(pixel(&image, 0, 3), CLEAR);
    assert_eq!(pixel(&image, 0, 6), RED);
}

#[test]
fn line_breaks_between_commands_are_ignored() {
    let image = decode(b"0;1q#1;2;\r\n100;0;0\n#1@\r\n@").unwrap();
    assert_eq!(image.width, 2);
    assert_eq!(pixel(&image, 1, 0), RED);
}

#[test]
fn empty_or_malformed_bodies_decode_to_nothing() {
    assert_eq!(decode(b"0;1;0"), None);
    assert_eq!(decode(b"0;1q"), None);
    assert_eq!(decode(b"0;1q#1;2;100;0;0"), None);
}

#[test]
fn huge_repeats_are_clipped() {
    let image = decode(b"0;1q!99999999@").unwrap();
    assert_eq!((image.width, image.height), (MAX_SIDE, 1));
}
