//! Why a command failed, for the few failures a beginner meets most: found from its
//! exit code and the last lines of its output, with a command that helps to look into
//! it. Pure, apart from [`System::host`].
//!
//! The messages are those of bash, zsh, fish, coreutils and the C library in English,
//! French, Spanish, German and Italian, taken from real outputs (see `fixtures/`) and
//! from the message catalogs of bash and of the C library. Without a conclusion, there
//! is no diagnosis.
//!
//! Everything read in an output is untrusted: a name, path or port is only kept when it
//! can go into a command line (see [`command_name`] and [`safe_path`]).

use std::ffi::OsStr;
use std::sync::OnceLock;

/// Longest command name kept, in bytes.
const MAX_NAME: usize = 128;
/// Longest path kept, in bytes.
const MAX_PATH: usize = 4096;

/// The shells say it of a command they do not find.
const COMMAND_NOT_FOUND: &[&str] = &[
    "command not found",
    "commande introuvable",
    "orden no encontrada",
    "Kommando nicht gefunden",
    "comando non trovato",
    "Unknown command",
];
/// `EACCES`.
const PERMISSION_DENIED: &[&str] = &[
    "Permission denied",
    "Permission non accordée",
    "Permiso denegado",
    "Keine Berechtigung",
    "Permesso negato",
];
/// `ENOENT`.
const NO_SUCH_FILE: &[&str] = &[
    "No such file or directory",
    "Aucun fichier ou dossier de ce nom",
    "No existe el fichero o el directorio",
    "Datei oder Verzeichnis nicht gefunden",
    "File o directory non esistente",
];
/// The end of what the `cd` of fish says of a directory which is not there.
const CD_NO_SUCH_DIRECTORY: &[&str] = &[
    "does not exist",
    "n’existe pas",
    "no existe",
    "existiert nicht",
];
/// `EADDRINUSE`.
const ADDRESS_IN_USE: &[&str] = &[
    "Address already in use",
    "Adresse déjà utilisée",
    "La dirección ya se está usando",
    "Die Adresse wird bereits verwendet",
    "Indirizzo già in uso",
];
/// `ENOSPC`.
const NO_SPACE_LEFT: &[&str] = &[
    "No space left on device",
    "Aucun espace disponible sur le périphérique",
    "No queda espacio en el dispositivo",
    "Auf dem Gerät ist kein Speicherplatz mehr verfügbar",
    "Spazio esaurito sul device",
];
/// Why else a command may end with 126 or 127: the file is there and allowed, and
/// still cannot be run. No diagnosis covers it.
const CANNOT_RUN: &[&str] = &[
    // A directory (`EISDIR`, then what the catalog of bash says of it in French).
    "Is a directory",
    "est un dossier",
    "Ceci est un répertoire",
    "Es un directorio",
    "Ist ein Verzeichnis",
    "È una directory",
    // Not a program of this machine (`ENOEXEC`, then bash).
    "Exec format error",
    "Erreur de format pour exec",
    "Formato de ejecutable incorrecto",
    "Fehler im Format der Programmdatei",
    "Formato eseguibile non valido",
    "cannot execute binary file",
    "ne peut exécuter le fichier binaire",
    "no se puede ejecutar el fichero binario",
    "Binärdatei kann nicht ausgeführt werden",
    "impossibile eseguire il file binario",
    // Its interpreter or its loader is missing.
    "bad interpreter",
    "mauvais interpréteur",
    "intérprete erróneo",
    "Defekter Interpreter",
    "interprete errato",
    "required file not found",
    "le fichier requis n'a pas été trouvé",
    "no se ha encontrado el fichero requerido",
    "Kann nicht ausführen. Datei nicht gefunden",
    "file richiesto non trovato",
    "Failed to execute process",
];

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// `name` is only made of ASCII letters, digits and `._+-`, and starts with no `-`;
    /// `None` when the output gave no such name.
    CommandNotFound {
        name: Option<String>,
    },
    /// `script`: the file is a program the command ran by its path, which lacks the
    /// permission to be run. See [`safe_path`] for `path`.
    PermissionDenied {
        path: Option<String>,
        script: bool,
    },
    /// See [`safe_path`] for `path`.
    NoSuchFile {
        path: Option<String>,
    },
    PortInUse {
        port: Option<u16>,
    },
    DiskFull,
}

/// The diagnosis of a failed command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnosis {
    pub problem: Problem,
    /// The output may come from another machine, of which nothing is known.
    pub remote: bool,
}

