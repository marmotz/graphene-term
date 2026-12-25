//! Commands sent to tmux in control mode (pure).
//!
//! A command is one line, returned here without its line feed. An empty line would detach
//! the client.

use std::fmt::Write as _;

use crate::i18n::Direction;
use crate::workspace::tree::Axis;

use super::Request;

/// Longest `send-keys` command, line feed included.
const MAX_SEND_KEYS: usize = 512;

/// Largest side of a window (`WINDOW_MAXIMUM` of tmux).
const MAX_SIDE: usize = 10_000;

/// Leaves the session, whose programs go on.
pub const DETACH: &str = "detach-client";

/// Asks for the version, read by [`Version::parse`] once `marker` and the space after it are
/// removed.
pub fn version(marker: &str) -> String {
    format!("display-message -p '{marker} #{{version}}'")
}

/// Oldest supported version: `refresh-client` gained `-B` and `pause-after`.
pub const MIN_VERSION: Version = Version { major: 3, minor: 2 };

/// Version of tmux, without its patch letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    /// Reads `3.2`, `3.2a`, `3.2-rc3` or `next-3.4` (development version).
    pub fn parse(version: &str) -> Option<Self> {
        let version = version.trim();
        let (major, rest) = version
            .strip_prefix("next-")
            .unwrap_or(version)
            .split_once('.')?;
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        Some(Self {
            major: major.parse().ok()?,
            minor: rest[..end].parse().ok()?,
        })
    }
}

/// `argument` as tmux reads it back unchanged. The control characters become spaces: a
/// carriage return or a line feed would end the command.
pub fn quote(argument: &str) -> String {
    let mut out = String::with_capacity(argument.len() + 2);
    out.push('\'');
    for c in argument.chars() {
        match c {
            // Nothing is escaped between single quotes: close them, escape, reopen.
            '\'' => out.push_str(r"'\''"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// Types `bytes` in the pane, in as many commands as needed.
pub fn send_keys(pane: u32, bytes: &[u8]) -> Vec<String> {
    let start = format!("send-keys -t %{pane} -H");
    let per_command = (MAX_SEND_KEYS - 1 - start.len()) / " ff".len();
    bytes
        .chunks(per_command)
        .map(|chunk| {
            chunk.iter().fold(start.clone(), |mut command, byte| {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "writing to a String never fails"
                )]
                let _ = write!(command, " {byte:02x}");
                command
            })
        })
        .collect()
}

/// Sets the size of the client, in cells.
pub fn client_size(columns: usize, lines: usize) -> String {
    let columns = columns.clamp(1, MAX_SIDE);
    let lines = lines.clamp(1, MAX_SIDE);
    format!("refresh-client -C {columns}x{lines}")
}

/// Pauses the panes whose output is `seconds` late.
pub fn pause_after(seconds: u32) -> String {
    format!("refresh-client -f pause-after={seconds}")
}

/// Resumes the output of a paused pane, from now on: what it wrote meanwhile is lost.
pub fn continue_pane(pane: u32) -> String {
    format!("refresh-client -A '%{pane}:continue'")
}

/// Reports the value of `format` for each pane of the session, then its changes, at most
/// once a second. `name` comes back in the notifications: no space and no colon.
pub fn subscribe_panes(name: &str, format: &str) -> String {
    debug_assert!(!name.contains([' ', ':']), "subscription name {name:?}");
    format!(
        "refresh-client -B {}",
        quote(&format!("{name}:%*:{format}"))
    )
}

/// Gives the focus of its window to the pane.
pub fn select_pane(pane: u32) -> String {
    format!("select-pane -t %{pane}")
}

/// `text` in an argument that tmux expands as a format: without the doubled `#`, a title or a
/// directory could run a command, `#(...)`. Before a `[`, tmux shows them doubled.
fn literal(text: &str) -> String {
    quote(&text.replace('#', "##"))
}

/// Prints the identifier of the window opened, read by [`window_id`].
const PRINT_WINDOW: &str = "-P -F '#{window_id}'";

/// The option giving the start directory of a program, nothing when tmux would read another
/// one: it then takes the one of the session.
fn start_dir(dir: Option<&str>) -> String {
    dir.filter(|dir| dir.starts_with('/') && !dir.contains("#[") && !dir.contains(char::is_control))
        .map(|dir| format!(" -c {}", literal(dir)))
        .unwrap_or_default()
}

/// Opens a window, its shell starting in `dir`.
pub fn new_window(dir: Option<&str>) -> String {
    format!("new-window {PRINT_WINDOW}{}", start_dir(dir))
}

/// The window named by the reply to [`new_window`] or [`break_pane`].
pub fn window_id(line: &str) -> Option<u32> {
    line.trim().strip_prefix('@')?.parse().ok()
}

/// The option of tmux for two panes next to each other along `axis`.
fn axis_option(axis: Axis) -> &'static str {
    match axis {
        Axis::Horizontal => "-h",
        Axis::Vertical => "-v",
    }
}

/// Opens a pane after `pane`, which it shares the room with, its shell starting in `dir`.
pub fn split_window(pane: u32, axis: Axis, dir: Option<&str>) -> String {
    format!(
        "split-window {} -t %{pane}{}",
        axis_option(axis),
        start_dir(dir)
    )
}

/// Ends the program of the pane.
pub fn kill_pane(pane: u32) -> String {
    format!("kill-pane -t %{pane}")
}

/// Ends the programs of the window.
pub fn kill_window(window: u32) -> String {
    format!("kill-window -t @{window}")
}

/// Names the window; without a name, tmux names it after its program again.
pub fn rename_window(window: u32, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        format!("set-option -w -u -t @{window} automatic-rename")
    } else {
        format!("rename-window -t @{window} -- {}", literal(name))
    }
}

