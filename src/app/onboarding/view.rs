//! Drawing of the first steps window: a box over the whole window holding the step shown
//! and the buttons walking through the steps.

use egui::text::LayoutJob;
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, ScrollArea, Sense, Stroke,
    TextFormat, TextStyle, Ui, vec2,
};

use crate::config::{Config, MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::i18n::{self, Lang, Msg, SettingsField, SettingsSection, TerminalMsg};
use crate::input::Action;
use crate::renderer::egui_layer::fonts;
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::renderer::egui_layer::visuals::color as color32;
use crate::theme::palette::Palette;

use super::{Onboarding, Step};

/// Width of the box, in points.
const WIDTH: f32 = 660.0;
/// Room between the edges of the box and what it holds, in points.
const PADDING: i8 = 32;
/// Room left around the box and taken by its title and buttons, in points.
const CHROME: f32 = 200.0;
/// Least height of a step, in points, on a window high enough: the short steps have the
/// same one, so that the buttons stay put.
const BODY_HEIGHT: f32 = 460.0;
/// Smallest size of the buttons, in points.
const BUTTON_SIZE: egui::Vec2 = egui::vec2(104.0, 32.0);
/// Diameter of the dot of a step, in points.
const DOT: f32 = 8.0;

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
    /// One frame of the window, `palette` holding the colors of the terminal. A click
    /// beside the box does nothing: the window shows once, a stray click must not lose it.
    pub(in crate::app) fn show(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        palette: &Palette,
    ) -> Option<Request> {
        let font_size = self.settings.as_ref().map_or_else(
            || Config::default().font.size,
            |settings| settings.config().font.size,
        );
        let sample = Sample { palette, font_size };
        let mut settings = self.settings.take();
        let request = self.show_with(ui, lang, sample, &mut |ui, section, fields| {
            let Some(settings) = settings.as_mut() else {
                return;
            };
            if section == SettingsSection::Assistant {
                settings.show_providers(ui, |ui| assistant_heading(ui, lang));
            } else {
                settings.show_fields(ui, section, fields);
            }
        });
        self.settings = settings;
        request
    }

    /// [`Self::show`] with the settings of the steps drawn by `form`.
    fn show_with(
        &self,
        ui: &mut Ui,
        lang: Lang,
        sample: Sample<'_>,
        form: &mut dyn FnMut(&mut Ui, SettingsSection, &'static [SettingsField]),
    ) -> Option<Request> {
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
            let spacing = ui.spacing_mut();
            spacing.item_spacing = vec2(10.0, 8.0);
            spacing.button_padding = vec2(12.0, 6.0);
            spacing.interact_size.y = 28.0;
            ui.horizontal(|ui| {
                ui.show_label(text(TerminalMsg::OnboardingTitle).weak());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.dots(ui));
            });
            ui.add_space(16.0);
            ScrollArea::vertical()
                // Each step starts from its top.
                .id_salt(("onboarding-step", self.current))
                .max_height(height)
                // A long step takes its height at once, not a little more each frame.
                .min_scrolled_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_min_height(height.min(BODY_HEIGHT));
                    match self.step() {
                        Step::Theme => self.settings_step(
                            ui,
                            lang,
                            (
                                TerminalMsg::OnboardingTheme,
                                TerminalMsg::OnboardingThemeHint,
                            ),
                            sample,
                            form,
                        ),
                        Step::Font => self.settings_step(
                            ui,
                            lang,
                            (TerminalMsg::OnboardingFont, TerminalMsg::OnboardingFontHint),
                            sample,
                            form,
                        ),
                        Step::Shortcuts => {
                            if self.shortcuts_step(ui, lang) {
                                request = Some(Request::Welcome);
                            }
                        }
                        Step::Assistant => self.help_step(ui, lang, form),
                    }
                });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), BUTTON_SIZE.y),
                Layout::right_to_left(Align::Center),
                |ui| {
                    let next = if self.is_last() {
                        TerminalMsg::OnboardingFinish
                    } else {
                        TerminalMsg::OnboardingNext
                    };
                    // The way forward stands out.
                    let accent = ui.visuals().hyperlink_color;
                    let label = text(next).strong().into_widget_text(ui, TextStyle::Button);
                    let primary = egui::Button::new(label)
                        .min_size(BUTTON_SIZE)
                        .fill(accent.gamma_multiply(0.25))
                        .stroke(Stroke::new(1.0, accent));
                    if ui.add(primary).clicked() {
                        request = Some(Request::Next);
                    }
                    ui.add_enabled_ui(self.current > 0, |ui| {
                        if button(ui, text(TerminalMsg::OnboardingPrevious)).clicked() {
                            request = Some(Request::Previous);
                        }
                    });
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if button(ui, text(TerminalMsg::OnboardingSkip)).clicked() {
                            request = Some(Request::Skip);
                        }
                    });
                },
            );
        });
        request
    }

    /// A step of settings: its title and what it is for, the fields, then the `sample`
    /// showing what they give, under the fields so they stay put while it changes.
    fn settings_step(
        &self,
        ui: &mut Ui,
        lang: Lang,
        (title, hint): (TerminalMsg, TerminalMsg),
        sample: Sample<'_>,
        form: &mut dyn FnMut(&mut Ui, SettingsSection, &'static [SettingsField]),
    ) {
        step_heading(ui, lang, (title, hint));
        self.step_settings(ui, form);
        ui.add_space(8.0);
        sample.show(ui);
    }

    /// What helps while working: the tips and explanations, then the assistant, which
    /// can be left out.
    fn help_step(
        &self,
        ui: &mut Ui,
        lang: Lang,
        form: &mut dyn FnMut(&mut Ui, SettingsSection, &'static [SettingsField]),
    ) {
        let heading = (TerminalMsg::OnboardingHelp, TerminalMsg::OnboardingHelpHint);
        step_heading(ui, lang, heading);
        self.step_settings(ui, form);
    }

    /// One dot per step, the one shown in the accent color.
    fn dots(&self, ui: &mut Ui) {
        let gap = DOT;
        let count = self.steps.len() as f32;
        let size = vec2(count * DOT + (count - 1.0) * gap, DOT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let accent = ui.visuals().hyperlink_color;
        let rest = ui.visuals().weak_text_color().gamma_multiply(0.5);
        for index in 0..self.steps.len() {
            let x = rect.left() + index as f32 * (DOT + gap) + DOT / 2.0;
            let color = if index == self.current { accent } else { rest };
            ui.painter()
                .circle_filled(egui::pos2(x, rect.center().y), DOT / 2.0, color);
        }
    }

    /// The settings of the step, drawn by `form`.
    fn step_settings(
        &self,
        ui: &mut Ui,
        form: &mut dyn FnMut(&mut Ui, SettingsSection, &'static [SettingsField]),
    ) {
        if let Some((section, fields)) = self.step().settings() {
            form(ui, section, fields);
        }
    }

    /// The keys worth knowing, each beside what it does, then the link to the welcome
    /// page; whether the link was clicked.
    fn shortcuts_step(&self, ui: &mut Ui, lang: Lang) -> bool {
        let text = |msg| i18n::text(lang, &Msg::Terminal(msg));
        let heading = (
            TerminalMsg::OnboardingShortcuts,
            TerminalMsg::OnboardingShortcutsHint,
        );
        step_heading(ui, lang, heading);
        egui::Grid::new("onboarding-shortcuts")
            .num_columns(2)
            .spacing(vec2(32.0, 14.0))
            .show(ui, |ui| {
                for (action, keys) in &self.shortcuts {
                    ui.show_label(i18n::text(lang, &Action::label(*action)));
                    match keys {
                        Some(keys) => keycap(ui, keys),
                        None => {
                            ui.show_label(text(TerminalMsg::HelpNoShortcut).weak());
                        }
                    }
                    ui.end_row();
                }
            });
        ui.add_space(20.0);
        ui.show_link(text(TerminalMsg::OnboardingOpenHelp))
            .clicked()
    }
}

/// A button of the foot of the window.
fn button(ui: &mut Ui, text: i18n::UiText) -> egui::Response {
    ui.add(egui::Button::new(text.into_string()).min_size(BUTTON_SIZE))
}

/// A shortcut as a key: framed.
fn keycap(ui: &mut Ui, keys: &str) {
    let style = ui.visuals().widgets.inactive;
    Frame::new()
        .fill(style.weak_bg_fill)
        .stroke(style.bg_stroke)
        .corner_radius(style.corner_radius)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.show_label(i18n::UiText::user(keys).strong());
        });
}

/// The title of what the help step says of the assistant.
fn assistant_heading(ui: &mut Ui, lang: Lang) {
    let text = |msg| i18n::text(lang, &Msg::Terminal(msg));
    ui.show_label(text(TerminalMsg::OnboardingAssistant).strong());
    ui.show_label(text(TerminalMsg::OnboardingAssistantHint).weak());
    ui.add_space(8.0);
}

/// The title of a step and what it is for.
fn step_heading(ui: &mut Ui, lang: Lang, (title, hint): (TerminalMsg, TerminalMsg)) {
    let text = |msg| i18n::text(lang, &Msg::Terminal(msg));
    ui.show_heading(text(title));
    ui.show_label(text(hint).weak());
    ui.add_space(20.0);
}

/// Lines of the sample of a terminal: texts, each in an ANSI color or in the foreground.
/// Commands and their output, the same in every language.
const SAMPLE: [&[(&str, Option<usize>)]; 4] = [
    &[
        ("you@graphene", Some(2)),
        (":", None),
        ("~/project", Some(4)),
        ("$ ls", None),
    ],
    &[
        ("docs  src  ", Some(4)),
        ("build.sh", Some(2)),
        ("  README.md", None),
    ],
    &[("modified:  ", Some(1)), ("src/main.rs", None)],
    &[("0O 1lI |  {} [] ()  => != ->", None)],
];

/// What the theme and font settings give: a few lines of a terminal in the colors and
/// the font of the grid.
#[derive(Debug, Clone, Copy)]
struct Sample<'a> {
    palette: &'a Palette,
    /// The configured font size, in points.
    font_size: f32,
}

