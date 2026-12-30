use super::*;
use std::sync::mpsc::{Receiver, channel};

/// Writes down what it is told, in order.
#[derive(Default)]
struct Recorder {
    told: Vec<String>,
    deadline: Option<Instant>,
}

impl PaneSink for Recorder {
    fn output(&mut self, bytes: &[u8]) {
        self.told.push(String::from_utf8_lossy(bytes).into_owned());
    }

    fn captured(&mut self, part: CapturePart, lines: Option<Vec<Vec<u8>>>) {
        self.told.push(format!("{part:?} {:?}", lines.map(texts)));
    }

    fn resized(&mut self, columns: usize, lines: usize) {
        self.told.push(format!("{columns}x{lines}"));
    }

    fn sync_deadline(&self) -> Option<Instant> {
        self.deadline
    }

    fn end_sync(&mut self, now: Instant) {
        self.deadline = self.deadline.filter(|deadline| *deadline > now);
    }
}

struct Fixture {
    gateway: Gateway,
    handle: GatewayHandle,
    events: Receiver<TmuxEvent>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    /// A gateway in control mode, its `Started` read.
    fn new() -> Self {
        let handle = GatewayHandle::default();
        let written = Arc::new(Mutex::new(Vec::new()));
        let writes = written.clone();
        handle.connect(move |bytes| lock(&writes).extend(bytes));
        let (sender, events) = channel();
        let gateway = Gateway::new(handle.clone(), move |event| sender.send(event).unwrap());
        let mut fixture = Self {
            gateway,
            handle,
            events,
            written,
        };
        fixture.gateway.enter(false);
        assert_eq!(fixture.events(), [TmuxEvent::Started]);
        let answer = fixture.greet();
        fixture.gateway.feed(answer.as_bytes());
        assert_eq!(fixture.events(), [reply(Request::Version, &["3.4"])]);
        fixture
    }

    /// Asks for the version: the answer of tmux 3.4, to be read.
    fn greet(&self) -> String {
        assert!(self.handle.greet());
        let command = self.written();
        let line = command
            .strip_prefix("display-message -p '")
            .and_then(|rest| rest.strip_suffix("'\n"))
            .unwrap()
            .replace("#{version}", "3.4");
        assert!(line.len() > " 3.4".len(), "no marker: {line}");
        format!("%begin 9 9 1\r\n{line}\r\n%end 9 9 1\r\n")
    }

    fn events(&self) -> Vec<TmuxEvent> {
        self.events.try_iter().collect()
    }

    fn written(&self) -> String {
        String::from_utf8(std::mem::take(&mut *lock(&self.written))).unwrap()
    }

    fn recorder(&self, pane: u32) -> Arc<Mutex<Recorder>> {
        let recorder = Arc::new(Mutex::new(Recorder::default()));
        self.handle.register(pane, recorder.clone());
        recorder
    }
}

fn reply(request: Request, lines: &[&str]) -> TmuxEvent {
    TmuxEvent::Reply {
        request,
        result: Ok(lines.iter().map(|&line| line.to_owned()).collect()),
    }
}

#[test]
fn a_pane_no_longer_shown_sends_nothing() {
    // What dropping the terminal of a pane does, whatever closed it: its program goes on.
    type Before = fn(&mut Fixture);
    let cases: [(&str, Before); 4] = [
        ("attached", |_| {}),
        ("detaching", |f| {
            assert!(f.handle.send("detach-client", Request::Detach));
        }),
        ("exited", |f| {
            f.gateway.feed(b"%exit\r\n");
            f.gateway.exit();
        }),
        ("forced", |f| {
            f.handle.force_exit();
        }),
    ];
    for (name, before) in cases {
        let mut f = Fixture::new();
        let recorder = f.recorder(1);
        before(&mut f);
        f.written();
        let sink: Sink = recorder;
        f.handle.unregister(1, &sink);
        assert_eq!(f.written(), "", "{name}");
    }
}

