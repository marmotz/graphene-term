use egui::{Pos2, RawInput, Shape, pos2, vec2};

use super::*;
use crate::assistant::context::Context;
use crate::assistant::image::tests::image;
use crate::assistant::provider::{Event, Failure};

/// Every text of a frame of `panel` showing `chat`.
fn drawn(panel: &mut AssistantPanel, chat: Option<&mut Chat>, view: Seen) -> Vec<String> {
    fn collect(shapes: &[Shape], found: &mut Vec<String>) {
        for shape in shapes {
            match shape {
                Shape::Text(text) => found.push(text.galley.text().to_owned()),
                Shape::Vec(inner) => collect(inner, found),
                _ => {}
            }
        }
    }
    let ctx = egui::Context::default();
    let size = vec2(1000.0, 900.0);
    let rect = Rect::from_min_max(pos2(600.0, 20.0), pos2(1000.0, 880.0));
    let providers: Vec<String> = view.providers.iter().map(|&name| name.to_owned()).collect();
    let selected = providers.first().map(|name| Choice {
        provider: name.clone(),
        model: view.model.map(str::to_owned),
    });
    let models: Vec<Option<String>> = view
        .models
        .iter()
        .map(|model| model.map(str::to_owned))
        .collect();
    let mut chat = chat;
    let mut shapes = Vec::new();
    // Several frames: the panels take their height from the previous one.
    for _ in 0..6 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let view = View {
                chat: chat.as_deref_mut(),
                providers: &providers,
                selected: selected.as_ref(),
                models: &models,
                default_model: view.default_model,
                locality: view.locality,
                preview_always: false,
                additions: view.additions,
                prompt: view.prompt,
                reads_images: view.reads_images,
            };
            panel.show(ui, rect, Lang::EnUs, view);
        });
        output.textures_delta.clear();
        shapes = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
    }
    let mut found = Vec::new();
    collect(&shapes, &mut found);
    found
}

#[derive(Clone, Copy)]
struct Seen {
    providers: &'static [&'static str],
    locality: Option<Locality>,
    additions: &'static [Addition],
    prompt: Prompt,
    models: &'static [Option<&'static str>],
    model: Option<&'static str>,
    default_model: Option<&'static str>,
    reads_images: bool,
}

const REMOTE: Seen = Seen {
    providers: &["work"],
    locality: Some(Locality::Remote),
    additions: &[],
    prompt: Prompt {
        editing: true,
        bracketed: false,
        runnable: true,
    },
    models: &[None],
    model: None,
    default_model: None,
    reads_images: false,
};

fn has(texts: &[String], part: &str) -> bool {
    texts.iter().any(|text| text.contains(part))
}

fn explaining(selection: &str) -> Chat {
    let mut chat = Chat::default();
    let context = Context::selection(selection.to_owned(), None, None);
    chat.conversation
        .set_draft(Some(Draft::new(Action::Explain, Some(context))));
    chat
}

#[test]
fn a_remote_draft_shows_what_will_be_sent_with_its_secrets_masked() {
    let mut chat = explaining("PASSWORD=hunter22");
    let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), REMOTE);
    for part in [
        "work",
        "remote",
        "Content to be sent",
        "PASSWORD=[secret 1]",
        "Send [secret 1] in clear",
        "Detection does not find every secret.",
        "Send",
    ] {
        assert!(has(&texts, part), "{part} not in {texts:?}");
    }
    assert!(!has(&texts, "hunter22"), "{texts:?}");
    assert!(chat.conversation.messages().is_empty(), "nothing was sent");
}

#[test]
fn a_local_draft_folds_the_content_and_a_command_lists_what_it_adds() {
    let mut chat = explaining("ls");
    let local = Seen {
        locality: Some(Locality::Local),
        ..REMOTE
    };
    let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), local);
    assert!(has(&texts, "local") && has(&texts, "Content to be sent"));
    assert!(!has(&texts, "Selection"), "{texts:?}");

    let command = Seen {
        additions: &[Addition::AccountEmail, Addition::Date],
        ..REMOTE
    };
    let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), command);
    assert!(has(
        &texts,
        "The command also sends: your account email, the date."
    ));
}

