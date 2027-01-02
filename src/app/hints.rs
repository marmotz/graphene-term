//! Hint mode of a session: entering it, its keys, its action menu and what the menu
//! does with the chosen targets.
//!
//! The mode itself, its labels and its keys are in [`crate::terminal::hints`].

use crate::i18n::ActionMsg;
use std::time::{Duration, Instant};

use winit::event::KeyEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::config::HintsConfig;
use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::platform::opener;
use crate::renderer::UiFont;
use crate::renderer::chrome::context_menu::{Command, HintAction, Item};
use crate::renderer::chrome::tip;
use crate::renderer::frame::Frame;
use crate::renderer::frame::redact::FrameText;
use crate::renderer::graphics;
use crate::terminal::PaneId;
use crate::terminal::hints::{self, HintKey, HintMode, HintOutcome, Kind, Phase};
use crate::terminal::layout::{GridLayout, Rect};
use crate::terminal::links::{self, Link, Verdict};
use crate::terminal::pane;
use crate::terminal::path_lookup::{self, BatchKey, FoundPath};
use crate::timeline::triggers::highlights;
use crate::timeline::view::{RowSource, ViewRow};

use super::{Overlay, Session, redraw};

pub(super) use crate::terminal::hints::{Detection, Target};

/// How long the labels wait for the paths on screen to be checked.
const PATH_WAIT: Duration = Duration::from_millis(150);

/// How long the help takes to appear: a short flash, then its text.
const HELP_FADE: Duration = Duration::from_millis(300);

/// Time between two steps of the appearance of the help.
const HELP_FRAME: Duration = Duration::from_millis(16);

/// The settings of the hint mode, and what a session keeps of the mode in progress.
#[derive(Default)]
pub(super) struct HintState {
    /// The `[hints]` settings, taken by the next hint mode.
    pub(super) config: HintsConfig,
    /// Number of the last entry in the hint mode, which keys its path lookup.
    entries: u64,
    /// What the hint mode waiting for its paths read from the screen.
    lookup: Option<(BatchKey, Detection)>,
    /// The pane and targets of the open action menu of the hint mode.
    pub(super) menu: Option<(PaneId, Vec<Target>)>,
    /// When the help of the hint mode started to appear.
    help_since: Option<Instant>,
    /// Whether that appearance still redraws.
    help_fading: bool,
}

impl HintState {
    /// The state of a session with no hint mode yet, with the settings `config`.
    pub(super) fn new(config: HintsConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// The key of the path lookup of a new entry in the mode, in the pane `pane`.
    fn next_key(&mut self, pane: PaneId) -> BatchKey {
        self.entries += 1;
        BatchKey {
            pane,
            entry: self.entries,
        }
    }

    /// Whether the mode waits for the paths looked up under `key`.
    fn waits_for(&self, key: BatchKey) -> bool {
        self.lookup
            .as_ref()
            .is_some_and(|(waited, _)| *waited == key)
    }
}

impl Session {
    /// The lines of the help to draw over the tab bar `bar`, when the active pane is in
    /// the hint mode.
    pub(super) fn hint_help(&mut self, bar: Rect) -> Option<(Vec<String>, f32)> {
        let pane = self.workspace.pane(self.workspace.active_pane_id()?)?;
        if matches!(pane.hints.as_ref()?.phase(), Phase::Waiting { .. }) {
            return None;
        }
        let checked = pane.hints.as_ref()?.checked();
        let msg = if checked == 0 {
            Msg::Terminal(TerminalMsg::HintHelp)
        } else {
            Msg::Terminal(TerminalMsg::HintChecked { count: checked })
        };
        let text = i18n::text(self.lang, &msg).to_string();
        let fade = self.help_fade(Instant::now());
        if bar.width >= bar.height {
            return Some((vec![text], fade));
        }
        let width = bar.width - 2.0 * self.ui_metrics(UiFont::Chrome).padding();
        let renderer = &mut self.renderer;
        let lines = tip::wrap(&text, width, |line| {
            renderer.ui_text_width(UiFont::Chrome, line)
        });
        Some((lines, fade))
    }

