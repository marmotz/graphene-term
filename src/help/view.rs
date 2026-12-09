//! Draws a page of the guide ([`Document`]) in the help panel, in the colors and sizes
//! of [`super::theme`]: headings, paragraphs at a reading width, lists, quotes, code
//! blocks with a copy button, tables whose cells wrap. Its text can be selected; a link
//! under the mouse is underlined, a click on it is given back to the panel.
//!
//! The text the search found is highlighted: a match is given as bytes of the page,
//! each run of text ([`Span`]) knows the byte it starts at.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use egui::text::{CCursor, LayoutJob, TextFormat};
use egui::text_selection::LabelSelectionState;
use egui::{
    Align, Color32, CornerRadius, CursorIcon, FontId, Galley, Id, Margin, Pos2, Rect, Response,
    ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::markdown::{Block, Document, Inline, Span};
use super::theme::{
    self, BLOCK_GAP, BODY, CELL_PADDING, CODE, CODE_PADDING, Faces, ITEM_GAP, LIST_INDENT, RADIUS,
    TextSize, Theme,
};

/// Space between the blocks of an item of a list, or of a quote.
const INNER_GAP: f32 = 8.0;
/// How long the copy button of a code block shows its check mark.
const COPIED_FOR: f64 = 1.5;

/// What to draw a page with.
pub struct View<'a> {
    pub doc: &'a Document,
    pub theme: &'a Theme,
    pub faces: &'a Faces,
    /// The bytes of the page the search found, in order.
    pub found: &'a [Range<usize>],
    /// The index in `found` of the match gone to.
    pub active: Option<usize>,
    /// The link under the mouse in the last frame, by its index in the document.
    pub hovered: Option<usize>,
    /// The tooltip of the copy button of the code blocks.
    pub copy: &'a str,
}

/// What a frame of the page gave.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The link under the mouse.
    pub hovered: Option<usize>,
    /// The address of the link clicked.
    pub clicked: Option<String>,
    /// The headings with an anchor, where they were drawn.
    pub headings: Vec<(String, Rect)>,
    /// Where the match gone to was drawn.
    pub active: Option<Rect>,
}

/// How a run of text is written, before its own styles.
#[derive(Debug, Clone, Copy)]
struct Look {
    size: TextSize,
    color: Color32,
    bold: bool,
    /// The text of a code block: its background is the block's.
    block_code: bool,
}

/// A text laid out: its job, the bytes of the job each link covers, and the byte of
/// the job the match gone to starts at.
struct Built {
    job: LayoutJob,
    links: Vec<(Range<usize>, usize)>,
    active: Option<usize>,
    /// Whether each character of the job is code inside a sentence, drawn on a
    /// rounded background of its own.
    code: Vec<bool>,
}

