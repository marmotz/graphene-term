//! The boxes of the history section under its fields: whether blocks are recorded and why
//! not, the size used and "Erase all" with its confirmation, then the lists of [`lists`].

pub(super) mod lists;

use egui::Ui;

use super::{HINT_GAP, ROW_GAP, View, error_label, group};
use crate::i18n::{self, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::SettingsModel;
use crate::state::history::writer::{Problem, State, Status};

/// What the history section asks of the recorded blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryOp {
    /// Ask the keychain again.
    Retry,
    EraseAll,
}

/// The line telling where the history stands.
fn state_line(status: &Status) -> SettingsMsg {
    match &status.state {
        State::Off => SettingsMsg::HistoryStateOff,
        State::Starting => SettingsMsg::HistoryStateStarting,
        State::Active => SettingsMsg::HistoryStateActive,
        State::Paused => SettingsMsg::HistoryStatePaused {
            count: status.waiting,
        },
        State::Unavailable(problem) => match problem {
            Problem::NoKeychain => SettingsMsg::HistoryNoKeychain,
            Problem::Locked => SettingsMsg::HistoryLocked,
            Problem::KeyMissing => SettingsMsg::HistoryKeyMissing,
            Problem::Failed(detail) => SettingsMsg::HistoryFailed {
                detail: detail.clone(),
            },
        },
    }
}

/// The button asking the keychain again, for a history which is on and does not record.
/// A history which is off is asked again by its switch.
fn retry_label(state: &State, enabled: bool) -> Option<SettingsMsg> {
    match state {
        State::Paused if enabled => Some(SettingsMsg::HistoryUnlock),
        State::Unavailable(_) if enabled => Some(SettingsMsg::HistoryRetry),
        _ => None,
    }
}

/// `bytes` in MiB, to one decimal.
fn mebibytes(bytes: u64) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0
}

impl View {
    pub(super) fn history_state(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<HistoryOp>,
    ) {
        let label = |msg: SettingsMsg| -> UiText { i18n::text(lang, &Msg::Settings(msg)) };
        let status = model.history();
        self.marks.title(ui, lang, SettingsGroup::HistoryState);
        group(ui, None, |ui| {
            if matches!(status.state, State::Unavailable(_)) {
                error_label(ui, label(state_line(status)));
            } else {
                ui.show_label(label(state_line(status)));
            }
            ui.add_space(ROW_GAP);
            let size = SettingsMsg::HistorySize {
                size: mebibytes(status.size),
            };
            ui.show_label(label(size).weak().small());
            ui.add_space(HINT_GAP);
            if self.confirm_erase {
                ui.show_label(label(SettingsMsg::HistoryEraseConfirm));
                ui.add_space(ROW_GAP);
            }
            ui.horizontal(|ui| {
                if self.confirm_erase {
                    if ui
                        .show_button(label(SettingsMsg::HistoryEraseAll))
                        .clicked()
                    {
                        ops.push(HistoryOp::EraseAll);
                        self.confirm_erase = false;
                    }
                    if ui
                        .show_button(label(SettingsMsg::HistoryEraseCancel))
                        .clicked()
                    {
                        self.confirm_erase = false;
                    }
                    return;
                }
                if let Some(retry) = retry_label(&status.state, model.history_enabled())
                    && ui.show_button(label(retry)).clicked()
                {
                    ops.push(HistoryOp::Retry);
                }
                ui.add_enabled_ui(status.size > 0, |ui| {
                    let ask = label(SettingsMsg::HistoryEraseAsk);
                    if ui.show_button(ask).clicked() {
                        self.confirm_erase = true;
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests;
