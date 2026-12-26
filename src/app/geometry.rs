//! Geometry of a session window: banner, tab bar, pane bars and what lies under the mouse.

use std::time::Instant;

use alacritty_terminal::term::color::Colors;
use winit::event_loop::ActiveEventLoop;

use crate::easter_eggs::special_days;
use crate::platform::opener;
use crate::renderer::UiFont;
use crate::renderer::banner::{BannerHit, BannerLayout, ConfigAction, Shown, UpdateEffect};
use crate::renderer::chrome::pane_bar::{self, PaneBarHit, PaneBarLayout};
use crate::renderer::chrome::search_bar::{SearchBarHit, SearchBarLayout};
use crate::renderer::chrome::tab_bar::{self, TabBarLayout, UiMetrics};
use crate::search;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::pane::{self, Pane};
use crate::terminal::progress::ProgressColors;
use crate::workspace::tree::{Geometry, Layout};
use crate::workspace::{DIVIDER_THICKNESS, Tab};

use super::{DEFAULT_TITLE, Drag, Session, SettingsRequest};

impl Session {
    /// Banners shown at the top of the window, top to bottom: the configuration errors,
    /// the text refused for its hidden characters, the host without command blocks, the
    /// tmux too old, the programs that stop with the window, the newer version installed,
    /// then the update notice.
    pub(super) fn shown_banners(&self) -> Vec<Shown> {
        Shown::all(
            self.config_banner.as_ref(),
            self.refused_text.as_deref(),
            self.ssh_unsupported.as_ref(),
            self.tmux_too_old.as_ref(),
            self.local_banner,
            self.runtime_refusal.as_ref(),
            &self.restart_banner,
            &self.update,
            self.lang,
        )
    }

    /// Places `shown` in pixels, stacked from the top of the window.
    pub(super) fn banner_layouts(&self, shown: &[Shown]) -> Vec<BannerLayout> {
        let width = self.window.inner_size().width as f32;
        let banners: Vec<_> = shown.iter().map(|shown| shown.banner().clone()).collect();
        BannerLayout::stack(&banners, self.renderer.cell_size(), width)
    }

    /// The window below the banner strip and left of the side panels: where the tab bar
    /// and the panes are laid out.
    pub(super) fn chrome_area(&self) -> Rect {
        self.side_layout().terminal
    }

    /// Handles a left press on a banner, before any selection. Returns whether a banner
    /// took it.
    pub(super) fn banner_press(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let shown = self.shown_banners();
        let layouts = self.banner_layouts(&shown);
        let (x, y) = (self.mouse_position.x as f32, self.mouse_position.y as f32);
        let Some((shown, hit)) = shown
            .into_iter()
            .zip(layouts)
            .find_map(|(shown, layout)| layout.hit(x, y).map(|hit| (shown, hit)))
        else {
            return false;
        };
        match (shown, hit) {
            (Shown::Config(banner), hit) => match banner.config_press(hit) {
                Some(ConfigAction::View) => {
                    self.settings_requested = Some(SettingsRequest::Open);
                    self.config_banner = None;
                }
                Some(ConfigAction::Close) => self.config_banner = None,
                None => {}
            },
            (Shown::Refused(_), BannerHit::Action(_)) => self.refused_text = None,
            (Shown::Refused(_), BannerHit::Body) => {}
            (Shown::Ssh(_), BannerHit::Action(_)) => self.ssh_unsupported = None,
            (Shown::Ssh(_), BannerHit::Body) => {}
            (Shown::Tmux(_), BannerHit::Action(_)) => self.tmux_too_old = None,
            (Shown::Tmux(_), BannerHit::Body) => {}
            (Shown::Local(_), BannerHit::Action(_)) => self.local_banner = false,
            (Shown::Local(_), BannerHit::Body) => {}
            (Shown::Restart(_), BannerHit::Action(index)) => {
                if self.restart_banner.press(index) {
                    self.restart(event_loop);
                }
            }
            (Shown::Restart(_), BannerHit::Body) => {}
            (Shown::Update(_), BannerHit::Action(index)) => match self.update.press(index) {
                Some(UpdateEffect::Open(url)) => opener::open(&url),
                Some(UpdateEffect::Ignore(tag)) => self.ignored_tag = Some(tag),
                None => {}
            },
            (Shown::Update(_), BannerHit::Body) => {}
        }
        // The banner may be gone: the panes take its strip back.
        self.relayout();
        true
    }

