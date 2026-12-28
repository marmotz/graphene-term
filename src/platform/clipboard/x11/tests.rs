use super::*;

#[test]
fn targets_offer_text_only_with_text() {
    assert_eq!(
        targets(true),
        [Target::Utf8String, Target::TextPlainUtf8, Target::Png]
    );
    assert_eq!(targets(false), [Target::Png]);
}

#[test]
fn incr_transfer_sends_chunks_then_an_empty_one() {
    let mut transfer = Transfer::new(0, Arc::from(&[1u8, 2, 3, 4, 5][..]));
    assert_eq!(transfer.next_chunk(2), Some(&[1, 2][..]));
    assert_eq!(transfer.next_chunk(2), Some(&[3, 4][..]));
    assert_eq!(transfer.next_chunk(2), Some(&[5][..]));
    assert_eq!(transfer.next_chunk(2), Some(&[][..]));
    assert_eq!(transfer.next_chunk(2), None);
}
