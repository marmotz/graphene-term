//! Commands sent to tmux in control mode (pure).
//!
//! A command is one line, returned here without its line feed. An empty line would detach
//! the client.

use std::fmt::Write as _;

/// Longest `send-keys` command, line feed included.
const MAX_SEND_KEYS: usize = 512;

/// Largest side of a window (`WINDOW_MAXIMUM` of tmux).
const MAX_SIDE: usize = 10_000;

/// Asks for the version, read by [`Version::parse`].
#[expect(dead_code, reason = "used by the tmux gateway, not written yet")]
pub const VERSION: &str = "display-message -p '#{version}'";

/// Oldest supported version: `refresh-client` gained `-B` and `pause-after`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux gateway, not written yet")
)]
pub const MIN_VERSION: Version = Version { major: 3, minor: 2 };

/// Version of tmux, without its patch letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    /// Reads `3.2`, `3.2a`, `3.2-rc3` or `next-3.4` (development version).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the tmux gateway, not written yet")
    )]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
pub fn client_size(columns: usize, lines: usize) -> String {
    let columns = columns.clamp(1, MAX_SIDE);
    let lines = lines.clamp(1, MAX_SIDE);
    format!("refresh-client -C {columns}x{lines}")
}

/// Pauses a pane whose output is `seconds` late.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
pub fn pause_after(seconds: u32) -> String {
    format!("refresh-client -f pause-after={seconds}")
}

/// Resumes the output of a paused pane.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
pub fn continue_pane(pane: u32) -> String {
    format!("refresh-client -A '%{pane}:continue'")
}

/// Reports the value of `format` for each pane of the session, then its changes, at most
/// once a second. `name` comes back in the notifications: no space and no colon.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
pub fn subscribe_panes(name: &str, format: &str) -> String {
    debug_assert!(!name.contains([' ', ':']), "subscription name {name:?}");
    format!(
        "refresh-client -B {}",
        quote(&format!("{name}:%*:{format}"))
    )
}

/// Reads the current screen of the pane, with its colors, after at most `history` lines
/// of history. Wrapped lines are joined.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
pub fn capture_pane(pane: u32, history: usize) -> String {
    format!("capture-pane -p -e -J -S -{history} -t %{pane}")
}

/// Reads the normal screen, saved while the pane shows its alternate screen. An error for
/// a pane that does not.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
pub fn capture_saved_screen(pane: u32) -> String {
    format!("capture-pane -p -e -J -a -t %{pane}")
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
        assert_eq!(continue_pane(4), "refresh-client -A '%4:continue'");
        assert_eq!(
            subscribe_panes("path", "#{pane_current_path}"),
            "refresh-client -B 'path:%*:#{pane_current_path}'"
        );
    }

    #[test]
    fn builds_the_captures() {
        assert_eq!(
            capture_pane(4, 10_000),
            "capture-pane -p -e -J -S -10000 -t %4"
        );
        assert_eq!(capture_pane(4, 0), "capture-pane -p -e -J -S -0 -t %4");
        assert_eq!(capture_saved_screen(4), "capture-pane -p -e -J -a -t %4");
    }
}
