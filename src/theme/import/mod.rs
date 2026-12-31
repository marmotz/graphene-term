//! Theme files of other terminals (iTerm2, Kitty, Alacritty and Ghostty) read into a
//! [`Palette`]. Only the colors are read; those a file leaves out, and the interface
//! colors of Graphene, are derived from the others ([`derive`]).
//!
//! [`crate::theme::edit::create`] writes the result as a user theme; [`install`] does both
//! for the command line.

mod alacritty;
mod derive;
mod ghostty;
mod iterm;
mod kitty;

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use alacritty_terminal::vte::ansi::Rgb;

use crate::theme::edit::{self, Conflict, CreateError};
use crate::theme::palette::Palette;

/// Largest theme file read: real ones hold a few kilobytes.
pub const MAX_SIZE: u64 = 1024 * 1024;

/// A theme read from a file of another terminal.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The file name without its extension nor leading dots. It may still not be a
    /// valid theme name: [`crate::theme::edit::create`] checks it.
    pub name: String,
    pub palette: Palette,
    /// What the file holds that was left out, in the order found.
    pub warnings: Vec<Warning>,
}

/// Something a theme file holds that the import leaves out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// A color which is not hexadecimal (X11 name, OKLCH) or is malformed: it is
    /// handled as absent. `key` is the name of the color in the file.
    UnsupportedColor { key: String, value: String },
    /// Another file the theme includes, which is not read.
    IncludeIgnored(String),
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedColor { key, value } => {
                write!(f, "`{key}`: unsupported color `{value}`, ignored")
            }
            Self::IncludeIgnored(file) => write!(f, "included file `{file}` is not read"),
        }
    }
}

/// Why a file cannot be imported.
#[derive(Debug)]
pub enum ImportError {
    /// The file cannot be read, or is not text when it should be.
    Read(io::Error),
    /// The file is larger than [`MAX_SIZE`].
    TooLarge,
    /// The file is not a valid property list (iTerm2) or TOML document (Alacritty).
    Syntax(String),
    /// Neither a background nor a foreground color: this is not a theme.
    NoColors,
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(f, "cannot read the file: {error}"),
            Self::TooLarge => f.write_str("the file is larger than 1 MiB"),
            Self::Syntax(error) => write!(f, "invalid file: {error}"),
            Self::NoColors => f.write_str("no background nor foreground color in the file"),
        }
    }
}

impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            _ => None,
        }
    }
}

/// Reads the theme file `path`. An `.itermcolors` file is read as iTerm2, a `.toml`
/// one as Alacritty; any other one as Kitty or Ghostty, according to its lines.
pub fn import(path: &Path) -> Result<Imported, ImportError> {
    let bytes = read(path)?;
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);

    let mut source = Source::default();
    match extension.as_deref() {
        Some("itermcolors") => iterm::read(&bytes, &mut source)?,
        Some("toml") => alacritty::read(text(&bytes)?, &mut source)?,
        _ => {
            let text = text(&bytes)?;
            if is_ghostty(text) {
                ghostty::read(text, &mut source);
            } else {
                kitty::read(text, &mut source);
            }
        }
    }

    let palette = derive::palette(&source).ok_or(ImportError::NoColors)?;
    let name = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().trim_start_matches('.').to_owned())
        .unwrap_or_default();
    Ok(Imported {
        name,
        palette,
        warnings: source.warnings,
    })
}

/// A user theme written by [`install`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub file: PathBuf,
    pub warnings: Vec<Warning>,
}

/// `--import-theme`: imports `source` as the user theme `name`, else named after the
/// file, without activating it. The error is the message to print, with the option
/// which would let the import go through.
pub fn install(
    config_dir: &Path,
    source: &Path,
    name: Option<&str>,
    replace: bool,
) -> Result<Installed, String> {
    let imported =
        import(source).map_err(|error| format!("cannot import {}: {error}", source.display()))?;
    let name = name.map_or(imported.name, str::to_owned);
    let file = edit::create(config_dir, &name, &imported.palette, replace).map_err(|error| {
        let hint = match &error {
            CreateError::Taken(Conflict::User) => {
                "; use --replace to overwrite it, or --name to pick another name"
            }
            CreateError::Taken(Conflict::BuiltIn) | CreateError::Name(_) => {
                "; use --name to pick another name"
            }
            CreateError::Write(_) => "",
        };
        format!("cannot save the theme `{name}`: {error}{hint}")
    })?;
    Ok(Installed {
        name,
        file,
        warnings: imported.warnings,
    })
}

