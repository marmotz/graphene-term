//! The help of the application: the user guide shown in a panel on the right of the
//! window, drawn in the window's egui layer (`renderer::egui_layer`).
//!
//! [`HelpPanel`] holds what the panel shows (the page, the history of the pages seen,
//! its width, the search) and lays it out; the session places it and gives it the
//! events of the window that fall on it. [`guide`] holds the embedded pages, [`search`]
//! searches them.

pub mod actions;
pub mod guide;
pub mod markdown;
pub mod onboarding;
pub mod search;
pub mod shortcuts;
pub mod theme;
pub mod tips;
pub mod view;
pub mod whats_new;

use crate::i18n::ActionMsg;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use egui::style::StyleModifier;
use egui::{
    Align, CentralPanel, Color32, ComboBox, CornerRadius, CursorIcon, FontId, Frame, Id, Layout,
    Margin, OpenUrl, Panel, Pos2, Rect, Response, ScrollArea, Sense, Shape, Stroke, Ui, UiBuilder,
    pos2, vec2,
};

use crate::i18n::{self, Lang, Msg, SettingsField, TerminalMsg, UiText};
use crate::input::Action;
use crate::input::keybindings::Keybindings;
use crate::renderer::egui_layer::search_box::{cross, search_box};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings;
use crate::terminal::layout::Rect as Area;
use crate::update::{self, changelog};

use self::guide::{GuideLang, LinkTarget};
use self::markdown::Document;
use self::search::{GuideIndex, Hit};
use self::shortcuts::ShortcutSheet;
use self::theme::{Faces, MAX_LINE, PAGE_MARGIN, RADIUS, SMALL, Shade, Theme};
use self::view::View;
use self::whats_new::WhatsNewPage;

/// Width of the panel when it was never resized, in logical points.
pub const DEFAULT_WIDTH: f32 = 420.0;
/// Narrowest the panel gets, in logical points, unless the window is too narrow.
pub const MIN_WIDTH: f32 = 280.0;
/// Widest the panel gets, as a share of the window's width.
pub const MAX_SHARE: f32 = 0.6;
/// Columns of terminal the panel always leaves on its left.
pub const MIN_COLUMNS: u16 = 20;
/// Width of the grip on the left edge of the panel, in logical points.
const GRIP_WIDTH: f32 = 4.0;
/// Side of the square buttons of the header, in points.
const BUTTON: f32 = 28.0;
/// Space between the controls of the header, in points.
const CONTROL_GAP: f32 = 6.0;

/// Something the help panel can be opened on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpTopic {
    /// A page of the guide, by its file name, at a heading when `anchor` is given.
    Page {
        page: &'static str,
        anchor: Option<String>,
    },
    /// A section of a page of the guide, by its anchor in the English guide: the panel
    /// finds the same heading in the other languages.
    Section {
        page: &'static str,
        anchor: &'static str,
    },
    /// The reference of a setting, in the configuration page.
    Setting(SettingsField),
    /// The cheat sheet of the shortcuts.
    Shortcuts,
    /// The section of the guide on an action (see [`actions::section`]).
    Action(Action),
    /// The version log: the changes after an update (`Some`), or the whole history. The
    /// range is boxed: the topic of a palette entry stays small.
    WhatsNew(Option<Box<update::Range>>),
}

impl HelpTopic {
    /// The first page of the guide.
    pub fn index() -> Self {
        HelpTopic::Page {
            page: guide::INDEX,
            anchor: None,
        }
    }

    /// The welcome page.
    pub fn welcome() -> Self {
        HelpTopic::Page {
            page: guide::WELCOME,
            anchor: None,
        }
    }

    /// The page the topic is on and the heading it points at.
    fn location(&self) -> Location {
        match self {
            HelpTopic::Page { page, anchor } => Location {
                page,
                anchor: anchor.clone().map(Anchor::Heading),
            },
            HelpTopic::Section { page, anchor } => Location {
                page,
                anchor: Some(Anchor::Translated(anchor)),
            },
            HelpTopic::Setting(field) => Location {
                page: CONFIGURATION,
                anchor: Some(Anchor::Setting(*field)),
            },
            HelpTopic::Shortcuts => Location {
                page: SHORTCUTS,
                anchor: None,
            },
            HelpTopic::Action(action) => {
                let (page, anchor) = actions::section(*action);
                Location {
                    page,
                    anchor: Some(Anchor::Translated(anchor)),
                }
            }
            HelpTopic::WhatsNew(_) => Location {
                page: WHATS_NEW,
                anchor: None,
            },
        }
    }
}

/// The page of the guide holding the reference of the settings.
const CONFIGURATION: &str = "configuration.md";
/// The page of the cheat sheet of the shortcuts, generated rather than read: no file
/// of the guide has this name.
const SHORTCUTS: &str = "shortcuts";
/// The page of the version log, drawn by code ([`whats_new`]) like the cheat sheet: no
/// file of the guide has this name.
const WHATS_NEW: &str = "whats_new";
/// The page of the guide on the shortcuts.
const KEYBINDINGS: &str = "keybindings.md";

