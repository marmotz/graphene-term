//! The triggers section: a switch per built-in trigger, then the triggers of the user,
//! each with its switch, what it does and the button deleting it.

use egui::{Align, Layout, Ui};

use super::{Edits, HINT_GAP, ROW_GAP, View, group, warn_label};
use crate::config::TriggerConfig;
use crate::config::edit::triggers::TriggerOp;
use crate::i18n::{self, Lang, Msg, SettingsGroup, SettingsMsg, TerminalMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::SettingsModel;
use crate::settings::trigger_editor::{Preview, TriggerEditor, TriggerQuery};
use crate::timeline::triggers::{HighlightMode, TriggerPreset};

/// Anchor of the guide page of the triggers file.
const GUIDE: (&str, &str) = ("triggers.md", "the-triggers-file");

/// What is pending in the section.
#[derive(Debug, Default)]
pub(super) struct TriggersUi {
    /// The [`TriggerConfig::index`] of the trigger whose deletion waits for its
    /// confirmation.
    pub(super) deleting: Option<usize>,
    /// The editor, shown in place of the lists.
    pub(super) editor: Option<TriggerEditor>,
}

impl TriggersUi {
    /// Drops what is pending: the places of the entries may have changed.
    pub(super) fn clear(&mut self) {
        self.deleting = None;
    }

    /// Drops what is pending and the editor.
    pub(super) fn close(&mut self) {
        self.clear();
        self.editor = None;
    }

    pub(super) fn escape(&mut self) -> bool {
        self.deleting.take().is_some() || self.editor.take().is_some()
    }
}

impl View {
    /// The query the trigger editor has to ask the terminal for its preview.
    pub(in crate::settings) fn take_trigger_query(&mut self) -> Option<TriggerQuery> {
        self.triggers.editor.as_mut()?.take_query()
    }

    /// Gives the trigger editor, when still open, the answer to its query.
    pub(in crate::settings) fn show_trigger_preview(&mut self, preview: Preview) {
        if let Some(editor) = self.triggers.editor.as_mut() {
            editor.show_preview(preview);
        }
    }

    /// Opens the editor on a new trigger looking for `pattern`, literal text. The
    /// section must be shown already, as showing one closes the editor.
    pub(in crate::settings) fn new_trigger(&mut self, pattern: String) {
        self.triggers.deleting = None;
        self.triggers.editor = Some(TriggerEditor::new(pattern));
        self.restore_scroll = Some(0.0);
    }

    pub(super) fn triggers_section(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        ui.add_space(4.0);
        if self
            .triggers
            .editor
            .as_ref()
            .is_some_and(|editor| editor.outdated(model.triggers()))
        {
            self.triggers.editor = None;
        }
        if self.triggers.editor.is_some() {
            self.trigger_editor(ui, lang, model, edits);
            return;
        }
        let mut opened = None;
        self.marks.title(ui, lang, SettingsGroup::BuiltInTriggers);
        group(ui, None, |ui| {
            for preset in TriggerPreset::ALL {
                let mut on = model.preset_on(preset);
                let name = self
                    .marks
                    .text(label(Msg::Settings(SettingsMsg::TriggerPreset(preset))))
                    .strong();
                ui.horizontal(|ui| {
                    if self.marks.checkbox(ui, &mut on, name).changed() {
                        edits.trigger_ops.push(if on {
                            TriggerOp::EnablePreset(preset)
                        } else {
                            TriggerOp::DisablePreset(preset)
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .show_button(label(Msg::Settings(SettingsMsg::TriggerCustomize)))
                            .clicked()
                        {
                            let triggers = model.triggers();
                            opened = Some(TriggerEditor::customize(preset, triggers, lang));
                        }
                    });
                });
                ui.indent((preset, "description"), |ui| {
                    let text = label(Msg::Settings(SettingsMsg::TriggerPresetDescription(preset)));
                    self.marks.label(ui, self.marks.text(text).weak().small());
                });
                ui.add_space(HINT_GAP);
            }
        });
        self.marks.title(ui, lang, SettingsGroup::OwnTriggers);
        group(ui, None, |ui| {
            let own = model.triggers().iter().filter(|t| t.preset.is_none());
            let mut any = false;
            for trigger in own {
                any = true;
                self.trigger_row(ui, lang, trigger, &mut edits.trigger_ops, &mut opened);
                ui.add_space(HINT_GAP);
            }
            if !any {
                ui.show_label(label(Msg::Settings(SettingsMsg::TriggersEmpty)).weak());
                ui.add_space(ROW_GAP);
            }
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::TriggerAdd)))
                .clicked()
            {
                opened = Some(TriggerEditor::new(String::new()));
            }
            ui.add_space(HINT_GAP);
            if ui
                .show_link(label(Msg::Settings(SettingsMsg::TriggersGuide)).small())
                .clicked()
            {
                edits.guide = Some(GUIDE);
            }
        });
        if opened.is_some() {
            self.triggers.deleting = None;
            self.triggers.editor = opened;
            self.restore_scroll = Some(0.0);
        }
    }

    /// A trigger of the user: its switch and name, the button deleting it at the right,
    /// what it does below.
    fn trigger_row(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        trigger: &TriggerConfig,
        ops: &mut Vec<TriggerOp>,
        opened: &mut Option<TriggerEditor>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let index = trigger.index;
        let deleting = self.triggers.deleting == Some(index);
        ui.horizontal(|ui| {
            let mut on = trigger.enabled;
            let name = self.marks.text(UiText::user(trigger.name.clone())).strong();
            if self.marks.checkbox(ui, &mut on, name).changed() {
                ops.push(TriggerOp::SetEnabled { index, enabled: on });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !deleting
                    && ui
                        .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                        .clicked()
                {
                    self.triggers.deleting = Some(index);
                }
                if !deleting
                    && ui
                        .show_button(label(Msg::Settings(SettingsMsg::TriggerEdit)))
                        .clicked()
                {
                    *opened = Some(TriggerEditor::edit(trigger));
                }
            });
        });
        ui.indent(("trigger_actions", index), |ui| {
            ui.show_label(actions(lang, trigger).weak().small());
        });
        if deleting {
            warn_label(
                ui,
                label(Msg::Settings(SettingsMsg::ConfirmDeleteTrigger {
                    name: trigger.name.clone(),
                })),
            );
            ui.horizontal(|ui| {
                if ui
                    .show_button(label(Msg::Settings(SettingsMsg::Delete)))
                    .clicked()
                {
                    ops.push(TriggerOp::Remove(index));
                    self.triggers.deleting = None;
                }
                if ui
                    .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
                    .clicked()
                {
                    self.triggers.deleting = None;
                }
            });
        }
    }
}

/// What a match of `trigger` does, in one line.
fn actions(lang: Lang, trigger: &TriggerConfig) -> UiText {
    let highlight = trigger.highlight.map(|mode| match mode {
        HighlightMode::Match => Msg::Settings(SettingsMsg::TriggerHighlightsMatch(trigger.color)),
        HighlightMode::Line => Msg::Settings(SettingsMsg::TriggerHighlightsLine(trigger.color)),
    });
    let parts: Vec<String> = highlight
        .into_iter()
        .chain(
            trigger
                .notify
                .then_some(Msg::Settings(SettingsMsg::TriggerNotifies)),
        )
        .chain(
            trigger
                .bookmark
                .then_some(Msg::Settings(SettingsMsg::TriggerBookmarks)),
        )
        .map(|msg| i18n::text(lang, &msg).into_string())
        .collect();
    if parts.is_empty() {
        return i18n::text(lang, &Msg::Settings(SettingsMsg::TriggerDoesNothing));
    }
    UiText::user(parts.join(" \u{b7} "))
}
