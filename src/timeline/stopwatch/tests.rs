use super::*;

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn reads_whole_seconds() {
    let watch = Stopwatch::new(MS(2_900), Instant::now());
    assert_eq!(watch.reading(), Duration::from_secs(2));
}

#[test]
fn is_due_once_the_second_changes() {
    let read_at = Instant::now();
    let watch = Stopwatch::new(MS(2_300), read_at);
    assert!(!watch.is_due(read_at));
    assert!(!watch.is_due(read_at + MS(699)));
    assert!(watch.is_due(read_at + MS(700)));
}

#[test]
fn wakes_at_the_end_of_the_second_of_the_command() {
    let read_at = Instant::now();
    let watch = Stopwatch::new(MS(300), read_at);
    assert_eq!(watch.next_second(read_at), read_at + MS(700));
    // A late wake up waits for the following second, never for the past one.
    let late = read_at + MS(950);
    assert_eq!(watch.next_second(late), late + MS(750));
    // On the boundary, a whole second.
    let boundary = read_at + MS(700);
    assert_eq!(watch.next_second(boundary), boundary + MS(1_000));
}
