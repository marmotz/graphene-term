//! The assistant: the conversation of a pane, with its messages, the draft of the next
//! request and the state of the running one. Pure: nothing is sent from here, and the
//! conversation is only kept in memory.

pub mod answer;
pub mod chat;
pub mod context;
pub mod image;
pub mod panel;
pub mod prompt;
pub mod provider;
pub mod secrets;
pub mod worker;

use std::collections::BTreeSet;

use crate::assistant::context::Context;
use crate::assistant::image::{Image, ImageError};
use crate::assistant::provider::Failure;
use crate::assistant::secrets::Masker;

/// What the user asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Explain,
    Fix,
    /// A command from a description.
    Suggest,
    /// A free question, also every follow-up.
    Ask,
}

impl Action {
    /// Whether the request says nothing without a typed text.
    pub fn needs_question(self) -> bool {
        matches!(self, Action::Suggest | Action::Ask)
    }
}

/// Identifier of a request of a conversation: events of an older one are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    /// For a user message, exactly what was sent: masked and cut.
    pub content: String,
    /// The images of a user message.
    pub images: Vec<Image>,
}

/// The next request, before it is sent.
#[derive(Clone)]
pub struct Draft {
    pub action: Action,
    /// The text typed by the user.
    pub question: String,
    /// `None` for a follow-up.
    pub context: Option<Context>,
    /// Numbers of the secrets sent in clear, for this request only.
    pub restored: BTreeSet<usize>,
    /// The images attached to the question: no secret is masked in them.
    pub images: Vec<Image>,
}

impl Draft {
    pub fn new(action: Action, context: Option<Context>) -> Self {
        Draft {
            action,
            question: String::new(),
            context,
            restored: BTreeSet::new(),
            images: Vec::new(),
        }
    }
}

/// What a draft would send.
pub struct Preview {
    pub content: String,
    /// Numbers of the secrets found, the restored ones included.
    pub secrets: BTreeSet<usize>,
    /// The numbering with these secrets, kept by the conversation once sent: a value
    /// typed halfway takes no number.
    pub masker: Masker,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Running(RequestId),
    Failed(Failure),
    Cancelled,
}

#[derive(Default)]
pub struct Conversation {
    messages: Vec<Message>,
    draft: Option<Draft>,
    state: State,
    /// Text received so far for the running request.
    answer: String,
    /// The draft of the running request, given back when nothing comes out of it.
    sent: Option<Draft>,
    masker: Masker,
    requests: u64,
}

