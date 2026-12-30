use super::*;

fn set(state: ProgressState, value: Option<u8>) -> Option<ProgressReport> {
    Some(ProgressReport::Set { state, value })
}

#[test]
fn parses_each_state() {
    assert_eq!(parse_progress(b"9;4;0"), Some(ProgressReport::Clear));
    assert_eq!(parse_progress(b"9;4;0;50"), Some(ProgressReport::Clear));
    assert_eq!(
        parse_progress(b"9;4;1;42"),
        set(ProgressState::Normal, Some(42))
    );
    assert_eq!(
        parse_progress(b"9;4;2;7"),
        set(ProgressState::Error, Some(7))
    );
    assert_eq!(
        parse_progress(b"9;4;3"),
        set(ProgressState::Indeterminate, None)
    );
    assert_eq!(parse_progress(b"9;4;4"), set(ProgressState::Paused, None));
}

#[test]
fn value_is_capped_and_non_numbers_are_missing() {
    assert_eq!(
        parse_progress(b"9;4;1;100"),
        set(ProgressState::Normal, Some(100))
    );
    assert_eq!(
        parse_progress(b"9;4;1;101"),
        set(ProgressState::Normal, Some(100))
    );
    assert_eq!(
        parse_progress(b"9;4;1;99999999999999999999999"),
        set(ProgressState::Normal, Some(100))
    );
    assert_eq!(
        parse_progress(b"9;4;1;0"),
        set(ProgressState::Normal, Some(0))
    );
    for value in [
        &b"9;4;1;"[..],
        b"9;4;1;x",
        b"9;4;1;-5",
        b"9;4;1;5%",
        b"9;4;1",
    ] {
        assert_eq!(
            parse_progress(value),
            set(ProgressState::Normal, None),
            "{}",
            String::from_utf8_lossy(value)
        );
    }
    assert_eq!(
        parse_progress(b"9;4;1;30;extra"),
        set(ProgressState::Normal, Some(30))
    );
}

#[test]
fn unknown_or_missing_state_is_ignored() {
    for payload in [
        &b"9;4"[..],
        b"9;4;",
        b"9;4;5",
        b"9;4;x;1",
        b"9;4;11",
        b"9;44;1",
    ] {
        assert_eq!(
            parse_progress(payload),
            None,
            "{}",
            String::from_utf8_lossy(payload)
        );
    }
}

#[test]
fn other_osc_are_not_progress() {
    for payload in [&b"9;hello"[..], b"9;9;/home", b"0;title", b"777;notify;a;b"] {
        assert_eq!(parse_progress(payload), None);
    }
}

fn report(state: ProgressState, value: Option<u8>) -> ProgressReport {
    ProgressReport::Set { state, value }
}

#[test]
fn apply_sets_and_clears() {
    let now = Instant::now();
    let progress = Progress::apply(None, report(ProgressState::Normal, Some(40)), now).unwrap();
    assert_eq!(
        progress,
        Progress {
            state: ProgressState::Normal,
            value: 40,
            updated: now
        }
    );
    assert_eq!(
        Progress::apply(Some(progress), ProgressReport::Clear, now),
        None
    );
    assert_eq!(Progress::apply(None, ProgressReport::Clear, now), None);
}

#[test]
fn normal_without_value_is_zero() {
    let now = Instant::now();
    let current = Progress::apply(None, report(ProgressState::Normal, Some(70)), now);
    let progress = Progress::apply(current, report(ProgressState::Normal, None), now);
    assert_eq!(progress.unwrap().value, 0);
}

#[test]
fn error_and_pause_without_value_keep_the_previous_one() {
    let now = Instant::now();
    let current = Progress::apply(None, report(ProgressState::Normal, Some(60)), now);
    for state in [ProgressState::Error, ProgressState::Paused] {
        let progress = Progress::apply(current, report(state, None), now).unwrap();
        assert_eq!((progress.state, progress.value), (state, 60));
        let progress = Progress::apply(current, report(state, Some(10)), now).unwrap();
        assert_eq!((progress.state, progress.value), (state, 10));
        let progress = Progress::apply(None, report(state, None), now).unwrap();
        assert_eq!(progress.value, 0);
    }
}

#[test]
fn indeterminate_ignores_its_value() {
    let now = Instant::now();
    let current = Progress::apply(None, report(ProgressState::Normal, Some(25)), now);
    let progress =
        Progress::apply(current, report(ProgressState::Indeterminate, Some(90)), now).unwrap();
    assert_eq!(progress.state, ProgressState::Indeterminate);
    assert_eq!(progress.value, 25);
}