#[test]
fn a_recorded_session_gives_its_replies_in_order_then_its_exit() {
    let mut f = Fixture::new();
    assert!(f.handle.send("display-message -p a", Request::Version));
    assert!(f.handle.send("display-message -p b", Request::Summary));
    assert_eq!(f.written(), "display-message -p a\ndisplay-message -p b\n");
    // The first block is the one of the command tmux was started with.
    f.gateway
        .feed(b"%begin 1 1 0\r\n%end 1 1 0\r\n%window-add @1\r\n%sessions-changed\r\n%be");
    f.gateway
        .feed(b"gin 2 2 1\r\n3.4\r\n%end 2 2 1\r\n%begin 3 3 1\r\nx y\r\n%end 3 3 1\r\n");
    assert_eq!(
        f.events(),
        [
            TmuxEvent::Notification(Notification::WindowAdd(1)),
            reply(Request::Version, &["3.4"]),
            reply(Request::Summary, &["x y"]),
        ]
    );
    f.gateway.feed(b"%exit server exited\r\n");
    assert!(f.events().is_empty() && f.handle.active());
    f.gateway.exit();
    assert_eq!(
        f.events(),
        [TmuxEvent::Exited(Some("server exited".into()))]
    );
    assert!(!f.handle.active());
    assert!(!f.handle.send("display-message", Request::Summary));
    assert_eq!(f.written(), "");
}

#[test]
fn a_reply_nobody_waits_for_is_ignored() {
    let mut f = Fixture::new();
    f.gateway.feed(b"%begin 1 1 1\nold\n%end 1 1 1\n");
    assert!(f.events().is_empty());
    f.handle.send("display-message", Request::Version);
    f.gateway.feed(b"%begin 2 2 1\n3.5\n%end 2 2 1\n");
    assert_eq!(f.events(), [reply(Request::Version, &["3.5"])]);
}

#[test]
fn nothing_is_sent_after_a_detach_unless_it_failed() {
    let mut f = Fixture::new();
    assert!(f.handle.send("detach-client", Request::Detach));
    assert!(!f.handle.send("display-message", Request::Summary));
    assert_eq!(f.written(), "detach-client\n");
    f.gateway.feed(b"%begin 1 1 1\nno client\n%error 1 1 1\n");
    assert_eq!(
        f.events(),
        [TmuxEvent::Reply {
            request: Request::Detach,
            result: Err(vec!["no client".into()]),
        }]
    );
    assert!(f.handle.send("display-message", Request::Summary));
}

#[test]
fn a_line_that_is_not_one_command_is_refused() {
    let f = Fixture::new();
    assert!(!f.handle.send("", Request::Summary));
    assert!(!f.handle.send("a\nb", Request::Summary));
    // None of them is sent.
    assert!(
        !f.handle
            .send_all(&[("a", Request::Done), ("", Request::Done)])
    );
    assert_eq!(f.written(), "");
}

#[test]
fn a_pane_gets_its_output_from_its_registration() {
    let mut f = Fixture::new();
    f.gateway.feed(b"%output %1 lost\n");
    let pane = f.recorder(1);
    f.gateway
        .feed(b"%output %1 a\\033[1m\n%output %2 z\n%extended-output %1 0 : b\n");
    assert!(f.events().is_empty());
    assert_eq!(lock(&pane).told, ["a\x1b[1m", "b"]);
    let sink: Sink = pane.clone();
    f.handle.unregister(1, &sink);
    f.gateway.feed(b"%output %1 d\n");
    assert_eq!(lock(&pane).told.len(), 2);
}

#[test]
fn a_sink_already_replaced_does_not_unregister_the_new_one() {
    let mut f = Fixture::new();
    let old: Sink = f.recorder(1);
    let new = f.recorder(1);
    f.handle.unregister(1, &old);
    f.gateway.feed(b"%output %1 a\n");
    assert_eq!(lock(&new).told, ["a"]);
}

#[test]
fn a_capture_reaches_its_pane_in_order_with_the_output() {
    let mut f = Fixture::new();
    let pane = f.recorder(1);
    let part = |part| Request::Capture { pane: 1, part };
    assert!(f.handle.send_all(&[
        ("state", part(CapturePart::State)),
        ("screen", part(CapturePart::Screen)),
    ]));
    assert_eq!(f.written(), "state\nscreen\n");
    f.gateway.feed(
        b"%output %1 a\n%begin 1 1 1\n80 24\n%end 1 1 1\n%output %1 b\n\
              %begin 1 2 1\n\xffx\n\n%end 1 2 1\n%output %1 c\n",
    );
    assert!(f.events().is_empty());
    assert_eq!(
        lock(&pane).told,
        [
            "a",
            "State Some([\"80 24\"])",
            "b",
            "Screen Some([\"\u{fffd}x\", \"\"])",
            "c",
        ]
    );
}