    /// Sizes of the interface text in `font`.
    pub(super) fn ui_metrics(&self, font: UiFont) -> UiMetrics {
        UiMetrics {
            line_height: self.renderer.ui_line_height(font),
            scale: self.window.scale_factor() as f32,
        }
    }

    /// Whether a pane is being dragged, past its threshold.
    pub(super) fn pane_dragging(&self) -> bool {
        matches!(self.drag, Some(Drag::Pane { started: true, .. }))
    }

    /// Size of the tab bar across its edge: it is always shown, holding the settings
    /// tab.
    pub(super) fn tab_bar_thickness(&self) -> f32 {
        tab_bar::thickness(
            self.tab_position,
            self.window.inner_size().width as f32,
            self.ui_metrics(UiFont::Chrome),
        )
    }

    /// The tab bar, the settings tab first.
    pub(super) fn tab_bar(&self) -> TabBarLayout {
        let count = self.workspace.tabs().len();
        let titles: Vec<String> = (0..count)
            .map(|index| {
                self.workspace
                    .tab_title(index)
                    .unwrap_or_else(|| special_days::titled(self.today.as_ref(), DEFAULT_TITLE))
            })
            .collect();
        let badges: Vec<u32> = self
            .workspace
            .tabs()
            .iter()
            .map(|tab| {
                tab.tree
                    .leaves()
                    .into_iter()
                    .filter_map(|id| self.workspace.pane(id))
                    .map(Pane::unseen)
                    .fold(0, u32::saturating_add)
            })
            .collect();
        let mut bar = TabBarLayout::new(
            self.chrome_area(),
            self.tab_position,
            &titles,
            self.workspace.active_index(),
            self.ui_metrics(UiFont::Chrome),
        );
        bar.set_badges(&badges);
        let tmux: Vec<_> = self.workspace.tabs().iter().map(Tab::is_tmux).collect();
        bar.set_tmux(&tmux);
        let now = Instant::now();
        let progress: Vec<_> = (0..count)
            .map(|index| {
                self.workspace
                    .tab_progress(index)
                    .map(|progress| self.progress_view(progress, now))
            })
            .collect();
        bar.set_progress(&progress, self.progress_colors());
        bar.set_settings_active(self.settings_shown());
        bar
    }

    /// Colors of the progress bars of the interface, from the theme.
    pub(super) fn progress_colors(&self) -> ProgressColors {
        ProgressColors::resolve(&self.palette, &Colors::default())
    }

    /// Area the tabs divide between their panes, and the sizes they are laid out with.
    pub(super) fn geometry(&self) -> Geometry {
        Geometry {
            area: self
                .tab_position
                .content_area(self.chrome_area(), self.tab_bar_thickness()),
            cell: self.renderer.cell_size(),
            divider: DIVIDER_THICKNESS,
            title_bar: pane_bar::height(self.ui_metrics(UiFont::Chrome)),
        }
    }

    /// [`Self::geometry`] for the tab `index`: a tmux one is laid out in the cells of the font
    /// of its session.
    pub(super) fn tab_geometry(&self, index: usize) -> Geometry {
        let geometry = self.geometry();
        let cell = self
            .workspace
            .tabs()
            .get(index)
            .and_then(Tab::tmux_control)
            .and_then(|control| self.workspace.pane(control)?.tmux.as_ref()?.cell);
        Geometry {
            cell: cell.unwrap_or(geometry.cell),
            ..geometry
        }
    }

