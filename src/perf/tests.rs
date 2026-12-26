use super::*;

#[test]
fn mark_format_is_milliseconds_with_one_decimal() {
    assert_eq!(
        format_mark("shell spawned", Duration::from_micros(337_420)),
        "shell spawned: 337.4 ms"
    );
}

#[test]
fn redraw_stats_report_each_series_then_start_over() {
    let mut stats = RedrawStats::default();
    for _ in 1..REDRAWS_PER_LINE - 1 {
        assert_eq!(stats.record(Duration::from_millis(1)), None);
    }
    assert_eq!(stats.record(Duration::from_millis(3)), None);
    assert_eq!(
        stats.record(Duration::from_millis(1)).as_deref(),
        Some("120 redraws: mean 1.02 ms, longest 3.00 ms")
    );
    assert_eq!(stats.record(Duration::from_millis(1)), None);
}

#[test]
fn frames_before_the_first_output_are_ignored() {
    let mut first = FirstFrame::default();
    assert!(!first.frame_drawn());
    assert!(first.output());
    assert!(first.frame_drawn());
}

#[test]
fn first_output_and_frame_are_reported_once() {
    let mut first = FirstFrame::default();
    assert!(first.output());
    assert!(!first.output());
    assert!(first.frame_drawn());
    assert!(!first.frame_drawn());
    assert!(!first.output());
}