impl View<'_> {
    /// Draws the page in `ui`, down from its cursor, as wide as it is.
    pub fn show(&self, ui: &mut Ui, id: Id) -> Outcome {
        let mut out = Outcome::default();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let blocks: Vec<&Block> = self
            .doc
            .blocks
            .iter()
            .enumerate()
            .filter(|(index, block)| *index > 0 || !self.doc.is_language_line(block))
            .map(|(_, block)| block)
            .collect();
        self.blocks(ui, &blocks, BLOCK_GAP, id, 0, &mut out);
        out
    }

    /// Draws the text of a sentence of the document, its first paragraph, at `size` in
    /// `color`, wrapped at the width of `ui`; the rectangle it takes, or `None` when the
    /// document has no paragraph. The text of an entry of the version log, which is
    /// inline Markdown rather than a page.
    pub fn paragraph(
        &self,
        ui: &mut Ui,
        size: TextSize,
        color: Color32,
        out: &mut Outcome,
    ) -> Option<Rect> {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let text = self.doc.blocks.iter().find_map(|block| match block {
            Block::Paragraph(text) => Some(text),
            _ => None,
        })?;
        let look = Look {
            size,
            color,
            bold: false,
            block_code: false,
        };
        Some(self.text(ui, text, look, out))
    }

    /// Draws `blocks` one below the other, `gap` apart, a heading with its own spaces;
    /// `depth` lists hold them.
    fn blocks(
        &self,
        ui: &mut Ui,
        blocks: &[&Block],
        gap: f32,
        id: Id,
        depth: usize,
        out: &mut Outcome,
    ) {
        let mut previous: Option<&Block> = None;
        for (index, block) in blocks.iter().enumerate() {
            let space = match (previous, block) {
                (None, _) => 0.0,
                (_, Block::Heading { level, .. }) => theme::heading(*level).above,
                (Some(Block::Heading { .. }), _) => 0.0,
                _ => gap,
            };
            ui.add_space(space);
            self.block(ui, block, id.with(index), depth, out);
            previous = Some(block);
        }
    }

    fn block(&self, ui: &mut Ui, block: &Block, id: Id, depth: usize, out: &mut Outcome) {
        let body = Look {
            size: BODY,
            color: self.theme.text,
            bold: false,
            block_code: false,
        };
        match block {
            Block::Heading {
                level,
                anchor,
                text,
            } => {
                let look = theme::heading(*level);
                let rect = self.text(
                    ui,
                    text,
                    Look {
                        size: look.text,
                        color: self.theme.heading,
                        bold: true,
                        block_code: false,
                    },
                    out,
                );
                if let Some(anchor) = anchor {
                    out.headings.push((anchor.clone(), rect));
                }
                if look.rule {
                    ui.add_space(6.0);
                    let (line, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(
                        line.x_range(),
                        line.center().y,
                        Stroke::new(1.0, self.theme.border),
                    );
                }
                ui.add_space(look.below);
            }
            Block::Paragraph(text) => {
                self.text(ui, text, body, out);
            }
            Block::Code(text) => self.code(ui, text, id, out),
            Block::List { start, items } => self.list(ui, *start, items, id, depth, out),
            Block::Quote(blocks) => self.quote(ui, blocks, id, depth, out),
            Block::Table { head, rows } => self.table(ui, head, rows, id, out),
            Block::Rule => {
                ui.add_space(6.0);
                let (line, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().hline(
                    line.x_range(),
                    line.center().y,
                    Stroke::new(1.0, self.theme.border),
                );
                ui.add_space(6.0);
            }
        }
    }

    /// Draws `text` wrapped at the width of `ui`; the rectangle it takes.
    fn text(&self, ui: &mut Ui, text: &Inline, look: Look, out: &mut Outcome) -> Rect {
        let built = self.build(text, look, ui.available_width());
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone()));
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), galley.size().y),
            Sense::click_and_drag(),
        );
        self.place(ui, &response, rect.min, galley, &built, look.color, out);
        rect
    }

    /// Shows `galley` at `pos`, selectable, its links followed and the match gone to
    /// noted.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one placed text, kept apart to be borrowed"
    )]
    fn place(
        &self,
        ui: &Ui,
        response: &Response,
        pos: Pos2,
        galley: Arc<Galley>,
        built: &Built,
        color: Color32,
        out: &mut Outcome,
    ) {
        if let Some(byte) = built.active {
            let rect = galley.pos_from_cursor(CCursor::new(char_index(&built.job.text, byte)));
            out.active = Some(rect.translate(pos.to_vec2()));
        }
        let link = response
            .hover_pos()
            .and_then(|pointer| link_at(&galley, built, pointer - pos));
        if built.code.contains(&true) && ui.is_rect_visible(response.rect) {
            for rect in code_boxes(&galley, &built.code) {
                ui.painter().rect_filled(
                    rect.translate(pos.to_vec2()),
                    CornerRadius::same(4),
                    self.theme.inline_code,
                );
            }
        }
        LabelSelectionState::label_text_selection(ui, response, pos, galley, color, Stroke::NONE);
        if let Some(link) = link {
            out.hovered = Some(link);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if response.clicked()
                && let Some(url) = self.doc.links.get(link)
            {
                out.clicked = Some(url.clone());
            }
        } else if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Default);
        }
    }

    /// The layout of `text` written as `look`, wrapped at `wrap` points.
    fn build(&self, text: &Inline, look: Look, wrap: f32) -> Built {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap;
        let mut links = Vec::new();
        let mut active = None;
        let mut code = Vec::new();
        for span in &text.spans {
            let format = self.format(span, look);
            let inline_code = span.style.code && !look.block_code;
            if inline_code {
                job.append("\u{a0}", 0.0, self.padding(look));
            }
            let start = job.text.len();
            // The room between code and the narrow spaces around it, on its background.
            let mut leading = if inline_code { CODE_INSET.x } else { 0.0 };
            for (part, state) in self.parts(span) {
                let mut format = format.clone();
                match state {
                    Found::No => {}
                    Found::Yes => format.background = self.theme.highlight,
                    Found::Active => format.background = self.theme.highlight_active,
                }
                job.append(part, leading, format);
                leading = 0.0;
            }
            if inline_code {
                job.append("\u{a0}", CODE_INSET.x, self.padding(look));
            }
            code.resize(job.text.chars().count(), inline_code);
            if let Some(link) = span.link {
                links.push((start..job.text.len(), link));
            }
            if let Some(range) = self.active.and_then(|index| self.found.get(index))
                && span.bytes().contains(&range.start)
            {
                let offset = range.start - span.source;
                if span.text.is_char_boundary(offset) {
                    active = Some(start + offset);
                }
            }
        }
        Built {
            job,
            links,
            active,
            code,
        }
    }

    /// The format of `span` written as `look`.
    fn format(&self, span: &Span, look: Look) -> TextFormat {
        let theme = self.theme;
        let hovered = span.link.is_some() && span.link == self.hovered;
        let color = match (span.link, span.style.code) {
            (Some(_), _) if hovered => theme.accent_hover,
            (Some(_), _) => theme.accent,
            (None, true) => theme.code,
            (None, false) => look.color,
        };
        let font_id = if span.style.code {
            FontId::monospace(look.size.size * CODE.size / BODY.size)
        } else {
            self.faces.font(
                look.size.size,
                look.bold || span.style.strong,
                span.style.emphasis,
            )
        };
        TextFormat {
            font_id,
            color,
            line_height: Some(look.size.line),
            valign: Align::Center,
            background: Color32::TRANSPARENT,
            underline: if hovered {
                Stroke::new(1.0, color)
            } else {
                Stroke::NONE
            },
            strikethrough: if span.style.strike {
                Stroke::new(1.0, color)
            } else {
                Stroke::NONE
            },
            ..TextFormat::default()
        }
    }

    /// The narrow space on each side of code inside a sentence, on its background.
    fn padding(&self, look: Look) -> TextFormat {
        TextFormat {
            font_id: FontId::proportional(look.size.size * 0.3),
            line_height: Some(look.size.line),
            valign: Align::Center,
            ..TextFormat::default()
        }
    }

    /// The text of `span` in parts the search found or not.
    fn parts<'s>(&self, span: &'s Span) -> Vec<(&'s str, Found)> {
        let bytes = span.bytes();
        let overlapping: Vec<(usize, &Range<usize>)> = self
            .found
            .iter()
            .enumerate()
            .filter(|(_, range)| range.start < bytes.end && bytes.start < range.end)
            .collect();
        if overlapping.is_empty() {
            return vec![(span.text.as_str(), Found::No)];
        }
        let state_at = |offset: usize| {
            let byte = span.source + offset;
            overlapping
                .iter()
                .find(|(_, range)| range.contains(&byte))
                .map_or(Found::No, |(index, _)| {
                    if Some(*index) == self.active {
                        Found::Active
                    } else {
                        Found::Yes
                    }
                })
        };
        let mut parts = Vec::new();
        let mut start = 0;
        let mut current = state_at(0);
        for (offset, _) in span.text.char_indices().skip(1) {
            let state = state_at(offset);
            if state != current {
                parts.push((&span.text[start..offset], current));
                start = offset;
                current = state;
            }
        }
        parts.push((&span.text[start..], current));
        parts
    }

    /// A code block: on its background, scrolled sideways when a line is too long, a
    /// copy button in its corner under the mouse.
    fn code(&self, ui: &mut Ui, text: &Inline, id: Id, out: &mut Outcome) {
        let look = Look {
            size: CODE,
            color: self.theme.code,
            bold: false,
            block_code: true,
        };
        let built = self.build(text, look, f32::INFINITY);
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone()));
        let width = ui.available_width();
        let height = galley.size().y + 2.0 * CODE_PADDING.y;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(RADIUS),
            self.theme.code_background,
            Stroke::new(1.0, self.theme.border),
            StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(CODE_PADDING.x, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ScrollArea::horizontal()
                .id_salt(id.with("scroll"))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add_space(CODE_PADDING.y);
                    let (text_rect, response) =
                        ui.allocate_exact_size(galley.size(), Sense::click_and_drag());
                    self.place(
                        ui,
                        &response,
                        text_rect.min,
                        galley,
                        &built,
                        look.color,
                        out,
                    );
                    ui.add_space(CODE_PADDING.y);
                });
        });
        self.copy_button(ui, rect, &text.text(), id);
    }

    /// The copy button in the top right corner of the code block `rect`, shown while
    /// the mouse is over the block; a check mark for a moment once it copied.
    fn copy_button(&self, ui: &mut Ui, rect: Rect, text: &str, id: Id) {
        let id = id.with("copy");
        let now = ui.input(|input| input.time);
        let copied_at = ui.data(|data| data.get_temp::<f64>(id));
        let copied = copied_at.is_some_and(|at| now - at < COPIED_FOR);
        if !copied && !ui.rect_contains_pointer(rect) {
            return;
        }
        let size = 26.0;
        let button = Rect::from_min_size(
            pos2(rect.right() - size - 6.0, rect.top() + 6.0),
            vec2(size, size),
        );
        let response = ui
            .interact(button, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(self.copy);
        let fill = if response.hovered() {
            self.theme.hover
        } else {
            self.theme.surface
        };
        let painter = ui.painter();
        painter.rect(
            button,
            CornerRadius::same(RADIUS),
            fill,
            Stroke::new(1.0, self.theme.border),
            StrokeKind::Inside,
        );
        let color = if response.hovered() {
            self.theme.heading
        } else {
            self.theme.muted
        };
        if copied {
            painter.add(Shape::line(
                check_mark(button.center(), 5.0),
                Stroke::new(1.6, color),
            ));
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        } else {
            for shape in copy_icon(button.center(), color) {
                painter.add(shape);
            }
        }
        if response.clicked() {
            ui.ctx().copy_text(text.to_owned());
            ui.data_mut(|data| data.insert_temp(id, now));
        }
    }

    /// The width of the longest word of `text` written as `look`: a cell of a table is
    /// never narrower, a word is not cut.
    fn longest_word(&self, ui: &Ui, text: &Inline, look: Look) -> f32 {
        let mut longest = 0.0_f32;
        for span in &text.spans {
            let format = self.format(span, look);
            let padding = if span.style.code {
                0.6 * look.size.size + 2.0 * CODE_INSET.x
            } else {
                0.0
            };
            // Code breaks after its punctuation (paths, keys) when it must.
            let words: Vec<&str> = if span.style.code {
                span.text
                    .split_whitespace()
                    .flat_map(|word| word.split_inclusive(|c: char| c.is_ascii_punctuation()))
                    .collect()
            } else {
                span.text.split_whitespace().collect()
            };
            for word in words {
                let job = LayoutJob::single_section(word.to_owned(), format.clone());
                let width = ui.fonts_mut(|fonts| fonts.layout_job(job)).size().x;
                longest = longest.max(width + padding);
            }
        }
        longest
    }

    /// A list, in `depth` others: its marks in a column on the left, its items beside
    /// them. A list in a list marks its items with rings.
    fn list(
        &self,
        ui: &mut Ui,
        start: Option<u64>,
        items: &[Vec<Block>],
        id: Id,
        depth: usize,
        out: &mut Outcome,
    ) {
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                ui.add_space(ITEM_GAP);
            }
            let top = ui.cursor().min;
            let width = ui.available_width();
            let mark = Rect::from_min_size(top, vec2(LIST_INDENT, BODY.line));
            match start {
                Some(first) => {
                    let number = first + index as u64;
                    ui.painter().text(
                        pos2(mark.right() - 8.0, mark.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{number}."),
                        self.faces.font(BODY.size, false, false),
                        self.theme.muted,
                    );
                }
                None => {
                    let center = pos2(mark.left() + 9.0, mark.center().y);
                    if depth.is_multiple_of(2) {
                        ui.painter().circle_filled(center, 2.6, self.theme.muted);
                    } else {
                        ui.painter()
                            .circle_stroke(center, 2.4, Stroke::new(1.2, self.theme.muted));
                    }
                }
            }
            let content = Rect::from_min_size(
                top + vec2(LIST_INDENT, 0.0),
                vec2((width - LIST_INDENT).max(0.0), f32::INFINITY),
            );
            ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
                let blocks: Vec<&Block> = item.iter().collect();
                self.blocks(ui, &blocks, INNER_GAP, id.with(index), depth + 1, out);
            });
        }
    }

    /// A quote: on a tinted background, a bar on its left.
    fn quote(&self, ui: &mut Ui, blocks: &[Block], id: Id, depth: usize, out: &mut Outcome) {
        let response = egui::Frame::new()
            .fill(self.theme.quote_background)
            .corner_radius(CornerRadius::same(RADIUS))
            .inner_margin(Margin {
                left: 18,
                right: 14,
                top: 10,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let blocks: Vec<&Block> = blocks.iter().collect();
                self.blocks(ui, &blocks, INNER_GAP, id, depth, out);
            })
            .response;
        let rect = response.rect;
        let bar = Rect::from_min_max(rect.left_top(), pos2(rect.left() + 3.0, rect.bottom()));
        ui.painter().rect_filled(
            bar,
            CornerRadius {
                nw: RADIUS,
                sw: RADIUS,
                ne: 0,
                se: 0,
            },
            self.theme.quote_bar,
        );
    }

    /// A table: its columns fitted to the width, its cells wrapped, its header on the
    /// surface color and every other row striped. Too narrow, it scrolls sideways.
    fn table(&self, ui: &mut Ui, head: &[Inline], rows: &[Vec<Inline>], id: Id, out: &mut Outcome) {
        let columns = rows
            .iter()
            .map(Vec::len)
            .chain(std::iter::once(head.len()))
            .max()
            .unwrap_or(0);
        if columns == 0 {
            return;
        }
        let head_look = Look {
            size: BODY,
            color: self.theme.heading,
            bold: true,
            block_code: false,
        };
        let body_look = Look {
            size: BODY,
            color: self.theme.text,
            bold: false,
            block_code: false,
        };
        let all_rows: Vec<(&[Inline], Look)> = std::iter::once((head, head_look))
            .chain(rows.iter().map(|row| (row.as_slice(), body_look)))
            .collect();
        let pad = 2.0 * CELL_PADDING.x;
        let mut natural = vec![0.0_f32; columns];
        let mut minimum = vec![0.0_f32; columns];
        for (row, look) in &all_rows {
            for (column, cell) in row.iter().enumerate() {
                let built = self.build(cell, *look, f32::INFINITY);
                let width = ui.fonts_mut(|fonts| fonts.layout_job(built.job)).size().x;
                natural[column] = natural[column].max(width + pad);
                minimum[column] = minimum[column].max(self.longest_word(ui, cell, *look) + pad);
            }
        }
        let available = ui.available_width();
        let widths = fit_columns(&natural, &minimum, available);
        let total: f32 = widths.iter().sum();
        let laid: Vec<Vec<(Arc<Galley>, Built, Look)>> = all_rows
            .iter()
            .map(|(row, look)| {
                (0..columns)
                    .map(|column| {
                        let empty = Inline::default();
                        let cell = row.get(column).unwrap_or(&empty);
                        let built = self.build(cell, *look, widths[column] - pad);
                        let galley = ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone()));
                        (galley, built, *look)
                    })
                    .collect()
            })
            .collect();
        let heights: Vec<f32> = laid
            .iter()
            .map(|row| {
                row.iter()
                    .map(|(galley, _, _)| galley.size().y)
                    .fold(0.0, f32::max)
                    + 2.0 * CELL_PADDING.y
            })
            .collect();
        let height: f32 = heights.iter().sum();
        let draw = |ui: &mut Ui, out: &mut Outcome| {
            let (rect, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
            let painter = ui.painter().clone();
            let radius = CornerRadius::same(RADIUS);
            painter.rect_filled(rect, radius, self.theme.background);
            let mut y = rect.top();
            for (index, row) in laid.iter().enumerate() {
                let row_rect =
                    Rect::from_min_size(pos2(rect.left(), y), vec2(total, heights[index]));
                let fill = if index == 0 {
                    Some(self.theme.surface)
                } else if index % 2 == 0 {
                    Some(self.theme.stripe)
                } else {
                    None
                };
                if let Some(fill) = fill {
                    let corners = if index == 0 {
                        CornerRadius {
                            nw: RADIUS,
                            ne: RADIUS,
                            sw: 0,
                            se: 0,
                        }
                    } else if index + 1 == laid.len() {
                        CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: RADIUS,
                            se: RADIUS,
                        }
                    } else {
                        CornerRadius::ZERO
                    };
                    painter.rect_filled(row_rect, corners, fill);
                }
                if index > 0 {
                    painter.hline(rect.x_range(), y, Stroke::new(1.0, self.theme.border));
                }
                let mut x = rect.left();
                for (column, (galley, built, look)) in row.iter().enumerate() {
                    let pos = pos2(x + CELL_PADDING.x, y + CELL_PADDING.y);
                    let cell = Rect::from_min_size(pos, galley.size());
                    let response =
                        ui.interact(cell, id.with((index, column)), Sense::click_and_drag());
                    self.place(ui, &response, pos, galley.clone(), built, look.color, out);
                    x += widths[column];
                }
                y += heights[index];
            }
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, self.theme.border),
                StrokeKind::Inside,
            );
        };
        if total <= available + 0.5 {
            draw(ui, out);
        } else {
            ScrollArea::horizontal()
                .id_salt(id.with("scroll"))
                .auto_shrink([false, true])
                .show(ui, |ui| draw(ui, out));
        }
    }
}

