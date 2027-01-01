//! PTY thread: reads the shell output into `Term` and writes the user input.
//!
//! Replaces `alacritty_terminal::event_loop::EventLoop` with the same structure (one
//! `polling::Poller`, a write queue, `Msg::{Input, Resize, Shutdown}`, child exit and
//! synchronized updates), so the parse step is ours and the byte stream can be split.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroUsize;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Instant;

use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::thread;
use alacritty_terminal::tty::{self, EventedPty};
use alacritty_terminal::vte::ansi::Processor;
use log::{debug, error, warn};
use polling::{Event as PollingEvent, Events, PollMode, Poller};

use crate::input::keyboard_protocol::ModifyOtherKeys;
use crate::input::{self, input_editor};
use crate::renderer::graphics::sequence::{self, Splitter};
use crate::renderer::graphics::{Handler, Image, ImageStore, StoreHandler};
use crate::terminal::tmux::Gateway;
use crate::terminal::tmux::detect::{self, Detector};
use crate::timeline::Timeline;
use crate::timeline::run::LineAction;
use crate::timeline::signals::{Chunk, Scanner};
use alacritty_terminal::term::TermMode;

/// Max bytes read from the PTY before forcing the `Term` lock.
const READ_BUFFER_SIZE: usize = 0x10_0000;

/// Max bytes parsed while holding the `Term` lock.
pub(super) const MAX_LOCKED_READ: usize = u16::MAX as usize;

/// Poller keys registered by alacritty's unix `Pty` (`pub(crate)` there).
const PTY_READ_WRITE_TOKEN: usize = 0;
const PTY_CHILD_EVENT_TOKEN: usize = 1;

/// Messages sent to the PTY thread.
#[derive(Debug)]
pub enum Msg {
    /// Bytes to write to the PTY.
    Input(Cow<'static, [u8]>),
    /// New PTY size.
    Resize(WindowSize),
    /// Stop the thread.
    Shutdown,
}

/// Sends messages to the PTY thread and wakes its poller.
#[derive(Clone)]
pub struct Sender {
    sender: mpsc::Sender<Msg>,
    poller: Arc<Poller>,
}

impl Sender {
    pub fn send(&self, msg: Msg) {
        // The thread may already be gone (shell exited): nothing left to do.
        if self.sender.send(msg).is_ok()
            && let Err(err) = self.poller.notify()
        {
            // The message waits for the next wake-up of the thread.
            warn!("cannot wake the PTY thread: {err}");
        }
    }
}

/// Parses `bytes` into `term`. Single parse step of the read path, so the stream can be
/// split around it.
pub fn feed<L: EventListener>(processor: &mut Processor, term: &mut Term<L>, bytes: &[u8]) {
    processor.advance(term, bytes);
}

/// The reply to XTVERSION, `DCS > | <name>(<version>) ST`, with the name of
/// `TERM_PROGRAM`.
const VERSION_REPORT: &str = concat!("\x1bP>|graphene(", env!("GRAPHENE_VERSION"), ")\x1b\\");

/// The program's requests found in the stream, which `Term` does not implement: its
/// modifyOtherKeys level, and the replies to its queries (modifyOtherKeys, XTVERSION),
/// to write to the PTY after the read.
#[derive(Debug, Default)]
pub struct Keyboard {
    pub modify_other_keys: ModifyOtherKeys,
    pub replies: Vec<u8>,
}

/// Parses `bytes` into `term` and applies the block signals and screen clears found in
/// them to `timeline`, each one right after the bytes of its sequence, so the live grid
/// holds everything the shell wrote before it. The modifyOtherKeys requests and the
/// XTVERSION query go to `keyboard`. `now` is the time of the read.
pub fn process<L: EventListener>(
    scanner: &mut Scanner,
    processor: &mut Processor,
    timeline: &mut Timeline,
    keyboard: &mut Keyboard,
    term: &mut Term<L>,
    bytes: &[u8],
    now: Instant,
) {
    for chunk in scanner.split(bytes) {
        match chunk {
            Chunk::Bytes(bytes) => {
                feed(processor, term, bytes);
                timeline.apply(term, Chunk::Bytes(bytes), now);
            }
            Chunk::ModifyOtherKeys(level) => keyboard.modify_other_keys.set(level),
            Chunk::ModifyOtherKeysQuery => {
                let report = keyboard.modify_other_keys.report();
                keyboard.replies.extend_from_slice(&report);
            }
            Chunk::VersionQuery => keyboard
                .replies
                .extend_from_slice(VERSION_REPORT.as_bytes()),
            chunk => {
                // A synchronized update holds bytes back: flush them so the live grid is
                // up to date.
                if processor.sync_bytes_count() > 0 {
                    processor.stop_sync(term);
                }
                timeline.apply(term, chunk, now);
            }
        }
    }
}

/// Read path of the PTY output: cuts the image sequences out of `bytes` first, so an
/// image payload is never seen by the block signal scanner; the VT bytes go through
/// [`process`], and each image sequence or full reset reaches `graphics` right after the
/// bytes before it are applied to `term`. A full reset also sets the modifyOtherKeys
/// level of `keyboard` back to 0. `now` is the time of the read.
#[allow(
    clippy::too_many_arguments,
    reason = "the read path state, borrowed piecewise"
)]
pub fn handle_output<L: EventListener>(
    splitter: &mut Splitter,
    scanner: &mut Scanner,
    processor: &mut Processor,
    timeline: &mut Timeline,
    keyboard: &mut Keyboard,
    graphics: &mut impl Handler,
    term: &mut Term<L>,
    bytes: &[u8],
    now: Instant,
) {
    for chunk in splitter.feed(bytes) {
        match chunk {
            sequence::Chunk::Vt(bytes) => {
                process(scanner, processor, timeline, keyboard, term, &bytes, now);
            }
            sequence::Chunk::Kitty(payload) => {
                flush_sync(processor, timeline, term, now);
                graphics.image(term, Image::Kitty(payload));
            }
            sequence::Chunk::Sixel(body) => {
                flush_sync(processor, timeline, term, now);
                graphics.image(term, Image::Sixel(body));
            }
            sequence::Chunk::Reset => {
                flush_sync(processor, timeline, term, now);
                graphics.reset(term);
                keyboard.modify_other_keys.set(0);
            }
        }
    }
}

