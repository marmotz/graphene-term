//! Drawing of the first steps window: a box over the whole window holding the step shown
//! and the buttons walking through the steps.

use egui::{Align, Layout, ScrollArea, Ui, vec2};

use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input::Action;
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::text::{Style, Texts};

use super::{Onboarding, Step};

/// Width of the box, in points.
const WIDTH: f32 = 440.0;
/// Room between the edges of the box and what it holds, in points.
const PADDING: i8 = 20;
/// Room left around the box and taken by its title and buttons, in points.
const CHROME: f32 = 160.0;

/// What a frame of the window asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Previous,
    /// The next step, or the end of the window on the last one.
    Next,
    Skip,
    /// Open the welcome page of the help.
    Welcome,
}

impl Onboarding {
    /// One frame of the window. A click beside the box does nothing: the window shows
    /// once, a stray click must not lose it.
    pub(in crate::app) fn show(&self, ui: &mut Ui, lang: Lang) -> Option<Request> {
        let mut request = None;
        let text = |msg| i18n::text(lang, &Msg::Terminal(msg));
        let height = (ui.ctx().content_rect().height() - CHROME).max(40.0);
        let modal = ModalBox {
            id: "onboarding",
            width: WIDTH,
            padding: PADDING,
            placement: Placement::Center,
        };
        modal.show(ui.ctx(), |ui| {
            ui.show_heading(text(TerminalMsg::OnboardingTitle));
            ui.add_space(8.0);
            ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| match self.step() {
                    Step::Shortcuts => {
                        if self.shortcuts_step(ui, lang) {
                            request = Some(Request::Welcome);
                        }
                    }
                });
            ui.add_space(16.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ui.spacing().interact_size.y),
                Layout::right_to_left(Align::Center),
                |ui| {
                    let next = if self.is_last() {
                        TerminalMsg::OnboardingFinish
                    } else {
                        TerminalMsg::OnboardingNext
                    };
                    if ui.show_button(text(next)).clicked() {
                        request = Some(Request::Next);
                    }
                    ui.add_enabled_ui(self.current > 0, |ui| {
                        if ui
                            .show_button(text(TerminalMsg::OnboardingPrevious))
                            .clicked()
                        {
                            request = Some(Request::Previous);
                        }
                    });
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if ui.show_button(text(TerminalMsg::OnboardingSkip)).clicked() {
                            request = Some(Request::Skip);
                        }
                    });
                },
            );
        });
        request
    }

    /// The keys worth knowing, each beside what it does, then the link to the welcome
    /// page; whether the link was clicked.
    fn shortcuts_step(&self, ui: &mut Ui, lang: Lang) -> bool {
        let text = |msg| i18n::text(lang, &Msg::Terminal(msg));
        ui.show_label(text(TerminalMsg::OnboardingShortcuts).strong());
        ui.show_label(text(TerminalMsg::OnboardingShortcutsHint).weak().small());
        ui.add_space(8.0);
        egui::Grid::new("onboarding-shortcuts")
            .num_columns(2)
            .spacing(vec2(24.0, 6.0))
            .show(ui, |ui| {
                for (action, keys) in &self.shortcuts {
                    ui.show_label(i18n::text(lang, &Action::label(*action)));
                    match keys {
                        Some(keys) => {
                            ui.show_label(i18n::UiText::user(keys).strong());
                        }
                        None => {
                            ui.show_label(text(TerminalMsg::HelpNoShortcut).weak());
                        }
                    }
                    ui.end_row();
                }
            });
        ui.add_space(8.0);
        ui.show_link(text(TerminalMsg::OnboardingWelcome)).clicked()
    }
}

#[cfg(test)]
mod tests;