/// A place in the guide: a page, and a heading of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Location {
    page: &'static str,
    anchor: Option<Anchor>,
}

impl Location {
    /// The anchor of the heading in the page of `lang`, if the page has it.
    fn anchor(&self, lang: GuideLang) -> Option<String> {
        match self.anchor.as_ref()? {
            Anchor::Heading(anchor) => Some(anchor.clone()),
            Anchor::Setting(field) => {
                let (_, markdown) = lang.page(self.page)?;
                let (table, key) = settings::reference(*field);
                guide::setting_anchor(markdown, table, key)
            }
            Anchor::Translated(anchor) => {
                let (_, english) = GuideLang::En.page(self.page)?;
                let (_, markdown) = lang.page(self.page)?;
                guide::translated_anchor(english, markdown, anchor)
            }
        }
    }
}

/// A heading of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Anchor {
    /// By its anchor, the same in every language.
    Heading(String),
    /// The reference of a setting, whose heading may be translated.
    Setting(SettingsField),
    /// By its anchor in the English guide: in another language, the heading at the
    /// same place of the page, whose text is translated.
    Translated(&'static str),
}

/// What the panel asks of the window after a frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelRequests {
    /// The close button was pressed.
    pub close: bool,
    /// The grip was moved: the panel wants this width, in logical points.
    pub width: Option<f32>,
    /// The grip was released: the width is the one to remember.
    pub resized: bool,
    /// The shade was switched: the one to remember.
    pub shade: Option<Shade>,
    /// "Edit" of the cheat sheet: the shortcuts section of the settings.
    pub edit_shortcuts: bool,
}

/// Where the page shown scrolls to in its next frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scroll {
    /// Where it was.
    Stay,
    Top,
    /// The heading of the place shown.
    Heading,
    /// The match of the search gone to.
    Match,
}

/// What the search found in a page, shown highlighted.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    lang: GuideLang,
    page: &'static str,
    /// The bytes found, as bytes of the page with its anchors.
    ranges: Vec<Range<usize>>,
    /// The index in `ranges` of the match gone to.
    active: Option<usize>,
}

/// The help panel of a window.
pub struct HelpPanel {
    /// Whether the panel is shown.
    open: bool,
    /// Whether the panel has the keyboard: a press fell in it since it opened.
    pub focused: bool,
    /// The places seen, oldest first, and the one shown.
    history: Vec<Location>,
    shown: usize,
    /// The width wanted, in logical points; the window may show it narrower.
    width: f32,
    /// The pages read, once each.
    documents: HashMap<(GuideLang, &'static str), Arc<Document>>,
    /// Where the page scrolls to in the next frame.
    scroll: Scroll,
    /// What the frames since the last [`Self::take_requests`] asked.
    requests: PanelRequests,
    /// The grip is being moved.
    resizing: bool,
    /// The text of the search field.
    query: String,
    /// The sections found for `query`, and the language they were searched in.
    hits: Vec<Hit>,
    hits_lang: Option<GuideLang>,
    /// The sections found are shown in place of the page.
    show_hits: bool,
    /// The pages of each language read for the search, at its first search.
    indexes: HashMap<GuideLang, GuideIndex>,
    /// The matches of the hit opened, highlighted in its page.
    found: Option<Found>,
    /// The link under the mouse in the last frame, by its index in the page.
    hovered: Option<usize>,
    /// The shade chosen with the button of the header; `None` follows the terminal.
    shade: Option<Shade>,
    /// The filter and the groups unfolded of the cheat sheet of the shortcuts.
    sheet: ShortcutSheet,
    /// The versions unfolded of the version log.
    whats_new: WhatsNewPage,
    /// Where the controls of the header were drawn in the last frame.
    #[cfg(test)]
    controls: Vec<Rect>,
}

impl Default for HelpPanel {
    fn default() -> Self {
        Self {
            open: false,
            focused: false,
            history: vec![HelpTopic::index().location()],
            shown: 0,
            width: DEFAULT_WIDTH,
            documents: HashMap::new(),
            scroll: Scroll::Top,
            requests: PanelRequests::default(),
            resizing: false,
            query: String::new(),
            hits: Vec::new(),
            hits_lang: None,
            show_hits: false,
            indexes: HashMap::new(),
            found: None,
            hovered: None,
            shade: None,
            sheet: ShortcutSheet::default(),
            whats_new: WhatsNewPage::default(),
            #[cfg(test)]
            controls: Vec::new(),
        }
    }
}

impl HelpPanel {
    /// Whether the panel is shown.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Shows the panel, `width` points wide, on the page seen last: the index the
    /// first time.
    pub fn open(&mut self, width: f32) {
        self.open = true;
        self.width = width;
        self.focused = false;
    }

    /// Hides the panel; it opens again on the same page.
    pub fn close(&mut self) {
        self.open = false;
        self.focused = false;
        self.resizing = false;
    }

