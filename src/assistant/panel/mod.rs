//! The side panel of the assistant, drawn in the egui layer: the provider picked, the
//! conversation of the active pane and the draft of the next request, which is also the
//! preview of what will be sent. It only draws: what the user asks is left for the
//! window in [`Requests`].

pub mod layout;
mod rich;
mod thumbnails;

#[cfg(test)]
mod tests;

use crate::i18n::ActionMsg;
use egui::text::LayoutJob;
use egui::{
    Align, CentralPanel, CollapsingHeader, ComboBox, CursorIcon, Frame, Id, Key, KeyboardShortcut,
    Label, Layout, Margin, Modifiers, Panel, Rect, ScrollArea, Sense, Stroke, TextEdit, TextFormat,
    TextStyle, Ui, UiBuilder,
};

use crate::assistant::answer::Prompt;
use crate::assistant::chat::{Chat, Choice};
use crate::assistant::image::{Image, ImageError, Pixels};
use crate::assistant::panel::layout::Side;
use crate::assistant::panel::thumbnails::Thumbnails;
use crate::assistant::provider::{Addition, Locality};
use crate::assistant::{Action, Draft, Role, State};
use crate::help::MIN_WIDTH;
use crate::i18n::{self, AssistantMsg, Lang, Msg, TerminalMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};

/// Width of the panel when it was never resized, in logical points.
pub const DEFAULT_WIDTH: f32 = 380.0;
const GRIP_WIDTH: f32 = 4.0;
/// Longest message shown whole: a longer one, mostly its context, is folded.
const FOLDED_LINES: usize = 6;

/// What the panel shows, gathered by the window.
pub struct View<'a> {
    /// The chat of the active pane, `None` without one.
    pub chat: Option<&'a mut Chat>,
    /// Names of the providers configured.
    pub providers: &'a [String],
    /// The provider and model of the chat.
    pub selected: Option<&'a Choice>,
    /// The models of its provider, `None` standing for the default one.
    pub models: &'a [Option<String>],
    /// The name of that default one, when the provider names it.
    pub default_model: Option<&'a str>,
    /// Where its content goes, `None` while it is being asked.
    pub locality: Option<Locality>,
    /// Whether it asks for the preview even when local.
    pub preview_always: bool,
    /// What it sends by itself.
    pub additions: &'a [Addition],
    /// What the shell of the pane can receive.
    pub prompt: Prompt,
    /// Whether the model chosen accepts images.
    pub reads_images: bool,
}

/// What the user asked in the last frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Requests {
    pub close: bool,
    pub send: bool,
    pub cancel: bool,
    /// The provider or the model picked.
    pub choice: Option<Choice>,
    /// The grip was moved.
    pub width: bool,
    /// The grip was released.
    pub resized: bool,
    /// The command to insert at the prompt of the pane.
    pub insert: Option<String>,
    /// The command the user runs at that prompt.
    pub run: Option<String>,
    /// The command to copy.
    pub copy: Option<String>,
    /// The address clicked, a web page.
    pub link: Option<String>,
}

/// What the panel keeps while the window lives.
pub struct AssistantPanel {
    open: bool,
    width: f32,
    /// Whether it has the keyboard.
    pub focused: bool,
    resizing: bool,
    /// Give the question field the keyboard in the next frame.
    focus_question: bool,
    requests: Requests,
    /// Why the last image was not attached.
    notice: Option<ImageError>,
    thumbnails: Thumbnails,
}

impl Default for AssistantPanel {
    fn default() -> Self {
        Self {
            open: false,
            width: DEFAULT_WIDTH,
            focused: false,
            resizing: false,
            focus_question: false,
            requests: Requests::default(),
            notice: None,
            thumbnails: Thumbnails::default(),
        }
    }
}

impl AssistantPanel {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Shows the panel, with the keyboard.
    pub fn open(&mut self) {
        self.open = true;
        self.focus();
    }

    /// Gives the panel the keyboard, in its question field.
    pub fn focus(&mut self) {
        self.focused = true;
        self.focus_question = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focused = false;
        self.resizing = false;
        self.focus_question = false;
        self.notice = None;
        self.thumbnails = Thumbnails::default();
    }

