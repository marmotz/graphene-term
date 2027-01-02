use super::*;
use crate::i18n::{Lang, TerminalMsg};
use crate::input::shown_keys::{KeyGroup, Legend};

fn notices(toasts: &ToastStack) -> Vec<ToastNotice> {
    toasts
        .shown
        .iter()
        .map(|toast| toast.notice.clone())
        .collect()
}

#[test]
fn an_information_toast_shows_for_five_seconds() {
    let start = Instant::now();
    let mut toasts = ToastStack::default();
    assert_eq!(toasts.deadline(), None);

    toasts.show(ToastNotice::PasteCleaned, start);

    assert_eq!(toasts.deadline(), Some(start + Duration::from_secs(5)));
    assert!(!toasts.expire(start + Duration::from_millis(4999)));
    assert_eq!(notices(&toasts), [ToastNotice::PasteCleaned]);
    assert!(toasts.expire(start + Duration::from_secs(5)));
    assert_eq!(notices(&toasts), []);
    assert!(!toasts.expire(start + Duration::from_secs(6)));
}

#[test]
fn an_error_toast_shows_for_ten_seconds() {
    let start = Instant::now();
    let mut toasts = ToastStack::default();

    toasts.show(ToastNotice::ProgramCopyRefused, start);

    assert_eq!(toasts.deadline(), Some(start + Duration::from_secs(10)));
    assert!(!toasts.expire(start + Duration::from_millis(9999)));
    assert!(toasts.expire(start + Duration::from_secs(10)));
    assert_eq!(notices(&toasts), []);
}

#[test]
fn the_toast_under_the_mouse_stays_and_then_gets_its_remaining_time_back() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut toasts = ToastStack::default();
    toasts.show(ToastNotice::PasteCleaned, start);
    toasts.show(ToastNotice::TabNotMoved, start);
    let held = toasts.shown[1].id;

    toasts.hold(Some(held), after(3));
    // The pointer moving on the same toast does not start its pause over.
    toasts.hold(Some(held), after(8));

    assert_eq!(toasts.deadline(), Some(after(5)));
    assert!(toasts.expire(after(60)));
    assert_eq!(notices(&toasts), [ToastNotice::TabNotMoved]);
    assert_eq!(toasts.deadline(), None);

    toasts.hold(None, after(63));

    // 7 of its 10 seconds were left when the pointer came.
    assert_eq!(toasts.deadline(), Some(after(70)));
}

#[test]
fn moving_to_another_toast_resumes_the_one_left() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut toasts = ToastStack::default();
    toasts.show(ToastNotice::TabNotMoved, start);
    toasts.show(ToastNotice::ProgramCopyRefused, start);
    let (first, second) = (toasts.shown[0].id, toasts.shown[1].id);

    toasts.hold(Some(first), after(2));
    toasts.hold(Some(second), after(6));

    assert_eq!(toasts.deadline(), Some(after(14)));
    assert!(!toasts.expire(after(13)));
}

#[test]
fn toasts_stack_and_each_expires_in_its_own_time() {
    let start = Instant::now();
    let mut toasts = ToastStack::default();
    toasts.show(ToastNotice::TabNotMoved, start);
    toasts.show(ToastNotice::PasteCleaned, start);
    toasts.show(ToastNotice::ProgramCopied, start + Duration::from_secs(3));

    assert_eq!(toasts.deadline(), Some(start + Duration::from_secs(5)));
    assert!(toasts.expire(start + Duration::from_secs(5)));
    assert_eq!(
        notices(&toasts),
        [ToastNotice::TabNotMoved, ToastNotice::ProgramCopied]
    );
    assert_eq!(toasts.deadline(), Some(start + Duration::from_secs(8)));
}

#[test]
fn a_full_stack_drops_its_oldest_toast() {
    let mut toasts = ToastStack::default();
    for notice in [
        ToastNotice::TabNotMoved,
        ToastNotice::PasteCleaned,
        ToastNotice::ProgramCopied,
        ToastNotice::Copied,
    ] {
        toasts.show(notice, Instant::now());
    }

    assert_eq!(
        notices(&toasts),
        [
            ToastNotice::PasteCleaned,
            ToastNotice::ProgramCopied,
            ToastNotice::Copied,
        ]
    );
}

#[test]
fn the_same_message_takes_the_place_of_the_one_shown_and_starts_over() {
    let start = Instant::now();
    let mut toasts = ToastStack::default();
    toasts.show(ToastNotice::PasteCleaned, start);
    toasts.show(ToastNotice::ProgramCopied, start);
    let first = toasts.shown[0].id;

    toasts.show(ToastNotice::PasteCleaned, start + Duration::from_secs(3));

    assert_eq!(
        notices(&toasts),
        [ToastNotice::ProgramCopied, ToastNotice::PasteCleaned]
    );
    assert!(!toasts.contains(first));
    assert!(toasts.expire(start + Duration::from_secs(5)));
    assert_eq!(notices(&toasts), [ToastNotice::PasteCleaned]);
}