    /// The width wanted, in logical points.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Takes `width`, in logical points, as the width wanted: the one shown once the
    /// grip is released.
    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    /// Whether the grip is being moved.
    pub fn resizing(&self) -> bool {
        self.resizing
    }

    /// Shows `topic`, after the page shown in the history.
    pub fn show_topic(&mut self, topic: &HelpTopic) {
        if let HelpTopic::WhatsNew(since) = topic {
            self.whats_new.open(
                changelog::versions(),
                since.as_deref().cloned(),
                &update::current_version(),
            );
        }
        let location = topic.location();
        self.history.truncate(self.shown + 1);
        self.history.push(location);
        self.shown = self.history.len() - 1;
        self.arrive();
    }

    /// Goes back to the page seen before, if any.
    pub fn back(&mut self) {
        if self.shown > 0 {
            self.shown -= 1;
            self.arrive();
        }
    }

    /// Goes forward to the page left by [`Self::back`], if any.
    pub fn forward(&mut self) {
        if self.shown + 1 < self.history.len() {
            self.shown += 1;
            self.arrive();
        }
    }

    /// The place shown.
    fn location(&self) -> &Location {
        &self.history[self.shown]
    }

    /// Whether the panel is open on the cheat sheet of the shortcuts.
    pub fn showing_shortcuts(&self) -> bool {
        self.open && !self.show_hits && self.location().page == SHORTCUTS
    }

    /// Whether the panel is open on the welcome page: no tip shows over it.
    pub fn showing_welcome(&self) -> bool {
        self.open && self.location().page == guide::WELCOME
    }

    /// Scrolls the place just shown into view: its heading, or the top of its page. The
    /// cheat sheet opens with its groups folded and no filter.
    fn arrive(&mut self) {
        self.hovered = None;
        if self.location().page == SHORTCUTS {
            self.sheet.reset();
        }
        self.scroll = if self.location().anchor.is_some() {
            Scroll::Heading
        } else {
            Scroll::Top
        };
    }

    /// The shade the panel is drawn in, the terminal's theme being dark or not.
    pub fn shade(&self, dark_terminal: bool) -> Shade {
        self.shade
            .unwrap_or_else(|| Shade::of_dark_mode(dark_terminal))
    }

    /// Takes `shade`, remembered, as the shade of the panel; `None` follows the
    /// terminal's theme.
    pub fn set_shade(&mut self, shade: Option<Shade>) {
        self.shade = shade;
    }

    /// Switches to the other shade than the one shown, the terminal's theme being dark
    /// or not; the window remembers it.
    fn switch_shade(&mut self, dark_terminal: bool) {
        let shade = self.shade(dark_terminal).toggled();
        self.shade = Some(shade);
        self.requests.shade = Some(shade);
    }

    /// Follows the link `url` clicked in the page shown in `lang`: a page of the guide
    /// is shown in the panel; any other address is given back, for the browser.
    pub fn follow(&mut self, lang: Lang, url: &str) -> Option<String> {
        match guide::resolve(GuideLang::of(lang), self.location().page, url) {
            LinkTarget::Page { page, anchor } => {
                self.show_topic(&HelpTopic::Page { page, anchor });
                None
            }
            LinkTarget::Browser(url) => Some(url),
        }
    }

    /// Searches the guide in `lang` for the text of the search field.
    fn run_search(&mut self, lang: GuideLang) {
        self.clear_highlight();
        self.hits_lang = Some(lang);
        if self.query.trim().is_empty() {
            self.hits.clear();
            self.show_hits = false;
            return;
        }
        let index = self
            .indexes
            .entry(lang)
            .or_insert_with(|| GuideIndex::new(lang));
        self.hits = index.search(&self.query);
        self.show_hits = true;
    }

    /// Shows the section of the hit `index` in `lang`, the matches of its page
    /// highlighted, its own first match as the one gone to.
    fn open_hit(&mut self, lang: GuideLang, index: usize) {
        let Some(hit) = self.hits.get(index).cloned() else {
            return;
        };
        let ranges: Vec<_> = self
            .hits
            .iter()
            .filter(|other| other.page == hit.page)
            .flat_map(|other| other.ranges.iter().cloned())
            .collect();
        let active = hit
            .ranges
            .first()
            .and_then(|first| ranges.iter().position(|range| range == first));
        self.show_hits = false;
        self.show_topic(&HelpTopic::Page {
            page: hit.page,
            anchor: hit.anchor,
        });
        self.found = Some(Found {
            lang,
            page: hit.page,
            ranges,
            active,
        });
        self.scroll = Scroll::Match;
    }

    /// Removes the highlight of the matches of the last search.
    fn clear_highlight(&mut self) {
        self.found = None;
    }

    /// Takes what the frames since the last call asked of the window.
    pub fn take_requests(&mut self) -> PanelRequests {
        std::mem::take(&mut self.requests)
    }

    /// `page` in `lang`, read.
    fn document(&mut self, lang: GuideLang, page: &'static str) -> Arc<Document> {
        self.documents
            .entry((lang, page))
            .or_insert_with(|| {
                let markdown = lang.page(page).map_or("", |(_, markdown)| markdown);
                Arc::new(Document::parse(&guide::with_anchors(markdown)))
            })
            .clone()
    }