/// Whether a character of a run is one the search found, and the one gone to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    No,
    Yes,
    Active,
}

/// The widths of the columns of a table whose columns would take `natural` points,
/// and at least `minimum` (their longest word), in `width` points: stretched to the
/// width when they are narrower; else each column gets its minimum and the columns
/// share what is left in proportion to what they lack. When even the minimums do not
/// fit, the table keeps them, and scrolls.
pub fn fit_columns(natural: &[f32], minimum: &[f32], width: f32) -> Vec<f32> {
    let total: f32 = natural.iter().sum();
    if total <= 0.0 {
        return natural.to_vec();
    }
    if total <= width {
        return natural.iter().map(|w| w * width / total).collect();
    }
    let floor: Vec<f32> = natural
        .iter()
        .zip(minimum)
        .map(|(natural, minimum)| minimum.min(*natural))
        .collect();
    let least: f32 = floor.iter().sum();
    if least >= width {
        return floor;
    }
    let lacking: f32 = natural.iter().zip(&floor).map(|(n, f)| n - f).sum();
    natural
        .iter()
        .zip(&floor)
        .map(|(n, f)| f + (width - least) * (n - f) / lacking)
        .collect()
}

/// The room added around code inside a sentence, between its letters and the edge of
/// its background.
const CODE_INSET: Vec2 = vec2(2.0, 2.0);

