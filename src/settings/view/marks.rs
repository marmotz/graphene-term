//! What a search highlights in the page of a section: the texts holding it, and the
//! place of the first one, which the page scrolls to.

use std::cell::Cell;

use egui::{Button, FontSelection, Label, Rect, Response, TextStyle, Ui};

use super::chip;
use crate::i18n::{self, Lang, Msg, SettingsField as Field, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Shown, Style, Texts, with_arrow};
use crate::settings::model;
use crate::settings::search::Query;

/// The search under way, if any, in the frame being drawn.
#[derive(Debug, Default)]
pub(super) struct Marks {
    query: Option<Query>,
    first: Cell<Option<Rect>>,
    /// Whether a part of the page is still folding or unfolding, so its texts are not at their
    /// place yet.
    moving: Cell<bool>,
}

impl Marks {
    pub fn new(query: Option<Query>) -> Self {
        Self {
            query,
            ..Self::default()
        }
    }

    pub fn query(&self) -> Option<&Query> {
        self.query.as_ref()
    }

    /// Where the first highlighted text of the page was drawn.
    pub fn first(&self) -> Option<Rect> {
        self.first.get()
    }

    /// Takes how much is shown, from 0 to 1, of a part of the page that is `open` or
    /// folded.
    pub fn folding(&self, open: bool, openness: f32) {
        if openness != if open { 1.0 } else { 0.0 } {
            self.moving.set(true);
        }
    }

    pub fn is_moving(&self) -> bool {
        self.moving.get()
    }

    /// `text` with what the search finds in it highlighted.
    pub fn text(&self, text: UiText) -> Shown {
        let found = self
            .query
            .as_ref()
            .map(|query| query.ranges(&text))
            .unwrap_or_default();
        Shown::from(text).highlight(found)
    }

    /// The label of `field`: highlighted whole when only its key, which is not shown,
    /// holds the search.
    pub fn field(&self, lang: Lang, field: Field) -> Shown {
        let label = i18n::text(lang, &Msg::Settings(SettingsMsg::Field(field)));
        let by_key = self.query.as_ref().is_some_and(|query| {
            !query.found_in(&label)
                && !query.found_in(&i18n::text(
                    lang,
                    &Msg::Settings(SettingsMsg::FieldHint(field)),
                ))
                && model::key(field).is_some_and(|key| query.found_in(&key))
        });
        if by_key {
            let whole = 0..label.len();
            return Shown::from(label).highlight(vec![whole]);
        }
        self.text(label)
    }

    /// Draws `text`, a label of the page.
    pub fn label(&self, ui: &mut Ui, text: Shown) -> Response {
        let marked = text.is_highlighted();
        self.note(marked, ui.show_label(text))
    }

    /// Draws `text`, a heading of the page.
    pub fn heading(&self, ui: &mut Ui, text: Shown) -> Response {
        let marked = text.is_highlighted();
        self.note(marked, ui.show_heading(text))
    }

    /// Draws `text`, a label of the page wrapped in the width of its column.
    pub fn wrapped(&self, ui: &mut Ui, text: Shown) -> Response {
        let marked = text.is_highlighted();
        let text = text.into_widget_text(ui, FontSelection::Default);
        self.note(marked, with_arrow(ui.add(Label::new(text).wrap())))
    }

    /// The [`chip`] of `shortcut`.
    pub fn chip(&self, ui: &Ui, shortcut: &str) -> Button<'static> {
        let text = self.text(UiText::user(shortcut));
        chip(text.into_widget_text(ui, TextStyle::Button))
    }

    /// Draws a checkbox of the page, with `text` next to it.
    pub fn checkbox(&self, ui: &mut Ui, on: &mut bool, text: Shown) -> Response {
        let marked = text.is_highlighted();
        let text = text.into_widget_text(ui, TextStyle::Button);
        self.note(marked, ui.checkbox(on, text))
    }

    /// Draws `text`, an entry of a list of the page.
    pub fn selectable(&self, ui: &mut Ui, selected: bool, text: Shown) -> Response {
        let marked = text.is_highlighted();
        self.note(marked, ui.show_selectable(selected, text))
    }

    /// Draws the bold title of a box, above it.
    pub fn title(&self, ui: &mut Ui, lang: Lang, title: SettingsGroup) {
        let title = i18n::text(lang, &Msg::Settings(SettingsMsg::SettingsGroup(title)));
        self.label(ui, self.text(title).strong());
    }

    fn note(&self, marked: bool, response: Response) -> Response {
        if marked && self.first.get().is_none() {
            self.first.set(Some(response.rect));
        }
        response
    }
}
