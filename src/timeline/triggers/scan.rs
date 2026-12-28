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
mod tests;
