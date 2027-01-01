//! Events sent by the terminals of a session.

use std::time::{Duration, Instant};

use alacritty_terminal::event::Event as TermEvent;
use winit::event_loop::ActiveEventLoop;

use crate::i18n::{self, Exit, Msg, TerminalMsg};
use crate::perf;
use crate::platform::clipboard;
use crate::platform::notifications::Notice;
use crate::terminal::PaneId;
use crate::terminal::pane::{self, HoldStep};
use crate::timeline::PaneNotice;
use crate::timeline::ssh::SshEvent;

use super::Session;
use super::toast::ToastNotice;

impl Session {
    /// Handles an event from the terminal of the pane `id`; events of a pane already
    /// closed are dropped.
    #[expect(clippy::too_many_lines, reason = "one arm per terminal event")]
    pub(super) fn handle_terminal_event(
        &mut self,
        id: PaneId,
        event: TermEvent,
        event_loop: &ActiveEventLoop,
    ) {
        let visible = self.workspace.is_visible(id);
        let active = self.workspace.active_pane_id() == Some(id);
        let reads_context = self.reads_context();
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        let mut notices = Vec::new();
        match event {
            TermEvent::Wakeup => {
                pane.terminal.wakeup_handled();
                // A notice is always followed by a `Wakeup`: none is left behind.
                let mut toasts = Vec::new();
                let mut directory_failed = false;
                let ssh_events = {
                    let mut timeline = pane::lock(&pane.terminal.timeline);
                    notices.extend(timeline.take_notices().into_iter().map(Notice::Pane));
                    if let Some(path) = timeline.line_run.take_failure() {
                        log::warn!("the block was not run again: cannot enter {path}");
                        toasts.push(ToastNotice::RerunDirectoryFailed { path });
                        directory_failed = true;
                    }
                    timeline.take_ssh_events()
                };
                let mut mode_requests = Vec::new();
                for event in ssh_events {
                    match event {
                        SshEvent::ModeRequest { id, host, from } => {
                            mode_requests.push((id, host, from));
                        }
                        SshEvent::Unsupported { host, reason } => {
                            log::warn!("no command blocks on {host}: {reason}");
                            toasts.push(ToastNotice::SshUnsupported { host, reason });
                        }
                    }
                }
                if self.first_frame.output() {
                    perf::mark("first PTY output");
                }
                // The watch runs in the directory of its block.
                if directory_failed {
                    pane.stop_watch();
                }
                pane.type_startup_line();
                pane.validate_selection();
                pane.finish_extend();
                let progress = pane.sync_progress();
                if reads_context {
                    pane.expect_context_change(Instant::now());
                }
                // Without OSC title, the title follows the shell's directory.
                let title = active && pane.title_refresh_due(Instant::now());
                if progress {
                    self.workspace.touch(id);
                }
                if visible || progress && self.workspace.progress_on_screen(id) {
                    self.window.request_redraw();
                }
                let hovered = self.hover.cell.is_some_and(|(pane, ..)| pane == id);
                if hovered {
                    self.update_hover(true);
                }
                if active || hovered {
                    self.update_pointer();
                }
                if title {
                    self.refresh_title();
                }
                for notice in toasts {
                    self.show_toast(notice);
                }
                for (connection, host, from) in mode_requests {
                    self.ssh_mode_requested(id, connection, host, from);
                }
                self.drive_watch(id);
            }
            TermEvent::MouseCursorDirty | TermEvent::CursorBlinkingChange => {
                if visible {
                    self.window.request_redraw();
                }
            }
            TermEvent::Title(title) => {
                pane.title = Some(title);
                if active {
                    self.refresh_title();
                }
                // The tab bar shows the title of every tab.
                self.window.request_redraw();
            }
            TermEvent::ResetTitle => {
                pane.title = None;
                if active {
                    self.refresh_title();
                }
                self.window.request_redraw();
            }
            TermEvent::PtyWrite(text) => pane.terminal.write(text.into_bytes()),
            TermEvent::ClipboardStore(_, text) => self.program_copies(id, text),
            TermEvent::ClipboardLoad(_, format) => {
                let text = self
                    .clipboard
                    .as_mut()
                    .and_then(|c| clipboard::text_or_log(c.get_text(), log::Level::Warn))
                    // The program waits for an answer, even an empty one.
                    .unwrap_or_default();
                pane.terminal.write(format(&text).into_bytes());
            }
            TermEvent::ColorRequest(index, format) => {
                let color = pane.terminal.term.lock().colors()[index].unwrap_or_else(|| {
                    let appearance = self
                        .appearances
                        .of_layers(&pane.rule_profiles, pane.profile.as_deref());
                    appearance.palette.by_index(index)
                });
                pane.terminal.write(format(color).into_bytes());
            }
            TermEvent::TextAreaSizeRequest(format) => {
                pane.terminal
                    .write(format(pane.layout.window_size()).into_bytes());
            }
            TermEvent::Bell => {
                if self
                    .attention
                    .take(self.notifications.rate_limit, Instant::now())
                {
                    self.window.request_user_attention(Some(
                        winit::window::UserAttentionType::Informational,
                    ));
                }
                notices.push(Notice::Bell);
            }
            TermEvent::ChildExit(status) => self.program_ended(id, Some(status), event_loop),
            TermEvent::Exit => self.program_ended(id, None, event_loop),
        }
        for notice in notices {
            if let Notice::Pane(PaneNotice::CommandFinished {
                command,
                status,
                duration,
                ..
            }) = &notice
            {
                self.tell_command(id, command, *status, *duration);
                let threshold = Duration::from_secs(self.notifications.command_threshold);
                self.tips.command_finished(*duration, threshold);
            }
            self.notify(id, notice);
        }
    }

    /// The program of the pane `id` ended, with `status` when known: the pane closes,
    /// or with `-E` shows the end message and waits for a key (see [`Hold`](pane::Hold)).
    fn program_ended(
        &mut self,
        id: PaneId,
        status: Option<std::process::ExitStatus>,
        event_loop: &ActiveEventLoop,
    ) {
        let lang = self.lang;
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        // The control mode ends with the program, whether or not tmux said so.
        if pane.tmux.take().is_some() {
            self.close_tmux_tabs(id);
        }
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        pane.stop_watch();
        pane.mark_ended();
        match pane.hold.program_ended() {
            HoldStep::Close => self.close_pane(id, event_loop),
            HoldStep::ShowExit => {
                let text = i18n::text(
                    lang,
                    &Msg::Terminal(TerminalMsg::ProgramExited(Exit::from(status))),
                );
                // The PTY loop has stopped: nothing else writes there.
                pane.show_message(&text);
                if self.workspace.is_visible(id) {
                    self.window.request_redraw();
                }
            }
            HoldStep::Nothing => {}
        }
    }
}
