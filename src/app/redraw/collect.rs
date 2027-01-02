//! First step of a frame: the state brought up to date and the boxes laid out over the
//! window.

use crate::renderer::banner::PaintedBanner;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::renderer::chrome::shown_keys::ShownKeysLayout;
use crate::renderer::chrome::tip::TipLayout;
use crate::renderer::chrome::toast::ToastLayout;
use crate::renderer::chrome::tooltip::TooltipLayout;

use super::super::Session;

/// The boxes drawn over the window in this frame.
pub(super) struct Boxes {
    pub(super) banners: Vec<PaintedBanner>,
    pub(super) tooltip: Option<TooltipLayout>,
    pub(super) key_hints: Option<KeyHintsLayout>,
    pub(super) tip: Option<TipLayout>,
    pub(super) toasts: Vec<ToastLayout>,
    /// The keys of the presentation mode, over everything.
    pub(super) shown_keys: Option<ShownKeysLayout>,
}

impl Session {
    /// Brings the state up to date, then lays out the boxes over the window.
    pub(super) fn collect_boxes(&mut self) -> Boxes {
        self.follow_comparison();
        self.release_egui_views();
        self.sync_hints();
        self.sync_copy_mode();
        self.sync_menu_theme();
        // A request that waited behind another overlay.
        self.open_ssh_dialog();
        // A tooltip would stay over a box of egui: nothing updates the hover under it.
        let tooltip = if self.egui_overlay_open() {
            None
        } else {
            self.tooltip_layout()
        };
        let key_hints = self.key_hints_layout();
        // The bubble steps aside for a box over the window and the hints of the keys.
        let tip = if self.overlay.is_none() && key_hints.is_none() && !self.comparing() {
            self.tip_layout()
        } else {
            None
        };
        let shown_keys = self.shown_keys_layout();
        let toasts = self.toast_layouts(tip.as_ref(), key_hints.as_ref(), shown_keys.as_ref());
        let banners = self.painted_banners();
        Boxes {
            banners,
            tooltip,
            key_hints,
            tip,
            toasts,
            shown_keys,
        }
    }

    /// The banners shown, laid out, with their colors.
    fn painted_banners(&mut self) -> Vec<PaintedBanner> {
        let shown = self.shown_banners();
        let layouts = self.banner_layouts(&shown);
        shown
            .iter()
            .zip(layouts)
            .map(|(shown, layout)| {
                let (background, text) = shown.banner().tone.colors(&self.palette.ui);
                PaintedBanner {
                    layout,
                    background,
                    text,
                }
            })
            .collect()
    }
}
