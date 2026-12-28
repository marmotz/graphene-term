use super::*;

/// A `width` x 1 image: `width * 4` bytes.
fn pixels(width: u32) -> Arc<Pixels> {
    Pixels::new(width, 1, vec![0; width as usize * 4]).unwrap()
}

fn placement(cols: u32) -> Placement {
    Placement {
        cols,
        rows: 1,
        source: None,
        kind: PlacementKind::Internal,
        z: 0,
    }
}

#[test]
fn pixels_need_the_exact_byte_count() {
    assert!(Pixels::new(2, 2, vec![0; 16]).is_some());
    assert!(Pixels::new(2, 2, vec![0; 15]).is_none());
    assert!(Pixels::new(0, 2, vec![]).is_none());
    let (a, b) = (pixels(1), pixels(1));
    assert_ne!(a.uid(), b.uid());
}

#[test]
fn oldest_images_are_evicted_first_when_the_budget_is_exceeded() {
    let mut store = ImageStore::with_budget(40);
    assert_eq!(store.insert(1, vec![pixels(4)]), Some(vec![]));
    assert_eq!(store.insert(2, vec![pixels(4)]), Some(vec![]));
    assert_eq!(store.insert(3, vec![pixels(2)]), Some(vec![]));
    assert_eq!(store.bytes(), 40);
    // 12 more bytes: 1 then nothing else is needed (16 freed).
    assert_eq!(store.insert(4, vec![pixels(3)]), Some(vec![1]));
    assert_eq!(store.bytes(), 36);
    // 24 more bytes: 2 and 3 go, 4 is newer and stays.
    assert_eq!(store.insert(5, vec![pixels(6)]), Some(vec![2, 3]));
    assert_eq!(store.bytes(), 36);
    assert!(store.get(4).is_some() && store.get(5).is_some());
    assert_eq!(store.len(), 2);
}

#[test]
fn an_image_larger_than_the_budget_is_refused() {
    let mut store = ImageStore::with_budget(8);
    store.insert(1, vec![pixels(1)]);
    assert_eq!(store.insert(2, vec![pixels(3)]), None);
    assert_eq!(store.insert(3, vec![]), None);
    assert!(store.get(1).is_some());
}

#[test]
fn replacing_an_image_drops_its_placements_and_frees_its_bytes() {
    let mut store = ImageStore::new();
    store.insert(1, vec![pixels(4)]);
    let first = store.get(1).unwrap().generation;
    assert!(store.place(1, 3, placement(2)));
    store.insert(1, vec![pixels(2)]);
    assert_eq!(store.bytes(), 8);
    assert!(store.placement(1, 3).is_none());
    assert!(store.get(1).unwrap().generation > first);
    assert!(!store.place(9, 1, placement(1)));
}

#[test]
fn placement_zero_falls_back_to_the_lowest_placement() {
    let mut store = ImageStore::new();
    store.insert(1, vec![pixels(1)]);
    store.place(1, 7, placement(7));
    store.place(1, 4, placement(4));
    assert_eq!(store.placement(1, 0).unwrap().cols, 4);
    assert_eq!(store.placement(1, 7).unwrap().cols, 7);
    assert!(store.placement(1, 5).is_none());
    store.place(1, 0, placement(1));
    assert_eq!(store.placement(1, 0).unwrap().cols, 1);
    assert_eq!(store.placements_of(1).count(), 3);
    assert!(store.remove_placement(1, 7));
    assert!(!store.remove_placement(1, 7));
}

#[test]
fn clear_removes_everything() {
    let mut store = ImageStore::new();
    store.insert(1, vec![pixels(1)]);
    store.place(1, 1, placement(1));
    store.clear();
    assert!(store.is_empty());
    assert_eq!(store.bytes(), 0);
    assert!(store.placement(1, 1).is_none());
    // Insertion still works after a clear.
    assert_eq!(store.insert(2, vec![pixels(1)]), Some(vec![]));
}

#[test]
fn terminal_ids_count_down_from_the_top_and_skip_used_ones() {
    let mut store = ImageStore::new();
    store.insert(u32::MAX - 1, vec![pixels(1)]);
    assert_eq!(store.allocate_id(), u32::MAX);
    assert_eq!(store.allocate_id(), u32::MAX - 2);
}

#[test]
fn showing_another_frame_changes_the_generation() {
    let mut store = ImageStore::new();
    store.insert(1, vec![pixels(1), pixels(2)]);
    let before = store.get(1).unwrap().generation;
    assert!(store.set_current_frame(1, 1));
    let image = store.get(1).unwrap();
    assert!(image.generation > before);
    assert_eq!(image.frame().width, 2);
    assert!(!store.set_current_frame(1, 2));
}

