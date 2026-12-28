//! An answer drawn from its Markdown (`assistant::answer`): text, lists, quotes and
//! code, each proposed command with its **Execute**, **Insert** and **Copy** buttons. They
//! are actions of the user: nothing runs without a click.

use crate::i18n::ActionMsg;
use egui::text::LayoutJob;
use egui::{Align, FontSelection, Frame, Label, Layout, Margin, Stroke, TextFormat, TextStyle, Ui};

use super::Requests;
use crate::assistant::answer::{self, Block, Code, Inline, Prompt, Refusal};
use crate::help::theme::Faces;
use crate::i18n::{self, AssistantMsg, Lang, Msg, UiText};
use crate::input::hidden;
use crate::renderer::egui_layer::text::{Style, Texts};

const BLOCK_GAP: f32 = 6.0;
const INDENT: f32 = 10.0;
/// Width of the marker of a list item.
const MARKER: f32 = 18.0;

/// Draws `markdown`, what the user asks of it left in `requests`.
pub fn show(ui: &mut Ui, lang: Lang, markdown: &str, prompt: Prompt, requests: &mut Requests) {
    let mut view = View {
        lang,
        prompt,
        requests,
        faces: Faces::of(ui.ctx()),
    };
    view.blocks(ui, &answer::parse(markdown));
}

struct View<'a> {
    lang: Lang,
    prompt: Prompt,
    requests: &'a mut Requests,
    faces: Faces,
}

impl View<'_> {
    fn blocks(&mut self, ui: &mut Ui, blocks: &[Block]) {
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 {
                ui.add_space(BLOCK_GAP);
            }
            ui.push_id(index, |ui| self.block(ui, block));
        }
    }

    fn block(&mut self, ui: &mut Ui, block: &Block) {
        match block {
            Block::Heading(inline) => self.text(ui, inline, true),
            Block::Paragraph(inline) => self.text(ui, inline, false),
            Block::Code(code) => self.code(ui, code),
            Block::List { start, items } => {
                for (index, item) in items.iter().enumerate() {
                    let marker = match start {
                        Some(first) => format!("{}.", first.saturating_add(index as u64)),
                        None => "\u{2022}".to_owned(),
                    };
                    ui.horizontal_top(|ui| {
                        ui.add_sized(
                            [MARKER, ui.text_style_height(&TextStyle::Body)],
                            Label::new(egui::RichText::new(marker).weak()),
                        );
                        ui.vertical(|ui| {
                            ui.push_id(index, |ui| self.blocks(ui, item));
                        });
                    });
                }
            }
            Block::Quote(blocks) => {
                let response = Frame::new()
                    .inner_margin(Margin {
                        left: INDENT as i8,
                        ..Margin::ZERO
                    })
                    .show(ui, |ui| self.blocks(ui, blocks))
                    .response;
                ui.painter().vline(
                    response.rect.left() + 1.0,
                    response.rect.y_range(),
                    Stroke::new(2.0, ui.visuals().weak_text_color()),
                );
            }
            Block::Rule => {
                ui.separator();
            }
        }
    }

    /// The runs of `inline`, then the addresses of its links: nothing is opened without
    /// its address shown.
    fn text(&mut self, ui: &mut Ui, inline: &Inline, heading: bool) {
        let body = FontSelection::Default.resolve(ui.style());
        let visuals = ui.visuals();
        let mut job = LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        for span in &inline.spans {
            let strong = heading || span.bold;
            let mut format = if span.code {
                let mut format = TextFormat::simple(
                    TextStyle::Monospace.resolve(ui.style()),
                    visuals.text_color(),
                );
                format.background = visuals.extreme_bg_color;
                format
            } else {
                let color = if strong {
                    visuals.strong_text_color()
                } else {
                    visuals.text_color()
                };
                TextFormat::simple(self.faces.font(body.size, strong, span.italic), color)
            };
            if span.link.is_some() {
                format.underline = Stroke::new(1.0, format.color);
            }
            job.append(UiText::user(&span.text).as_str(), 0.0, format);
        }
        ui.add(Label::new(job));
        for address in inline.links() {
            let shown = UiText::user(address).small();
            if !answer::openable(address) {
                ui.show_label(shown.weak());
            } else if ui.show_link(shown).clicked() {
                self.requests.link = Some(address.to_owned());
            }
        }
    }

    /// A code block. A command is shown and copied with its hidden characters written
    /// out, and says under it why it cannot be inserted.
    fn code(&mut self, ui: &mut Ui, code: &Code) {
        let shown = if code.command {
            hidden::reveal(&code.text)
        } else {
            code.text.clone()
        };
        Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .inner_margin(Margin::same(8))
            .corner_radius(4)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(Label::new(
                    egui::RichText::new(UiText::user(&shown)).monospace(),
                ));
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if ui
                        .show_button(i18n::text(self.lang, &Msg::Action(ActionMsg::Copy)))
                        .clicked()
                    {
                        self.requests.copy = Some(shown.clone());
                    }
                    if code.command {
                        self.insert(ui, &code.text);
                        self.execute(ui, &code.text);
                    }
                });
            });
        if code.command && !hidden::find(&code.text).is_empty() {
            let reason = Msg::Assistant(AssistantMsg::Refusal(Refusal::HiddenCharacter));
            ui.show_label(i18n::text(self.lang, &reason).small().weak());
        }
    }

    /// The **Insert** button of `command`, greyed with the reason when it cannot be.
    fn insert(&mut self, ui: &mut Ui, command: &str) {
        let refusal = answer::insertion(command, self.prompt).err();
        if self.command_button(ui, &Msg::Assistant(AssistantMsg::Insert), refusal) {
            self.requests.insert = Some(command.to_owned());
        }
    }

    /// The **Execute** button of `command`: the same, for running it.
    fn execute(&mut self, ui: &mut Ui, command: &str) {
        let refusal = answer::execution(command, self.prompt).err();
        if self.command_button(ui, &Msg::Assistant(AssistantMsg::Execute), refusal) {
            self.requests.run = Some(command.to_owned());
        }
    }

    /// Whether the button `label` was clicked; disabled with its reason on `refusal`.
    fn command_button(&mut self, ui: &mut Ui, label: &Msg, refusal: Option<Refusal>) -> bool {
        let response = ui
            .add_enabled_ui(refusal.is_none(), |ui| {
                ui.show_button(i18n::text(self.lang, label))
            })
            .inner;
        match refusal {
            Some(refusal) => {
                let reason = i18n::text(self.lang, &Msg::Assistant(AssistantMsg::Refusal(refusal)));
                response.on_disabled_hover_text(reason);
                false
            }
            None => response.clicked(),
        }
    }
}
