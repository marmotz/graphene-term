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

/// The program's keyboard requests found in the stream, which `Term` does not
/// implement: its modifyOtherKeys level, and the replies to its queries, to write to
/// the PTY after the read.
#[derive(Debug, Default)]
pub struct Keyboard {
    pub modify_other_keys: ModifyOtherKeys,
    pub replies: Vec<u8>,
}

/// Parses `bytes` into `term` and applies the block signals and screen clears found in
/// them to `timeline`, each one right after the bytes of its sequence, so the live grid
/// holds everything the shell wrote before it. The modifyOtherKeys requests go to
/// `keyboard`. `now` is the time of the read.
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
        LineAction::Run(command) => {
            let mut bytes = input::paste_bytes(&command, mode);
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
/// already read go away. The journal of the pane on the multiplexing server replaces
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
    fn read(&mut self, state: &mut State, buf: &mut [u8]) -> io::Result<()> {
        let mut unprocessed = 0;
        let mut processed = 0;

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
                    _ => return Err(err),
                },
            }

            let term = match &mut term {
                Some(term) => term,
                None => term.insert(match self.term.try_lock_unfair() {
                    None if unprocessed >= READ_BUFFER_SIZE => self.term.lock_unfair(),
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

            if processed >= MAX_LOCKED_READ {
                break;
            }
        }

        drop(term);
        state.reader.dispatch_tmux();

        // Redraw unless every parsed byte is held by a synchronized update.
        if state.reader.shows(processed) {
            self.event_proxy.send_event(Event::Wakeup);
        }
        Ok(())
    }
}

/// A real tmux for the tests, without its user's configuration nor their server.
#[cfg(test)]
pub(crate) mod testing {
    use std::sync::mpsc::{self, Receiver};

    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;

    use super::super::tmux::{GatewayHandle, TmuxEvent};
    use super::*;

    /// Whether there is a tmux to test with; says so when there is none.
    pub fn tmux_installed() -> bool {
        let found = std::process::Command::new("tmux").arg("-V").output();
        if found.is_err() {
            eprintln!("skipped: tmux is not installed");
        }
        found.is_ok()
    }

    /// A client in control mode, stopped at the end of the test.
    pub struct TmuxClient {
        pub handle: GatewayHandle,
        pub events: Receiver<TmuxEvent>,
        stop: Box<dyn Fn()>,
    }

    impl Drop for TmuxClient {
        fn drop(&mut self) {
            (self.stop)();
        }
    }

    /// A tmux server of its own, stopped at the end of the test.
    pub struct TmuxServer(String);

    impl TmuxServer {
        /// Starts the session `work`, of one pane running `program`, on a server named after
        /// the test `name`.
        pub fn start(name: &str, program: &str) -> Self {
            let server = Self(format!("graphene-test-{}-{name}", std::process::id()));
            server.run(&[
                "new-session",
                "-d",
                "-s",
                "work",
                "-x",
                "60",
                "-y",
                "12",
                program,
            ]);
            server
        }

        /// Attaches a client in control mode to the session.
        pub fn attach(&self) -> TmuxClient {
            let script = format!(
                "unset TMUX; exec tmux -L {} -f /dev/null -CC attach-session -t work",
                self.0
            );
            let options = tty::Options {
                shell: Some(tty::Shell::new("/bin/sh".into(), vec!["-c".into(), script])),
                env: [("TERM".to_owned(), "xterm-256color".to_owned())].into(),
                ..Default::default()
            };
            let size = WindowSize {
                num_lines: 5,
                num_cols: 20,
                cell_width: 8,
                cell_height: 16,
            };
            let handle = GatewayHandle::default();
            let (sender, events) = mpsc::channel();
            let term = Term::new(Config::default(), &TermSize::new(20, 5), VoidListener);
            let pty_loop = PtyLoop::new(
                Arc::new(FairMutex::new(term)),
                Arc::new(Mutex::new(Timeline::new(100))),
                "token".to_owned(),
                Arc::new(Mutex::new(ImageStore::new())),
                size,
                VoidListener,
                tty::new(&options, size, 0).unwrap(),
            )
            .unwrap()
            .with_tmux(Gateway::new(handle.clone(), move |event| {
                // The test may be over.
                if sender.send(event).is_err() {
                    eprintln!("event after the end of the test");
                }
            }));
            let input = pty_loop.sender();
            handle.connect({
                let input = input.clone();
                move |bytes| input.send(Msg::Input(bytes.into()))
            });
            pty_loop.spawn();
            TmuxClient {
                handle,
                events,
                stop: Box::new(move || input.send(Msg::Shutdown)),
            }
        }

        /// The command `tmux` on this server, without the configuration of the user.
        pub fn command(&self) -> std::process::Command {
            let mut command = std::process::Command::new("tmux");
            command.args(["-L", &self.0, "-f", "/dev/null"]);
            command.env_remove("TMUX");
            command
        }

        pub fn run(&self, args: &[&str]) -> String {
            let output = self.command().args(args).output().unwrap();
            assert!(output.status.success(), "tmux {args:?}: {output:?}");
            String::from_utf8_lossy(&output.stdout).into_owned()
        }
    }

