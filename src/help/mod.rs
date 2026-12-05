//! The help of the application: the user guide shown in a panel on the right of the
//! window, drawn in the window's egui layer (`renderer::egui_layer`).
//!
//! [`HelpPanel`] holds what the panel shows (the page, the history of the pages seen,
//! its width) and lays it out; the session places it and gives it the events of the
//! window that fall on it. [`guide`] holds the embedded pages.

pub mod guide;

use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Align, Button, CentralPanel, ComboBox, CursorIcon, Id, Layout, Panel, Rect, ScrollArea, Sense,
    Ui, UiBuilder,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::i18n::{self, Lang, Msg, UiText};
use crate::renderer::egui_layer::text::Texts;
use crate::terminal::layout::Rect as Area;

use self::guide::{GuideLang, LinkTarget};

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

/// Something the help panel can be opened on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpTopic {
    /// A page of the guide, by its file name, at a heading when `anchor` is given.
    Page {
        page: &'static str,
        anchor: Option<String>,
    },
}

impl HelpTopic {
    /// The first page of the guide.
    pub fn index() -> Self {
        HelpTopic::Page {
            page: guide::INDEX,
            anchor: None,
        }
    }

    /// The page the topic is on and the heading it points at.
    fn location(&self) -> Location {
        match self {
            HelpTopic::Page { page, anchor } => Location {
                page,
                anchor: anchor.clone(),
            },
        }
    }
}

/// A place in the guide: a page, and a heading of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Location {
    page: &'static str,
    anchor: Option<String>,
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
    /// The pages with their anchors, prepared once.
    pages: HashMap<(GuideLang, &'static str), Arc<str>>,
    cache: CommonMarkCache,
    /// The page shown scrolls back to its top in the next frame.
    to_top: bool,
    /// What the frames since the last [`Self::take_requests`] asked.
    requests: PanelRequests,
    /// The grip is being moved.
    resizing: bool,
}

impl Default for HelpPanel {
    fn default() -> Self {
        Self {
            open: false,
            focused: false,
            history: vec![HelpTopic::index().location()],
            shown: 0,
            width: DEFAULT_WIDTH,
            pages: HashMap::new(),
            cache: CommonMarkCache::default(),
            to_top: true,
            requests: PanelRequests::default(),
            resizing: false,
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

    /// Scrolls the place just shown into view: its heading, or the top of its page.
    fn arrive(&mut self) {
        let location = self.location().clone();
        match location.anchor {
            Some(anchor) => {
                self.to_top = false;
                for lang in GuideLang::ALL {
                    self.cache
                        .scroll_to_heading(&viewer_id(lang, location.page), Some(anchor.clone()));
                }
            }
            None => self.to_top = true,
        }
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

    /// Takes what the frames since the last call asked of the window.
    pub fn take_requests(&mut self) -> PanelRequests {
        std::mem::take(&mut self.requests)
    }

    /// The Markdown shown for `page` in `lang`, with the anchors of its headings.
    fn markdown(&mut self, lang: GuideLang, page: &'static str) -> Arc<str> {
        self.pages
            .entry((lang, page))
            .or_insert_with(|| {
                let markdown = lang.page(page).map_or("", |(_, markdown)| markdown);
                guide::with_anchors(markdown).into()
            })
            .clone()
    }

    /// Lays the panel out in `rect`, in points, its texts in `lang`.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, lang: Lang) {
        let guide = GuideLang::of(lang);
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            Panel::top("help_header")
                .resizable(false)
                .show(ui, |ui| self.header(ui, lang, guide));
            Panel::bottom("help_footer")
                .resizable(false)
                .show(ui, |ui| {
                    ui.add_space(2.0);
                    let page = self.location().page;
                    ui.hyperlink_to(i18n::text(lang, &Msg::HelpOnline), guide.online(page));
                });
            CentralPanel::default().show(ui, |ui| self.body(ui, guide));
            self.grip(ui, rect);
        });
    }

