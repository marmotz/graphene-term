//! Hint mode of a session: entering it, its keys, its action menu and what the menu
//! does with the chosen targets.
//!
//! The mode itself, its labels and its keys are in [`crate::terminal::hints`].

use std::time::{Duration, Instant};

use winit::event::KeyEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::i18n::{self, Lang, Msg};
use crate::platform::opener;
use crate::renderer::UiFont;
use crate::renderer::chrome::context_menu::{Command, ContextMenu, HintAction, Item};
use crate::renderer::chrome::pane_bar;
use crate::renderer::frame::Frame;
use crate::renderer::graphics;
use crate::terminal::PaneId;
use crate::terminal::hints::{self, HintKey, HintLabel, HintMode, HintOutcome, Kind, Phase};
use crate::terminal::layout::{GridLayout, Rect};
use crate::terminal::links::{self, Link};
use crate::terminal::pane;
use crate::terminal::path_lookup::{self, BatchKey, FoundPath};
use crate::timeline::view::{RowSource, ViewRow};
use crate::workspace::tree::Layout;

use super::{Overlay, Session, redraw};

pub(super) use crate::terminal::hints::{Detection, Target};

/// How long the labels wait for the paths on screen to be checked.
const PATH_WAIT: Duration = Duration::from_millis(150);

/// Rows at the bottom of a pane that its help would cover.
const HELP_ROWS: usize = 2;

impl Session {
    /// Where the panes of `layout` in the hint mode show its help: the area of their
    /// rows, and whether the help is at its top.
    pub(super) fn hint_bars(&mut self, layout: &Layout) -> Vec<(Rect, bool)> {
        let metrics = self.ui_metrics(UiFont::Chrome);
        layout
            .panes
            .iter()
            .filter_map(|&(id, rect)| {
                let mode = self.workspace.pane(id)?.hints.as_ref()?;
                if matches!(mode.phase(), Phase::Waiting { .. }) {
                    return None;
                }
                let (_, content) = pane_bar::split(rect, metrics);
                Some((content, help_at_top(&mode.rows, &mode.view().labels)))
            })
            .collect()
    }

    /// Freezes the screen of the active pane and labels its targets. Nothing happens in
    /// the settings tab, or with nothing to label.
    pub(super) fn open_hints(&mut self) {
        if self.settings_shown() {
            return;
        }
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        let palette = self
            .appearances
            .of_layers(&pane.rule_profiles, pane.profile.as_deref())
            .palette;
        self.hint_entries += 1;
        let key = BatchKey {
            pane: id,
            entry: self.hint_entries,
        };
        let (mode, lookup) = {
            // Lock order: `term`, then `timeline`.
            let term = pane.terminal.term.lock();
            let mut timeline = pane::lock(&pane.terminal.timeline);
            let rows = pane::shown_rows(&pane.anchor, &term, &mut timeline);
            let detection = hints::detect(
                &timeline,
                &*term,
                &rows,
                &self.hints.patterns,
                |source, lines| {
                    path_lookup::words(
                        &term,
                        &timeline,
                        source,
                        lines,
                        || pane.terminal.foreground_program(),
                        || pane.terminal.title_dir(),
                    )
                },
            );
            let paths = !detection.words().is_empty();
            let targets = if paths {
                Vec::new()
            } else {
                detection.targets(&[])
            };
            if !paths && targets.is_empty() {
                return;
            }
            let mut frame = Frame::capture(
                &*term,
                &timeline,
                &rows,
                &palette,
                true,
                false,
                &pane.block_selection,
            );
            frame.attach_images(&graphics::lock(&pane.terminal.images));
            if let Some(search) = &pane.search {
                let (matches, current) = redraw::search_highlights(search, &rows, &*term);
                frame.highlight_matches(&rows, &matches, current, &palette.ui);
            }
            let alphabet = &self.hints.alphabet;
            if paths {
                let deadline = Instant::now() + PATH_WAIT;
                let mode = HintMode::waiting(frame, rows, targets, alphabet, deadline);
                (mode, Some(detection))
            } else {
                (HintMode::new(frame, rows, targets, alphabet), None)
            }
        };
        if let Some(detection) = &lookup {
            self.lookup.find_all(key, detection.words().to_vec());
        }
        self.hint_lookup = lookup.map(|detection| (key, detection));
        self.clear_composition();
        self.hovered_link = None;
        if let Some(pane) = self.workspace.pane_mut(id) {
            pane.hints = Some(mode);
        }
        // A new mode starts at the revision of the previous one.
        self.frames.retain(|pane| pane != id);
        self.window.request_redraw();
    }

