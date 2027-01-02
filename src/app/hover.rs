//! Pointer shape, hovered links and tooltips of a session.

use alacritty_terminal::index::Point;
use alacritty_terminal::term::TermMode;

use crate::i18n::{self, ActionMsg, Msg, TerminalMsg};
use crate::input::hidden;
use crate::input::mouse;
use crate::input::platform::Platform;
use crate::platform::editor::{self, Plan};
use crate::platform::opener;
use crate::renderer::chrome::dialog::GuardRequest;
use crate::renderer::chrome::search_bar::SearchBarHit;
use crate::renderer::chrome::selection_bar::SelectionBarHit;
use crate::renderer::chrome::tip::TipHit;
use crate::renderer::chrome::tmux_card::TmuxCardHit;
use crate::renderer::chrome::tooltip::TooltipLayout;
use crate::renderer::egui_layer::EguiLayer;
use crate::renderer::{UiFont, chrome};
use crate::terminal::PaneId;
use crate::terminal::layout::{BarButton, Rect};
use crate::terminal::links::{self, Link, Target};
use crate::terminal::path_lookup::{self, FoundPath, OpenRequest, OpenTarget, PathKey};
use crate::timeline::BlockId;
use crate::timeline::explanation::ButtonKind;
use crate::timeline::rerun;
use crate::timeline::view::RowSource;

use super::toast::ToastNotice;
use super::{Drag, LinkPress, Overlay, Session};

#[cfg(test)]
mod tests;

/// Grid cell under the mouse: its pane, the grid shown there and the point in it.
type HoverCell = (PaneId, RowSource, Point);

/// The link under the mouse, in the grid shown by `source` in the pane `pane`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HoveredLink {
    pub(super) pane: PaneId,
    pub(super) source: RowSource,
    pub(super) link: Link,
}

/// The path lookup of the word under the pointer, and its answer once received.
struct PathHover {
    key: PathKey,
    found: Option<FoundPath>,
}

/// What the pointer of the window is on, and the shape it takes.
#[derive(Default)]
pub(super) struct Hover {
    /// Grid cell [`Self::link`] was looked up for; `None` off the cells.
    pub(super) cell: Option<HoverCell>,
    /// Card under the pointer, which offers to mark its block.
    pub(super) card: Option<(PaneId, BlockId)>,
    /// Button of a header bar under the pointer, drawn hovered and named by a tooltip.
    pub(super) bar_button: Option<(PaneId, BarButton)>,
    /// Block whose checkbox is under the pointer, drawn hovered.
    pub(super) checkbox: Option<(PaneId, BlockId)>,
    /// Button of a selection bar under the pointer, drawn hovered.
    pub(super) selection_bar: Option<(PaneId, SelectionBarHit)>,
    /// Reconnect button under the pointer, drawn hovered and named by a tooltip.
    pub(super) reconnect_button: Option<(PaneId, BlockId)>,
    /// Block whose status bar is under the pointer, drawn wider and named by a tooltip.
    pub(super) status_bar: Option<(PaneId, BlockId)>,
    /// Pane whose Insert button, under a failed block, is under the pointer.
    pub(super) suggestion_button: Option<(PaneId, ButtonKind)>,
    /// Link under the mouse, Graphene's or not (see [`Session::active_link`]).
    pub(super) link: Option<HoveredLink>,
    /// Lookup of the path under the pointer, kept during a press on it.
    path: Option<PathHover>,
    /// Close button of a tab or a pane bar, or `+` button, under the mouse: drawn
    /// hovered.
    pub(super) button: Option<chrome::ChromeButton>,
    /// The pointer is on the label of a structured view that warns of its size.
    slow_view: bool,
    /// Whether the link tooltip stays hidden: set by the wheel, cleared when the mouse
    /// moves.
    pub(super) tooltip_hidden: bool,
    /// Pointer shape last applied to the window; `None` before the first update.
    pointer: Option<winit::window::CursorIcon>,
}

impl Hover {
    /// The panes are no longer under the pointer: neither a cell nor a link of theirs is.
    pub(super) fn forget_link(&mut self) {
        self.cell = None;
        self.link = None;
    }