/// Applies the bytes held by a synchronized update, so the cursor is where the next
/// sequence belongs.
fn flush_sync<L: EventListener>(
    processor: &mut Processor,
    timeline: &mut Timeline,
    term: &mut Term<L>,
    now: Instant,
) {
    if processor.sync_bytes_count() > 0 {
        processor.stop_sync(term);
        // The flushed bytes may leave the alternate screen: release the signals held
        // meanwhile.
        timeline.apply(term, Chunk::Bytes(&[]), now);
    }
}

/// What [`Timeline::line_run`] has to write to the shell now.
fn line_bytes(timeline: &mut Timeline, mode: TermMode) -> Option<Vec<u8>> {
    let reading = mode.contains(TermMode::BRACKETED_PASTE);
    Some(match timeline.line_run.take(reading)? {
        LineAction::Enter(directory) => {
            let mut bytes = input::paste_bytes(&directory, mode).bytes;
            bytes.extend_from_slice(input_editor::ENTER_DIRECTORY);
            bytes
        }
        LineAction::Run(command) => {
            let mut bytes = input::paste_bytes(&command, mode).bytes;
            bytes.push(b'\r');
            bytes
        }
        LineAction::Restore => input_editor::RESTORE_LINE.to_vec(),
    })
}

/// Pending writes to the PTY, in order.
#[derive(Default)]
pub struct WriteQueue {
    pending: VecDeque<Cow<'static, [u8]>>,
    /// Bytes of the front buffer already written.
    written: usize,
}

impl WriteQueue {
    pub fn push(&mut self, bytes: Cow<'static, [u8]>) {
        if !bytes.is_empty() {
            self.pending.push_back(bytes);
        }
    }