    /// The answer of the lookup thread: dropped unless it is the one still waited for.
    pub(super) fn paths_found(&mut self, key: BatchKey, files: &[(RowSource, FoundPath)]) {
        if self
            .hint_lookup
            .as_ref()
            .is_some_and(|(waited, _)| *waited == key)
        {
            self.label_hints(files);
        }
    }

    /// Puts the labels without the paths once the wait is over. Returns when it is.
    pub(super) fn hint_tick(&mut self, now: Instant) -> Option<Instant> {
        let (key, _) = self.hint_lookup.as_ref()?;
        let phase = self.workspace.pane(key.pane)?.hints.as_ref()?.phase();
        let Phase::Waiting { deadline } = phase else {
            return None;
        };
        if now < deadline {
            return Some(deadline);
        }
        self.label_hints(&[]);
        None
    }

    /// Ends the wait of the mode, `files` being the paths that exist.
    fn label_hints(&mut self, files: &[(RowSource, FoundPath)]) {
        let Some((key, detection)) = self.hint_lookup.take() else {
            return;
        };
        let Some(mode) = self
            .workspace
            .pane_mut(key.pane)
            .and_then(|pane| pane.hints.as_mut())
        else {
            return;
        };
        let outcome = mode.resolve(detection.targets(files));
        self.apply_hint_outcome(key.pane, outcome);
    }

    /// Leaves the hint mode without acting, with its menu.
    pub(super) fn close_hints(&mut self) {
        self.hint_lookup = None;
        let mut closed = false;
        for (_, pane) in self.workspace.panes_mut() {
            closed |= pane.hints.take().is_some();
        }
        if self.hint_menu.take().is_some() && matches!(self.overlay, Some(Overlay::Menu(_))) {
            self.overlay = None;
            self.update_pointer();
            closed = true;
        }
        if closed {
            self.window.request_redraw();
        }
    }

    /// Leaves the mode of a pane that is no longer the one typed in: another pane or
    /// tab has the focus, the settings are shown, or the pane was closed or resized.
    pub(super) fn sync_hints(&mut self) {
        let shown = if self.settings_shown() {
            None
        } else {
            self.workspace.active_pane_id()
        };
        let mut stray = false;
        let mut menu_has_mode = false;
        for (_, pane) in self.workspace.panes_mut() {
            if pane.hints.is_none() {
                continue;
            }
            stray |= Some(pane.id) != shown;
            menu_has_mode |= self
                .hint_menu
                .as_ref()
                .is_some_and(|(id, _)| *id == pane.id);
        }
        if stray || (self.hint_menu.is_some() && !menu_has_mode) {
            self.close_hints();
        }
    }

    /// Gives the key to the hint mode of the active pane. Returns whether it is on, in
    /// which case the key goes nowhere else.
    pub(super) fn hint_press(&mut self, event: &KeyEvent) -> bool {
        let Some(id) = self.workspace.active_pane_id() else {
            return false;
        };
        if !self
            .workspace
            .pane(id)
            .is_some_and(|pane| pane.hints.is_some())
        {
            return false;
        }
        // A held key would type a label, then choose in its menu.
        if !event.repeat
            && let Some(key) = hint_key(&event.logical_key, self.modifiers)
        {
            self.send_hint_key(id, key);
        }
        true
    }

    /// The keys of the open menu of the hint mode that are not the menu's: `Space`
    /// checks the target, a held key does nothing. Returns whether the key was taken.
    pub(super) fn hint_menu_key(&mut self, event: &KeyEvent) -> bool {
        let Some(id) = self.hint_menu.as_ref().map(|&(id, _)| id) else {
            return false;
        };
        if event.repeat {
            return matches!(event.logical_key, Key::Character(_));
        }
        if hint_key(&event.logical_key, self.modifiers) != Some(HintKey::Space) {
            return false;
        }
        self.send_hint_key(id, HintKey::Space);
        true
    }

