use super::*;
use crate::i18n::LANGS;

/// [`content`] as plain strings, to compare with literals.
fn shown(notice: &Notice, pane_title: Option<&str>, lang: Lang) -> (String, String) {
    let (title, body) = content(notice, pane_title, lang);
    (title.into(), body.into())
}

const LIMIT: RateLimit = RateLimit {
    per_second: 1.0,
    burst_count: 2,
};

fn config() -> NotificationsConfig {
    NotificationsConfig {
        program: true,
        command_finished: true,
        command_threshold: 10,
        bell: false,
        rate_limit: LIMIT,
    }
}

fn program(title: Option<&str>, body: &str) -> Notice {
    Notice::Pane(PaneNotice::Program(signals::Notice::Program {
        title: title.map(str::to_owned),
        body: body.to_owned(),
    }))
}

fn finished(command: &str, status: Status, seconds: u64) -> Notice {
    Notice::Pane(PaneNotice::CommandFinished {
        unchanged: false,
        command: command.to_owned(),
        status,
        duration: Duration::from_secs(seconds),
        triggered: false,
    })
}

#[test]
fn each_source_follows_its_switch() {
    let on = config();
    let off = NotificationsConfig {
        program: false,
        command_finished: false,
        bell: true,
        ..config()
    };
    let program = program(None, "done");
    let command = finished("make", Status::Success, 60);
    assert!(wanted(&program, &on));
    assert!(!wanted(&program, &off));
    assert!(wanted(&command, &on));
    assert!(!wanted(&command, &off));
    assert!(!wanted(&Notice::Bell, &on));
    assert!(wanted(&Notice::Bell, &off));
}

#[test]
fn a_command_is_notified_from_the_threshold_on() {
    let config = config();
    assert!(!wanted(&finished("ls", Status::Success, 9), &config));
    assert!(wanted(&finished("make", Status::Success, 10), &config));
    assert!(wanted(&finished("make", Status::Failure(1), 3600), &config));
    let just_below = Notice::Pane(PaneNotice::CommandFinished {
        unchanged: false,
        command: "make".into(),
        status: Status::Success,
        duration: Duration::from_millis(9_999),
        triggered: false,
    });
    assert!(!wanted(&just_below, &config));
}

#[test]
fn a_trigger_is_notified_with_every_source_off_and_shows_its_name_and_line() {
    let off = NotificationsConfig {
        program: false,
        command_finished: false,
        bell: false,
        ..config()
    };
    let notice = Notice::Pane(PaneNotice::Trigger {
        name: "Errors".into(),
        line: "error: boom".into(),
    });
    assert!(wanted(&notice, &off));
    assert_eq!(
        shown(&notice, Some("~/src"), Lang::EnUs),
        ("Errors".into(), "error: boom".into())
    );
}

#[test]
fn only_the_active_pane_of_a_focused_window_is_watched() {
    let (pane, other) = (PaneId(1), PaneId(2));
    assert!(watched(true, Some(pane), pane));
    assert!(!watched(false, Some(pane), pane));
    assert!(!watched(true, Some(other), pane));
    assert!(!watched(true, None, pane));
}

#[test]
fn a_program_notification_falls_back_to_the_pane_title_then_the_app_name() {
    let osc9 = program(None, "build done");
    assert_eq!(
        shown(&osc9, Some("~/src"), Lang::EnUs),
        ("~/src".into(), "build done".into())
    );
    assert_eq!(
        shown(&osc9, None, Lang::EnUs),
        ("Graphene".into(), "build done".into())
    );
    let osc777 = program(Some("CI"), "green");
    assert_eq!(
        shown(&osc777, Some("~/src"), Lang::Fr),
        ("CI".into(), "green".into())
    );
}

#[test]
fn a_finished_command_tells_its_status_command_and_duration() {
    assert_eq!(
        shown(
            &finished("cargo build", Status::Success, 133),
            None,
            Lang::EnUs
        ),
        ("Command finished".into(), "cargo build · 2 min 13 s".into())
    );
    assert_eq!(
        shown(&finished("make", Status::Failure(2), 12), None, Lang::Fr),
        ("Commande échouée (code 2)".into(), "make · 12 s".into())
    );
    assert_eq!(
        shown(&finished("make", Status::Unknown, 12), None, Lang::Fr),
        ("Commande terminée".into(), "make · 12 s".into())
    );
    // Without a command line, only the duration.
    assert_eq!(
        shown(&finished("", Status::Success, 75), Some("zsh"), Lang::EnUs).1,
        "1 min 15 s"
    );
}

#[test]
fn a_bell_is_titled_by_its_pane() {
    assert_eq!(
        shown(&Notice::Bell, Some("vim"), Lang::Fr),
        ("vim".into(), "Sonnerie".into())
    );
    for lang in LANGS {
        assert_eq!(shown(&Notice::Bell, None, lang).0, "Graphene");
    }
}

