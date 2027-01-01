//! What runs in a pane: the values the rules of `[[profiles.rules]]` compare.

use std::path::PathBuf;

use super::{Backend, Terminal, process};
use crate::timeline::Phase;
use crate::timeline::ssh::Level;

/// The state of a pane, as the rules see it. A value that cannot be told is `None`, and
/// matches no test.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleContext {
    /// Who the foreground program runs as.
    pub user: Option<String>,
    /// The host of the ssh session the pane is in, `None` on this machine.
    pub host: Option<String>,
    /// The name typed for that host, such as an alias of `~/.ssh/config`: the `host`
    /// tests match either of the two.
    pub host_alias: Option<String>,
    /// The current directory, on the host of an ssh session.
    pub dir: Option<String>,
    /// The home directory `~` stands for in `dir`.
    pub home: Option<String>,
    /// The program in the foreground, the shell at its prompt.
    pub command: Option<String>,
}

impl RuleContext {
    /// The context of a pane in the ssh session `level`, running `command_line` when
    /// a command runs there.
    fn remote(level: &Level, command_line: Option<&str>) -> Self {
        let (user, host) = level
            .host
            .rsplit_once('@')
            .map_or((None, &*level.host), |(user, host)| (Some(user), host));
        let filled = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        Self {
            user: user.and_then(filled),
            host: filled(host),
            host_alias: level.alias.as_deref().and_then(filled),
            dir: filled(&level.cwd),
            home: filled(&level.home),
            command: command_line.and_then(program_of),
        }
    }
}

/// The name of the program a command line runs: its first word that is not a variable
/// assignment, without its folder.
fn program_of(line: &str) -> Option<String> {
    let word = line.split_whitespace().find(|word| !is_assignment(word))?;
    let name = word.rsplit('/').next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

impl Terminal {
    /// What runs in the terminal now. Reading it never waits for the multiplexing
    /// server, which answers in the background and wakes the pane up.
    pub fn context(&self) -> RuleContext {
        {
            let timeline = self
                .timeline
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(level) = timeline.remote() {
                let current = timeline.current();
                let running = current.phase == Phase::Running;
                return RuleContext::remote(level, running.then_some(current.command.as_str()));
            }
        }
        let text = |dir: PathBuf| dir.to_string_lossy().into_owned();
        let (user, command) = match &self.backend {
            Backend::Local { shell_pid, .. } => {
                let pid = process::foreground_pid(*shell_pid).unwrap_or(*shell_pid);
                let command = process::foreground_program(*shell_pid).or_else(|| self.shell_name());
                (process::process_user(pid), command)
            }
            Backend::Remote {
                connection,
                pane,
                foreground,
                proxy,
                ..
            } => match connection.cached_foreground(*pane, foreground, proxy) {
                // Not answered yet.
                None => (None, None),
                // The shell of a server pane runs as the user of the window.
                Some(None) => (process::current_user(), self.shell_name()),
                Some(Some(program)) => (program.user, Some(program.name)),
            },
            // Neither the user nor the home directory there is known.
            Backend::Tmux { command, .. } => {
                return RuleContext {
                    dir: self.title_dir().map(text),
                    command: command.clone(),
                    ..RuleContext::default()
                };
            }
        };
        RuleContext {
            user,
            host: None,
            host_alias: None,
            dir: self.title_dir().map(text),
            home: std::env::var_os("HOME").map(|home| text(home.into())),
            command,
        }
    }
}

#[cfg(test)]
mod tests;