    fn send_hint_key(&mut self, id: PaneId, key: HintKey) {
        let Some(mode) = self
            .workspace
            .pane_mut(id)
            .and_then(|pane| pane.hints.as_mut())
        else {
            return;
        };
        let outcome = mode.key(key);
        self.apply_hint_outcome(id, outcome);
    }

    fn apply_hint_outcome(&mut self, id: PaneId, outcome: HintOutcome) {
        match outcome {
            HintOutcome::None => {}
            HintOutcome::OpenMenu(targets) => self.open_hint_menu(id, targets),
            // Keys replayed after the wait may close a menu that was never opened.
            HintOutcome::CloseMenu => {
                if self.hint_menu.take().is_some() {
                    self.overlay = None;
                    self.update_pointer();
                }
            }
            HintOutcome::Close => self.close_hints(),
        }
        self.window.request_redraw();
    }

    /// Opens the action menu under the first of `targets`.
    fn open_hint_menu(&mut self, id: PaneId, targets: Vec<Target>) {
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        let (Some(mode), Some(first)) = (&pane.hints, targets.first()) else {
            return;
        };
        let anchor = menu_anchor(&pane.layout, &mode.rows, first);
        let items = menu_items(&targets, opener::hostname().as_deref(), self.lang);
        let mut menu = ContextMenu::new(anchor, items);
        // `Enter` copies.
        menu.hovered = Some(0);
        self.hint_menu = Some((id, targets));
        self.overlay = Some(Overlay::Menu(menu));
        self.update_pointer();
    }

    /// The menu was closed without choosing: back to the labels.
    pub(super) fn back_to_hints(&mut self, id: PaneId) {
        if let Some(mode) = self
            .workspace
            .pane_mut(id)
            .and_then(|pane| pane.hints.as_mut())
        {
            mode.back();
        }
    }

    /// Leaves the mode and does `action` with `targets`, shown by the pane `id`.
    pub(super) fn run_hint_action(&mut self, id: PaneId, action: HintAction, targets: &[Target]) {
        self.close_hints();
        match action {
            HintAction::Copy => {
                let text = joined_text(targets);
                self.set_clipboard(Some(text.clone()));
                self.set_primary(text);
            }
            HintAction::Open => {
                for target in targets {
                    if let Some(link) = link_of(target) {
                        self.open_link(id, target.source, link);
                    }
                }
            }
            // The active pane only, even while input is broadcast.
            HintAction::Insert => {
                if let Some(pane) = self.workspace.pane_mut(id) {
                    pane.send_paste(&joined_text(targets));
                }
            }
        }
    }
}

/// The key as the hint mode reads it; `None` for a key it has no use for, and for a
/// shortcut held with `Ctrl`, `Alt` or `Super`, `Escape` aside.
fn hint_key(key: &Key, modifiers: ModifiersState) -> Option<HintKey> {
    if *key == Key::Named(NamedKey::Escape) {
        return Some(HintKey::Escape);
    }
    if modifiers.control_key() || modifiers.alt_key() || modifiers.super_key() {
        return None;
    }
    match key {
        Key::Named(NamedKey::Space) => Some(HintKey::Space),
        Key::Named(NamedKey::Backspace) => Some(HintKey::Backspace),
        Key::Named(NamedKey::Enter) => Some(HintKey::Enter),
        Key::Character(text) => match text.chars().next()? {
            ' ' => Some(HintKey::Space),
            letter => Some(HintKey::Char(letter)),
        },
        _ => None,
    }
}