fn read(path: &Path) -> Result<Vec<u8>, ImportError> {
    let file = File::open(path).map_err(ImportError::Read)?;
    let mut bytes = Vec::new();
    file.take(MAX_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(ImportError::Read)?;
    if bytes.len() as u64 > MAX_SIZE {
        return Err(ImportError::TooLarge);
    }
    Ok(bytes)
}

/// `bytes` as UTF-8, without its byte order mark.
fn text(bytes: &[u8]) -> Result<&str, ImportError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| ImportError::Read(io::Error::new(io::ErrorKind::InvalidData, error)))?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

/// The lines of a `key value` file which are neither empty nor comments, trimmed.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Whether most lines are `key = value` (Ghostty) rather than `key value` (Kitty, whose
/// shortcuts may hold a `=` too, but after a space).
fn is_ghostty(text: &str) -> bool {
    let (assignments, others): (Vec<&str>, Vec<&str>) = lines(text).partition(|line| {
        line.split_once('=')
            .is_some_and(|(key, _)| !key.trim_end().contains(char::is_whitespace))
    });
    assignments.len() > others.len()
}

/// One of the colors a theme file may set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Foreground,
    Background,
    Cursor,
    CursorText,
    SelectionBackground,
    SelectionForeground,
    /// One of the 16 ANSI colors.
    Ansi(u8),
}

/// The colors found in a theme file, before the missing ones are derived.
#[derive(Debug, Default)]
struct Source {
    foreground: Option<Rgb>,
    background: Option<Rgb>,
    cursor: Option<Rgb>,
    cursor_text: Option<Rgb>,
    selection_background: Option<Rgb>,
    selection_foreground: Option<Rgb>,
    ansi: [Option<Rgb>; 16],
    warnings: Vec<Warning>,
}

impl Source {
    /// Sets `slot`; an ANSI index above 15 has no place in a theme and is dropped.
    fn set(&mut self, slot: Slot, color: Option<Rgb>) {
        let target = match slot {
            Slot::Foreground => &mut self.foreground,
            Slot::Background => &mut self.background,
            Slot::Cursor => &mut self.cursor,
            Slot::CursorText => &mut self.cursor_text,
            Slot::SelectionBackground => &mut self.selection_background,
            Slot::SelectionForeground => &mut self.selection_foreground,
            Slot::Ansi(index) => match self.ansi.get_mut(usize::from(index)) {
                Some(target) => target,
                None => return,
            },
        };
        *target = color;
    }

    /// Sets `slot` from the written color `value` of the key `key`. A special value
    /// leaves it absent; an unsupported one too, with a warning.
    fn set_text(&mut self, slot: Slot, key: &str, value: &str) {
        if matches!(slot, Slot::Ansi(16..)) {
            return;
        }
        let value = unquote(value.trim());
        let color = parse_color(value);
        if color.is_none() && !is_special(value) {
            self.unsupported(key, value);
        }
        self.set(slot, color);
    }

    fn unsupported(&mut self, key: &str, value: &str) {
        self.warnings.push(Warning::UnsupportedColor {
            key: key.to_owned(),
            value: value.to_owned(),
        });
    }

    fn include(&mut self, file: &str) {
        self.warnings
            .push(Warning::IncludeIgnored(unquote(file.trim()).to_owned()));
    }
}

/// `value` without the quotes around it, if any.
fn unquote(value: &str) -> &str {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(value)
}

/// Whether `value` names no color of its own, such as the color of the cell.
fn is_special(value: &str) -> bool {
    [
        "",
        "none",
        "foreground",
        "background",
        "cellforeground",
        "cellbackground",
        "cell-foreground",
        "cell-background",
    ]
    .iter()
    .any(|special| value.eq_ignore_ascii_case(special))
}

/// Parses `#rrggbb`, `rrggbb`, `0xrrggbb` (Alacritty) and `#rgb`.
fn parse_color(text: &str) -> Option<Rgb> {
    let hash = text.strip_prefix('#');
    let hex = hash.or_else(|| text.strip_prefix("0x")).unwrap_or(text);
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let full = match hex.len() {
        6 => hex.to_owned(),
        3 if hash.is_some() => hex.chars().flat_map(|digit| [digit, digit]).collect(),
        _ => return None,
    };
    crate::theme::parse_color(&format!("#{full}"))
}

#[cfg(test)]
mod tests;
