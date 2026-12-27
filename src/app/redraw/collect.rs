//! First step of a frame: the state brought up to date and the boxes laid out over the
//! window.

use crate::easter_eggs::art::ArtLayout;
use crate::renderer::chrome::command_palette::PaletteLayout;
use crate::renderer::chrome::context_menu::MenuLayout;
use crate::renderer::chrome::dialog::DialogLayout;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::renderer::chrome::name_box::NameBoxLayout;
use crate::renderer::chrome::scene as chrome_scene;
use crate::renderer::chrome::snippet_popup::{PopupColors, SnippetPopupLayout};
use crate::renderer::chrome::tip::TipLayout;
use crate::renderer::chrome::toast::ToastLayout;
use crate::renderer::chrome::tooltip::TooltipLayout;
use crate::renderer::frame::FrameBanner;

use super::super::Session;

/// The boxes drawn over the window in this frame.
pub(super) struct Boxes {
    dialog: Option<DialogLayout>,
    palette: Option<PaletteLayout>,
    rename: Option<NameBoxLayout>,
    popup: Option<SnippetPopupLayout>,
    menu: Option<MenuLayout>,
    art: Option<ArtLayout>,
    pub(super) tooltip: Option<TooltipLayout>,
    pub(super) key_hints: Option<KeyHintsLayout>,
    pub(super) tip: Option<TipLayout>,
    pub(super) toast: Option<ToastLayout>,
}

impl Boxes {
    /// The box covering the window: there is only one at a time, the first of these.
    pub(super) fn overlay(&self, popup_colors: PopupColors) -> Option<chrome_scene::Overlay<'_>> {
        use chrome_scene::Overlay;
        match (
            &self.dialog,
            &self.palette,
            &self.rename,
            &self.popup,
            &self.menu,
            &self.art,
        ) {
            (Some(dialog), ..) => Some(Overlay::Dialog(dialog)),
            (_, Some(palette), ..) => Some(Overlay::Palette(palette)),
            (_, _, Some(rename), ..) => Some(Overlay::Name(rename)),
            (_, _, _, Some(popup), ..) => Some(Overlay::SnippetPopup(popup, popup_colors)),
            (_, _, _, _, Some(menu), _) => Some(Overlay::Menu(menu)),
            (.., Some(art)) => Some(Overlay::Art(art)),
            _ => None,
        }
    }
}

impl Session {
    /// Brings the state up to date, then lays out the boxes over the window.
    pub(super) fn collect_boxes(&mut self) -> Boxes {
        self.drop_unused_egui();
        self.sync_hints();
        self.sync_menu_theme();
        // A request that waited behind another overlay.
        self.open_ssh_dialog();
        let dialog = self.dialog_layout();
        let palette = self.palette_layout();
        let rename = self.name_box_layout();
        let popup = self.snippet_popup_layout();
        let menu = self.menu_layout();
        let art = self.art_layout();
        let tooltip = self.tooltip_layout();
        let key_hints = self.key_hints_layout();
        // The bubble steps aside for a box over the window, the settings tab and the hints
        // of the keys.
        let tip = if self.overlay.is_none() && !self.settings_shown() && key_hints.is_none() {
            self.tip_layout()
        } else {
            None
        };
        let toast = self.toast_layout(tip.as_ref(), key_hints.as_ref());
        Boxes {
            dialog,
            palette,
            rename,
            popup,
            menu,
            art,
            tooltip,
            key_hints,
            tip,
            toast,
        }
    }

    /// The banners shown, laid out, with their colors.
    pub(super) fn frame_banners(&mut self) -> Vec<FrameBanner> {
        let shown = self.shown_banners();
        shown
            .iter()
            .zip(self.banner_layouts(&shown))
            .map(|(shown, layout)| {
                let (background, text) = shown.banner().tone.colors(&self.palette.ui);
                FrameBanner {
                    layout,
                    background,
                    text,
                }
            })
            .collect()
    }
}