    pub fn needs_write(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Writes as much as `writer` accepts. Stops without error when it would block or
    /// accepts nothing; the rest stays queued.
    pub fn flush(&mut self, writer: &mut impl Write) -> io::Result<()> {
        while let Some(front) = self.pending.front() {
            match writer.write(&front[self.written..]) {
                Ok(0) => break,
                Ok(n) => {
                    self.written += n;
                    if self.written >= front.len() {
                        self.pending.pop_front();
                        self.written = 0;
                    }
                }
                Err(err) => match err.kind() {
                    ErrorKind::Interrupted | ErrorKind::WouldBlock => break,
                    _ => return Err(err),
                },
            }
        }
        Ok(())
    }
}

/// The PTY thread before it is spawned.
pub struct PtyLoop<T, L: EventListener> {
    poller: Arc<Poller>,
    pty: T,
    rx: Receiver<Msg>,
    tx: mpsc::Sender<Msg>,
    term: Arc<FairMutex<Term<L>>>,
    /// Locked after `term`, never before.
    timeline: Arc<Mutex<Timeline>>,
    /// Session token expected in the block signals.
    token: String,
    /// Locked after `term` and `timeline`, never before.
    images: Arc<Mutex<ImageStore>>,
    /// Size at spawn: the pixel size of a cell sizes the kitty placements.
    size: WindowSize,
    /// The modifyOtherKeys level set by the program, read by the keyboard path.
    modify_other_keys: ModifyOtherKeys,
    /// Reads the tmux control mode, given to the reader when the thread starts.
    tmux: Option<Gateway>,
    event_proxy: L,
}

/// Mutable state of the running thread.
struct State {
    writes: WriteQueue,
    reader: OutputReader,
}

/// The parse state of one pane's output, whatever its source: the PTY of the
/// [`PtyLoop`], or the frames of the multiplexing server (`mux::client`). Counts the
/// bytes it is given, so each one has an absolute offset since the pane started.
pub struct OutputReader {
    processor: Processor,
    splitter: Splitter,
    scanner: Scanner,
    keyboard: Keyboard,
    graphics: StoreHandler,
    /// Bytes parsed since the pane started: the offset of the next one.
    received: u64,
    /// The last byte parsed was `ESC`: a `\` first in the next bytes ends a sequence.
    after_esc: bool,
    /// Changes to the journal since the last [`take_patches`](Self::take_patches).
    patches: Vec<OutputPatch>,
    /// Takes the protocol of `tmux -CC` out of the output.
    detector: Detector,
    /// Reads that protocol; without one, it is dropped.
    tmux: Option<Gateway>,
    /// The protocol found since the last [`dispatch_tmux`](Self::dispatch_tmux).
    tmux_steps: Vec<TmuxStep>,
    /// Bytes of the protocol among those parsed since the last [`shows`](Self::shows).
    hidden: usize,
    /// Offset of the first byte of the protocol the journal of the pane still holds, while
    /// in control mode.
    protocol: u64,
    /// The journal lost the start of the mode: the next patch puts it back.
    unmarked: bool,
}

/// A piece of the tmux protocol, waiting for the terminal to be released.
enum TmuxStep {
    Enter,
    Bytes(Vec<u8>),
    Exit,
}

/// A change to the output kept by the journal of the pane: a kitty image sequence sent by
/// temporary file or shared memory gets its in-line form, and the lines of the tmux protocol
/// already read go away, as does the run of a watch replaced by the next one. The journal of the pane on the multiplexing server replaces
/// `start..end` (absolute offsets) with `bytes`, since the source of the image is gone when
/// it is replayed, and what tmux told is no longer true. The bytes after it move by the
/// change in length, and so does the count of the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputPatch {
    pub start: u64,
    pub end: u64,
    pub bytes: Vec<u8>,
}

/// Bytes of a kitty sequence around its payload: `ESC _ G` and `ESC \`.
const KITTY_FRAME: usize = 5;

impl OutputReader {
    /// A reader for the block signals of `token`, storing the images in `images`. The
    /// pixel size of a cell in `size` sizes the kitty placements.
    pub fn new(token: &str, images: Arc<Mutex<ImageStore>>, size: WindowSize) -> Self {
        let mut graphics = StoreHandler::new(images);
        graphics.set_cell_size(size.cell_width, size.cell_height);
        Self {
            processor: Processor::new(),
            splitter: Splitter::new(),
            scanner: Scanner::new(token),
            keyboard: Keyboard::default(),
            graphics,
            received: 0,
            after_esc: false,
            patches: Vec::new(),
            detector: Detector::default(),
            tmux: None,
            tmux_steps: Vec::new(),
            hidden: 0,
            protocol: 0,
            unmarked: false,
        }
    }

