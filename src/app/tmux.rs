//! The tmux control mode of the panes (`tmux -CC`): the events of their gateways, and the
//! card of the control panes.

use crate::renderer::UiFont;
use crate::renderer::chrome::pane_bar;
use crate::renderer::chrome::tmux_card::{
    TmuxButton, TmuxCardContent, TmuxCardHit, TmuxCardLayout,
};
use crate::terminal::PaneId;
use crate::terminal::tmux::TmuxEvent;
use crate::terminal::tmux::session::{ControlSession, Step};
use crate::workspace::tree::Layout;

use super::Session;

impl Session {
    /// Handles an event from the control mode of the pane `id`; events of a pane already
    /// closed, or whose control mode was left, are dropped.
    pub(super) fn handle_tmux_event(&mut self, id: PaneId, event: &TmuxEvent) {
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        let steps = match event {
            TmuxEvent::Started => {
                pane.tmux = Some(ControlSession::default());
                // What the mouse and the search were doing in the pane is over.
                pane.clear_selection();
                pane.close_search();
                vec![ControlSession::FIRST]
            }
            TmuxEvent::Exited(reason) => {
                if pane.tmux.take().is_none() {
                    return;
                }
                log::debug!("tmux left the control mode: {reason:?}");
                Vec::new()
            }
            event => match pane.tmux.as_mut() {
                Some(session) => session.apply(event),
                None => return,
            },
        };
        self.run_tmux_steps(id, steps);
        self.tmux_card_changed(id);
    }

    fn run_tmux_steps(&mut self, id: PaneId, steps: Vec<Step>) {
        for step in steps {
            match step {
                Step::Send(command, request) => {
                    if let Some(pane) = self.workspace.pane(id)
                        && !pane.terminal.tmux.send(command, request)
                    {
                        log::debug!("tmux is leaving, command not sent: {command}");
                    }
                }
                Step::TooOld(version) => {
                    log::warn!("tmux is too old for its control mode: {version:?}");
                    self.tmux_too_old = Some(version);
                    // The banner takes a strip above the panes.
                    self.relayout();
                }
            }
        }
    }

    /// The card of the pane `id` appears, changes or goes away.
    fn tmux_card_changed(&mut self, id: PaneId) {
        if self.workspace.is_visible(id) {
            self.window.request_redraw();
        }
    }

    /// The cards of the control panes of `layout`.
    pub(super) fn tmux_cards(&mut self, layout: &Layout) -> Vec<TmuxCardLayout> {
        let chrome = self.ui_metrics(UiFont::Chrome);
        let title = self.ui_metrics(UiFont::Palette);
        let lang = self.lang;
        let renderer = &mut self.renderer;
        layout
            .panes
            .iter()
            .filter_map(|&(id, rect)| {
                let session = self.workspace.pane(id)?.tmux.as_ref()?;
                let (_, content) = pane_bar::split(rect, chrome);
                Some(TmuxCardLayout::new(
                    id,
                    content,
                    &TmuxCardContent::new(session, lang),
                    chrome,
                    title,
                    |font, text| renderer.ui_text_width(font, text),
                ))
            })
            .collect()
    }

    /// What of the cards drawn last is under the mouse, with the pane it is in.
    pub(super) fn tmux_card_under_mouse(&self) -> Option<(PaneId, TmuxCardHit)> {
        let (x, y) = self.mouse_pixel();
        self.tmux_cards_drawn
            .iter()
            // The session may have ended since.
            .filter(|card| {
                self.workspace.is_visible(card.pane)
                    && self
                        .workspace
                        .pane(card.pane)
                        .is_some_and(|pane| pane.tmux.is_some())
            })
            .find_map(|card| Some((card.pane, card.hit(x, y)?)))
    }

    /// A left press on `hit` in the control pane `id`.
    pub(super) fn tmux_card_press(&mut self, id: PaneId, hit: TmuxCardHit) {
        if self.workspace.active_pane_id() != Some(id) {
            self.focus_pane(id);
        }
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        match hit {
            TmuxCardHit::Button(TmuxButton::Detach) => {
                let step = pane.tmux.as_mut().and_then(ControlSession::detach);
                self.run_tmux_steps(id, step.into_iter().collect());
            }
            TmuxCardHit::Button(TmuxButton::ForceExit) => {
                pane.terminal.tmux.force_exit();
                pane.tmux = None;
            }
            TmuxCardHit::Backdrop => return,
        }
        self.tmux_card_changed(id);
        self.update_pointer();
    }
}