    /// How far the help has appeared at `now`, from 0 to 1; starts its appearance.
    fn help_fade(&mut self, now: Instant) -> f32 {
        if self.effects.reduced_motion() {
            return 1.0;
        }
        let since = *self.hints.help_since.get_or_insert_with(|| {
            self.hints.help_fading = true;
            now
        });
        (now.duration_since(since).as_secs_f32() / HELP_FADE.as_secs_f32()).min(1.0)
    }

    /// Freezes the screen of the active pane and labels its targets. Nothing happens
    /// with nothing to label.
    pub(super) fn open_hints(&mut self) {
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
        let key = self.hints.next_key(id);
        self.tips.hints_entered();
        let (mode, lookup) = {
            // Lock order: `term`, then `timeline`.
            let term = pane.terminal.term.lock();
            let mut timeline = pane::lock(&pane.terminal.timeline);
            let rows = pane::shown_rows(&pane.anchor, &term, &mut timeline);
            let detection = hints::detect(
                &timeline,
                &*term,
                &rows,
                &self.hints.config.patterns,
                |source, lines| {
                    path_lookup::words(
                        &term,
                        &timeline,
                        source,
                        lines,
                        || pane.terminal.foreground_program(),
                        || pane.terminal.local_dir(),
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
            let found = highlights::highlights(&mut timeline, &rows, &term);
            frame.highlight_triggers(&rows, &found, &palette);
            if let Some(search) = &pane.search {
                let (matches, current) =
                    redraw::search_highlights(search, &rows, &timeline, &*term);
                frame.highlight_matches(&rows, &matches, current, &palette.ui);
            }
            // Read now: the terminal moves on under the frozen frame.
            let text = FrameText::read(&rows, &timeline, &*term);
            // Before the hint mode dims the text out of its targets.
            if let Some(ratio) = self.theme.minimum_contrast.ratio() {
                frame.ensure_contrast(ratio);
            }
            if paths {
                let deadline = Instant::now() + PATH_WAIT;
                let mode = HintMode::waiting(frame, text, rows, targets, deadline);
                (mode, Some(detection))
            } else {
                (HintMode::new(frame, text, rows, targets), None)
            }
        };
        if let Some(detection) = &lookup {
            self.lookup.find_all(key, detection.words().to_vec());
        }
        self.hints.lookup = lookup.map(|detection| (key, detection));
        self.clear_composition();
        self.hover.link = None;
        if let Some(pane) = self.workspace.pane_mut(id) {
            pane.hints = Some(mode);
        }
        // A new mode starts at the revision of the previous one.
        self.frames.retain(|pane| pane != id);
        self.window.request_redraw();
    }

    /// The answer of the lookup thread: dropped unless it is the one still waited for.
    pub(super) fn paths_found(&mut self, key: BatchKey, files: &[(RowSource, FoundPath)]) {
        if self.hints.waits_for(key) {
            self.label_hints(files);
        }
    }

    /// Moves the appearance of the help on, and puts the labels without the paths once
    /// their wait is over. Returns when to come back.
    pub(super) fn hint_tick(&mut self, now: Instant) -> Option<Instant> {
        // One more draw at the end of the appearance, to show it complete.
        let step = self
            .hints
            .help_since
            .filter(|_| self.hints.help_fading)
            .map(|since| {
                self.window.request_redraw();
                self.hints.help_fading = now < since + HELP_FADE;
                now + HELP_FRAME
            });
        let wait = self.path_wait_tick(now);
        step.into_iter().chain(wait).min()
    }

    /// Puts the labels without the paths once their wait is over. Returns when it is.
    fn path_wait_tick(&mut self, now: Instant) -> Option<Instant> {
        let (key, _) = self.hints.lookup.as_ref()?;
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
        let Some((key, detection)) = self.hints.lookup.take() else {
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
        self.hints.lookup = None;
        self.hints.help_since = None;
        self.hints.help_fading = false;
        let mut closed = false;
        for (_, pane) in self.workspace.panes_mut() {
            closed |= pane.hints.take().is_some();
        }
        if self.hints.menu.take().is_some() && matches!(self.overlay, Some(Overlay::Menu(_))) {
            self.overlay = None;
            self.update_pointer();
            closed = true;
        }
        if closed {
            self.window.request_redraw();
        }
    }

    /// Leaves the mode of a pane that is no longer the one typed in: another pane or
    /// tab has the focus, or the pane was closed or resized.
    pub(super) fn sync_hints(&mut self) {
        let shown = self.workspace.active_pane_id();
        let mut stray = false;
        let mut menu_has_mode = false;
        for (_, pane) in self.workspace.panes_mut() {
            if pane.hints.is_none() {
                continue;
            }
            stray |= Some(pane.id) != shown;
            menu_has_mode |= self
                .hints
                .menu
                .as_ref()
                .is_some_and(|(id, _)| *id == pane.id);
        }
        if stray || (self.hints.menu.is_some() && !menu_has_mode) {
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
        let Some(id) = self.hints.menu.as_ref().map(|&(id, _)| id) else {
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
                if self.hints.menu.take().is_some() {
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
        // Under the label just typed, or the first target without one.
        let anchored = mode.chosen().unwrap_or(first);
        let anchor = menu_anchor(&pane.layout, &mode.rows, anchored);
        let items = menu_items(
            &targets,
            opener::hostname().as_deref(),
            |source, link| pane.blocks_link(source, link),
            mode.can_check(),
            self.lang,
        );
        let mut menu = self.new_menu(anchor, items);
        // `Enter` copies.
        menu.hovered = Some(0);
        self.hints.menu = Some((id, targets));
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
        if action == HintAction::Check {
            self.send_hint_key(id, HintKey::Space);
            return;
        }
        self.close_hints();
        match action {
            HintAction::Copy => {
                let text = joined_text(targets);
                self.set_clipboard(Some(text.clone()));
                self.set_primary(text);
            }
            HintAction::Open => {
                let links = targets
                    .iter()
                    .filter_map(|target| Some((target.source, link_of(target)?)))
                    .collect();
                self.follow_links(id, links);
            }
            HintAction::Check => {}
            // The active pane only, even while input is broadcast.
            HintAction::Insert => {
                let text = joined_text(targets);
                if self.accept_untyped(&text) {
                    self.paste_external(text, vec![id]);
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

/// The entries of the menu for `targets`: "Open" only when none of them is refused on
/// the host `hostname`, nor `blocked` where it is shown.
fn menu_items(
    targets: &[Target],
    hostname: Option<&str>,
    blocked: impl Fn(RowSource, &Link) -> bool,
    checkable: bool,
    lang: Lang,
) -> Vec<Item> {
    let entry = |label: Msg, accelerator: char, action: HintAction| Item::Entry {
        label: i18n::text(lang, &label),
        shortcut: None,
        accelerator: Some(accelerator),
        enabled: true,
        command: Command::Hint(action),
    };
    let openable = targets.iter().all(|target| {
        link_of(target).is_some_and(|link| {
            !matches!(links::may_open(&link, hostname), Verdict::Refuse(_))
                && !blocked(target.source, &link)
        })
    });
    let mut items = vec![entry(Msg::Action(ActionMsg::Copy), 'c', HintAction::Copy)];
    if openable {
        items.push(entry(
            Msg::Action(ActionMsg::HintOpen),
            'o',
            HintAction::Open,
        ));
    }
    items.push(entry(
        Msg::Action(ActionMsg::HintInsert),
        'i',
        HintAction::Insert,
    ));
    if checkable {
        items.push(Item::Entry {
            label: i18n::text(lang, &Msg::Action(ActionMsg::HintCheck)),
            shortcut: Some("Space".to_owned()),
            accelerator: None,
            enabled: true,
            command: Command::Hint(HintAction::Check),
        });
    }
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
mod tests;