#[test]
fn a_refused_capture_is_told_to_its_pane_only() {
    let mut f = Fixture::new();
    let pane = f.recorder(1);
    let part = CapturePart::Screen;
    f.handle.send("screen", Request::Capture { pane: 1, part });
    f.handle.send("select-pane", Request::Done);
    f.gateway
        .feed(b"%begin 1 1 1\nno pane\n%error 1 1 1\n%begin 1 2 1\n%end 1 2 1\n");
    assert!(f.events().is_empty());
    assert_eq!(lock(&pane).told, ["Screen None"]);
}

#[test]
fn the_shown_panes_know_their_size_before_the_output_that_follows() {
    let mut f = Fixture::new();
    let pane = f.recorder(2);
    f.gateway
        .feed(b"%layout-change @1 b25f,80x24,0,0,2 b25f,80x24,0,0,2 *\n%output %2 a\n");
    assert_eq!(lock(&pane).told, ["80x24", "a"]);
    assert_eq!(f.events().len(), 1);
}

#[test]
fn the_earliest_synchronized_update_of_the_panes_is_the_one_to_end() {
    let f = Fixture::new();
    let now = Instant::now();
    let later = now + std::time::Duration::from_secs(1);
    assert_eq!(f.handle.sync_deadline(), None);
    for (pane, deadline) in [(1, None), (2, Some(later)), (3, Some(now))] {
        lock(&f.recorder(pane)).deadline = deadline;
    }
    assert_eq!(f.handle.sync_deadline(), Some(now));
    f.handle.end_syncs(now);
    assert_eq!(f.handle.sync_deadline(), Some(later));
}

#[test]
fn a_forced_exit_says_nothing_to_tmux_and_silences_the_protocol() {
    let mut f = Fixture::new();
    f.handle.send("display-message", Request::Version);
    f.written();
    assert!(f.handle.force_exit());
    assert!(!f.handle.force_exit());
    assert!(!f.handle.active());
    f.gateway
        .feed(b"%begin 1 1 1\n3.5\n%end 1 1 1\n%window-add @1\n");
    f.gateway.exit();
    assert!(f.events().is_empty());
    assert_eq!(f.written(), "");
    assert!(f.handle.take_forced());
    assert!(!f.handle.take_forced());
    // A later session starts afresh.
    f.gateway.enter(false);
    assert_eq!(f.events(), [TmuxEvent::Started]);
    assert!(f.handle.active());
    assert_eq!(f.written(), "");
}

#[test]
fn the_replies_to_a_window_that_is_gone_are_not_taken_for_those_to_this_one() {
    let mut f = Fixture::new();
    // Another window takes the pane back: what the first one asked is still to come.
    f.gateway.enter(false);
    f.events();
    let answer = f.greet();
    assert!(f.handle.send("summary", Request::Summary));
    f.gateway.feed(
        b"%begin 1 1 1\n1 host old\n%end 1 1 1\n%begin 1 2 1\n%end 1 2 1\n\
              %begin 1 3 1\nno pane\n%error 1 3 1\n%window-add @1\n",
    );
    assert_eq!(
        f.events(),
        [TmuxEvent::Notification(Notification::WindowAdd(1))]
    );
    f.gateway.feed(answer.as_bytes());
    f.gateway.feed(b"%begin 1 4 1\n1 host new\n%end 1 4 1\n");
    assert_eq!(
        f.events(),
        [
            reply(Request::Version, &["3.4"]),
            reply(Request::Summary, &["1 host new"]),
        ]
    );
}

