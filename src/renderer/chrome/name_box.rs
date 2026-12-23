//! Box asking for a name (pure, no GPU access), to rename a tab, to name the bookmark of
//! a block or to save the window as a layout: its text field, the keys it reacts to and where it sits, centered like the command palette.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::command_palette::{MARGIN, MAX_WIDTH, PADDING, ROW_PADDING, TEXT_PADDING, TOP};
use super::tab_bar::UiMetrics;
use crate::i18n::{self, Lang, Msg, UiText};
use crate::input::line_edit::{self, LineEdit};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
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
                self.field.key(key, text, mods);
                None
            }
        }
    }

    /// Edits the field with `edit`.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        edit(&mut self.field);
    }
}

/// The box placed in a window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct NameBoxLayout {
    pub rect: Rect,
    /// Heading of the box and its left edge and top.
    pub heading: UiText,
    pub heading_x: f32,
    pub heading_y: f32,
    /// The text field.
    pub input: Rect,
    pub input_text: String,
    /// Byte offset in the field of the first shown character.
    pub text_start: usize,
    /// Left edge and top of the field text.
    pub text_x: f32,
    pub input_text_y: f32,
    /// Width the field text and the heading are truncated to.
    pub text_width: f32,
    /// The text cursor.
    pub caret: Rect,
    /// Highlight behind the selected part of the text.
    pub selection: Option<Rect>,
}

impl NameBoxLayout {
    /// Lays `rename` out in a `window`: centered and at most [`MAX_WIDTH`] wide like the
    /// palette, its top at [`TOP`] of the height, a heading above the field; texts are
    /// measured by `measure` in pixels.
    pub fn new(
        rename: &NameBox,
        lang: Lang,
        window: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let scale = metrics.scale;
        let line = metrics.line_height;
        let (padding, row_padding, text_padding) =
            (PADDING * scale, ROW_PADDING * scale, TEXT_PADDING * scale);
        let width = (MAX_WIDTH * scale)
            .min(window.width - 2.0 * MARGIN * scale)
            .max(0.0)
            .round();
        let row_height = (line + 2.0 * row_padding).round();
        let x = (window.x + (window.width - width) / 2.0).round();
        let y = (window.y + window.height * TOP).round();
        let inner_width = (width - 2.0 * padding).max(0.0);

        let heading_x = x + padding + text_padding;
        let heading_y = y + padding + row_padding;
        let input = Rect {
            x: x + padding,
            y: y + padding + row_height,
            width: inner_width,
            height: row_height,
        };
        let text_x = input.x + text_padding;
        let text_width = (input.width - 2.0 * text_padding).max(0.0);
        let input_text_y = input.y + row_padding;
        let field = rename.field();
        let view = line_edit::view(
            field.text(),
            field.caret(),
            field.selection(),
            text_width,
            &mut measure,
        );
        let input_text = field.text()[view.start..].to_owned();
        let caret = Rect {
            x: (text_x + view.caret).round(),
            y: input_text_y,
            width: scale.round().max(1.0),
            height: line,
        };
        let selection = view.selection.map(|(from, to)| {
            let x = (text_x + from).round();
            Rect {
                x,
                y: input_text_y,
                width: (text_x + to).round() - x,
                height: line,
            }
        });
        Self {
            rect: Rect {
                x,
                y,
                width,
                height: 2.0 * row_height + 2.0 * padding,
            },
            heading: i18n::text(
                lang,
                &match rename.target {
                    Target::Tab(_) => Msg::RenameTab,
                    Target::Bookmark { .. } => Msg::NameBookmark,
                    Target::Layout => Msg::SaveAsLayout,
                },
            ),
            heading_x,
            heading_y,
            input,
            input_text,
            text_start: view.start,
            text_x,
            input_text_y,
            text_width,
            caret,
            selection,
        }
    }

    /// The byte offset in the field that a click at the pixel (`x`, `y`) points to,
    /// texts measured by `measure`; `None` outside of the field.
    pub fn caret_at(&self, x: f32, y: f32, measure: impl FnMut(&str) -> f32) -> Option<usize> {
        self.input.contains(x, y).then(|| {
            self.text_start + line_edit::offset_at(&self.input_text, x - self.text_x, measure)
        })
    }

