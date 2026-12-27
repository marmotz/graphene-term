//! Pointer shape, hovered links and tooltips of a session.

use alacritty_terminal::index::Point;
use alacritty_terminal::term::TermMode;

use crate::i18n::{self, Msg};
use crate::input::mouse;
use crate::platform::editor::{self, Plan};
use crate::platform::opener;
use crate::renderer::chrome::dialog::GuardRequest;
use crate::renderer::chrome::search_bar::SearchBarHit;
use crate::renderer::chrome::tip::TipHit;
use crate::renderer::chrome::tmux_card::TmuxCardHit;
use crate::renderer::chrome::tooltip::TooltipLayout;
use crate::renderer::egui_layer::EguiLayer;
use crate::renderer::{UiFont, chrome};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::links::{self, Link, Target};
use crate::terminal::path_lookup::{self, FoundPath, OpenRequest, OpenTarget, PathKey};
use crate::timeline::view::RowSource;

use super::{Drag, HoveredLink, LinkPress, Overlay, PathHover, Session};

fn path_link(found: &FoundPath) -> Link {
    Link {
        range: found.range.clone(),
        target: Target::File {
            path: found.path.clone(),
            line: found.line,
            column: found.column,
        },
        explicit: false,
    }
}

impl Session {
    /// Hand over a card control or an active link, arrow while the application captures
    /// the mouse under the pointer, I-beam otherwise; the window is only updated when the shape changes.
    /// Over a divider, or while dragging one, the resize arrows of its axis. Arrow over
    /// a pane bar, hand over a close button of a tab or a pane bar or over the `+`
    /// button, which is then drawn hovered. Over the settings tab and the help panel, or
    /// while the panel's grip is moved, the shape their egui frame asked for.
    pub(super) fn update_pointer(&mut self) {
        let was = std::mem::take(&mut self.slow_view_hovered);
        self.update_pointer_shape();
        if was != self.slow_view_hovered {
            self.window.request_redraw();
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one branch per hovered target, in priority order"
    )]
    fn update_pointer_shape(&mut self) {
        let toast = self.drag.is_none() && self.overlay.is_none() && self.toast_under_mouse();
        if toast != self.toast_hovered {
            self.toast_hovered = toast;
            self.window.request_redraw();
        }
        if toast {
            self.set_pointer(winit::window::CursorIcon::Pointer);
            if self.tip_hovered.take().is_some() | self.hovered_button.take().is_some() {
                self.window.request_redraw();
            }
            return;
        }
        let tip = if self.drag.is_none() {
            self.tip_under_mouse()
        } else {
            None
        };
        if tip != self.tip_hovered {
            self.tip_hovered = tip;
            self.window.request_redraw();
        }
        if let Some(hit) = tip {
            self.set_pointer(match hit {
                TipHit::Close | TipHit::LearnMore => winit::window::CursorIcon::Pointer,
                TipHit::Body => winit::window::CursorIcon::Default,
            });
            if self.hovered_button.take().is_some() {
                self.window.request_redraw();
            }
            return;
        }
        let tmux_tab = self.tmux_tab_under_mouse();
        if tmux_tab != self.hovered_tmux_tab {
            self.hovered_tmux_tab = tmux_tab;
            self.window.request_redraw();
        }
        let button = self.button_under_mouse();
        if button != self.hovered_button {
            self.hovered_button = button;
            self.window.request_redraw();
        }
        if button.is_some() {
            self.set_pointer(winit::window::CursorIcon::Pointer);
            return;
        }
        if self.pane_dragging() {
            self.set_pointer(winit::window::CursorIcon::Grabbing);
            return;
        }
        let (x, y) = self.mouse_pixel();
        if self.export_open() {
            if let Some(icon) = self.egui.as_ref().and_then(EguiLayer::pointer) {
                self.set_pointer(icon);
            }
            return;
        }
        if self.overlay.is_none()
            && (self.over_side(x, y) || self.help.resizing() || self.assistant.panel.resizing())
        {
            if let Some(icon) = self.egui.as_ref().and_then(EguiLayer::pointer) {
                self.set_pointer(icon);
            }
            return;
        }
        if self.overlay.is_some()
            || matches!(self.drag, Some(Drag::Tab { .. }))
            || !self.geometry().area.contains(x, y)
        {
            self.set_pointer(winit::window::CursorIcon::Default);
            return;
        }
        // The settings tab covers the panes: the shape egui asked for, not theirs.
        if self.settings_shown() {
            if let Some(icon) = self.egui.as_ref().and_then(EguiLayer::pointer) {
                self.set_pointer(icon);
            }
            return;
        }
        let layout = self.shown_layout();
        let divider = match &self.drag {
            Some(Drag::Divider { axis, .. }) => Some(*axis),
            Some(Drag::TmuxBorder { border, .. }) => Some(border.axis),
            _ => layout.divider_at(x, y).map(|divider| divider.axis),
        };
        let icon = if let Some(axis) = divider {
            mouse::divider_icon(axis)
        } else if self.pane_bar_at(&layout, x, y).is_some() {
            winit::window::CursorIcon::Default
        } else if let Some((_, hit)) = self.search_bar_at(&layout, x, y) {
            match hit {
                SearchBarHit::Field => winit::window::CursorIcon::Text,
                SearchBarHit::Bar => winit::window::CursorIcon::Default,
                _ => winit::window::CursorIcon::Pointer,
            }
        } else if self.tmux_card_under_mouse().is_some() {
            winit::window::CursorIcon::Default
        } else {
            let id = layout
                .pane_at(x, y)
                .or_else(|| self.workspace.active_pane_id());
            let Some(pane) = id.and_then(|id| self.workspace.pane(id)) else {
                return;
            };
            let (hit, over_control) = pane.pointer_hit(self.mouse_position);
            let mode = pane.mode();
            let captured = if mouse::reports_at(&hit, mode.contains(TermMode::ALT_SCREEN)) {
                mode
            } else {
                TermMode::empty()
            };
            let badge = pane.badge_hover(self.mouse_position, self.lang);
            let over_link = self
                .active_link()
                .is_some_and(|hovered| hovered.pane == pane.id);
            self.slow_view_hovered = badge == Some(true);
            let over_view = pane.view_control_hover(self.mouse_position);
            let over_button =
                self.assistant_enabled() && pane.assistant_button_at(self.mouse_position).is_some();
            mouse::pointer_icon(
                captured,
                over_control || over_link || badge.is_some() || over_view || over_button,
            )
        };
        self.set_pointer(icon);
    }

