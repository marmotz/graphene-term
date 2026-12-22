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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the clickable paths (#364)")
)]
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
#[expect(dead_code, reason = "used by the clickable paths (#364)")]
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

fn is_executable(file: &Path) -> bool {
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
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-editor-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temporary directory");
        dir
    }

    fn file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
        let file = dir.join(name);
        std::fs::write(&file, content).expect("test file");
        file
    }

    fn target(file: &Path, line: Option<u32>, column: Option<u32>) -> FileTarget<'_> {
        FileTarget {
            file,
            line,
            column,
            directory: None,
        }
    }

    fn editor(command: &str) -> Variables<'_> {
        Variables {
            editor: Some(command),
            ..Variables::default()
        }
    }

    fn rule(extension: &str, command: &str, mode: OpenMode) -> OpenRule {
        OpenRule {
            extensions: vec![extension.to_owned()],
            command: command.to_owned(),
            mode,
        }
    }

    fn launch(plan: Plan) -> (bool, Launch) {
        match plan {
            Plan::Pane(launch) => (true, launch),
            Plan::External(launch) => (false, launch),
            Plan::Desktop(file) => panic!("opened by the desktop: {}", file.display()),
        }
    }

    fn args(launch: &Launch) -> Vec<String> {
        launch
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_rule_wins_over_the_content_and_the_variables() {
        let dir = temp_dir("rule");
        let image = file(&dir, "a.PNG", b"\x89PNG\0\0");
        let rules = [
            rule("png", "gimp {file}", OpenMode::External),
            rule("png", "other", OpenMode::Pane),
        ];
        let (pane, launch) = launch(plan(&rules, target(&image, None, None), editor("vim")));
        assert!(!pane);
        assert_eq!(launch.name, "gimp");
        assert_eq!(launch.args, [image.as_os_str()]);
    }

    #[test]
    fn a_file_that_is_not_text_goes_to_the_desktop() {
        let dir = temp_dir("binary");
        for (name, content) in [("a.bin", &b"ab\0cd"[..]), ("a.pdf", b"%PDF-1.7\n")] {
            let binary = file(&dir, name, content);
            assert_eq!(
                plan(&[], target(&binary, Some(3), None), editor("vim")),
                Plan::Desktop(binary.clone())
            );
        }
    }

    #[test]
    fn empty_and_utf16_files_are_text() {
        let dir = temp_dir("text");
        for (name, content) in [
            ("empty", &b""[..]),
            ("le", b"\xff\xfea\0"),
            ("be", b"\xfe\xff\0a"),
        ] {
            let text = file(&dir, name, content);
            let (pane, _) = launch(plan(&[], target(&text, None, None), editor("vim")));
            assert!(pane, "{name}");
        }
    }

    #[test]
    fn visual_wins_over_editor_and_neither_means_the_desktop() {
        let dir = temp_dir("variables");
        let text = file(&dir, "a.txt", b"a");
        let both = Variables {
            visual: Some("nano"),
            editor: Some("vim"),
            path: None,
        };
        assert_eq!(
            launch(plan(&[], target(&text, None, None), both)).1.name,
            "nano"
        );
        let empty_visual = Variables {
            visual: Some(""),
            ..both
        };
        assert_eq!(
            launch(plan(&[], target(&text, None, None), empty_visual))
                .1
                .name,
            "vim"
        );
        for variables in [Variables::default(), editor("  "), editor("vim 'open")] {
            assert_eq!(
                plan(&[], target(&text, None, None), variables),
                Plan::Desktop(text.clone())
            );
        }
    }

    #[test]
    fn known_editors_are_given_the_line_in_their_syntax() {
        let dir = temp_dir("syntax");
        let text = file(&dir, "a.rs", b"a");
        let path = text.to_string_lossy().into_owned();
        let suffixed = format!("{path}:12:5");
        let jetbrains = ["--line", "12", "--column", "5", &path];
        let cases: &[(&[&str], bool, Vec<&str>)] = &[
            (&["vim", "vi", "nvim"], true, vec!["+12", &path]),
            (&["nano"], true, vec!["+12,5", &path]),
            (&["micro", "kak"], true, vec!["+12:5", &path]),
            (&["hx", "helix"], true, vec![&suffixed]),
            (&["emacs", "emacsclient"], false, vec!["+12:5", &path]),
            (
                &["code", "code-insiders", "codium", "cursor", "windsurf"],
                false,
                vec!["-g", &suffixed],
            ),
            (&["zed", "zeditor", "subl"], false, vec![&suffixed]),
            (
                &[
                    "idea",
                    "webstorm",
                    "phpstorm",
                    "pycharm",
                    "clion",
                    "goland",
                    "rustrover",
                    "rider",
                    "rubymine",
                ],
                false,
                jetbrains.to_vec(),
            ),
            (&["kate"], false, vec!["-l", "12", "-c", "5", &path]),
            (&["gvim"], false, vec!["+12", &path]),
            (&["gedit"], false, vec!["+12:5", &path]),
            (&["gnome-text-editor"], false, vec![&path, "+12:5"]),
        ];
        for (names, in_pane, expected) in cases {
            for name in *names {
                let program = format!("/opt/bin/{name}");
                let (pane, with_line) = launch(plan(
                    &[],
                    target(&text, Some(12), Some(5)),
                    editor(&program),
                ));
                assert_eq!(pane, *in_pane, "{name}");
                assert_eq!(args(&with_line), *expected, "{name}");
                assert_eq!(with_line.name, *name);
                let (_, without) = launch(plan(&[], target(&text, None, None), editor(name)));
                assert_eq!(args(&without), [path.as_str()], "{name}");
            }
        }
    }

    #[test]
    fn a_line_without_a_column_takes_the_first_one() {
        let dir = temp_dir("column");
        let text = file(&dir, "a.rs", b"a");
        let (_, launch) = launch(plan(&[], target(&text, Some(3), None), editor("nano")));
        assert_eq!(args(&launch)[0], "+3,1");
    }

    #[test]
    fn emacs_runs_in_a_pane_without_a_window_system() {
        let dir = temp_dir("emacs");
        let text = file(&dir, "a.el", b"a");
        for command in ["emacs -nw", "emacsclient -t", "emacsclient -tty"] {
            let (pane, launch) = launch(plan(&[], target(&text, Some(2), None), editor(command)));
            assert!(pane, "{command}");
            assert_eq!(args(&launch)[1], "+2:1");
        }
    }

    #[test]
    fn an_unknown_editor_is_given_the_file_in_a_pane() {
        let dir = temp_dir("unknown");
        let text = file(&dir, "a.txt", b"a");
        let (pane, launch) = launch(plan(
            &[],
            target(&text, Some(12), Some(5)),
            editor("ed -p '> '"),
        ));
        assert!(pane);
        assert_eq!(args(&launch), ["-p", "> ", &text.to_string_lossy()]);
    }

    #[test]
    fn markers_are_replaced_and_the_mode_of_a_rule_is_kept() {
        let dir = temp_dir("markers");
        let text = file(&dir, "a.md", b"a");
        let path = text.to_string_lossy().into_owned();
        let rules = [rule(
            "md",
            "nvim '+call cursor({line},{column})' --log={file}.log",
            OpenMode::External,
        )];
        let (pane, placed) = launch(plan(
            &rules,
            target(&text, None, None),
            Variables::default(),
        ));
        assert!(!pane);
        assert_eq!(
            args(&placed),
            ["+call cursor(1,1)".to_owned(), format!("--log={path}.log")]
        );
        let rules = [rule("md", "code", OpenMode::Pane)];
        let (pane, placed) = launch(plan(
            &rules,
            target(&text, Some(4), None),
            Variables::default(),
        ));
        assert!(pane);
        assert_eq!(args(&placed), ["-g".to_owned(), format!("{path}:4:1")]);
    }

    #[test]
    fn a_hostile_file_name_stays_one_argument() {
        let dir = temp_dir("hostile");
        let text = file(&dir, "$(touch x); `y` {line} 'z'.txt", b"a");
        let rules = [rule("txt", "vim +{line} {file}", OpenMode::Auto)];
        let (_, launch) = launch(plan(
            &rules,
            target(&text, Some(7), None),
            Variables::default(),
        ));
        assert_eq!(launch.args, [OsStr::new("+7"), text.as_os_str()]);
    }

    #[test]
    fn the_program_is_looked_up_in_the_path_of_the_shell() {
        let dir = temp_dir("path");
        let text = file(&dir, "a.txt", b"a");
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).expect("bin directory");
        let program = file(&bin, "my-editor", b"#!/bin/sh\n");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
            .expect("executable");
        for path in [bin.to_string_lossy().into_owned(), "bin".to_owned()] {
            let variables = Variables {
                path: Some(&path),
                editor: Some("my-editor"),
                visual: None,
            };
            let mut target = target(&text, None, None);
            target.directory = Some(&dir);
            let (_, launch) = launch(plan(&[], target, variables));
            assert_eq!(launch.program, program, "{path}");
            assert_eq!(launch.path.as_deref(), Some(path.as_str()));
            assert_eq!(launch.directory.as_deref(), Some(dir.as_path()));
            let command = command(&launch);
            assert_eq!(command.get_current_dir(), Some(dir.as_path()));
            assert!(
                command
                    .get_envs()
                    .any(|(name, value)| name == "PATH" && value == Some(OsStr::new(&path)))
            );
        }
        let missing = Variables {
            path: Some("/nonexistent"),
            editor: Some("my-editor"),
            visual: None,
        };
        let (_, launch) = launch(plan(&[], target(&text, None, None), missing));
        assert_eq!(launch.program, PathBuf::from("my-editor"));
    }
}
