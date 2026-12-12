//! The export window of a session (`export_block`): the blocks copied when it opens,
//! the preview of each format and the copy to the clipboard. Drawn by [`view`] in the
//! egui layer, over the whole window.

pub mod view;

use std::sync::Arc;

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use egui::{Color32, ColorImage};
use winit::event_loop::ActiveEventLoop;

use crate::i18n::{self, Lang, Msg, UiText};
use crate::platform::clipboard;
use crate::renderer::GridFont;
use crate::renderer::chrome::context_menu::BlockTarget;
use crate::renderer::export::ExportError;
use crate::renderer::frame::Frame;
use crate::renderer::graphics;
use crate::state::export::{self as export_state, ExportState};
use crate::terminal::pane;
use crate::theme::palette::Palette;
use crate::timeline::block_actions;
use crate::timeline::export::{Document, ExportBlock, Format, ansi, html, markdown};

use self::view::{Piece, Preview, Request};
use super::{Overlay, Session};

/// What a copy puts in the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Payload {
    Text(String),
    /// Rich text, and what is pasted where only text can be.
    Html {
        html: String,
        text: String,
    },
    /// A PNG file.
    Picture(Vec<u8>),
}

/// The open export window.
pub(super) struct ExportWindow {
    document: Document,
    palette: Arc<Palette>,
    /// Colors the program changed.
    overrides: Colors,
    /// What the picture is drawn from: `None` when it has too many lines to fit one.
    frame: Option<Frame>,
    font: GridFont,
    /// Longest side of a picture, in pixels.
    max_side: u32,
    format: Format,
    preview: Preview,
    /// The picture, drawn when its format is selected first; `Err` says why there is
    /// none.
    picture: Option<Result<Vec<u8>, UiText>>,
    /// Why the last copy failed.
    error: Option<UiText>,
}

impl ExportWindow {
    fn new(
        document: Document,
        palette: Arc<Palette>,
        overrides: Colors,
        frame: Option<Frame>,
        font: GridFont,
        max_side: u32,
    ) -> Self {
        ExportWindow {
            document,
            palette,
            overrides,
            frame,
            font,
            max_side,
            format: Format::default(),
            preview: Preview::Plain(Vec::new()),
            picture: None,
            error: None,
        }
    }

    /// Shows `format`, drawing the picture with `draw` the first time it is needed.
    fn select(
        &mut self,
        format: Format,
        lang: Lang,
        draw: impl FnOnce(&Frame, GridFont) -> Result<Vec<u8>, ExportError>,
    ) {
        self.format = format;
        self.error = None;
        self.preview = match format {
            Format::Markdown => Preview::Plain(
                markdown::render(&self.document, lang)
                    .lines()
                    .map(str::to_owned)
                    .collect(),
            ),
            Format::Html | Format::Ansi => self.colored(lang),
            Format::Png => {
                let max = self.max_side;
                let frame = self.frame.as_ref();
                let font = self.font;
                let picture = self.picture.get_or_insert_with(|| {
                    let drawn = match frame {
                        Some(frame) => draw(frame, font),
                        None => Err(ExportError::TooLarge {
                            width: 0,
                            height: 0,
                            max,
                        }),
                    };
                    drawn.map_err(|error| failure(&error, lang))
                });
                match picture {
                    Ok(png) => match decode(png) {
                        Ok(image) => Preview::Picture {
                            image,
                            texture: None,
                        },
                        Err(error) => Preview::Unavailable(i18n::text(
                            lang,
                            &Msg::ExportPictureFailed(error.to_string()),
                        )),
                    },
                    Err(why) => Preview::Unavailable(why.clone()),
                }
            }
        };
    }

    /// The command, the output and the status of each block, in the colors of the theme.
    fn colored(&self, lang: Lang) -> Preview {
        let resolve = |name| color32(self.palette.resolve(Color::Named(name), &self.overrides));
        let background = resolve(NamedColor::Background);
        let foreground = resolve(NamedColor::Foreground);
        let plain = |text: String| {
            vec![Piece {
                text,
                fg: foreground,
                bg: Color32::TRANSPARENT,
                italic: false,
                underline: false,
                strikethrough: false,
            }]
        };
        let mut lines = Vec::new();
        for (index, block) in self.document.blocks.iter().enumerate() {
            if index > 0 {
                lines.push(Vec::new());
            }
            lines.extend(block.prompted_command().map(plain));
            lines.extend(self.output(block, background));
            lines.extend(block.status_line(lang).map(plain));
        }
        Preview::Colored {
            background,
            foreground,
            lines,
        }
    }