    /// The close button of a tab or a pane bar, the `+` button, or a button of the card of
    /// a tmux control pane, under the mouse; none
    /// while an overlay is open or a gesture is in progress.
    pub(super) fn button_under_mouse(&self) -> Option<chrome::ChromeButton> {
        if self.overlay.is_some() || self.drag.is_some() {
            return None;
        }
        let (x, y) = self.mouse_pixel();
        let layout = self.shown_layout();
        let metrics = self.ui_metrics(UiFont::Chrome);
        chrome::button_at(Some(&self.tab_bar()), &layout, x, y, metrics).or_else(|| {
            match self.tmux_card_under_mouse()? {
                (pane, TmuxCardHit::Button(button)) => {
                    Some(chrome::ChromeButton::Tmux(pane, button))
                }
                (_, TmuxCardHit::Backdrop) => None,
            }
        })
    }

    /// Looks the link under the mouse up again when the grid cell under it changed, or
    /// always with `force` (the content may have changed). No link while an overlay is
    /// open or a gesture is in progress. Redraws when the link changed.
    pub(super) fn update_hover(&mut self, force: bool) {
        let covered =
            self.overlay.is_some() || self.drag.is_some() || self.tmux_card_under_mouse().is_some();
        let cell = if covered {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse().and_then(|id| {
                let (source, point) = self.workspace.pane(id)?.cell_under(position)?;
                Some((id, source, point))
            })
        };
        // The card under the pointer offers to mark its block.
        let card = if covered {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse()
                .and_then(|id| Some((id, self.workspace.pane(id)?.card_under(position)?)))
        };
        if card != self.hovered_card {
            self.hovered_card = card;
            self.window.request_redraw();
        }
        let button = if covered || !self.assistant_enabled() {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse()
                .and_then(|id| Some((id, self.workspace.pane(id)?.assistant_button_at(position)?)))
        };
        if button != self.hovered_assistant {
            self.hovered_assistant = button;
            self.window.request_redraw();
        }
        if !force && cell == self.hovered_cell {
            return;
        }
        self.hovered_cell = cell;
        // A press on a path keeps its lookup: the pointer may move during the gesture.
        if cell.is_none() && self.drag.is_none() {
            self.path_hover = None;
        }
        let hovered = cell.and_then(|(id, source, point)| {
            let link = match self.workspace.pane(id)?.link_at(source, point) {
                Some(link) => Some(link),
                None => self.look_up_path(id, source, point),
            }?;
            Some(HoveredLink {
                pane: id,
                source,
                link,
            })
        });
        self.set_hovered_link(hovered);
    }