    /// Lays the panel out in `rect`, in points, its texts in `lang`; the cheat sheet
    /// shows the shortcuts of `keys`.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, lang: Lang, keys: &Keybindings) {
        let guide = GuideLang::of(lang);
        let dark_terminal = ui.visuals().dark_mode;
        let theme = self.shade(dark_terminal).theme();
        #[cfg(test)]
        self.controls.clear();
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            *ui.visuals_mut() = theme::visuals(theme);
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, theme.background);
            Panel::top("help_header")
                .resizable(false)
                .frame(Frame::new().fill(theme.background).inner_margin(Margin {
                    left: 14,
                    right: 12,
                    top: 10,
                    bottom: 12,
                }))
                .show(ui, |ui| self.header(ui, lang, guide, theme, dark_terminal));
            Panel::bottom("help_footer")
                .resizable(false)
                .frame(Frame::new().fill(theme.background).inner_margin(Margin {
                    left: 14,
                    right: 12,
                    top: 8,
                    bottom: 8,
                }))
                .show(ui, |ui| self.footer(ui, lang, guide, theme));
            CentralPanel::default()
                .frame(Frame::new().fill(theme.background))
                .show(ui, |ui| {
                    if self.show_hits {
                        self.hits_list(ui, lang, guide, theme);
                    } else if self.location().page == SHORTCUTS {
                        self.cheat_sheet(ui, lang, keys, theme);
                    } else if self.location().page == WHATS_NEW {
                        self.version_log(ui, lang, theme);
                    } else {
                        self.body(ui, lang, guide, theme);
                    }
                });
            self.grip(ui, rect, theme);
        });
    }

    /// The buttons back and forward, the menu of the pages, the shade and close
    /// buttons; under them, the search field.
    fn header(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        guide: GuideLang,
        theme: &'static Theme,
        dark_terminal: bool,
    ) {
        ui.spacing_mut().item_spacing = vec2(CONTROL_GAP, 10.0);
        ui.spacing_mut().interact_size.y = BUTTON;
        ui.spacing_mut().button_padding = vec2(10.0, 5.0);
        ui.horizontal(|ui| {
            let back = icon_button(ui, theme, self.shown > 0, Icon::Back)
                .on_hover_text(i18n::text(lang, &Msg::Terminal(TerminalMsg::HelpBack)));
            self.note_control(&back);
            if back.clicked() {
                self.back();
            }
            let forward = icon_button(
                ui,
                theme,
                self.shown + 1 < self.history.len(),
                Icon::Forward,
            )
            .on_hover_text(i18n::text(lang, &Msg::Terminal(TerminalMsg::HelpForward)));
            self.note_control(&forward);
            if forward.clicked() {
                self.forward();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = icon_button(ui, theme, true, Icon::Close)
                    .on_hover_text(i18n::text(lang, &Msg::Terminal(TerminalMsg::Close)));
                self.note_control(&close);
                if close.clicked() {
                    self.requests.close = true;
                }
                let (icon, tip) = match self.shade(dark_terminal) {
                    Shade::Dark => (Icon::Sun, Msg::Terminal(TerminalMsg::HelpLightTheme)),
                    Shade::Light => (Icon::Moon, Msg::Terminal(TerminalMsg::HelpDarkTheme)),
                };
                let shade =
                    icon_button(ui, theme, true, icon).on_hover_text(i18n::text(lang, &tip));
                self.note_control(&shade);
                if shade.clicked() {
                    self.switch_shade(dark_terminal);
                }
                let menu = self.pages_menu(ui, lang, guide, theme);
                self.note_control(&menu);
            });
        });
        self.search_field(ui, lang, guide, theme);
    }

    /// Notes where a control of the header was drawn, for the tests.
    #[cfg_attr(
        not(test),
        expect(clippy::unused_self, reason = "notes only in the tests")
    )]
    fn note_control(&mut self, response: &Response) {
        #[cfg(test)]
        self.controls.push(response.rect);
        #[cfg(not(test))]
        let _ = response;
    }

    /// The search field, under the buttons. A search runs as it is typed, and shows
    /// its sections again when the field is clicked.
    fn search_field(&mut self, ui: &mut Ui, lang: Lang, guide: GuideLang, theme: &Theme) {
        let field = search_box(
            ui,
            &mut self.query,
            "help_search",
            lang,
            Msg::Terminal(TerminalMsg::HelpSearch),
            theme.search_box(),
        );
        self.note_control(&field.response);
        if field.cleared
            || field.response.changed()
            || self.hits_lang.is_some_and(|searched| searched != guide)
        {
            self.run_search(guide);
        } else if field.response.gained_focus() && !self.query.trim().is_empty() {
            self.show_hits = true;
        }
    }

    /// The cheat sheet of the shortcuts of `keys`, scrolled, in the column of a page.
    fn cheat_sheet(&mut self, ui: &mut Ui, lang: Lang, keys: &Keybindings, theme: &Theme) {
        let mut area = ScrollArea::vertical()
            .id_salt(("help_page", SHORTCUTS))
            .auto_shrink(false);
        if self.scroll != Scroll::Stay {
            area = area.vertical_scroll_offset(0.0);
            self.scroll = Scroll::Stay;
        }
        let faces = Faces::of(ui.ctx());
        let outcome = area
            .show(ui, |ui| {
                let (left, content) = page_columns(ui.available_width());
                ui.add_space(18.0);
                let column = Rect::from_min_size(
                    ui.cursor().min + vec2(left, 0.0),
                    vec2(content, f32::INFINITY),
                );
                let outcome = ui
                    .scope_builder(UiBuilder::new().max_rect(column), |ui| {
                        self.sheet.show(ui, lang, keys, theme, &faces)
                    })
                    .inner;
                ui.add_space(40.0);
                outcome
            })
            .inner;
        if outcome.edit {
            self.requests.edit_shortcuts = true;
        }
        if outcome.guide {
            self.show_topic(&HelpTopic::Page {
                page: KEYBINDINGS,
                anchor: None,
            });
        }
    }

    /// The version log, scrolled, in the column of a page. A link of an entry is
    /// followed like one of a page of the guide.
    fn version_log(&mut self, ui: &mut Ui, lang: Lang, theme: &Theme) {
        let mut area = ScrollArea::vertical()
            .id_salt(("help_page", WHATS_NEW))
            .auto_shrink(false);
        if self.scroll != Scroll::Stay {
            area = area.vertical_scroll_offset(0.0);
            self.scroll = Scroll::Stay;
        }
        let faces = Faces::of(ui.ctx());
        let current = update::current_version();
        let outcome = area
            .show(ui, |ui| {
                let (left, content) = page_columns(ui.available_width());
                ui.add_space(18.0);
                let column = Rect::from_min_size(
                    ui.cursor().min + vec2(left, 0.0),
                    vec2(content, f32::INFINITY),
                );
                let outcome = ui
                    .scope_builder(UiBuilder::new().max_rect(column), |ui| {
                        self.whats_new.show(
                            ui,
                            changelog::versions(),
                            &current,
                            lang,
                            theme,
                            &faces,
                        )
                    })
                    .inner;
                ui.add_space(40.0);
                outcome
            })
            .inner;
        if let Some(link) = outcome.link
            && let Some(url) = self.follow(lang, &link)
        {
            ui.ctx().open_url(OpenUrl::new_tab(url));
        }
    }

    /// The sections found by the search, each a row with its page under it; a click
    /// shows it.
    fn hits_list(&mut self, ui: &mut Ui, lang: Lang, guide: GuideLang, theme: &Theme) {
        let mut chosen = None;
        let faces = Faces::of(ui.ctx());
        ScrollArea::vertical()
            .id_salt("help_hits")
            .auto_shrink(false)
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin {
                        left: 10,
                        right: 10,
                        top: 12,
                        bottom: 16,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                        let count = if self.hits.is_empty() {
                            Msg::Terminal(TerminalMsg::HelpNoResults)
                        } else {
                            Msg::Terminal(TerminalMsg::HelpResults {
                                count: self.hits.len(),
                            })
                        };
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            ui.show_label(i18n::text(lang, &count).small().color(theme.muted));
                        });
                        ui.add_space(6.0);
                        for (index, hit) in self.hits.iter().enumerate() {
                            if hit_row(ui, hit, theme, &faces).clicked() {
                                chosen = Some(index);
                            }
                        }
                    });
            });
        if let Some(index) = chosen {
            self.open_hit(guide, index);
        }
    }

    /// The menu of the pages of the guide, by title, showing the page shown, as wide
    /// as the room left in the header.
    fn pages_menu(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        guide: GuideLang,
        theme: &'static Theme,
    ) -> Response {
        let shown = self.location().page;
        let title = |markdown: &str, page: &str| {
            UiText::user(guide::title(markdown).unwrap_or_else(|| page.to_owned()))
        };
        let sheet_title = i18n::text(lang, &Msg::Action(ActionMsg::ShowShortcuts));
        let log_title = i18n::text(lang, &Msg::Terminal(TerminalMsg::WhatsNewTitle));
        let selected = if shown == SHORTCUTS {
            sheet_title.clone()
        } else if shown == WHATS_NEW {
            log_title.clone()
        } else {
            guide.page(shown).map_or_else(
                || UiText::user(shown),
                |(page, markdown)| title(markdown, page),
            )
        };
        let mut chosen = None;
        let response = ComboBox::from_id_salt("help_pages")
            .width(ui.available_width())
            .height(480.0)
            .selected_text(selected)
            .truncate()
            .popup_style(StyleModifier::from(move |style: &mut egui::Style| {
                style.visuals = theme::visuals(theme);
                style.spacing.button_padding = vec2(10.0, 6.0);
            }))
            .show_ui(ui, |ui| {
                if ui
                    .show_selectable(shown == SHORTCUTS, sheet_title)
                    .clicked()
                    && shown != SHORTCUTS
                {
                    chosen = Some(HelpTopic::Shortcuts);
                }
                if ui.show_selectable(shown == WHATS_NEW, log_title).clicked() && shown != WHATS_NEW
                {
                    chosen = Some(HelpTopic::WhatsNew(None));
                }
                ui.separator();
                for &(page, markdown) in guide.pages() {
                    if ui
                        .show_selectable(page == shown, title(markdown, page))
                        .clicked()
                        && page != shown
                    {
                        chosen = Some(HelpTopic::Page { page, anchor: None });
                    }
                }
            })
            .response;
        if let Some(topic) = chosen {
            self.show_topic(&topic);
        }
        response
    }

    /// The page shown, scrolled, at a reading width.
    fn body(&mut self, ui: &mut Ui, lang: Lang, guide: GuideLang, theme: &Theme) {
        let page = self.location().page;
        let mut area = ScrollArea::vertical()
            .id_salt(("help_page", page))
            .auto_shrink(false);
        if self.scroll == Scroll::Top {
            area = area.vertical_scroll_offset(0.0);
            self.scroll = Scroll::Stay;
        }
        let id = viewer_id(guide, page);
        let document = self.document(guide, page);
        let faces = Faces::of(ui.ctx());
        let copy = i18n::text(lang, &Msg::Action(ActionMsg::Copy));
        let found = self
            .found
            .as_ref()
            .filter(|found| found.lang == guide && found.page == page);
        let view = View {
            doc: &document,
            theme,
            faces: &faces,
            found: found.map_or(&[], |found| found.ranges.as_slice()),
            active: found.and_then(|found| found.active),
            hovered: self.hovered,
            copy: copy.as_str(),
        };
        let heading = (self.scroll == Scroll::Heading)
            .then(|| self.location().anchor(guide))
            .flatten();
        let scroll = self.scroll;
        let outcome = area
            .show(ui, |ui| {
                let width = ui.available_width();
                let (left, content) = page_columns(width);
                ui.add_space(18.0);
                let column = Rect::from_min_size(
                    ui.cursor().min + vec2(left, 0.0),
                    vec2(content, f32::INFINITY),
                );
                let outcome = ui
                    .scope_builder(UiBuilder::new().max_rect(column), |ui| view.show(ui, id))
                    .inner;
                ui.add_space(40.0);
                match scroll {
                    Scroll::Heading => {
                        let target = outcome
                            .headings
                            .iter()
                            .find(|(anchor, _)| Some(anchor) == heading.as_ref());
                        if let Some((_, rect)) = target {
                            ui.scroll_to_rect(rect.expand2(vec2(0.0, 14.0)), Some(Align::TOP));
                        }
                    }
                    Scroll::Match => {
                        if let Some(rect) = outcome.active {
                            ui.scroll_to_rect(rect, Some(Align::Center));
                        }
                    }
                    Scroll::Stay | Scroll::Top => {}
                }
                outcome
            })
            .inner;
        if matches!(self.scroll, Scroll::Heading | Scroll::Match) {
            self.scroll = Scroll::Stay;
        }
        self.hovered = outcome.hovered;
        if let Some(url) = outcome.clicked {
            ui.ctx().open_url(OpenUrl::same_tab(url));
        }
    }

    /// The link opening the page shown on GitHub, small, with an arrow out.
    fn footer(&mut self, ui: &mut Ui, lang: Lang, guide: GuideLang, theme: &Theme) {
        let page = self.location().page;
        let text: String = i18n::text(lang, &Msg::Terminal(TerminalMsg::HelpOnline)).into();
        let font = FontId::proportional(SMALL.size);
        let galley = ui.painter().layout_no_wrap(text, font, theme.muted);
        let size = vec2(galley.size().x + 16.0, SMALL.line + 4.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let color = if response.hovered() {
            theme.accent_hover
        } else {
            theme.muted
        };
        let text_pos = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        let text_right = text_pos.x + galley.size().x;
        if response.hovered() {
            ui.painter().hline(
                rect.left()..=text_right,
                text_pos.y + galley.size().y,
                Stroke::new(1.0, color),
            );
        }
        ui.painter()
            .galley_with_override_text_color(text_pos, galley, color);
        for shape in icon_shapes(
            Icon::External,
            pos2(text_right + 9.0, rect.center().y),
            color,
        ) {
            ui.painter().add(shape);
        }
        if response.clicked() {
            // The cheat sheet is not online: the page of the guide on the shortcuts is.
            // The version log is the journal of the repository.
            let address = match page {
                SHORTCUTS => guide.online(KEYBINDINGS),
                WHATS_NEW => guide::changelog_online(),
                page => guide.online(page),
            };
            ui.ctx().open_url(OpenUrl::new_tab(address));
        }
    }

    /// The grip on the left edge of `rect`, moved to resize the panel: a line, stronger
    /// under the mouse.
    fn grip(&mut self, ui: &mut Ui, rect: Rect, theme: &Theme) {
        let grip = grip_rect(rect);
        let response = ui
            .interact(grip, Id::unique("help_grip"), Sense::drag())
            .on_hover_and_drag_cursor(CursorIcon::ResizeColumn);
        let stroke = if response.hovered() || response.dragged() {
            Stroke::new(2.0, theme.accent)
        } else {
            Stroke::new(1.0, theme.border)
        };
        ui.painter()
            .vline(rect.left() + stroke.width / 2.0, rect.y_range(), stroke);
        self.resizing = response.dragged();
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let width = dragged_width(rect.right(), pointer.x);
            if width != self.width {
                self.width = width;
                self.requests.width = Some(width);
            }
        }
        if response.drag_stopped() {
            self.requests.resized = true;
        }
    }
}

