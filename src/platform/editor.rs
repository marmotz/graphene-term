//! Chooses the application that opens a file, and builds its command line. The choice
//! reads the start of the file, so it belongs to a background thread.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{OpenMode, OpenRule};

/// Bytes read to tell a text file from another.
const SNIFFED: u64 = 8 * 1024;

/// Variables of the shell that showed the path.
#[derive(Debug, Clone, Copy, Default)]
pub struct Variables<'a> {
    pub path: Option<&'a str>,
    pub visual: Option<&'a str>,
    pub editor: Option<&'a str>,
}

/// The file to open.
#[derive(Debug, Clone, Copy)]
pub struct FileTarget<'a> {
    /// Absolute, so that it is never read as an option.
    pub file: &'a Path,
    /// Line, from 1.
    pub line: Option<u32>,
    /// Column, from 1.
    pub column: Option<u32>,
    /// Directory the program starts in.
    pub directory: Option<&'a Path>,
}

/// A program to start, its arguments never parsed by a shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The program as found in `path`, or its name when it was not found.
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Name of the program without its directory.
    pub name: String,
    /// `PATH` given to the program; the one of Graphene when unknown.
    pub path: Option<String>,
    pub directory: Option<PathBuf>,
}

/// How a file is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// With the default application of the desktop.
    Desktop(PathBuf),
    /// A program with its own window.
    External(Launch),
    /// A program running in a pane.
    Pane(Launch),
}

/// The first rule of the file's extension, the desktop for a file that is not text,
/// `VISUAL` or `EDITOR`, and the desktop when neither is set.
pub fn plan(rules: &[OpenRule], target: FileTarget<'_>, variables: Variables<'_>) -> Plan {
    let desktop = || Plan::Desktop(target.file.to_path_buf());
    if let Some(rule) = matching_rule(rules, target.file) {
        return planned(&rule.command, rule.mode, target, variables.path).unwrap_or_else(desktop);
    }
    if !is_text_file(target.file) {
        return desktop();
    }
    [variables.visual, variables.editor]
        .into_iter()
        .flatten()
        .find(|editor| !editor.trim().is_empty())
        .and_then(|editor| planned(editor, OpenMode::Auto, target, variables.path))
        .unwrap_or_else(desktop)
}

/// Starts a program with its own window, without blocking. Failures are only logged.
pub fn launch_external(launch: Launch) {
    let mut command = command(&launch);
    let name = launch.name;
    let thread_name = name.clone();
    let spawned =
        std::thread::Builder::new()
            .name("editor".to_owned())
            .spawn(move || match command.status() {
                Ok(status) if status.success() => {}
                Ok(status) => log::warn!("{thread_name} failed: {status}"),
                Err(error) => log::warn!("cannot run {thread_name}: {error}"),
            });
    if let Err(error) = spawned {
        log::warn!("cannot start the thread of {name}: {error}");
    }
}

fn command(launch: &Launch) -> Command {
    let mut command = Command::new(&launch.program);
    command.args(&launch.args).stdin(Stdio::null());
    if let Some(path) = &launch.path {
        command.env("PATH", path);
    }
    if let Some(directory) = &launch.directory {
        command.current_dir(directory);
    }
    command
}

fn matching_rule<'a>(rules: &'a [OpenRule], file: &Path) -> Option<&'a OpenRule> {
    let extension = file.extension()?.to_string_lossy().to_lowercase();
    rules.iter().find(|rule| {
        rule.extensions
            .iter()
            .any(|candidate| candidate.to_lowercase() == extension)
    })
}

fn is_text_file(file: &Path) -> bool {
    let mut head = Vec::new();
    match File::open(file).and_then(|file| file.take(SNIFFED).read_to_end(&mut head)) {
        Ok(_) => is_text(&head),
        Err(error) => {
            log::debug!("cannot read {}: {error}", file.display());
            false
        }
    }
}

/// Text holds no NUL byte, unless a byte order mark says it is UTF-16. A PDF may hold
/// none in its first bytes, so its header is looked for.
fn is_text(head: &[u8]) -> bool {
    if head.starts_with(b"%PDF-") {
        return false;
    }
    head.starts_with(&[0xff, 0xfe]) || head.starts_with(&[0xfe, 0xff]) || !head.contains(&0)
}

/// The plan running `command_line` on the target; `None` when it names no program.
fn planned(
    command_line: &str,
    mode: OpenMode,
    target: FileTarget<'_>,
    path: Option<&str>,
) -> Option<Plan> {
    let Some(words) = shlex::split(command_line).filter(|words| !words.is_empty()) else {
        log::warn!("invalid editor command: {command_line}");
        return None;
    };
    let mut words = words.into_iter();
    let program = words.next()?;
    let name = Path::new(&program).file_name().map_or_else(
        || program.clone(),
        |name| name.to_string_lossy().into_owned(),
    );
    let options: Vec<String> = words.collect();
    let editor = Editor::named(&name);
    let in_pane = match mode {
        OpenMode::Pane => true,
        OpenMode::External => false,
        OpenMode::Auto => editor.is_none_or(|editor| editor.runs_in_terminal(&options)),
    };

    let mut args: Vec<OsString> = options
        .iter()
        .map(|word| substituted(word, target))
        .collect();
    if !options.iter().any(|word| word.contains("{file}")) {
        match editor {
            Some(editor) => args.extend(editor.arguments(target)),
            None => args.push(target.file.into()),
        }
    }

    let launch = Launch {
        program: find_program(&program, path, target.directory),
        args,
        name,
        path: path.map(str::to_owned),
        directory: target.directory.map(Path::to_path_buf),
    };
    Some(if in_pane {
        Plan::Pane(launch)
    } else {
        Plan::External(launch)
    })
}

