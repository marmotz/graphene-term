//! What the window knows of a tmux session in control mode, from the events of its
//! gateway (pure): the commands to send next, and what the card of the control pane
//! shows.

use super::command::{self, MIN_VERSION, Version};
use super::{Notification, Request, TmuxEvent};

/// Lists what [`ControlSession`] shows: the name comes last, it may hold spaces.
const SUMMARY: &str = "display-message -p '#{session_windows} #{host} #{session_name}'";

const DETACH: &str = "detach-client";

/// The session of a control pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ControlSession {
    /// `None` until tmux answers.
    pub summary: Option<Summary>,
    /// tmux was asked to detach and did not leave yet.
    pub detaching: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub name: String,
    pub host: String,
    pub windows: usize,
}

/// What an event asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Send(&'static str, Request),
    /// tmux is older than [`MIN_VERSION`]: its version, `None` when it is unreadable.
    TooOld(Option<String>),
}

impl ControlSession {
    /// The first command of a session.
    pub const FIRST: Step = Step::Send(command::VERSION, Request::Version);

    pub fn apply(&mut self, event: &TmuxEvent) -> Vec<Step> {
        match event {
            TmuxEvent::Reply {
                request: Request::Version,
                result,
            } => {
                let text = result
                    .as_ref()
                    .ok()
                    .and_then(|lines| lines.first())
                    .map(String::as_str);
                let version = text.and_then(Version::parse);
                if version.is_some_and(|version| version >= MIN_VERSION) {
                    return vec![Step::Send(SUMMARY, Request::Summary)];
                }
                let shown = text.filter(|_| version.is_some()).map(str::to_owned);
                let mut steps = vec![Step::TooOld(shown)];
                steps.extend(self.detach());
                steps
            }
            TmuxEvent::Reply {
                request: Request::Summary,
                result: Ok(lines),
            } => {
                if let Some(summary) = lines.first().and_then(|line| Summary::parse(line)) {
                    self.summary = Some(summary);
                }
                Vec::new()
            }
            TmuxEvent::Reply {
                request: Request::Detach,
                result: Err(_),
            } => {
                self.detaching = false;
                Vec::new()
            }
            // tmux may say that a window of the session is unlinked once it is closed.
            TmuxEvent::Notification(
                Notification::WindowAdd(_)
                | Notification::WindowClose(_)
                | Notification::UnlinkedWindowClose(_)
                | Notification::SessionChanged { .. }
                | Notification::SessionRenamed,
            ) if self.summary.is_some() => vec![Step::Send(SUMMARY, Request::Summary)],
            _ => Vec::new(),
        }
    }

    /// Asks tmux to leave the session, once.
    pub fn detach(&mut self) -> Option<Step> {
        if self.detaching {
            return None;
        }
        self.detaching = true;
        Some(Step::Send(DETACH, Request::Detach))
    }
}

impl Summary {
    fn parse(line: &str) -> Option<Self> {
        let mut words = line.splitn(3, ' ');
        Some(Self {
            windows: words.next()?.parse().ok()?,
            host: words.next()?.to_owned(),
            name: words.next()?.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASK: Step = Step::Send(SUMMARY, Request::Summary);
    const LEAVE: Step = Step::Send(DETACH, Request::Detach);

    fn reply(request: Request, line: &str) -> TmuxEvent {
        TmuxEvent::Reply {
            request,
            result: Ok(vec![line.to_owned()]),
        }
    }

    #[test]
    fn a_supported_version_asks_for_the_summary() {
        let mut session = ControlSession::default();
        assert_eq!(session.apply(&reply(Request::Version, "3.2a")), [ASK]);
        assert!(
            session
                .apply(&reply(Request::Summary, "3 prod.example my own work"))
                .is_empty()
        );
        assert_eq!(
            session.summary,
            Some(Summary {
                name: "my own work".into(),
                host: "prod.example".into(),
                windows: 3,
            })
        );
        for change in [
            Notification::WindowAdd(1),
            Notification::UnlinkedWindowClose(1),
            Notification::SessionRenamed,
        ] {
            assert_eq!(session.apply(&TmuxEvent::Notification(change)), [ASK]);
        }
        let other = Notification::WindowPaneChanged { window: 1, pane: 1 };
        assert!(session.apply(&TmuxEvent::Notification(other)).is_empty());
    }

    #[test]
    fn nothing_is_asked_before_the_version_is_known() {
        let added = TmuxEvent::Notification(Notification::WindowAdd(1));
        assert!(ControlSession::default().apply(&added).is_empty());
    }

    #[test]
    fn an_old_or_unreadable_version_is_left() {
        let old = |event| {
            let mut session = ControlSession::default();
            let steps = session.apply(&event);
            assert!(session.detaching);
            steps
        };
        assert_eq!(
            old(reply(Request::Version, "3.1c")),
            [Step::TooOld(Some("3.1c".into())), LEAVE]
        );
        assert_eq!(
            old(reply(Request::Version, "what")),
            [Step::TooOld(None), LEAVE]
        );
        let refused = TmuxEvent::Reply {
            request: Request::Version,
            result: Err(vec!["unknown command".into()]),
        };
        assert_eq!(old(refused), [Step::TooOld(None), LEAVE]);
    }

    #[test]
    fn detaches_once_and_again_after_a_failure() {
        let mut session = ControlSession::default();
        assert_eq!(session.detach(), Some(LEAVE));
        assert_eq!(session.detach(), None);
        session.apply(&TmuxEvent::Reply {
            request: Request::Detach,
            result: Err(Vec::new()),
        });
        assert_eq!(session.detach(), Some(LEAVE));
    }

    #[test]
    fn an_unreadable_summary_keeps_the_last_one() {
        let mut session = ControlSession::default();
        session.apply(&reply(Request::Summary, "1 host a"));
        let before = session.clone();
        session.apply(&reply(Request::Summary, "nonsense"));
        assert_eq!(session, before);
    }
}