#[test]
fn apply_refreshes_the_time() {
    let start = Instant::now();
    let later = start + Duration::from_secs(5);
    let current = Progress::apply(None, report(ProgressState::Normal, Some(1)), start);
    let progress = Progress::apply(current, report(ProgressState::Normal, Some(2)), later).unwrap();
    assert_eq!(progress.updated, later);
}

#[test]
fn expires_after_the_timeout() {
    let start = Instant::now();
    let progress = Progress::apply(None, report(ProgressState::Normal, Some(1)), start).unwrap();
    assert!(progress.live(start));
    assert!(progress.live(start + PROGRESS_TIMEOUT - Duration::from_millis(1)));
    assert!(!progress.live(start + PROGRESS_TIMEOUT));
    // A clock earlier than the update keeps it live.
    assert!(progress.live(start.checked_sub(Duration::from_secs(1)).unwrap_or(start)));
    assert_eq!(progress.expires_at(), start + PROGRESS_TIMEOUT);
    assert!(!progress.live(progress.expires_at()));
}

#[test]
fn indeterminate_offset_loops_over_the_period() {
    assert_eq!(indeterminate_offset(Duration::ZERO), 0.0);
    assert_eq!(indeterminate_offset(INDETERMINATE_PERIOD / 2), 0.5);
    assert_eq!(indeterminate_offset(INDETERMINATE_PERIOD), 0.0);
    let later = indeterminate_offset(INDETERMINATE_PERIOD * 3 + INDETERMINATE_PERIOD / 4);
    assert_eq!(later, 0.25);
    let offset = indeterminate_offset(INDETERMINATE_PERIOD - Duration::from_nanos(1));
    assert!((0.0..1.0).contains(&offset));
}

#[test]
fn view_keeps_the_state_and_value_without_offset_when_still() {
    let progress = Progress {
        state: ProgressState::Paused,
        value: 40,
        updated: Instant::now(),
    };
    let view = ProgressView::new(progress, INDETERMINATE_PERIOD / 2);
    assert_eq!(
        view,
        ProgressView {
            state: ProgressState::Paused,
            value: 40,
            offset: 0.0,
        }
    );
}

#[test]
fn view_of_an_indeterminate_progress_has_the_animated_offset() {
    let progress = Progress {
        state: ProgressState::Indeterminate,
        value: 0,
        updated: Instant::now(),
    };
    assert_eq!(
        ProgressView::new(progress, INDETERMINATE_PERIOD / 2).offset,
        0.5
    );
}

fn view(state: ProgressState, value: u8, offset: f32) -> ProgressView {
    ProgressView {
        state,
        value,
        offset,
    }
}

#[test]
fn bar_thickness_is_two_logical_pixels_rounded() {
    assert_eq!(bar_thickness(1.0), 2.0);
    assert_eq!(bar_thickness(1.5), 3.0);
    assert_eq!(bar_thickness(2.0), 4.0);
    assert_eq!(bar_thickness(0.2), 1.0);
}

#[test]
fn bottom_band_sits_on_the_bottom_edge() {
    let area = Rect {
        x: 10.0,
        y: 20.0,
        width: 100.0,
        height: 30.0,
    };
    assert_eq!(
        bottom_band(area, 2.0),
        Rect {
            x: 10.0,
            y: 48.0,
            width: 100.0,
            height: 2.0,
        }
    );
    assert_eq!(bottom_band(area, 50.0).height, 30.0);
}

#[test]
fn filled_span_follows_the_value() {
    for state in [
        ProgressState::Normal,
        ProgressState::Error,
        ProgressState::Paused,
    ] {
        assert_eq!(filled_span(10.0, 200.0, view(state, 0, 0.0)), (10.0, 0.0));
        assert_eq!(filled_span(10.0, 200.0, view(state, 25, 0.0)), (10.0, 50.0));
        assert_eq!(
            filled_span(10.0, 200.0, view(state, 100, 0.0)),
            (10.0, 200.0)
        );
    }
}

#[test]
fn indeterminate_segment_crosses_the_bar() {
    let indeterminate = |offset| view(ProgressState::Indeterminate, 0, offset);
    // Entering: nothing shown yet.
    assert_eq!(filled_span(0.0, 100.0, indeterminate(0.0)), (0.0, 0.0));
    // Halfway: a full segment centered on the bar.
    assert_eq!(filled_span(0.0, 100.0, indeterminate(0.5)), (37.5, 25.0));
    // Cut by the left edge while it enters.
    assert_eq!(filled_span(0.0, 100.0, indeterminate(0.1)), (0.0, 12.5));
    // Cut by the right edge while it leaves.
    let (left, width) = filled_span(0.0, 100.0, indeterminate(0.9));
    assert_eq!(left, 87.5);
    assert_eq!(left + width, 100.0);
}

