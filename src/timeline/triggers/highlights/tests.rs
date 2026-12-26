use super::*;
use crate::i18n::Lang;
use crate::timeline::BlockId;
use crate::timeline::testing::*;
use crate::timeline::triggers::Triggers;
use crate::timeline::view;

fn triggers(text: &str) -> Triggers {
    let (configs, errors) = crate::config::parse_triggers(text);
    assert_eq!(errors, Vec::new());
    Triggers::default().updated(&configs, Lang::EnUs)
}

const LINE: &str = "[[trigger]]\nname = \"l\"\npattern = \"err\"\nhighlight = \"line\"\n";
const MATCH: &str =
    "[[trigger]]\nname = \"m\"\npattern = \"err\"\nhighlight = \"match\"\ncolor = \"green\"\n";

fn rows(session: &Session) -> Vec<ViewRow> {
    view::rows(
        &session.timeline,
        &session.term,
        session.term.screen_lines(),
    )
}

/// Source, first and last (line, column), and color of a highlight.
type Span = (RowSource, (i32, usize), (i32, usize), TriggerColor);

fn spans(session: &mut Session, view: &[ViewRow]) -> Vec<Span> {
    highlights(&mut session.timeline, view, &session.term)
        .into_iter()
        .map(|h| {
            let cell = |p: &Point| (p.line.0, p.column.0);
            (
                h.source,
                cell(h.range.start()),
                cell(h.range.end()),
                h.color,
            )
        })
        .collect()
}

#[test]
fn a_wrapped_line_starting_above_the_view_is_searched_whole() {
    let mut session = Session::sized(10, 20, 100);
    session.command("x", &["say err 345678901234"], 0);
    session
        .timeline
        .set_triggers(triggers(&format!("{LINE}{MATCH}")));
    let output = RowSource::Output(BlockId(0));
    // Only the second row of the wrapped line is shown.
    let mut view = rows(&session);
    view.retain(|row| row.source == output && row.line == Line(1));
    assert_eq!(view.len(), 1);
    assert_eq!(
        spans(&mut session, &view),
        [
            (output, (0, 0), (1, 9), TriggerColor::Yellow),
            (output, (0, 4), (0, 6), TriggerColor::Green),
        ]
    );
}

#[test]
fn a_header_is_never_highlighted() {
    let mut session = Session::new(100);
    session.command("err", &["fine"], 0);
    session.timeline.set_triggers(triggers(LINE));
    let view = rows(&session);
    assert_eq!(spans(&mut session, &view), []);
}

#[test]
fn the_live_grid_is_searched_only_while_a_command_runs() {
    let mut session = Session::new(100);
    session.feed("$ err");
    session.timeline.set_triggers(triggers(MATCH));
    let view = rows(&session);
    assert_eq!(spans(&mut session, &view), []);

    session.feed(&format!("\r\n{}an err\r\n", start("err")));
    let view = rows(&session);
    assert_eq!(
        spans(&mut session, &view),
        [(RowSource::Live, (0, 3), (0, 5), TriggerColor::Green)]
    );

    // The alternate screen.
    session.feed("\x1b[?1049herr");
    let view = rows(&session);
    assert_eq!(spans(&mut session, &view), []);
}

#[test]
fn a_pattern_anchored_at_the_start_matches_below_the_first_line() {
    let mut session = Session::new(100);
    session.command("x", &["building", "Deployed"], 0);
    session.timeline.set_triggers(triggers(
        "[[trigger]]\nname = \"d\"\npattern = \"^Deployed\"\nregex = true\nhighlight = \"match\"\n",
    ));
    let view = rows(&session);
    assert_eq!(
        spans(&mut session, &view),
        [(
            RowSource::Output(BlockId(0)),
            (1, 0),
            (1, 7),
            TriggerColor::Yellow
        )]
    );
}