/// The package manager which finds the package of a missing command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Brew,
}

impl PackageManager {
    /// In the order they are looked for: Debian also ships a game called `pacman`.
    const ALL: [(PackageManager, &str); 5] = [
        (PackageManager::Apt, "apt"),
        (PackageManager::Dnf, "dnf"),
        (PackageManager::Pacman, "pacman"),
        (PackageManager::Zypper, "zypper"),
        (PackageManager::Brew, "brew"),
    ];

    /// The one found in the directories of `path`, a `PATH`.
    fn find(path: &OsStr) -> Option<Self> {
        let directories: Vec<_> = std::env::split_paths(path)
            .filter(|directory| directory.is_absolute())
            .collect();
        Self::ALL
            .iter()
            .find(|(_, program)| {
                directories
                    .iter()
                    .any(|directory| directory.join(program).is_file())
            })
            .map(|(manager, _)| *manager)
    }

    /// The command looking for the package of the command `name`.
    fn search(self, name: &str) -> String {
        let search = match self {
            PackageManager::Apt => "apt search",
            PackageManager::Dnf => "dnf provides",
            PackageManager::Pacman => "pacman -F",
            PackageManager::Zypper => "zypper search",
            PackageManager::Brew => "brew search",
        };
        format!("{search} {name}")
    }
}

/// How the open ports are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ports {
    /// `ss`, on Linux.
    Ss,
    /// `lsof`, on macOS.
    Lsof,
}

/// What the suggested commands depend on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct System {
    pub packages: Option<PackageManager>,
    pub ports: Option<Ports>,
}

impl System {
    /// This machine, with the package manager found in `path`, a `PATH`.
    pub fn detect(path: Option<&OsStr>) -> Self {
        let ports = if cfg!(target_os = "linux") {
            Some(Ports::Ss)
        } else if cfg!(target_os = "macos") {
            Some(Ports::Lsof)
        } else {
            None
        };
        System {
            packages: path.and_then(PackageManager::find),
            ports,
        }
    }

    /// [`System::detect`], looked up once: with `shell_path`, the `PATH` of the shell
    /// (see [`crate::timeline::ShellEnv`]), else with that of Graphene.
    pub fn host(shell_path: Option<&str>) -> Self {
        static HOST: OnceLock<System> = OnceLock::new();
        *HOST.get_or_init(|| {
            let own = std::env::var_os("PATH");
            System::detect(shell_path.map(OsStr::new).or(own.as_deref()))
        })
    }
}

impl Diagnosis {
    /// Why `command` ended with `code`, `output` being its last lines, joined where the
    /// terminal wrapped them. `None` when neither tells.
    pub fn of(code: i32, command: &str, output: &str, remote: bool) -> Option<Self> {
        let lines: Vec<&str> = output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let problem = match code {
            126 => not_allowed(command, &lines),
            127 => not_found(&lines),
            _ => from_messages(&lines),
        }?;
        Some(Diagnosis { problem, remote })
    }

    /// The command line which helps with the problem, with no line break: it is to be
    /// inserted at the prompt, never run. `None` when none does, or when nothing safe
    /// could be read in the output.
    pub fn suggestion(&self, system: System) -> Option<String> {
        match &self.problem {
            Problem::CommandNotFound { name } => {
                let packages = system.packages.filter(|_| !self.remote)?;
                Some(packages.search(name.as_deref()?))
            }
            Problem::PermissionDenied { path, script } => {
                let run = if *script { "chmod +x" } else { "ls -l" };
                Some(format!("{run} {}", quote(path.as_deref()?)))
            }
            Problem::NoSuchFile { path } => {
                Some(format!("ls -la {}", quote(parent(path.as_deref()?)?)))
            }
            Problem::PortInUse { port } => {
                let ports = system.ports.filter(|_| !self.remote)?;
                let port = (*port)?;
                Some(match ports {
                    Ports::Ss => format!("ss -ltnp 'sport = :{port}'"),
                    Ports::Lsof => format!("lsof -nP -iTCP:{port} -sTCP:LISTEN"),
                })
            }
            Problem::DiskFull => Some("df -h".to_owned()),
        }
    }
}