    /// Attaches `image` to the draft of `chat`, when the model `reads` images, else
    /// says why not.
    pub fn attach(&mut self, chat: &mut Chat, image: Result<Image, ImageError>, reads: bool) {
        let attached = if reads {
            image.and_then(|image| chat.conversation.attach(image))
        } else {
            Err(ImageError::NotAccepted)
        };
        self.notice = attached.err();
    }

    /// The width wanted, in logical points.
    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    pub fn resizing(&self) -> bool {
        self.resizing
    }

    pub fn take_requests(&mut self) -> Requests {
        std::mem::take(&mut self.requests)
    }

    /// Lays the panel out in `rect`, in points, its texts in `lang`.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, lang: Lang, mut view: View<'_>) {
        let mut chat = view.chat.take();
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            let fill = ui.visuals().panel_fill;
            ui.painter().rect_filled(rect, 0.0, fill);
            let frame = Frame::new().fill(fill).inner_margin(Margin {
                left: 14,
                right: 12,
                top: 10,
                bottom: 10,
            });
            Panel::top("assistant_header")
                .resizable(false)
                .frame(frame)
                .show(ui, |ui| self.header(ui, lang, &view));
            Panel::bottom("assistant_draft")
                .resizable(false)
                .frame(frame)
                .show(ui, |ui| {
                    if let Some(chat) = chat.as_deref_mut() {
                        self.draft(ui, lang, chat, &view);
                    }
                });
            CentralPanel::default().frame(frame).show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("assistant_conversation")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if let Some(chat) = &mut chat {
                            conversation(
                                ui,
                                lang,
                                chat,
                                view.prompt,
                                &mut self.requests,
                                &mut self.thumbnails,
                            );
                            if !chat.is_running() {
                                let history =
                                    view.selected.is_some_and(|to| chat.shows_history(to));
                                preview(ui, lang, chat, &view, history, &mut self.thumbnails);
                            }
                        }
                    });
            });
            self.grip(ui, rect);
        });
        // The textures of what is no longer shown are freed.
        self.thumbnails.keep_shown();
    }

    /// Attaches the images egui got from a paste in the panel.
    fn pasted(&mut self, ui: &Ui, chat: &mut Chat, reads: bool) {
        if !self.focused {
            return;
        }
        let images: Vec<_> = ui.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::PasteImage(image) => Some(image.clone()),
                    _ => None,
                })
                .collect()
        });
        for image in images {
            let pixels = Pixels {
                width: u32::try_from(image.width()).unwrap_or(u32::MAX),
                height: u32::try_from(image.height()).unwrap_or(u32::MAX),
                rgba: image
                    .pixels
                    .iter()
                    .flat_map(|color| color.to_srgba_unmultiplied())
                    .collect(),
            };
            self.attach(chat, Image::from_pixels(pixels), reads);
        }
    }

    /// The images of the draft, each with its removal, and why one cannot be used.
    fn attachments(&mut self, ui: &mut Ui, lang: Lang, chat: &mut Chat, view: &View<'_>) {
        let images = chat
            .conversation
            .draft()
            .map_or(&[][..], |draft| &draft.images);
        let mut removed = None;
        if !images.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (index, image) in images.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        self.thumbnails.show(ui, image);
                        if ui
                            .show_button(UiText::symbol("\u{d7}"))
                            .on_hover_text(i18n::text(
                                lang,
                                &Msg::Assistant(AssistantMsg::RemoveImage),
                            ))
                            .clicked()
                        {
                            removed = Some(index);
                        }
                    });
                }
            });
        }
        if let (Some(index), Some(draft)) = (removed, chat.conversation.draft_mut()) {
            draft.images.remove(index);
            self.notice = None;
        }
        if view.reads_images && self.notice == Some(ImageError::NotAccepted) {
            self.notice = None;
        }
        let refused =
            view.selected.is_some() && !view.reads_images && chat.conversation.holds_images();
        let error = if refused {
            Some(ImageError::NotAccepted)
        } else {
            self.notice
        };
        if let Some(error) = error {
            let color = ui.visuals().warn_fg_color;
            let message = Msg::Assistant(AssistantMsg::ImageError(error));
            ui.show_label(i18n::text(lang, &message).color(color).small());
        }
        if refused
            && !chat.is_running()
            && ui
                .show_button(i18n::text(
                    lang,
                    &Msg::Assistant(AssistantMsg::RemoveImages),
                ))
                .clicked()
        {
            chat.conversation.remove_images();
            self.notice = None;
        }
    }

    fn header(&mut self, ui: &mut Ui, lang: Lang, view: &View<'_>) {
        ui.horizontal(|ui| {
            ui.show_label(i18n::text(lang, &Msg::Assistant(AssistantMsg::Title)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .show_button(UiText::symbol("\u{d7}"))
                    .on_hover_text(i18n::text(lang, &Msg::Terminal(TerminalMsg::Close)))
                    .clicked()
                {
                    self.requests.close = true;
                }
            });
        });
        if view.providers.is_empty() {
            ui.show_label(i18n::text(lang, &Msg::Assistant(AssistantMsg::NoProvider)).weak());
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let selected = view.selected.map_or("", |choice| choice.provider.as_str());
            ComboBox::from_id_salt("assistant_provider")
                .selected_text(UiText::user(selected))
                .show_ui(ui, |ui| {
                    for name in view.providers {
                        let chosen = name == selected;
                        if ui.show_selectable(chosen, UiText::user(name)).clicked() && !chosen {
                            self.requests.choice = Some(Choice::of(name));
                        }
                    }
                });
            self.model_picker(ui, lang, view);
            if view.selected.is_some() {
                let place = match view.locality {
                    Some(Locality::Local) => Msg::Assistant(AssistantMsg::Local),
                    Some(Locality::Remote) => Msg::Assistant(AssistantMsg::Remote),
                    None => Msg::Assistant(AssistantMsg::Checking),
                };
                ui.show_label(i18n::text(lang, &place).weak());
            }
        });
    }

    /// The models of the provider shown, when there is more than its default one.
    fn model_picker(&mut self, ui: &mut Ui, lang: Lang, view: &View<'_>) {
        let Some(selected) = view.selected.filter(|_| view.models.len() > 1) else {
            return;
        };
        let name = |model: &Option<String>| match model.as_deref().or(view.default_model) {
            Some(name) => UiText::user(name),
            None => i18n::text(lang, &Msg::Assistant(AssistantMsg::DefaultModel)),
        };
        ComboBox::from_id_salt("assistant_model")
            .selected_text(name(&selected.model))
            .truncate()
            .show_ui(ui, |ui| {
                for model in view.models {
                    let chosen = *model == selected.model;
                    if ui.show_selectable(chosen, name(model)).clicked() && !chosen {
                        self.requests.choice = Some(Choice {
                            provider: selected.provider.clone(),
                            model: model.clone(),
                        });
                    }
                }
            });
    }

    fn draft(&mut self, ui: &mut Ui, lang: Lang, chat: &mut Chat, view: &View<'_>) {
        match chat.conversation.state() {
            State::Failed(failure) => {
                let color = ui.visuals().error_fg_color;
                let error = Msg::Assistant(AssistantMsg::Error(failure.clone()));
                ui.show_label(i18n::text(lang, &error).color(color));
            }
            State::Cancelled => {
                ui.show_label(i18n::text(lang, &Msg::Assistant(AssistantMsg::Cancelled)).weak());
            }
            State::Idle | State::Running(_) => {}
        }
        self.pasted(ui, chat, view.reads_images);
        self.attachments(ui, lang, chat, view);
        let running = chat.is_running();
        let refused = !view.reads_images && chat.conversation.holds_images();
        let draft = chat.conversation.draft();
        let mut question = draft
            .map(|draft| draft.question.clone())
            .unwrap_or_default();
        let sendable = view.selected.is_some()
            && !running
            && !refused
            && draft.map_or(!question.trim().is_empty(), |draft| {
                !draft.action.needs_question() || !draft.question.trim().is_empty()
            });
        let response = ui.add(
            TextEdit::multiline(&mut question)
                .id(Id::unique("assistant_question"))
                .hint_text(i18n::text(lang, &Msg::Assistant(AssistantMsg::Placeholder)))
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
        );
        if std::mem::take(&mut self.focus_question) {
            response.request_focus();
        }
        if response.changed() {
            self.notice = None;
            match chat.conversation.draft_mut() {
                Some(draft) => draft.question.clone_from(&question),
                None => {
                    let mut draft = Draft::new(Action::Ask, None);
                    draft.question.clone_from(&question);
                    chat.conversation.set_draft(Some(draft));
                }
            }
        }
        let entered = response.has_focus()
            && ui.input(|input| input.key_pressed(Key::Enter) && input.modifiers.is_none());
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if running {
                if ui
                    .show_button(i18n::text(lang, &Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked()
                {
                    self.requests.cancel = true;
                }
            } else {
                let clicked = ui
                    .add_enabled_ui(sendable, |ui| {
                        ui.show_button(i18n::text(lang, &Msg::Assistant(AssistantMsg::Send)))
                    })
                    .inner
                    .clicked();
                if sendable && (clicked || entered) {
                    self.requests.send = true;
                    self.notice = None;
                }
            }
            if view.reads_images && !running {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.show_label(
                        i18n::text(lang, &Msg::Assistant(AssistantMsg::ImageHint))
                            .weak()
                            .small(),
                    );
                });
            }
        });
    }

    /// The grip on the left edge of `rect`, dragged to resize the panel.
    fn grip(&mut self, ui: &mut Ui, rect: Rect) {
        let grip = Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.left() + GRIP_WIDTH, rect.bottom()),
        );
        let response = ui
            .interact(grip, Id::unique("assistant_grip"), Sense::drag())
            .on_hover_and_drag_cursor(CursorIcon::ResizeColumn);
        let stroke = if response.hovered() || response.dragged() {
            Stroke::new(2.0, ui.visuals().selection.stroke.color)
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        };
        ui.painter()
            .vline(rect.left() + stroke.width / 2.0, rect.y_range(), stroke);
        self.resizing = response.dragged();
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let width = (rect.right() - pointer.x).max(MIN_WIDTH);
            if width != self.width {
                self.width = width;
                self.requests.width = true;
            }
        }
        if response.drag_stopped() {
            self.requests.resized = true;
        }
    }
}