/// Replaces the markers of one word. The file is inserted last, so that a name holding a
/// marker stays as it is.
fn substituted(word: &str, target: FileTarget<'_>) -> OsString {
    let word = word
        .replace("{line}", &target.line.unwrap_or(1).to_string())
        .replace("{column}", &target.column.unwrap_or(1).to_string());
    let parts: Vec<&[u8]> = word.split("{file}").map(str::as_bytes).collect();
    OsString::from_vec(parts.join(target.file.as_os_str().as_bytes()))
}

/// Looks `program` up in `path`, relative entries read from `directory`. A program given
/// with a directory, or not found, is returned as is.
fn find_program(program: &str, path: Option<&str>, directory: Option<&Path>) -> PathBuf {
    let found = path.filter(|_| !program.contains('/')).and_then(|path| {
        std::env::split_paths(OsStr::new(path))
            .map(|entry| match directory {
                Some(directory) => directory.join(entry).join(program),
                None => entry.join(program),
            })
            .find(|candidate| is_executable(candidate))
    });
    found.unwrap_or_else(|| PathBuf::from(program))
}

pub(crate) fn is_executable(file: &Path) -> bool {
    file.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// An editor whose syntax for a line is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Editor {
    /// `+line file`.
    Vim,
    /// `+line,column file`.
    Nano,
    /// `+line:column file`.
    Micro,
    /// `file:line:column`, in the terminal.
    Helix,
    /// `+line:column file`, in its own window unless an option says otherwise.
    Emacs,
    /// `-g file:line:column`.
    VsCode,
    /// `file:line:column`, in its own window.
    Zed,
    /// `--line line --column column file`.
    JetBrains,
    /// `-l line -c column file`.
    Kate,
    /// `+line file`, in its own window.
    Gvim,
    /// `+line:column file`, in its own window.
    Gedit,
    /// `file +line:column`, the GNOME text editor.
    Gnome,
}

impl Editor {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "vim" | "vi" | "nvim" => Self::Vim,
            "nano" => Self::Nano,
            "micro" | "kak" => Self::Micro,
            "hx" | "helix" => Self::Helix,
            "emacs" | "emacsclient" => Self::Emacs,
            "code" | "code-insiders" | "codium" | "cursor" | "windsurf" => Self::VsCode,
            "zed" | "zeditor" | "subl" => Self::Zed,
            "idea" | "webstorm" | "phpstorm" | "pycharm" | "clion" | "goland" | "rustrover"
            | "rider" | "rubymine" => Self::JetBrains,
            "kate" => Self::Kate,
            "gvim" => Self::Gvim,
            "gedit" => Self::Gedit,
            "gnome-text-editor" => Self::Gnome,
            _ => return None,
        })
    }

    fn runs_in_terminal(self, options: &[String]) -> bool {
        match self {
            Self::Vim | Self::Nano | Self::Micro | Self::Helix => true,
            Self::Emacs => options.iter().any(|option| {
                matches!(
                    option.as_str(),
                    "-nw" | "--no-window-system" | "-t" | "-tty" | "--tty"
                )
            }),
            _ => false,
        }
    }

    /// Arguments opening the file; the line is left out when it is unknown.
    fn arguments(self, target: FileTarget<'_>) -> Vec<OsString> {
        let file = OsString::from(target.file);
        let Some(line) = target.line else {
            return vec![file];
        };
        let column = target.column.unwrap_or(1);
        let suffixed = |mut file: OsString| {
            file.push(format!(":{line}:{column}"));
            file
        };
        match self {
            Self::Vim | Self::Gvim => vec![format!("+{line}").into(), file],
            Self::Nano => vec![format!("+{line},{column}").into(), file],
            Self::Micro | Self::Emacs | Self::Gedit => {
                vec![format!("+{line}:{column}").into(), file]
            }
            Self::Helix | Self::Zed => vec![suffixed(file)],
            Self::VsCode => vec!["-g".into(), suffixed(file)],
            Self::JetBrains => vec![
                "--line".into(),
                line.to_string().into(),
                "--column".into(),
                column.to_string().into(),
                file,
            ],
            Self::Kate => vec![
                "-l".into(),
                line.to_string().into(),
                "-c".into(),
                column.to_string().into(),
                file,
            ],
            Self::Gnome => vec![file, format!("+{line}:{column}").into()],
        }
    }
}

#[cfg(test)]
mod tests;