#[test]
fn colors_follow_the_state() {
    let palette = Palette::default();
    let colors = ProgressColors::resolve(&palette, &Colors::default());
    assert_eq!(colors.bar(ProgressState::Normal), palette.ui.palette_match);
    assert_eq!(
        colors.bar(ProgressState::Indeterminate),
        palette.ui.palette_match
    );
    assert_eq!(colors.bar(ProgressState::Error), palette.indexed[1]);
    assert_eq!(colors.bar(ProgressState::Paused), palette.indexed[3]);
    assert_eq!(colors.track, palette.ui.tab_inactive_text);
}

#[test]
fn colors_honor_the_terminal_overrides() {
    let palette = Palette::default();
    let mut overrides = Colors::default();
    let red = Rgb { r: 200, g: 1, b: 2 };
    overrides[NamedColor::Red] = Some(red);
    assert_eq!(ProgressColors::resolve(&palette, &overrides).error, red);
}

#[test]
fn expire_drops_an_expired_progress_from_both_sides() {
    let start = Instant::now();
    let progress = Progress::apply(None, report(ProgressState::Normal, Some(5)), start).unwrap();
    let (mut seen, mut timeline) = (Some(progress), Some(progress));
    assert!(!expire(&mut seen, &mut timeline, start));
    assert_eq!((seen, timeline), (Some(progress), Some(progress)));
    assert!(expire(&mut seen, &mut timeline, progress.expires_at()));
    assert_eq!((seen, timeline), (None, None));
    // Nothing left to expire.
    assert!(!expire(&mut seen, &mut timeline, progress.expires_at()));
}

#[test]
fn expire_keeps_a_newer_timeline_progress() {
    let start = Instant::now();
    let old = Progress::apply(None, report(ProgressState::Normal, Some(5)), start).unwrap();
    let newer = Progress::apply(
        Some(old),
        report(ProgressState::Normal, Some(6)),
        old.expires_at(),
    )
    .unwrap();
    let (mut seen, mut timeline) = (Some(old), Some(newer));
    assert!(expire(&mut seen, &mut timeline, old.expires_at()));
    assert_eq!((seen, timeline), (None, Some(newer)));
}

#[test]
fn error_pieces_are_dashes_cut_at_the_end_of_the_fill() {
    let error = view(ProgressState::Error, 25, 0.0);
    // 50 filled pixels: dashes of 4 thicknesses, gaps of 2.
    assert_eq!(
        filled_pieces(10.0, 200.0, 2.0, error),
        [
            (10.0, 8.0),
            (22.0, 8.0),
            (34.0, 8.0),
            (46.0, 8.0),
            (58.0, 2.0)
        ]
    );
    assert_eq!(
        filled_pieces(10.0, 200.0, 2.0, view(ProgressState::Error, 0, 0.0)),
        []
    );
}

#[test]
fn paused_pieces_leave_two_notches_near_the_end() {
    let paused = view(ProgressState::Paused, 25, 0.0);
    // Notches of 2 thicknesses at 48 and 56, 2 thicknesses apart.
    assert_eq!(
        filled_pieces(10.0, 200.0, 2.0, paused),
        [(10.0, 34.0), (48.0, 4.0), (56.0, 4.0)]
    );
}

#[test]
fn paused_fill_too_short_for_its_notches_stays_full() {
    let paused = view(ProgressState::Paused, 19, 0.0);
    assert_eq!(filled_pieces(0.0, 100.0, 2.0, paused), [(0.0, 19.0)]);
    let paused = view(ProgressState::Paused, 20, 0.0);
    assert_eq!(filled_pieces(0.0, 100.0, 2.0, paused).len(), 3);
}

#[test]
fn other_fills_and_bars_without_thickness_stay_in_one_piece() {
    for state in [ProgressState::Normal, ProgressState::Indeterminate] {
        let view = view(state, 50, 0.5);
        assert_eq!(
            filled_pieces(0.0, 100.0, 2.0, view),
            [filled_span(0.0, 100.0, view)]
        );
    }
    for state in [ProgressState::Error, ProgressState::Paused] {
        assert_eq!(
            filled_pieces(0.0, 100.0, 0.0, view(state, 50, 0.0)),
            [(0.0, 50.0)]
        );
    }
}