/// The messages of the conversation, then the answer being received.
fn conversation(
    ui: &mut Ui,
    lang: Lang,
    chat: &Chat,
    prompt: Prompt,
    requests: &mut Requests,
    thumbnails: &mut Thumbnails,
) {
    for (index, message) in chat.conversation.messages().iter().enumerate() {
        let author = match message.role {
            Role::User => Msg::Assistant(AssistantMsg::You),
            Role::Assistant => Msg::Assistant(AssistantMsg::Title),
        };
        ui.show_label(i18n::text(lang, &author).small().strong());
        let long = message.content.lines().count() > FOLDED_LINES;
        if message.role == Role::Assistant {
            ui.push_id(("assistant_answer", index), |ui| {
                rich::show(ui, lang, &message.content, prompt, requests);
            });
        } else if long {
            CollapsingHeader::new(i18n::text(lang, &Msg::Assistant(AssistantMsg::Sent)))
                .id_salt(("assistant_sent", index))
                .show(ui, |ui| ui.show_label(UiText::user(&message.content)));
        } else {
            ui.show_label(UiText::user(&message.content));
        }
        thumbnails.row(ui, &message.images);
        ui.add_space(8.0);
    }
    if chat.is_running() {
        ui.show_label(
            i18n::text(lang, &Msg::Assistant(AssistantMsg::Title))
                .small()
                .strong(),
        );
        if chat.conversation.answer().is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.show_label(i18n::text(lang, &Msg::Assistant(AssistantMsg::Waiting)).weak());
            });
        } else {
            ui.push_id("assistant_receiving", |ui| {
                rich::show(ui, lang, chat.conversation.answer(), prompt, requests);
            });
        }
    }
}

