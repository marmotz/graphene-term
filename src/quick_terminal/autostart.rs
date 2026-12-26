//! The session autostart entry of the quick terminal: a file managed by Graphene,
//! created or removed to follow `quick_terminal.autostart`, which starts
//! `graphene --quick --hidden` when the user's session opens.
//!
//! - Linux: an XDG autostart `.desktop` entry.
//! - macOS: a `launchd` LaunchAgent property list.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::platform::atomic_file::write_atomic;

/// Arguments of the autostarted process, exactly what a hidden `spawn_quick` launches.
const ARGUMENTS: [&str; 2] = ["--quick", "--hidden"];

/// File name of the XDG autostart entry.
#[cfg_attr(target_os = "macos", allow(dead_code))]
const DESKTOP_FILE: &str = "graphene-quick-terminal.desktop";

/// `Label` of the LaunchAgent, also its file name without extension.
const LAUNCH_AGENT_LABEL: &str = "dev.marmotz.graphene.quick-terminal";

/// Makes the session autostart entry follow `enabled`.
pub fn sync(enabled: bool) -> io::Result<()> {
    let path = entry_path().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "no home directory to hold the autostart entry",
        )
    })?;
    let contents = if enabled {
        Some(entry_contents(crate::update::installed::executable()?))
    } else {
        None
    };
    sync_at(&path, contents.as_deref())
}

/// Writes `contents` at `path` when it differs from the file, or removes the file when
/// `contents` is `None`. A missing file to remove is not an error.
fn sync_at(path: &Path, contents: Option<&str>) -> io::Result<()> {
    match contents {
        Some(contents) => {
            if fs::read_to_string(path).is_ok_and(|current| current == contents) {
                return Ok(());
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            write_atomic(path, contents)
        }
        None => match fs::remove_file(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        },
    }
}

#[cfg(not(target_os = "macos"))]
fn entry_path() -> Option<PathBuf> {
    autostart_dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
    .map(|dir| dir.join(DESKTOP_FILE))
}

#[cfg(target_os = "macos")]
fn entry_path() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| launch_agent_path(Path::new(&home)))
}

#[cfg(not(target_os = "macos"))]
fn entry_contents(exe: &Path) -> String {
    desktop_entry(exe)
}

#[cfg(target_os = "macos")]
fn entry_contents(exe: &Path) -> String {
    launch_agent_plist(exe)
}

/// `$XDG_CONFIG_HOME/autostart`, else `~/.config/autostart`. An empty or relative
/// `XDG_CONFIG_HOME` is ignored, as the XDG spec requires.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn autostart_dir_from(
    xdg_config_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    let xdg = xdg_config_home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let base = xdg.or_else(|| {
        home.filter(|home| !home.is_empty())
            .map(|home| PathBuf::from(home).join(".config"))
    })?;
    Some(base.join("autostart"))
}

/// `~/Library/LaunchAgents/<label>.plist`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent_path(home: &Path) -> PathBuf {
    home.join("Library")
        .join("LaunchAgents")
        .join(format!("{LAUNCH_AGENT_LABEL}.plist"))
}

/// The XDG autostart entry launching `exe` with [`ARGUMENTS`].
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Graphene Quick Terminal\n\
         Exec=\"{}\" {}\n\
         Terminal=false\n\
         NoDisplay=true\n\
         X-GNOME-Autostart-enabled=true\n",
        escape_exec_argument(&exe.to_string_lossy()),
        ARGUMENTS.join(" "),
    )
}

/// Escapes a quoted `Exec` argument: `\`, `"`, `` ` `` and `$` take a backslash, `%`
/// is doubled so it is not read as a field code.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn escape_exec_argument(argument: &str) -> String {
    let mut escaped = String::with_capacity(argument.len());
    for character in argument.chars() {
        match character {
            '\\' | '"' | '`' | '$' => {
                escaped.push('\\');
                escaped.push(character);
            }
            '%' => escaped.push_str("%%"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// The LaunchAgent starting `exe` with [`ARGUMENTS`] at login. No `KeepAlive`: the
/// resident process ends with the session and must not be relaunched when quit.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent_plist(exe: &Path) -> String {
    let mut program_arguments = format!(
        "        <string>{}</string>\n",
        escape_xml(&exe.to_string_lossy())
    );
    for argument in ARGUMENTS {
        program_arguments.push_str(&format!("        <string>{argument}</string>\n"));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \x20   <key>Label</key>\n\
         \x20   <string>{LAUNCH_AGENT_LABEL}</string>\n\
         \x20   <key>ProgramArguments</key>\n\
         \x20   <array>\n\
         {program_arguments}\
         \x20   </array>\n\
         \x20   <key>RunAtLoad</key>\n\
         \x20   <true/>\n\
         \x20   <key>ProcessType</key>\n\
         \x20   <string>Interactive</string>\n\
         </dict>\n\
         </plist>\n"
    )
}

/// Escapes the XML special characters of a text node.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests;
