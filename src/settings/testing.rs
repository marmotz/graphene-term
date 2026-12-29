//! The fields of the settings drawn without a window, for the tests of the views which
//! show some of them.

use std::path::PathBuf;

use super::model::{LoadErrors, SettingsModel};
use super::view::{Edits, View};
use crate::config::Config;
use crate::i18n::{Lang, SettingsField, SettingsSection};
use crate::theme::appearance::Appearance;

/// What [`super::SettingsTab`] shows of its fields, on a configuration in memory.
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
            model: SettingsModel::new(&config, &errors, None, Appearance::Dark),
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
        // A frame runs several passes: what one of them asked must not be lost.
        if !edits.is_empty() {
            self.shown = edits;
        }
    }
}
