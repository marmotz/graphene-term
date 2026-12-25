//! What the window knows of a tmux session in control mode, from the events of its
//! gateway (pure): the commands to send next, and what the card of the control pane
//! shows.

use std::borrow::Cow;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::terminal::PaneId;
use crate::terminal::layout::CellSize;
use crate::workspace::tmux::client_size;
use crate::workspace::tree::Geometry;

use super::command::{self, MIN_VERSION, Version, Window};
use super::{Notification, Request, TmuxEvent};

/// Lists what [`ControlSession`] shows: the name comes last, it may hold spaces.
const SUMMARY: &str = "display-message -p '#{session_windows} #{host} #{session_name}'";

/// Subscriptions to the current command and directory of the panes, by name and format.
const COMMAND: (&str, &str) = ("graphene-command", "#{pane_current_command}");
const DIRECTORY: (&str, &str) = ("graphene-dir", "#{pane_current_path}");

/// How long the size of the window has to stay the same before tmux is told: every program
/// of the session redraws then.
const SIZE_CALM: Duration = Duration::from_millis(100);

/// How late the output of a pane may be, in seconds, before tmux stops sending it: the window
/// then catches up with a capture instead of reading everything.
const PAUSE_AFTER: u32 = 10;

/// The session of a control pane.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlSession {
    /// `None` until tmux answers.
    pub summary: Option<Summary>,
    /// tmux was asked to detach and did not leave yet.
    pub detaching: bool,
    /// The windows were listed: they have their tabs.
    pub attached: bool,
    /// The room there is for the windows.
    pub size: ClientSize,
    /// The panes showing those of tmux, by the number of the latter.
    pub panes: HashMap<u32, PaneId>,
    /// The active pane of each window, as tmux told it or was asked for.
    pub selected: HashMap<u32, u32>,
    /// The window to show once it has its tab.
    pub awaited: Option<u32>,
    /// Font size of its panes, in points from the configured one: tmux sizes them all in
    /// cells of the same size.
    pub font_offset: f32,
    /// The cell of that font, once the panes were laid out.
    pub cell: Option<CellSize>,
    /// What runs in each pane of tmux, told once: a pane may only be shown later.
    facts: HashMap<u32, PaneFacts>,
}

/// What tmux tells of what runs in a pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaneFacts {
    pub command: String,
    pub dir: String,
}

/// The size of the client told to tmux: at once the first time, then when it has settled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientSize {
    /// tmux takes commands.
    ready: bool,
    sent: Option<(usize, usize)>,
    wanted: Option<(usize, usize)>,
    due: Option<Instant>,
}

impl ClientSize {
    /// The windows have room for `size`, in cells; `None` when not even one fits.
    pub fn want(&mut self, size: Option<(usize, usize)>, now: Instant) {
        if size.is_none() || size == self.wanted {
            return;
        }
        self.wanted = size;
        self.due = match self.sent {
            _ if self.wanted == self.sent => None,
            None => Some(now),
            Some(_) => Some(now + SIZE_CALM),
        };
    }

    /// The command telling the size, once it is due.
    pub fn tick(&mut self, now: Instant) -> Option<Step> {
        if !self.ready || self.due? > now {
            return None;
        }
        self.due = None;
        self.sent = self.wanted;
        let (columns, lines) = self.sent?;
        Some(Step::send(
            command::client_size(columns, lines),
            Request::Done,
        ))
    }

    /// When [`Self::tick`] has something to say.
    pub fn deadline(&self) -> Option<Instant> {
        self.due.filter(|_| self.ready)
    }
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
    Send(Cow<'static, str>, Request),
    /// tmux is older than [`MIN_VERSION`]: its version, `None` when it is unreadable.
    TooOld(Option<String>),
    /// These are the windows of the session, all of them.
    Windows(Vec<Window>),
    /// This window is to be shown, as soon as it has its tab.
    Show(u32),
    /// tmux paused this pane, whose output goes on once it was captured again.
    Resume(u32),
}

impl Step {
    pub fn send(command: impl Into<Cow<'static, str>>, request: Request) -> Self {
        Self::Send(command.into(), request)
    }
}

impl ControlSession {
    /// A session whose panes have the font offset `font_offset`.
    pub fn new(font_offset: f32) -> Self {
        Self {
            font_offset,
            ..Self::default()
        }
    }

