//! How the views of the egui layer (settings, help) write their texts. egui's `label`,
//! `button`, `heading`, `selectable_label` and `link` take any `&str`, so `clippy.toml` forbids
//! them: the views call the [`Texts`] methods instead, which only take a [`Shown`],
//! built from a [`UiText`]. A string literal is then refused by the compiler, not only
//! by review.

use std::ops::Range;
use std::sync::Arc;

use egui::text::{ByteIndex, LayoutJob, LayoutSection};
use egui::{Color32, CursorIcon, FontSelection, Response, RichText, TextStyle, Ui, WidgetText};

use super::visuals;

use crate::i18n::UiText;

/// A [`UiText`] with its egui style (weak, strong, small, sized, colored) and the parts
/// of it a search found.
#[derive(Debug, Clone)]
pub struct Shown {
    text: RichText,
    /// The bytes highlighted, in order and apart.
    found: Vec<Range<usize>>,
}

impl Shown {
    fn styled(self, style: impl FnOnce(RichText) -> RichText) -> Self {
        Self {
            text: style(self.text),
            ..self
        }
    }

    /// Highlights the bytes `found` of the text, in order and apart.
    pub fn highlight(self, found: Vec<Range<usize>>) -> Self {
        Self { found, ..self }
    }

    pub fn is_highlighted(&self) -> bool {
        !self.found.is_empty()
    }

    /// The text for an egui widget of `ui`, whose font is `font`.
    pub fn into_widget_text(self, ui: &Ui, font: impl Into<FontSelection>) -> WidgetText {
        let text = WidgetText::from(self.text);
        if self.found.is_empty() {
            return text;
        }
        let job = text.into_layout_job(ui.style(), font.into(), ui.text_valign());
        let background = visuals::match_background(ui);
        let mut job = highlight(Arc::unwrap_or_clone(job), &self.found, background);
        let faint = ui.visuals().weak_text_color();
        for section in &mut job.sections {
            // A faint text would be hard to read on this background.
            if section.format.background == background && section.format.color == faint {
                section.format.color = ui.visuals().text_color();
            }
        }
        job.into()
    }
}

/// `job` with the bytes `found` on `background`.
fn highlight(mut job: LayoutJob, found: &[Range<usize>], background: Color32) -> LayoutJob {
    let mut sections = Vec::new();
    for section in job.sections {
        let (start, end) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut leading_space = section.leading_space;
        let mut push = |range: Range<usize>, marked: bool| {
            if range.is_empty() {
                return;
            }
            let mut format = section.format.clone();
            if marked {
                format.background = background;
            }
            sections.push(LayoutSection {
                leading_space: std::mem::take(&mut leading_space),
                byte_range: ByteIndex(range.start)..ByteIndex(range.end),
                format,
            });
        };
        let mut at = start;
        for range in found {
            let from = range.start.clamp(at, end);
            let to = range.end.clamp(from, end);
            push(at..from, false);
            push(from..to, true);
            at = to;
        }
        push(at..end, false);
    }
    job.sections = sections;
    job
}

impl From<UiText> for Shown {
    fn from(text: UiText) -> Self {
        Self {
            text: RichText::new(text),
            found: Vec::new(),
        }
    }
}

impl From<UiText> for WidgetText {
    fn from(text: UiText) -> Self {
        RichText::new(text).into()
    }
}

/// Styles of a text, on a [`UiText`] or a [`Shown`].
pub trait Style: Into<Shown> {
    fn weak(self) -> Shown {
        self.into().styled(RichText::weak)
    }

    fn strong(self) -> Shown {
        self.into().styled(RichText::strong)
    }

    fn small(self) -> Shown {
        self.into().styled(RichText::small)
    }

    fn size(self, size: f32) -> Shown {
        self.into().styled(|text| text.size(size))
    }

    fn color(self, color: Color32) -> Shown {
        self.into().styled(|text| text.color(color))
    }
}

impl Style for UiText {}
impl Style for Shown {}

/// Gives back `response` with the plain arrow over it. egui shows the text cursor over
/// a selectable label; the texts of the views stay selectable, but only a text field
/// takes the text cursor.
pub fn with_arrow(response: Response) -> Response {
    response.on_hover_cursor(CursorIcon::Default)
}

/// The egui text widgets, taking a [`Shown`] only. Labels and headings keep the
/// arrow, see [`with_arrow`].
pub trait Texts {
    fn show_label(&mut self, text: impl Into<Shown>) -> Response;
    fn show_button(&mut self, text: impl Into<Shown>) -> Response;
    fn show_heading(&mut self, text: impl Into<Shown>) -> Response;
    fn show_selectable(&mut self, selected: bool, text: impl Into<Shown>) -> Response;
    fn show_link(&mut self, text: impl Into<Shown>) -> Response;
}

impl Texts for Ui {
    #[expect(clippy::disallowed_methods, reason = "the wrapper of `Ui::label`")]
    fn show_label(&mut self, text: impl Into<Shown>) -> Response {
        let text = text.into().into_widget_text(self, FontSelection::Default);
        with_arrow(self.label(text))
    }

    #[expect(clippy::disallowed_methods, reason = "the wrapper of `Ui::button`")]
    fn show_button(&mut self, text: impl Into<Shown>) -> Response {
        let text = text.into().into_widget_text(self, TextStyle::Button);
        self.button(text)
    }

    #[expect(clippy::disallowed_methods, reason = "the wrapper of `Ui::heading`")]
    fn show_heading(&mut self, text: impl Into<Shown>) -> Response {
        with_arrow(self.heading(text.into().text))
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the wrapper of `Ui::selectable_label`"
    )]
    fn show_selectable(&mut self, selected: bool, text: impl Into<Shown>) -> Response {
        let text = text.into().into_widget_text(self, TextStyle::Button);
        self.selectable_label(selected, text)
    }

    #[expect(clippy::disallowed_methods, reason = "the wrapper of `Ui::link`")]
    fn show_link(&mut self, text: impl Into<Shown>) -> Response {
        self.link(text.into().text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_highlight_splits_the_text_and_keeps_its_format() {
        let mut format = egui::TextFormat::simple(egui::FontId::monospace(9.0), Color32::RED);
        format.italics = true;
        let mut job = LayoutJob::default();
        job.append("Le th\u{e8}me", 5.0, format.clone());
        job.append(" clair", 0.0, format.clone());
        // Across the two sections.
        let marked = highlight(job.clone(), &[3..7, 9..12], Color32::BLUE);
        let parts: Vec<_> = marked
            .sections
            .iter()
            .map(|section| {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                let found = section.format.background == Color32::BLUE;
                assert!(section.format.italics && section.format.color == Color32::RED);
                (&marked.text[range], found, section.leading_space)
            })
            .collect();
        assert_eq!(
            parts,
            [
                ("Le ", false, 5.0),
                ("th\u{e8}", true, 0.0),
                ("me", false, 0.0),
                (" cl", true, 0.0),
                ("air", false, 0.0),
            ]
        );
        assert_eq!(highlight(job.clone(), &[], Color32::BLUE), job);
    }
}
