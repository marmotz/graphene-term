//! The assistant of a pane: its conversation, the provider picked for it and the
//! running request. It lives in the pane, so it follows a pane moved to another tab and
//! is lost with it, the request cancelled.

use uuid::Uuid;

use crate::assistant::provider::{Cancel, Event, Failure};
use crate::assistant::{Conversation, Message, RequestId, State};

/// Who a question is asked to: a provider, and one of its models.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Choice {
    pub provider: String,
    /// `None` for the default model of the provider.
    pub model: Option<String>,
}

impl Choice {
    /// The default model of `provider`.
    pub fn of(provider: &str) -> Self {
        Self {
            provider: provider.to_owned(),
            model: None,
        }
    }
}

/// What a sending needs from the chat.
pub struct Sending {
    pub id: RequestId,
    pub cancel: Cancel,
    /// The conversation, ending with the question.
    pub messages: Vec<Message>,
    /// The identifier of the conversation, what `{session_id}` of a header stands for.
    pub session: Uuid,
}

#[derive(Default)]
pub struct Chat {
    pub conversation: Conversation,
    /// The provider and model picked in the panel, `None` for the default ones.
    pub picked: Option<Choice>,
    cancel: Option<Cancel>,
    /// Created by the first request, then kept whatever the provider.
    session: Option<Uuid>,
    /// Who the history was last sent to.
    sent_to: Option<Choice>,
    /// Send the draft as soon as its provider is known to be local.
    pub pending: bool,
}

impl Chat {
    /// Whether a sending to `to` must show the history with the draft: another
    /// provider or model received it, and may have been a local one, without a preview.
    pub fn shows_history(&self, to: &Choice) -> bool {
        !self.conversation.messages().is_empty()
            && self.sent_to.as_ref().is_some_and(|sent| sent != to)
    }

    pub fn is_running(&self) -> bool {
        matches!(self.conversation.state(), State::Running(_))
    }

    /// Starts the request of the draft, for `to`. `None` when there is nothing to send
    /// or a request runs.
    pub fn start(&mut self, to: &Choice) -> Option<Sending> {
        let id = self.conversation.send()?;
        let cancel = Cancel::default();
        self.cancel = Some(cancel.clone());
        self.sent_to = Some(to.clone());
        self.pending = false;
        Some(Sending {
            id,
            cancel,
            messages: self.conversation.messages().to_vec(),
            session: *self.session.get_or_insert_with(Uuid::now_v7),
        })
    }

    /// Takes an event of the request `id`; one of an older request is ignored.
    pub fn receive(&mut self, id: RequestId, event: Event) {
        match event {
            Event::Text(text) => self.conversation.receive(id, &text),
            Event::Done => self.conversation.finish(id),
            Event::Failed(failure) => self.fail(id, failure),
        }
    }

    pub fn fail(&mut self, id: RequestId, failure: Failure) {
        self.conversation.fail(id, failure);
    }

    /// Stops the running request, if any.
    pub fn cancel(&mut self) {
        self.pending = false;
        if let Some(cancel) = self.cancel.take() {
            cancel.cancel();
        }
        self.conversation.cancel();
    }
}

/// Closing the pane or the window cancels its request.
impl Drop for Chat {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests;
