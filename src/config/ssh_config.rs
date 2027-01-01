//! Host names of the user's OpenSSH configuration, `~/.ssh/config`. Read only, and only
//! the `Host` and `Include` keywords: `ssh` itself resolves everything else.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use glob::{MatchOptions, Pattern};

/// Deepest `Include` followed, the limit of OpenSSH.
const MAX_INCLUDE_DEPTH: usize = 16;

/// The host names of the `Host` lines of `<home>/.ssh/config` and of the files it
/// includes, in reading order, without duplicate. Patterns (`*`, `?`, `!`) and names
/// starting with `-` (read as an option by `ssh`) are skipped. Empty when there is no
/// file; a file that cannot be read is logged and the others are still read.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "listed by the command palette, issue #736")
)]
pub fn hosts(home: &Path) -> Vec<String> {
    let mut reader = Reader {
        home,
        chain: Vec::new(),
        seen: HashSet::new(),
        hosts: Vec::new(),
    };
    reader.read(&home.join(".ssh/config"));
    reader.hosts
}

struct Reader<'a> {
    home: &'a Path,
    /// The files being read, from the root to the current one: an `Include` of one of
    /// them is not followed, which would only repeat it.
    chain: Vec<PathBuf>,
    seen: HashSet<String>,
    hosts: Vec<String>,
}

impl Reader<'_> {
    fn read(&mut self, path: &Path) {
        let content = match fs::read(path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                log::warn!("cannot read {}: {error}", path.display());
                return;
            }
        };
        self.chain.push(path.to_path_buf());
        for line in String::from_utf8_lossy(&content).lines() {
            self.line(line);
        }
        self.chain.pop();
    }

    fn line(&mut self, line: &str) {
        // `Keyword value` or `Keyword=value`.
        let line = line.trim_start();
        let Some(end) = line.find(|c: char| c.is_whitespace() || c == '=') else {
            return;
        };
        let (keyword, rest) = line.split_at(end);
        let host = keyword.eq_ignore_ascii_case("host");
        if !host && !keyword.eq_ignore_ascii_case("include") {
            return;
        }
        let rest = rest.trim_start();
        let rest = rest.strip_prefix('=').unwrap_or(rest);
        // Quotes and trailing comments; a line with an unclosed quote is skipped, `ssh`
        // refuses it.
        let Some(arguments) = shlex::split(rest) else {
            return;
        };
        for argument in arguments {
            if host {
                self.host(argument);
            } else {
                self.include(&argument);
            }
        }
    }

    fn host(&mut self, name: String) {
        // A control character would act on the terminal the name is typed in.
        let skipped = name.is_empty()
            || name.starts_with('-')
            || name.contains(['*', '?', '!'])
            || name.contains(char::is_control);
        if !skipped && self.seen.insert(name.clone()) {
            self.hosts.push(name);
        }
    }

    /// Reads the files matching `pattern`, relative to `~/.ssh` unless absolute or
    /// starting with `~/`, in alphabetical order.
    fn include(&mut self, pattern: &str) {
        // The root file is at depth 0.
        if self.chain.len() > MAX_INCLUDE_DEPTH {
            return;
        }
        let (base, pattern) = match pattern.strip_prefix("~/") {
            Some(rest) => (Some(self.home.to_path_buf()), rest),
            None if Path::new(pattern).is_absolute() => (None, pattern),
            None => (Some(self.home.join(".ssh")), pattern),
        };
        let full = match &base {
            // The directory is a path, not a pattern.
            Some(base) => match base.to_str() {
                Some(base) => format!("{}/{pattern}", Pattern::escape(base)),
                None => {
                    log::warn!("cannot include {pattern}: {} is not UTF-8", base.display());
                    return;
                }
            },
            None => pattern.to_owned(),
        };
        // As in a shell: `*` matches neither a `/` nor the leading dot of a hidden file.
        let options = MatchOptions {
            require_literal_separator: true,
            require_literal_leading_dot: true,
            ..MatchOptions::new()
        };
        let paths = match glob::glob_with(&full, options) {
            Ok(paths) => paths,
            Err(error) => {
                log::warn!("invalid Include pattern {pattern}: {error}");
                return;
            }
        };
        for path in paths {
            match path {
                Ok(path) if !self.chain.contains(&path) => self.read(&path),
                Ok(_) => {}
                Err(error) => log::warn!("cannot include {pattern}: {error}"),
            }
        }
    }
}

#[cfg(test)]
mod tests;
