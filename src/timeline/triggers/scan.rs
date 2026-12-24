//! The output of the running command searched as it arrives, for the actions of the
//! triggers that happen once: notifications and bookmarks.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Term, TermMode};

use crate::search;
use crate::timeline::{PaneNotice, Phase, Timeline};

/// Characters of the line a notification shows, at most.
const LINE_LIMIT: usize = 200;

impl Timeline {
    /// Searches the screen of the running command down to the cursor, its line
    /// included: a password prompt ends with no newline. Called after each read.
    /// Nothing at the prompt or on the alternate screen. A match of replayed output
    /// uses up its trigger without any action: it happened when first written.
    pub fn scan_triggers<L>(&mut self, term: &Term<L>) {
        if self.current.phase != Phase::Running || term.mode().contains(TermMode::ALT_SCREEN) {
            return;
        }
        let cursor = term.grid().cursor.point.line;
        self.scan_lines(
            term,
            term.line_search_left(Point::new(Line(0), Column(0))),
            term.line_search_right(Point::new(cursor, term.last_column())),
        );
    }

    /// Searches the whole output of the command that ends, history included, for the
    /// lines that left the screen between two reads.
    pub(in crate::timeline) fn scan_output_triggers<L>(&mut self, term: &Term<L>) {
        self.scan_lines(
            term,
            Point::new(term.topmost_line(), Column(0)),
            Point::new(term.bottommost_line(), term.last_column()),
        );
    }

    fn scan_lines<L>(&mut self, term: &Term<L>, start: Point, end: Point) {
        let mut bookmark = None;
        for trigger in &mut self.triggers.list {
            if !(trigger.notify || trigger.bookmark) || self.current.fired.contains(&trigger.id) {
                continue;
            }
            let Some(found) = search::find_first(term, &mut trigger.search, start, end) else {
                continue;
            };
            self.current.fired.insert(trigger.id);
            if self.replaying {
                continue;
            }
            // The first of the file names the bookmark.
            if trigger.bookmark {
                bookmark.get_or_insert_with(|| trigger.name.clone());
            }
            if !trigger.notify {
                continue;
            }
            let line = term.bounds_to_string(
                term.line_search_left(*found.start()),
                term.line_search_right(*found.end()),
            );
            self.current.triggered = true;
            self.notices.push(PaneNotice::Trigger {
                name: trigger.name.clone(),
                line: line.trim().chars().take(LINE_LIMIT).collect(),
            });
        }
        if let Some(name) = bookmark {
            self.bookmark_current(&name);
        }
    }