    impl Drop for TmuxServer {
        fn drop(&mut self) {
            if let Err(error) = self.command().arg("kill-server").output() {
                eprintln!("the tmux server {} is not stopped: {error}", self.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::{Column, Line, Point};
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;

    use crate::terminal::progress::ProgressState;
    use crate::terminal::tmux::{GatewayHandle, Notification, Request, TmuxEvent};
    use crate::timeline::Status;
    use crate::timeline::testing::{TOKEN, end, start, texts};

    fn term() -> Term<VoidListener> {
        Term::new(Config::default(), &TermSize::new(20, 5), VoidListener)
    }

    fn screen(term: &Term<VoidListener>) -> String {
        let mut text = String::new();
        for line in 0..5 {
            for column in 0..20 {
                text.push(term.grid()[Point::new(Line(line), Column(column))].c);
            }
            text.push('\n');
        }
        text
    }

    /// The **Execute** button: what the reader writes back when the shell answers, and
    /// when it asks for its line.
    #[test]
    fn a_command_is_written_once_stashed_and_the_line_asked_back_once_the_editor_reads() {
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let mut reader = OutputReader::new(TOKEN, Arc::default(), size);
        let mut term = term();
        let mut timeline = Timeline::new(100);
        let now = Instant::now();
        let mut feed = |timeline: &mut Timeline, text: String| {
            reader.parse(&mut term, timeline, text.as_bytes(), now)
        };
        let signal = |kind: &str| format!("\x1b]6973;{TOKEN};{kind}\x07");

        // An older integration says nothing of running a command.
        assert_eq!(feed(&mut timeline, signal("prompt")), None);
        assert!(!timeline.current().runnable);

        feed(&mut timeline, signal("prompt;run"));
        assert!(timeline.current().runnable);
        assert!(timeline.line_run.request("ls".to_owned(), now));
        assert_eq!(
            feed(&mut timeline, format!("\x1b[?2004h{}", signal("stashed"))),
            Some(b"\x1b[200~ls\x1b[201~\r".to_vec())
        );
        // A second `stashed` finds nothing waiting.
        assert_eq!(feed(&mut timeline, signal("stashed")), None);

        let after = format!("\x1b[?2004l{}{}", start("ls"), end(0));
        feed(&mut timeline, after);
        assert_eq!(feed(&mut timeline, signal("prompt;run;restore")), None);
        assert_eq!(
            feed(&mut timeline, "\x1b[?2004h".to_owned()),
            Some(input_editor::RESTORE_LINE.to_vec())
        );
        assert_eq!(feed(&mut timeline, "$ ".to_owned()), None);
    }

    #[test]
    fn the_output_reader_counts_the_bytes_it_parses() {
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let mut reader = OutputReader::new(TOKEN, images, size);
        let mut term = term();
        let mut timeline = Timeline::new(100);
        assert_eq!(reader.received(), 0);
        assert!(
            reader
                .parse(&mut term, &mut timeline, b"hello", Instant::now())
                .is_none()
        );
        assert!(reader.shows(5));
        reader.parse(&mut term, &mut timeline, b"\r\nworld", Instant::now());
        assert_eq!(reader.received(), 12);
        assert!(screen(&term).starts_with("hello"));
        assert!(!reader.shows(0));
        assert_eq!(reader.sync_deadline(), None);
    }

    /// A reader with a tmux gateway, its handle and its events.
    fn tmux_reader() -> (OutputReader, GatewayHandle, Receiver<TmuxEvent>) {
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let handle = GatewayHandle::default();
        let (sender, events) = mpsc::channel();
        let gateway = Gateway::new(handle.clone(), move |event| sender.send(event).unwrap());
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let reader = OutputReader::new(TOKEN, images, size).with_tmux(gateway);
        (reader, handle, events)
    }

    #[test]
    fn a_tmux_session_leaves_the_terminal_alone_until_it_ends() {
        let stream = b"$ tmux -CC\r\n\x1bP1000p%window-add @1\r\n%exit\r\n\x1b\\back";
        for at in 0..=stream.len() {
            let (mut reader, handle, events) = tmux_reader();
            let mut term = term();
            let mut timeline = Timeline::new(100);
            for read in [&stream[..at], &stream[at..]] {
                reader.parse(&mut term, &mut timeline, read, Instant::now());
                reader.dispatch_tmux();
            }
            assert_eq!(reader.received(), stream.len() as u64);
            assert_eq!(
                events.try_iter().collect::<Vec<_>>(),
                [
                    TmuxEvent::Started,
                    TmuxEvent::Notification(Notification::WindowAdd(1)),
                    TmuxEvent::Exited(None),
                ],
                "split at {at}"
            );
            assert!(!handle.active());
            let screen = screen(&term);
            let lines: Vec<_> = screen.lines().map(str::trim_end).collect();
            assert_eq!(lines[..3], ["$ tmux -CC", "back", ""], "split at {at}");
        }
    }

    #[test]
    fn the_tmux_protocol_asks_for_no_redraw() {
        let (mut reader, _, _events) = tmux_reader();
        let mut term = term();
        let mut timeline = Timeline::new(100);
        let mut shows = |bytes: &[u8]| {
            reader.parse(&mut term, &mut timeline, bytes, Instant::now());
            reader.dispatch_tmux();
            reader.shows(bytes.len())
        };
        assert!(shows(b"$ \x1bP1000p"));
        assert!(!shows(b"%output %1 a\n"));
        assert!(shows(b"%exit\n\x1b\\$ "));
        assert!(shows(b"a"));
    }

    #[test]
    fn a_forced_exit_shows_the_rest_of_the_protocol() {
        let (mut reader, handle, events) = tmux_reader();
        let mut term = term();
        let mut timeline = Timeline::new(100);
        let mut read = |bytes: &[u8]| {
            reader.parse(&mut term, &mut timeline, bytes, Instant::now());
            reader.dispatch_tmux();
        };
        read(b"\x1bP1000p%output %1 a\r\n");
        assert!(handle.force_exit());
        read(b"%window-add @1\r\n");
        read(b"$ ");
        assert_eq!(events.try_iter().collect::<Vec<_>>(), [TmuxEvent::Started]);
        assert!(screen(&term).starts_with("%window-add @1"));
    }

    #[test]
    fn without_a_gateway_the_tmux_protocol_is_dropped() {
        let (mut reader, ..) = tmux_reader();
        reader.tmux = None;
        let mut term = term();
        let mut timeline = Timeline::new(100);
        let stream = b"a\x1bP1000p%output %1 x\r\n%exit\r\n\x1b\\b";
        reader.parse(&mut term, &mut timeline, stream, Instant::now());
        reader.dispatch_tmux();
        assert!(screen(&term).starts_with("ab "));
    }

    /// A program that speaks the protocol as tmux does, in a real PTY: it answers one
    /// command, then leaves.
    #[test]
    fn the_pty_loop_talks_to_a_program_in_control_mode() {
        let script = r#"stty raw -echo
printf '\033P1000p%%begin 1 1 0\r\n%%end 1 1 0\r\n'
IFS= read -r line
line=${line#*\'}
printf '%%begin 2 2 1\r\n%s\r\n%%end 2 2 1\r\n%%exit\r\n\033\\back' "${line%\'}"
sleep 5"#;
        let options = tty::Options {
            shell: Some(tty::Shell::new(
                "/bin/sh".into(),
                vec!["-c".into(), script.into()],
            )),
            ..Default::default()
        };
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let term = Arc::new(FairMutex::new(term()));
        let handle = GatewayHandle::default();
        let (sender, events) = mpsc::channel();
        let pty_loop = PtyLoop::new(
            term.clone(),
            Arc::new(Mutex::new(Timeline::new(100))),
            TOKEN.to_owned(),
            Arc::new(Mutex::new(ImageStore::new())),
            size,
            VoidListener,
            tty::new(&options, size, 0).unwrap(),
        )
        .unwrap()
        .with_tmux(Gateway::new(handle.clone(), move |event| {
            sender.send(event).unwrap()
        }));
        let input = pty_loop.sender();
        handle.connect({
            let input = input.clone();
            move |bytes| input.send(Msg::Input(bytes.into()))
        });
        let thread = pty_loop.spawn();
        let next = || events.recv_timeout(std::time::Duration::from_secs(10));
        assert_eq!(next(), Ok(TmuxEvent::Started));
        assert!(handle.greet());
        assert_eq!(
            next(),
            Ok(TmuxEvent::Reply {
                request: Request::Version,
                result: Ok(vec!["#{version}".into()]),
            })
        );
        assert_eq!(next(), Ok(TmuxEvent::Exited(None)));
        input.send(Msg::Shutdown);
        thread.join().unwrap();
        assert!(screen(&term.lock()).starts_with("back"));
    }

    /// Attaches to a real tmux, shows its pane with the history, and types in it. Skipped
    /// without tmux.
    #[test]
    fn a_real_tmux_shows_its_history_and_takes_keys() {
        use super::super::tmux::command;
        use super::super::tmux::layout::parse;
        use super::super::tmux::pane::PaneOutput;
        use super::super::tmux::session::{ControlSession, Step};
        use super::super::tmux::{Notification, lock};
        use super::testing::{TmuxServer, tmux_installed};
        use alacritty_terminal::grid::Dimensions;
        use std::time::Duration;

        if !tmux_installed() {
            return;
        }
        let text = |term: &Term<VoidListener>| -> String {
            term.grid().display_iter().map(|cell| cell.c).collect()
        };
        let server = TmuxServer::start("keys", "seq 1 50; exec cat");
        let deadline = Instant::now() + Duration::from_secs(20);
        while !server
            .run(&["capture-pane", "-p", "-t", "work"])
            .contains("50")
        {
            assert!(Instant::now() < deadline, "the program did not start");
            std::thread::sleep(Duration::from_millis(20));
        }

        let size = |num_cols: usize, num_lines: usize| WindowSize {
            num_lines: num_lines as u16,
            num_cols: num_cols as u16,
            cell_width: 8,
            cell_height: 16,
        };
        let client = server.attach();
        let (handle, events) = (&client.handle, &client.events);

        // The pane of tmux, as the window opens it.
        let config = Config {
            scrolling_history: 100,
            ..Config::default()
        };
        let shown = Arc::new(FairMutex::new(Term::new(
            config,
            &TermSize::new(40, 8),
            VoidListener,
        )));
        let output = Arc::new(Mutex::new(PaneOutput::new(
            shown.clone(),
            Arc::new(Mutex::new(Timeline::new(100))),
            Arc::new(Mutex::new(ImageStore::new())),
            TOKEN.to_owned(),
            size(40, 8),
            VoidListener,
            || {},
        )));
        let mut session = ControlSession::default();
        session.size.want(Some((40, 8)), Instant::now());
        let mut pane = None;
        let mut exited = false;
        let mut until =
            |session: &mut ControlSession,
             pane: &mut Option<u32>,
             done: &dyn Fn(&ControlSession, Option<u32>, bool) -> bool| {
                let deadline = Instant::now() + Duration::from_secs(20);
                while !done(session, *pane, exited) {
                    assert!(
                        Instant::now() < deadline,
                        "tmux did not answer: {session:?}, {:?}",
                        text(&shown.lock())
                    );
                    let Ok(event) = events.recv_timeout(Duration::from_millis(50)) else {
                        continue;
                    };
                    exited |= matches!(event, TmuxEvent::Exited(_));
                    if let TmuxEvent::Notification(Notification::LayoutChange { visible, .. }) =
                        &event
                    {
                        let cell = parse(visible).unwrap();
                        lock(&output).resize(size(cell.width as usize, cell.height as usize));
                    }
                    let steps = match event {
                        TmuxEvent::Started => {
                            assert!(handle.greet());
                            Vec::new()
                        }
                        event => session.apply(&event),
                    };
                    for step in steps {
                        match step {
                            Step::Send(command, request) => assert!(handle.send(&command, request)),
                            Step::TooOld(version) => panic!("tmux is too old: {version:?}"),
                            Step::Show(window) => panic!("no window was opened: {window}"),
                            Step::Resume(pane) => panic!("%{pane} was read too slowly"),
                            Step::Windows(windows) => {
                                assert_eq!(windows.len(), 1);
                                let cell = parse(&windows[0].visible).unwrap();
                                let cells = size(cell.width as usize, cell.height as usize);
                                lock(&output).resize(cells);
                                let number = windows[0].pane;
                                handle.register(number, output.clone());
                                let capture = command::capture_requests(number, 100);
                                assert!(handle.send_all(&capture));
                                *pane = Some(number);
                            }
                        }
                    }
                }
            };

        until(&mut session, &mut pane, &|_, _, _| {
            let term = shown.lock();
            term.screen_lines() == 8 && text(&term).contains("50")
        });
        {
            let term = shown.lock();
            assert_eq!((term.columns(), term.screen_lines()), (40, 8));
            // The 50 lines and the one of the cursor.
            assert_eq!(term.history_size(), 51 - 8);
            assert_eq!(term.grid()[term.topmost_line()][Column(0)].c, '1');
        }
        assert_eq!(session.summary.as_ref().unwrap().name, "work");
        let keys: Vec<_> = command::send_keys(pane.unwrap(), b"typed\r")
            .into_iter()
            .map(|command| (command, Request::Done))
            .collect();
        assert!(handle.send_all(&keys));
        // Once echoed by the terminal, once written by the program.
        until(&mut session, &mut pane, &|_, _, _| {
            text(&shown.lock()).matches("typed").count() == 2
        });
        until(&mut session, &mut pane, &|session, pane, _| {
            session
                .facts(pane.unwrap())
                .is_some_and(|facts| !facts.dir.is_empty())
        });

        let Some(Step::Send(command, request)) = session.detach() else {
            panic!("nothing to detach");
        };
        assert!(handle.send(&command, request));
        until(&mut session, &mut pane, &|_, _, exited| exited);
        // The session goes on without the client.
        assert!(server.run(&["list-sessions"]).starts_with("work:"));
    }

    /// A kitty image sent by temporary file, between `ab` and `cd`, the sequence it
    /// should become in line, and where it starts.
    fn stream_with_a_temp_image(name: &str) -> (Vec<u8>, Vec<u8>) {
        use base64::Engine as _;
        let pixels = [9u8; 4];
        let (_, data) = crate::renderer::graphics::testing::temp_image_file(name, &pixels);
        let stream = format!("ab\x1b_Ga=T,f=32,s=1,v=1,i=5,t=t;{data}\x1b\\cd");
        let inline = format!(
            "\x1b_Ga=T,f=32,s=1,v=1,i=5,t=d;{}\x1b\\",
            base64::engine::general_purpose::STANDARD.encode(pixels)
        );
        (stream.into_bytes(), inline.into_bytes())
    }

    fn reader_with_inline_images() -> (OutputReader, Arc<Mutex<ImageStore>>) {
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let mut reader = OutputReader::new(TOKEN, images.clone(), size);
        reader.set_inline_images(true);
        (reader, images)
    }

    #[test]
    fn a_temp_file_image_gives_a_patch_and_shifts_the_count_after_it() {
        for split in [1, 5, 40, usize::MAX] {
            let (stream, inline) = stream_with_a_temp_image(&format!("patch-{split}"));
            let (mut reader, images) = reader_with_inline_images();
            let mut term = term();
            let mut timeline = Timeline::new(100);
            for read in stream.chunks(split.min(stream.len())) {
                reader.parse(&mut term, &mut timeline, read, Instant::now());
            }
            assert!(images.lock().unwrap().get(5).is_some(), "split {split}");
            let patches = reader.take_patches();
            assert_eq!(
                patches,
                [OutputPatch {
                    start: 2,
                    end: stream.len() as u64 - 2,
                    bytes: inline.clone(),
                }],
                "split {split}"
            );
            assert!(reader.take_patches().is_empty());
            // The count is the one of the stream patched.
            assert_eq!(reader.received(), 2 + inline.len() as u64 + 2);

            let mut journal = crate::mux::journal::Journal::new();
            journal.append(&stream);
            let patch = &patches[0];
            journal.patch(patch.start, patch.end, &patch.bytes).unwrap();
            assert_eq!(journal.end(), reader.received());
            assert_eq!(&journal.replay().bytes[..2], b"ab");
            assert_eq!(&journal.replay().bytes[2..2 + inline.len()], &inline[..]);
        }
    }

    #[test]
    fn a_reader_keeps_the_images_as_sent_unless_asked() {
        let (stream, _) = stream_with_a_temp_image("unpatched");
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let mut reader = OutputReader::new(TOKEN, images.clone(), size);
        reader.parse(
            &mut term(),
            &mut Timeline::new(100),
            &stream,
            Instant::now(),
        );
        assert!(images.lock().unwrap().get(5).is_some());
        assert!(reader.take_patches().is_empty());
        assert_eq!(reader.received(), stream.len() as u64);
    }

    #[test]
    fn pieces_end_with_each_string_terminator() {
        let pieces: Vec<&[u8]> = terminated_pieces(b"a\x07b\x1b\\c\\d", false).collect();
        assert_eq!(pieces, [&b"a\x07"[..], b"b\x1b\\", b"c\\d"]);
        // The `ESC` of the terminator ended the bytes before.
        let pieces: Vec<&[u8]> = terminated_pieces(b"\\x", true).collect();
        assert_eq!(pieces, [&b"\\"[..], b"x"]);
        assert_eq!(terminated_pieces(b"", false).count(), 0);
        assert_eq!(terminated_pieces(b"\x07", false).count(), 1);
    }

    /// Parses `bytes` into a fresh 20x5 session, `split` bytes per read, and returns
    /// the offsets the blocks opened at, finished ones then the current one.
    fn opened_offsets(bytes: &[u8], split: usize) -> Vec<u64> {
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let mut reader = OutputReader::new(TOKEN, images, size);
        let mut term = term();
        let mut timeline = Timeline::new(100);
        for read in bytes.chunks(split) {
            reader.parse(&mut term, &mut timeline, read, Instant::now());
        }
        timeline
            .blocks()
            .iter()
            .map(|block| block.opened)
            .chain([timeline.current().opened])
            .collect()
    }

    #[test]
    fn a_block_opens_at_the_end_of_the_signal_that_ends_the_one_before() {
        let first = format!("$ a\r\n{}x\r\n{}", start("a"), end(0));
        // The second signal ends with `ESC \`, as some hooks send it.
        let second = format!("$ b\r\n{}y\r\n\x1b]6973;{TOKEN};end;1\x1b\\", start("b"));
        let bytes = format!("{first}{second}$ ");
        let expected = [0, first.len() as u64, (first.len() + second.len()) as u64];
        for split in [1, 2, 7, bytes.len()] {
            assert_eq!(
                opened_offsets(bytes.as_bytes(), split),
                expected,
                "split {split}"
            );
        }
    }

    #[test]
    fn a_signal_held_by_the_alternate_screen_keeps_its_offset() {
        let first = format!("$ vim\r\n{}\x1b[?1049h", start("vim"));
        let ended = format!("{first}{}", end(0));
        let bytes = format!("{ended}screen\x1b[?1049l$ ");
        assert_eq!(opened_offsets(bytes.as_bytes(), 3), [0, ended.len() as u64]);
    }

    #[test]
    fn a_reader_seeked_to_an_offset_counts_from_there() {
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let mut reader = OutputReader::new(TOKEN, images, size);
        let mut term = term();
        let mut timeline = Timeline::new(100);
        reader.seek(1000);
        timeline.start_at(1000);
        let block = format!("$ a\r\n{}x\r\n{}", start("a"), end(0));
        reader.parse(&mut term, &mut timeline, block.as_bytes(), Instant::now());
        assert_eq!(timeline.blocks()[0].opened, 1000);
        assert_eq!(timeline.current().opened, 1000 + block.len() as u64);
        assert_eq!(reader.received(), 1000 + block.len() as u64);
    }

    #[test]
    fn feed_matches_direct_advance() {
        let bytes = b"hello\r\n\x1b[31mred\x1b[0m\x1b[2;3Hx\x1b]0;title\x07end";

        let mut fed = term();
        let mut processor = Processor::new();
        feed(&mut processor, &mut fed, bytes);

        let mut direct = term();
        Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new()
            .advance(&mut direct, bytes);

        assert_eq!(screen(&fed), screen(&direct));
        assert_eq!(fed.grid().cursor.point, direct.grid().cursor.point);
    }

    #[test]
    fn feed_handles_a_sequence_split_across_calls() {
        let mut split = term();
        let mut processor = Processor::new();
        feed(&mut processor, &mut split, b"ab\x1b[");
        feed(&mut processor, &mut split, b"3;5Hz");

        let mut whole = term();
        Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new()
            .advance(&mut whole, b"ab\x1b[3;5Hz");

        assert_eq!(screen(&split), screen(&whole));
    }

    /// Feeds `bytes` to a fresh 20x5 session through `process`, `split` bytes per read.
    fn process_in_reads(bytes: &str, split: usize) -> (Term<VoidListener>, Timeline) {
        let mut term = term();
        let mut timeline = Timeline::new(100);
        let mut scanner = Scanner::new(TOKEN);
        let mut processor = Processor::new();
        let mut keyboard = Keyboard::default();
        for read in bytes.as_bytes().chunks(split) {
            let now = Instant::now();
            process(
                &mut scanner,
                &mut processor,
                &mut timeline,
                &mut keyboard,
                &mut term,
                read,
                now,
            );
        }
        (term, timeline)
    }

    #[test]
    fn process_applies_signals_split_across_reads() {
        let bytes = format!("$ ls\r\n{}out\r\n{}$ ", start("ls"), end(2));
        for split in [1, 3, 7, bytes.len()] {
            let (term, timeline) = process_in_reads(&bytes, split);
            let block = &timeline.blocks()[0];
            assert_eq!(block.command, "ls");
            assert_eq!(block.status, Status::Failure(2));
            assert_eq!(texts(&block.header), ["$ ls"], "split {split}");
            assert_eq!(texts(&block.output), ["out"], "split {split}");
            assert_eq!(texts(&term)[0], "$");
        }
    }

    #[test]
    fn process_flushes_a_synchronized_update_before_a_signal() {
        let bytes = format!("\x1b[?2026h$ ls\r\n{}", start("ls"));
        let (_, timeline) = process_in_reads(&bytes, bytes.len());
        let header = timeline.current().header.as_ref().expect("header");
        assert_eq!(texts(header), ["$ ls"]);
    }

    #[test]
    fn process_ignores_signals_with_another_token() {
        let bytes = "$ ls\r\n\x1b]6973;ffffffffffffffffffffffffffffffff;start;bHM=\x07out";
        let (term, timeline) = process_in_reads(bytes, bytes.len());
        assert!(timeline.current().header.is_none());
        assert_eq!(texts(&term)[..2], ["$ ls", "out"]);
    }

    #[test]
    fn process_passes_progress_to_the_timeline() {
        let bytes = "$ make\r\n\x1b]9;4;1;65\x1b\\building";
        for split in [1, 4, bytes.len()] {
            let (term, timeline) = process_in_reads(bytes, split);
            let progress = timeline.progress.expect("progress");
            assert_eq!(progress.state, ProgressState::Normal, "split {split}");
            assert_eq!(progress.value, 65, "split {split}");
            assert_eq!(texts(&term)[..2], ["$ make", "building"]);
        }
    }

    /// Records each graphics call with the screen and cursor at that time.
    #[derive(Default)]
    struct Recorder {
        calls: Vec<(String, String, Point)>,
    }

    impl Handler for Recorder {
        fn image<L: EventListener>(&mut self, term: &mut Term<L>, image: Image) {
            let name = match image {
                Image::Kitty(payload) => format!("kitty {}", String::from_utf8_lossy(&payload)),
                Image::Sixel(body) => format!("sixel {}", String::from_utf8_lossy(&body)),
            };
            self.calls
                .push((name, texts(term)[0].clone(), term.grid().cursor.point));
        }

        fn reset<L: EventListener>(&mut self, term: &mut Term<L>) {
            self.calls.push((
                "reset".to_owned(),
                texts(term)[0].clone(),
                term.grid().cursor.point,
            ));
        }
    }

    /// Feeds `bytes` to a fresh 20x5 session through `handle_output`, `split` bytes per
    /// read.
    fn handle_in_reads(bytes: &[u8], split: usize) -> (Term<VoidListener>, Timeline, Recorder) {
        let (term, timeline, _, recorder) = handle_with_keyboard(bytes, split);
        (term, timeline, recorder)
    }

    /// [`handle_in_reads`], also returning the keyboard state.
    fn handle_with_keyboard(
        bytes: &[u8],
        split: usize,
    ) -> (Term<VoidListener>, Timeline, Keyboard, Recorder) {
        let mut term = term();
        let mut timeline = Timeline::new(100);
        let mut splitter = Splitter::new();
        let mut scanner = Scanner::new(TOKEN);
        let mut processor = Processor::new();
        let mut keyboard = Keyboard::default();
        let mut recorder = Recorder::default();
        for read in bytes.chunks(split) {
            handle_output(
                &mut splitter,
                &mut scanner,
                &mut processor,
                &mut timeline,
                &mut keyboard,
                &mut recorder,
                &mut term,
                read,
                Instant::now(),
            );
        }
        (term, timeline, keyboard, recorder)
    }

    #[test]
    fn handle_output_sets_and_reports_the_modify_other_keys_level() {
        let bytes = b"a\x1b[?4m\x1b[>4;2mb\x1b[?4m\x1b[>4;1m";
        for split in [1, 4, bytes.len()] {
            let (term, _, keyboard, _) = handle_with_keyboard(bytes, split);
            assert_eq!(keyboard.modify_other_keys.level(), 1, "split {split}");
            assert_eq!(keyboard.replies, b"\x1b[>4;0m\x1b[>4;2m", "split {split}");
            assert_eq!(texts(&term)[0], "ab");
        }
    }

    #[test]
    fn full_reset_turns_modify_other_keys_off() {
        let (_, _, keyboard, _) = handle_with_keyboard(b"\x1b[>4;2m\x1bcx", 1);
        assert_eq!(keyboard.modify_other_keys.level(), 0);
        let (_, _, keyboard, _) = handle_with_keyboard(b"\x1bc\x1b[>4;2m", 1);
        assert_eq!(keyboard.modify_other_keys.level(), 2);
    }

    #[test]
    fn modify_other_keys_level_is_kept_on_the_alternate_screen() {
        let (_, _, keyboard, _) = handle_with_keyboard(b"\x1b[>4;2m\x1b[?1049h\x1b[?1049l", 3);
        assert_eq!(keyboard.modify_other_keys.level(), 2);
    }

    #[test]
    fn handle_output_reaches_the_handler_after_the_text_of_a_synchronized_update() {
        let bytes = b"\x1b[?2026hhello\x1b_Ga=T;AAAA\x1b\\world\x1b[?2026l";
        for split in [1, 4, bytes.len()] {
            let (term, _, recorder) = handle_in_reads(bytes, split);
            assert_eq!(
                recorder.calls,
                [(
                    "kitty a=T;AAAA".to_owned(),
                    "hello".to_owned(),
                    Point::new(Line(0), Column(5)),
                )],
                "split {split}"
            );
            assert_eq!(texts(&term)[0], "helloworld");
        }
    }

    #[test]
    fn handle_output_passes_sixel_and_reset_in_order() {
        let bytes = b"ab\x1bPq#0~\x1b\\cd\x1bcef";
        for split in [1, 3, bytes.len()] {
            let (term, _, recorder) = handle_in_reads(bytes, split);
            let calls: Vec<_> = recorder
                .calls
                .iter()
                .map(|(name, text, _)| (name.as_str(), text.as_str()))
                .collect();
            assert_eq!(
                calls,
                [("sixel q#0~", "ab"), ("reset", "")],
                "split {split}"
            );
            assert_eq!(texts(&term)[0], "ef");
        }
    }

    #[test]
    fn handle_output_keeps_block_signals_around_an_image() {
        let bytes = format!(
            "$ ls\r\n{}out\x1b_Gi=1;AA\x1b\\\r\n{}$ ",
            start("ls"),
            end(0)
        );
        for split in [1, 5, bytes.len()] {
            let (_, timeline, recorder) = handle_in_reads(bytes.as_bytes(), split);
            let block = &timeline.blocks()[0];
            assert_eq!(block.command, "ls");
            assert_eq!(texts(&block.output), ["out"], "split {split}");
            assert_eq!(recorder.calls.len(), 1);
        }
    }

    #[test]
    fn handle_output_without_images_matches_process() {
        let bytes = format!("$ ls\r\n{}out\r\n{}$ \x1b_Xapc\x1b\\", start("ls"), end(2));
        let (handled, handled_timeline, recorder) = handle_in_reads(bytes.as_bytes(), 3);
        let (processed, processed_timeline) = process_in_reads(&bytes, 3);
        assert!(recorder.calls.is_empty());
        assert_eq!(texts(&handled), texts(&processed));
        assert_eq!(
            handled_timeline.blocks()[0].status,
            processed_timeline.blocks()[0].status
        );
    }

    /// Accepts at most `chunk` bytes per call, then blocks after `budget` bytes.
    struct Partial {
        out: Vec<u8>,
        chunk: usize,
        budget: usize,
    }

    impl Write for Partial {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.budget == 0 {
                return Err(ErrorKind::WouldBlock.into());
            }
            let n = buf.len().min(self.chunk).min(self.budget);
            self.out.extend_from_slice(&buf[..n]);
            self.budget -= n;
            Ok(n)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn write_queue_resumes_partial_writes_in_order() {
        let mut queue = WriteQueue::default();
        queue.push(Cow::Borrowed(b"hello "));
        queue.push(Cow::Owned(b"world".to_vec()));
        let mut writer = Partial {
            out: Vec::new(),
            chunk: 4,
            budget: 7,
        };

        queue.flush(&mut writer).unwrap();
        assert_eq!(writer.out, b"hello w");
        assert!(queue.needs_write());

        writer.budget = 100;
        queue.flush(&mut writer).unwrap();
        assert_eq!(writer.out, b"hello world");
        assert!(!queue.needs_write());
    }

    #[test]
    fn write_queue_ignores_empty_input() {
        let mut queue = WriteQueue::default();
        queue.push(Cow::Borrowed(b""));
        assert!(!queue.needs_write());
    }

    #[test]
    fn write_queue_stops_when_the_writer_accepts_nothing() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Ok(0)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let mut queue = WriteQueue::default();
        queue.push(Cow::Borrowed(b"x"));
        queue.flush(&mut Full).unwrap();
        assert!(queue.needs_write());
    }

    #[test]
    fn write_queue_returns_real_errors() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("broken"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let mut queue = WriteQueue::default();
        queue.push(Cow::Borrowed(b"x"));
        assert!(queue.flush(&mut Broken).is_err());
        assert!(queue.needs_write());
    }

    /// Forwards events of the real PTY thread to the test.
    #[derive(Clone)]
    struct Events(mpsc::Sender<Event>);

    impl EventListener for Events {
        fn send_event(&self, event: Event) {
            let _ = self.0.send(event);
        }
    }

    /// Runs `script` with `sh -c` in a real PTY driven by `PtyLoop`, sends `input`, and
    /// returns the screen text once the child exits.
    fn run_in_pty(script: &str, input: &'static [u8]) -> String {
        use std::time::Duration;

        // Like alacritty's loop without `drain_on_exit`, the loop stops on the child
        // exit without reading what is left: the scripts wait a little after their
        // output so the tests do not depend on the order of the two poll events under
        // load.
        let options = tty::Options {
            shell: Some(tty::Shell::new(
                "sh".to_owned(),
                vec!["-c".to_owned(), script.to_owned()],
            )),
            ..Default::default()
        };
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let pty = tty::new(&options, size, 0).unwrap();
        let (tx, rx) = mpsc::channel();
        // Graphene's own terminal settings, so the tests see what the app enables.
        let term = Arc::new(FairMutex::new(Term::new(
            crate::config::Config::default().term_config(),
            &TermSize::new(20, 5),
            Events(tx.clone()),
        )));
        let timeline = Arc::new(Mutex::new(Timeline::new(100)));
        let pty_loop = PtyLoop::new(
            term.clone(),
            timeline,
            "0123456789abcdef0123456789abcdef".to_owned(),
            Arc::new(Mutex::new(ImageStore::new())),
            size,
            Events(tx),
            pty,
        )
        .unwrap();
        let sender = pty_loop.sender();
        let handle = pty_loop.spawn();

        if !input.is_empty() {
            sender.send(Msg::Input(Cow::Borrowed(input)));
        }

        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left).expect("child exit") {
                Event::ChildExit(_) => break,
                // The terminal's replies, written back by the app's event handler.
                Event::PtyWrite(text) => sender.send(Msg::Input(Cow::Owned(text.into_bytes()))),
                _ => continue,
            }
        }
        handle.join().unwrap();

        let term = term.lock();
        (0..5)
            .flat_map(|line| (0..20).map(move |column| (line, column)))
            .map(|(line, column)| term.grid()[Point::new(Line(line), Column(column))].c)
            .collect()
    }

    #[test]
    fn real_pty_round_trip_until_child_exit() {
        let text = run_in_pty("read l; printf 'got:%s' \"$l\"; sleep 0.3", b"abc\n");
        assert!(text.contains("got:abc"), "{text:?}");
    }

    #[test]
    fn real_pty_modify_other_keys_query_gets_its_reply() {
        // The reply is 7 bytes: `ESC [ > 4 ; 2 m`, printed with `ESC` as `E`.
        let text = run_in_pty(
            "stty -icanon -echo; \
             printf '\\033[>4;2m\\033[?4m'; \
             r=$(dd bs=1 count=7 2>/dev/null); \
             printf 'got:%s' \"$r\" | tr '\\033' E; sleep 0.3",
            b"",
        );
        assert!(text.contains("got:E[>4;2m"), "{text:?}");
    }

    #[test]
    fn real_pty_kitty_keyboard_query_gets_the_pushed_mode() {
        // Each reply is 5 bytes, `ESC [ ? <flags> u`, printed with `ESC` as `E`: no
        // flag first, then the "disambiguate escape codes" flag pushed by `CSI > 1 u`.
        let text = run_in_pty(
            "stty -icanon -echo; \
             printf '\\033[?u'; a=$(dd bs=1 count=5 2>/dev/null); \
             printf '\\033[>1u\\033[?u'; b=$(dd bs=1 count=5 2>/dev/null); \
             printf 'got:%s%s' \"$a\" \"$b\" | tr '\\033' E; sleep 0.3",
            b"",
        );
        assert!(text.contains("got:E[?0uE[?1u"), "{text:?}");
    }

    #[test]
    fn real_pty_kitty_query_gets_its_reply() {
        // The reply is 12 bytes: `ESC _ G i=31;OK ESC \`, printed with `ESC` as `E`.
        let text = run_in_pty(
            "stty -icanon -echo; \
             printf '\\033_Ga=q,i=31,f=24,s=1,v=1;AAAA\\033\\\\'; \
             r=$(dd bs=1 count=12 2>/dev/null); \
             printf 'got:%s' \"$r\" | tr '\\033' E; sleep 0.3",
            b"",
        );
        assert!(text.contains("got:E_Gi=31;OKE\\"), "{text:?}");
    }
}