/// The left margin and the width of the column of the page in a body `width` points
/// wide: at least [`PAGE_MARGIN`] on each side, at most [`MAX_LINE`] wide, centered.
fn page_columns(width: f32) -> (f32, f32) {
    let content = (width - 2.0 * PAGE_MARGIN).clamp(0.0, MAX_LINE);
    let left = ((width - content) / 2.0).max(PAGE_MARGIN.min(width / 2.0));
    (left, content)
}

/// A section found by the search: its title, its page under it in small text; the
/// row is tinted under the mouse.
fn hit_row(ui: &mut Ui, hit: &Hit, theme: &Theme, faces: &Faces) -> Response {
    let width = ui.available_width();
    let padding = vec2(10.0, 8.0);
    let wrap = (width - 2.0 * padding.x).max(0.0);
    let section = hit_title(hit);
    let title = ui.painter().layout(
        section.to_owned(),
        faces.font(theme::BODY.size, true, false),
        theme.heading,
        wrap,
    );
    let page = (section != hit.page_title).then(|| {
        ui.painter().layout(
            hit.page_title.clone(),
            FontId::proportional(SMALL.size),
            theme.muted,
            wrap,
        )
    });
    let gap = 2.0;
    let height =
        2.0 * padding.y + title.size().y + page.as_ref().map_or(0.0, |page| gap + page.size().y);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS), theme.hover);
    }
    let title_pos = rect.min + padding;
    let title_height = title.size().y;
    ui.painter().galley(title_pos, title, theme.heading);
    if let Some(page) = page {
        ui.painter()
            .galley(title_pos + vec2(0.0, title_height + gap), page, theme.muted);
    }
    response
}

