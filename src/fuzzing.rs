//! One entry point per fuzz target of `fuzz/`, over the parsers of what programs write.
//! Each one panics when a property of its parser does not hold. The tests replay the
//! seeds of `fuzz/seeds/` through them. Not a stable API.

use std::borrow::Cow;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};

use crate::renderer::graphics::kitty::{Kitty, command};
use crate::renderer::graphics::sequence::Splitter;
use crate::renderer::graphics::{ImageStore, sixel};
use crate::terminal::tmux::{detect, layout, protocol};
use crate::timeline::signals::{Chunk, Scanner};

/// Payload limit of the splitter, small enough for the inputs to go over it.
const PAYLOAD_LIMIT: usize = 4096;

/// Image budget of the `kitty` target, small enough for the inputs to go over it.
const IMAGE_BUDGET: usize = 1 << 20;

/// The session token of the `signals` target.
const TOKEN: &str = "fuzz";

/// The two reads of `data`: its first byte says where the rest is cut, in 255ths.
fn two_reads(data: &[u8]) -> (&[u8], &[u8]) {
    match data.split_first() {
        Some((&at, rest)) => rest.split_at(rest.len() * usize::from(at) / 255),
        None => (data, data),
    }
}

/// The splitter of the image sequences.
pub fn images(data: &[u8]) {
    let (first, second) = two_reads(data);
    let mut splitter = Splitter::with_limit(PAYLOAD_LIMIT);
    splitter.feed(first);
    splitter.feed(second);
}

/// The sixel decoder.
pub fn sixel(data: &[u8]) {
    let Some(image) = sixel::decode(data) else {
        return;
    };
    assert!((1..=sixel::MAX_SIDE).contains(&image.width));
    assert!((1..=sixel::MAX_SIDE).contains(&image.height));
    assert_eq!(
        image.rgba.len(),
        image.width as usize * image.height as usize * 4
    );
}

/// The kitty graphics commands: `data` is a sequence of payloads separated by `ESC`,
/// a byte no payload holds. Only the data sent in line is run: the other media read
/// and delete files and shared memory.
pub fn kitty(data: &[u8]) {
    let config = Config {
        scrolling_history: 100,
        ..Config::default()
    };
    let mut term = Term::new(config, &TermSize::new(10, 5), VoidListener);
    let mut store = ImageStore::with_budget(IMAGE_BUDGET);
    let mut kitty = Kitty::new();
    for payload in data.split(|&byte| byte == 0x1b) {
        if command::parse(payload).is_ok_and(|(command, _)| command.medium != b'd') {
            continue;
        }
        kitty.handle(&mut term, &mut store, payload);
        let stored: usize = store
            .ids()
            .filter_map(|id| store.get(id))
            .flat_map(|image| &image.frames)
            .map(|frame| frame.rgba.len())
            .sum();
        assert_eq!(stored, store.bytes());
        assert!(stored <= IMAGE_BUDGET);
    }
}

/// The scanner of the block signals, notifications and progress.
pub fn signals(data: &[u8]) {
    let (first, second) = two_reads(data);
    let mut scanner = Scanner::new(TOKEN);
    let mut seen = Vec::new();
    for read in [first, second] {
        for chunk in scanner.split(read) {
            if let Chunk::Bytes(bytes) = chunk {
                seen.extend_from_slice(bytes);
            }
        }
    }
    assert_eq!(seen, [first, second].concat());
}

/// The tmux control mode: its detector, the lines of its protocol and the layouts
/// of its windows.
pub fn tmux(data: &[u8]) {
    let (first, second) = two_reads(data);
    let mut detector = detect::Detector::default();
    detector.feed(first);
    detector.feed(second);

    let mut parser = protocol::Parser::default();
    parser.feed(first);
    parser.feed(second);

    let text: Cow<'_, str> = String::from_utf8_lossy(data);
    let _refused = layout::parse(&text).is_err();
    // With its checksum, which a fuzzer does not find by itself.
    let _refused = layout::parse(&format!("{:04x},{text}", layout::checksum(&text))).is_err();
}