#[test]
fn a_conversation_shows_its_messages_the_waiting_and_the_failure() {
    let mut chat = Chat::default();
    let mut draft = Draft::new(Action::Ask, None);
    draft.question = "why?".into();
    chat.conversation.set_draft(Some(draft));
    let sending = chat.start(&Choice::of("work")).expect("sent");
    let mut panel = AssistantPanel::default();
    let texts = drawn(&mut panel, Some(&mut chat), REMOTE);
    for part in ["You", "why?", "Waiting for the answer", "Cancel"] {
        assert!(has(&texts, part), "{part} not in {texts:?}");
    }
    chat.receive(sending.id, Event::Text("because".into()));
    assert!(has(&drawn(&mut panel, Some(&mut chat), REMOTE), "because"));
    chat.receive(sending.id, Event::Failed(Failure::Refused));
    let texts = drawn(&mut panel, Some(&mut chat), REMOTE);
    assert!(has(&texts, "The model declined to answer."), "{texts:?}");
}

#[test]
fn without_provider_the_panel_says_where_to_add_one() {
    let none = Seen {
        providers: &[],
        locality: None,
        additions: &[],
        ..REMOTE
    };
    let texts = drawn(
        &mut AssistantPanel::default(),
        Some(&mut Chat::default()),
        none,
    );
    assert!(has(&texts, "in the settings"), "{texts:?}");
}

#[test]
fn opening_takes_the_keyboard_and_closing_gives_it_back() {
    let mut panel = AssistantPanel::default();
    assert_eq!((panel.is_open(), panel.width()), (false, DEFAULT_WIDTH));
    panel.open();
    assert!(panel.is_open() && panel.focused);
    panel.close();
    assert!(!panel.is_open() && !panel.focused);
}

#[test]
fn the_tabs_name_both_panels() {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 34.0));
        assert_eq!(tabs(ui, rect, Lang::EnUs, Side::Help), None);
    });
    output.textures_delta.clear();
    let texts: Vec<String> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(has(&texts, "Assistant") && has(&texts, "Help"), "{texts:?}");
}

/// A chat with `answer` received whole.
fn answered(answer: &str) -> Chat {
    let mut chat = Chat::default();
    let mut draft = Draft::new(Action::Ask, None);
    draft.question = "how?".into();
    chat.conversation.set_draft(Some(draft));
    let sending = chat.start(&Choice::of("work")).expect("sent");
    chat.receive(sending.id, Event::Text(answer.into()));
    chat.receive(sending.id, Event::Done);
    chat
}

#[test]
fn an_answer_is_drawn_from_its_markdown_with_the_buttons_of_its_command() {
    let mut chat =
        answered("Use **this** [doc](https://example.com):\n\n- one\n\n```sh\nls -la\n```\n");
    let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), REMOTE);
    for part in [
        "Use this doc:",
        "https://example.com",
        "one",
        "ls -la",
        "Execute",
        "Insert",
        "Copy",
    ] {
        assert!(has(&texts, part), "{part} not in {texts:?}");
    }
    assert!(!has(&texts, "```") && !has(&texts, "**"), "{texts:?}");
}

#[test]
fn a_block_that_is_no_command_can_only_be_copied() {
    for answer in ["```rust\nfn main() {}\n```", "```sh\nrm -rf /tmp/x"] {
        let mut chat = answered(answer);
        let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), REMOTE);
        assert!(has(&texts, "Copy"), "{texts:?}");
        assert!(
            !has(&texts, "Insert") && !has(&texts, "Execute"),
            "{texts:?}"
        );
    }
}

#[test]
fn the_models_are_offered_beside_the_provider_when_there_is_a_choice() {
    let mut panel = AssistantPanel::default();
    // Only the default model: nothing to choose.
    let one = Seen {
        default_model: Some("small"),
        ..REMOTE
    };
    assert!(!has(&drawn(&mut panel, None, one), "small"));
    let two = Seen {
        models: &[None, Some("big")],
        ..one
    };
    assert!(has(&drawn(&mut panel, None, two), "small"));
    let picked = Seen {
        model: Some("big"),
        ..two
    };
    assert!(has(&drawn(&mut panel, None, picked), "big"));
    // A command without a model of its own.
    let command = Seen {
        default_model: None,
        ..two
    };
    assert!(has(&drawn(&mut panel, None, command), "Default model"));
}