    fn output(&self, block: &ExportBlock, background: Color32) -> Vec<Vec<Piece>> {
        block
            .lines
            .iter()
            .map(|spans| {
                spans
                    .iter()
                    .map(|span| {
                        let (fg, bg) =
                            self.palette
                                .cell_colors(span.fg, span.bg, span.flags, &self.overrides);
                        let bg = color32(bg);
                        Piece {
                            text: span.text.clone(),
                            fg: color32(fg),
                            bg: if bg == background {
                                Color32::TRANSPARENT
                            } else {
                                bg
                            },
                            italic: span.flags.contains(Flags::ITALIC),
                            underline: span.flags.intersects(Flags::ALL_UNDERLINES),
                            strikethrough: span.flags.contains(Flags::STRIKEOUT),
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// What copying the shown format puts in the clipboard; `None` without a picture.
    fn payload(&self, lang: Lang) -> Option<Payload> {
        Some(match self.format {
            Format::Markdown => Payload::Text(markdown::render(&self.document, lang)),
            Format::Ansi => Payload::Text(ansi::render(&self.document, lang)),
            Format::Html => Payload::Html {
                html: html::render(&self.document, lang, &self.palette, &self.overrides),
                text: self.document.plain_text(lang),
            },
            Format::Png => Payload::Picture(self.picture.as_ref()?.as_ref().ok()?.clone()),
        })
    }

    /// One frame of the window.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang) -> Option<Request> {
        view::show(
            ui,
            lang,
            self.document.blocks.len(),
            self.format,
            &mut self.preview,
            self.error.as_ref(),
        )
    }
}

fn color32(color: Rgb) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

fn failure(error: &ExportError, lang: Lang) -> UiText {
    let msg = match error {
        ExportError::TooLarge { max, .. } => Msg::ExportTooLarge(*max),
        ExportError::Render(error) => {
            log::warn!("cannot draw the exported blocks: {error:#}");
            Msg::ExportPictureFailed(format!("{error:#}"))
        }
    };
    i18n::text(lang, &msg)
}

/// The pixels of a picture [`ExportError`] let through: RGBA, eight bits a channel.
fn decode(png: &[u8]) -> Result<ColorImage, png::DecodingError> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info()?;
    let size = reader.output_buffer_size().unwrap_or(0);
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels)?;
    let size = [info.width as usize, info.height as usize];
    pixels.resize(size[0] * size[1] * 4, 0);
    Ok(ColorImage::from_rgba_unmultiplied(size, &pixels))
}

fn put(clipboard: Option<&mut arboard::Clipboard>, payload: Payload) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    if let Payload::Picture(png) = payload {
        return clipboard::set_text_and_image(None, png);
    }
    let clipboard = clipboard.ok_or_else(|| anyhow::anyhow!("clipboard unavailable"))?;
    match payload {
        Payload::Text(text) => clipboard.set_text(text)?,
        Payload::Html { html, text } => clipboard.set_html(html, Some(text))?,
        #[cfg(target_os = "linux")]
        Payload::Picture(_) => unreachable!("handled above"),
        #[cfg(target_os = "macos")]
        Payload::Picture(png) => clipboard::set_image(clipboard, &png)?,
    }
    Ok(())
}

impl Session {
    pub(super) fn export_open(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Export(_)))
    }