    /// The buttons back and forward, the menu of the pages and the close button.
    fn header(&mut self, ui: &mut Ui, lang: Lang, guide: GuideLang) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let back = arrow_button(ui, self.shown > 0, Side::Left)
                .on_hover_text(i18n::text(lang, &Msg::HelpBack));
            if back.clicked() {
                self.back();
            }
            let forward = arrow_button(ui, self.shown + 1 < self.history.len(), Side::Right)
                .on_hover_text(i18n::text(lang, &Msg::HelpForward));
            if forward.clicked() {
                self.forward();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = ui
                    .add(Button::new(UiText::symbol("×")))
                    .on_hover_text(i18n::text(lang, &Msg::Close));
                if close.clicked() {
                    self.requests.close = true;
                }
                self.pages_menu(ui, guide);
            });
        });
        ui.add_space(2.0);
    }

    /// The menu of the pages of the guide, by title, showing the page shown.
    fn pages_menu(&mut self, ui: &mut Ui, guide: GuideLang) {
        let shown = self.location().page;
        let title = |markdown: &str, page: &str| {
            UiText::user(guide::title(markdown).unwrap_or_else(|| page.to_owned()))
        };
        let selected = guide.page(shown).map_or_else(
            || UiText::user(shown),
            |(page, markdown)| title(markdown, page),
        );
        let mut chosen = None;
        ComboBox::from_id_salt("help_pages")
            .width(ui.available_width())
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for &(page, markdown) in guide.pages() {
                    if ui
                        .show_selectable(page == shown, title(markdown, page))
                        .clicked()
                        && page != shown
                    {
                        chosen = Some(page);
                    }
                }
            });
        if let Some(page) = chosen {
            self.show_topic(&HelpTopic::Page { page, anchor: None });
        }
    }

    /// The page shown, scrolled.
    fn body(&mut self, ui: &mut Ui, guide: GuideLang) {
        let page = self.location().page;
        let mut area = ScrollArea::vertical()
            .id_salt(("help_page", page))
            .auto_shrink(false);
        if std::mem::take(&mut self.to_top) {
            area = area.vertical_scroll_offset(0.0);
        }
        let id = viewer_id(guide, page);
        // Shared, not borrowed from `self`: the view borrows the cache.
        let markdown = self.markdown(guide, page);
        area.show(ui, |ui| {
            CommonMarkViewer::new()
                .enable_scroll_to_heading(true)
                .show_with_id(id, ui, &mut self.cache, &markdown);
        });
    }

    /// The grip on the left edge of `rect`, moved to resize the panel.
    fn grip(&mut self, ui: &mut Ui, rect: Rect) {
        let grip = grip_rect(rect);
        let response = ui
            .interact(grip, Id::unique("help_grip"), Sense::drag())
            .on_hover_and_drag_cursor(CursorIcon::ResizeColumn);
        let visuals = ui.visuals();
        let stroke = if response.hovered() || response.dragged() {
            visuals.widgets.hovered.fg_stroke
        } else {
            visuals.widgets.noninteractive.bg_stroke
        };
        ui.painter().vline(rect.left(), rect.y_range(), stroke);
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

/// Which way an arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// A square button with a chevron pointing to `side`, drawn rather than written: the
/// interface font may lack the arrows.
fn arrow_button(ui: &mut Ui, enabled: bool, side: Side) -> egui::Response {
    let size = ui.spacing().interact_size.y;
    let response = ui.add_enabled(
        enabled,
        Button::new(UiText::symbol("")).min_size(egui::vec2(size, size)),
    );
    let color = if enabled {
        ui.style().interact(&response).fg_stroke.color
    } else {
        ui.visuals().weak_text_color()
    };
    ui.painter().add(egui::Shape::line(
        chevron(response.rect.center(), size / 6.0, side),
        egui::Stroke::new(1.5, color),
    ));
    response
}

/// The three points of a chevron centered on `center`, `half` points from its tip to
/// its middle, pointing to `side`.
fn chevron(center: egui::Pos2, half: f32, side: Side) -> Vec<egui::Pos2> {
    let tip = match side {
        Side::Left => -half,
        Side::Right => half,
    };
    vec![
        egui::pos2(center.x - tip / 2.0, center.y - half),
        egui::pos2(center.x + tip / 2.0, center.y),
        egui::pos2(center.x - tip / 2.0, center.y + half),
    ]
}

/// The identifier of the Markdown view of `page` in `lang`: each keeps its own place.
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
mod tests {
    use super::*;
    use crate::workspace::TabBarPosition;

    fn overlap(a: Area, b: Area) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn the_panel_and_the_panes_never_overlap_wherever_the_tab_bar_is() {
        let area = Area {
            x: 0.0,
            y: 40.0,
            width: 1600.0,
            height: 900.0,
        };
        let (left, panel) = beside_panel(area, 420.0);
        assert_eq!(panel.x, 1180.0);
        assert_eq!(panel.width, 420.0);
        assert_eq!((panel.y, panel.height), (area.y, area.height));
        assert_eq!(left.width + panel.width, area.width);
        for position in [
            TabBarPosition::Top,
            TabBarPosition::Bottom,
            TabBarPosition::Left,
            TabBarPosition::Right,
        ] {
            let panes = position.content_area(left, 60.0);
            assert!(!overlap(panes, panel), "{position:?}");
            assert!(panes.x + panes.width <= panel.x, "{position:?}");
        }
    }

    #[test]
    fn a_closed_panel_leaves_the_whole_area() {
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        };
        let (left, panel) = beside_panel(area, 0.0);
        assert_eq!(left, area);
        assert_eq!(panel.width, 0.0);
    }

    fn page(page: &'static str) -> HelpTopic {
        HelpTopic::Page { page, anchor: None }
    }

    #[test]
    fn the_panel_opens_on_the_index_then_on_the_page_seen_last() {
        let mut panel = HelpPanel::default();
        panel.open(DEFAULT_WIDTH);
        assert!(panel.is_open());
        assert_eq!(panel.location().page, guide::INDEX);
        panel.show_topic(&page("themes.md"));
        panel.close();
        assert!(!panel.is_open());
        panel.open(DEFAULT_WIDTH);
        assert_eq!(panel.location().page, "themes.md");
    }

    #[test]
    fn back_and_forward_walk_the_history() {
        let mut panel = HelpPanel::default();
        panel.show_topic(&page("installation.md"));
        panel.show_topic(&page("themes.md"));
        panel.back();
        assert_eq!(panel.location().page, "installation.md");
        panel.back();
        assert_eq!(panel.location().page, guide::INDEX);
        panel.back();
        assert_eq!(panel.location().page, guide::INDEX);
        panel.forward();
        panel.forward();
        assert_eq!(panel.location().page, "themes.md");
        panel.forward();
        assert_eq!(panel.location().page, "themes.md");
    }

    #[test]
    fn a_new_page_drops_the_pages_ahead() {
        let mut panel = HelpPanel::default();
        panel.show_topic(&page("installation.md"));
        panel.show_topic(&page("themes.md"));
        panel.back();
        panel.show_topic(&page("keybindings.md"));
        panel.forward();
        assert_eq!(panel.location().page, "keybindings.md");
        panel.back();
        assert_eq!(panel.location().page, "installation.md");
    }

    #[test]
    fn links_of_the_guide_navigate_and_the_others_go_to_the_browser() {
        let mut panel = HelpPanel::default();
        assert_eq!(panel.follow(Lang::EnUs, "configuration.md#font"), None);
        assert_eq!(
            panel.location(),
            &Location {
                page: "configuration.md",
                anchor: Some("font".to_owned())
            }
        );
        assert_eq!(
            panel.follow(Lang::Fr, "https://toml.io").as_deref(),
            Some("https://toml.io")
        );
        assert_eq!(panel.location().page, "configuration.md");
        assert_eq!(
            panel.follow(Lang::Fr, "../en/configuration.md"),
            Some(format!("{}/docs/en/configuration.md", guide::ONLINE))
        );
    }

    #[test]
    fn the_panel_keeps_its_width_between_the_bounds_of_the_window() {
        // 420 points at scale 1 in a 1600 pixel window.
        assert_eq!(panel_width(420.0, 1.0, 1600.0, 200.0), 420.0);
        // Points become pixels.
        assert_eq!(panel_width(420.0, 2.0, 3200.0, 400.0), 840.0);
        // At least 280 points.
        assert_eq!(panel_width(100.0, 1.0, 1600.0, 200.0), 280.0);
        // At most 60 % of the window.
        assert_eq!(panel_width(1200.0, 1.0, 1600.0, 200.0), 960.0);
        // Never over the columns kept by the terminal, even under 280 points.
        assert_eq!(panel_width(420.0, 1.0, 500.0, 300.0), 200.0);
        assert_eq!(panel_width(420.0, 1.0, 200.0, 300.0), 0.0);
    }

    #[test]
    fn the_grip_asks_for_the_width_up_to_the_pointer() {
        assert_eq!(dragged_width(1600.0, 1100.0), 500.0);
        assert_eq!(dragged_width(1600.0, 1500.0), MIN_WIDTH);
    }

    #[test]
    fn the_chevrons_point_to_their_side() {
        let center = egui::pos2(10.0, 10.0);
        let left = chevron(center, 4.0, Side::Left);
        assert!(left[1].x < left[0].x && left[1].x < left[2].x);
        let right = chevron(center, 4.0, Side::Right);
        assert!(right[1].x > right[0].x && right[1].x > right[2].x);
        assert_eq!(left[1].y, center.y);
    }

    #[test]
    fn the_grip_runs_along_the_left_edge() {
        let rect = Rect::from_min_max(egui::pos2(1000.0, 30.0), egui::pos2(1400.0, 900.0));
        let grip = grip_rect(rect);
        assert_eq!(grip.left(), 1000.0);
        assert_eq!(grip.width(), GRIP_WIDTH);
        assert_eq!(grip.y_range(), rect.y_range());
    }

    #[test]
    fn the_panel_lays_out_in_its_area() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_max(egui::pos2(600.0, 20.0), egui::pos2(1000.0, 700.0));
        let mut panel = HelpPanel::default();
        panel.open(DEFAULT_WIDTH);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            panel.show(ui, rect, Lang::EnUs);
        });
        output.textures_delta.clear();
        // Nothing drawn left of the area: the panes stay visible.
        for shape in &output.shapes {
            let bounds = shape.shape.visual_bounding_rect();
            if bounds.is_positive() {
                assert!(bounds.left() >= rect.left() - 1.0, "{bounds:?}");
            }
        }
        assert_eq!(panel.take_requests(), PanelRequests::default());
    }
}