    /// Hands the protocol of `tmux -CC` to `gateway`.
    pub fn with_tmux(mut self, gateway: Gateway) -> Self {
        self.tmux = Some(gateway);
        self
    }

    /// Shares the modifyOtherKeys level the reader keeps up to date with `level`, read
    /// by the keyboard path.
    pub fn with_modify_other_keys(mut self, level: ModifyOtherKeys) -> Self {
        self.keyboard.modify_other_keys = level;
        self
    }

    /// Whether the kitty images sent by temporary file or shared memory are rewritten in
    /// line, and the tmux protocol forgotten, as [`OutputPatch`]es: on for a pane of the
    /// multiplexing server, whose journal takes them; off while its kept ranges, which the
    /// server does not patch, are replayed.
    pub fn set_inline_images(&mut self, inline: bool) {
        self.graphics.set_inline_media(inline);
    }

    /// Leaves alone the image sources that reading them deletes: the output is parsed for
    /// its text only, and a window may still show the images.
    pub fn keep_image_sources(&mut self) {
        self.graphics.set_keep_sources(true);
    }

    /// Whether the images are rewritten in line (see [`OutputReader::set_inline_images`]).
    pub fn inline_images(&self) -> bool {
        self.graphics.inline_media()
    }

    /// The changes to the journal since the last call, in stream order.
    pub fn take_patches(&mut self) -> Vec<OutputPatch> {
        std::mem::take(&mut self.patches)
    }

    /// Takes the next byte for the one at the absolute offset `offset`: the output is
    /// replayed from there.
    pub fn seek(&mut self, offset: u64) {
        self.received = offset;
    }

    /// The pixel size of a cell changed (new font size or scale).
    pub fn set_cell_size(&mut self, width: u16, height: u16) {
        self.graphics.set_cell_size(width, height);
    }

    /// Bytes parsed since the pane started.
    pub fn received(&self) -> u64 {
        self.received
    }

