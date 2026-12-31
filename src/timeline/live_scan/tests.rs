use super::*;

#[test]
fn a_changed_output_is_sent_at_most_once_per_interval() {
    let mut scan = LiveScan::default();
    let start = Instant::now();
    assert!(!scan.ready(start), "nothing arrived");

    scan.bytes_arrived();
    assert!(scan.ready(start));
    assert_eq!(scan.send("a".to_owned(), start).as_deref(), Some("a"));

    scan.bytes_arrived();
    assert!(!scan.ready(start + INTERVAL), "an analysis is in flight");
    assert_eq!(scan.due(), None);

    scan.answered();
    assert!(!scan.ready(start + INTERVAL / 2));
    assert_eq!(scan.due(), Some(start + INTERVAL));
    assert!(scan.ready(start + INTERVAL));
    assert_eq!(scan.due(), None);
}

#[test]
fn an_unchanged_or_empty_output_is_not_sent() {
    let mut scan = LiveScan::default();
    let start = Instant::now();
    assert_eq!(scan.send(String::new(), start), None);
    assert_eq!(scan.send("a".to_owned(), start).as_deref(), Some("a"));
    scan.answered();
    scan.bytes_arrived();
    assert_eq!(scan.send("a".to_owned(), start + INTERVAL), None);
    assert!(!scan.ready(start + INTERVAL), "the bytes were looked at");
}

#[test]
fn an_invalidated_scan_sends_again_at_once() {
    let mut scan = LiveScan::default();
    let start = Instant::now();
    assert_eq!(scan.send("a".to_owned(), start).as_deref(), Some("a"));
    scan.invalidate();
    assert!(!scan.ready(start), "one request at a time");
    scan.answered();
    assert!(scan.ready(start), "without waiting for the interval");
    assert_eq!(scan.send("a".to_owned(), start).as_deref(), Some("a"));
}