    /// Title bars of the panes of `layout`, the `active` one highlighted.
    pub(super) fn pane_bars(&self, layout: &Layout, active: Option<PaneId>) -> Vec<PaneBarLayout> {
        let metrics = self.ui_metrics(UiFont::Chrome);
        let colors = self.progress_colors();
        let now = Instant::now();
        let height = pane_bar::height_in(layout, metrics);
        layout
            .panes
            .iter()
            .map(|&(id, rect)| {
                let title = self
                    .workspace
                    .pane_title(id)
                    .unwrap_or_else(|| DEFAULT_TITLE.to_owned());
                let unseen = self.workspace.pane(id).map_or(0, Pane::unseen);
                let progress = self
                    .workspace
                    .pane_progress(id)
                    .map(|progress| self.progress_view(progress, now));
                let mut bar =
                    PaneBarLayout::new(id, rect, title, Some(id) == active, height, metrics)
                        .with_badge(unseen, metrics)
                        .with_progress(progress, colors, metrics);
                let (rules, profile) = self.workspace.pane(id).map_or((&[][..], None), |pane| {
                    (&pane.rule_profiles[..], pane.profile.as_deref())
                });
                let palette = self.appearances.of_layers(rules, profile).palette;
                if *palette != self.palette {
                    let colors = ProgressColors::resolve(&palette, &Colors::default());
                    bar = bar.with_palette(&palette, colors);
                }
                if self.workspace.is_broadcast(id) {
                    bar.broadcast = Some(
                        self.workspace
                            .broadcast_count(self.workspace.active_index()),
                    );
                }
                bar
            })
            .collect()
    }

    /// Search bars of the panes of `layout` that have one open, over their content.
    pub(super) fn search_bars(&mut self, layout: &Layout) -> Vec<SearchBarLayout> {
        let metrics = self.ui_metrics(UiFont::Chrome);
        let lang = self.lang;
        let height = pane_bar::height_in(layout, metrics);
        let renderer = &mut self.renderer;
        layout
            .panes
            .iter()
            .filter_map(|&(id, rect)| {
                let pane = self.workspace.pane(id)?;
                let search = pane.search.as_ref()?;
                let filters = search::filters_available(&pane::lock(&pane.terminal.timeline));
                let (_, content) = pane_bar::split(rect, height);
                Some(SearchBarLayout::new(
                    id,
                    content,
                    &search.view(filters, lang),
                    metrics,
                    |text| renderer.ui_text_width(UiFont::Chrome, text),
                ))
            })
            .collect()
    }

    /// The search bar of `layout` under the pixel `(x, y)`: its pane and what the pixel
    /// is over.
    pub(super) fn search_bar_at(
        &mut self,
        layout: &Layout,
        x: f32,
        y: f32,
    ) -> Option<(PaneId, SearchBarHit)> {
        self.search_bars(layout)
            .iter()
            .find_map(|bar| bar.hit(x, y).map(|hit| (bar.pane, hit)))
    }

    /// The byte offset of the query of the search bar of `pane` that the mouse points to.
    pub(super) fn search_caret_at_mouse(&mut self, pane: PaneId) -> Option<usize> {
        let (x, _) = self.mouse_pixel();
        let layout = self.shown_layout();
        let bars = self.search_bars(&layout);
        let bar = bars.iter().find(|bar| bar.pane == pane)?;
        let renderer = &mut self.renderer;
        Some(bar.caret_at(x, |text| renderer.ui_text_width(UiFont::Chrome, text)))
    }

    /// Layout of the shown tab: no pane while the settings tab is shown.
    pub(super) fn shown_layout(&self) -> Layout {
        if self.settings_shown() {
            return Layout::default();
        }
        let index = self.workspace.active_index();
        self.workspace.layout(index, self.tab_geometry(index))
    }

    /// The mouse position as a pixel, in physical pixels.
    pub(super) fn mouse_pixel(&self) -> (f32, f32) {
        (self.mouse_position.x as f32, self.mouse_position.y as f32)
    }

    /// The pane of the shown tab whose content is under the mouse: `None` over its
    /// title bar, which is never the application's.
    pub(super) fn pane_under_mouse(&self) -> Option<PaneId> {
        let (x, y) = self.mouse_pixel();
        let layout = self.shown_layout();
        if self.pane_bar_at(&layout, x, y).is_some() {
            return None;
        }
        layout.pane_at(x, y)
    }

    /// The pane bar of `layout` under the pixel `(x, y)`: its pane and what the pixel
    /// is over.
    pub(super) fn pane_bar_at(
        &self,
        layout: &Layout,
        x: f32,
        y: f32,
    ) -> Option<(PaneId, PaneBarHit)> {
        pane_bar::hit_at(layout, x, y, self.ui_metrics(UiFont::Chrome))
    }
}
