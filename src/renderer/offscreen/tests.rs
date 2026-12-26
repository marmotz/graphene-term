use super::*;

#[test]
fn channel_pack_uses_the_visual_shift_and_mask() {
    assert_eq!(
        Channel {
            shift: 16,
            mask: 0xff
        }
        .pack(0x80),
        0x800000
    );
    assert_eq!(
        Channel {
            shift: 24,
            mask: 0xff
        }
        .pack(0xff),
        0xff000000
    );
    assert_eq!(
        Channel {
            shift: 0,
            mask: 0x1f
        }
        .pack(0xff),
        0x1f
    );
}

#[test]
fn argb32_packs_rgba_and_bgra_rows_into_little_endian_pixels() {
    // Two pixels per row, rows padded to 12 bytes.
    let source = [
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0, 0, 0, 0, //
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0, 0, 0, 0,
    ];
    let mut out = Vec::new();
    let layout = PixelLayout::ARGB32;
    let row = layout
        .pack(&source, 2, 2, 12, wgpu::TextureFormat::Rgba8Unorm, &mut out)
        .unwrap();
    assert_eq!(row, 8);
    assert_eq!(
        out,
        [
            0x33, 0x22, 0x11, 0x44, 0x77, 0x66, 0x55, 0x88, //
            0x03, 0x02, 0x01, 0x04, 0x07, 0x06, 0x05, 0x08,
        ]
    );
    layout
        .pack(
            &source,
            2,
            2,
            12,
            wgpu::TextureFormat::Bgra8UnormSrgb,
            &mut out,
        )
        .unwrap();
    assert_eq!(&out[..8], [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
}

#[test]
fn pack_honours_big_endian_and_scanline_padding() {
    let layout = PixelLayout {
        big_endian: true,
        scanline_pad: 64,
        ..PixelLayout::ARGB32
    };
    let mut out = Vec::new();
    let row = layout
        .pack(
            &[1, 2, 3, 4],
            1,
            1,
            4,
            wgpu::TextureFormat::Rgba8Unorm,
            &mut out,
        )
        .unwrap();
    assert_eq!(row, 8);
    assert_eq!(out, [4, 1, 2, 3, 0, 0, 0, 0]);
}

#[test]
fn byte_shuffles_match_the_generic_packing() {
    let source: Vec<u8> = (0..=255).collect();
    let layouts = [
        PixelLayout::ARGB32,
        PixelLayout {
            big_endian: true,
            ..PixelLayout::ARGB32
        },
        PixelLayout {
            red: Channel {
                shift: 0,
                mask: 0xff,
            },
            blue: Channel {
                shift: 16,
                mask: 0xff,
            },
            ..PixelLayout::ARGB32
        },
    ];
    for layout in layouts {
        for (format, bgra) in [
            (wgpu::TextureFormat::Rgba8Unorm, false),
            (wgpu::TextureFormat::Bgra8Unorm, true),
        ] {
            assert!(layout.byte_order(bgra).is_some());
            let mut out = Vec::new();
            layout.pack(&source, 8, 8, 32, format, &mut out).unwrap();
            let generic: Vec<u8> = source
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|pixel| layout.pack_pixel(*pixel, bgra))
                .collect();
            assert_eq!(out, generic, "{layout:?} {format:?}");
        }
    }
}

#[test]
fn bgra_into_argb32_is_a_copy() {
    assert_eq!(PixelLayout::ARGB32.byte_order(true), Some([0, 1, 2, 3]));
    assert_eq!(PixelLayout::ARGB32.byte_order(false), Some([2, 1, 0, 3]));
}

#[test]
fn narrow_channels_use_the_generic_packing() {
    let layout = PixelLayout {
        red: Channel {
            shift: 11,
            mask: 0x1f,
        },
        green: Channel {
            shift: 5,
            mask: 0x3f,
        },
        blue: Channel {
            shift: 0,
            mask: 0x1f,
        },
        alpha: Channel { shift: 16, mask: 0 },
        ..PixelLayout::ARGB32
    };
    assert_eq!(layout.byte_order(false), None);
    let mut out = Vec::new();
    layout
        .pack(
            &[0xff, 0, 0xff, 0xff],
            1,
            1,
            4,
            wgpu::TextureFormat::Rgba8Unorm,
            &mut out,
        )
        .unwrap();
    assert_eq!(out, (0xf800u32 | 0x1f).to_le_bytes());
}

#[test]
fn pack_rejects_a_source_too_small() {
    let mut out = Vec::new();
    assert!(
        PixelLayout::ARGB32
            .pack(&[0; 7], 2, 1, 8, wgpu::TextureFormat::Rgba8Unorm, &mut out)
            .is_err()
    );
}