/// What the draft will send, under the conversation, when it is more than the text typed: the context, the
/// masked secrets and, after a change of provider, the history. Shown open before a
/// sending that leaves this computer.
fn preview(
    ui: &mut Ui,
    lang: Lang,
    chat: &mut Chat,
    view: &View<'_>,
    history: bool,
    thumbnails: &mut Thumbnails,
) {
    let Some(preview) = chat.conversation.preview() else {
        return;
    };
    let draft = chat.conversation.draft();
    let typed = draft.map_or("", |draft| draft.question.trim());
    let images = draft.map_or(&[][..], |draft| &draft.images);
    if !view.additions.is_empty() {
        let list = view
            .additions
            .iter()
            .map(|&addition| {
                i18n::text(lang, &Msg::Assistant(AssistantMsg::Addition(addition))).to_string()
            })
            .collect::<Vec<_>>()
            .join(", ");
        ui.show_label(
            i18n::text(lang, &Msg::Assistant(AssistantMsg::AlsoSends { list }))
                .weak()
                .small(),
        );
    }
    if preview.content == typed && !history && images.is_empty() {
        return;
    }
    let open = view.preview_always || view.locality != Some(Locality::Local);
    // Another choice, or another place for it, opens or folds it anew.
    CollapsingHeader::new(i18n::text(lang, &Msg::Assistant(AssistantMsg::WillSend)))
        .id_salt(("assistant_preview", view.selected, open))
        .default_open(open)
        .show(ui, |ui| {
            Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .inner_margin(Margin::same(8))
                .corner_radius(4)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("assistant_preview_scroll")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            if history {
                                ui.show_label(
                                    i18n::text(lang, &Msg::Assistant(AssistantMsg::History))
                                        .weak()
                                        .small(),
                                );
                                for message in chat.conversation.messages() {
                                    ui.add(Label::new(marked(ui, &message.content)));
                                    thumbnails.row(ui, &message.images);
                                    ui.separator();
                                }
                            }
                            ui.add(Label::new(marked(ui, &preview.content)));
                            thumbnails.row(ui, images);
                        });
                });
            let resent = history
                && chat
                    .conversation
                    .messages()
                    .iter()
                    .any(|message| !message.images.is_empty());
            if resent || !images.is_empty() {
                ui.show_label(
                    i18n::text(lang, &Msg::Assistant(AssistantMsg::ImagesNotMasked))
                        .weak()
                        .small(),
                );
            }
        });
    if preview.secrets.is_empty() {
        return;
    }
    let mut toggled = None;
    for &number in &preview.secrets {
        let restored = chat
            .conversation
            .draft()
            .is_some_and(|draft| draft.restored.contains(&number));
        let mut checked = restored;
        let label = i18n::text(lang, &Msg::Assistant(AssistantMsg::SendClear { number }));
        let mut response = ui.checkbox(&mut checked, label);
        if let Some(value) = preview.masker.value(number) {
            response = response.on_hover_text(UiText::user(value));
        }
        if response.changed() {
            toggled = Some(number);
        }
    }
    if let Some(number) = toggled
        && let Some(draft) = chat.conversation.draft_mut()
        && !draft.restored.remove(&number)
    {
        draft.restored.insert(number);
    }
    ui.show_label(
        i18n::text(lang, &Msg::Assistant(AssistantMsg::SecretsHint))
            .weak()
            .small(),
    );
}

