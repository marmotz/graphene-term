//! First step of a frame: the state brought up to date and the boxes laid out over the
//! window.

use crate::renderer::chrome::context_menu::MenuLayout;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::renderer::chrome::scene as chrome_scene;
use crate::renderer::chrome::tip::TipLayout;
use crate::renderer::chrome::toast::ToastLayout;
use crate::renderer::chrome::tooltip::TooltipLayout;
use crate::renderer::frame::FrameBanner;

use super::super::Session;

/// The boxes drawn over the window in this frame.
pub(super) struct Boxes {
    menu: Option<MenuLayout>,
    pub(super) tooltip: Option<TooltipLayout>,
    pub(super) key_hints: Option<KeyHintsLayout>,
    pub(super) tip: Option<TipLayout>,
    pub(super) toast: Option<ToastLayout>,
}

impl Boxes {
    /// The box of the window covering the others, drawn over them: the context menu.
    pub(super) fn overlay(&self) -> Option<chrome_scene::Overlay<'_>> {
        self.menu.as_ref().map(chrome_scene::Overlay::Menu)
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
        // A box opened since the last frame is drawn in this one.
        if self.egui_overlay_open() {
            let window = self.window.clone();
            self.ensure_egui(&window);
        }
        let menu = self.menu_layout();
        // A tooltip would stay over a box of egui: nothing updates the hover under it.
        let tooltip = if self.egui_overlay_open() {
            None
        } else {
            self.tooltip_layout()
        };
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
            menu,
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