/// What a click would open for `target`; `None` for a target that is only text.
fn link_of(target: &Target) -> Option<Link> {
    let (link, explicit) = match &target.kind {
        Kind::Explicit { uri } => (links::Target::Uri(uri.clone()), true),
        Kind::Url => (links::Target::Uri(target.text.clone()), false),
        Kind::Path { path, line, column } => (
            links::Target::File {
                path: path.clone(),
                line: *line,
                column: *column,
            },
            false,
        ),
        Kind::Pattern(_) | Kind::Uuid | Kind::Ip | Kind::Hash | Kind::Number => return None,
    };
    Some(Link {
        range: target.range.clone(),
        target: link,
        explicit,
    })
}

/// The entries of the menu for `targets`: "Open" only when all of them may be opened on
/// the host `hostname`.
fn menu_items(targets: &[Target], hostname: Option<&str>, lang: Lang) -> Vec<Item> {
    let entry = |label: Msg, accelerator: char, action: HintAction| Item::Entry {
        label: i18n::text(lang, &label),
        shortcut: None,
        accelerator: Some(accelerator),
        enabled: true,
        command: Command::Hint(action),
    };
    let openable = targets
        .iter()
        .all(|target| link_of(target).is_some_and(|link| links::may_open(&link, hostname)));
    let mut items = vec![entry(Msg::Copy, 'c', HintAction::Copy)];
    if openable {
        items.push(entry(Msg::HintOpen, 'o', HintAction::Open));
    }
    items.push(entry(Msg::HintInsert, 'i', HintAction::Insert));
    items
}