/// Gives `size` cells along `axis` to the pane, or to the part of the window holding it that
/// has neighbours along that axis.
pub fn resize_pane(pane: u32, axis: Axis, size: u32) -> String {
    let option = match axis {
        Axis::Horizontal => "-x",
        Axis::Vertical => "-y",
    };
    format!("resize-pane {option} {size} -t %{pane}")
}

/// Shows the pane alone in its window, or all of them again.
pub fn zoom_pane(pane: u32) -> String {
    format!("resize-pane -Z -t %{pane}")
}

/// Shares the room evenly between the pane and its neighbours.
pub fn spread_panes(pane: u32) -> String {
    format!("select-layout -E -t %{pane}")
}

/// Exchanges two panes; each place keeps the focus it had.
pub fn swap_panes(pane: u32, other: u32) -> String {
    format!("swap-pane -d -s %{pane} -t %{other}")
}

/// Moves `pane` next to `target`, on its `side`, with the focus.
pub fn join_pane(pane: u32, target: u32, side: Direction) -> String {
    let axis = axis_option(Axis::of(side));
    let before = match side {
        Direction::Left | Direction::Up => " -b",
        Direction::Right | Direction::Down => "",
    };
    format!("join-pane {axis}{before} -s %{pane} -t %{target}")
}

/// Moves the pane to a window of its own.
pub fn break_pane(pane: u32) -> String {
    format!("break-pane {PRINT_WINDOW} -s %{pane}")
}

/// Lists the windows of the session, one per line, read by [`Window::parse`]. The name comes
/// last: it may hold spaces.
pub const LIST_WINDOWS: &str = "list-windows -F '#{window_id} #{pane_id} #{window_active} \
    #{window_layout} #{window_visible_layout} #{window_name}'";

/// A window, as listed by [`LIST_WINDOWS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub id: u32,
    /// Its active pane.
    pub pane: u32,
    /// Whether it is the current window of the session.
    pub active: bool,
    pub layout: String,
    /// What is shown: differs from `layout` when a pane is zoomed.
    pub visible: String,
    pub name: String,
}

impl Window {
    pub fn parse(line: &str) -> Option<Self> {
        let mut words = line.splitn(6, ' ');
        Some(Self {
            id: words.next()?.strip_prefix('@')?.parse().ok()?,
            pane: words.next()?.strip_prefix('%')?.parse().ok()?,
            active: words.next()? == "1",
            layout: words.next()?.to_owned(),
            visible: words.next()?.to_owned(),
            name: words.next()?.to_owned(),
        })
    }
}

/// A command of a capture (see [`capture`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapturePart {
    /// The size, cursor and modes, read by [`PaneState::parse`].
    State,
    /// The lines above the screen.
    History,
    /// The normal screen, saved while the pane shows its alternate screen.
    Saved,
    /// The screen shown.
    Screen,
}

