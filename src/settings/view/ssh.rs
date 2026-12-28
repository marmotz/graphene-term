//! The host exceptions of the SSH section: `[ssh.hosts]`, one row per host with its
//! mode, then the row adding one.

use egui::{ComboBox, Grid, TextEdit, Ui};

use super::{FIELD_WIDTH, HINT_GAP, ROW_GAP, View, group, square_button};
use crate::config::SshMode;
use crate::i18n::{self, ChoiceMsg, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, SettingsModel};

/// Mark of the button removing an exception.
const REMOVE: &str = "\u{00d7}";
/// Space between the columns of the exceptions, in points.
const COLUMN_GAP: f32 = 16.0;

/// The exception being added.
#[derive(Debug, Default)]
pub(super) struct NewHost {
    host: String,
    mode: SshMode,
}

impl View {
    pub(super) fn ssh_hosts(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        self.marks.title(ui, lang, SettingsGroup::Hosts);
        group(ui, None, |ui| {
            let hint = self
                .marks
                .text(label(Msg::Settings(SettingsMsg::SshHostsHint)));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(ROW_GAP);
            if model.ssh_hosts().next().is_none() {
                ui.show_label(label(Msg::Settings(SettingsMsg::SshHostsEmpty)).weak());
                ui.add_space(ROW_GAP);
            }
            Grid::new("settings_ssh_hosts")
                .num_columns(3)
                .spacing([COLUMN_GAP, ROW_GAP])
                .show(ui, |ui| {
                    for (host, mode) in model.ssh_hosts() {
                        ui.scope(|ui| {
                            // As wide as the field below, so that the lists line up.
                            ui.set_min_width(FIELD_WIDTH);
                            ui.show_label(UiText::user(host.to_owned()));
                        });
                        if let Some(picked) = mode_list(ui, lang, ("ssh_host", host), mode) {
                            changes.extend(model.set_ssh_host(host, picked));
                        }
                        if square_button(ui, REMOVE)
                            .on_hover_text(label(Msg::Settings(SettingsMsg::SshHostRemove)))
                            .clicked()
                        {
                            changes.push(model.remove_ssh_host(host));
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(HINT_GAP);
            let new = self
                .marks
                .text(label(Msg::Settings(SettingsMsg::SshHostNew)));
            self.marks.label(ui, new);
            // Outside the grid, whose first column would squeeze the field.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                let response = ui.add(
                    TextEdit::singleline(&mut self.new_host.host)
                        .hint_text(label(Msg::Settings(SettingsMsg::SshHostPlaceholder)))
                        .desired_width(FIELD_WIDTH),
                );
                let entered =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let mode = self.new_host.mode;
                if let Some(picked) = mode_list(ui, lang, "ssh_new_host", mode) {
                    self.new_host.mode = picked;
                }
                let host = model.new_ssh_host(&self.new_host.host);
                let clicked = ui
                    .add_enabled_ui(host.is_some(), |ui| {
                        ui.show_button(label(Msg::Settings(SettingsMsg::SshHostAdd)))
                            .clicked()
                    })
                    .inner;
                if let Some(host) = host
                    && (clicked || entered)
                {
                    changes.extend(model.set_ssh_host(host, self.new_host.mode));
                    self.new_host = NewHost::default();
                }
            });
        });
    }
}

/// A combo box of the modes; returns the one picked when it changed.
fn mode_list(
    ui: &mut Ui,
    lang: Lang,
    id: impl egui::AsIdSalt,
    current: SshMode,
) -> Option<SshMode> {
    let label = |mode: SshMode| {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::Choice(ChoiceMsg::SshMode(mode))),
        )
    };
    let mut picked = current;
    ComboBox::from_id_salt(id)
        .width(FIELD_WIDTH)
        .selected_text(label(current))
        .show_ui(ui, |ui| {
            for (_, mode) in SshMode::VALUES {
                if ui.show_selectable(mode == picked, label(mode)).clicked() {
                    picked = mode;
                }
            }
        });
    (picked != current).then_some(picked)
}