/// The rounded backgrounds of the code of a galley whose characters are code where
/// `code` says so: one box per run of code on a row, as tall as its letters.
fn code_boxes(galley: &Galley, code: &[bool]) -> Vec<Rect> {
    let mut boxes = Vec::new();
    let mut first = 0;
    for placed in &galley.rows {
        let row_first = first;
        first += placed.char_count_including_newline().0;
        let mut current: Option<Rect> = None;
        // The left of a narrow space opening a run, before its code is met.
        let mut padding_left: Option<f32> = None;
        for (index, glyph) in placed.row.glyphs.iter().enumerate() {
            let is_code = code.get(row_first + index).copied().unwrap_or(false);
            if !is_code {
                boxes.extend(current.take());
                padding_left = None;
                continue;
            }
            let left = placed.pos.x + glyph.pos.x;
            let right = left + glyph.advance_width;
            // The narrow spaces around the code widen its box, the code sets its height.
            let rect = if glyph.chr == '\u{a0}' {
                current.map(|run| Rect::from_x_y_ranges(left..=right, run.y_range()))
            } else {
                let baseline = placed.pos.y + glyph.pos.y;
                let size = glyph.font_height;
                Some(Rect::from_min_max(
                    pos2(left, baseline - size * 0.78 - CODE_INSET.y),
                    pos2(right, baseline + size * 0.26 + CODE_INSET.y),
                ))
            };
            let pending_left = (glyph.chr == '\u{a0}' && current.is_none()).then_some(left);
            current = match (current, rect) {
                (Some(run), Some(rect)) => Some(run.union(rect)),
                (None, Some(rect)) => Some(rect),
                (run, None) => run,
            };
            if let Some(left) = pending_left {
                padding_left = Some(left);
            } else if let (Some(left), Some(run)) = (padding_left.take(), current.as_mut()) {
                run.min.x = run.min.x.min(left);
            }
        }
        boxes.extend(current);
    }
    boxes
}