/// Reads what the pane shows, with its colors, after at most `history` lines of history:
/// the commands to write at once, so that the pane does not change between two of them. The
/// screen comes last, the output that follows its reply is to be added to it.
///
/// Without `-a`, tmux gives the screen shown, the alternate one included, and the history
/// above it. With `-a`, it gives the normal screen saved meanwhile. The wrapped lines are
/// joined (`-J`).
pub fn capture(pane: u32, history: usize) -> Vec<(String, CapturePart)> {
    let capture = "capture-pane -p -e -J";
    let mut commands = vec![(
        format!("display-message -p -t %{pane} '{PANE_STATE}'"),
        CapturePart::State,
    )];
    if history > 0 {
        commands.push((
            format!("{capture} -S -{history} -E -1 -t %{pane}"),
            CapturePart::History,
        ));
    }
    commands.extend([
        // `-q`: no error without a saved screen.
        (format!("{capture} -a -q -t %{pane}"), CapturePart::Saved),
        (format!("{capture} -t %{pane}"), CapturePart::Screen),
    ]);
    commands
}

/// The commands of [`capture`] with what their replies are for.
pub fn capture_requests(pane: u32, history: usize) -> Vec<(String, Request)> {
    capture(pane, history)
        .into_iter()
        .map(|(command, part)| (command, Request::Capture { pane, part }))
        .collect()
}

/// Resumes the output of a pane, which does nothing unless it is paused, then captures it.
pub fn resume_requests(pane: u32, history: usize) -> Vec<(String, Request)> {
    let mut commands = vec![(continue_pane(pane), Request::Done)];
    commands.extend(capture_requests(pane, history));
    commands
}

/// What [`PaneState`] reads, in the order of its fields. tmux gives nothing for a variable
/// it does not know: `bracket_paste_flag` is more recent than its version 3.6.
const PANE_STATE: &str = "#{pane_width} #{pane_height} #{history_size} #{cursor_x} #{cursor_y} \
    #{alternate_on} #{alternate_saved_x} #{alternate_saved_y} #{scroll_region_upper} \
    #{scroll_region_lower} #{cursor_flag} #{insert_flag} #{keypad_cursor_flag} #{keypad_flag} \
    #{origin_flag} #{wrap_flag} #{mouse_standard_flag} #{mouse_button_flag} #{mouse_all_flag} \
    #{mouse_sgr_flag} #{mouse_utf8_flag} #{bracket_paste_flag}";

/// The state of a pane that its captured lines do not tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneState {
    pub columns: usize,
    pub lines: usize,
    /// Lines above the screen.
    pub history: usize,
    /// Column then line, from 0.
    pub cursor: (usize, usize),
    /// The pane shows its alternate screen.
    pub alternate: bool,
    /// The cursor of the normal screen, saved meanwhile.
    pub saved_cursor: (usize, usize),
    /// First and last lines of the scroll region, from 0.
    pub region: (usize, usize),
    pub cursor_shown: bool,
    pub insert: bool,
    pub cursor_keys: bool,
    pub keypad: bool,
    pub origin: bool,
    pub wrap: bool,
    pub mouse_click: bool,
    pub mouse_drag: bool,
    pub mouse_motion: bool,
    pub mouse_sgr: bool,
    pub mouse_utf8: bool,
    pub bracketed_paste: bool,
}