    /// Opens the export window on the blocks `target` of the active pane, in the format
    /// used last; nothing without a finished command among them.
    pub(super) fn open_export(&mut self, target: BlockTarget, event_loop: &ActiveEventLoop) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let Some(font) = self.pane_font(id) else {
            return;
        };
        let max_side = self.renderer.max_picture_side();
        let cell_height = self.renderer.cell_size_at(font).height;
        let lang = self.lang;
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        let palette = self
            .appearances
            .of_layers(&pane.rule_profiles, pane.profile.as_deref())
            .palette;
        let window = {
            let term = pane.terminal.term.lock();
            let mut timeline = pane::lock(&pane.terminal.timeline);
            let ids = match target {
                BlockTarget::Selection => block_actions::targets(&timeline, &pane.block_selection),
                BlockTarget::One(id) => vec![id],
            };
            let Some(document) = Document::capture(&timeline, &ids) else {
                return;
            };
            let overrides = *term.colors();
            // Wrapping only adds rows: more lines than rows of a picture never fit.
            let fits = document.line_count() as f32 * cell_height <= max_side as f32;
            let frame = fits.then(|| {
                Frame::export(
                    &mut timeline,
                    &document,
                    &palette,
                    &overrides,
                    alacritty_terminal::grid::Dimensions::columns(&*term),
                    lang,
                    &graphics::lock(&pane.terminal.images),
                )
            });
            ExportWindow::new(document, palette, overrides, frame, font, max_side)
        };
        let format = export_state::path()
            .map(|file| ExportState::load(&file).format)
            .unwrap_or_default();
        self.ensure_egui(event_loop);
        self.overlay = Some(Overlay::Export(Box::new(window)));
        self.clear_composition();
        self.window.set_ime_allowed(false);
        self.select_export_format(format);
        self.update_hover(false);
        self.update_pointer();
    }

    fn select_export_format(&mut self, format: Format) {
        let lang = self.lang;
        let renderer = &mut self.renderer;
        if let Some(Overlay::Export(window)) = &mut self.overlay {
            window.select(format, lang, |frame, font| renderer.export_png(frame, font));
            self.window.request_redraw();
        }
    }

    /// Carries out what the export window asked in the last egui frame.
    pub(super) fn export_request(&mut self, request: Request) {
        match request {
            Request::Select(format) => self.select_export_format(format),
            Request::Copy => self.copy_export(),
            Request::Close => self.close_export(),
        }
    }

    /// Copies the shown format and closes the window, its format remembered; a failure
    /// shows in the window.
    fn copy_export(&mut self) {
        let lang = self.lang;
        let Some(Overlay::Export(window)) = &mut self.overlay else {
            return;
        };
        let Some(payload) = window.payload(lang) else {
            return;
        };
        let format = window.format;
        if let Err(error) = put(self.clipboard.as_mut(), payload) {
            log::warn!("cannot copy the exported blocks: {error:#}");
            window.error = Some(i18n::text(
                lang,
                &Msg::ExportCopyFailed(format!("{error:#}")),
            ));
            self.window.request_redraw();
            return;
        }
        if let Some(file) = export_state::path()
            && let Err(error) = (ExportState { format }).save(&file)
        {
            log::warn!("cannot save {}: {error}", file.display());
        }
        self.close_export();
    }

    pub(super) fn close_export(&mut self) {
        if !self.export_open() {
            return;
        }
        self.overlay = None;
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
        self.drop_unused_egui();
        self.update_hover(false);
        self.update_pointer();
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::term::color::Colors;

    use super::*;
    use crate::renderer::GridSize;
    use crate::timeline::export::testing::document;
    use crate::timeline::testing::Session as Shell;

    fn window(session: &mut Shell, fits: bool) -> ExportWindow {
        let document = document(session);
        let frame = fits.then(|| {
            Frame::export(
                &mut session.timeline,
                &document,
                &Palette::default(),
                &Colors::default(),
                40,
                Lang::EnUs,
                &graphics::ImageStore::default(),
            )
        });
        ExportWindow::new(
            document,
            Arc::new(Palette::default()),
            Colors::default(),
            frame,
            GridSize::new(14.0).into(),
            8192,
        )
    }

    fn shell() -> Shell {
        let mut session = Shell::new(1000);
        session.command("ls", &["\x1b[31mred\x1b[0m & <b>"], 0);
        session
    }

    fn png() -> Vec<u8> {
        let pixels = graphics::Pixels::new(2, 1, vec![255; 8]).unwrap();
        crate::platform::clipboard::encode_png(&pixels, None).unwrap()
    }

    #[test]
    fn each_text_format_copies_its_rendering() {
        let mut window = window(&mut shell(), true);
        let mut copy = |format| {
            window.select(format, Lang::EnUs, |_, _| panic!("no picture asked"));
            window.payload(Lang::EnUs).unwrap()
        };
        let Payload::Text(markdown) = copy(Format::Markdown) else {
            panic!("text expected");
        };
        assert!(markdown.contains("$ ls"));
        let Payload::Text(ansi) = copy(Format::Ansi) else {
            panic!("text expected");
        };
        assert!(ansi.contains("\x1b[31mred"));
        let Payload::Html { html, text } = copy(Format::Html) else {
            panic!("rich text expected");
        };
        assert!(html.contains("&lt;b&gt;"));
        assert!(text.contains("red & <b>") && !text.contains('\x1b'));
    }

    #[test]
    fn the_preview_of_the_colored_formats_hides_the_sequences() {
        let mut window = window(&mut shell(), true);
        window.select(Format::Ansi, Lang::EnUs, |_, _| panic!("no picture asked"));
        let Preview::Colored { lines, .. } = &window.preview else {
            panic!("colors expected");
        };
        assert_eq!(lines[0][0].text, "$ ls");
        assert_eq!(lines[1][0].text, "red");
        assert_ne!(lines[1][0].fg, lines[1][1].fg);
        assert!(lines.iter().flatten().all(|p| !p.text.contains('\x1b')));
    }

    #[test]
    fn the_picture_is_drawn_once_when_first_selected() {
        let mut window = window(&mut shell(), true);
        let mut draws = 0;
        let bytes = png();
        for format in [Format::Markdown, Format::Png, Format::Html, Format::Png] {
            window.select(format, Lang::EnUs, |_, _| {
                draws += 1;
                Ok(bytes.clone())
            });
        }
        assert_eq!(draws, 1);
        assert!(matches!(window.preview, Preview::Picture { .. }));
        assert_eq!(window.payload(Lang::EnUs), Some(Payload::Picture(bytes)));
    }

    #[test]
    fn a_picture_too_large_is_explained_and_not_copied() {
        for fits in [false, true] {
            let mut window = window(&mut shell(), fits);
            window.select(Format::Png, Lang::EnUs, |_, _| {
                Err(ExportError::TooLarge {
                    width: 1,
                    height: 9000,
                    max: 8192,
                })
            });
            let Preview::Unavailable(why) = &window.preview else {
                panic!("a message expected");
            };
            assert_eq!(*why, i18n::text(Lang::EnUs, &Msg::ExportTooLarge(8192)));
            assert_eq!(window.payload(Lang::EnUs), None);
        }
    }
}