impl Sample<'_> {
    fn show(self, ui: &mut Ui) {
        let size = self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        let font = FontId::new(size, FontFamily::Name(fonts::GRID.into()));
        let foreground = color32(self.palette.foreground);
        let color = |index: Option<usize>| {
            index
                .and_then(|index| self.palette.indexed.get(index))
                .map_or(foreground, |&color| color32(color))
        };
        let style = ui.visuals().widgets.noninteractive;
        Frame::new()
            .fill(color32(self.palette.background))
            .stroke(style.bg_stroke)
            .corner_radius(style.corner_radius)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for line in SAMPLE {
                    let mut job = LayoutJob::default();
                    for &(text, index) in line {
                        job.append(text, 0.0, TextFormat::simple(font.clone(), color(index)));
                    }
                    // A large font is cut at the edge rather than wrapped.
                    ui.add(egui::Label::new(job).truncate());
                }
                ui.add_space(4.0);
                self.swatches(ui);
            });
    }

    /// The 16 ANSI colors.
    fn swatches(self, ui: &mut Ui) {
        let gap = 2.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
        let width = (rect.width() - 15.0 * gap) / 16.0;
        let mut left = rect.left();
        for &color in self.palette.indexed.iter().take(16) {
            let swatch = egui::Rect::from_min_size(
                egui::pos2(left, rect.top()),
                vec2(width.max(0.0), rect.height()),
            );
            let color: Color32 = color32(color);
            ui.painter()
                .rect_filled(swatch, CornerRadius::same(2), color);
            left += width + gap;
        }
    }
}

#[cfg(test)]
mod tests;