/// The title a hit is listed under: its section, or its page before the first heading.
fn hit_title(hit: &Hit) -> &str {
    if hit.section.is_empty() {
        &hit.page_title
    } else {
        &hit.section
    }
}

/// An icon of the panel, drawn rather than written: the interface font may lack the
/// symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Icon {
    Back,
    Forward,
    Close,
    /// Switches to the light shade.
    Sun,
    /// Switches to the dark shade.
    Moon,
    /// Opens outside the application.
    External,
}

/// A square button of the header showing `icon`: tinted under the mouse, its icon
/// faded while it is disabled.
fn icon_button(ui: &mut Ui, theme: &Theme, enabled: bool, icon: Icon) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), sense);
    let hovered = enabled && response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS), theme.hover);
    }
    let color = if !enabled {
        mix(theme.background, theme.muted, 0.4)
    } else if hovered {
        theme.heading
    } else {
        theme.muted
    };
    let painter = ui.painter();
    for shape in icon_shapes(icon, rect.center(), color) {
        painter.add(shape);
    }
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The shapes of `icon` centered on `center`, about 14 points wide.
fn icon_shapes(icon: Icon, center: Pos2, color: Color32) -> Vec<Shape> {
    let stroke = Stroke::new(1.6, color);
    match icon {
        Icon::Back => vec![Shape::line(chevron(center, 4.5, Side::Left), stroke)],
        Icon::Forward => vec![Shape::line(chevron(center, 4.5, Side::Right), stroke)],
        Icon::Close => cross(center, color),
        Icon::Sun => {
            let mut shapes = vec![Shape::circle_stroke(center, 3.4, stroke)];
            for ray in 0..8 {
                let angle = ray as f32 * std::f32::consts::FRAC_PI_4;
                let direction = vec2(angle.cos(), angle.sin());
                shapes.push(Shape::line_segment(
                    [center + direction * 5.6, center + direction * 7.4],
                    Stroke::new(1.4, color),
                ));
            }
            shapes
        }
        Icon::Moon => crescent(center, color),
        Icon::External => {
            let stroke = Stroke::new(1.2, color);
            let tip = center + vec2(3.5, -3.5);
            vec![
                Shape::line_segment([center + vec2(-2.5, 2.5), tip], stroke),
                Shape::line(
                    vec![tip + vec2(-4.0, 0.0), tip, tip + vec2(0.0, 4.0)],
                    stroke,
                ),
            ]
        }
    }
}