#[test]
fn closing_a_toast_leaves_the_others() {
    let mut toasts = ToastStack::default();
    toasts.show(ToastNotice::PasteCleaned, Instant::now());
    toasts.show(ToastNotice::TabNotMoved, Instant::now());

    toasts.close(toasts.shown[0].id);

    assert_eq!(notices(&toasts), [ToastNotice::TabNotMoved]);
}

#[test]
fn only_the_successes_are_information_toasts() {
    let level = |notice: ToastNotice| notice.level();
    for notice in [
        ToastNotice::PasteCleaned,
        ToastNotice::ProgramCopied,
        ToastNotice::Copied,
    ] {
        assert_eq!(level(notice), ToastLevel::Info);
    }
    for notice in [
        ToastNotice::ProgramCopyRefused,
        ToastNotice::TabNotMoved,
        ToastNotice::TabLeftDetached,
        ToastNotice::HiddenCharactersRefused {
            excerpt: "a<U+202E>b".to_owned(),
        },
        ssh("me@prod", "base64"),
        ToastNotice::TmuxTooOld(None),
    ]
    .into_iter()
    .chain(failures())
    {
        assert_eq!(level(notice), ToastLevel::Error);
    }
}

#[test]
fn the_stack_goes_over_the_other_card_when_it_has_no_room_above() {
    let area = Rect::from_size(800, 600);
    let metrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };
    let entries = [0, 1].map(|id| ToastEntry {
        id,
        level: ToastLevel::Info,
        message: "Done",
    });
    let measure = |text: &str| text.len() as f32 * 10.0;
    let bottom = |cards: &[ToastLayout]| cards.last().map(|card| card.rect.y + card.rect.height);

    let cards = place(&entries, area, Some(400.0), metrics, measure);
    assert_eq!((cards.len(), bottom(&cards)), (2, Some(384.0)));

    let cards = place(&entries, area, Some(80.0), metrics, measure);
    assert_eq!((cards.len(), bottom(&cards)), (2, Some(584.0)));
}

#[test]
fn the_toast_goes_above_the_other_card_of_the_corner() {
    let area = Rect {
        x: 0.0,
        y: 20.0,
        width: 800.0,
        height: 580.0,
    };

    assert_eq!(above(area, None), area);
    assert_eq!(above(area, Some(400.0)).height, 380.0);
    assert_eq!(above(area, Some(10.0)).height, 0.0);
}

#[test]
fn the_toasts_stay_above_the_card_of_the_keys_reaching_their_corner() {
    let metrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };
    let card = |width: u32| {
        let area = Rect::from_size(width, 600);
        let card = ShownKeysLayout::new(
            &[KeyGroup {
                legends: vec![Legend::Text("Enter".to_owned())],
                count: 1,
            }],
            area,
            metrics,
            |_| 50.0,
        )
        .unwrap();
        (card.rect.y, clear_of_keys(&card, area, metrics))
    };

    let (top, floor) = card(600);
    assert_eq!(floor, Some(top));
    assert_eq!(card(1200).1, None);
}

#[test]
fn each_notice_has_its_own_message() {
    let messages = [
        ToastNotice::PasteCleaned,
        ToastNotice::ProgramCopied,
        ToastNotice::ProgramCopyRefused,
        ToastNotice::Copied,
    ]
    .map(|notice| notice.message(Lang::EnUs));

    assert_eq!(
        messages,
        [
            Msg::Terminal(TerminalMsg::PasteCleaned),
            Msg::Terminal(TerminalMsg::ProgramCopied),
            Msg::Terminal(TerminalMsg::ProgramCopyRefused),
            Msg::Terminal(TerminalMsg::Copied),
        ]
    );
}

fn ssh(host: &str, reason: &str) -> ToastNotice {
    ToastNotice::SshUnsupported {
        host: host.to_owned(),
        reason: reason.to_owned(),
    }
}

fn text(notice: &ToastNotice, lang: Lang) -> String {
    i18n::text(lang, &notice.message(lang)).to_string()
}

#[test]
fn a_refused_text_is_shown_with_its_excerpt() {
    let notice = ToastNotice::HiddenCharactersRefused {
        excerpt: "echo <U+202E>hi".to_owned(),
    };

    assert_eq!(
        text(&notice, Lang::EnUs),
        "Not inserted, hidden characters: echo <U+202E>hi"
    );
}

