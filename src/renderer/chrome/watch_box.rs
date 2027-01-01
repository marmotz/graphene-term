//! Box asking what to watch before a block runs on each file change (pure, no GPU
//! access): the watched directory and the patterns ignored besides `.gitignore`. Drawn
//! by egui in the common modal box.

use std::path::{Path, PathBuf};

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::config::profiles::expand_home;
use crate::i18n::{Msg, TerminalMsg};
use crate::input::line_edit::LineEdit;
use crate::input::platform::Platform;
use crate::terminal::PaneId;
use crate::terminal::watch::files::check_patterns;
use crate::timeline::BlockId;

/// The fields of the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchField {
    Directory,
    Patterns,
}

impl WatchField {
    fn other(self) -> Self {
        match self {
            Self::Directory => Self::Patterns,
            Self::Patterns => Self::Directory,
        }
    }
}

/// What a key asks of the open box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchOutcome {
    /// Close the box and run block `block` of pane `pane` on each change of `root`.
    Start {
        pane: PaneId,
        block: BlockId,
        root: PathBuf,
        patterns: Vec<String>,
    },
    /// Close the box and change nothing.
    Cancel,
}

/// The open box.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchBox {
    pane: PaneId,
    block: BlockId,
    /// What a relative directory starts from.
    base: Option<PathBuf>,
    home: Option<PathBuf>,
    directory: LineEdit,
    patterns: LineEdit,
    active: WatchField,
    /// Why the last `Enter` was refused, until a field is edited.
    error: Option<TerminalMsg>,
}

impl WatchBox {
    /// A box for block `block` of `pane`, offering to watch `directory`.
    pub fn new(
        pane: PaneId,
        block: BlockId,
        directory: Option<PathBuf>,
        home: Option<PathBuf>,
    ) -> Self {
        let text = directory
            .as_deref()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        Self {
            pane,
            block,
            base: directory,
            home,
            directory: LineEdit::with_selected(&text),
            patterns: LineEdit::multiline(),
            active: WatchField::Directory,
            error: None,
        }
    }

    pub fn pane(&self) -> PaneId {
        self.pane
    }

    pub fn field(&self, field: WatchField) -> &LineEdit {
        match field {
            WatchField::Directory => &self.directory,
            WatchField::Patterns => &self.patterns,
        }
    }

    /// The field which takes the typed text.
    pub fn active(&self) -> WatchField {
        self.active
    }

    /// Why the box refused to start.
    pub fn error(&self) -> Option<Msg> {
        self.error.clone().map(Msg::Terminal)
    }

    /// A click in `field`, at byte `at` of its text.
    pub fn click(&mut self, field: WatchField, at: usize) {
        self.active = field;
        self.field_mut().click(at);
    }

    /// Edits the active field with `edit`.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        if edit(self.field_mut()) {
            self.error = None;
        }
    }

    fn field_mut(&mut self) -> &mut LineEdit {
        match self.active {
            WatchField::Directory => &mut self.directory,
            WatchField::Patterns => &mut self.patterns,
        }
    }

    /// Handles a key: `Enter` starts, unless the directory does not exist or a pattern
    /// is invalid, `Escape` cancels and `Tab` changes the field. In the patterns, one per
    /// line, `Enter` adds a line and only `Ctrl+Enter` (`Cmd+Enter` on macOS) starts.
    /// The vertical arrows leave the directory field, and move between the lines of the
    /// patterns. The other keys edit the field. `None` while the box stays open.
    pub fn key(
        &mut self,
        key: &Key,
        text: Option<&str>,
        mods: ModifiersState,
        is_dir: impl Fn(&Path) -> bool,
    ) -> Option<WatchOutcome> {
        match key {
            Key::Named(NamedKey::Escape) => Some(WatchOutcome::Cancel),
            Key::Named(NamedKey::Enter) => {
                let command = match Platform::current() {
                    Platform::Linux => mods.control_key(),
                    Platform::Mac => mods.super_key(),
                };
                if command || self.active == WatchField::Directory {
                    return self.start(is_dir);
                }
                self.edit(|field| field.insert("\n"));
                None
            }
            Key::Named(NamedKey::Tab) => {
                self.active = self.active.other();
                None
            }
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp)
                if self.active == WatchField::Directory =>
            {
                self.active = self.active.other();
                None
            }
            _ => {
                let before = self.field_mut().text().to_owned();
                self.field_mut().key(key, text, mods, Platform::current());
                if self.field_mut().text() != before {
                    self.error = None;
                }
                None
            }
        }
    }

    fn start(&mut self, is_dir: impl Fn(&Path) -> bool) -> Option<WatchOutcome> {
        let typed = self.directory.text().trim();
        let mut root = expand_home(typed, self.home.as_deref());
        if root.is_relative()
            && let Some(base) = &self.base
        {
            root = base.join(root);
        }
        if typed.is_empty() || !is_dir(&root) {
            self.error = Some(TerminalMsg::WatchNoDirectory);
            self.active = WatchField::Directory;
            return None;
        }
        let patterns: Vec<String> = self
            .patterns
            .text()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect();
        if let Err(pattern) = check_patterns(&patterns) {
            self.error = Some(TerminalMsg::WatchInvalidPattern { pattern });
            self.active = WatchField::Patterns;
            return None;
        }
        Some(WatchOutcome::Start {
            pane: self.pane,
            block: self.block,
            root,
            patterns,
        })
    }
}

#[cfg(test)]
mod tests;
