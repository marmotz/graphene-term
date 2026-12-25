//! The assistant: the conversation of a pane, with its messages, the draft of the next
//! request and the state of the running one. Pure: nothing is sent from here, and the
//! conversation is only kept in memory.

pub mod context;
pub mod prompt;
pub mod provider;
pub mod secrets;
pub mod worker;

use std::collections::BTreeSet;

use crate::assistant::context::Context;
use crate::assistant::provider::Failure;
use crate::assistant::secrets::Masker;

/// What the user asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the assistant panel (#349)")
)]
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
    fn needs_question(self) -> bool {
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
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the assistant panel (#349)")
)]
impl Draft {
    pub fn new(action: Action, context: Option<Context>) -> Self {
        Draft {
            action,
            question: String::new(),
            context,
            restored: BTreeSet::new(),
        }
    }
}

/// What a draft would send.
pub struct Preview {
    pub content: String,
    /// Numbers of the secrets found, the restored ones included.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the assistant panel (#349)")
    )]
    pub secrets: BTreeSet<usize>,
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the assistant panel (#349)")
)]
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

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the assistant panel (#349)")
)]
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

    pub fn secrets(&self) -> &Masker {
        &self.masker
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

    /// The exact content the draft would send, `None` without a draft.
    pub fn preview(&mut self) -> Option<Preview> {
        let draft = self.draft.as_ref()?;
        let mut secrets = BTreeSet::new();
        let context = draft.context.as_ref().map_or_else(String::new, |context| {
            context.render(&mut self.masker, &draft.restored, &mut secrets)
        });
        let question = self.masker.mask(&draft.question, &draft.restored);
        secrets.extend(question.found);
        Some(Preview {
            content: prompt::message(draft.action, &question.text, &context),
            secrets,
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
        let content = self.preview()?.content;
        self.sent = self.draft.take();
        self.messages.push(Message {
            role: Role::User,
            content,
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
            });
        }
        self.state = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(conversation.secrets().value(1), Some("abcdef"));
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
}
