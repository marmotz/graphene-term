use alacritty_terminal::vte::ansi::Rgb;

use super::*;
use crate::i18n::Lang;
use crate::renderer::frame::BlockColors;

fn frame(background: u8) -> Frame {
    let color = Rgb {
        r: background,
        g: 0,
        b: 0,
    };
    Frame {
        badges: Vec::new(),
        rows: Vec::new(),
        decorations: Vec::new(),
        cards: Vec::new(),
        explanations: Vec::new(),
        row_tops: Vec::new(),
        block_colors: BlockColors {
            success: color,
            failure: color,
            running: color,
            dim: color,
            card_tint: color,
        },
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: color,
        lang: Lang::EnUs,
        images: Vec::new(),
        progress_colors: crate::terminal::progress::ProgressColors {
            normal: color,
            error: color,
            paused: color,
            track: color,
        },
        progress_thickness: 0.0,
        failure_marks: Default::default(),
    }
}

#[test]
fn a_frame_is_captured_again_only_when_its_key_changes() {
    let mut cache = FrameCache::default();
    assert!(cache.update(1, Some(10), || frame(1)));
    assert!(!cache.update(1, Some(10), || frame(2)));
    assert_eq!(cache.get(1).unwrap().background.r, 1);
    assert!(cache.update(1, Some(11), || frame(3)));
    assert_eq!(cache.get(1).unwrap().background.r, 3);
    // Each pane has its own frame.
    assert!(cache.update(2, Some(11), || frame(4)));
    assert_eq!(cache.get(1).unwrap().background.r, 3);
}

#[test]
fn a_frame_without_key_is_captured_every_time() {
    let mut cache = FrameCache::default();
    assert!(cache.update(1, None, || frame(1)));
    assert!(cache.update(1, None, || frame(2)));
    assert!(cache.update(1, Some(5), || frame(3)));
    assert!(!cache.update(1, Some(5), || frame(4)));
}

#[test]
fn retain_drops_the_rejected_panes() {
    let mut cache = FrameCache::default();
    cache.update(1, Some(()), || frame(1));
    cache.update(2, Some(()), || frame(2));
    cache.retain(|id| id == 2);
    assert!(cache.get(1).is_none());
    assert!(cache.get(2).is_some());
}