#[test]
fn durations_are_written_in_their_two_largest_units() {
    let format = |seconds| format_duration(Duration::from_secs(seconds), Lang::EnUs);
    assert_eq!(format(0), "0 s");
    assert_eq!(format(59), "59 s");
    assert_eq!(format(60), "1 min");
    assert_eq!(format(133), "2 min 13 s");
    assert_eq!(format(3599), "59 min 59 s");
    assert_eq!(format(3600), "1 h");
    assert_eq!(format(3600 + 5 * 60 + 59), "1 h 5 min");
    assert_eq!(format(26 * 3600), "26 h");
    assert_eq!(
        format_duration(Duration::from_millis(12_900), Lang::EnUs),
        "12 s"
    );
}

#[test]
fn durations_are_written_in_the_language() {
    let format = |seconds, lang| format_duration(Duration::from_secs(seconds), lang);
    for lang in LANGS {
        assert_eq!(format(42, lang), "42 s", "{lang:?}");
        assert_eq!(format(133, lang), "2 min 13 s", "{lang:?}");
        assert_eq!(format(3600 + 5 * 60, lang), "1 h 5 min", "{lang:?}");
    }
    // Hours are numbers of the language: grouped in English, with a narrow
    // no-break space in French.
    assert_eq!(format(1234 * 3600, Lang::EnUs), "1,234 h");
    assert_eq!(format(1234 * 3600, Lang::Fr), "1\u{202f}234 h");
}

#[test]
fn clearing_a_count_closes_its_notification_once() {
    let pane = PaneId(3);
    let mut unseen = 2;
    assert_eq!(clear(&mut unseen, pane), Some(Command::Close { pane }));
    assert_eq!(unseen, 0);
    assert_eq!(clear(&mut unseen, pane), None);
}

#[test]
fn the_badge_is_sent_only_when_the_total_changes() {
    let now = Instant::now();
    let mut badge = Badge::default();
    let mut sync = |total| badge.sync(total, LIMIT, now);
    assert_eq!(sync(0), None);
    assert_eq!(sync(1), Some(Command::Badge(1)));
    assert_eq!(sync(1), None);
    assert_eq!(sync(3), Some(Command::Badge(3)));
    assert_eq!(sync(0), Some(Command::Badge(0)));
    assert_eq!(sync(0), None);
}

#[test]
fn a_limited_badge_catches_up_with_the_exact_total() {
    let now = Instant::now();
    let mut badge = Badge::default();
    let sent: Vec<_> = (1..=10)
        .filter_map(|total| badge.sync(total, LIMIT, now))
        .collect();
    assert_eq!(sent, [Command::Badge(1), Command::Badge(2)]);

    let due = badge.deadline(10, LIMIT, now).unwrap();
    assert_eq!(due, now + Duration::from_secs(1));
    assert_eq!(badge.sync(10, LIMIT, due), Some(Command::Badge(10)));
    assert_eq!(badge.deadline(10, LIMIT, due), None);
}

#[test]
fn a_badge_goes_down_at_once_without_using_the_limit() {
    let now = Instant::now();
    let mut badge = Badge::default();
    badge.sync(4, LIMIT, now);
    badge.sync(5, LIMIT, now);
    assert_eq!(badge.sync(6, LIMIT, now), None);
    for total in [3, 2, 0] {
        assert_eq!(badge.deadline(total, LIMIT, now), None);
        assert_eq!(badge.sync(total, LIMIT, now), Some(Command::Badge(total)));
    }
    // Only the two increases count.
    assert_eq!(
        badge.deadline(1, LIMIT, now),
        Some(now + Duration::from_secs(1))
    );
}

#[test]
fn a_command_end_does_not_replace_the_unseen_notification_of_its_trigger() {
    let finished = |triggered| {
        Notice::Pane(PaneNotice::CommandFinished {
            unchanged: false,
            command: "make".to_owned(),
            status: Status::Success,
            duration: Duration::from_secs(5),
            triggered,
        })
    };
    assert!(superseded(&finished(true), 1));
    assert!(!superseded(&finished(true), 0), "already looked at");
    assert!(!superseded(&finished(false), 1));
    assert!(!superseded(&Notice::Bell, 1));
}

#[test]
fn a_watched_run_with_the_same_result_is_not_notified() {
    let notice = Notice::Pane(PaneNotice::CommandFinished {
        unchanged: true,
        command: "make".into(),
        status: Status::Success,
        duration: Duration::from_secs(60),
        triggered: false,
    });
    assert!(!wanted(&notice, &config()));
}

#[test]
fn a_muted_badge_goes_down_but_never_up() {
    let now = Instant::now();
    let mut badge = Badge::default();
    assert_eq!(badge.sync(badge.capped(3), LIMIT, now), None);
    assert_eq!(badge.deadline(badge.capped(3), LIMIT, now), None);

    assert_eq!(badge.sync(2, LIMIT, now), Some(Command::Badge(2)));
    assert_eq!(badge.capped(5), 2);
    assert_eq!(badge.sync(badge.capped(5), LIMIT, now), None);
    assert_eq!(badge.deadline(badge.capped(5), LIMIT, now), None);
    assert_eq!(
        badge.sync(badge.capped(1), LIMIT, now),
        Some(Command::Badge(1))
    );

    // Once no longer muted, it catches up with the exact total.
    assert_eq!(badge.sync(5, LIMIT, now), Some(Command::Badge(5)));
}
