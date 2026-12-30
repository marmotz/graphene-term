//! The fields of the settings drawn without a window, for the tests of the views which
//! show some of them.

use std::path::PathBuf;

use super::assistant::AssistantOp;
use super::model::{LoadErrors, SettingsModel};
use super::view::{Edits, View};
use crate::config::Config;
use crate::i18n::{Lang, SettingsField, SettingsSection};
use crate::theme::appearance::Appearance;

/// What [`super::SettingsWindow`] shows of its fields, on a configuration in memory.
pub(crate) struct Fields {
    view: View,
    model: SettingsModel,
    /// What the last frame asked to write.
    pub shown: Edits,
}

impl Fields {
    /// The fields of the configuration `text`, in the dark appearance.
    pub(crate) fn new(text: &str) -> Self {
        let file = PathBuf::from("/tmp/config.toml");
        let (config, errors) = Config::parse(text, &Config::default(), &file);
        let errors = LoadErrors {
            config: errors,
            ..LoadErrors::default()
        };
        Fields {
            view: View::default(),
            model: SettingsModel::new(&config, &errors, None, Appearance::DARK),
            shown: Edits::default(),
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        section: SettingsSection,
        fields: &[SettingsField],
    ) {
        let edits = self
            .view
            .show_fields(ui, Lang::EnUs, &self.model, section, fields);
        self.keep(edits);
    }

    pub(crate) fn show_providers(&mut self, ui: &mut egui::Ui) {
        let edits = self
            .view
            .show_providers(ui, Lang::EnUs, &self.model, |_| {});
        self.keep(edits);
    }

    /// The names of the providers the last frame asked to save.
    pub(crate) fn saved_providers(&self) -> Vec<&str> {
        let ops = self.shown.assistant_ops.iter();
        ops.filter_map(|op| match op {
            AssistantOp::Save { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect()
    }

    /// A frame runs several passes: what one of them asked must not be lost.
    fn keep(&mut self, edits: Edits) {
        if !edits.is_empty() {
            self.shown = edits;
        }
    }
}