    fn set_hovered_link(&mut self, hovered: Option<HoveredLink>) {
        if hovered != self.hovered_link {
            self.hovered_link = hovered;
            self.window.request_redraw();
        }
    }

    /// The lookup of the cell, `None` where no path is detected.
    fn path_key(&self, id: PaneId, source: RowSource, point: Point) -> Option<PathKey> {
        if !self.links.file_paths {
            return None;
        }
        self.workspace.pane(id)?.path_request(source, point)
    }

    /// The path link of the cell when its lookup is answered; else asks for it, once per
    /// key.
    fn look_up_path(&mut self, id: PaneId, source: RowSource, point: Point) -> Option<Link> {
        let Some(key) = self.path_key(id, source, point) else {
            self.path_hover = None;
            return None;
        };
        if self
            .path_hover
            .as_ref()
            .is_none_or(|hover| hover.key != key)
        {
            self.lookup.find(key.clone());
            self.path_hover = Some(PathHover { key, found: None });
        }
        let found = self.path_hover.as_ref()?.found.as_ref()?;
        Some(path_link(found))
    }

    /// The answer of the lookup thread: dropped unless its key is still the hovered one.
    pub(super) fn path_found(&mut self, key: &PathKey, found: Option<FoundPath>) {
        let Some(hover) = self.path_hover.as_mut().filter(|hover| hover.key == *key) else {
            return;
        };
        hover.found = found;
        self.update_hover(true);
        self.update_pointer();
    }

    /// The link at a cell: a URI, else the path already found there.
    pub(super) fn link_under(&self, id: PaneId, source: RowSource, point: Point) -> Option<Link> {
        if let Some(link) = self.workspace.pane(id)?.link_at(source, point) {
            return Some(link);
        }
        let hover = self.path_hover.as_ref()?;
        let found = hover.found.as_ref()?;
        let same = found.range.contains(&point)
            && self.path_key(id, source, point).as_ref() == Some(&hover.key);
        same.then(|| path_link(found))
    }

    /// The link under the mouse when it is Graphene's (see [`links::active`]): pointed
    /// at, underlined and opened on a click.
    pub(super) fn active_link(&self) -> Option<&HoveredLink> {
        let hovered = self.hovered_link.as_ref()?;
        let pane = self.workspace.pane(hovered.pane)?;
        links::active(pane.captures(hovered.source), self.modifiers).then_some(hovered)
    }

    /// Target shown in the link tooltip: the URI of the active OSC 8 link, unless the
    /// wheel hid the tooltip since the mouse last moved.
    pub(super) fn tooltip_uri(&self) -> Option<&str> {
        let hovered = self.active_link()?;
        hovered
            .link
            .uri()
            .filter(|_| hovered.link.explicit && !self.tooltip_hidden)
    }

    /// The tooltip of the link, or of the tmux tab, under the mouse laid out near it, `None`
    /// while no tooltip is shown.
    pub(super) fn tooltip_layout(&mut self) -> Option<TooltipLayout> {
        let uri = match self.tooltip_uri() {
            Some(uri) => uri.to_owned(),
            None if self.slow_view_hovered => {
                i18n::text(self.lang, &Msg::StructuredSlow).to_string()
            }
            None => self.tmux_tab_tooltip()?,
        };
        let size = self.window.inner_size();
        let metrics = self.ui_metrics(UiFont::Chrome);
        let mouse = self.mouse_pixel();
        let renderer = &mut self.renderer;
        TooltipLayout::new(
            &uri,
            mouse,
            Rect::from_size(size.width, size.height),
            metrics,
            |text| renderer.ui_text_width(UiFont::Chrome, text),
        )
    }