    /// Lists the windows again, when tmux does not tell a change.
    pub const LIST: Step = Step::Send(Cow::Borrowed(command::LIST_WINDOWS), Request::Windows);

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
                    return self.attach();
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
                request: Request::Windows,
                result: Ok(lines),
            } => {
                let windows: Vec<_> = lines
                    .iter()
                    .filter_map(|line| {
                        let window = Window::parse(line);
                        if window.is_none() {
                            log::warn!("unreadable tmux window: {line:?}");
                        }
                        window
                    })
                    .collect();
                self.selected = windows
                    .iter()
                    .map(|window| (window.id, window.pane))
                    .collect();
                vec![Step::Windows(windows)]
            }
            TmuxEvent::Reply {
                request: Request::NewWindow,
                result: Ok(lines),
            } => lines
                .first()
                .and_then(|line| command::window_id(line))
                .map(Step::Show)
                .into_iter()
                .collect(),
            TmuxEvent::Reply {
                request: Request::Detach,
                result: Err(_),
            } => {
                self.detaching = false;
                Vec::new()
            }
            TmuxEvent::Notification(notification) => self.notified(notification),
            _ => Vec::new(),
        }
    }

    /// The commands that open the session: the size first, for the windows to be listed with
    /// it.
    fn attach(&mut self) -> Vec<Step> {
        self.size.ready = true;
        let size = self.size.due.and_then(|due| self.size.tick(due));
        let mut steps = vec![
            Step::send(SUMMARY, Request::Summary),
            Step::send(command::pause_after(PAUSE_AFTER), Request::Done),
        ];
        steps.extend(size);
        steps.extend([COMMAND, DIRECTORY].map(|(name, format)| {
            Step::send(command::subscribe_panes(name, format), Request::Done)
        }));
        steps.push(Self::LIST);
        steps
    }

    fn notified(&mut self, notification: &Notification) -> Vec<Step> {
        match notification {
            Notification::WindowPaneChanged { window, pane } => {
                self.selected.insert(*window, *pane);
                return Vec::new();
            }
            Notification::SubscriptionChanged {
                name,
                pane: Some(pane),
                value,
                ..
            } => {
                let facts = self.facts.entry(*pane).or_default();
                if name == COMMAND.0 {
                    facts.command.clone_from(value);
                } else if name == DIRECTORY.0 {
                    facts.dir.clone_from(value);
                }
                return Vec::new();
            }
            _ => {}
        }
        // Nothing is asked before the version is known.
        if !self.size.ready {
            return Vec::new();
        }
        match notification {
            Notification::WindowAdd(_) | Notification::SessionChanged { .. } => {
                vec![Step::send(SUMMARY, Request::Summary), Self::LIST]
            }
            Notification::Pause(pane) => vec![Step::Resume(*pane)],
            // tmux may say that a window of the session is unlinked once it is closed.
            Notification::WindowClose(_)
            | Notification::UnlinkedWindowClose(_)
            | Notification::SessionRenamed => vec![Step::send(SUMMARY, Request::Summary)],
            _ => Vec::new(),
        }
    }

    /// Its windows have the room of `geometry`, in cells of the font of the session.
    pub fn want_room(&mut self, geometry: Geometry, now: Instant) {
        let cell = self.cell.unwrap_or(geometry.cell);
        self.size
            .want(client_size(Geometry { cell, ..geometry }), now);
    }

    /// What runs in the pane `pane` of tmux.
    pub fn facts(&self, pane: u32) -> Option<&PaneFacts> {
        self.facts.get(&pane)
    }

    /// The pane of tmux that the pane `id` shows, `None` when it is not of this session.
    pub fn number(&self, id: PaneId) -> Option<u32> {
        self.panes
            .iter()
            .find(|(_, shown)| **shown == id)
            .map(|(pane, _)| *pane)
    }

    /// The pane `pane` of tmux gets the focus in the window `window`: the command to tell
    /// it, unless tmux knows.
    pub fn select(&mut self, window: u32, pane: u32) -> Option<Step> {
        if self.selected.insert(window, pane) == Some(pane) {
            return None;
        }
        Some(Step::send(command::select_pane(pane), Request::Done))
    }

    /// Asks tmux to leave the session, once.
    pub fn detach(&mut self) -> Option<Step> {
        if self.detaching {
            return None;
        }
        self.detaching = true;
        Some(Step::send(command::DETACH, Request::Detach))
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

    const ASK: Step = Step::Send(Cow::Borrowed(SUMMARY), Request::Summary);
    const LIST: Step = ControlSession::LIST;
    const LEAVE: Step = Step::Send(Cow::Borrowed(command::DETACH), Request::Detach);

    fn sent(command: &str) -> Step {
        Step::send(command.to_owned(), Request::Done)
    }

    /// A session whose version was read, with room for 80x24.
    fn attached(now: Instant) -> ControlSession {
        let mut session = ControlSession::default();
        session.size.want(Some((80, 24)), now);
        session.apply(&reply(Request::Version, "3.4"));
        session
    }

    fn reply(request: Request, line: &str) -> TmuxEvent {
        TmuxEvent::Reply {
            request,
            result: Ok(vec![line.to_owned()]),
        }
    }

    #[test]
    fn a_supported_version_opens_the_session() {
        let mut session = ControlSession::default();
        session.size.want(Some((80, 24)), Instant::now());
        assert_eq!(
            session.apply(&reply(Request::Version, "3.2a")),
            [
                ASK,
                sent("refresh-client -f pause-after=10"),
                sent("refresh-client -C 80x24"),
                sent("refresh-client -B 'graphene-command:%*:#{pane_current_command}'"),
                sent("refresh-client -B 'graphene-dir:%*:#{pane_current_path}'"),
                LIST,
            ]
        );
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
        let added = TmuxEvent::Notification(Notification::WindowAdd(1));
        assert_eq!(session.apply(&added), [ASK, LIST]);
        for change in [
            Notification::WindowClose(1),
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
    fn a_paused_pane_goes_on() {
        let mut session = attached(Instant::now());
        let paused = TmuxEvent::Notification(Notification::Pause(3));
        assert_eq!(session.apply(&paused), [Step::Resume(3)]);
    }

    #[test]
    fn the_size_is_told_once_it_has_settled() {
        let start = Instant::now();
        let mut session = attached(start);
        assert_eq!(session.size.deadline(), None);
        let at = |ms| start + Duration::from_millis(ms);
        session.size.want(Some((90, 24)), at(0));
        session.size.want(Some((100, 30)), at(50));
        // The same size again does not put it off.
        session.size.want(Some((100, 30)), at(120));
        // Too small for a single cell: nothing to tell.
        session.size.want(None, at(130));
        assert_eq!(session.size.deadline(), Some(at(150)));
        assert_eq!(session.size.tick(at(149)), None);
        assert_eq!(
            session.size.tick(at(150)),
            Some(sent("refresh-client -C 100x30"))
        );
        assert_eq!(session.size.deadline(), None);
        // Back to the size told before it was due.
        session.size.want(Some((90, 30)), at(200));
        session.size.want(Some((100, 30)), at(210));
        assert_eq!(session.size.tick(at(900)), None);
    }

    #[test]
    fn the_room_is_told_in_cells_of_the_font_of_the_session() {
        use crate::terminal::layout::Rect;
        let cell = |width, height| CellSize { width, height };
        let geometry = Geometry {
            area: Rect::from_size(800, 500),
            cell: cell(10.0, 20.0),
            divider: 1.0,
            title_bar: 30.0,
        };
        let now = Instant::now();
        let mut session = ControlSession::default();
        session.want_room(geometry, now);
        session.apply(&reply(Request::Version, "3.4"));
        // A larger font, once its cell is known.
        session.cell = Some(cell(20.0, 25.0));
        session.want_room(geometry, now);
        assert_eq!(
            session.size.tick(now + SIZE_CALM),
            Some(sent("refresh-client -C 40x19"))
        );
    }

    #[test]
    fn a_first_size_known_late_is_told_at_once() {
        let now = Instant::now();
        let mut session = ControlSession::default();
        assert_eq!(session.apply(&reply(Request::Version, "3.4")).len(), 5);
        session.size.want(Some((80, 24)), now);
        assert_eq!(
            session.size.tick(now),
            Some(sent("refresh-client -C 80x24"))
        );
        // Nothing goes out before the version is known.
        let mut session = ControlSession::default();
        session.size.want(Some((80, 24)), now);
        assert_eq!(
            (session.size.tick(now), session.size.deadline()),
            (None, None)
        );
    }

    #[test]
    fn the_windows_are_read_with_their_active_pane() {
        let mut session = attached(Instant::now());
        let steps = session.apply(&TmuxEvent::Reply {
            request: Request::Windows,
            result: Ok(vec![
                "@1 %4 1 aaaa,80x24,0,0,4 aaaa,80x24,0,0,4 my shell".into(),
                "nonsense".into(),
            ]),
        });
        let [Step::Windows(windows)] = &steps[..] else {
            panic!("{steps:?}");
        };
        assert_eq!((windows.len(), windows[0].name.as_str()), (1, "my shell"));
        // tmux already knows its active pane, then the one it was told.
        assert_eq!(session.select(1, 4), None);
        assert_eq!(session.select(1, 5), Some(sent("select-pane -t %5")));
        assert_eq!(session.select(1, 5), None);
        let changed = Notification::WindowPaneChanged { window: 1, pane: 4 };
        session.apply(&TmuxEvent::Notification(changed));
        assert_eq!(session.select(1, 4), None);
    }

    #[test]
    fn a_window_opened_is_to_be_shown() {
        let mut session = attached(Instant::now());
        assert_eq!(
            session.apply(&reply(Request::NewWindow, "@7")),
            [Step::Show(7)]
        );
        assert!(session.apply(&reply(Request::NewWindow, "what")).is_empty());
        let refused = TmuxEvent::Reply {
            request: Request::NewWindow,
            result: Err(vec!["no space for new pane".into()]),
        };
        assert!(session.apply(&refused).is_empty());
    }

    #[test]
    fn what_runs_in_a_pane_is_kept_until_it_is_shown() {
        let mut session = attached(Instant::now());
        for (name, value) in [(COMMAND.0, "vim"), (DIRECTORY.0, "/tmp"), ("other", "x")] {
            session.apply(&TmuxEvent::Notification(
                Notification::SubscriptionChanged {
                    name: name.into(),
                    session: 0,
                    window: Some(1),
                    pane: Some(7),
                    value: value.into(),
                },
            ));
        }
        assert_eq!(
            session.facts(7),
            Some(&PaneFacts {
                command: "vim".into(),
                dir: "/tmp".into()
            })
        );
        assert_eq!(session.facts(8), None);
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
