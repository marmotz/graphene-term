use super::*;
use crate::i18n::LANGS;
use crate::renderer::frame::redact::{Redactor, ScreenMask};
use crate::terminal::tmux::session::Summary;
use std::cell::RefCell;

fn metrics(scale: f32) -> UiMetrics {
    UiMetrics {
        line_height: 18.0 * scale,
        scale,
    }
}

fn session(detaching: bool) -> ControlSession {
    let mut session = ControlSession::default();
    session.summary = Some(Summary {
        name: "work".into(),
        host: "prod.example.com".into(),
        windows: 3,
    });
    session.detaching = detaching;
    session
}

fn laid_out(content: &TmuxCardContent, width: f32, height: f32, scale: f32) -> TmuxCardLayout {
    let area = Rect {
        x: 10.0,
        y: 30.0,
        width,
        height,
    };
    let metrics = metrics(scale);
    TmuxCardLayout::new(PaneId(1), area, content, metrics, metrics, |_, text| {
        text.chars().count() as f32 * 8.0 * scale
    })
}

fn inside(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width + 0.5
        && inner.y + inner.height <= outer.y + outer.height + 0.5
}

#[test]
fn the_card_says_the_session_its_host_and_its_windows() {
    let content = TmuxCardContent::new(&session(false), Lang::EnUs);
    assert_eq!(content.title, "tmux session work");
    assert_eq!(
        content.rows,
        [
            ("Host".to_owned(), "prod.example.com".to_owned()),
            ("Windows".to_owned(), "3".to_owned())
        ]
    );
    assert_eq!(
        (&*content.detach, &*content.force_exit),
        ("Detach", "Force exit")
    );
    let waiting = TmuxCardContent::new(&ControlSession::default(), Lang::EnUs);
    assert_eq!(waiting.title, "Connecting to tmux…");
    assert!(waiting.rows.is_empty());
}

#[test]
fn the_card_is_centered_and_holds_its_parts_without_overlap_in_every_language() {
    for lang in LANGS {
        let content = TmuxCardContent::new(&session(false), lang);
        for scale in [1.0, 1.5, 2.0] {
            let card = laid_out(&content, 900.0 * scale, 600.0 * scale, scale);
            let area = card.backdrop;
            assert!(inside(area, card.rect), "{lang:?}");
            let center = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
            let ((cx, cy), (ax, ay)) = (center(card.rect), center(area));
            assert!((cx - ax).abs() <= 1.0 && (cy - ay).abs() <= 1.0);
            // From top to bottom, a line each.
            let line = 18.0 * scale;
            let mut tops = vec![card.title.y];
            tops.extend(card.labels.iter().map(|label| label.y));
            tops.extend(card.hint.iter().map(|hint| hint.y));
            tops.push(card.buttons[0].rect.y);
            assert!(tops.windows(2).all(|pair| pair[1] >= pair[0] + line));
            assert_eq!(card.labels.len(), 2);
            assert!(!card.hint.is_empty());
            // The values share a column, right of the labels.
            assert_eq!(card.values[0].x, card.values[1].x);
            assert!(card.values[0].x > card.labels[1].x + card.labels[1].width);
            let [force, detach] = &card.buttons[..] else {
                panic!("two buttons");
            };
            assert_eq!(force.rect.y, detach.rect.y, "{lang:?}: side by side");
            assert!(force.rect.x + force.rect.width < detach.rect.x);
            assert!(inside(card.rect, force.rect) && inside(card.rect, detach.rect));
        }
    }
}

#[test]
fn a_smaller_pane_loses_the_details_and_keeps_the_buttons() {
    let content = TmuxCardContent::new(&session(false), Lang::EnUs);
    let shown = |height| {
        let card = laid_out(&content, 500.0, height, 1.0);
        assert_eq!(card.buttons.len(), 2);
        assert!(inside(card.backdrop, card.rect), "{height}");
        (
            !card.hint.is_empty(),
            !card.labels.is_empty(),
            !card.title.text.is_empty(),
        )
    };
    assert_eq!(shown(400.0), (true, true, true));
    assert_eq!(shown(200.0), (false, true, true));
    assert_eq!(shown(140.0), (false, false, true));
    assert_eq!(shown(75.0), (false, false, false));
}

#[test]
fn a_narrow_pane_stacks_the_buttons() {
    let content = TmuxCardContent::new(&session(false), Lang::EnUs);
    let card = laid_out(&content, 180.0, 600.0, 1.0);
    let [force, detach] = &card.buttons[..] else {
        panic!("two buttons");
    };
    assert_eq!(force.rect.x, detach.rect.x);
    assert!(detach.rect.y >= force.rect.y + force.rect.height);
    assert!(inside(card.rect, detach.rect));
}

#[test]
fn the_pane_takes_the_mouse_and_the_buttons_their_clicks() {
    let content = TmuxCardContent::new(&session(false), Lang::EnUs);
    let card = laid_out(&content, 900.0, 600.0, 1.0);
    let middle = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
    for button in &card.buttons {
        let (x, y) = middle(button.rect);
        assert_eq!(card.hit(x, y), Some(TmuxCardHit::Button(button.button)));
    }
    assert_eq!(card.hit(12.0, 32.0), Some(TmuxCardHit::Backdrop));
    assert_eq!(card.hit(5.0, 32.0), None);

    let content = TmuxCardContent::new(&session(true), Lang::EnUs);
    assert_eq!(content.detach, "Detaching…");
    let card = laid_out(&content, 900.0, 600.0, 1.0);
    let hit = |index: usize| {
        let (x, y) = middle(card.buttons[index].rect);
        card.hit(x, y)
    };
    assert_eq!(hit(0), Some(TmuxCardHit::Button(TmuxButton::ForceExit)));
    assert_eq!(hit(1), Some(TmuxCardHit::Backdrop));
}

#[test]
fn a_secret_in_the_name_of_the_session_is_masked() {
    let token = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";
    let mut content = TmuxCardContent::new(&session(false), Lang::EnUs);
    content.title = format!("Session {token}");
    let redactor = RefCell::new(Redactor::default());

    let masked = content.masked(ScreenMask::new(Some(&redactor)));

    assert_eq!(masked.title, format!("Session {}", "•".repeat(token.len())));
}
