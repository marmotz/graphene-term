use super::*;
use crate::i18n::TerminalMsg;

#[test]
fn a_toast_shows_for_five_seconds() {
    let start = Instant::now();
    let mut toast = ToastTimer::default();
    assert_eq!(toast.notice(), None);
    assert_eq!(toast.deadline(), None);

    toast.show(ToastNotice::PasteCleaned, start);

    assert_eq!(toast.deadline(), Some(start + Duration::from_secs(5)));
    assert!(!toast.expire(start + Duration::from_millis(4999)));
    assert_eq!(toast.notice(), Some(ToastNotice::PasteCleaned));
    assert!(toast.expire(start + Duration::from_secs(5)));
    assert_eq!(toast.notice(), None);
    assert!(!toast.expire(start + Duration::from_secs(6)));
}

#[test]
fn a_new_toast_takes_the_place_and_starts_the_time_over() {
    let start = Instant::now();
    let mut toast = ToastTimer::default();
    toast.show(ToastNotice::PasteCleaned, start);

    toast.show(ToastNotice::ProgramCopied, start + Duration::from_secs(3));

    assert_eq!(toast.notice(), Some(ToastNotice::ProgramCopied));
    assert!(!toast.expire(start + Duration::from_secs(5)));
    assert!(toast.expire(start + Duration::from_secs(8)));
}

#[test]
fn a_closed_toast_is_gone() {
    let mut toast = ToastTimer::default();
    toast.show(ToastNotice::PasteCleaned, Instant::now());

    toast.close();

    assert_eq!(toast.notice(), None);
    assert_eq!(toast.deadline(), None);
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
fn each_notice_has_its_own_message() {
    let messages = [
        ToastNotice::PasteCleaned,
        ToastNotice::ProgramCopied,
        ToastNotice::ProgramCopyRefused,
        ToastNotice::Copied,
    ]
    .map(ToastNotice::message);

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