/// Exit code 126: the command was found and could not be run.
fn not_allowed(command: &str, lines: &[&str]) -> Option<Problem> {
    if cannot_run(lines) {
        return None;
    }
    let message = lines
        .iter()
        .rev()
        .find_map(|line| Some((line, find_any(line, PERMISSION_DENIED)?)));
    // Without a message (fish words it its own way), the program the command names by
    // its path.
    let path = match message {
        Some((line, found)) => path_of(line, found),
        None => command_words(command).find(|word| word.contains('/')),
    };
    let script = path
        .is_some_and(|path| path.contains('/') && command_words(command).any(|word| word == path));
    Some(Problem::PermissionDenied {
        path: path.and_then(safe_path),
        script,
    })
}

/// Exit code 127: a command was not found.
fn not_found(lines: &[&str]) -> Option<Problem> {
    for line in lines.iter().rev() {
        let name = if let Some(found) = find_any(line, COMMAND_NOT_FOUND) {
            path_of(line, found)
        } else if line.starts_with("env:") {
            // `env` words it as a missing file.
            find_any(line, NO_SUCH_FILE).and_then(|found| path_of(line, found))
        } else {
            continue;
        };
        return Some(match name {
            // A program named by its path: the file is missing.
            Some(path) if path.contains('/') => Problem::NoSuchFile {
                path: safe_path(path),
            },
            name => Problem::CommandNotFound {
                name: name.and_then(command_name),
            },
        });
    }
    if cannot_run(lines) {
        return None;
    }
    from_messages(lines).or(Some(Problem::CommandNotFound { name: None }))
}

/// The problem told by the last line with a known message.
fn from_messages(lines: &[&str]) -> Option<Problem> {
    for (index, line) in lines.iter().enumerate().rev() {
        if find_any(line, NO_SPACE_LEFT).is_some() {
            return Some(Problem::DiskFull);
        }
        if find_any(line, ADDRESS_IN_USE).is_some() {
            // The last lines may repeat the message without the port.
            let port = lines[..=index]
                .iter()
                .rev()
                .filter(|line| find_any(line, ADDRESS_IN_USE).is_some())
                .find_map(|line| port_of(line));
            return Some(Problem::PortInUse { port });
        }
        if let Some(found) = find_any(line, PERMISSION_DENIED) {
            // The refusal of a server (`Permission denied (publickey)` of ssh) is not
            // about the permissions of a file.
            // Rust programs (`bat`, `rg`) add the error number the same way.
            let after = &line[found.1..];
            if after.starts_with(" (") && !after.starts_with(" (os error ") {
                continue;
            }
            // fish names the file of a redirection on the line before.
            let path = path_of(line, found).or_else(|| {
                let before = index.checked_sub(1)?;
                line.starts_with("open:")
                    .then(|| last_quoted(lines[before]))?
            });
            return Some(Problem::PermissionDenied {
                path: path.and_then(safe_path),
                script: false,
            });
        }
        if let Some(found) = find_any(line, NO_SUCH_FILE) {
            return Some(Problem::NoSuchFile {
                path: path_of(line, found).and_then(safe_path),
            });
        }
        if line.starts_with("cd") && find_any(line, CD_NO_SUCH_DIRECTORY).is_some() {
            return Some(Problem::NoSuchFile {
                path: last_quoted(line).and_then(safe_path),
            });
        }
    }
    None
}

fn cannot_run(lines: &[&str]) -> bool {
    lines
        .iter()
        .any(|line| find_any(line, CANNOT_RUN).is_some())
}

/// Byte range in `line` of the first of `messages` it holds, whatever the case: zsh
/// writes the messages of the C library without their capital.
fn find_any(line: &str, messages: &[&str]) -> Option<(usize, usize)> {
    messages.iter().find_map(|message| {
        line.char_indices().find_map(|(start, _)| {
            let mut rest = line[start..].chars();
            let mut length = 0;
            for wanted in message.chars() {
                let c = rest.next()?;
                if !c.to_lowercase().eq(wanted.to_lowercase()) {
                    return None;
                }
                length += c.len_utf8();
            }
            Some((start, start + length))
        })
    })
}

/// What the message at `found` in `line` is about: a path or a command name, as written
/// there.
fn path_of(line: &str, (start, end): (usize, usize)) -> Option<&str> {
    let before = &line[..start];
    let after = &line[end..];
    // After the message: `zsh: permission denied: ./run`, `[Errno 2] …: 'file'`.
    if let Some(rest) = after.strip_prefix(": ") {
        let rest = rest.trim();
        return Some(unquote(rest)).filter(|path| !path.is_empty());
    }
    // `ENOENT: no such file or directory, open 'file'`.
    if let Some(path) = last_quoted(after) {
        return Some(path);
    }
    // `cp: cannot stat 'file': …`
    if let Some(path) = last_quoted(before) {
        return Some(path);
    }
    // `bash: line 1: file: …`, the first part being the program which speaks.
    let before = before.trim_end().strip_suffix(':')?;
    let (_, path) = before.rsplit_once(": ")?;
    Some(path.trim()).filter(|path| !path.is_empty())
}