/// `text` in a fixed font, its masked secrets highlighted.
fn marked(ui: &Ui, text: &str) -> LayoutJob {
    let plain = TextFormat::simple(
        TextStyle::Monospace.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    let mut secret = plain.clone();
    secret.background = ui.visuals().selection.bg_fill;
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let mut rest = text;
    while let Some(start) = rest.find("[secret ") {
        let Some(length) = rest[start..].find(']') else {
            break;
        };
        job.append(&rest[..start], 0.0, plain.clone());
        job.append(&rest[start..=start + length], 0.0, secret.clone());
        rest = &rest[start + length + 1..];
    }
    job.append(rest, 0.0, plain);
    job
}

/// The strip of tabs of the two panels sharing one area, in `rect`: the panel picked.
pub fn tabs(ui: &mut Ui, rect: Rect, lang: Lang, front: Side) -> Option<Side> {
    let mut picked = None;
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(10.0, 4.0)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                for (side, label) in [
                    (Side::Assistant, Msg::Assistant(AssistantMsg::Title)),
                    (Side::Help, Msg::Action(ActionMsg::ToggleHelp)),
                ] {
                    if ui
                        .show_selectable(side == front, i18n::text(lang, &label))
                        .clicked()
                        && side != front
                    {
                        picked = Some(side);
                    }
                }
            },
        );
    });
    picked
}
