//! Banners of a session, at the top of its window: which show, where and what a click on
//! one does.

use winit::event_loop::ActiveEventLoop;

use crate::config::NotPrivateDir;
use crate::platform::opener;
use crate::renderer::UiFont;
use crate::renderer::banner::{
    Banner, BannerHit, BannerLayout, ConfigAction, RestartBanner, Shown, UpdateBanner, UpdateEffect,
};
use crate::settings::OpenRequest;
use crate::update::Release;

use super::Session;

#[cfg(test)]
mod tests;

/// What the banners of a window show.
#[derive(Default)]
pub(super) struct Banners {
    /// Configuration error banner; `None` once dismissed or without error.
    pub(super) config: Option<Banner>,
    /// Whether the banner saying that the programs stop with the window shows: the
    /// panes run in this process, and the user did not close it.
    pub(super) local: bool,
    /// Runtime folder whose refusal made the panes run in this process, named by that
    /// banner.
    pub(super) runtime_refusal: Option<NotPrivateDir>,
    /// Banner of a newer version installed while this process runs.
    pub(super) restart: RestartBanner,
    /// Update banner: the newer release reported by the check thread.
    pub(super) update: UpdateBanner,
    /// Tag the user just chose to ignore, forwarded to the update check thread.
    pub(super) ignored_tag: Option<String>,
}

/// What a click on a banner asks of the session, beyond the banners.
#[derive(Debug, PartialEq, Eq)]
enum PressEffect {
    OpenSettings,
    Restart,
    /// Open this URL.
    Open(String),
}

impl Banners {
    /// Applies a click at `hit` on the banner `shown`.
    fn press(&mut self, shown: Shown, hit: BannerHit) -> Option<PressEffect> {
        match (shown, hit) {
            (Shown::Config(banner), hit) => match banner.config_press(hit)? {
                ConfigAction::View => {
                    self.config = None;
                    return Some(PressEffect::OpenSettings);
                }
                ConfigAction::Close => self.config = None,
            },
            (Shown::Local(_), BannerHit::Action(_)) => self.local = false,
            (Shown::Restart(_), BannerHit::Action(index)) => {
                return self.restart.press(index).then_some(PressEffect::Restart);
            }
            (Shown::Update(_), BannerHit::Action(index)) => match self.update.press(index)? {
                UpdateEffect::Open(url) => return Some(PressEffect::Open(url)),
                UpdateEffect::Ignore(tag) => self.ignored_tag = Some(tag),
            },
            (Shown::Local(_) | Shown::Restart(_) | Shown::Update(_), BannerHit::Body) => {}
        }
        None
    }
}

impl Session {
    /// Shows the update banner for the release the check thread reported, or hides it.
    pub(super) fn show_update(&mut self, release: Option<Release>) {
        self.banners.update.set(release);
        // The banner may show or hide: the panes make room for it.
        self.relayout();
    }

    /// Banners shown at the top of the window, top to bottom: the configuration errors,
    /// the programs that stop with the window, the newer version installed, then the update
    /// notice.
    pub(super) fn shown_banners(&self) -> Vec<Shown> {
        let banners = &self.banners;
        Shown::all(
            banners.config.as_ref(),
            banners.local,
            banners.runtime_refusal.as_ref(),
            &banners.restart,
            &banners.update,
            self.lang,
        )
    }

    /// Places `shown` in pixels, stacked from the top of the window.
    pub(super) fn banner_layouts(&mut self, shown: &[Shown]) -> Vec<BannerLayout> {
        let width = self.window.inner_size().width as f32;
        let banners: Vec<_> = shown.iter().map(|shown| shown.banner().clone()).collect();
        let cell = self.renderer.cell_size();
        let renderer = &mut self.renderer;
        BannerLayout::stack(&banners, cell, width, |text| {
            renderer.ui_text_width(UiFont::Chrome, text)
        })
    }

    /// Handles a left press on a banner, before any selection. Returns whether a banner
    /// took it.
    pub(super) fn banner_press(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let shown = self.shown_banners();
        let layouts = self.banner_layouts(&shown);
        let (x, y) = self.mouse_pixel();
        let Some((shown, hit)) = shown
            .into_iter()
            .zip(layouts)
            .find_map(|(shown, layout)| layout.hit(x, y).map(|hit| (shown, hit)))
        else {
            return false;
        };
        match self.banners.press(shown, hit) {
            Some(PressEffect::OpenSettings) => {
                self.settings_requested = Some(OpenRequest::default());
            }
            Some(PressEffect::Restart) => self.restart(event_loop),
            Some(PressEffect::Open(url)) => opener::open(&url),
            None => {}
        }
        // The banner may be gone: the panes take its strip back.
        self.relayout();
        true
    }
}
