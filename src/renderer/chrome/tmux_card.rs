//! The card of a tmux control pane, the one `tmux -CC` runs in (pure, no GPU access):
//! centered over the frozen screen of the pane, it shows the session, its host and its
//! number of windows, and the buttons that leave it. Laid out in pixels here, for the
//! drawing and the mouse alike.

use crate::i18n::{self, Lang, Msg};
use crate::renderer::UiFont;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::tmux::session::ControlSession;

use super::tab_bar::UiMetrics;
use super::tip::{TextLine, wrap};

/// Widest the card gets, in logical pixels.
const WIDTH: f32 = 420.0;
/// Least space between the card and the edges of the pane, in logical pixels.
const MARGIN: f32 = 12.0;
/// Space inside the card, around its content, in logical pixels.
const PADDING: f32 = 20.0;
/// Corner radius of the card, in logical pixels.
pub const RADIUS: f32 = 10.0;
/// Corner radius of a button, in logical pixels.
pub const BUTTON_RADIUS: f32 = 6.0;
/// Space between two parts of the card, in logical pixels.
const SECTION_GAP: f32 = 14.0;
/// Space between two rows, in logical pixels.
const ROW_GAP: f32 = 4.0;
/// Space between the labels of the rows and their values, in logical pixels.
const COLUMN_GAP: f32 = 16.0;
/// Space between two buttons, in logical pixels.
const BUTTON_GAP: f32 = 8.0;
/// Space on each side of the label of a button, in logical pixels.
const BUTTON_PAD: f32 = 14.0;
/// Space above and below the label of a button, in logical pixels.
const BUTTON_VERTICAL_PAD: f32 = 7.0;

/// A button of the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TmuxButton {
    /// Asks tmux to detach: the session goes on without the window.
    Detach,
    /// Leaves the control mode without tmux, which no longer answers.
    ForceExit,
}

/// What the card shows, translated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxCardContent {
    pub title: String,
    /// Label and value; none until tmux answers.
    pub rows: Vec<(String, String)>,
    pub hint: String,
    pub detach: String,
    /// tmux was asked to detach: the button waits.
    pub detaching: bool,
    pub force_exit: String,
}

impl TmuxCardContent {
    pub fn new(session: &ControlSession, lang: Lang) -> Self {
        let text = |msg: &Msg| i18n::text(lang, msg).to_string();
        let (title, rows) = match &session.summary {
            Some(summary) => (
                Msg::TmuxSession(summary.name.clone()),
                vec![
                    (text(&Msg::TmuxHost), summary.host.clone()),
                    (text(&Msg::TmuxWindows), summary.windows.to_string()),
                ],
            ),
            None => (Msg::TmuxConnecting, Vec::new()),
        };
        Self {
            title: text(&title),
            rows,
            hint: text(&Msg::TmuxHint),
            detach: text(if session.detaching {
                &Msg::TmuxDetaching
            } else {
                &Msg::TmuxDetach
            }),
            detaching: session.detaching,
            force_exit: text(&Msg::TmuxForceExit),
        }
    }
}

/// A button placed in the card.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonLayout {
    pub button: TmuxButton,
    pub rect: Rect,
    pub label: TextLine,
    pub enabled: bool,
}

/// What the mouse is over in a control pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TmuxCardHit {
    Button(TmuxButton),
    /// Anywhere else in the pane: its screen is frozen, nothing in it takes the mouse.
    Backdrop,
}

/// The card laid out in the window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TmuxCardLayout {
    pub pane: PaneId,
    /// The content of the pane, dimmed behind the card.
    pub backdrop: Rect,
    pub rect: Rect,
    /// Scale factor of the window, for the radii and the border.
    pub scale: f32,
    /// In the palette font.
    pub title: TextLine,
    pub labels: Vec<TextLine>,
    pub values: Vec<TextLine>,
    pub hint: Vec<TextLine>,
    pub buttons: Vec<ButtonLayout>,
}

/// How much of the content is laid out: a small pane gets less.
#[derive(Clone, Copy, PartialEq)]
enum Detail {
    Full,
    NoHint,
    TitleOnly,
    ButtonsOnly,
}

impl TmuxCardLayout {
    /// Lays `content` out in the middle of `area`, the content of `pane`, with the
    /// interface font of `chrome` and the larger one of `title` (line heights in physical
    /// pixels), the texts measured by `measure`. A small pane loses the hint, then the
    /// rows, then the title: the buttons stay, or nothing leaves the session any more.
    pub fn new(
        pane: PaneId,
        area: Rect,
        content: &TmuxCardContent,
        chrome: UiMetrics,
        title: UiMetrics,
        mut measure: impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let margin = (MARGIN * chrome.scale).round();
        let mut stacked =
            |detail| Self::stacked(pane, area, content, chrome, title, detail, &mut measure);
        let mut layout = stacked(Detail::Full);
        for detail in [Detail::NoHint, Detail::TitleOnly, Detail::ButtonsOnly] {
            if layout.rect.height <= area.height - 2.0 * margin {
                break;
            }
            layout = stacked(detail);
        }
        let free = (area.height - layout.rect.height) / 2.0;
        layout.translate((area.y + free.max(0.0)).round());
        layout
    }

