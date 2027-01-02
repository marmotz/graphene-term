//! Geometry of a session window: tab bar, pane bars and what lies under the mouse.

use std::time::Instant;

use alacritty_terminal::term::color::Colors;

use super::keyboard::ImeTarget;
use crate::easter_eggs::special_days;
use crate::i18n::{self, ActionMsg, Msg, TerminalMsg};
use crate::renderer::UiFont;
use crate::renderer::chrome::pane_bar::{self, PaneBarHit, PaneBarLayout};
use crate::renderer::chrome::search_bar::{SearchBarHit, SearchBarLayout};
use crate::renderer::chrome::selection_bar::{
    SelectionBarHit, SelectionBarLayout, SelectionBarView,
};
use crate::renderer::chrome::tab_bar::{self, TabBarLayout, UiMetrics};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::search;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::pane::{self, Pane};
use crate::terminal::progress::ProgressColors;
use crate::workspace::tree::{Geometry, Layout};
use crate::workspace::{DIVIDER_THICKNESS, Tab};

use super::{DEFAULT_TITLE, Drag, Session};

impl Session {
    /// The window below the banner strip and left of the side panels: where the tab bar
    /// and the panes are laid out.
    pub(super) fn chrome_area(&self) -> Rect {
        self.side_layout().terminal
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
    /// button.
    pub(super) fn tab_bar_thickness(&self) -> f32 {
        tab_bar::thickness(
            self.tab_position,
            self.window.inner_size().width as f32,
            self.ui_metrics(UiFont::Chrome),
        )
    }

    /// The tab bar, the settings button first.
    pub(super) fn tab_bar(&self) -> TabBarLayout {
        let count = self.workspace.tabs().len();
        let titles: Vec<String> = (0..count)
            .map(|index| {
                self.workspace.tab_title(index).map_or_else(
                    || special_days::titled(self.today.as_ref(), DEFAULT_TITLE),
                    |title| self.masked(&title).into_owned(),
                )
            })
            .chain(self.compares.tabs().iter().map(|tab| {
                // The command of the newer side, on one line.
                let command = (tab.newer().command.as_ref())
                    .or(tab.old.command.as_ref())
                    .or(tab.new.command.as_ref());
                let msg = command.map_or(TerminalMsg::CompareTabUnnamed, |command| {
                    TerminalMsg::CompareTab {
                        command: command.replace('\n', " "),
                    }
                });
                let title = i18n::text(self.lang, &Msg::Terminal(msg)).into_string();
                self.masked(&title).into_owned()
            }))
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
            self.compares
                .shown()
                .map_or(self.workspace.active_index(), |shown| count + shown),
            self.ui_metrics(UiFont::Chrome),
        );
        bar.set_comparisons(self.compares.tabs().len());
        bar.set_groups(self.bar_groups(&badges));
        bar.set_badges(&badges);
        let tmux: Vec<_> = self.workspace.tabs().iter().map(Tab::is_tmux).collect();
        bar.set_tmux(&tmux);
        let icons: Vec<_> = self
            .workspace
            .tabs()
            .iter()
            .map(|tab| {
                let context = self
                    .workspace
                    .pane(tab.active)
                    .and_then(|pane| pane.context.as_ref());
                TabIcon::shown(tab.icon, self.tab_icons, tab.is_tmux(), context)
            })
            .collect();
        bar.set_icons(&icons);
        let private: Vec<_> = self
            .workspace
            .tabs()
            .iter()
            .map(|tab| {
                tab.tree
                    .leaves()
                    .into_iter()
                    .filter_map(|id| self.workspace.pane(id))
                    .any(Pane::private)
            })
            .collect();
        bar.set_private(&private);
        let colors: Vec<_> = self
            .workspace
            .tabs()
            .iter()
            .map(|tab| {
                let pane = self.workspace.pane(tab.active);
                let color = self.appearances.tab_color(
                    tab.color,
                    pane.map_or(&[][..], |pane| &pane.rule_profiles),
                    pane.and_then(|pane| pane.profile.as_deref()),
                );
                color.map(|color| color.resolve(&self.palette))
            })
            .collect();
        bar.set_colors(&colors);
        let now = Instant::now();
        let progress: Vec<_> = (0..count)
            .map(|index| {
                self.workspace
                    .tab_progress(index)
                    .map(|progress| self.progress_view(progress, now))
            })
            .collect();
        bar.set_progress(&progress, self.progress_colors());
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
                let title = self.workspace.pane_title(id).map_or_else(
                    || DEFAULT_TITLE.to_owned(),
                    |title| self.masked(&title).into_owned(),
                );
                let unseen = self.workspace.pane(id).map_or(0, Pane::unseen);
                let progress = self
                    .workspace
                    .pane_progress(id)
                    .map(|progress| self.progress_view(progress, now));
                let mut bar =
                    PaneBarLayout::new(id, rect, title, Some(id) == active, height, metrics)
                        .with_badge(unseen, metrics)
                        .with_private(self.workspace.pane(id).is_some_and(Pane::private), metrics)
                        .with_progress(progress, colors, metrics)
                        .with_background(self.palette.background);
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

    /// Selection bars of the panes of `layout` with selected blocks, over their content.
    pub(super) fn selection_bars(&mut self, layout: &Layout) -> Vec<SelectionBarLayout> {
        let metrics = self.ui_metrics(UiFont::Chrome);
        let lang = self.lang;
        let height = pane_bar::height_in(layout, metrics);
        let renderer = &mut self.renderer;
        let hovered = self.hover.selection_bar;
        layout
            .panes
            .iter()
            .filter_map(|&(id, rect)| {
                let (count, exportable) = self.workspace.pane(id)?.selection_bar_state()?;
                let (_, content) = pane_bar::split(rect, height);
                let text = |msg: Msg| i18n::text(lang, &msg).to_string();
                let view = SelectionBarView {
                    count,
                    label: text(Msg::Terminal(TerminalMsg::BlocksSelected { count })),
                    copy: text(Msg::Action(ActionMsg::Copy)),
                    export: text(Msg::Terminal(TerminalMsg::SelectionExport)),
                    cancel: text(Msg::Terminal(TerminalMsg::Cancel)),
                    exportable,
                };
                let mut bar = SelectionBarLayout::new(id, content, &view, metrics, |text| {
                    renderer.ui_text_width(UiFont::Chrome, text)
                })?;
                bar.hovered = hovered.filter(|(pane, _)| *pane == id).map(|(_, hit)| hit);
                Some(bar)
            })
            .collect()
    }

    /// The selection bar of `layout` under the pixel `(x, y)`: its pane and what the
    /// pixel is over.
    pub(super) fn selection_bar_at(
        &mut self,
        layout: &Layout,
        x: f32,
        y: f32,
    ) -> Option<(PaneId, SelectionBarHit)> {
        self.selection_bars(layout)
            .iter()
            .find_map(|bar| bar.hit(x, y).map(|hit| (bar.pane, hit)))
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

    /// The byte offset of the query of the search bar of `pane` that the mouse points to,
    /// its text measured as egui draws it. None while the input method composes in it,
    /// what is shown not being the query.
    pub(super) fn search_caret_at_mouse(&mut self, pane: PaneId) -> Option<usize> {
        let composing = self.ime_target() == ImeTarget::Search(pane)
            && self
                .ime
                .preedit()
                .is_some_and(|preedit| !preedit.text.is_empty());
        if composing {
            return None;
        }
        let (x, _) = self.mouse_pixel();
        let layout = self.shown_layout();
        let bars = self.search_bars(&layout);
        let bar = bars.iter().find(|bar| bar.pane == pane)?;
        let ctx = self.egui.as_ref()?.ctx();
        let scale = self.window.scale_factor() as f32;
        let font = egui::FontId::proportional(UiFont::Chrome.size());
        Some(bar.caret_at(x, |text| {
            let color = egui::Color32::WHITE;
            ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), color))
                .size()
                .x
                * scale
        }))
    }

    /// Whether the pixel `(x, y)` is on the comparison covering the panes.
    pub(super) fn over_comparison(&self, x: f32, y: f32) -> bool {
        // A toast drawn over it takes its clicks.
        self.comparing()
            && self.geometry().area.contains(x, y)
            && self.toast_under_mouse().is_none()
    }

    /// Layout of the shown tab: no pane while a comparison covers them.
    pub(super) fn shown_layout(&self) -> Layout {
        if self.comparing() {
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