/// The radius of the moon icon's disc.
const MOON_RADIUS: f32 = 6.0;
/// The disc cut out of the moon to leave a crescent: its offset from the moon's
/// center and its radius.
const MOON_BITE: (egui::Vec2, f32) = (vec2(3.2, -2.6), 5.0);
/// How many steps each arc of the crescent is drawn with.
const MOON_STEPS: usize = 24;

/// A crescent centered on `center`: the moon's disc without the bite, filled as a
/// single shape so no edge of the bite shows over the button.
fn crescent(center: Pos2, color: Color32) -> Vec<Shape> {
    let (offset, bite_radius) = MOON_BITE;
    let bite = center + offset;
    let distance = offset.length();
    let toward_bite = offset.y.atan2(offset.x);
    // Half the angle each circle spans between the two points where they cross.
    let outer_half = ((distance * distance + MOON_RADIUS * MOON_RADIUS
        - bite_radius * bite_radius)
        / (2.0 * distance * MOON_RADIUS))
        .acos();
    let bite_half = ((distance * distance + bite_radius * bite_radius - MOON_RADIUS * MOON_RADIUS)
        / (2.0 * distance * bite_radius))
        .acos();
    let at =
        |origin: Pos2, radius: f32, angle: f32| origin + vec2(angle.cos(), angle.sin()) * radius;
    // Both arcs run from one crossing point to the other: the outer one the long way
    // round, away from the bite, the inner one along the bite, inside the disc.
    let outer: Vec<Pos2> = (0..=MOON_STEPS)
        .map(|step| {
            let t = step as f32 / MOON_STEPS as f32;
            let angle = toward_bite + outer_half + t * (std::f32::consts::TAU - 2.0 * outer_half);
            at(center, MOON_RADIUS, angle)
        })
        .collect();
    let inner: Vec<Pos2> = (0..=MOON_STEPS)
        .map(|step| {
            let t = step as f32 / MOON_STEPS as f32;
            let angle = toward_bite + std::f32::consts::PI - bite_half + t * 2.0 * bite_half;
            at(bite, bite_radius, angle)
        })
        .collect();
    let mut mesh = egui::Mesh::default();
    for (outer, inner) in outer.iter().zip(&inner) {
        mesh.colored_vertex(*outer, color);
        mesh.colored_vertex(*inner, color);
    }
    for step in 0..MOON_STEPS as u32 {
        let first = step * 2;
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first + 1, first + 3, first + 2);
    }
    // A thin outline over the mesh's hard edge, so the crescent is smoothed like the
    // other icons.
    let outline: Vec<Pos2> = outer
        .iter()
        .copied()
        .chain(inner.iter().rev().skip(1).take(MOON_STEPS - 1).copied())
        .collect();
    vec![
        Shape::mesh(mesh),
        Shape::closed_line(outline, Stroke::new(0.8, color)),
    ]
}