    /// The card centered across `area`, its top at 0.
    fn stacked(
        pane: PaneId,
        area: Rect,
        content: &TmuxCardContent,
        chrome: UiMetrics,
        title: UiMetrics,
        detail: Detail,
        measure: &mut impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let scale = chrome.scale;
        let px = |logical: f32| (logical * scale).round();
        let line = chrome.line_height;
        let width = px(WIDTH)
            .min(area.width - 2.0 * px(MARGIN))
            .max(0.0)
            .floor();
        let x = (area.x + (area.width - width) / 2.0).round();
        // A tiny pane keeps its pixels for the buttons.
        let padding = if detail == Detail::ButtonsOnly {
            px(BUTTON_GAP)
        } else {
            px(PADDING)
        };
        let left = x + padding;
        let inner = (width - 2.0 * padding).max(0.0);
        let mut y = padding;
        let at = |text: String, x: f32, y: f32, width: f32| TextLine { text, x, y, width };

        let mut title_line = at(String::new(), left, y, inner);
        if detail != Detail::ButtonsOnly {
            title_line.text.clone_from(&content.title);
            y += title.line_height + px(SECTION_GAP);
        }
        let (mut labels, mut values) = (Vec::new(), Vec::new());
        if matches!(detail, Detail::Full | Detail::NoHint) && !content.rows.is_empty() {
            let widest = content
                .rows
                .iter()
                .map(|(label, _)| measure(UiFont::Chrome, label))
                .fold(0.0, f32::max)
                .ceil()
                .min(inner / 2.0);
            let column = widest + px(COLUMN_GAP);
            for (label, value) in &content.rows {
                labels.push(at(label.clone(), left, y, widest));
                let room = (inner - column).max(0.0);
                values.push(at(value.clone(), left + column, y, room));
                y += line + px(ROW_GAP);
            }
            y += px(SECTION_GAP) - px(ROW_GAP);
        }
        let mut hint = Vec::new();
        if detail == Detail::Full {
            for text in wrap(&content.hint, inner, |text| measure(UiFont::Chrome, text)) {
                hint.push(at(text, left, y, inner));
                y += line;
            }
            y += px(SECTION_GAP);
        }

        // Side by side from the right edge, as in the dialogs, or stacked when they do
        // not fit.
        let height = line + 2.0 * px(BUTTON_VERTICAL_PAD);
        let labelled = [
            (TmuxButton::ForceExit, &content.force_exit, true),
            (TmuxButton::Detach, &content.detach, !content.detaching),
        ]
        .map(|(button, label, enabled)| (button, label, measure(UiFont::Chrome, label), enabled));
        let widths = labelled.map(|(_, _, text, _)| (text + 2.0 * px(BUTTON_PAD)).ceil());
        let row = widths.iter().sum::<f32>() + px(BUTTON_GAP);
        let stack = row > inner;
        let mut button_x = left + inner - row;
        let mut buttons = Vec::new();
        for ((button, label, text, enabled), natural) in labelled.into_iter().zip(widths) {
            let rect = Rect {
                x: if stack { left } else { button_x },
                y,
                width: if stack { inner } else { natural },
                height,
            };
            let label_x = rect.x + ((rect.width - text) / 2.0).max(0.0);
            buttons.push(ButtonLayout {
                button,
                rect,
                label: at(
                    label.clone(),
                    label_x.round(),
                    y + px(BUTTON_VERTICAL_PAD),
                    rect.width,
                ),
                enabled,
            });
            if stack {
                y += height + px(BUTTON_GAP);
            } else {
                button_x += natural + px(BUTTON_GAP);
            }
        }
        y += if stack { -px(BUTTON_GAP) } else { height };

        Self {
            pane,
            backdrop: area,
            rect: Rect {
                x,
                y: 0.0,
                width,
                height: (y + padding).round(),
            },
            scale,
            title: title_line,
            labels,
            values,
            hint,
            buttons,
        }
    }

    /// Moves the card down by `dy`.
    fn translate(&mut self, dy: f32) {
        self.rect.y += dy;
        self.title.y += dy;
        for line in self
            .labels
            .iter_mut()
            .chain(&mut self.values)
            .chain(&mut self.hint)
        {
            line.y += dy;
        }
        for button in &mut self.buttons {
            button.rect.y += dy;
            button.label.y += dy;
        }
    }

    /// What the pixel `(x, y)` is over, `None` out of the pane. A disabled button takes
    /// nothing.
    pub fn hit(&self, x: f32, y: f32) -> Option<TmuxCardHit> {
        if !self.backdrop.contains(x, y) {
            return None;
        }
        let button = self
            .buttons
            .iter()
            .find(|button| button.enabled && button.rect.contains(x, y));
        Some(button.map_or(TmuxCardHit::Backdrop, |button| {
            TmuxCardHit::Button(button.button)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::LANGS;
    use crate::terminal::tmux::session::Summary;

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
}
