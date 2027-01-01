//! The export window of a session (`export_block`): the blocks copied when it opens,
//! what it hides in them, the preview of each format, the copy to the clipboard and the
//! save to a file. Drawn by [`view`] in the egui layer, over the whole window.

pub mod view;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use egui::{Color32, ColorImage};
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::platform::atomic_file::write_atomic;
use crate::platform::{clipboard, opener};
use crate::renderer::GridFont;
use crate::renderer::chrome::context_menu::BlockTarget;
use crate::renderer::export::ExportError;
use crate::renderer::frame::{CapturedBlocks, Frame};
use crate::renderer::graphics::{self, ImageStore};
use crate::state::export::{self as export_state, ExportState};
use crate::state::history::replay;
use crate::terminal::{UserEvent, pane, process};
use crate::theme::palette::Palette;
use crate::timeline::export::lines::{self, Position, Source};
use crate::timeline::export::redact::{BlockMarks, Identity, Redacted, Redaction, redact};
use crate::timeline::export::{Document, ExportBlock, Format, Span, ansi, html, markdown};
use crate::timeline::{Timeline, block_actions};

use self::view::{Content, Piece, Preview, Request, Selection};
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

/// How many times too long a document may be and still be captured, for what the user
/// may hide by hand.
const HAND_MASKED: f32 = 4.0;

/// Tells the export windows apart: the answer of a file dialog goes to the one that
/// asked.
static NEXT_WINDOW: AtomicU64 = AtomicU64::new(0);

/// What the picture is built from.
struct PictureSource {
    /// The rows of the blocks, copied when the window opened.
    blocks: CapturedBlocks,
    /// The images of the pane of the blocks.
    images: Arc<Mutex<ImageStore>>,
    failure_dashes: bool,
}

/// The open export window.
pub(super) struct ExportWindow {
    /// The blocks as the terminal shows them.
    document: Document,
    /// Who the user is, here and on the machines of the blocks.
    identity: Identity,
    redaction: Redaction,
    /// `document` with what `redaction` hides replaced: what is shown, copied and saved.
    redacted: Document,
    /// What `redacted` replaced, by block and line of `document`.
    marks: Vec<BlockMarks>,
    /// Where each line of a text preview comes from.
    sources: Vec<Option<Source>>,
    /// What is selected in the text preview.
    selection: Option<Selection>,
    palette: Arc<Palette>,
    /// Colors the program changed.
    overrides: Colors,
    /// `None` when the blocks have too many lines to fit a picture.
    source: Option<PictureSource>,
    /// What the picture is drawn from, built from `source`.
    frame: Option<Frame>,
    font: GridFont,
    /// Longest side of a picture, in pixels.
    max_side: u32,
    format: Format,
    preview: Preview,
    /// The picture, drawn when its format is selected first; `Err` says why there is
    /// none.
    picture: Option<Result<Vec<u8>, UiText>>,
    /// Why the last copy or save failed.
    error: Option<UiText>,
    id: u64,
    /// What the open file dialog saves.
    saving: Option<Saving>,
}

/// What a save writes, taken when its dialog was asked for: the window may change while
/// it is open.
struct Saving {
    state: ExportState,
    contents: Vec<u8>,
}

impl ExportWindow {
    fn new(
        document: Document,
        palette: Arc<Palette>,
        overrides: Colors,
        source: Option<PictureSource>,
        font: GridFont,
        max_side: u32,
        lang: Lang,
    ) -> Self {
        let mut window = ExportWindow {
            document,
            identity: Identity::default(),
            redaction: Redaction {
                secrets: ExportState::default().mask_secrets,
                ..Redaction::default()
            },
            redacted: Document { blocks: Vec::new() },
            marks: Vec::new(),
            sources: Vec::new(),
            selection: None,
            palette,
            overrides,
            source,
            frame: None,
            font,
            max_side,
            format: Format::default(),
            preview: Preview::Plain(Vec::new()),
            picture: None,
            error: None,
            id: NEXT_WINDOW.fetch_add(1, Ordering::Relaxed),
            saving: None,
        };
        window.redact(lang);
        window
    }