const SEEING: Seen = Seen {
    reads_images: true,
    ..REMOTE
};

/// Number of textured images among the shapes of a frame of `chat`.
fn pictures(panel: &mut AssistantPanel, chat: &mut Chat, events: Vec<egui::Event>) -> usize {
    let ctx = egui::Context::default();
    let size = vec2(1000.0, 900.0);
    let rect = Rect::from_min_max(pos2(600.0, 20.0), pos2(1000.0, 880.0));
    let providers = ["work".to_owned()];
    let selected = Choice::of("work");
    let mut count = 0;
    let mut events = Some(events);
    for _ in 0..6 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events: events.take().unwrap_or_default(),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let view = View {
                chat: Some(&mut *chat),
                providers: &providers,
                selected: Some(&selected),
                models: &[None],
                default_model: None,
                locality: Some(Locality::Remote),
                preview_always: false,
                additions: &[],
                prompt: REMOTE.prompt,
                reads_images: true,
            };
            panel.show(ui, rect, Lang::EnUs, view);
        });
        output.textures_delta.clear();
        count = output
            .shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                Shape::Rect(shape) => shape.brush.is_some(),
                Shape::Mesh(mesh) => mesh.texture_id != egui::TextureId::default(),
                _ => false,
            })
            .count();
    }
    count
}

#[test]
fn a_pasted_image_is_shown_in_the_draft_and_in_what_will_be_sent() {
    let mut chat = Chat::default();
    let mut panel = AssistantPanel::default();
    let pasted = || {
        let color = egui::ColorImage::filled([8, 8], egui::Color32::RED);
        vec![egui::Event::PasteImage(std::sync::Arc::new(color))]
    };
    // Without the keyboard, the paste is not for the panel.
    assert_eq!(pictures(&mut panel, &mut chat, pasted()), 0);
    assert!(!chat.conversation.holds_images());
    panel.focused = true;
    // Once in the draft, once in the preview.
    assert_eq!(pictures(&mut panel, &mut chat, pasted()), 2);
    let texts = drawn(&mut panel, Some(&mut chat), SEEING);
    for part in [
        "Content to be sent",
        "Secrets in images are not masked",
        "\u{d7}",
    ] {
        assert!(has(&texts, part), "{part} not in {texts:?}");
    }
}

#[test]
fn a_model_without_images_refuses_them_and_offers_to_remove_them() {
    let mut chat = explaining("ls");
    let mut panel = AssistantPanel::default();
    panel.attach(&mut chat, Ok(image()), false);
    assert!(!chat.conversation.holds_images());
    let texts = drawn(&mut panel, Some(&mut chat), REMOTE);
    assert!(has(&texts, "does not accept images"), "{texts:?}");
    assert!(!has(&texts, "Remove the images"), "{texts:?}");

    // Attached to another model, then kept in the history.
    panel.attach(&mut chat, Ok(image()), true);
    let sending = chat.start(&Choice::of("work")).expect("sent");
    chat.receive(sending.id, Event::Text("a cat".into()));
    chat.receive(sending.id, Event::Done);
    let texts = drawn(&mut panel, Some(&mut chat), REMOTE);
    for part in ["does not accept images", "Remove the images"] {
        assert!(has(&texts, part), "{part} not in {texts:?}");
    }
    let texts = drawn(&mut panel, Some(&mut chat), SEEING);
    assert!(!has(&texts, "does not accept images"), "{texts:?}");
    assert!(has(&texts, "Paste an image to attach it"), "{texts:?}");
}