    /// Whether the pixel (`x`, `y`) is in the box.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.rect.contains(x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(rename: &mut NameBox, text: &str) -> Option<NameOutcome> {
        rename.key(
            &Key::Character(text.into()),
            Some(text),
            ModifiersState::empty(),
        )
    }

    fn named(rename: &mut NameBox, key: NamedKey) -> Option<NameOutcome> {
        rename.key(&Key::Named(key), None, ModifiersState::empty())
    }

    #[test]
    fn enter_renames_with_the_trimmed_text() {
        let mut rename = NameBox::new(PaneId(2), "~/dev");
        assert_eq!(typed(&mut rename, " build"), None);
        assert_eq!(typed(&mut rename, " "), None);
        assert_eq!(
            named(&mut rename, NamedKey::Enter),
            Some(NameOutcome::Rename {
                pane: PaneId(2),
                title: "build".to_owned()
            })
        );
    }

    #[test]
    fn an_emptied_field_renames_to_nothing() {
        let mut rename = NameBox::new(PaneId(0), "~/dev");
        assert_eq!(named(&mut rename, NamedKey::Backspace), None);
        assert_eq!(
            named(&mut rename, NamedKey::Enter),
            Some(NameOutcome::Rename {
                pane: PaneId(0),
                title: String::new()
            })
        );
    }

    #[test]
    fn a_layout_box_gives_the_name_under_its_own_heading() {
        let mut save = NameBox::save_layout();
        typed(&mut save, " dev ");
        assert_eq!(
            layout(&save, Rect::from_size(1000, 600)).heading,
            "Save as layout"
        );
        assert_eq!(
            named(&mut save, NamedKey::Enter),
            Some(NameOutcome::SaveLayout {
                name: "dev".to_owned()
            })
        );
    }

    #[test]
    fn a_bookmark_box_names_its_block_under_its_own_heading() {
        let mut name = NameBox::bookmark(PaneId(3), BlockId(7), "build");
        assert_eq!(name.field().text(), "build");
        assert_eq!(name.field().selection(), Some(0..5));
        assert_eq!(
            layout(&name, Rect::from_size(1000, 600)).heading,
            "Name the bookmark"
        );
        typed(&mut name, " ok ");
        assert_eq!(
            named(&mut name, NamedKey::Enter),
            Some(NameOutcome::NameBookmark {
                pane: PaneId(3),
                block: BlockId(7),
                name: "ok".to_owned()
            })
        );
    }

    #[test]
    fn escape_cancels() {
        let mut rename = NameBox::new(PaneId(0), "~/dev");
        typed(&mut rename, "x");
        assert_eq!(
            named(&mut rename, NamedKey::Escape),
            Some(NameOutcome::Cancel)
        );
    }

    fn layout(rename: &NameBox, window: Rect) -> NameBoxLayout {
        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        NameBoxLayout::new(rename, Lang::EnUs, window, metrics, |t| {
            t.chars().count() as f32 * 8.0
        })
    }

    #[test]
    fn layout_is_centered_like_the_palette_with_a_heading() {
        let rename = NameBox::new(PaneId(0), "~/dev");
        let layout = layout(&rename, Rect::from_size(1000, 600));
        assert_eq!(layout.rect.width, 600.0);
        assert_eq!(layout.rect.x, 200.0);
        assert_eq!(layout.rect.y, 90.0);
        assert_eq!(layout.heading, "Rename the tab");
        assert!(layout.heading_y < layout.input.y);
        assert_eq!(layout.input_text, "~/dev");
        // The prefilled text is selected and the caret sits after it.
        let selection = layout.selection.unwrap();
        assert_eq!(selection.x, layout.text_x);
        assert_eq!(selection.width, 40.0);
        assert_eq!(layout.caret.x, layout.text_x + 40.0);
        assert!(layout.rect.contains(layout.input.x, layout.input.y));
        assert!(layout.contains(250.0, 100.0));
        assert!(!layout.contains(10.0, 10.0));
    }

    #[test]
    fn layout_drops_the_selection_once_edited() {
        let mut rename = NameBox::new(PaneId(0), "~/dev");
        typed(&mut rename, "ab");
        let layout = layout(&rename, Rect::from_size(300, 600));
        assert_eq!(layout.selection, None);
        assert_eq!(layout.input_text, "ab");
        // A narrow window keeps the margins.
        assert_eq!(layout.rect.width, 268.0);
    }

    #[test]
    fn layout_places_the_caret_and_a_partial_selection() {
        let mut rename = NameBox::new(PaneId(0), "hello");
        named(&mut rename, NamedKey::End);
        for _ in 0..2 {
            rename.key(
                &Key::Named(NamedKey::ArrowLeft),
                None,
                ModifiersState::SHIFT,
            );
        }
        let layout = layout(&rename, Rect::from_size(1000, 600));
        assert_eq!(layout.caret.x, layout.text_x + 24.0);
        let selection = layout.selection.unwrap();
        assert_eq!(selection.x, layout.text_x + 24.0);
        assert_eq!(selection.width, 16.0);
    }

    #[test]
    fn a_click_in_the_field_gives_the_offset_of_the_scrolled_text() {
        let mut rename = NameBox::save_layout();
        typed(&mut rename, &"x".repeat(100));
        let layout = layout(&rename, Rect::from_size(300, 600));
        let measure = |text: &str| text.chars().count() as f32 * 8.0;
        let y = layout.input.y + 1.0;
        let start = 100 - layout.input_text.len();
        assert_eq!(
            layout.caret_at(layout.text_x + 16.0, y, measure),
            Some(start + 2)
        );
        assert_eq!(layout.caret_at(layout.input.x, y, measure), Some(start));
        assert_eq!(
            layout.caret_at(layout.text_x, layout.heading_y, measure),
            None
        );
    }

    #[test]
    fn layout_scrolls_a_long_text_to_keep_the_caret_in_the_field() {
        let mut rename = NameBox::save_layout();
        typed(&mut rename, &"x".repeat(100));
        let end = layout(&rename, Rect::from_size(300, 600));
        assert!(end.input_text.len() < 100);
        assert!(end.caret.x <= end.text_x + end.text_width);
        named(&mut rename, NamedKey::Home);
        let start = layout(&rename, Rect::from_size(300, 600));
        assert_eq!(start.input_text.len(), 100);
        assert_eq!(start.caret.x, start.text_x);
    }
}