    /// Parses `bytes` into `term`, `timeline` and the image store (see
    /// [`handle_output`]). Returns the kitty graphics and modifyOtherKeys replies to
    /// write back to the program, if any.
    ///
    /// The bytes are parsed in pieces that each end with a string terminator (`BEL` or
    /// `ESC \`), so the signal a piece holds ends with it: the timeline is told the
    /// offset of that end, where the block the signal opens starts.
    ///
    /// The protocol of `tmux -CC` never reaches `term`. It is counted, then kept for
    /// [`OutputReader::dispatch_tmux`], to call once `term` is released.
    pub fn parse<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        timeline: &mut Timeline,
        bytes: &[u8],
        now: Instant,
    ) -> Option<Vec<u8>> {
        if let Some(gateway) = &self.tmux
            && gateway.handle().take_forced()
            && self.detector.in_control()
        {
            self.detector.leave();
            if self.inline_images() {
                // With its start: replayed, the journal would enter the mode again.
                let start = self.protocol.saturating_sub(detect::ENTER.len() as u64);
                self.patch(start, self.received, Vec::new());
            }
        }
        for piece in terminated_pieces(bytes, self.after_esc) {
            // Offset of the end of each chunk.
            let mut at = self.received - self.detector.held() as u64;
            self.received += piece.len() as u64;
            timeline.set_offset(self.received);
            for chunk in self.detector.feed(piece) {
                let bytes = match chunk {
                    detect::Chunk::Terminal(bytes) => {
                        at += bytes.len() as u64;
                        bytes
                    }
                    detect::Chunk::Control(bytes) => {
                        at += bytes.len() as u64;
                        self.hidden += bytes.len();
                        self.keep_tmux(&bytes);
                        continue;
                    }
                    detect::Chunk::Enter => {
                        at += detect::ENTER.len() as u64;
                        self.protocol = at;
                        self.tmux_steps.push(TmuxStep::Enter);
                        continue;
                    }
                    detect::Chunk::Exit => {
                        // At once, for the blocks that follow to have their offsets.
                        self.forget_protocol(at);
                        at = self.protocol + detect::EXIT.len() as u64;
                        timeline.set_offset(self.received);
                        self.tmux_steps.push(TmuxStep::Exit);
                        continue;
                    }
                };
                handle_output(
                    &mut self.splitter,
                    &mut self.scanner,
                    &mut self.processor,
                    timeline,
                    &mut self.keyboard,
                    &mut self.graphics,
                    term,
                    &bytes,
                    now,
                );
            }
            // A kitty sequence ends with its piece.
            if let Some(inline) = self.graphics.take_inline() {
                let end = self.received;
                let start = end.saturating_sub((inline.replaced + KITTY_FRAME) as u64);
                let mut bytes = Vec::with_capacity(inline.payload.len() + KITTY_FRAME);
                bytes.extend_from_slice(b"\x1b_G");
                bytes.extend_from_slice(&inline.payload);
                bytes.extend_from_slice(b"\x1b\\");
                self.patch(start, end, bytes);
                timeline.set_offset(self.received);
            }
            // The run of a watch replaced by the one which starts.
            if let Some(cut) = timeline.take_cut() {
                if self.inline_images() {
                    self.patch(cut.start, cut.end, Vec::new());
                } else {
                    // No journal to change, but the offsets are counted alike.
                    self.received -= cut.end - cut.start;
                }
                timeline.set_offset(self.received);
            }
        }
        timeline.scan_triggers(term);
        if let Some(&last) = bytes.last() {
            self.after_esc = last == 0x1b;
        }
        let mut replies = self.graphics.take_replies();
        if let Some(line) = line_bytes(timeline, *term.mode()) {
            replies.get_or_insert_with(Vec::new).extend(line);
        }
        if !self.keyboard.replies.is_empty() {
            let keyboard = std::mem::take(&mut self.keyboard.replies);
            replies.get_or_insert_with(Vec::new).extend(keyboard);
        }
        replies
    }

    /// Has the journal replace `start..end` with `bytes`, and counts what follows from there.
    fn patch(&mut self, start: u64, end: u64, bytes: Vec<u8>) {
        self.received = self.received - (end - start) + bytes.len() as u64;
        self.patches.push(OutputPatch { start, end, bytes });
    }

    /// Takes the protocol up to the offset `end` out of the journal, except the start of the
    /// mode, which a replay needs to find itself in it.
    fn forget_protocol(&mut self, end: u64) {
        if !self.inline_images() {
            self.protocol = end;
            return;
        }
        let start = self.protocol;
        let mark = if std::mem::take(&mut self.unmarked) {
            detect::ENTER.to_vec()
        } else {
            Vec::new()
        };
        if end > start || !mark.is_empty() {
            self.protocol = start + mark.len() as u64;
            self.patch(start, end, mark);
        }
    }

    /// Takes the whole messages of tmux read so far out of the journal: tmux tells its state
    /// again to the next window. The message in progress stays, for that window to read its
    /// end. To call once they are dispatched.
    pub fn forget_tmux(&mut self) {
        if !self.detector.in_control() {
            return;
        }
        let Some(gateway) = &self.tmux else {
            return;
        };
        let kept = (gateway.unfinished() + self.detector.held()) as u64;
        self.forget_protocol(self.received - kept);
    }

    /// The output to come, replayed from the offset given to [`OutputReader::seek`], starts
    /// inside the tmux protocol.
    pub fn start_in_tmux(&mut self) {
        self.detector = Detector::inside();
        self.protocol = self.received;
        self.unmarked = true;
        self.tmux_steps.push(TmuxStep::Enter);
    }

    /// Keeps `bytes` of the tmux protocol for the gateway, if there is one.
    fn keep_tmux(&mut self, bytes: &[u8]) {
        if self.tmux.is_none() {
            return;
        }
        if let Some(TmuxStep::Bytes(last)) = self.tmux_steps.last_mut() {
            last.extend_from_slice(bytes);
        } else {
            self.tmux_steps.push(TmuxStep::Bytes(bytes.to_vec()));
        }
    }

    /// Hands the tmux protocol found by [`OutputReader::parse`] to the gateway, which
    /// parses the output of the tmux panes into their own terminals. To call without any
    /// terminal locked.
    pub fn dispatch_tmux(&mut self) {
        self.run_tmux(false);
    }

    /// The same for the protocol of a replay, which only tells whether the pane is still
    /// in control mode.
    pub fn replay_tmux(&mut self) {
        self.run_tmux(true);
    }

    fn run_tmux(&mut self, replaying: bool) {
        let steps = std::mem::take(&mut self.tmux_steps);
        let Some(gateway) = &mut self.tmux else {
            return;
        };
        for step in steps {
            match step {
                TmuxStep::Enter => gateway.enter(replaying),
                TmuxStep::Bytes(bytes) => gateway.feed(&bytes),
                TmuxStep::Exit => gateway.exit(),
            }
        }
    }

    /// The replay is over: starts the control mode when its output ends in it.
    pub fn end_tmux_replay(&mut self) {
        self.replay_tmux();
        if self.detector.in_control()
            && let Some(gateway) = &self.tmux
        {
            gateway.start();
        }
    }

    /// Leaves the tmux control mode, if on: the bytes to come do not follow the last ones.
    pub fn leave_tmux(&mut self) {
        self.detector.leave();
        self.tmux_steps.clear();
        self.unmarked = false;
    }

    /// Whether some of the last `parsed` bytes, those since the last call, reach the
    /// screen: `false` when a synchronized update holds all of them back, or when they are
    /// all of the tmux protocol, so no redraw is due.
    pub fn shows(&mut self, parsed: usize) -> bool {
        let shown = parsed.saturating_sub(std::mem::take(&mut self.hidden));
        shown > 0 && self.processor.sync_bytes_count() < shown
    }

    /// When the synchronized update in progress, if any, times out.
    pub fn sync_deadline(&self) -> Option<Instant> {
        self.processor.sync_timeout().sync_timeout()
    }

    /// Whether the last bytes parsed are in the protocol of `tmux -CC`.
    pub fn in_tmux(&self) -> bool {
        self.detector.in_control()
    }

    /// When the first synchronized update in progress in the panes of the tmux session of
    /// this one, if any, times out.
    pub fn tmux_sync_deadline(&self) -> Option<Instant> {
        self.tmux.as_ref()?.handle().sync_deadline()
    }

    /// Ends the synchronized updates of the tmux panes that timed out at `now`. To call
    /// without any terminal locked.
    pub fn end_tmux_syncs(&self, now: Instant) {
        if let Some(gateway) = &self.tmux {
            gateway.handle().end_syncs(now);
        }
    }

    /// Ends the synchronized update in progress, on its timeout: the bytes it held are
    /// applied.
    pub fn stop_sync<L: EventListener>(&mut self, term: &mut Term<L>, timeline: &mut Timeline) {
        self.processor.stop_sync(term);
        // The flushed bytes may leave the alternate screen: release the signals held
        // meanwhile.
        timeline.apply(term, Chunk::Bytes(&[]), Instant::now());
        timeline.scan_triggers(term);
    }
}