/// The link of `built` drawn under `pointer`, a point relative to its galley.
fn link_at(galley: &Galley, built: &Built, pointer: Vec2) -> Option<usize> {
    if built.links.is_empty() || !galley.rect.contains(pointer.to_pos2()) {
        return None;
    }
    let cursor = galley.cursor_from_pos(pointer);
    let text = &built.job.text;
    // The character under the pointer is the one after the cursor, or before it when
    // the pointer is on the right half of a character.
    let index = cursor.index.0;
    for index in [index, index.saturating_sub(1)] {
        let start = galley.pos_from_cursor(CCursor::new(index));
        let end = galley.pos_from_cursor(CCursor::new(index + 1));
        let same_row = (start.center().y - end.center().y).abs() < 0.5;
        let inside = same_row
            && pointer.x >= start.left()
            && pointer.x <= end.left()
            && pointer.y >= start.top()
            && pointer.y <= start.bottom();
        if !inside {
            continue;
        }
        let byte = byte_index(text, index);
        if let Some((_, link)) = built.links.iter().find(|(range, _)| range.contains(&byte)) {
            return Some(*link);
        }
    }
    None
}

/// The byte of `text` its character `index` starts at.
fn byte_index(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// The index of the character of `text` starting at `byte`.
fn char_index(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

/// A check mark centered on `center`, `half` points from its middle to its sides.
pub fn check_mark(center: Pos2, half: f32) -> Vec<Pos2> {
    vec![
        pos2(center.x - half, center.y),
        pos2(center.x - half / 3.0, center.y + half * 0.7),
        pos2(center.x + half, center.y - half * 0.7),
    ]
}

/// Two sheets, one over the other: the copy icon, centered on `center`.
fn copy_icon(center: Pos2, color: Color32) -> [Shape; 2] {
    let size = vec2(8.0, 10.0);
    let back = Rect::from_center_size(center + vec2(-1.8, -1.8), size);
    let front = Rect::from_center_size(center + vec2(1.8, 1.8), size);
    let stroke = Stroke::new(1.3, color);
    [
        Shape::rect_stroke(back, CornerRadius::same(2), stroke, StrokeKind::Inside),
        Shape::rect_stroke(front, CornerRadius::same(2), stroke, StrokeKind::Inside),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help::guide::{self, GuideLang};
    use crate::help::theme::{DARK, LIGHT};

    #[test]
    fn narrow_tables_stretch_to_the_width() {
        let widths = fit_columns(&[100.0, 200.0], &[50.0, 50.0], 600.0);
        assert_eq!(widths, vec![200.0, 400.0]);
    }

    #[test]
    fn wide_tables_give_each_column_its_longest_word_then_share_the_rest() {
        let widths = fit_columns(&[200.0, 900.0], &[120.0, 100.0], 420.0);
        let total: f32 = widths.iter().sum();
        assert!((total - 420.0).abs() < 0.01, "{widths:?}");
        assert!(widths[0] >= 120.0 && widths[1] >= 100.0, "{widths:?}");
        // The long column takes most of the rest: it lacks the most.
        assert!(widths[1] > widths[0], "{widths:?}");
    }

    #[test]
    fn a_table_too_narrow_for_its_words_keeps_them_whole() {
        let widths = fit_columns(&[400.0, 400.0], &[150.0, 200.0], 300.0);
        assert_eq!(widths, vec![150.0, 200.0]);
        assert_eq!(fit_columns(&[], &[], 100.0), Vec::<f32>::new());
    }

    #[test]
    fn the_check_mark_goes_down_then_up() {
        let points = check_mark(pos2(10.0, 10.0), 5.0);
        assert!(points[1].y > points[0].y && points[2].y < points[1].y);
    }

    fn doc(markdown: &str) -> Document {
        Document::parse(&guide::with_anchors(markdown))
    }

    /// Draws `doc` in a `width` points wide column of a 1000×800 screen: the bounds of
    /// the shapes drawn, inside their clip, and what the frame gave.
    fn draw(
        doc: &Document,
        theme: &Theme,
        width: f32,
        found: &[Range<usize>],
        active: Option<usize>,
    ) -> (Vec<Rect>, Outcome) {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
            ..Default::default()
        };
        let mut outcome = None;
        let mut output = ctx.run_ui(input, |ui| {
            let faces = Faces::of(ui.ctx());
            let column = Rect::from_min_size(pos2(100.0, 0.0), vec2(width, 10_000.0));
            ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
                let view = View {
                    doc,
                    theme,
                    faces: &faces,
                    found,
                    active,
                    hovered: None,
                    copy: "Copy",
                };
                outcome = Some(view.show(ui, Id::unique("page")));
            });
        });
        output.textures_delta.clear();
        let shapes = output
            .shapes
            .iter()
            .map(|shape| {
                shape
                    .shape
                    .visual_bounding_rect()
                    .intersect(shape.clip_rect)
            })
            .filter(|bounds| bounds.is_positive())
            .collect();
        (shapes, outcome.unwrap())
    }

    #[test]
    fn every_page_stays_in_its_column() {
        // The shade changes the colors only.
        for &(page, markdown) in GuideLang::En.pages() {
            for width in [280.0, 680.0] {
                {
                    let (shapes, _) = draw(&doc(markdown), &LIGHT, width, &[], None);
                    assert!(!shapes.is_empty(), "{page}");
                    for bounds in shapes {
                        assert!(bounds.left() >= 100.0 - 1.5, "{page} {width}: {bounds:?}");
                        assert!(
                            bounds.right() <= 100.0 + width + 1.5,
                            "{page} {width}: {bounds:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_headings_are_noted_in_order_with_their_anchors() {
        let (_, out) = draw(
            &doc("# Title\n\nText.\n\n## First\n\nMore.\n\n## Second\n"),
            &LIGHT,
            400.0,
            &[],
            None,
        );
        let anchors: Vec<&str> = out.headings.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(anchors, ["title", "first", "second"]);
        assert!(
            out.headings
                .windows(2)
                .all(|pair| pair[0].1.bottom() < pair[1].1.top())
        );
        // A level 2 heading leaves more room above it than a paragraph.
        let first = out.headings[1].1.top() - out.headings[0].1.bottom();
        assert!(first > BLOCK_GAP, "{first}");
    }

    #[test]
    fn the_language_line_is_not_drawn() {
        let markdown = "[Français](../fr/README.md)\n\n# Title\n";
        let (_, out) = draw(&doc(markdown), &LIGHT, 400.0, &[], None);
        // The title is the first block: at the top of the column.
        assert_eq!(out.headings[0].1.top(), 0.0);
    }

    #[test]
    fn the_match_gone_to_is_placed() {
        let markdown = "# Title\n\nSome text with a needle in it.\n";
        let marked = guide::with_anchors(markdown);
        let start = marked.find("needle").unwrap();
        let needle = start..start + 6;
        let found = std::slice::from_ref(&needle);
        let (_, out) = draw(&doc(markdown), &LIGHT, 400.0, found, Some(0));
        let rect = out.active.expect("the match is placed");
        assert!(rect.top() > out.headings[0].1.bottom());
        let (_, none) = draw(&doc(markdown), &LIGHT, 400.0, found, None);
        assert!(none.active.is_none());
    }

    #[test]
    fn the_text_found_is_split_from_the_rest_of_its_run() {
        let document = doc("A needle here.");
        let Block::Paragraph(inline) = &document.blocks[0] else {
            panic!();
        };
        let span = &inline.spans[0];
        let needle = span.source + 2..span.source + 8;
        let found = std::slice::from_ref(&needle);
        let faces = Faces {
            bold: egui::FontFamily::Proportional,
            italic: egui::FontFamily::Proportional,
        };
        let view = View {
            doc: &document,
            theme: &LIGHT,
            faces: &faces,
            found,
            active: Some(0),
            hovered: None,
            copy: "Copy",
        };
        assert_eq!(
            view.parts(span),
            vec![
                ("A ", Found::No),
                ("needle", Found::Active),
                (" here.", Found::No)
            ]
        );
        let built = view.build(
            inline,
            Look {
                size: BODY,
                color: LIGHT.text,
                bold: false,
                block_code: false,
            },
            300.0,
        );
        assert_eq!(built.active, Some(2));
        assert!(
            built
                .job
                .sections
                .iter()
                .any(|section| section.format.background == LIGHT.highlight_active)
        );
    }

    #[test]
    fn a_link_is_found_under_the_pointer_and_not_beside_it() {
        let document = doc("Go to [the page](page.md) now.");
        let Block::Paragraph(inline) = &document.blocks[0] else {
            panic!();
        };
        let faces = Faces {
            bold: egui::FontFamily::Proportional,
            italic: egui::FontFamily::Proportional,
        };
        let view = View {
            doc: &document,
            theme: &LIGHT,
            faces: &faces,
            found: &[],
            active: None,
            hovered: None,
            copy: "Copy",
        };
        let look = Look {
            size: BODY,
            color: LIGHT.text,
            bold: false,
            block_code: false,
        };
        let built = view.build(inline, look, 1000.0);
        let ctx = egui::Context::default();
        let mut galley = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            galley = Some(ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone())));
        })
        .textures_delta
        .clear();
        let galley = galley.unwrap();
        let link_start = built.links[0].0.start;
        let char_of = |byte| char_index(&built.job.text, byte);
        let on_link = galley.pos_from_cursor(CCursor::new(char_of(link_start) + 2));
        assert_eq!(
            link_at(&galley, &built, on_link.center().to_vec2()),
            Some(0)
        );
        let before = galley.pos_from_cursor(CCursor::new(1));
        assert_eq!(link_at(&galley, &built, before.center().to_vec2()), None);
        // Below the text.
        assert_eq!(
            link_at(&galley, &built, vec2(on_link.center().x, 500.0)),
            None
        );
    }

    #[test]
    fn inline_code_has_room_around_its_letters_inside_its_background() {
        let document = doc("Press `Ctrl+F` now");
        let Block::Paragraph(inline) = &document.blocks[0] else {
            panic!();
        };
        let faces = Faces {
            bold: egui::FontFamily::Proportional,
            italic: egui::FontFamily::Proportional,
        };
        let view = View {
            doc: &document,
            theme: &LIGHT,
            faces: &faces,
            found: &[],
            active: None,
            hovered: None,
            copy: "Copy",
        };
        let look = Look {
            size: BODY,
            color: LIGHT.text,
            bold: false,
            block_code: false,
        };
        let built = view.build(inline, look, 1000.0);
        let ctx = egui::Context::default();
        let mut galley = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            galley = Some(ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone())));
        })
        .textures_delta
        .clear();
        let galley = galley.unwrap();
        let boxes = code_boxes(&galley, &built.code);
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        let background = boxes[0];
        let row = &galley.rows[0];
        let letters: Vec<Rect> = row
            .row
            .glyphs
            .iter()
            .filter(|glyph| glyph.chr != '\u{a0}')
            .enumerate()
            .filter(|(index, _)| (6..12).contains(index))
            .map(|(_, glyph)| {
                let baseline = row.pos.y + glyph.pos.y;
                Rect::from_min_max(
                    pos2(row.pos.x + glyph.pos.x, baseline - glyph.font_height * 0.78),
                    pos2(
                        row.pos.x + glyph.pos.x + glyph.advance_width,
                        baseline + glyph.font_height * 0.26,
                    ),
                )
            })
            .collect();
        let code = letters
            .iter()
            .fold(letters[0], |all, letter| all.union(*letter));
        // The narrow space and the inset on each side, the inset above and below.
        assert!(
            background.left() <= code.left() - CODE_INSET.x - 0.5,
            "{background:?} {code:?}"
        );
        assert!(
            background.right() >= code.right() + CODE_INSET.x + 0.5,
            "{background:?} {code:?}"
        );
        assert!((code.top() - background.top() - CODE_INSET.y).abs() < 0.01);
        assert!((background.bottom() - code.bottom() - CODE_INSET.y).abs() < 0.01);
    }

    #[test]
    fn a_link_under_the_mouse_is_underlined_in_its_hover_color() {
        let document = doc("[A link](page.md)");
        let Block::Paragraph(inline) = &document.blocks[0] else {
            panic!();
        };
        let faces = Faces {
            bold: egui::FontFamily::Proportional,
            italic: egui::FontFamily::Proportional,
        };
        let mut view = View {
            doc: &document,
            theme: &DARK,
            faces: &faces,
            found: &[],
            active: None,
            hovered: None,
            copy: "Copy",
        };
        let look = Look {
            size: BODY,
            color: DARK.text,
            bold: false,
            block_code: false,
        };
        let format = view.format(&inline.spans[0], look);
        assert_eq!(format.color, DARK.accent);
        assert_eq!(format.underline, Stroke::NONE);
        view.hovered = Some(0);
        let format = view.format(&inline.spans[0], look);
        assert_eq!(format.color, DARK.accent_hover);
        assert_ne!(format.underline, Stroke::NONE);
    }
}
