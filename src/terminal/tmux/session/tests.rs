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