    /// Keeps the answer of the lookup of `key`; `false`, the answer being dropped, when
    /// it is no longer the hovered one.
    fn answer_path(&mut self, key: &PathKey, found: Option<FoundPath>) -> bool {
        let Some(path) = self.path.as_mut().filter(|path| path.key == *key) else {
            return false;
        };
        path.found = found;
        true
    }
}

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
    /// button, which is then drawn hovered. Over the help panel, or
    /// while the panel's grip is moved, the shape their egui frame asked for.
    pub(super) fn update_pointer(&mut self) {
        let was = std::mem::take(&mut self.hover.slow_view);
        self.update_pointer_shape();
        if was != self.hover.slow_view {
            self.window.request_redraw();
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one branch per hovered target, in priority order"
    )]
    fn update_pointer_shape(&mut self) {
        let toast = self
            .toast_under_mouse()
            .filter(|_| self.drag.is_none() && self.overlay.is_none());
        self.hover_toast(toast);
        if toast.is_some() {
            self.set_pointer(winit::window::CursorIcon::Pointer);
            if self.tip_hovered.take().is_some() | self.hover.button.take().is_some() {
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
            if self.hover.button.take().is_some() {
                self.window.request_redraw();
            }
            return;
        }
        let tmux_tab = self.tmux_tab_under_mouse();
        if tmux_tab != self.tmux.hovered_tab {
            self.tmux.hovered_tab = tmux_tab;
            self.window.request_redraw();
        }
        let button = self.button_under_mouse();
        if button != self.hover.button {
            self.hover.button = button;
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
        if self.modal_open() {
            if let Some(icon) = self.egui.as_ref().and_then(EguiLayer::pointer) {
                self.set_pointer(icon);
            }
            return;
        }
        if self.overlay.is_none()
            && (self.over_side(x, y)
                || self.over_comparison(x, y)
                || self.help.resizing()
                || self.assistant.panel.resizing())
        {
            if let Some(icon) = self.egui.as_ref().and_then(EguiLayer::pointer) {
                self.set_pointer(icon);
            }
            return;
        }
        if self.overlay.is_some()
            || matches!(self.drag, Some(Drag::Tab { .. } | Drag::Group { .. }))
            || !self.geometry().area.contains(x, y)
        {
            self.set_pointer(winit::window::CursorIcon::Default);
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
        } else if let Some((_, hit)) = self.selection_bar_at(&layout, x, y) {
            if hit == SelectionBarHit::Bar {
                winit::window::CursorIcon::Default
            } else {
                winit::window::CursorIcon::Pointer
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
            self.hover.slow_view = badge == Some(true);
            let over_view = pane.view_control_hover(self.mouse_position);
            let over_button = pane.suggestion_button_at(self.mouse_position).is_some()
                || (self.assistant.enabled()
                    && pane.assistant_button_at(self.mouse_position).is_some())
                || pane
                    .reconnect_button_at(self.mouse_position, self.assistant.enabled())
                    .is_some();
            let over_status_bar = pane.status_bar_at(self.mouse_position).is_some();
            mouse::pointer_icon(
                captured,
                over_control
                    || over_status_bar
                    || over_link
                    || badge.is_some()
                    || over_view
                    || over_button,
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

    /// The status bar under the mouse, unless something over the panes takes the press.
    fn status_bar_under_mouse(&mut self) -> Option<(PaneId, BlockId)> {
        let (x, y) = self.mouse_pixel();
        let layout = self.shown_layout();
        if self.toast_under_mouse().is_some()
            || self.tip_under_mouse().is_some()
            || layout.divider_at(x, y).is_some()
            || self.search_bar_at(&layout, x, y).is_some()
            || self.selection_bar_at(&layout, x, y).is_some()
        {
            return None;
        }
        let id = self.pane_under_mouse()?;
        let block = self
            .workspace
            .pane(id)?
            .status_bar_at(self.mouse_position)?;
        Some((id, block))
    }

    /// Updates the button of a selection bar drawn hovered. Whether the pointer is on a
    /// bar.
    fn update_selection_bar_hover(&mut self) -> bool {
        let selection_bar = if self.overlay.is_some() || self.drag.is_some() {
            None
        } else {
            let (x, y) = self.mouse_pixel();
            let layout = self.shown_layout();
            self.selection_bar_at(&layout, x, y)
        };
        if selection_bar != self.hover.selection_bar {
            self.hover.selection_bar = selection_bar;
            self.window.request_redraw();
        }
        selection_bar.is_some()
    }

    /// Looks the link under the mouse up again when the grid cell under it changed, or
    /// always with `force` (the content may have changed). No link while an overlay is
    /// open or a gesture is in progress. Redraws when the link changed.
    pub(super) fn update_hover(&mut self, force: bool) {
        let over_selection_bar = self.update_selection_bar_hover();
        // Nothing under the selection bar is hovered.
        let covered = self.overlay.is_some()
            || self.drag.is_some()
            || over_selection_bar
            || self.tmux_card_under_mouse().is_some();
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
        if card != self.hover.card {
            self.hover.card = card;
            self.window.request_redraw();
        }
        let bar_button = if covered {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse()
                .and_then(|id| Some((id, self.workspace.pane(id)?.bar_button_at(position)?)))
        };
        if bar_button != self.hover.bar_button {
            self.hover.bar_button = bar_button;
            self.window.request_redraw();
        }
        let checkbox = if covered {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse()
                .and_then(|id| Some((id, self.workspace.pane(id)?.checkbox_at(position)?)))
        };
        if checkbox != self.hover.checkbox {
            self.hover.checkbox = checkbox;
            self.window.request_redraw();
        }
        let status_bar = if covered {
            None
        } else {
            self.status_bar_under_mouse()
        };
        if status_bar != self.hover.status_bar {
            self.hover.status_bar = status_bar;
            self.window.request_redraw();
        }
        let suggestion = if covered {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse().and_then(|id| {
                let (kind, _) = self.workspace.pane(id)?.suggestion_button_at(position)?;
                Some((id, kind))
            })
        };
        if suggestion != self.hover.suggestion_button {
            self.hover.suggestion_button = suggestion;
            self.window.request_redraw();
        }
        self.hover_reconnect_button(covered);
        let button = if covered || !self.assistant.enabled() {
            None
        } else {
            let position = self.mouse_position;
            self.pane_under_mouse()
                .and_then(|id| Some((id, self.workspace.pane(id)?.assistant_button_at(position)?)))
        };
        if button != self.assistant.hovered {
            self.assistant.hovered = button;
            self.window.request_redraw();
        }
        if !force && cell == self.hover.cell {
            return;
        }
        self.hover.cell = cell;
        // A press on a path keeps its lookup: the pointer may move during the gesture.
        if cell.is_none() && self.drag.is_none() {
            self.hover.path = None;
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
        if hovered != self.hover.link {
            self.hover.link = hovered;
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
            self.hover.path = None;
            return None;
        };
        if self
            .hover
            .path
            .as_ref()
            .is_none_or(|hover| hover.key != key)
        {
            self.lookup.find(key.clone());
            self.hover.path = Some(PathHover { key, found: None });
        }
        let found = self.hover.path.as_ref()?.found.as_ref()?;
        Some(path_link(found))
    }

    /// The answer of the lookup thread: dropped unless its key is still the hovered one.
    pub(super) fn path_found(&mut self, key: &PathKey, found: Option<FoundPath>) {
        if !self.hover.answer_path(key, found) {
            return;
        }
        self.update_hover(true);
        self.update_pointer();
    }

    /// Updates the reconnect button under the pointer, none while `covered`.
    fn hover_reconnect_button(&mut self, covered: bool) {
        let reconnect = if covered {
            None
        } else {
            let (position, assistant) = (self.mouse_position, self.assistant.enabled());
            self.pane_under_mouse().and_then(|id| {
                let pane = self.workspace.pane(id)?;
                Some((id, pane.reconnect_button_at(position, assistant)?))
            })
        };
        if reconnect != self.hover.reconnect_button {
            self.hover.reconnect_button = reconnect;
            self.window.request_redraw();
        }
    }

    /// The link at a cell: a URI, else the path already found there.
    pub(super) fn link_under(&self, id: PaneId, source: RowSource, point: Point) -> Option<Link> {
        if let Some(link) = self.workspace.pane(id)?.link_at(source, point) {
            return Some(link);
        }
        let hover = self.hover.path.as_ref()?;
        let found = hover.found.as_ref()?;
        let same = found.range.contains(&point)
            && self.path_key(id, source, point).as_ref() == Some(&hover.key);
        same.then(|| path_link(found))
    }

    /// The link under the mouse when it is Graphene's (see [`links::active`]): pointed
    /// at, underlined and opened on a click.
    pub(super) fn active_link(&self) -> Option<&HoveredLink> {
        let hovered = self.hover.link.as_ref()?;
        let pane = self.workspace.pane(hovered.pane)?;
        links::active(
            pane.captures(hovered.source),
            self.modifiers,
            Platform::current(),
        )
        .then_some(hovered)
    }

    /// Target shown in the link tooltip: the URI of the active OSC 8 link, unless the
    /// wheel hid the tooltip since the mouse last moved.
    pub(super) fn tooltip_uri(&self) -> Option<&str> {
        let hovered = self.active_link()?;
        hovered
            .link
            .uri()
            .filter(|_| hovered.link.explicit && !self.hover.tooltip_hidden)
    }

    /// What the button of a header bar under the pointer does, unless the wheel or a
    /// box over the window hides it.
    fn bar_button_tooltip(&self) -> Option<String> {
        let (pane, button) = self.hover.bar_button?;
        if self.hover.tooltip_hidden || self.overlay.is_some() {
            return None;
        }
        let message = match button {
            BarButton::StopWatch => {
                let root = self.workspace.pane(pane)?.watched_root()?;
                Msg::Terminal(TerminalMsg::WatchStopTooltip {
                    path: root.display().to_string(),
                })
            }
            BarButton::Rerun => {
                let unavailable = self
                    .hover
                    .card
                    .and_then(|(_, block)| self.workspace.pane(pane)?.rerun_unavailable(block));
                unavailable.map_or(
                    Msg::Action(ActionMsg::RerunBlock),
                    rerun::Unavailable::reason,
                )
            }
            BarButton::CopyCommand => Msg::Action(ActionMsg::CopyCommand),
            BarButton::CopyOutput => Msg::Action(ActionMsg::CopyOutput),
            BarButton::Menu => Msg::Terminal(TerminalMsg::BlockMenu),
        };
        Some(i18n::text(self.lang, &message).to_string())
    }

    /// What the reconnect button under the pointer does, or why it cannot, unless the
    /// wheel or a box over the window hides it.
    fn reconnect_tooltip(&self) -> Option<String> {
        let (pane, _) = self.hover.reconnect_button?;
        if self.hover.tooltip_hidden || self.overlay.is_some() {
            return None;
        }
        let message = self.workspace.pane(pane)?.reconnect_unavailable().map_or(
            Msg::Action(ActionMsg::SshReconnect),
            rerun::Unavailable::reason,
        );
        Some(i18n::text(self.lang, &message).to_string())
    }

    /// What a click on the status bar under the pointer does, unless the wheel or a box
    /// over the window hides it.
    fn status_bar_tooltip(&self) -> Option<String> {
        self.hover.status_bar?;
        if self.hover.tooltip_hidden || self.overlay.is_some() {
            return None;
        }
        let modifier = match Platform::current() {
            Platform::Linux => "Ctrl",
            Platform::Mac => "Cmd",
        };
        let message = Msg::Terminal(TerminalMsg::BlockStatusBar {
            modifier: modifier.to_string(),
        });
        Some(i18n::text(self.lang, &message).to_string())
    }

    /// The tooltip of the link, of a header bar button, of a status bar, or of the tmux tab, under the mouse laid out near it, `None`
    /// while no tooltip is shown.
    pub(super) fn tooltip_layout(&mut self) -> Option<TooltipLayout> {
        let uri = match self.tooltip_uri() {
            Some(uri) => uri.to_owned(),
            None if self.hover.slow_view => {
                i18n::text(self.lang, &Msg::Terminal(TerminalMsg::StructuredSlow)).to_string()
            }
            None => match self
                .bar_button_tooltip()
                .or_else(|| self.reconnect_tooltip())
                .or_else(|| self.status_bar_tooltip())
            {
                Some(label) => label,
                None => self.tmux_tab_tooltip()?,
            },
        };
        // A link, a watched path or a tmux session may hold a secret.
        let uri = self.masked(&uri).into_owned();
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
        self.hover.cell = None;
        if self.hover.card.take().is_some()
            | self.hover.bar_button.take().is_some()
            | self.hover.checkbox.take().is_some()
            | self.hover.selection_bar.take().is_some()
            | self.hover.status_bar.take().is_some()
            | self.hover.reconnect_button.take().is_some()
            | self.assistant.hovered.take().is_some()
        {
            self.window.request_redraw();
        }
        if self.hover.link.take().is_some() {
            self.window.request_redraw();
        }
        self.update_pointer();
        // The last position of the pointer may still be on a toast.
        self.hover_toast(None);
        self.hover.slow_view = false;
        if self.tmux.hovered_tab.take().is_some() {
            self.window.request_redraw();
        }
        if self.hover.button.take().is_some() {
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
        if !links::click_opens(&press.press, &cell, same, Platform::current()) {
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
            self.show_toast(ToastNotice::AddressRefused {
                address: hidden::excerpt(&address),
                reason,
            });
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
            self.show_toast(ToastNotice::AddressNotOpened);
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
            Plan::External(launch) => {
                let name = launch.name.clone();
                if let Err(error) = editor::launch_external(launch) {
                    log::warn!("cannot start the editor {name}: {error}");
                    self.show_toast(ToastNotice::EditorNotStarted {
                        name,
                        error: error.to_string(),
                    });
                }
            }
            Plan::Pane(launch) => self.open_editor(beside, launch),
        }
    }

    /// Applies the pointer shape `icon` when it changed.
    pub(super) fn set_pointer(&mut self, icon: winit::window::CursorIcon) {
        if self.hover.pointer != Some(icon) {
            self.window.set_cursor(icon);
            self.hover.pointer = Some(icon);
        }
    }
}
