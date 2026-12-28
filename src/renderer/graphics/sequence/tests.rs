use super::*;

/// Owned view of the chunks, adjacent VT bytes merged, so different read splits of
/// the same stream compare equal.
#[derive(Debug, PartialEq, Eq)]
enum Out {
    Vt(Vec<u8>),
    Kitty(Vec<u8>),
    Sixel(Vec<u8>),
    Reset,
}

fn split(splitter: &mut Splitter, reads: &[&[u8]]) -> Vec<Out> {
    let mut out: Vec<Out> = Vec::new();
    for read in reads {
        for chunk in splitter.feed(read) {
            match chunk {
                Chunk::Vt(bytes) => match out.last_mut() {
                    Some(Out::Vt(last)) => last.extend_from_slice(&bytes),
                    _ => out.push(Out::Vt(bytes.into_owned())),
                },
                Chunk::Kitty(payload) => out.push(Out::Kitty(payload)),
                Chunk::Sixel(body) => out.push(Out::Sixel(body)),
                Chunk::Reset => out.push(Out::Reset),
            }
        }
    }
    out
}

fn whole(bytes: &[u8]) -> Vec<Out> {
    split(&mut Splitter::new(), &[bytes])
}

/// Asserts that every two-read split and the byte-by-byte split of `bytes` give
/// `expected`.
fn assert_every_split(bytes: &[u8], expected: &[Out]) {
    assert_eq!(whole(bytes), expected, "whole");
    for at in 0..=bytes.len() {
        let (a, b) = bytes.split_at(at);
        assert_eq!(
            split(&mut Splitter::new(), &[a, b]),
            expected,
            "split at {at}"
        );
    }
    let bytes: Vec<&[u8]> = bytes.chunks(1).collect();
    assert_eq!(
        split(&mut Splitter::new(), &bytes),
        expected,
        "byte by byte"
    );
}

fn vt(bytes: &[u8]) -> Out {
    Out::Vt(bytes.to_vec())
}

#[test]
fn plain_bytes_are_borrowed_in_one_chunk() {
    let bytes = b"hello\r\n\x1b[31mred\x1b]0;t\x07";
    let chunks = Splitter::new().feed(bytes);
    assert_eq!(chunks, [Chunk::Vt(Cow::Borrowed(&bytes[..]))]);
    assert!(matches!(&chunks[0], Chunk::Vt(Cow::Borrowed(_))));
}

#[test]
fn extracts_a_kitty_command() {
    assert_every_split(
        b"ab\x1b_Ga=T,f=100;AAAA\x1b\\cd",
        &[vt(b"ab"), Out::Kitty(b"a=T,f=100;AAAA".to_vec()), vt(b"cd")],
    );
}

#[test]
fn extracts_a_sixel_with_its_params() {
    assert_every_split(
        b"x\x1bP0;1;0q\"1;1;2;2#0~~\x1b\\y",
        &[
            vt(b"x"),
            Out::Sixel(b"0;1;0q\"1;1;2;2#0~~".to_vec()),
            vt(b"y"),
        ],
    );
    assert_every_split(b"\x1bPq#0~\x1b\\", &[Out::Sixel(b"q#0~".to_vec())]);
}

#[test]
fn extracts_consecutive_sequences() {
    assert_every_split(
        b"\x1b_Gi=1;A\x1b\\\x1b_Gi=2;B\x1b\\\x1bPq-\x1b\\",
        &[
            Out::Kitty(b"i=1;A".to_vec()),
            Out::Kitty(b"i=2;B".to_vec()),
            Out::Sixel(b"q-".to_vec()),
        ],
    );
}

#[test]
fn passes_other_apc_and_dcs_byte_for_byte() {
    let bytes: &[u8] = b"a\x1b_Xfoo\x1b\\b\x1bP$qm\x1b\\c\x1bP1$r0m\x1b\\d\x1bP+q544e\x1b\\\
            e\x1b_\x1b\\\x1bP\x1b[1mf\x1b\x1b[0m";
    assert_every_split(bytes, &[vt(bytes)]);
}

#[test]
fn passes_dcs_with_too_many_params() {
    let mut bytes = b"\x1bP".to_vec();
    bytes.extend(std::iter::repeat_n(b'1', MAX_DCS_PARAMS + 1));
    bytes.extend_from_slice(b"q#0~\x1b\\");
    assert_every_split(&bytes, &[vt(&bytes)]);
}

#[test]
fn drops_an_oversize_payload_and_recovers() {
    let mut splitter = Splitter::with_limit(4);
    let out = split(
        &mut splitter,
        &[b"a\x1b_Gabc", b"defgh\x1b", b"\\b\x1b_Gok\x1b\\c"],
    );
    assert_eq!(out, [vt(b"ab"), Out::Kitty(b"ok".to_vec()), vt(b"c")]);
}

#[test]
fn keeps_a_payload_at_the_limit() {
    let mut splitter = Splitter::with_limit(4);
    let out = split(&mut splitter, &[b"\x1b_Gabcd\x1b\\"]);
    assert_eq!(out, [Out::Kitty(b"abcd".to_vec())]);
}

#[test]
fn flags_a_full_reset() {
    assert_every_split(
        b"a\x1bcb\x1b\x1bc",
        &[vt(b"a\x1bc"), Out::Reset, vt(b"b\x1b\x1bc"), Out::Reset],
    );
}

#[test]
fn an_escape_inside_a_payload_aborts_it() {
    assert_every_split(
        b"\x1b_Gabc\x1b[31mX\x1bPq#0\x1bc",
        &[vt(b"\x1b[31mX\x1bc"), Out::Reset],
    );
}

#[test]
fn can_and_sub_abort_a_payload() {
    assert_every_split(b"\x1b_Gabc\x18d\x1bPq#\x1ae", &[vt(b"\x18d\x1ae")]);
}

#[test]
fn a_prefix_at_the_end_of_a_read_is_held() {
    let mut splitter = Splitter::new();
    assert_eq!(
        splitter.feed(b"ab\x1b_"),
        [Chunk::Vt(Cow::Borrowed(&b"ab"[..]))]
    );
    assert_eq!(
        splitter.feed(b"x"),
        [
            Chunk::Vt(Cow::Owned(b"\x1b_".to_vec())),
            Chunk::Vt(Cow::Borrowed(&b"x"[..])),
        ]
    );
}