/// Cuts `bytes` after each string terminator: `BEL`, or the `\` of `ESC \` (the `ESC`
/// may end the bytes before, as `after_esc` says). The pieces put together give
/// `bytes` back.
pub fn terminated_pieces(bytes: &[u8], after_esc: bool) -> impl Iterator<Item = &[u8]> {
    let mut start = 0;
    let mut previous_esc = after_esc;
    let mut index = 0;
    std::iter::from_fn(move || {
        if start >= bytes.len() {
            return None;
        }
        while index < bytes.len() {
            let byte = bytes[index];
            let ends = byte == 0x07 || (byte == b'\\' && previous_esc);
            previous_esc = byte == 0x1b;
            index += 1;
            if ends {
                let piece = &bytes[start..index];
                start = index;
                return Some(piece);
            }
        }
        let piece = &bytes[start..];
        start = bytes.len();
        Some(piece)
    })
}

impl<T, L> PtyLoop<T, L>
where
    T: EventedPty + OnResize + Send + 'static,
    L: EventListener + Send + 'static,
{
    pub fn new(
        term: Arc<FairMutex<Term<L>>>,
        timeline: Arc<Mutex<Timeline>>,
        token: String,
        images: Arc<Mutex<ImageStore>>,
        size: WindowSize,
        event_proxy: L,
        pty: T,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        Ok(Self {
            poller: Arc::new(Poller::new()?),
            pty,
            rx,
            tx,
            term,
            timeline,
            token,
            images,
            size,
            modify_other_keys: ModifyOtherKeys::default(),
            tmux: None,
            event_proxy,
        })
    }

    /// Hands the protocol of `tmux -CC` to `gateway`.
    pub fn with_tmux(mut self, gateway: Gateway) -> Self {
        self.tmux = Some(gateway);
        self
    }

    pub fn sender(&self) -> Sender {
        Sender {
            sender: self.tx.clone(),
            poller: self.poller.clone(),
        }
    }

    /// The modifyOtherKeys level the thread keeps up to date.
    pub fn modify_other_keys(&self) -> ModifyOtherKeys {
        self.modify_other_keys.clone()
    }

    pub fn spawn(mut self) -> JoinHandle<()> {
        thread::spawn_named("PTY reader", move || self.run())
    }

    #[expect(clippy::too_many_lines, reason = "event loop of the PTY thread")]
    fn run(&mut self) {
        let mut reader = OutputReader::new(&self.token, self.images.clone(), self.size)
            .with_modify_other_keys(self.modify_other_keys.clone());
        reader.tmux = self.tmux.take();
        let mut state = State {
            writes: WriteQueue::default(),
            reader,
        };
        let mut buf = vec![0u8; READ_BUFFER_SIZE];
        let mode = PollMode::Level;
        let mut interest = PollingEvent::readable(0);

        // SAFETY: the PTY lives in `self` and is deregistered before `run` returns.
        if let Err(err) = unsafe { self.pty.register(&self.poller, interest, mode) } {
            error!("PTY registration error: {err}");
            return;
        }

        const EVENTS_CAPACITY: NonZeroUsize = NonZeroUsize::new(1024).unwrap();
        let mut events = Events::with_capacity(EVENTS_CAPACITY);
        let mut peeked: Option<Msg> = None;

        'event_loop: loop {
            let timeout = [
                state.reader.sync_deadline(),
                state.reader.tmux_sync_deadline(),
            ]
            .into_iter()
            .flatten()
            .min()
            .map(|deadline| deadline.saturating_duration_since(Instant::now()));

            events.clear();
            if let Err(err) = self.poller.wait(&mut events, timeout) {
                if err.kind() == ErrorKind::Interrupted {
                    continue;
                }
                error!("PTY polling error: {err}");
                break;
            }

            // The output of the other panes of tmux must not delay the update of one.
            state.reader.end_tmux_syncs(Instant::now());

            // Synchronized update timeout: flush what the update held back.
            if events.is_empty() {
                if peeked.is_none() {
                    peeked = self.rx.try_recv().ok();
                }
                if peeked.is_none() {
                    if state.reader.sync_deadline().is_none() {
                        // The timeout was the one of a tmux pane, or a spurious wake-up.
                        continue;
                    }
                    let mut term = self.term.lock();
                    state
                        .reader
                        .stop_sync(&mut *term, &mut self.lock_timeline());
                    drop(term);
                    self.event_proxy.send_event(Event::Wakeup);
                    continue;
                }
            }

            if !self.drain_channel(&mut state, peeked.take()) {
                break;
            }

            for event in events.iter() {
                match event.key {
                    PTY_CHILD_EVENT_TOKEN => {
                        if let Some(tty::ChildEvent::Exited(status)) = self.pty.next_child_event() {
                            // The program may be gone before its last output is read.
                            self.drain_output(&mut state, &mut buf);
                            if let Some(status) = status {
                                self.event_proxy.send_event(Event::ChildExit(status));
                            }
                            self.term.lock().exit();
                            self.event_proxy.send_event(Event::Wakeup);
                            break 'event_loop;
                        }
                    }
                    PTY_READ_WRITE_TOKEN => {
                        if event.is_interrupt() {
                            continue;
                        }
                        if event.readable
                            && let Err(err) = self.read(&mut state, &mut buf)
                        {
                            // On Linux, reading the master side fails with EIO once the
                            // child hangs up: wait for the child exit event instead.
                            if err.raw_os_error() == Some(libc::EIO) {
                                continue;
                            }
                            error!("PTY read error: {err}");
                            break 'event_loop;
                        }
                        if event.writable
                            && let Err(err) = state.writes.flush(self.pty.writer())
                        {
                            error!("PTY write error: {err}");
                            break 'event_loop;
                        }
                    }
                    _ => (),
                }
            }

            let needs_write = state.writes.needs_write();
            if needs_write != interest.writable {
                interest.writable = needs_write;
                if let Err(err) = self.pty.reregister(&self.poller, interest, mode) {
                    error!("PTY reregistration error: {err}");
                    break;
                }
            }
        }

        if let Err(err) = self.pty.deregister(&self.poller) {
            debug!("PTY deregistration error: {err}");
        }
    }

    /// Locks the timeline. Only while `term` is locked: lock order `Term`, then
    /// `Timeline`.
    fn lock_timeline(&self) -> std::sync::MutexGuard<'_, Timeline> {
        self.timeline.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Handles queued messages. Returns `false` on `Shutdown`.
    fn drain_channel(&mut self, state: &mut State, first: Option<Msg>) -> bool {
        let mut next = first;
        loop {
            let msg = match next.take() {
                Some(msg) => msg,
                None => match self.rx.try_recv() {
                    Ok(msg) => msg,
                    Err(TryRecvError::Empty) => return true,
                    // Every `Sender` is gone: the terminal was dropped.
                    Err(TryRecvError::Disconnected) => return false,
                },
            };
            match msg {
                Msg::Input(bytes) => state.writes.push(bytes),
                Msg::Resize(size) => {
                    state
                        .reader
                        .set_cell_size(size.cell_width, size.cell_height);
                    self.pty.on_resize(size);
                }
                Msg::Shutdown => return false,
            }
        }
    }

    /// Reads available PTY output and parses it into `Term`, without holding the lock
    /// for more than `MAX_LOCKED_READ` bytes.
    /// Returns the length read. An error that follows some output is left to the next
    /// call.
    fn read(&mut self, state: &mut State, buf: &mut [u8]) -> io::Result<usize> {
        let mut unprocessed = 0;
        let mut processed = 0;
        let mut failed = None;

        // Reserve the next lock for the PTY thread.
        let _lease = self.term.lease();
        let mut term = None;

        loop {
            match self.pty.reader().read(&mut buf[unprocessed..]) {
                Ok(0) if unprocessed == 0 => break,
                Ok(got) => unprocessed += got,
                Err(err) => match err.kind() {
                    ErrorKind::Interrupted | ErrorKind::WouldBlock => {
                        if unprocessed == 0 {
                            break;
                        }
                    }
                    _ => {
                        failed = Some(err);
                        if unprocessed == 0 {
                            break;
                        }
                    }
                },
            }

            let term = match &mut term {
                Some(term) => term,
                None => term.insert(match self.term.try_lock_unfair() {
                    // After an error nothing more comes: what was read is parsed now.
                    None if unprocessed >= READ_BUFFER_SIZE || failed.is_some() => {
                        self.term.lock_unfair()
                    }
                    None => continue,
                    Some(term) => term,
                }),
            };

            // Lock order: `Term`, then `Timeline`.
            let mut timeline = self.timeline.lock().unwrap_or_else(PoisonError::into_inner);
            let replies =
                state
                    .reader
                    .parse(term, &mut timeline, &buf[..unprocessed], Instant::now());
            // Kitty graphics and modifyOtherKeys replies, written once the poller says
            // the PTY is writable.
            if let Some(replies) = replies {
                state.writes.push(Cow::Owned(replies));
            }
            processed += unprocessed;
            unprocessed = 0;

            if failed.is_some() || processed >= MAX_LOCKED_READ {
                break;
            }
        }

        drop(term);
        state.reader.dispatch_tmux();

        // Redraw unless every parsed byte is held by a synchronized update.
        if state.reader.shows(processed) {
            self.event_proxy.send_event(Event::Wakeup);
        }
        match failed {
            Some(err) if processed == 0 => Err(err),
            _ => Ok(processed),
        }
    }

    /// Reads what an exited program left in the PTY. Bounded: a process it left behind
    /// may write without end.
    fn drain_output(&mut self, state: &mut State, buf: &mut [u8]) {
        let mut drained = 0;
        while drained < READ_BUFFER_SIZE {
            match self.read(state, buf) {
                Ok(0) => break,
                Ok(processed) => drained += processed,
                // On Linux, the way the end of the output is told.
                Err(err) => {
                    debug!("PTY drained: {err}");
                    break;
                }
            }
        }
    }
}

/// A real tmux for the tests, without its user's configuration nor their server.
#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