    /// Applies `redaction` to the document and to the picture.
    fn redact(&mut self, lang: Lang) {
        let Redacted { document, marks } = redact(&self.document, &self.identity, &self.redaction);
        self.redacted = document;
        self.marks = marks;
        self.build_frame(lang);
    }

    /// Shows `value` everywhere.
    fn restore(&mut self, value: String, lang: Lang) {
        self.redaction.restored.insert(value);
        self.redact(lang);
    }

    /// Hides `value` again, as what hid it before.
    fn hide_again(&mut self, value: &str, lang: Lang) {
        self.redaction.restored.remove(value);
        self.redact(lang);
    }

    /// Hides everywhere what is selected between two positions of the preview.
    fn mask_selected(&mut self, from: Position, to: Position, lang: Lang) {
        let values = lines::selected_values(&self.document, &self.sources, from, to);
        if values.is_empty() {
            return;
        }
        for value in values {
            self.redaction.restored.remove(&value);
            self.redaction.added.insert(value);
        }
        self.redact(lang);
    }

    /// Whether to hide the detected secrets and the identity of the user; the preview
    /// follows at the next [`ExportWindow::select`].
    fn mask(&mut self, secrets: bool, identity: bool, lang: Lang) {
        if (self.redaction.secrets, self.redaction.identity) != (secrets, identity) {
            self.redaction.secrets = secrets;
            self.redaction.identity = identity;
            self.redact(lang);
        }
    }

    /// What is remembered once the window has copied or saved.
    fn state(&self) -> ExportState {
        ExportState {
            format: self.format,
            mask_secrets: self.redaction.secrets,
            mask_identity: self.redaction.identity,
        }
    }

    /// Builds the frame of the picture with the marks applied, and forgets the picture
    /// drawn from the previous one.
    fn build_frame(&mut self, lang: Lang) {
        let marks = &self.marks;
        self.picture = None;
        self.frame = self.source.as_ref().map(|source| {
            let mut frame = Frame::export(
                &source.blocks,
                marks,
                &self.palette,
                &self.overrides,
                lang,
                &graphics::lock(&source.images),
            );
            frame.failure_dashes = source.failure_dashes;
            frame
        });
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
        // The lines change: what was selected may be elsewhere.
        self.selection = None;
        self.sources = match format {
            Format::Markdown => markdown::sources(&self.document, &self.marks),
            Format::Html | Format::Ansi => lines::colored(&self.document, &self.marks),
            Format::Png => Vec::new(),
        };
        self.preview = match format {
            Format::Markdown => Preview::Plain(
                markdown::render(&self.redacted)
                    .lines()
                    .map(str::to_owned)
                    .collect(),
            ),
            Format::Html | Format::Ansi => self.colored(),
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
                            &Msg::Terminal(TerminalMsg::ExportPictureFailed {
                                error: error.to_string(),
                            }),
                        )),
                    },
                    Err(why) => Preview::Unavailable(why.clone()),
                }
            }
        };
    }

    /// The command, the output and the status of each block, in the colors of the theme.
    fn colored(&self) -> Preview {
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
        for (index, block) in self.redacted.blocks.iter().enumerate() {
            if index > 0 {
                lines.push(Vec::new());
            }
            // One line of the preview for each line of the command.
            if let Some(command) = block.prompted_command() {
                lines.extend(command.split('\n').map(|line| plain(line.to_owned())));
            }
            lines.extend(pieces(
                &self.palette,
                &self.overrides,
                background,
                &block.lines,
            ));
        }
        Preview::Colored {
            background,
            foreground,
            lines,
        }
    }

    /// What copying the shown format puts in the clipboard; `None` without a picture.
    fn payload(&self) -> Option<Payload> {
        self.payload_of(self.format)
    }

    fn payload_of(&self, format: Format) -> Option<Payload> {
        Some(match format {
            Format::Markdown => Payload::Text(markdown::render(&self.redacted)),
            Format::Ansi => Payload::Text(ansi::render(&self.redacted)),
            Format::Html => Payload::Html {
                html: html::render(&self.redacted, &self.palette, &self.overrides),
                text: self.redacted.plain_text(),
            },
            Format::Png => Payload::Picture(self.picture.as_ref()?.as_ref().ok()?.clone()),
        })
    }

    /// What a file of `format` holds; `None` without a picture.
    fn contents(&self, format: Format) -> Option<Vec<u8>> {
        Some(match self.payload_of(format)? {
            Payload::Text(text) => text.into_bytes(),
            Payload::Html { html, .. } => html.into_bytes(),
            Payload::Picture(png) => png,
        })
    }

    /// The format a file dialog is now asked for, its file holding what is shown;
    /// `None` while one is open or when there is nothing to save.
    fn start_saving(&mut self) -> Option<Format> {
        if self.saving.is_some() || matches!(self.preview, Preview::Unavailable(_)) {
            return None;
        }
        self.saving = Some(Saving {
            state: self.state(),
            contents: self.contents(self.format)?,
        });
        self.error = None;
        Some(self.format)
    }

    /// The answer of the file dialog of the window `id`: what to remember of the file
    /// written. `None` when the dialog was dismissed or belongs to another window, or
    /// when writing failed, which then shows in the window.
    fn save(&mut self, id: u64, path: Option<&Path>, lang: Lang) -> Option<ExportState> {
        if id != self.id {
            return None;
        }
        let saving = self.saving.take()?;
        let path = path?;
        if let Err(error) = write_atomic(path, saving.contents) {
            log::warn!("cannot write {}: {error}", path.display());
            self.error = Some(i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::ExportSaveFailed {
                    error: error.to_string(),
                }),
            ));
            return None;
        }
        Some(saving.state)
    }

    /// One frame of the window.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, lang: Lang) -> Option<Request> {
        let content = Content {
            blocks: self.document.blocks.len(),
            format: self.format,
            redaction: &self.redaction,
            preview: &mut self.preview,
            sources: &self.sources,
            selection: &mut self.selection,
            error: self.error.as_ref(),
        };
        view::show(ui, lang, content)
    }
}