#[test]
fn the_history_shown_to_another_provider_holds_its_images() {
    let mut chat = Chat::default();
    let mut panel = AssistantPanel::default();
    panel.attach(&mut chat, Ok(image()), true);
    if let Some(draft) = chat.conversation.draft_mut() {
        draft.question = "what?".into();
    }
    let sending = chat.start(&Choice::of("other")).expect("sent");
    chat.receive(sending.id, Event::Text("a cat".into()));
    chat.receive(sending.id, Event::Done);
    let mut draft = Draft::new(Action::Ask, None);
    draft.question = "sure?".into();
    chat.conversation.set_draft(Some(draft));
    // Under its message, and again in the history to be sent.
    assert_eq!(pictures(&mut panel, &mut chat, Vec::new()), 2);
    let texts = drawn(&mut panel, Some(&mut chat), SEEING);
    assert!(has(&texts, "Secrets in images are not masked"), "{texts:?}");
}

/// Where the text holding `part` is drawn in the panel showing `chat`.
fn placed(chat: &mut Chat, part: &str) -> Rect {
    ask(chat, part, false).0
}

/// What clicking the button `label` of the answer of `chat` asks for, at a shell ready
/// to run it.
fn clicked(chat: &mut Chat, label: &str) -> Requests {
    ask(chat, label, true).1
}

/// Where the text holding `part` is, and what the panel asks once it is clicked.
fn ask(chat: &mut Chat, part: &str, click: bool) -> (Rect, Requests) {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_max(pos2(600.0, 20.0), pos2(1000.0, 880.0));
    let providers = ["work".to_owned()];
    let selected = Choice::of("work");
    let mut panel = AssistantPanel::default();
    let mut frame = |events: Vec<egui::Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
            events,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let view = View {
                chat: Some(&mut *chat),
                providers: &providers,
                selected: Some(&selected),
                models: &[None],
                default_model: None,
                locality: Some(Locality::Remote),
                preview_always: false,
                additions: &[],
                prompt: REMOTE.prompt,
                reads_images: false,
            };
            panel.show(ui, rect, Lang::EnUs, view);
        });
        output.textures_delta.clear();
        let at = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text().contains(part) => {
                    Some(text.galley.rect.translate(text.pos.to_vec2()))
                }
                _ => None,
            });
        (at, panel.take_requests())
    };
    for _ in 0..5 {
        frame(Vec::new());
    }
    let found = frame(Vec::new()).0.expect("drawn");
    if !click {
        return (found, Requests::default());
    }
    let pos = found.center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(vec![egui::Event::PointerMoved(pos), button(true)]);
    (found, frame(vec![button(false)]).1)
}

#[test]
fn a_command_with_hidden_characters_is_shown_revealed_and_can_only_be_copied() {
    const REASON: &str = "hidden characters";
    let mut chat = answered("```sh\necho \u{202E}olleh\n```\n");
    let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), REMOTE);
    assert!(has(&texts, "echo <U+202E>olleh"), "{texts:?}");
    assert!(has(&texts, REASON), "{texts:?}");
    assert!(!has(&texts, "\u{202E}"), "{texts:?}");
    // The reason is under the block and its buttons, wrapped within the panel.
    let reason = placed(&mut chat, REASON);
    assert!(reason.top() >= placed(&mut chat, "Copy").bottom());
    assert!(reason.left() >= 600.0 && reason.right() <= 1000.0);

    assert_eq!(clicked(&mut chat, "Insert").insert, None);
    assert_eq!(clicked(&mut chat, "Execute").run, None);
    assert_eq!(
        clicked(&mut chat, "Copy").copy.as_deref(),
        Some("echo <U+202E>olleh")
    );

    // A command without any keeps its buttons, and no reason is written.
    let mut chat = answered("```sh\nls\n```\n");
    let texts = drawn(&mut AssistantPanel::default(), Some(&mut chat), REMOTE);
    assert!(!has(&texts, REASON), "{texts:?}");
    assert_eq!(clicked(&mut chat, "Insert").insert.as_deref(), Some("ls"));
    assert_eq!(clicked(&mut chat, "Execute").run.as_deref(), Some("ls"));
}

#[test]
fn a_block_that_is_no_command_is_copied_as_it_is() {
    let mut chat = answered("```text\na\u{200B}b\n```\n");
    assert_eq!(
        clicked(&mut chat, "Copy").copy.as_deref(),
        Some("a\u{200B}b")
    );
}
