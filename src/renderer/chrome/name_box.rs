//! Box asking for a name (pure, no GPU access), to rename a tab, to name the bookmark of
//! a block or to save the window as a layout: its text field, its heading and the keys it
//! reacts to. Drawn by egui in the common modal box.

use crate::i18n::ActionMsg;
use uuid::Uuid;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::i18n::Msg;
use crate::input::line_edit::LineEdit;
use crate::input::platform::Platform;
use crate::terminal::PaneId;
use crate::theme::parse_color;
use crate::theme::tab_color::TabColor;
use crate::timeline::BlockId;

/// What a key asks of the open box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameOutcome {
    /// Close the box and give the tab holding the pane `pane` this title, trimmed; an
    /// empty one goes back to the automatic title.
    Rename { pane: PaneId, title: String },
    /// Close the box and give the tab holding the pane `pane` this color; `None` goes
    /// back to the default look.
    TabColor {
        pane: PaneId,
        color: Option<TabColor>,
    },
    /// Close the box and put the tab holding the pane `pane` in a new group.
    NewGroup { pane: PaneId, name: String },
    /// Close the box and rename a group of tabs.
    RenameGroup { group: Uuid, name: String },
    /// Close the box and color a group of tabs.
    GroupColor { group: Uuid, color: TabColor },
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
    /// The last `Enter` was refused and the field not edited since.
    refused: bool,
}

/// What the box names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// The tab holding this pane.
    Tab(PaneId),
    /// The free color of the tab holding this pane.
    TabColor(PaneId),
    /// A new group holding the tab of this pane.
    NewGroup(PaneId),
    /// The group of tabs of this id.
    Group(Uuid),
    /// The free color of that group.
    GroupColor(Uuid),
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
            refused: false,
        }
    }

    /// A box asking the free color of the tab holding `pane`, its field holding the one
    /// it has, all selected.
    pub fn tab_color(pane: PaneId, current: Option<TabColor>) -> Self {
        let text = match current {
            Some(color @ TabColor::Custom(_)) => color.to_string(),
            _ => String::new(),
        };
        Self {
            target: Target::TabColor(pane),
            field: LineEdit::with_selected(&text),
            refused: false,
        }
    }

    /// A box naming the new group of the tab holding `pane`.
    pub fn new_group(pane: PaneId) -> Self {
        Self {
            target: Target::NewGroup(pane),
            field: LineEdit::default(),
            refused: false,
        }
    }

    /// A box renaming the group `group`, its field holding `name`, all selected.
    pub fn group(group: Uuid, name: &str) -> Self {
        Self {
            target: Target::Group(group),
            field: LineEdit::with_selected(name),
            refused: false,
        }
    }

    /// A box asking the free color of the group `group`, its field holding the one it
    /// has, all selected.
    pub fn group_color(group: Uuid, current: TabColor) -> Self {
        let text = match current {
            color @ TabColor::Custom(_) => color.to_string(),
            TabColor::Named(_) => String::new(),
        };
        Self {
            target: Target::GroupColor(group),
            field: LineEdit::with_selected(&text),
            refused: false,
        }
    }

    /// A box naming the bookmark of block `block` of `pane`, its field holding `name`,
    /// all selected.
    pub fn bookmark(pane: PaneId, block: BlockId, name: &str) -> Self {
        Self {
            target: Target::Bookmark { pane, block },
            field: LineEdit::with_selected(name),
            refused: false,
        }
    }

    /// A box asking the name the window is saved under, as a layout.
    pub fn save_layout() -> Self {
        Self {
            target: Target::Layout,
            field: LineEdit::default(),
            refused: false,
        }
    }

    pub fn field(&self) -> &LineEdit {
        &self.field
    }

    /// The heading of the box.
    pub fn heading(&self) -> Msg {
        Msg::Action(match self.target {
            Target::Tab(_) => ActionMsg::RenameTab,
            Target::TabColor(_) => ActionMsg::TabColorHeading,
            Target::NewGroup(_) => ActionMsg::NewTabGroup,
            Target::Group(_) => ActionMsg::RenameTabGroup,
            Target::GroupColor(_) => ActionMsg::TabGroupColorHeading,
            Target::Bookmark { .. } => ActionMsg::NameBookmark,
            Target::Layout => ActionMsg::SaveAsLayout,
        })
    }

    /// What the empty field shows.
    pub fn placeholder(&self) -> &'static str {
        match self.target {
            Target::TabColor(_) | Target::GroupColor(_) => "#rrggbb",
            Target::Tab(_)
            | Target::NewGroup(_)
            | Target::Group(_)
            | Target::Bookmark { .. }
            | Target::Layout => "",
        }
    }

    /// The line under the field, and whether it reports a refused text.
    pub fn hint(&self) -> Option<(Msg, bool)> {
        let hint = match self.target {
            Target::TabColor(_) => ActionMsg::TabColorHint,
            Target::GroupColor(_) => ActionMsg::TabGroupColorHint,
            _ => return None,
        };
        let msg = if self.refused {
            ActionMsg::TabColorInvalid
        } else {
            hint
        };
        Some((Msg::Action(msg), self.refused))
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
                    Target::TabColor(pane) => {
                        let color = parse_color(&text).map(TabColor::Custom);
                        if color.is_none() && !text.is_empty() {
                            self.refused = true;
                            return None;
                        }
                        NameOutcome::TabColor { pane, color }
                    }
                    // A group needs a name: the box waits for one.
                    Target::NewGroup(_) | Target::Group(_) if text.is_empty() => return None,
                    Target::NewGroup(pane) => NameOutcome::NewGroup { pane, name: text },
                    Target::Group(group) => NameOutcome::RenameGroup { group, name: text },
                    // A group always has a color: an empty field changes nothing.
                    Target::GroupColor(_) if text.is_empty() => NameOutcome::Cancel,
                    Target::GroupColor(group) => {
                        let Some(color) = parse_color(&text).map(TabColor::Custom) else {
                            self.refused = true;
                            return None;
                        };
                        NameOutcome::GroupColor { group, color }
                    }
                    Target::Bookmark { pane, block } => NameOutcome::NameBookmark {
                        pane,
                        block,
                        name: text,
                    },
                    Target::Layout => NameOutcome::SaveLayout { name: text },
                })
            }
            _ => {
                let before = self.field.text().to_owned();
                self.field.key(key, text, mods, Platform::current());
                self.refused &= self.field.text() == before;
                None
            }
        }
    }

    /// Edits the field with `edit`.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        if edit(&mut self.field) {
            self.refused = false;
        }
    }
}

#[cfg(test)]
mod tests;
