use super::*;

fn overlaps(a: Region, b: Region) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

#[test]
fn regions_do_not_overlap_and_stay_in_the_page() {
    let mut page = ShelfAllocator::new(64);
    let mut regions = Vec::new();
    for (w, h) in [(10, 12), (7, 12), (10, 20), (5, 5), (12, 12), (30, 8)] {
        regions.push(page.allocate(w, h).expect("room left"));
    }
    for (i, a) in regions.iter().enumerate() {
        assert!(a.x + a.width < 64 && a.y + a.height < 64, "{a:?}");
        for b in &regions[i + 1..] {
            assert!(!overlaps(*a, *b), "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn regions_keep_a_gutter() {
    let mut page = ShelfAllocator::new(64);
    let a = page.allocate(10, 10).unwrap();
    let b = page.allocate(10, 10).unwrap();
    assert_eq!((a.x, a.y), (GUTTER, GUTTER));
    assert_eq!(b.x, a.x + a.width + 2 * GUTTER);
    assert_eq!(b.y, a.y);
}

#[test]
fn small_glyphs_reuse_a_taller_shelf() {
    let mut page = ShelfAllocator::new(64);
    let tall = page.allocate(10, 20).unwrap();
    let small = page.allocate(10, 8).unwrap();
    assert_eq!(small.y, tall.y);
}

#[test]
fn full_page_refuses_then_reset_frees_it() {
    let mut page = ShelfAllocator::new(32);
    let mut count = 0;
    while page.allocate(8, 8).is_some() {
        count += 1;
    }
    // 10x10 slots with the gutter: 3 per shelf, 3 shelves.
    assert_eq!(count, 9);
    page.reset();
    assert_eq!(
        page.allocate(8, 8),
        Some(Region {
            x: GUTTER,
            y: GUTTER,
            width: 8,
            height: 8
        })
    );
}

#[test]
fn glyph_larger_than_the_page_is_refused() {
    let mut page = ShelfAllocator::new(16);
    assert_eq!(page.allocate(15, 4), None);
    assert_eq!(page.allocate(4, 15), None);
    assert!(page.allocate(14, 14).is_some());
}

#[test]
fn atlas_pages_are_independent() {
    let mut atlas = Atlas::new(16);
    assert!(atlas.allocate(Page::Mask, 14, 14).is_some());
    assert_eq!(atlas.allocate(Page::Mask, 1, 1), None);
    assert!(atlas.allocate(Page::Color, 14, 14).is_some());
    atlas.reset();
    assert!(atlas.allocate(Page::Mask, 14, 14).is_some());
    assert!(atlas.allocate(Page::Color, 14, 14).is_some());
}

#[test]
fn bytes_per_pixel_match_the_page_formats() {
    assert_eq!(Page::Mask.bytes_per_pixel(), 1);
    assert_eq!(Page::Color.bytes_per_pixel(), 4);
}
