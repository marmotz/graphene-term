//! The theme imported in the theme editor and not saved yet: it is only held here, so
//! dropping it leaves no file behind.

use std::path::Path;

use super::{SettingsModel, ThemeOp};
use crate::theme::edit::{self, CreateError};
use crate::theme::import::{self, ImportError, Imported, Warning};
use crate::theme::palette::Palette;
use crate::theme::{self, NameError};

/// An imported theme being previewed and adjusted.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeDraft {
    /// The name the file gave, before the user changes it.
    pub name: String,
    pub palette: Palette,
    /// What the file held that was left out.
    pub warnings: Vec<Warning>,
}

impl SettingsModel {
    /// Reads the theme file `path` and shows it in the theme editor, writing nothing.
    /// Returns the name it gives the theme.
    pub fn import_theme(&mut self, path: &Path) -> Result<String, ImportError> {
        let Imported {
            name,
            palette,
            warnings,
        } = import::import(path)?;
        self.draft = Some(ThemeDraft {
            name: name.clone(),
            palette,
            warnings,
        });
        Ok(name)
    }

    /// The imported theme not saved yet.
    pub fn draft(&self) -> Option<&ThemeDraft> {
        self.draft.as_ref()
    }

    /// Drops the imported theme.
    pub fn cancel_draft(&mut self) {
        self.draft = None;
    }

    /// While a theme is imported, applies to it the color changes of `ops` and takes
    /// them out of the list, so that no theme file gets them.
    pub fn take_draft_colors<C>(&mut self, ops: &mut Vec<(C, ThemeOp)>) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        ops.retain(|(_, op)| match op {
            ThemeOp::SetColor(key, color) => {
                key.set(&mut draft.palette, *color);
                false
            }
            _ => true,
        });
    }

    /// Writes the imported theme as the user theme `name`, without activating it, and
    /// shows it in the theme editor. A refused or failed write keeps the draft. Without
    /// a draft, does nothing.
    pub fn save_draft(&mut self, name: &str, replace: bool) -> Result<(), CreateError> {
        let Some(draft) = &self.draft else {
            return Ok(());
        };
        // Without a config directory there is nowhere to write.
        let Some(dir) = self.dir.clone() else {
            return Err(CreateError::Name(NameError::Invalid));
        };
        edit::create(&dir, name, &draft.palette, replace)?;
        self.draft = None;
        self.set_theme_choices(theme::available(Some(&dir), &self.config.theme.unlocked));
        self.edit_theme(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