/// The texts of `targets` joined by a space, to copy or insert them.
fn joined_text(targets: &[Target]) -> String {
    targets
        .iter()
        .map(|target| target.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where the menu goes: under the first cell of `target` shown by `rows`.
/// Whether the help of the mode goes to the top of the pane, a label being in the last
/// rows of `rows`, under where the help would be.
fn help_at_top(rows: &[ViewRow], labels: &[HintLabel]) -> bool {
    let bottom = &rows[rows.len().saturating_sub(HELP_ROWS)..];
    bottom.iter().any(|row| {
        labels.iter().any(|hint| {
            row.source == hint.source
                && row.line >= hint.range.start().line
                && row.line <= hint.range.end().line
        })
    })
}

fn menu_anchor(layout: &GridLayout, rows: &[ViewRow], target: &Target) -> (f32, f32) {
    let (start, end) = (*target.range.start(), *target.range.end());
    let Some(row) = rows
        .iter()
        .find(|row| row.source == target.source && row.line >= start.line && row.line <= end.line)
    else {
        return (layout.cell_x(0), layout.row_top(0));
    };
    let column = if row.line == start.line {
        start.column.0
    } else {
        0
    };
    (
        layout.cell_x(column),
        layout.row_top(row.top) + layout.cell.height,
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use alacritty_terminal::index::{Column, Line, Point};

    use super::*;
    use crate::terminal::layout::CellSize;
    use crate::timeline::view::RowSource;

    fn target(text: &str, kind: Kind) -> Target {
        Target {
            source: RowSource::Live,
            range: Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(5)),
            text: text.to_owned(),
            kind,
        }
    }

    fn url(text: &str) -> Target {
        target(text, Kind::Url)
    }

    fn labels(items: &[Item]) -> Vec<(String, Option<char>)> {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Entry {
                    label, accelerator, ..
                } => Some((label.to_string(), *accelerator)),
                _ => None,
            })
            .collect()
    }

    fn actions(targets: &[Target]) -> Vec<Command> {
        menu_items(targets, Some("here"), Lang::EnUs)
            .into_iter()
            .filter_map(|item| match item {
                Item::Entry { command, .. } => Some(command),
                _ => None,
            })
            .collect()
    }

    const ALL: [Command; 3] = [
        Command::Hint(HintAction::Copy),
        Command::Hint(HintAction::Open),
        Command::Hint(HintAction::Insert),
    ];
    const NO_OPEN: [Command; 2] = [
        Command::Hint(HintAction::Copy),
        Command::Hint(HintAction::Insert),
    ];

    #[test]
    fn the_help_leaves_the_bottom_rows_to_their_labels() {
        let rows: Vec<_> = (0..5)
            .map(|line| ViewRow {
                source: RowSource::Live,
                block: None,
                line: Line(line),
                hidden: 0,
                top: 0,
                gap_before: false,
            })
            .collect();
        let label = |line| HintLabel {
            source: RowSource::Live,
            range: Point::new(Line(line), Column(0))..=Point::new(Line(line), Column(2)),
            label: Some("a".to_owned()),
            typed: 0,
            checked: false,
        };
        assert!(!help_at_top(&rows, &[label(2)]));
        assert!(help_at_top(&rows, &[label(2), label(4)]));
    }

    #[test]
    fn urls_and_links_are_offered_to_open() {
        let explicit = target(
            "the docs",
            Kind::Explicit {
                uri: "https://example.com".to_owned(),
            },
        );
        assert_eq!(actions(&[url("https://example.com"), explicit]), ALL);
        let items = menu_items(&[url("http://a.example")], None, Lang::EnUs);
        assert_eq!(
            labels(&items),
            [
                ("Copy".to_owned(), Some('c')),
                ("Open".to_owned(), Some('o')),
                ("Insert".to_owned(), Some('i')),
            ]
        );
    }

    #[test]
    fn open_needs_every_target_to_be_openable() {
        let number = target("4242", Kind::Number);
        assert_eq!(actions(&[url("https://example.com"), number]), NO_OPEN);
        let elsewhere = target(
            "file",
            Kind::Explicit {
                uri: "file://elsewhere/etc/passwd".to_owned(),
            },
        );
        assert_eq!(actions(&[elsewhere]), NO_OPEN);
    }

    #[test]
    fn paths_are_offered_to_open_with_their_position() {
        let path = target(
            "src/main.rs:12",
            Kind::Path {
                path: PathBuf::from("/work/src/main.rs"),
                line: Some(12),
                column: None,
            },
        );
        assert_eq!(actions(std::slice::from_ref(&path)), ALL);
        assert_eq!(
            link_of(&path).map(|link| link.target),
            Some(links::Target::File {
                path: PathBuf::from("/work/src/main.rs"),
                line: Some(12),
                column: None,
            })
        );
    }

    #[test]
    fn several_texts_are_joined_with_a_space() {
        assert_eq!(joined_text(&[url("a"), url("b")]), "a b");
        assert_eq!(joined_text(&[url("a")]), "a");
    }

    #[test]
    fn keys_are_read_without_their_shortcuts() {
        let letter = Key::Character("A".into());
        let none = ModifiersState::empty();
        assert_eq!(hint_key(&letter, none), Some(HintKey::Char('A')));
        assert_eq!(
            hint_key(&letter, ModifiersState::SHIFT),
            Some(HintKey::Char('A'))
        );
        assert_eq!(hint_key(&letter, ModifiersState::CONTROL), None);
        assert_eq!(
            hint_key(&Key::Named(NamedKey::Space), none),
            Some(HintKey::Space)
        );
        assert_eq!(
            hint_key(&Key::Named(NamedKey::Backspace), none),
            Some(HintKey::Backspace)
        );
        assert_eq!(
            hint_key(&Key::Named(NamedKey::Enter), none),
            Some(HintKey::Enter)
        );
        assert_eq!(
            hint_key(&Key::Named(NamedKey::Escape), ModifiersState::CONTROL),
            Some(HintKey::Escape)
        );
        assert_eq!(hint_key(&Key::Named(NamedKey::F1), none), None);
    }

    #[test]
    fn the_menu_goes_under_the_first_visible_cell_of_the_target() {
        let cell = CellSize {
            width: 10.0,
            height: 20.0,
        };
        let layout = GridLayout::new(Rect::from_size(400, 300), cell, 8.0);
        let row = |line: i32, top: u32| ViewRow {
            source: RowSource::Live,
            block: None,
            line: Line(line),
            hidden: 0,
            top,
            gap_before: false,
        };
        let both = [row(0, 0), row(1, 2)];
        assert_eq!(
            menu_anchor(&layout, &both, &url("a")),
            (layout.cell_x(3), layout.row_top(0) + 20.0)
        );
        // The start of a wrapped target is above the view.
        assert_eq!(
            menu_anchor(&layout, &both[1..], &url("a")),
            (layout.cell_x(0), layout.row_top(2) + 20.0)
        );
    }
}