/// Image 1 placed once, with frames of `gaps` milliseconds (frame `i` is `i + 1`
/// pixels wide).
fn animated(gaps: &[u32]) -> ImageStore {
    let mut store = ImageStore::new();
    store.insert(1, vec![pixels(1)]);
    store.set_gap(1, 0, gaps[0]);
    for (index, &gap) in gaps.iter().enumerate().skip(1) {
        store.add_frame(1, pixels(index as u32 + 1), gap);
    }
    store.place(1, 1, placement(1));
    store
}

fn ms(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

fn shown(store: &ImageStore) -> usize {
    store.get(1).unwrap().current
}

#[test]
fn frames_are_added_replaced_and_removed_with_their_bytes() {
    let mut store = ImageStore::new();
    store.insert(1, vec![pixels(1)]);
    assert_eq!(store.get(1).unwrap().gaps, [0]);
    assert_eq!(store.add_frame(1, pixels(2), DEFAULT_GAP), Some(1));
    assert_eq!(store.add_frame(1, pixels(3), 7), Some(2));
    assert_eq!(store.add_frame(9, pixels(1), 7), None);
    assert_eq!(store.bytes(), 24);
    assert_eq!(store.get(1).unwrap().gaps, [0, DEFAULT_GAP, 7]);

    let before = store.get(1).unwrap().generation;
    assert!(store.replace_frame(1, 1, pixels(4), None));
    assert!(store.replace_frame(1, 2, pixels(1), Some(9)));
    assert!(!store.replace_frame(1, 3, pixels(1), None));
    let image = store.get(1).unwrap();
    assert!(image.generation > before);
    assert_eq!(image.gaps, [0, DEFAULT_GAP, 9]);
    assert_eq!(store.bytes(), 24);

    store.set_current_frame(1, 2);
    assert!(store.remove_frame(1, 0));
    let image = store.get(1).unwrap();
    assert_eq!(image.frames.len(), 2);
    assert_eq!(image.current, 1);
    assert_eq!(image.frame().width, 1);
    assert_eq!(store.bytes(), 20);
    assert!(store.remove_frame(1, 1));
    assert_eq!(store.get(1).unwrap().current, 0);
    // The last frame stays.
    assert!(!store.remove_frame(1, 0));
}

#[test]
fn a_new_frame_evicts_older_images_but_never_its_own() {
    let mut store = ImageStore::with_budget(12);
    store.insert(1, vec![pixels(1)]);
    store.insert(2, vec![pixels(1)]);
    assert_eq!(store.add_frame(2, pixels(1), 5), Some(1));
    assert!(store.get(1).is_some());
    assert_eq!(store.add_frame(2, pixels(1), 5), Some(2));
    assert!(store.get(1).is_none());
    assert_eq!(store.add_frame(2, pixels(1), 5), None);
    assert!(!store.replace_frame(2, 0, pixels(2), None));
    assert_eq!(store.bytes(), 12);
}

#[test]
fn a_running_animation_shows_each_frame_for_its_gap_and_loops() {
    let mut store = animated(&[100, 50, 30]);
    let start = Instant::now();
    // Stopped: nothing plays.
    assert!(!store.advance(start));
    assert_eq!(store.next_frame_deadline(start), None);

    store.set_animation(1, Some(AnimationState::Running), None);
    assert_eq!(store.next_frame_deadline(start), Some(start));
    assert!(!store.advance(start));
    assert_eq!(store.next_frame_deadline(start), Some(ms(start, 100)));
    assert!(!store.advance(ms(start, 99)));
    assert!(store.advance(ms(start, 100)));
    assert_eq!(shown(&store), 1);
    assert_eq!(store.next_frame_deadline(start), Some(ms(start, 150)));
    assert!(store.advance(ms(start, 150)));
    assert_eq!(shown(&store), 2);
    // Back to the first frame: one loop played.
    assert!(store.advance(ms(start, 185)));
    assert_eq!(shown(&store), 0);
    assert_eq!(store.get(1).unwrap().animation.current_loop, 1);
    assert_eq!(store.next_frame_deadline(start), Some(ms(start, 280)));
}

#[test]
fn several_due_frames_are_shown_at_once_and_a_long_pause_resumes_from_now() {
    let mut store = animated(&[10, 10, 10]);
    let start = Instant::now();
    store.set_animation(1, Some(AnimationState::Running), None);
    store.advance(start);
    assert!(store.advance(ms(start, 25)));
    assert_eq!(shown(&store), 2);
    assert_eq!(store.next_frame_deadline(start), Some(ms(start, 30)));
    // Far behind: one step, then the gap from now.
    assert!(store.advance(ms(start, 10_000)));
    assert_eq!(shown(&store), 0);
    assert_eq!(store.next_frame_deadline(start), Some(ms(start, 10_010)));
}

#[test]
fn gapless_frames_are_skipped() {
    // The root frame has no gap by default.
    let mut store = animated(&[0, 20, 0, 20]);
    let start = Instant::now();
    store.set_animation(1, Some(AnimationState::Running), None);
    store.advance(start);
    assert_eq!(store.next_frame_deadline(start), Some(start));
    assert!(store.advance(start));
    assert_eq!(shown(&store), 1);
    assert!(store.advance(ms(start, 20)));
    assert_eq!(shown(&store), 3);
    assert!(store.advance(ms(start, 40)));
    assert_eq!(shown(&store), 1);

    // No frame shown for some time: nothing plays.
    let mut store = animated(&[0, 0]);
    store.set_animation(1, Some(AnimationState::Running), None);
    assert!(!store.advance(start));
    assert_eq!(store.next_frame_deadline(start), None);
}

#[test]
fn a_loop_count_stops_the_animation_on_the_first_frame() {
    let mut store = animated(&[10, 10]);
    let start = Instant::now();
    // Two loops: `v=3`.
    store.set_animation(1, Some(AnimationState::Running), Some(2));
    store.advance(start);
    for (at, frame) in [(10, 1), (20, 0), (30, 1)] {
        store.advance(ms(start, at));
        assert_eq!(shown(&store), frame, "at {at} ms");
    }
    store.advance(ms(start, 40));
    let image = store.get(1).unwrap();
    assert_eq!(image.current, 0);
    assert_eq!(image.animation.state, AnimationState::Stopped);
    assert_eq!(image.animation.current_loop, 0);
    assert_eq!(store.next_frame_deadline(ms(start, 40)), None);
    assert!(!store.advance(ms(start, 100)));
}

#[test]
fn a_loading_animation_waits_on_its_last_frame_for_more() {
    let mut store = animated(&[10, 10]);
    let start = Instant::now();
    store.set_animation(1, Some(AnimationState::Loading), None);
    store.advance(start);
    assert!(store.advance(ms(start, 10)));
    assert_eq!(shown(&store), 1);
    assert!(!store.advance(ms(start, 20)));
    assert_eq!(shown(&store), 1);
    assert_eq!(store.next_frame_deadline(ms(start, 20)), None);

    // A new frame shows as soon as it arrives.
    store.add_frame(1, pixels(3), 10);
    assert_eq!(
        store.next_frame_deadline(ms(start, 25)),
        Some(ms(start, 20))
    );
    assert!(store.advance(ms(start, 25)));
    assert_eq!(shown(&store), 2);
}

#[test]
fn stopping_keeps_the_frame_and_resets_the_loop_counter() {
    let mut store = animated(&[10, 10]);
    let start = Instant::now();
    store.set_animation(1, Some(AnimationState::Running), None);
    store.advance(start);
    store.advance(ms(start, 20));
    assert_eq!(store.get(1).unwrap().animation.current_loop, 1);
    store.set_animation(1, Some(AnimationState::Stopped), None);
    assert!(!store.advance(ms(start, 1000)));
    let image = store.get(1).unwrap();
    assert_eq!((image.current, image.animation.current_loop), (0, 0));
    assert!(!store.set_animation(9, None, None));
}

#[test]
fn picking_a_frame_restarts_its_gap_and_an_unplaced_image_does_not_play() {
    let mut store = animated(&[10, 30]);
    let start = Instant::now();
    store.set_animation(1, Some(AnimationState::Running), None);
    store.advance(start);
    store.set_current_frame(1, 1);
    assert_eq!(store.next_frame_deadline(ms(start, 5)), Some(ms(start, 5)));
    store.advance(ms(start, 5));
    assert_eq!(store.next_frame_deadline(ms(start, 5)), Some(ms(start, 35)));

    store.remove_placement(1, 1);
    assert_eq!(store.next_frame_deadline(start), None);
    assert!(!store.advance(ms(start, 1000)));
}

#[test]
fn source_rect_is_clipped_to_the_image() {
    assert_eq!(
        SourceRect::resolve(None, 4, 3),
        Some(SourceRect {
            x: 0,
            y: 0,
            width: 4,
            height: 3
        })
    );
    let rect = SourceRect {
        x: 2,
        y: 1,
        width: 10,
        height: 1,
    };
    assert_eq!(
        SourceRect::resolve(Some(rect), 4, 3),
        Some(SourceRect {
            x: 2,
            y: 1,
            width: 2,
            height: 1
        })
    );
    let outside = SourceRect { x: 4, ..rect };
    assert_eq!(SourceRect::resolve(Some(outside), 4, 3), None);
}