impl PaneState {
    pub fn parse(line: &str) -> Option<Self> {
        // The numbers that do not apply may be empty: the saved cursor of a pane without
        // alternate screen.
        let mut words = line.split(' ');
        let mut number = || Some(words.next()?.parse::<usize>().unwrap_or(0));
        let state = Self {
            columns: number()?,
            lines: number()?,
            history: number()?,
            cursor: (number()?, number()?),
            alternate: number()? == 1,
            saved_cursor: (number()?, number()?),
            region: (number()?, number()?),
            cursor_shown: number()? == 1,
            insert: number()? == 1,
            cursor_keys: number()? == 1,
            keypad: number()? == 1,
            origin: number()? == 1,
            wrap: number()? == 1,
            mouse_click: number()? == 1,
            mouse_drag: number()? == 1,
            mouse_motion: number()? == 1,
            mouse_sgr: number()? == 1,
            mouse_utf8: number()? == 1,
            bracketed_paste: number()? == 1,
        };
        (state.columns > 0 && state.lines > 0).then_some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_versions() {
        let version = |major, minor| Some(Version { major, minor });
        assert_eq!(Version::parse("3.2"), version(3, 2));
        assert_eq!(Version::parse("3.2a\n"), version(3, 2));
        assert_eq!(Version::parse("3.10-rc3"), version(3, 10));
        assert_eq!(Version::parse("next-3.4"), version(3, 4));
        for unreadable in ["", "3", "3.", "master", "openbsd-7.5", ".2"] {
            assert_eq!(Version::parse(unreadable), None, "{unreadable}");
        }
    }

    #[test]
    fn compares_with_the_oldest_supported_version() {
        let supported = |v| Version::parse(v).is_some_and(|v| v >= MIN_VERSION);
        assert!(supported("3.2") && supported("3.10") && supported("4.0"));
        assert!(!supported("3.1c") && !supported("2.9a"));
    }

    #[test]
    fn quotes_an_argument() {
        assert_eq!(quote(""), "''");
        assert_eq!(quote(r#"~ $HOME; #{x} \ "é""#), r#"'~ $HOME; #{x} \ "é"'"#);
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert_eq!(quote("a\r\nb\x1b"), "'a  b '");
    }

    #[test]
    fn sends_keys_in_hexadecimal() {
        assert_eq!(
            send_keys(3, b"\x1b[A\xff"),
            ["send-keys -t %3 -H 1b 5b 41 ff"]
        );
        assert!(send_keys(3, b"").is_empty());
    }

    #[test]
    fn cuts_long_keys_in_several_commands() {
        let bytes: Vec<u8> = (0..=255).cycle().take(1000).collect();
        for pane in [0, u32::MAX] {
            let commands = send_keys(pane, &bytes);
            let start = format!("send-keys -t %{pane} -H ");
            assert!(commands.len() > 1);
            assert!(commands.iter().all(|command| command.len() < MAX_SEND_KEYS));
            let sent: Vec<u8> = commands
                .iter()
                .flat_map(|command| command.strip_prefix(&start).unwrap().split(' '))
                .map(|byte| u8::from_str_radix(byte, 16).unwrap())
                .collect();
            assert_eq!(sent, bytes);
        }
    }

    #[test]
    fn builds_the_client_commands() {
        assert_eq!(client_size(80, 24), "refresh-client -C 80x24");
        assert_eq!(client_size(0, 20_000), "refresh-client -C 1x10000");
        assert_eq!(pause_after(10), "refresh-client -f pause-after=10");
        assert_eq!(select_pane(4), "select-pane -t %4");
        assert_eq!(continue_pane(4), "refresh-client -A '%4:continue'");
        assert_eq!(version("m"), "display-message -p 'm #{version}'");
        assert_eq!(
            subscribe_panes("path", "#{pane_current_path}"),
            "refresh-client -B 'path:%*:#{pane_current_path}'"
        );
    }

    #[test]
    fn builds_the_commands_that_change_the_windows() {
        let print = "-P -F '#{window_id}'";
        assert_eq!(new_window(None), format!("new-window {print}"));
        assert_eq!(
            new_window(Some("/srv/my app")),
            format!("new-window {print} -c '/srv/my app'")
        );
        assert_eq!(
            split_window(3, Axis::Horizontal, None),
            "split-window -h -t %3"
        );
        assert_eq!(
            split_window(3, Axis::Vertical, Some("/tmp")),
            "split-window -v -t %3 -c '/tmp'"
        );
        assert_eq!(kill_pane(3), "kill-pane -t %3");
        assert_eq!(kill_window(2), "kill-window -t @2");
        assert_eq!(
            resize_pane(3, Axis::Horizontal, 40),
            "resize-pane -x 40 -t %3"
        );
        assert_eq!(resize_pane(3, Axis::Vertical, 9), "resize-pane -y 9 -t %3");
        assert_eq!(zoom_pane(3), "resize-pane -Z -t %3");
        assert_eq!(spread_panes(3), "select-layout -E -t %3");
        assert_eq!(swap_panes(3, 4), "swap-pane -d -s %3 -t %4");
        assert_eq!(break_pane(3), format!("break-pane {print} -s %3"));
        for (side, options) in [
            (Direction::Left, "-h -b"),
            (Direction::Right, "-h"),
            (Direction::Up, "-v -b"),
            (Direction::Down, "-v"),
        ] {
            assert_eq!(
                join_pane(3, 4, side),
                format!("join-pane {options} -s %3 -t %4")
            );
        }
        assert_eq!(window_id("@12\n"), Some(12));
        assert_eq!((window_id("12"), window_id("")), (None, None));
    }

    #[test]
    fn a_name_is_never_read_as_a_format_an_option_or_a_command() {
        let name = |name| rename_window(1, name);
        assert_eq!(name(" my work "), "rename-window -t @1 -- 'my work'");
        assert_eq!(
            name("#(touch /tmp/x) #{host} #H ##(id)"),
            "rename-window -t @1 -- '##(touch /tmp/x) ##{host} ##H ####(id)'"
        );
        assert_eq!(
            name("a'; kill-server; 'b"),
            r"rename-window -t @1 -- 'a'\''; kill-server; '\''b'"
        );
        assert_eq!(
            name("a\nkill-server\r\x1b\u{85}b"),
            "rename-window -t @1 -- 'a kill-server   b'"
        );
        assert_eq!(name("-t @2"), "rename-window -t @1 -- '-t @2'");
        assert_eq!(
            name("$HOME \\ \"~"),
            "rename-window -t @1 -- '$HOME \\ \"~'"
        );
        // Back to the automatic name.
        for empty in ["", "  ", "\n"] {
            assert_eq!(name(empty), "set-option -w -u -t @1 automatic-rename");
        }
    }

    #[test]
    fn a_directory_is_never_read_as_a_format_or_a_command() {
        let split = |dir| split_window(1, Axis::Vertical, Some(dir));
        assert_eq!(
            split("/a#(id)/it's"),
            r"split-window -v -t %1 -c '/a##(id)/it'\''s'"
        );
        // tmux could not be told these ones exactly.
        for dir in ["", "relative", "/a\nb", "/a#[b"] {
            assert_eq!(split(dir), "split-window -v -t %1", "{dir:?}");
        }
    }

    #[test]
    fn a_capture_ends_with_the_screen() {
        let commands = capture(4, 10_000);
        assert_eq!(
            commands.iter().map(|(_, part)| *part).collect::<Vec<_>>(),
            [
                CapturePart::State,
                CapturePart::History,
                CapturePart::Saved,
                CapturePart::Screen,
            ]
        );
        assert!(
            commands[0]
                .0
                .starts_with("display-message -p -t %4 '#{pane_width} ")
        );
        assert!(!commands[0].0.contains("  "));
        assert_eq!(commands[1].0, "capture-pane -p -e -J -S -10000 -E -1 -t %4");
        assert_eq!(commands[2].0, "capture-pane -p -e -J -a -q -t %4");
        assert_eq!(commands[3].0, "capture-pane -p -e -J -t %4");
        // `-S -0` would be the first line of the screen.
        assert!(
            capture(4, 0)
                .iter()
                .all(|(_, part)| *part != CapturePart::History)
        );
    }

    #[test]
    fn reads_the_state_of_a_pane() {
        let state = PaneState::parse("80 24 120 3 5 0   0 23 1 0 1 0 0 1 0 0 1 1 0 ").unwrap();
        assert_eq!(
            state,
            PaneState {
                columns: 80,
                lines: 24,
                history: 120,
                cursor: (3, 5),
                region: (0, 23),
                cursor_shown: true,
                cursor_keys: true,
                wrap: true,
                mouse_motion: true,
                mouse_sgr: true,
                ..PaneState::default()
            }
        );
        assert_eq!(PaneState::parse("80 24"), None);
        assert_eq!(PaneState::parse(""), None);
        let fields = PANE_STATE.split(' ').count();
        assert_eq!(fields, 22, "one word per field");
        assert!(PaneState::parse(&vec!["1"; fields].join(" ")).is_some());
        assert!(PaneState::parse(&vec!["1"; fields - 1].join(" ")).is_none());
    }

    #[test]
    fn reads_a_listed_window() {
        assert_eq!(
            Window::parse("@3 %7 1 b25f,80x24,0,0,2 b25f,80x24,0,0,2 my own window"),
            Some(Window {
                id: 3,
                pane: 7,
                active: true,
                layout: "b25f,80x24,0,0,2".into(),
                visible: "b25f,80x24,0,0,2".into(),
                name: "my own window".into(),
            })
        );
        assert_eq!(Window::parse("3 %7 1 a b c"), None);
        assert_eq!(Window::parse("@3 %7 1 a b"), None);
        assert!(!LIST_WINDOWS.contains("  "));
    }

    #[test]
    fn a_paused_pane_goes_on_before_it_is_captured() {
        let commands = resume_requests(4, 100);
        assert_eq!(
            commands[0],
            ("refresh-client -A '%4:continue'".to_owned(), Request::Done)
        );
        let parts: Vec<_> = commands[1..].iter().map(|(_, request)| *request).collect();
        let part = |part| Request::Capture { pane: 4, part };
        assert_eq!(
            parts,
            [
                part(CapturePart::State),
                part(CapturePart::History),
                part(CapturePart::Saved),
                part(CapturePart::Screen),
            ]
        );
    }
}