    /// Marks the running command with the name of a trigger. A bookmark already named
    /// is left as it is.
    fn bookmark_current(&mut self, name: &str) {
        let id = self.current.id;
        if self.bookmark(id).is_none_or(|mark| mark.name.is_none()) {
            self.name_bookmark(id, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::timeline::BlockId;
    use crate::timeline::testing::{Session, end, start};
    use crate::timeline::triggers::Triggers;

    const BOOM: &str = "[[trigger]]\nname = \"t\"\npattern = \"boom\"\nnotify = true\n";

    fn triggers(text: &str) -> Triggers {
        let (configs, errors) = crate::config::parse_triggers(text);
        assert_eq!(errors, Vec::new());
        Triggers::default().updated(&configs, Lang::EnUs)
    }

    fn session(text: &str) -> Session {
        let mut session = Session::new(100);
        session.timeline.set_triggers(triggers(text));
        session
    }

    /// Feeds `bytes` as one read, then scans.
    fn read(session: &mut Session, bytes: &str) {
        session.feed(bytes);
        session.timeline.scan_triggers(&session.term);
    }

    /// The lines of the trigger notices queued.
    fn lines(session: &mut Session) -> Vec<String> {
        session
            .timeline
            .take_notices()
            .into_iter()
            .filter_map(|notice| match notice {
                PaneNotice::Trigger { line, .. } => Some(line),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn only_the_first_match_of_a_command_is_notified() {
        let mut session = session(BOOM);
        read(&mut session, &start("a"));
        read(&mut session, "  boom one\r\nboom two\r\n");
        assert_eq!(lines(&mut session), ["boom one"]);
        read(&mut session, "boom three\r\n");
        read(&mut session, &end(0));
        assert_eq!(lines(&mut session), [""; 0]);
        // The next command has its own.
        read(&mut session, &start("b"));
        read(&mut session, "boom\r\n");
        assert_eq!(lines(&mut session), ["boom"]);
    }

    #[test]
    fn a_prompt_without_a_newline_is_notified_at_once() {
        let mut session = session("[[trigger]]\npreset = \"password\"\n");
        read(&mut session, &start("sudo ls"));
        read(&mut session, "Password: ");
        assert_eq!(lines(&mut session), ["Password:"]);
    }

    #[test]
    fn a_line_gone_to_the_history_between_two_reads_is_caught_at_the_end() {
        let mut session = session(BOOM);
        read(&mut session, &start("a"));
        read(&mut session, &format!("boom\r\n{}", "x\r\n".repeat(20)));
        assert_eq!(lines(&mut session), [""; 0]);
        read(&mut session, &end(0));
        assert_eq!(lines(&mut session), ["boom"]);
    }

    #[test]
    fn a_wrapped_line_is_notified_whole_and_shortened() {
        let mut session = session(BOOM);
        read(&mut session, &start("a"));
        read(&mut session, &format!("{}boom", "a".repeat(30)));
        assert_eq!(lines(&mut session), [format!("{}boom", "a".repeat(30))]);
        read(&mut session, &end(0));
        read(&mut session, &start("b"));
        read(&mut session, &format!("boom{}", "b".repeat(300)));
        assert_eq!(lines(&mut session)[0].chars().count(), LINE_LIMIT);
    }

    #[test]
    fn nothing_is_notified_at_the_prompt_nor_on_the_alternate_screen() {
        let mut session = session(BOOM);
        read(&mut session, "$ echo boom");
        assert_eq!(lines(&mut session), [""; 0]);
        read(&mut session, &format!("\r\n{}\x1b[?1049hboom", start("a")));
        assert_eq!(lines(&mut session), [""; 0]);
    }

    #[test]
    fn replayed_matches_use_up_their_trigger_without_a_notice() {
        let mut session = session(BOOM);
        session.timeline.set_replaying(true);
        read(&mut session, &start("a"));
        read(&mut session, "boom\r\n");
        session.timeline.set_replaying(false);
        read(&mut session, "boom\r\n");
        assert_eq!(lines(&mut session), [""; 0]);
    }

    const MARK: &str = "[[trigger]]\nname = \"mark\"\npattern = \"boom\"\nbookmark = true\n";

    /// The name of the bookmark of the running command: `None` when unmarked.
    fn mark(session: &Session) -> Option<Option<String>> {
        let id = session.timeline.current().id;
        session.timeline.bookmark(id).map(|mark| mark.name.clone())
    }

    fn named(name: &str) -> Option<Option<String>> {
        Some(Some(name.to_owned()))
    }

    #[test]
    fn a_match_bookmarks_the_block_with_the_name_of_the_trigger() {
        let mut session = session(MARK);
        read(&mut session, &start("a"));
        read(&mut session, "ok\r\n");
        assert_eq!(mark(&session), None);
        read(&mut session, "boom\r\n");
        assert_eq!(mark(&session), named("mark"));
        assert_eq!(lines(&mut session), [""; 0]);
        assert!(session.timeline.take_keep().is_some());
        read(&mut session, &end(0));
        assert!(session.timeline.bookmark(BlockId(0)).is_some());
    }

    #[test]
    fn a_match_caught_at_the_end_bookmarks_the_finished_block() {
        let mut session = session(MARK);
        read(&mut session, &start("a"));
        read(&mut session, &format!("boom\r\n{}", "x\r\n".repeat(20)));
        read(&mut session, &end(0));
        let bookmark = session.timeline.bookmark(BlockId(0)).expect("marked");
        assert_eq!(bookmark.name.as_deref(), Some("mark"));
    }

    #[test]
    fn a_trigger_names_an_unnamed_bookmark_and_keeps_a_named_one() {
        let mut session = session(MARK);
        read(&mut session, &start("a"));
        let id = session.timeline.current().id;
        session.timeline.add_bookmark(id);
        read(&mut session, "boom\r\n");
        assert_eq!(mark(&session), named("mark"));
        read(&mut session, &end(0));
        read(&mut session, &start("b"));
        let id = session.timeline.current().id;
        session.timeline.name_bookmark(id, "mine");
        read(&mut session, "boom\r\n");
        assert_eq!(mark(&session), named("mine"));
    }

    #[test]
    fn a_removed_bookmark_is_not_set_again() {
        let mut session = session(MARK);
        read(&mut session, &start("a"));
        read(&mut session, "boom\r\n");
        let id = session.timeline.current().id;
        session.timeline.remove_bookmark(id);
        read(&mut session, "boom\r\n");
        assert_eq!(mark(&session), None);
        read(&mut session, &end(0));
        assert_eq!(session.timeline.bookmark(id), None);
    }

    #[test]
    fn replayed_output_is_not_bookmarked() {
        let mut session = session(MARK);
        session.timeline.set_replaying(true);
        read(&mut session, &start("a"));
        read(&mut session, "boom\r\n");
        session.timeline.set_replaying(false);
        read(&mut session, "boom\r\n");
        assert_eq!(mark(&session), None);
    }

    #[test]
    fn the_first_trigger_of_the_file_names_the_bookmark_and_both_actions_run() {
        let text = format!(
            "{MARK}notify = true\n{}",
            MARK.replace("\"mark\"", "\"other\"")
        );
        let mut session = session(&text);
        read(&mut session, &start("a"));
        read(&mut session, "boom\r\n");
        assert_eq!(mark(&session), named("mark"));
        assert_eq!(lines(&mut session), ["boom"]);
    }

    #[test]
    fn a_trigger_without_notification_is_not_scanned_and_a_reload_keeps_what_fired() {
        let mut session =
            session("[[trigger]]\nname = \"h\"\npattern = \"boom\"\nhighlight = \"line\"\n");
        read(&mut session, &start("a"));
        read(&mut session, "boom\r\n");
        assert_eq!(lines(&mut session), [""; 0]);
        session.timeline.set_triggers(triggers(BOOM));
        read(&mut session, "x");
        assert_eq!(lines(&mut session), ["boom"]);
        session.timeline.set_triggers(triggers(BOOM));
        read(&mut session, "x");
        assert_eq!(lines(&mut session), [""; 0]);
    }

    #[test]
    fn the_end_of_a_command_tells_whether_a_trigger_notified_it() {
        let mut session = session(BOOM);
        let mut ends = Vec::new();
        for output in ["boom\r\n", "calm\r\n"] {
            read(&mut session, &start("a"));
            read(&mut session, output);
            read(&mut session, &end(0));
            ends.extend(session.timeline.take_notices().into_iter().filter_map(
                |notice| match notice {
                    PaneNotice::CommandFinished { triggered, .. } => Some(triggered),
                    _ => None,
                },
            ));
        }
        assert_eq!(ends, [true, false]);
    }
}
