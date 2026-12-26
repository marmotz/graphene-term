//! Input method (IME) state of the terminal window: the text being composed, shown at
//! the cursor until committed, and the delivery of the committed text to the panes.
//! Pure: the session hands it the window events and the workspace.

use winit::event::Ime;
use winit::keyboard::ModifiersState;

use crate::renderer::frame::Frame;
use crate::terminal::layout::{GridLayout, Rect};
use crate::terminal::pane::Pane;
use crate::workspace::Workspace;

/// Text being composed by the input method, shown at the cursor until committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// Cursor inside `text`, in bytes; `None` hides the cursor.
    pub cursor: Option<(usize, usize)>,
}

/// The composition of the window and the input target `T` it belongs to. The system
/// input method has one composition per window: it always belongs to the current
/// target of the keyboard, and is dropped when that target changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition<T> {
    current: Option<(Preedit, T)>,
}

impl<T> Default for Composition<T> {
    fn default() -> Self {
        Self { current: None }
    }
}

impl<T: PartialEq> Composition<T> {
    /// The text being composed, `None` outside a composition.
    pub fn preedit(&self) -> Option<&Preedit> {
        self.current.as_ref().map(|(preedit, _)| preedit)
    }

    /// Whether a composition is in progress.
    pub fn is_composing(&self) -> bool {
        self.current.is_some()
    }

    /// Applies an input method event received while `target` has the keyboard.
    /// Returns what changed: the composition to redraw, a text to deliver.
    pub fn event(&mut self, event: Ime, target: T) -> ImeEffect {
        match event {
            Ime::Enabled => ImeEffect::default(),
            Ime::Preedit(text, cursor) => {
                let next = (!text.is_empty()).then_some((Preedit { text, cursor }, target));
                let changed = self.current != next;
                self.current = next;
                ImeEffect {
                    redraw: changed,
                    commit: None,
                }
            }
            Ime::Commit(text) => ImeEffect {
                redraw: self.clear(),
                commit: (!text.is_empty()).then_some(text),
            },
            Ime::Disabled => ImeEffect {
                redraw: self.clear(),
                commit: None,
            },
        }
    }

    /// Drops the composition. Returns whether there was one.
    pub fn clear(&mut self) -> bool {
        self.current.take().is_some()
    }

    /// Drops the composition when it belongs to another target than `target`, the one
    /// that has the keyboard now. Returns whether it was dropped.
    pub fn follow(&mut self, target: &T) -> bool {
        if self
            .current
            .as_ref()
            .is_some_and(|(_, owner)| owner != target)
        {
            self.current = None;
            return true;
        }
        false
    }
}

/// What an input method event changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImeEffect {
    /// The composition shown changed.
    pub redraw: bool,
    /// Text committed by the input method, to deliver as typed text.
    pub commit: Option<String>,
}

/// A pane that receives the text committed by the input method.
pub trait TextTarget {
    /// Whether the pane is in rich mode (the input editor at the prompt).
    fn rich(&self, modifiers: ModifiersState) -> bool;
    /// Replaces the selection of the prompt's input with `typed`; `false` when there is
    /// no such selection.
    fn replace_selection(&mut self, typed: &[u8]) -> bool;
    /// Sends `bytes` as typed on the keyboard.
    fn type_bytes(&mut self, bytes: Vec<u8>);
}

impl TextTarget for Pane {
    fn rich(&self, modifiers: ModifiersState) -> bool {
        self.rich_mode(modifiers)
    }

    fn replace_selection(&mut self, typed: &[u8]) -> bool {
        Pane::replace_selection(self, typed)
    }

    fn type_bytes(&mut self, bytes: Vec<u8>) {
        Pane::type_bytes(self, bytes);
    }
}

/// Delivers `text`, committed by the input method, to every input target of the
/// workspace (the active pane, and the broadcast set): at the prompt it replaces the
/// selection of the input first, otherwise it is typed as UTF-8. It never goes through
/// the shortcuts or the key encoding: a committed text is never a command.
pub fn commit_to_panes<P: TextTarget>(
    workspace: &mut Workspace<P>,
    text: &str,
    modifiers: ModifiersState,
) {
    if text.is_empty() {
        return;
    }
    for id in workspace.input_targets() {
        let Some(pane) = workspace.pane_mut(id) else {
            continue;
        };
        let replaced = pane.rich(modifiers) && pane.replace_selection(text.as_bytes());
        if !replaced {
            pane.type_bytes(text.as_bytes().to_vec());
        }
    }
}

/// Rectangle of the window, in physical pixels, that the candidate window of the input
/// method is placed next to without covering it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl CursorArea {
    /// The cell where the composition starts in `frame`, the cell of the terminal
    /// cursor, laid out by `layout`. `None` while the cursor is out of the view or
    /// hidden by the application.
    pub fn of_cursor(frame: &Frame, layout: &GridLayout) -> Option<Self> {
        let anchor = frame.anchor?;
        let top = *frame.row_tops.get(anchor.line)?;
        Some(Self {
            x: layout.cell_x(anchor.column).round() as i32,
            y: layout.row_top(top).round() as i32,
            width: layout.cell.width.round() as u32,
            height: layout.cell.height.round() as u32,
        })
    }

    /// The area covering `rect`, in physical pixels of the window.
    pub fn of_rect(rect: Rect) -> Self {
        Self {
            x: rect.x.round() as i32,
            y: rect.y.round() as i32,
            width: rect.width.round().max(1.0) as u32,
            height: rect.height.round().max(1.0) as u32,
        }
    }

    /// Records `self` as the area given to the input method last. Returns whether it
    /// changed, so it has to be given again.
    pub fn replace(self, last: &mut Option<Self>) -> bool {
        let changed = *last != Some(self);
        *last = Some(self);
        changed
    }
}

#[cfg(test)]
mod tests;