#[test]
fn a_tmux_too_old_is_named_with_the_version_it_needs() {
    let message = |version: Option<&str>| {
        let version = version.map(str::to_owned);
        text(&ToastNotice::TmuxTooOld(version), Lang::EnUs)
    };

    assert_eq!(
        message(Some("3.1c")),
        "tmux 3.1c is too old for tmux -CC: version 3.2 or newer is required"
    );
    assert!(message(None).starts_with("The version of tmux cannot be read"));
}

#[test]
fn every_reason_of_an_unsupported_host_has_its_text() {
    for (reason, end) in [
        ("shell ash", "shell ash non pris en charge"),
        ("base64", "base64 est absent"),
        ("write", "les scripts n\u{2019}ont pas pu être écrits"),
        ("package", "scripts d\u{2019}intégration invalides"),
    ] {
        assert_eq!(
            text(&ssh("me@prod", reason), Lang::Fr),
            format!("Blocs indisponibles sur me@prod : {end}")
        );
    }
}

#[test]
fn each_host_without_blocks_has_its_toast() {
    let mut toasts = ToastStack::default();
    for host in ["me@prod", "me@test", "me@prod"] {
        toasts.show(ssh(host, "base64"), Instant::now());
    }

    assert_eq!(
        notices(&toasts),
        [ssh("me@test", "base64"), ssh("me@prod", "base64")]
    );
}

#[test]
fn a_text_let_through_closes_what_refused_one() {
    let mut toasts = ToastStack::default();
    assert!(!toasts.close_refused_texts());
    toasts.show(ToastNotice::TabNotMoved, Instant::now());
    for excerpt in ["a", "b"] {
        let excerpt = excerpt.to_owned();
        toasts.show(
            ToastNotice::HiddenCharactersRefused { excerpt },
            Instant::now(),
        );
    }

    assert!(toasts.close_refused_texts());

    assert_eq!(notices(&toasts), [ToastNotice::TabNotMoved]);
}

/// One notice of each failure.
fn failures() -> [ToastNotice; 11] {
    let error = || "denied".to_owned();
    [
        ToastNotice::CopyFailed { error: error() },
        ToastNotice::ImageNotCopied { error: error() },
        ToastNotice::PasteRefused,
        ToastNotice::AddressRefused {
            address: "file://other/a".to_owned(),
            reason: LinkRefusal::RemoteFile,
        },
        ToastNotice::AddressNotOpened,
        ToastNotice::PathRefused {
            name: "a b".to_owned(),
        },
        ToastNotice::ShellNotStarted { error: error() },
        ToastNotice::EditorNotStarted {
            name: "vim".to_owned(),
            error: error(),
        },
        ToastNotice::FileNotWritten {
            file: "/state/palette.json".to_owned(),
            error: error(),
        },
        ToastNotice::CommandNotInserted(CommandRefusal::NotAtPrompt),
        ToastNotice::CommandNotRun(CommandRefusal::CannotKeepLine),
    ]
}

#[test]
fn a_refused_address_says_why_and_which() {
    for (reason, why) in [
        (LinkRefusal::RemoteFile, "a file on another host"),
        (LinkRefusal::NoScheme, "an address without a scheme"),
        (LinkRefusal::Scheme, "an unsupported kind of address"),
    ] {
        let notice = ToastNotice::AddressRefused {
            address: "x:y".to_owned(),
            reason,
        };
        assert_eq!(text(&notice, Lang::EnUs), format!("Not opened, {why}: x:y"));
    }
}

#[test]
fn a_refused_command_says_why_as_the_assistant_panel_does() {
    for lang in [Lang::EnUs, Lang::Fr] {
        let why = i18n::text(
            lang,
            &Msg::Assistant(AssistantMsg::Refusal(CommandRefusal::NotAtPrompt)),
        );
        let notice = ToastNotice::CommandNotInserted(CommandRefusal::NotAtPrompt);
        assert!(text(&notice, lang).ends_with(&*why), "{lang:?}");
    }
}

#[test]
fn a_file_not_written_is_named_with_the_error() {
    let notice = ToastNotice::FileNotWritten {
        file: "/state/palette.json".to_owned(),
        error: "denied".to_owned(),
    };

    assert_eq!(
        text(&notice, Lang::EnUs),
        "Could not write /state/palette.json: denied"
    );
}

#[test]
fn entering_the_presentation_mode_is_a_brief_information() {
    let notice = ToastNotice::PresentationStarted { masked: false };

    assert_eq!(notice.level(), ToastLevel::Info);
    assert_eq!(
        notice.message(Lang::EnUs),
        Msg::Terminal(TerminalMsg::PresentationStarted)
    );
}

#[test]
fn entering_the_mode_with_masking_says_detection_has_limits() {
    let notice = ToastNotice::PresentationStarted { masked: true };

    assert_eq!(notice.level(), ToastLevel::Info);
    assert_eq!(
        notice.message(Lang::EnUs),
        Msg::Terminal(TerminalMsg::PresentationStartedMasked)
    );
}