/// Whether the rows of `document` may be worth capturing for a picture. Wrapping only
/// adds rows, so more lines than rows of a picture do not fit as they are. Masking drops
/// lines: a document a few times too long may fit once a passage is hidden by hand, and
/// one longer still once its secrets are. The picture drawn is checked again.
fn may_fit_a_picture(document: &Document, cell_height: f32, max_side: u32) -> bool {
    let height = |document: &Document| document.line_count() as f32 * cell_height;
    let secrets = Redaction {
        secrets: true,
        ..Redaction::default()
    };
    height(document) <= HAND_MASKED * max_side as f32
        || height(&redact(document, &Identity::default(), &secrets).document) <= max_side as f32
}

/// Who the user is on this machine.
fn local_identity() -> Identity {
    Identity {
        users: process::current_user().into_iter().collect(),
        hosts: opener::hostname().into_iter().collect(),
        homes: std::env::var_os("HOME")
            .map(|home| home.to_string_lossy().into_owned())
            .into_iter()
            .collect(),
    }
}

/// Adds to `identity` the user and the machine of the remote shell `host`, a
/// `user@host`.
fn add_remote(identity: &mut Identity, host: &str) {
    let machine = match host.rsplit_once('@') {
        Some((user, machine)) => {
            identity.users.insert(user.to_owned());
            machine
        }
        None => host,
    };
    identity.hosts.insert(machine.to_owned());
}

/// Who the user is in the blocks of `document`: here, and on the remote machines they
/// ran on, whose home directories `timeline` knows.
fn identity_of(timeline: &Timeline, document: &Document) -> Identity {
    let mut identity = local_identity();
    let blocks = document.blocks.iter();
    for host in blocks.filter_map(|block| timeline.block(block.id)?.host.as_deref()) {
        add_remote(&mut identity, host);
        let homes = timeline.remote_homes(host).map(str::to_owned);
        identity.homes.extend(homes);
    }
    identity
}

/// The name proposed for the file: never the command, which may hold a secret.
fn file_name(format: Format) -> &'static str {
    match format {
        Format::Markdown => "graphene-export.md",
        Format::Html => "graphene-export.html",
        Format::Ansi => "graphene-export.ansi",
        Format::Png => "graphene-export.png",
    }
}

