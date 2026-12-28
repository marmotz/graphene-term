use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;

use super::*;

fn setup(
    columns: usize,
    lines: usize,
) -> (Arc<Mutex<ImageStore>>, StoreHandler, Term<VoidListener>) {
    let store = Arc::new(Mutex::new(ImageStore::new()));
    let mut handler = StoreHandler::new(store.clone());
    handler.set_cell_size(10, 20);
    let term = Term::new(
        Config::default(),
        &TermSize::new(columns, lines),
        VoidListener,
    );
    (store, handler, term)
}

fn image_cells(term: &Term<VoidListener>, line: i32) -> Vec<Option<ImageCell>> {
    placeholder::row_cells(&term.grid()[Line(line)][..])
}

#[test]
fn sixel_is_stored_padded_to_whole_cells_and_placed_at_the_cursor() {
    let (store, mut handler, mut term) = setup(10, 5);
    term.grid_mut().cursor.point = Point::new(Line(1), Column(3));
    // 15 x 30 px raster, transparent background, top-left pixel red.
    handler.image(
        &mut term,
        Image::Sixel(b"0;1q\"1;1;15;30#1;2;100;0;0@".to_vec()),
    );

    let store = lock(&store);
    let id = store.ids().next().expect("one image");
    let frame = store.get(id).unwrap().frame().clone();
    assert_eq!((frame.width, frame.height), (20, 40));
    assert_eq!(&frame.rgba[..4], &[255, 0, 0, 255]);
    assert_eq!(&frame.rgba[frame.rgba.len() - 4..], &[0, 0, 0, 0]);
    let placement = store.placement(id, SIXEL_PLACEMENT).unwrap();
    assert_eq!((placement.cols, placement.rows), (2, 2));
    assert_eq!(placement.kind, PlacementKind::Internal);

    let cell = |row, col| {
        Some(ImageCell {
            image: id,
            placement: SIXEL_PLACEMENT,
            row,
            col,
        })
    };
    assert_eq!(image_cells(&term, 1)[3..6], [cell(0, 0), cell(0, 1), None]);
    assert_eq!(image_cells(&term, 2)[3..6], [cell(1, 0), cell(1, 1), None]);
    assert_eq!(image_cells(&term, 1)[2], None);
    // The cursor ends on the line below the image, at its first column.
    assert_eq!(term.grid().cursor.point, Point::new(Line(3), Column(3)));
}

#[test]
fn sixel_at_the_bottom_scrolls_the_screen() {
    let (_, mut handler, mut term) = setup(10, 3);
    term.grid_mut().cursor.point = Point::new(Line(2), Column(0));
    // 10 x 30 px: one column, two rows.
    handler.image(&mut term, Image::Sixel(b"q\"1;1;10;30#1@".to_vec()));
    assert!(image_cells(&term, 0)[0].is_some());
    assert!(image_cells(&term, 1)[0].is_some());
    assert!(image_cells(&term, -1)[0].is_none());
    assert_eq!(term.grid().cursor.point, Point::new(Line(2), Column(0)));
}

#[test]
fn sixels_get_distinct_images() {
    let (store, mut handler, mut term) = setup(10, 5);
    handler.image(&mut term, Image::Sixel(b"q#1@".to_vec()));
    handler.image(&mut term, Image::Sixel(b"q#1@".to_vec()));
    assert_eq!(lock(&store).len(), 2);
    assert_eq!(term.grid().cursor.point, Point::new(Line(2), Column(0)));
}

#[test]
fn sixel_without_pixels_changes_nothing() {
    let (store, mut handler, mut term) = setup(10, 5);
    handler.image(&mut term, Image::Sixel(b"0;1q".to_vec()));
    assert!(lock(&store).is_empty());
    assert_eq!(term.grid().cursor.point, Point::new(Line(0), Column(0)));
    assert!(handler.take_replies().is_none());
}

#[test]
fn reset_clears_the_store() {
    let store = Arc::new(Mutex::new(ImageStore::new()));
    lock(&store).insert(1, vec![Pixels::new(1, 1, vec![0; 4]).unwrap()]);
    let mut term = Term::new(Config::default(), &TermSize::new(4, 2), VoidListener);
    let mut handler = StoreHandler::new(store.clone());
    handler.reset(&mut term);
    assert!(lock(&store).is_empty());
}