/// `a` moved `t` of the way toward `b`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// Which way a chevron points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// The three points of a chevron centered on `center`, `half` points from its tip to
/// its middle, pointing to `side`.
fn chevron(center: Pos2, half: f32, side: Side) -> Vec<Pos2> {
    let tip = match side {
        Side::Left => -half,
        Side::Right => half,
    };
    vec![
        pos2(center.x - tip / 2.0, center.y - half),
        pos2(center.x + tip / 2.0, center.y),
        pos2(center.x - tip / 2.0, center.y + half),
    ]
}

/// The identifier of the view of `page` in `lang`.
fn viewer_id(lang: GuideLang, page: &str) -> Id {
    Id::unique(("help_viewer", lang, page))
}

/// The grip of the panel laid out in `rect`: a strip along its left edge.
fn grip_rect(rect: Rect) -> Rect {
    Rect::from_min_max(
        rect.left_top(),
        egui::pos2(rect.left() + GRIP_WIDTH, rect.bottom()),
    )
}

/// The width the grip asks for, in points, when the pointer is at `pointer` and the
/// panel ends at `right`: at least [`MIN_WIDTH`]. The window narrows it to what fits.
fn dragged_width(right: f32, pointer: f32) -> f32 {
    (right - pointer).max(MIN_WIDTH)
}

/// The width of the panel in a window `window` pixels wide at the `scale` of the
/// screen, in pixels: the `wanted` points, at least [`MIN_WIDTH`], at most
/// [`MAX_SHARE`] of the window, and never over the `reserved` pixels the terminal keeps
/// (its [`MIN_COLUMNS`]): in a narrow window, the panel takes what remains.
pub fn panel_width(wanted: f32, scale: f32, window: f32, reserved: f32) -> f32 {
    let wanted = wanted.max(MIN_WIDTH) * scale;
    let most = (window * MAX_SHARE).min(window - reserved).max(0.0);
    wanted.min(most).floor()
}

/// `area`, the window below the banner, split for a panel `width` pixels wide: what
/// is left for the tab bar and the panes, then the panel, on the right.
pub fn beside_panel(area: Area, width: f32) -> (Area, Area) {
    let width = width.clamp(0.0, area.width);
    let left = Area {
        width: area.width - width,
        ..area
    };
    let panel = Area {
        x: area.x + area.width - width,
        width,
        ..area
    };
    (left, panel)
}

#[cfg(test)]
mod tests;
