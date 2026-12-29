//! Box asking for a name (pure, no GPU access), to rename a tab, to name the bookmark of
//! a block or to save the window as a layout: its text field, its heading and the keys it
//! reacts to. Drawn by egui in the common modal box.

use crate::i18n::ActionMsg;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::i18n::Msg;
use crate::input::line_edit::LineEdit;
use crate::input::platform::Platform;
use crate::terminal::PaneId;
use crate::timeline::BlockId;

/// What a key asks of the open box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameOutcome {
    /// Close the box and give the tab holding the pane `pane` this title, trimmed; an
    /// empty one goes back to the automatic title.
    Rename { pane: PaneId, title: String },
    /// Close the box and save the window as the layout `name`, trimmed.
    SaveLayout { name: String },
    /// Close the box and mark block `block` of the pane `pane` under `name`, trimmed; an
    /// empty one leaves the bookmark without a name.
    NameBookmark {
        pane: PaneId,
        block: BlockId,
        name: String,
    },
    /// Close the box and change nothing.
    Cancel,
}

/// The open box. A renamed tab is known by one of its panes so that it stays the same
/// tab when another one closes meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameBox {
    target: Target,
    field: LineEdit,
}

/// What the box names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// The tab holding this pane.
    Tab(PaneId),
    /// The bookmark of a block of a pane.
    Bookmark { pane: PaneId, block: BlockId },
    /// The window, saved as a layout.
    Layout,
}

impl NameBox {
    /// A box renaming the tab holding `pane`, its field holding `title`, all selected.
    pub fn new(pane: PaneId, title: &str) -> Self {
        Self {
            target: Target::Tab(pane),
            field: LineEdit::with_selected(title),
        }
    }

    /// A box naming the bookmark of block `block` of `pane`, its field holding `name`,
    /// all selected.
    pub fn bookmark(pane: PaneId, block: BlockId, name: &str) -> Self {
        Self {
            target: Target::Bookmark { pane, block },
            field: LineEdit::with_selected(name),
        }
    }

    /// A box asking the name the window is saved under, as a layout.
    pub fn save_layout() -> Self {
        Self {
            target: Target::Layout,
            field: LineEdit::default(),
        }
    }

    pub fn field(&self) -> &LineEdit {
        &self.field
    }

    /// The heading of the box.
    pub fn heading(&self) -> Msg {
        Msg::Action(match self.target {
            Target::Tab(_) => ActionMsg::RenameTab,
            Target::Bookmark { .. } => ActionMsg::NameBookmark,
            Target::Layout => ActionMsg::SaveAsLayout,
        })
    }

    /// Handles a key: `Enter` gives the name, `Escape` cancels, the other keys edit the field
    /// (see [`LineEdit::key`]). `None` while the box stays open.
    pub fn key(
        &mut self,
        key: &Key,
        text: Option<&str>,
        mods: ModifiersState,
    ) -> Option<NameOutcome> {
        match key {
            Key::Named(NamedKey::Escape) => Some(NameOutcome::Cancel),
            Key::Named(NamedKey::Enter) => {
                let text = self.field.text().trim().to_owned();
                Some(match self.target {
                    Target::Tab(pane) => NameOutcome::Rename { pane, title: text },
                    Target::Bookmark { pane, block } => NameOutcome::NameBookmark {
                        pane,
                        block,
                        name: text,
                    },
                    Target::Layout => NameOutcome::SaveLayout { name: text },
                })
            }
            _ => {
                self.field.key(key, text, mods, Platform::current());
                None
            }
        }
    }

    /// Edits the field with `edit`.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        edit(&mut self.field);
    }
}

#[cfg(test)]
mod tests;
