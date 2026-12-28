use super::*;

const STREAM: &str = ": ping\r\nevent: a\r\ndata: é1\r\n\r\ndata:2\rdata: 3\r\r\nid: 4\n\n\
                          data\n\ndata: unfinished\n";

#[test]
fn events_are_the_same_wherever_the_stream_is_cut() {
    let bytes = STREAM.as_bytes();
    for cut in 0..=bytes.len() {
        let mut parser = Parser::default();
        let mut events = parser.push(&bytes[..cut]).expect("short");
        events.extend(parser.push(&bytes[cut..]).expect("short"));
        assert_eq!(events, ["é1", "2\n3", ""], "cut at {cut}");
    }
    let mut parser = Parser::default();
    let events: Vec<_> = bytes
        .iter()
        .flat_map(|byte| parser.push(&[*byte]).expect("short"))
        .collect();
    assert_eq!(events, ["é1", "2\n3", ""]);
}

#[test]
fn an_endless_line_is_refused() {
    let mut parser = Parser::default();
    assert_eq!(parser.push(&vec![b'a'; LIMIT + 1]), Err(TooLong));
}