#[test]
fn closing_control_panes_waits_for_tmux_to_leave_them() {
    let (mut a, b) = (Fixture::new(), Fixture::new());
    let off = GatewayHandle::default();
    let (handles, written) = ([a.handle.clone(), off], a.written.clone());
    let closing = std::thread::spawn(move || {
        let start = Instant::now();
        leave(&handles);
        (handles[0].active(), start.elapsed())
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while lock(&written).is_empty() {
        assert!(Instant::now() < deadline, "tmux was not told");
        std::thread::sleep(Duration::from_millis(1));
    }
    a.gateway.feed(b"%begin 1 1 1\n%end 1 1 1\n%exit\n");
    a.gateway.exit();
    let (active, waited) = closing.join().unwrap();
    assert!(!active && waited < LEAVE_TIMEOUT, "{waited:?}");
    assert_eq!(a.written(), "detach-client\n");

    // A tmux that no longer answers does not hold the window.
    let timeout = Duration::from_millis(20);
    let start = Instant::now();
    leave_within([&b.handle], timeout);
    assert!(b.handle.active() && start.elapsed() >= timeout);
    assert_eq!(b.written(), "detach-client\n");
    // Already asked, by the card for instance.
    leave_within([&b.handle], timeout);
    assert_eq!(b.written(), "");
}

#[test]
fn a_paused_pane_is_shown_again_without_loss_nor_repeat() {
    use alacritty_terminal::event::{VoidListener, WindowSize};
    use alacritty_terminal::sync::FairMutex;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::term::{Config, Term};

    let mut f = Fixture::new();
    let size = WindowSize {
        num_lines: 2,
        num_cols: 20,
        cell_width: 8,
        cell_height: 16,
    };
    let term = Term::new(Config::default(), &TermSize::new(20, 2), VoidListener);
    let term = Arc::new(FairMutex::new(term));
    let pane = pane::PaneOutput::new(
        term.clone(),
        Arc::new(Mutex::new(crate::timeline::Timeline::new(100))),
        Arc::default(),
        "token".into(),
        size,
        VoidListener,
        || {},
    );
    f.handle.register(1, Arc::new(Mutex::new(pane)));
    let captured = |screen: &str| {
        format!(
            "%begin 1 2 1\n20 2 0 {} 0 0 0 0 0 1 1 0 0 0 0 1 0 0 0 0 0 0\n%end 1 2 1\n\
                 %extended-output %1 0 : during\n\
                 %begin 1 3 1\n%end 1 3 1\n%begin 1 4 1\n%end 1 4 1\n\
                 %begin 1 5 1\n{screen}\n\n%end 1 5 1\n",
            screen.len()
        )
    };
    let shown = || -> String {
        let term = term.lock();
        let row = &term.grid()[alacritty_terminal::index::Line(0)];
        let columns = (0..20).map(alacritty_terminal::index::Column);
        let text: String = columns.map(|column| row[column].c).collect();
        text.trim_end().to_owned()
    };
    assert!(f.handle.send_all(&command::capture_requests(1, 100)));
    f.gateway.feed(captured("a").as_bytes());
    f.gateway.feed(b"%extended-output %1 0 : b\n%pause %1\n");
    assert_eq!(shown(), "ab");
    assert_eq!(
        f.events(),
        [TmuxEvent::Notification(Notification::Pause(1))]
    );
    f.written();
    assert!(f.handle.send_all(&command::resume_requests(1, 100)));
    assert!(f.written().starts_with("refresh-client -A '%1:continue'\n"));
    // `c` was lost by the pause, `d` came between the two commands.
    f.gateway
        .feed(b"%begin 1 1 1\n%continue %1\n%end 1 1 1\n%extended-output %1 0 : d\n");
    f.gateway.feed(captured("abcd").as_bytes());
    f.gateway.feed(b"%extended-output %1 0 : e\n");
    assert_eq!(shown(), "abcde");
}

#[test]
fn concurrent_senders_queue_and_write_in_the_same_order() {
    let mut f = Fixture::new();
    std::thread::scope(|scope| {
        for (command, request) in [("v", Request::Version), ("s", Request::Summary)] {
            let handle = f.handle.clone();
            scope.spawn(move || {
                for _ in 0..200 {
                    assert!(handle.send(command, request));
                }
            });
        }
    });
    let written = f.written();
    for (index, _) in written.lines().enumerate() {
        f.gateway
            .feed(format!("%begin 1 {index} 1\n%end 1 {index} 1\n").as_bytes());
    }
    let expected: Vec<_> = written
        .lines()
        .map(|command| match command {
            "v" => reply(Request::Version, &[]),
            _ => reply(Request::Summary, &[]),
        })
        .collect();
    assert_eq!(expected.len(), 400);
    assert_eq!(f.events(), expected);
}
