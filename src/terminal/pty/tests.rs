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
    assert!(timeline.line_run.request("ls".to_owned(), None, now));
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

    // In another directory: its path then the request, the command once there.
    feed(&mut timeline, signal("prompt;run;rundir"));
    assert!(timeline.current().rundir);
    let directory = Some("/work".to_owned());
    assert!(timeline.line_run.request("ls".to_owned(), directory, now));
    let mut enter = b"\x1b[200~/work\x1b[201~".to_vec();
    enter.extend_from_slice(input_editor::ENTER_DIRECTORY);
    assert_eq!(feed(&mut timeline, signal("stashed")), Some(enter));
    assert_eq!(
        feed(&mut timeline, signal("entered;ok")),
        Some(b"\x1b[200~ls\x1b[201~\r".to_vec())
    );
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
#[expect(clippy::too_many_lines, reason = "one end-to-end scenario")]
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
                if let TmuxEvent::Notification(Notification::LayoutChange { visible, .. }) = &event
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
fn feed_matches_direct_advance_even_for_a_split_sequence() {
    let cases: [&[&[u8]]; 2] = [
        &[b"hello\r\n\x1b[31mred\x1b[0m\x1b[2;3Hx\x1b]0;title\x07end"],
        &[b"ab\x1b[", b"3;5Hz"],
    ];
    for reads in cases {
        let mut fed = term();
        let mut processor = Processor::new();
        for read in reads {
            feed(&mut processor, &mut fed, read);
        }

        let mut direct = term();
        Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new()
            .advance(&mut direct, &reads.concat());

        assert_eq!(screen(&fed), screen(&direct), "{reads:?}");
        assert_eq!(fed.grid().cursor.point, direct.grid().cursor.point);
    }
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
fn handle_output_replies_to_the_version_query() {
    let reply = format!("\x1bP>|graphene({})\x1b\\", crate::VERSION);
    for query in ["\x1b[>q", "\x1b[>0q"] {
        let bytes = format!("a{query}b");
        for split in [1, 3, bytes.len()] {
            let (term, _, keyboard, _) = handle_with_keyboard(bytes.as_bytes(), split);
            assert_eq!(
                keyboard.replies,
                reply.as_bytes(),
                "{query:?} split {split}"
            );
            assert_eq!(texts(&term)[0], "ab");
        }
    }
}

#[test]
fn the_modify_other_keys_level_is_dropped_by_a_full_reset_only() {
    let cases: [(&[u8], u8); 3] = [
        (b"\x1b[>4;2m\x1bcx", 0),
        (b"\x1bc\x1b[>4;2m", 2),
        // Kept on the alternate screen.
        (b"\x1b[>4;2m\x1b[?1049h\x1b[?1049l", 2),
    ];
    for (bytes, level) in cases {
        let (_, _, keyboard, _) = handle_with_keyboard(bytes, 1);
        assert_eq!(
            keyboard.modify_other_keys.level(),
            level,
            "{}",
            bytes.escape_ascii()
        );
    }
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
    queue.push(Cow::Borrowed(b""));
    assert!(!queue.needs_write(), "empty input is ignored");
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
fn write_queue_keeps_what_a_full_or_broken_writer_did_not_take() {
    struct Full;
    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Ok(0)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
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
    queue.flush(&mut Full).unwrap();
    assert!(queue.needs_write());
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
    run_in_busy_pty(script, input, std::time::Duration::ZERO)
}

/// [`run_in_pty`], with the terminal locked for `busy` while the script starts, as the
/// window does while it draws.
fn run_in_busy_pty(script: &str, input: &'static [u8], busy: std::time::Duration) -> String {
    use std::time::Duration;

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
    let locked = term.lock();
    let handle = pty_loop.spawn();
    std::thread::sleep(busy);
    drop(locked);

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

/// The program is gone before the terminal can be locked: its output is still shown.
#[test]
fn real_pty_keeps_the_last_output_of_a_program_that_exited() {
    let busy = std::time::Duration::from_millis(100);
    let text = run_in_busy_pty("printf 'last words'", b"", busy);
    assert!(text.contains("last words"), "{text:?}");
}

#[test]
fn real_pty_round_trip_until_child_exit() {
    let text = run_in_pty("read l; printf 'got:%s' \"$l\"", b"abc\n");
    assert!(text.contains("got:abc"), "{text:?}");
}

/// Each script reads the reply to its query and prints it with `ESC` as `E`.
#[test]
fn real_pty_queries_get_their_replies() {
    let cases = [
        // modifyOtherKeys: 7 bytes, `ESC [ > 4 ; 2 m`.
        (
            "stty -icanon -echo; \
             printf '\\033[>4;2m\\033[?4m'; \
             r=$(dd bs=1 count=7 2>/dev/null); \
             printf 'got:%s' \"$r\" | tr '\\033' E",
            "got:E[>4;2m",
        ),
        // Kitty keyboard: 5 bytes each, `ESC [ ? <flags> u`, no flag first, then the
        // "disambiguate escape codes" flag pushed by `CSI > 1 u`.
        (
            "stty -icanon -echo; \
             printf '\\033[?u'; a=$(dd bs=1 count=5 2>/dev/null); \
             printf '\\033[>1u\\033[?u'; b=$(dd bs=1 count=5 2>/dev/null); \
             printf 'got:%s%s' \"$a\" \"$b\" | tr '\\033' E",
            "got:E[?0uE[?1u",
        ),
        // Kitty graphics: 12 bytes, `ESC _ G i=31;OK ESC \`.
        (
            "stty -icanon -echo; \
             printf '\\033_Ga=q,i=31,f=24,s=1,v=1;AAAA\\033\\\\'; \
             r=$(dd bs=1 count=12 2>/dev/null); \
             printf 'got:%s' \"$r\" | tr '\\033' E",
            "got:E_Gi=31;OKE\\",
        ),
    ];
    for (script, reply) in cases {
        let text = run_in_pty(script, b"");
        assert!(text.contains(reply), "{reply}: {text:?}");
    }
}