impl Conversation {
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn answer(&self) -> &str {
        &self.answer
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    pub fn draft_mut(&mut self) -> Option<&mut Draft> {
        self.draft.as_mut()
    }

    pub fn set_draft(&mut self, draft: Option<Draft>) {
        self.draft = draft;
    }

    /// Takes `draft` in place of the current one, whose images it keeps.
    pub fn replace_draft(&mut self, mut draft: Draft) {
        if let Some(old) = self.draft.take() {
            draft.images = old.images;
        }
        self.draft = Some(draft);
    }

    /// Attaches `image` to the draft, a free question when there is none.
    pub fn attach(&mut self, image: Image) -> Result<(), ImageError> {
        let drafted = self.draft.as_ref().map_or(&[][..], |draft| &draft.images);
        let resent = self.messages.iter().flat_map(|message| &message.images);
        let (count, bytes) = resent.chain(drafted).fold((0, 0), |(count, bytes), image| {
            (count + 1, bytes + image.png().len())
        });
        if drafted.len() >= image::MAX_PER_QUESTION || count >= image::MAX_PER_REQUEST {
            return Err(ImageError::TooMany);
        }
        if bytes + image.png().len() > image::MAX_REQUEST_BYTES {
            return Err(ImageError::TooLarge);
        }
        self.draft
            .get_or_insert_with(|| Draft::new(Action::Ask, None))
            .images
            .push(image);
        Ok(())
    }

    /// Whether the next request would send an image, attached or resent.
    pub fn holds_images(&self) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| !draft.images.is_empty())
            || self
                .messages
                .iter()
                .any(|message| !message.images.is_empty())
    }

    /// Removes the images of the draft and of the earlier messages.
    pub fn remove_images(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.images.clear();
        }
        for message in &mut self.messages {
            message.images.clear();
        }
    }

    /// The exact content the draft would send, `None` without a draft.
    pub fn preview(&self) -> Option<Preview> {
        let draft = self.draft.as_ref()?;
        let mut masker = self.masker.clone();
        let mut secrets = BTreeSet::new();
        let context = draft.context.as_ref().map_or_else(String::new, |context| {
            context.render(&mut masker, &draft.restored, &mut secrets)
        });
        let question = masker.mask(&draft.question, &draft.restored);
        secrets.extend(question.found);
        Some(Preview {
            content: prompt::message(draft.action, &question.text, &context),
            secrets,
            masker,
        })
    }

    /// Adds the draft to the messages and starts a request. `None` while another one
    /// runs, without a draft, or when the draft lacks its text.
    pub fn send(&mut self) -> Option<RequestId> {
        if matches!(self.state, State::Running(_)) {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.action.needs_question() && draft.question.trim().is_empty() {
            return None;
        }
        let preview = self.preview()?;
        let content = preview.content;
        self.masker = preview.masker;
        let images = draft.images.clone();
        self.sent = self.draft.take();
        self.messages.push(Message {
            role: Role::User,
            content,
            images,
        });
        self.requests += 1;
        let id = RequestId(self.requests);
        self.state = State::Running(id);
        Some(id)
    }

    /// Adds text received for request `id`.
    pub fn receive(&mut self, id: RequestId, text: &str) {
        if self.state == State::Running(id) {
            self.answer.push_str(text);
        }
    }

    /// Request `id` ended well.
    pub fn finish(&mut self, id: RequestId) {
        if self.state == State::Running(id) {
            self.end(State::Idle);
        }
    }

    /// Request `id` failed with `error`.
    pub fn fail(&mut self, id: RequestId, failure: Failure) {
        if self.state == State::Running(id) {
            self.end(State::Failed(failure));
        }
    }

    /// Stops the running request, if any.
    pub fn cancel(&mut self) {
        if matches!(self.state, State::Running(_)) {
            self.end(State::Cancelled);
        }
    }

    /// Keeps the answer. Without one, the question is withdrawn and its draft given
    /// back, unless another one was started meanwhile.
    fn end(&mut self, state: State) {
        let answer = std::mem::take(&mut self.answer);
        let sent = self.sent.take();
        if answer.is_empty() && state != State::Idle {
            self.messages.pop();
            if self.draft.is_none() {
                self.draft = sent;
            }
        } else {
            self.messages.push(Message {
                role: Role::Assistant,
                content: answer,
                images: Vec::new(),
            });
        }
        self.state = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::image::tests::image;

    fn asking(question: &str) -> Conversation {
        let mut conversation = Conversation::default();
        let mut draft = Draft::new(Action::Ask, None);
        draft.question = question.to_owned();
        conversation.set_draft(Some(draft));
        conversation
    }

    fn contents(conversation: &Conversation) -> Vec<(Role, &str)> {
        conversation
            .messages()
            .iter()
            .map(|message| (message.role, message.content.as_str()))
            .collect()
    }

    #[test]
    fn an_answer_is_received_then_kept() {
        let mut conversation = asking("why?");
        let id = conversation.send().expect("sent");
        assert_eq!(conversation.state(), &State::Running(id));
        assert!(conversation.draft().is_none());
        conversation.receive(id, "be");
        conversation.receive(id, "cause");
        assert_eq!(conversation.answer(), "because");
        conversation.finish(id);
        assert_eq!(conversation.state(), &State::Idle);
        assert_eq!(conversation.answer(), "");
        assert_eq!(
            contents(&conversation),
            [(Role::User, "why?"), (Role::Assistant, "because")]
        );
    }

    #[test]
    fn nothing_is_sent_without_draft_or_text_or_while_running() {
        assert!(Conversation::default().send().is_none());
        assert!(asking("  ").send().is_none());
        let mut conversation = asking("a");
        let id = conversation.send().expect("sent");
        conversation.set_draft(Some(Draft::new(Action::Explain, None)));
        assert!(conversation.send().is_none());
        conversation.finish(id);
        assert!(conversation.send().is_some());
    }

    #[test]
    fn a_failure_without_answer_gives_the_draft_back() {
        let mut conversation = asking("why?");
        let id = conversation.send().expect("sent");
        conversation.fail(id, Failure::Interrupted);
        assert_eq!(conversation.state(), &State::Failed(Failure::Interrupted));
        assert!(conversation.messages().is_empty());
        assert_eq!(
            conversation.draft().map(|d| d.question.as_str()),
            Some("why?")
        );
        assert!(conversation.send().is_some());
    }

    #[test]
    fn a_cancelled_answer_keeps_what_came_and_ignores_the_rest() {
        let mut conversation = asking("why?");
        let id = conversation.send().expect("sent");
        conversation.receive(id, "be");
        conversation.cancel();
        conversation.receive(id, "cause");
        conversation.finish(id);
        conversation.fail(id, Failure::Refused);
        assert_eq!(conversation.state(), &State::Cancelled);
        assert_eq!(
            contents(&conversation),
            [(Role::User, "why?"), (Role::Assistant, "be")]
        );
    }

    #[test]
    fn events_of_an_older_request_are_ignored() {
        let mut conversation = asking("a");
        let old = conversation.send().expect("sent");
        conversation.cancel();
        let new = conversation.send().expect("sent again");
        assert_ne!(old, new);
        conversation.receive(old, "stale");
        conversation.finish(old);
        assert_eq!(conversation.answer(), "");
        assert_eq!(conversation.state(), &State::Running(new));
    }

    #[test]
    fn the_preview_is_what_gets_sent_and_secrets_can_be_restored() {
        let mut conversation = asking("is TOKEN=abcdef valid?");
        let preview = conversation.preview().expect("a draft");
        assert_eq!(preview.content, "is TOKEN=[secret 1] valid?");
        assert_eq!(preview.secrets, BTreeSet::from([1]));
        assert_eq!(preview.masker.value(1), Some("abcdef"));
        if let Some(draft) = conversation.draft_mut() {
            draft.restored.insert(1);
        }
        conversation.send().expect("sent");
        assert_eq!(
            contents(&conversation),
            [(Role::User, "is TOKEN=abcdef valid?")]
        );
    }

    #[test]
    fn a_context_is_masked_with_the_question() {
        let mut conversation = Conversation::default();
        let context = Context::selection("PASSWORD=hunter22".into(), None, None);
        let mut draft = Draft::new(Action::Explain, Some(context));
        draft.question = "is hunter22 weak?".into();
        conversation.set_draft(Some(draft));
        let preview = conversation.preview().expect("a draft");
        assert!(!preview.content.contains("hunter22"), "{}", preview.content);
        assert!(preview.content.contains("is [secret 1] weak?"));
    }

    #[test]
    fn images_follow_the_question_and_come_back_with_the_draft() {
        let mut conversation = Conversation::default();
        assert!(!conversation.holds_images());
        conversation.attach(image()).expect("attached");
        conversation.replace_draft(Draft::new(Action::Explain, None));
        let draft = conversation.draft().expect("a draft");
        assert_eq!((draft.action, draft.images.len()), (Action::Explain, 1));
        let id = conversation.send().expect("sent");
        conversation.fail(id, Failure::Refused);
        assert_eq!(conversation.draft().map(|d| d.images.len()), Some(1));
        let id = conversation.send().expect("sent");
        conversation.receive(id, "seen");
        conversation.finish(id);
        assert_eq!(conversation.messages()[0].images.len(), 1);
        assert!(conversation.holds_images(), "resent with the next question");
        conversation.remove_images();
        assert!(!conversation.holds_images());
    }

    #[test]
    fn a_question_and_a_request_take_a_limited_number_of_images() {
        let mut conversation = Conversation::default();
        let mut attached = 0;
        while attached < image::MAX_PER_REQUEST {
            for _ in 0..image::MAX_PER_QUESTION {
                conversation.attach(image()).expect("attached");
                attached += 1;
            }
            assert_eq!(conversation.attach(image()), Err(ImageError::TooMany));
            if let Some(draft) = conversation.draft_mut() {
                draft.question = "what?".into();
            }
            let id = conversation.send().expect("sent");
            conversation.receive(id, "that");
            conversation.finish(id);
        }
        assert_eq!(conversation.attach(image()), Err(ImageError::TooMany));
    }
}