    /// The mouse left the window: nothing is hovered any more.
    pub(super) fn cursor_left(&mut self) {
        self.hovered_cell = None;
        if self.hovered_card.take().is_some() | self.hovered_assistant.take().is_some() {
            self.window.request_redraw();
        }
        if self.hovered_link.take().is_some() {
            self.window.request_redraw();
        }
        self.update_pointer();
        self.slow_view_hovered = false;
        if self.hovered_tmux_tab.take().is_some() {
            self.window.request_redraw();
        }
        if self.hovered_button.take().is_some() {
            self.window.request_redraw();
        }
    }

    /// End of a left press on a link: opens it when the click calls for it (see
    /// [`links::click_opens`]), as far as it may be (see [`Self::follow_links`]).
    pub(super) fn release_link(&mut self, press: LinkPress) {
        if self.pane_under_mouse() != Some(press.pane) {
            return;
        }
        let Some(cell) = self
            .workspace
            .pane(press.pane)
            .and_then(|pane| pane.cell_under(self.mouse_position))
        else {
            return;
        };
        let same = self.link_under(press.pane, cell.0, cell.1).as_ref() == Some(&press.link);
        if !links::click_opens(&press.press, &cell, same) {
            return;
        }
        self.follow_links(press.pane, vec![(cell.0, press.link)]);
    }

    /// Follows `links` of the pane `id`, each with the row it came from, as their
    /// [`links::may_open`] verdict says: opened at once, gathered in one dialog, or
    /// refused and logged.
    pub(super) fn follow_links(&mut self, id: PaneId, links: Vec<(RowSource, Link)>) {
        let followed = links::follow(links, opener::hostname().as_deref());
        for (address, reason) in followed.refused {
            log::warn!("not opening {address:?}: {reason}");
        }
        for (source, link) in followed.open {
            self.open_link(id, source, link);
        }
        if followed.confirm.is_empty() {
            return;
        }
        // The content of an open box never changes under the user's click.
        if self.overlay.is_some() {
            log::warn!("address not opened: a box is open over the window");
            return;
        }
        self.overlay = Some(Overlay::Guard(GuardRequest::open_links(
            followed.confirm,
            id,
        )));
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Opens a clicked link: a file goes to the lookup thread, which chooses the
    /// application; anything else to the desktop.
    pub(super) fn open_link(&mut self, id: PaneId, source: RowSource, link: Link) {
        // The hint mode reads the text of a block itself, not through `Pane::link_at`.
        if self
            .workspace
            .pane(id)
            .is_none_or(|pane| pane.blocks_link(source, &link))
        {
            return;
        }
        let target = match link.target {
            Target::File { path, line, column } => OpenTarget::File { path, line, column },
            Target::Uri(uri) if path_lookup::file_of_uri(&uri).is_some() => OpenTarget::Uri(uri),
            Target::Uri(uri) => return opener::open(&uri),
        };
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        self.lookup.open(OpenRequest {
            pane: id,
            target,
            rules: self.links.open.clone(),
            variables: pane.editor_variables(),
            directories: pane.directories_of(source),
        });
    }

    /// Opens a file as the lookup thread chose.
    pub(super) fn open_planned(&mut self, beside: PaneId, plan: Plan) {
        match plan {
            Plan::Desktop(path) => opener::open(&path),
            Plan::External(launch) => editor::launch_external(launch),
            Plan::Pane(launch) => self.open_editor(beside, launch),
        }
    }

    /// Applies the pointer shape `icon` when it changed.
    pub(super) fn set_pointer(&mut self, icon: winit::window::CursorIcon) {
        if self.pointer != Some(icon) {
            self.window.set_cursor(icon);
            self.pointer = Some(icon);
        }
    }
}
