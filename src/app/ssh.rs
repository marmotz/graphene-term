//! The `ssh` wrapper asks which integration mode applies to a host and waits for the
//! answer on its terminal: from the configuration, or from the user through a dialog,
//! one host at a time per window.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use crate::config::{self, ConfigError, SshConfig, SshMode};
use crate::i18n::ConfigMsg;
use crate::renderer::chrome::dialog::{Answer, SshModeRequest};
use crate::terminal::PaneId;

use super::{Overlay, Session};

/// The answer to the connection `id`, as the wrapper reads it on its terminal.
fn reply(id: u64, mode: SshMode) -> String {
    format!("\x1b]6973;{id};{}\x1b\\", mode.name())
}

/// The requests waiting for the dialog.
#[derive(Debug, Default)]
pub(super) struct ModeRequests {
    waiting: VecDeque<SshModeRequest>,
}

impl ModeRequests {
    /// The answer to send at once: the mode of the configuration. With `ask`, the
    /// request also waits for the dialog, and the real answer follows.
    fn receive(&mut self, ssh: &SshConfig, request: SshModeRequest) -> String {
        let mode = ssh.mode_for(&request.host);
        let text = reply(request.id, mode);
        if mode == SshMode::Ask {
            self.waiting.push_back(request);
        }
        text
    }

    /// The next request to ask about. It stays first in line until
    /// [`Self::answered`], so a dialog another overlay replaced comes back. Those of
    /// closed panes are dropped, and those a choice made meanwhile settles are answered
    /// in `settled`.
    fn next(
        &mut self,
        ssh: &SshConfig,
        open: impl Fn(PaneId) -> bool,
        settled: &mut Vec<(PaneId, String)>,
    ) -> Option<SshModeRequest> {
        while let Some(request) = self.waiting.front() {
            if open(request.pane) {
                match ssh.mode_for(&request.host) {
                    SshMode::Ask => return Some(request.clone()),
                    mode => settled.push((request.pane, reply(request.id, mode))),
                }
            }
            self.waiting.pop_front();
        }
        None
    }

    /// Takes the answered `request` out of the line.
    fn answered(&mut self, request: &SshModeRequest) {
        self.waiting.retain(|waiting| waiting != request);
    }
}

/// Applies `answer` to `request`: the answer to send, and the mode to remember for the
/// host, set in `ssh`. A cancelled dialog leaves this connection plain and remembers
/// nothing.
fn settle(
    ssh: &mut SshConfig,
    request: &SshModeRequest,
    answer: Answer,
) -> (String, Option<SshMode>) {
    let chosen = match answer {
        Answer::Ssh(mode) => Some(mode),
        _ => None,
    };
    if let Some(mode) = chosen {
        ssh.hosts.insert(request.host.clone(), mode);
    }
    (reply(request.id, chosen.unwrap_or(SshMode::Off)), chosen)
}

impl Session {
    /// Answers the `ssh` of `pane` asking for the mode of `host`.
    pub(super) fn ssh_mode_requested(
        &mut self,
        pane: PaneId,
        id: u64,
        host: String,
        from: Option<Arc<str>>,
    ) {
        let request = SshModeRequest {
            pane,
            id,
            host,
            from,
        };
        let text = self.ssh_requests.receive(&self.ssh, request);
        self.send_to_pane(pane, text);
        self.open_ssh_dialog();
    }

    /// Opens the dialog of the next waiting request, when no overlay is open.
    pub(super) fn open_ssh_dialog(&mut self) {
        if self.overlay.is_some() {
            return;
        }
        let mut settled = Vec::new();
        let workspace = &self.workspace;
        let next = self.ssh_requests.next(
            &self.ssh,
            |pane| workspace.tab_of(pane).is_some(),
            &mut settled,
        );
        for (pane, text) in settled {
            self.send_to_pane(pane, text);
        }
        if let Some(request) = next {
            self.overlay = Some(Overlay::SshMode(request));
            self.window.request_redraw();
            self.update_pointer();
        }
    }

    /// Applies the user's `answer` to the dialog of `request`: the choice goes to
    /// `[ssh.hosts]` and to the waiting `ssh`.
    pub(super) fn answer_ssh(&mut self, request: &SshModeRequest, answer: Answer) {
        self.ssh_requests.answered(request);
        let (text, remembered) = settle(&mut self.ssh, request, answer);
        if let Some(mode) = remembered {
            self.remember_ssh_host(&request.host, mode);
        }
        self.send_to_pane(request.pane, text);
        self.open_ssh_dialog();
    }

    /// Writes the choice in the configuration file; a failed write shows in the config
    /// banner.
    fn remember_ssh_host(&mut self, host: &str, mode: SshMode) {
        let Some(file) = config::config_file() else {
            let error = ConfigError::read(PathBuf::from("config.toml"), ConfigMsg::NoConfigDir);
            self.show_config_error(error);
            return;
        };
        if let Err(error) = config::write_ssh_host(&file, host, mode) {
            self.show_config_error(error);
        }
    }

    fn send_to_pane(&mut self, id: PaneId, text: String) {
        if let Some(pane) = self.workspace.pane_mut(id) {
            pane.terminal.write(text.into_bytes());
        }
    }
}

#[cfg(test)]
mod tests;