/// The quoting marks of the messages: opening, closing.
const QUOTES: &[(char, char)] = &[
    ('\'', '\''),
    ('"', '"'),
    ('‘', '’'),
    ('“', '”'),
    ('„', '“'),
    ('«', '»'),
];

/// The content of the last quoted part of `text`. A straight quote inside a word is an
/// apostrophe.
fn last_quoted(text: &str) -> Option<&str> {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    let mut found = None;
    let mut from = 0;
    while let Some(opening) = text[from..].chars().next() {
        let start = from + opening.len_utf8();
        let straight = matches!(opening, '\'' | '"');
        let closing = QUOTES
            .iter()
            .find(|(open, _)| *open == opening)
            .map(|(_, close)| *close)
            .filter(|_| !straight || boundary(text[..from].chars().next_back()));
        let end = closing.and_then(|closing| {
            text[start..]
                .match_indices(closing)
                .map(|(at, _)| start + at)
                .find(|end| !straight || boundary(text[end + closing.len_utf8()..].chars().next()))
                .map(|end| (end, end + closing.len_utf8()))
        });
        match end {
            Some((end, next)) => {
                // French puts blanks inside its quotation marks.
                found = Some(text[start..end].trim()).filter(|content| !content.is_empty());
                from = next;
            }
            None => from = start,
        }
    }
    found
}

/// `text` without the quoting marks around it.
fn unquote(text: &str) -> &str {
    QUOTES
        .iter()
        .find_map(|(open, close)| text.strip_prefix(*open)?.strip_suffix(*close))
        .unwrap_or(text)
}

/// The first word of each command of the command line `command`, without its quotes.
fn command_words(command: &str) -> impl Iterator<Item = &str> {
    command.split(['&', '|', ';']).filter_map(|part| {
        let part = part.trim_start();
        match part.chars().next()? {
            quote @ ('\'' | '"') => part[1..].split(quote).next(),
            _ => part.split_whitespace().next(),
        }
    })
}

/// The port of an address or of `port N` in `line`.
fn port_of(line: &str) -> Option<u16> {
    let port = |digits: &str| {
        digits
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| digits.parse::<u16>().ok())
            .flatten()
            .filter(|port| *port != 0)
    };
    let trim = |word: &'_ str| -> String {
        word.trim_end_matches([':', ',', ';', '.', ')', '}', '\'', '"'])
            .to_owned()
    };
    let words: Vec<&str> = line.split_whitespace().collect();
    words.iter().enumerate().find_map(|(index, word)| {
        let word = trim(word);
        if word.eq_ignore_ascii_case("port") {
            return port(&trim(words.get(index + 1)?));
        }
        let (address, digits) = word.rsplit_once(':')?;
        // Not a time or a line number: what precedes must look like an address.
        let address = address.trim_start_matches(['(', '\'', '"']);
        let is_address = address.is_empty()
            || address.ends_with([':', ']', '*'])
            || address == "localhost"
            || address.parse::<std::net::Ipv4Addr>().is_ok();
        port(digits).filter(|_| is_address)
    })
}

/// `name` when it may be written as such in a command line.
fn command_name(name: &str) -> Option<String> {
    let allowed = !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
    allowed.then(|| name.to_owned())
}

/// `path` when it may be quoted into a command line: no control character, no
/// backslash (fish reads it inside single quotes), and nothing a command would take
/// for an option.
fn safe_path(path: &str) -> Option<String> {
    let allowed = !path.is_empty()
        && path.len() <= MAX_PATH
        && !path.starts_with('-')
        && !path.chars().any(|c| c.is_control() || c == '\\');
    allowed.then(|| path.to_owned())
}

/// The directory holding `path`.
fn parent(path: &str) -> Option<&str> {
    let trimmed = path.trim_end_matches('/');
    Some(match trimmed.rsplit_once('/') {
        _ if trimmed.is_empty() => "/",
        Some(("", _)) => "/",
        Some((parent, _)) => parent,
        None => ".",
    })
}

/// `text` as one single-quoted word of a shell.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests;