/// Opens the system save dialog over `parent` and sends its answer to the event loop.
/// Must run on the main thread (macOS); the answer is waited for in a thread.
fn ask_path(
    parent: &Window,
    format: Format,
    window: u64,
    proxy: EventLoopProxy<UserEvent>,
) -> std::io::Result<()> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(parent)
        .set_file_name(file_name(format))
        .save_file();
    thread::Builder::new()
        .name("save-dialog".to_owned())
        .spawn(move || {
            let path: Option<PathBuf> = pollster::block_on(dialog).map(|file| file.path().into());
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = proxy.send_event(UserEvent::ExportPath { window, path });
        })
        .map(drop)
}

/// Remembers the choices of a copy or save that succeeded.
fn remember(state: ExportState) {
    if let Some(file) = export_state::path()
        && let Err(error) = state.save(&file)
    {
        log::warn!("cannot save {}: {error}", file.display());
    }
}

/// `lines` in the colors of `palette`, a default background left out.
pub(super) fn pieces(
    palette: &Palette,
    overrides: &Colors,
    background: Color32,
    lines: &[Vec<Span>],
) -> Vec<Vec<Piece>> {
    lines
        .iter()
        .map(|spans| {
            spans
                .iter()
                .map(|span| {
                    let (fg, bg) = palette.cell_colors(span.fg, span.bg, span.flags, overrides);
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

pub(super) fn color32(color: Rgb) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

fn failure(error: &ExportError, lang: Lang) -> UiText {
    let msg = match error {
        ExportError::TooLarge { max, .. } => {
            Msg::Terminal(TerminalMsg::ExportTooLarge { max: *max })
        }
        ExportError::Render(error) => {
            log::warn!("cannot draw the exported blocks: {error:#}");
            Msg::Terminal(TerminalMsg::ExportPictureFailed {
                error: format!("{error:#}"),
            })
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

    /// Opens the export window on the blocks `target` of the active pane, with the
    /// choices used last; nothing without a finished command among them.
    pub(super) fn open_export(&mut self, target: BlockTarget) {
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
            let identity = identity_of(&timeline, &document);
            let fits = may_fit_a_picture(&document, cell_height, max_side);
            let source = fits.then(|| PictureSource {
                blocks: CapturedBlocks::capture(
                    &mut *timeline,
                    &document,
                    alacritty_terminal::grid::Dimensions::columns(&*term),
                ),
                images: Arc::clone(&pane.terminal.images),
                failure_dashes: self.blocks.failure_dashes,
            });
            let mut window =
                ExportWindow::new(document, palette, overrides, source, font, max_side, lang);
            window.identity = identity;
            window
        };
        self.show_export(window);
    }

    /// Opens the export window on a block of the history, `output` being its stored
    /// output, drawn in the colors of the history window and at the width of the active
    /// pane. `host` is the `user@host` of a remote block.
    pub(super) fn open_history_export(
        &mut self,
        block: ExportBlock,
        output: &str,
        host: Option<&str>,
        palette: Arc<Palette>,
        overrides: Colors,
    ) {
        let Some(id) = self.workspace.active_pane_id() else {
            return;
        };
        let Some(font) = self.pane_font(id) else {
            return;
        };
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        let columns = alacritty_terminal::grid::Dimensions::columns(&*pane.terminal.term.lock());
        let max_side = self.renderer.max_picture_side();
        let cell_height = self.renderer.cell_size_at(font).height;
        let document = Document {
            blocks: vec![block],
        };
        let fits = may_fit_a_picture(&document, cell_height, max_side);
        let source = fits.then(|| PictureSource {
            blocks: CapturedBlocks::capture(
                &mut replay::screen(output, columns),
                &document,
                columns,
            ),
            // The history records no image.
            images: Arc::default(),
            failure_dashes: self.blocks.failure_dashes,
        });
        let mut window = ExportWindow::new(
            document, palette, overrides, source, font, max_side, self.lang,
        );
        // The history records no remote home directory.
        window.identity = local_identity();
        if let Some(host) = host {
            add_remote(&mut window.identity, host);
        }
        self.show_export(window);
    }

    /// Puts `window` over the window, with the choices used last.
    fn show_export(&mut self, mut window: ExportWindow) {
        let state = export_state::path()
            .map(|file| ExportState::load(&file))
            .unwrap_or_default();
        window.mask(state.mask_secrets, state.mask_identity, self.lang);
        self.overlay = Some(Overlay::Export(Box::new(window)));
        self.clear_composition();
        self.window.set_ime_allowed(false);
        self.select_export_format(state.format);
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
            Request::MaskSecrets(on) => self.mask_export(Some(on), None),
            Request::MaskIdentity(on) => self.mask_export(None, Some(on)),
            Request::Restore(value) => self.correct_export(|window, lang| {
                window.restore(value, lang);
            }),
            Request::HideAgain(value) => self.correct_export(|window, lang| {
                window.hide_again(&value, lang);
            }),
            Request::Mask { from, to } => self.correct_export(|window, lang| {
                window.mask_selected(from, to, lang);
            }),
            Request::Copy => self.copy_export(),
            Request::Save => self.save_export(),
            Request::Close => self.close_export(),
        }
    }

    /// Applies the checkbox which changed to the open window.
    fn mask_export(&mut self, secrets: Option<bool>, identity: Option<bool>) {
        self.correct_export(|window, lang| {
            let secrets = secrets.unwrap_or(window.redaction.secrets);
            let identity = identity.unwrap_or(window.redaction.identity);
            window.mask(secrets, identity, lang);
        });
    }

    /// Changes what the open window hides, and shows it.
    fn correct_export(&mut self, correct: impl FnOnce(&mut ExportWindow, Lang)) {
        let lang = self.lang;
        let Some(Overlay::Export(window)) = &mut self.overlay else {
            return;
        };
        correct(window, lang);
        let format = window.format;
        self.select_export_format(format);
    }

    /// Copies the shown format and closes the window, its choices remembered; a failure
    /// shows in the window.
    fn copy_export(&mut self) {
        let lang = self.lang;
        let Some(Overlay::Export(window)) = &mut self.overlay else {
            return;
        };
        let Some(payload) = window.payload() else {
            return;
        };
        let state = window.state();
        if let Err(error) = put(self.clipboard.as_mut(), payload) {
            log::warn!("cannot copy the exported blocks: {error:#}");
            window.error = Some(i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::ExportCopyFailed {
                    error: format!("{error:#}"),
                }),
            ));
            self.window.request_redraw();
            return;
        }
        remember(state);
        self.close_export();
    }

    /// Asks for the file to write the shown format to, see [`Session::export_path`].
    fn save_export(&mut self) {
        let lang = self.lang;
        let Some(Overlay::Export(window)) = &mut self.overlay else {
            return;
        };
        let Some(format) = window.start_saving() else {
            return;
        };
        if let Err(error) = ask_path(&self.window, format, window.id, self.proxy.clone()) {
            log::warn!("cannot open the save dialog: {error}");
            window.saving = None;
            window.error = Some(i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::ExportSaveFailed {
                    error: error.to_string(),
                }),
            ));
        }
        self.window.request_redraw();
    }

    /// The answer of the save dialog of the export window `id`: a file written closes
    /// the window, its choices remembered. Ignored once that window is closed.
    pub(super) fn export_path(&mut self, id: u64, path: Option<PathBuf>) {
        let lang = self.lang;
        let Some(Overlay::Export(window)) = &mut self.overlay else {
            return;
        };
        match window.save(id, path.as_deref(), lang) {
            Some(state) => {
                remember(state);
                self.close_export();
            }
            None => self.window.request_redraw(),
        }
    }

    /// Whether the export window waits for the answer of its save dialog.
    pub(super) fn export_saving(&self) -> bool {
        matches!(&self.overlay, Some(Overlay::Export(window)) if window.saving.is_some())
    }

    pub(super) fn close_export(&mut self) {
        if !self.export_open() {
            return;
        }
        self.overlay = None;
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
        self.release_egui_views();
        self.update_hover(false);
        self.update_pointer();
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests;
