//! The `ssh` wrapper asks which integration mode applies to a host and waits for the
//! answer on its terminal: from the configuration, or from the user through a dialog,
//! one host at a time per window.

use std::collections::VecDeque;
use std::path::PathBuf;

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
    pub(super) fn ssh_mode_requested(&mut self, pane: PaneId, id: u64, host: String) {
        let request = SshModeRequest { pane, id, host };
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
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn request(pane: u64, id: u64, host: &str) -> SshModeRequest {
        SshModeRequest {
            pane: PaneId(pane),
            id,
            host: host.to_owned(),
        }
    }

    fn asking() -> SshConfig {
        SshConfig {
            integration: SshMode::Ask,
            hosts: BTreeMap::new(),
        }
    }

    fn next(requests: &mut ModeRequests, ssh: &SshConfig) -> Option<SshModeRequest> {
        let mut settled = Vec::new();
        let next = requests.next(ssh, |_| true, &mut settled);
        assert!(settled.is_empty(), "{settled:?}");
        next
    }

    #[test]
    fn the_answer_follows_the_configuration() {
        let ssh = SshConfig {
            integration: SshMode::Cache,
            hosts: BTreeMap::from([
                ("deploy@prod".to_owned(), SshMode::Ephemeral),
                ("backup".to_owned(), SshMode::Off),
            ]),
        };
        let mut requests = ModeRequests::default();
        let mut answer = |host| requests.receive(&ssh, request(0, 42, host));
        assert_eq!(answer("a@b"), "\x1b]6973;42;cache\x1b\\");
        assert_eq!(answer("deploy@prod"), "\x1b]6973;42;ephemeral\x1b\\");
        assert_eq!(answer("root@backup"), "\x1b]6973;42;off\x1b\\");
        assert_eq!(next(&mut requests, &ssh), None);
    }

    #[test]
    fn ask_answers_ask_then_the_choice_which_is_remembered() {
        let mut ssh = asking();
        let mut requests = ModeRequests::default();
        let text = requests.receive(&ssh, request(0, 1, "a@b"));
        assert_eq!(text, "\x1b]6973;1;ask\x1b\\");
        let shown = next(&mut requests, &ssh).unwrap();
        // Unanswered, it is asked again: another overlay may replace the dialog.
        assert_eq!(next(&mut requests, &ssh).as_ref(), Some(&shown));
        requests.answered(&shown);
        let (text, remembered) = settle(&mut ssh, &shown, Answer::Ssh(SshMode::Ephemeral));
        assert_eq!(text, "\x1b]6973;1;ephemeral\x1b\\");
        assert_eq!(remembered, Some(SshMode::Ephemeral));
        assert_eq!(ssh.mode_for("a@b"), SshMode::Ephemeral);
    }

    #[test]
    fn escape_answers_off_and_remembers_nothing() {
        let mut ssh = asking();
        let (text, remembered) = settle(&mut ssh, &request(0, 3, "a@b"), Answer::Cancel);
        assert_eq!(text, "\x1b]6973;3;off\x1b\\");
        assert_eq!(remembered, None);
        assert_eq!(ssh, asking());
    }

    #[test]
    fn requests_wait_their_turn_and_a_choice_settles_the_same_host() {
        let mut ssh = asking();
        let mut requests = ModeRequests::default();
        requests.receive(&ssh, request(0, 1, "a@b"));
        requests.receive(&ssh, request(1, 2, "a@b"));
        requests.receive(&ssh, request(2, 3, "c@d"));
        requests.receive(&ssh, request(3, 4, "e@f"));
        let first = next(&mut requests, &ssh).unwrap();
        assert_eq!(first.id, 1);
        requests.answered(&first);
        settle(&mut ssh, &first, Answer::Ssh(SshMode::Cache));
        let mut settled = Vec::new();
        // The pane of the third one is closed meanwhile.
        let shown = requests.next(&ssh, |pane| pane != PaneId(2), &mut settled);
        let shown = shown.unwrap();
        assert_eq!(shown.id, 4);
        requests.answered(&shown);
        assert_eq!(settled, [(PaneId(1), "\x1b]6973;2;cache\x1b\\".to_owned())]);
        assert_eq!(next(&mut requests, &ssh), None);
    }
}
