//! One-line banner at the top of the window, in a strip of its own: the tab bar and the
//! panes are laid out below it (see [`below_banner`]).
//!
//! The banner content is plain data; [`BannerLayout`] places it in pixels so both the
//! renderer and the mouse handling use the same geometry.

use semver::Version;

use crate::config::{ConfigError, NotPrivateDir};
use crate::i18n::{self, Lang, Msg, UiText};
use crate::renderer;
use crate::terminal::layout::{CellSize, Rect};
use crate::update::{self, Release};

/// Label of the action closing a banner.
const CLOSE_SYMBOL: &str = "×";

/// Content of the banner: a message followed by clickable actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub text: UiText,
    /// Labels of the click targets, drawn after the text, left to right.
    pub actions: Vec<UiText>,
}

impl Banner {
    /// Banner reporting configuration errors in `lang`: the first one, plus the count
    /// of the others when there are several. `None` when there is no error.
    pub fn config_errors(errors: &[ConfigError], lang: Lang) -> Option<Self> {
        let first = errors.first()?.text(lang);
        let text = match errors.len() - 1 {
            0 => first,
            more => i18n::text(
                lang,
                &Msg::MoreConfigErrors {
                    first: first.into(),
                    more,
                },
            ),
        };
        Some(Self {
            text,
            actions: Vec::new(),
        })
    }
}

impl Banner {
    /// Banner announcing `release`, with its actions in [`UpdateAction`] order.
    pub fn update(release: &Release, lang: Lang) -> Self {
        Self {
            text: i18n::text(lang, &Msg::UpdateAvailable(release.tag.clone())),
            actions: UpdateAction::ALL
                .iter()
                .map(|action| match action {
                    UpdateAction::Open => i18n::text(lang, &Msg::OpenRelease),
                    UpdateAction::Ignore => i18n::text(lang, &Msg::IgnoreVersion),
                    UpdateAction::Close => UiText::symbol(CLOSE_SYMBOL),
                })
                .collect(),
        }
    }
}

impl Banner {
    /// Banner of a window whose programs run in it rather than in the multiplexing
    /// server, which could not be reached: they stop when it closes. Names the runtime
    /// folder when its `refusal` is the cause. Its only action closes it.
    pub fn local_programs(lang: Lang, refusal: Option<&NotPrivateDir>) -> Self {
        let msg = match refusal {
            None => Msg::LocalPrograms,
            Some(NotPrivateDir { dir, reason }) => Msg::LocalProgramsRefused {
                dir: dir.display().to_string(),
                reason: *reason,
            },
        };
        Self {
            text: i18n::text(lang, &msg),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
        }
    }
}

impl Banner {
    /// Banner telling that the newer `version` is installed, with its actions in
    /// [`RestartAction`] order.
    pub fn restart(version: &Version, lang: Lang) -> Self {
        Self {
            text: i18n::text(lang, &Msg::VersionInstalled(version.to_string())),
            actions: RestartAction::ALL
                .iter()
                .map(|action| match action {
                    RestartAction::Restart => i18n::text(lang, &Msg::Restart),
                    RestartAction::Close => UiText::symbol(CLOSE_SYMBOL),
                })
                .collect(),
        }
    }
}

impl Banner {
    /// Banner telling that `host` has no command blocks, for the `reason` sent by the
    /// bootstrap script (`shell <name>`, `base64`, `write` or `package`). Its only
    /// action closes it.
    pub fn ssh_unsupported(host: &str, reason: &str, lang: Lang) -> Self {
        let (reason, detail) = reason.split_once(' ').unwrap_or((reason, ""));
        Self {
            text: i18n::text(
                lang,
                &Msg::SshUnsupported {
                    host: host.to_owned(),
                    reason: reason.to_owned(),
                    detail: detail.to_owned(),
                },
            ),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
        }
    }
}

impl Banner {
    /// Banner telling that the control mode of tmux `version` (`None` when it is
    /// unreadable) is not supported. Its only action closes it.
    pub fn tmux_too_old(version: Option<&str>, lang: Lang) -> Self {
        Self {
            text: i18n::text(lang, &Msg::TmuxTooOld(version.map(str::to_owned))),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
        }
    }
}

/// A host reached by `ssh` without command blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshUnsupported {
    /// `user@host`.
    pub host: String,
    /// The reason code of the signal.
    pub reason: String,
}

/// The banners shown, stacked from the top of the window in this order: the configuration
/// error banner, the one of a host without command blocks, the one of a tmux too old, the
/// one of the programs that stop with the window, the one of a newer version installed, then the update banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Config(Banner),
    Ssh(Banner),
    Tmux(Banner),
    Local(Banner),
    Restart(Banner),
    Update(Banner),
}

impl Shown {
    /// The banners to show, top to bottom. `local` says that the programs of the window
    /// stop with it and the user did not close that banner, `refusal` that it is because
    /// the runtime folder is refused. A release already installed is not announced again
    /// by the update banner.
    #[expect(clippy::too_many_arguments, reason = "what each kind of banner needs")]
    pub fn all(
        config: Option<&Banner>,
        ssh: Option<&SshUnsupported>,
        tmux: Option<&Option<String>>,
        local: bool,
        refusal: Option<&NotPrivateDir>,
        restart: &RestartBanner,
        update: &UpdateBanner,
        lang: Lang,
    ) -> Vec<Self> {
        let mut shown = Vec::with_capacity(6);
        if let Some(banner) = config {
            shown.push(Shown::Config(banner.clone()));
        }
        if let Some(SshUnsupported { host, reason }) = ssh {
            shown.push(Shown::Ssh(Banner::ssh_unsupported(host, reason, lang)));
        }
        if let Some(version) = tmux {
            shown.push(Shown::Tmux(Banner::tmux_too_old(version.as_deref(), lang)));
        }
        if local {
            shown.push(Shown::Local(Banner::local_programs(lang, refusal)));
        }
        if let Some(version) = restart.visible() {
            shown.push(Shown::Restart(Banner::restart(version, lang)));
        }
        if let Some(release) = update.visible().filter(|release| !restart.covers(release)) {
            shown.push(Shown::Update(Banner::update(release, lang)));
        }
        shown
    }

    pub fn banner(&self) -> &Banner {
        match self {
            Shown::Config(banner)
            | Shown::Ssh(banner)
            | Shown::Tmux(banner)
            | Shown::Local(banner)
            | Shown::Restart(banner)
            | Shown::Update(banner) => banner,
        }
    }
}

/// Click targets of the banner of a newer version installed, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartAction {
    /// Restarts Graphene on the installed version.
    Restart,
    /// Hides the banner until an even newer version is installed.
    Close,
}

impl RestartAction {
    pub const ALL: [RestartAction; 2] = [RestartAction::Restart, RestartAction::Close];
}

/// Visibility of the banner of a newer version installed while this process runs.
#[derive(Debug, Clone, Default)]
pub struct RestartBanner {
    /// The installed version, when it is newer than this process.
    installed: Option<Version>,
    /// Version closed with ×: only a newer one shows the banner again.
    closed: Option<Version>,
}

impl RestartBanner {
    /// The version now installed, `None` when it is not newer than this process.
    pub fn set(&mut self, installed: Option<Version>) {
        self.installed = installed;
    }

    /// The version to show, if any.
    pub fn visible(&self) -> Option<&Version> {
        self.installed
            .as_ref()
            .filter(|version| self.closed.as_ref().is_none_or(|closed| *version > closed))
    }

    /// Whether the installed version is `release` or a newer one.
    fn covers(&self, release: &Release) -> bool {
        self.installed
            .as_ref()
            .zip(update::parse_tag(&release.tag))
            .is_some_and(|(installed, release)| *installed >= release)
    }

    /// Runs the action at `index` of [`RestartAction::ALL`]. Returns whether the caller
    /// restarts Graphene: the banner then stays, the user may still cancel.
    pub fn press(&mut self, index: usize) -> bool {
        match RestartAction::ALL.get(index) {
            Some(RestartAction::Restart) => self.visible().is_some(),
            Some(RestartAction::Close) => {
                self.closed = self.visible().cloned().or(self.closed.take());
                false
            }
            None => false,
        }
    }
}

/// Click targets of the update banner, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    /// Opens the release page; the banner stays.
    Open,
    /// Ignores this version for good.
    Ignore,
    /// Hides the banner until the next launch.
    Close,
}

impl UpdateAction {
    pub const ALL: [UpdateAction; 3] = [
        UpdateAction::Open,
        UpdateAction::Ignore,
        UpdateAction::Close,
    ];
}

/// Side effect of an update banner action, run by the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateEffect {
    /// Open this URL.
    Open(String),
    /// Record this tag as ignored.
    Ignore(String),
}

/// Visibility of the update banner: the release reported by the check thread, minus what
/// the user closed during this session.
#[derive(Debug, Clone, Default)]
pub struct UpdateBanner {
    release: Option<Release>,
    /// Version closed with ×: only a newer release shows the banner again.
    closed: Option<Version>,
}

impl UpdateBanner {
    /// New release from the check thread, `None` when nothing is to be shown.
    pub fn set(&mut self, release: Option<Release>) {
        self.release = release;
    }

    /// The release to show, if any.
    pub fn visible(&self) -> Option<&Release> {
        let release = self.release.as_ref()?;
        match &self.closed {
            None => Some(release),
            Some(closed) => update::parse_tag(&release.tag)
                .is_some_and(|version| version > *closed)
                .then_some(release),
        }
    }

    /// Runs the action at `index` of [`UpdateAction::ALL`]. Returns the side effect left
    /// to the caller.
    pub fn press(&mut self, index: usize) -> Option<UpdateEffect> {
        let release = self.visible()?.clone();
        match UpdateAction::ALL.get(index)? {
            UpdateAction::Open => Some(UpdateEffect::Open(release.url)),
            UpdateAction::Ignore => {
                self.release = None;
                Some(UpdateEffect::Ignore(release.tag))
            }
            UpdateAction::Close => {
                self.closed = update::parse_tag(&release.tag);
                // A tag that is not a version cannot be compared: hide it for the session.
                if self.closed.is_none() {
                    self.release = None;
                }
                None
            }
        }
    }
}

/// Axis-aligned rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl PixelRect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// A piece of banner text and the pixel position of its top-left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedText {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// What a click on the banner hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerHit {
    /// The action at this index in [`Banner::actions`].
    Action(usize),
    /// The banner outside any action.
    Body,
}

/// Pixel geometry of a [`Banner`].
#[derive(Debug, Clone, PartialEq)]
pub struct BannerLayout {
    /// Background, spanning the window width.
    pub rect: PixelRect,
    /// Message then action labels.
    pub texts: Vec<PlacedText>,
    /// Click target of each action, in [`Banner::actions`] order.
    pub actions: Vec<PixelRect>,
    /// Width of a character of the texts: the width of the cell it was laid out with.
    pub advance: f32,
}

impl BannerLayout {
    /// Places `banner` at the top of a window `width` pixels wide. The text uses the grid
    /// font, so a character is one cell wide. A message too long for the window is cut, so
    /// that the actions stay in it.
    pub fn new(banner: &Banner, cell: CellSize, width: f32) -> Self {
        let margin = Self::margin(cell);
        let height = Self::height(cell);
        let gap = 2.0 * cell.width;
        let text_width = |text: &str| text.chars().count() as f32 * cell.width;

        let mut x = 2.0 * cell.width;
        let actions_width: f32 = banner
            .actions
            .iter()
            .map(|label| gap + text_width(label))
            .sum();
        // Half a gap on the right: the target of the last action ends with the window.
        let max_width = width - x - actions_width - gap / 2.0;
        let message = renderer::truncate(&banner.text, max_width, text_width);
        x += text_width(&message);
        let mut texts = vec![PlacedText {
            x: 2.0 * cell.width,
            y: margin,
            text: message,
        }];
        let mut actions = Vec::with_capacity(banner.actions.len());
        for label in &banner.actions {
            x += gap;
            texts.push(PlacedText {
                x,
                y: margin,
                text: label.to_string(),
            });
            // The target extends half a gap around the label, over the full banner height.
            actions.push(PixelRect {
                x: x - gap / 2.0,
                y: 0.0,
                width: text_width(label) + gap,
                height,
            });
            x += text_width(label);
        }

        Self {
            rect: PixelRect {
                x: 0.0,
                y: 0.0,
                width,
                height,
            },
            texts,
            actions,
            advance: cell.width,
        }
    }

    /// Space above and below the banner text.
    fn margin(cell: CellSize) -> f32 {
        (cell.height / 4.0).round()
    }

    /// Height of a banner drawn with `cell`, whatever its text.
    pub fn height(cell: CellSize) -> f32 {
        cell.height + 2.0 * Self::margin(cell)
    }

    /// This layout moved down by `dy` pixels: the banner below the ones above it.
    #[must_use]
    pub fn shifted(mut self, dy: f32) -> Self {
        self.rect.y += dy;
        for text in &mut self.texts {
            text.y += dy;
        }
        for action in &mut self.actions {
            action.y += dy;
        }
        self
    }

    /// The `banners` stacked from the top of a window `width` pixels wide, in order.
    pub fn stack(banners: &[Banner], cell: CellSize, width: f32) -> Vec<Self> {
        banners
            .iter()
            .enumerate()
            .map(|(index, banner)| {
                Self::new(banner, cell, width).shifted(index as f32 * Self::height(cell))
            })
            .collect()
    }

    /// Height of `count` banners stacked, drawn with `cell`.
    pub fn stack_height(count: usize, cell: CellSize) -> f32 {
        count as f32 * Self::height(cell)
    }

    /// What the pixel (`x`, `y`) hits, `None` outside the banner.
    pub fn hit(&self, x: f32, y: f32) -> Option<BannerHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        Some(
            self.actions
                .iter()
                .position(|target| target.contains(x, y))
                .map_or(BannerHit::Body, BannerHit::Action),
        )
    }
}

/// `window` without the strip of `banner_height` pixels the banner takes at its top.
pub fn below_banner(window: Rect, banner_height: f32) -> Rect {
    let height = banner_height.clamp(0.0, window.height);
    Rect {
        y: window.y + height,
        height: window.height - height,
        ..window
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::config::NotPrivateReason;

    /// An unknown key `path` at `line` of `config.toml`.
    fn error(line: usize, path: &str) -> ConfigError {
        ConfigError {
            file: PathBuf::from("/home/me/.config/graphene/config.toml"),
            line: Some(line),
            key: None,
            kind: crate::config::ConfigErrorKind::UnknownKey,
            detail: Box::new(crate::i18n::ConfigMsg::UnknownKey(path.to_owned())),
        }
    }

    const CELL: CellSize = CellSize {
        width: 10.0,
        height: 20.0,
    };

    #[test]
    fn no_error_gives_no_banner() {
        assert_eq!(Banner::config_errors(&[], Lang::EnUs), None);
    }

    #[test]
    fn one_error_is_shown_as_is() {
        let banner = Banner::config_errors(&[error(12, "font.sise")], Lang::EnUs).unwrap();
        assert_eq!(banner.text, "config.toml:12: unknown key `font.sise`");
        assert!(banner.actions.is_empty());
        let banner = Banner::config_errors(&[error(12, "font.sise")], Lang::Fr).unwrap();
        assert_eq!(banner.text, "config.toml:12: clé inconnue `font.sise`");
    }

    #[test]
    fn several_errors_show_the_first_and_a_count() {
        let errors = [error(2, "a"), error(5, "b"), error(9, "c")];
        let banner = Banner::config_errors(&errors, Lang::EnUs).unwrap();
        assert_eq!(banner.text, "config.toml:2: unknown key `a` (+2 more)");
        let banner = Banner::config_errors(&errors, Lang::Fr).unwrap();
        assert_eq!(banner.text, "config.toml:2: clé inconnue `a` (+2 autres)");
        let banner = Banner::config_errors(&errors[..2], Lang::Fr).unwrap();
        assert_eq!(banner.text, "config.toml:2: clé inconnue `a` (+1 autre)");
    }

    fn release(tag: &str) -> Release {
        Release {
            tag: tag.to_owned(),
            url: format!("https://github.com/marmotz/graphene-term/releases/tag/{tag}"),
        }
    }

    #[test]
    fn update_banner_text_and_actions() {
        let banner = Banner::update(&release("v0.2.0"), Lang::EnUs);
        assert_eq!(banner.text, "Graphene v0.2.0 is available");
        assert_eq!(
            banner.actions,
            vec!["Open release", "Ignore this version", "×"]
        );
        let banner = Banner::update(&release("v0.2.0"), Lang::Fr);
        assert_eq!(banner.text, "Graphene v0.2.0 est disponible");
        assert_eq!(banner.actions[1], "Ignorer cette version");
    }

    #[test]
    fn update_banner_shows_the_reported_release() {
        let mut banner = UpdateBanner::default();
        assert_eq!(banner.visible(), None);
        banner.set(Some(release("v0.2.0")));
        assert_eq!(banner.visible(), Some(&release("v0.2.0")));
        banner.set(None);
        assert_eq!(banner.visible(), None);
    }

    #[test]
    fn the_banners_stack_in_priority_order() {
        let config = Banner::config_errors(&[error(2, "a")], Lang::EnUs).unwrap();
        let mut update = UpdateBanner::default();
        update.set(Some(release("v0.7.0")));
        let restart = installed("0.6.0");
        let all = Shown::all(
            Some(&config),
            None,
            None,
            true,
            None,
            &restart,
            &update,
            Lang::EnUs,
        );
        assert_eq!(
            all,
            vec![
                Shown::Config(config.clone()),
                Shown::Local(Banner::local_programs(Lang::EnUs, None)),
                Shown::Restart(Banner::restart(&Version::new(0, 6, 0), Lang::EnUs)),
                Shown::Update(Banner::update(&release("v0.7.0"), Lang::EnUs)),
            ]
        );
        // Each one goes when its cause does.
        let all = Shown::all(
            None,
            None,
            None,
            false,
            None,
            &RestartBanner::default(),
            &update,
            Lang::EnUs,
        );
        assert_eq!(
            all,
            vec![Shown::Update(Banner::update(
                &release("v0.7.0"),
                Lang::EnUs
            ))]
        );
        assert!(
            Shown::all(
                None,
                None,
                None,
                false,
                None,
                &RestartBanner::default(),
                &UpdateBanner::default(),
                Lang::EnUs
            )
            .is_empty()
        );
    }

    #[test]
    fn the_local_programs_banner_text_and_actions() {
        let local = Banner::local_programs(Lang::EnUs, None);
        assert_eq!(
            local.text,
            "Programs in this window will stop when it closes"
        );
        assert_eq!(local.actions, vec![UiText::symbol(CLOSE_SYMBOL)]);
        assert_eq!(
            Banner::local_programs(Lang::Fr, None).text,
            "Les programmes de cette fenêtre s'arrêteront à sa fermeture"
        );
    }

    fn installed(version: &str) -> RestartBanner {
        let mut banner = RestartBanner::default();
        banner.set(Some(Version::parse(version).unwrap()));
        banner
    }

    #[test]
    fn a_host_without_blocks_is_named_after_the_configuration_errors() {
        let config = Banner::config_errors(&[error(1, "a.toml")], Lang::EnUs);
        let ssh = SshUnsupported {
            host: "me@prod".into(),
            reason: "shell sh".into(),
        };
        let shown = Shown::all(
            config.as_ref(),
            Some(&ssh),
            Some(&Some("3.1c".to_owned())),
            true,
            None,
            &RestartBanner::default(),
            &UpdateBanner::default(),
            Lang::EnUs,
        );
        assert!(matches!(
            shown.as_slice(),
            [
                Shown::Config(_),
                Shown::Ssh(_),
                Shown::Tmux(_),
                Shown::Local(_)
            ]
        ));
        assert_eq!(
            shown[1].banner().text,
            "Command blocks unavailable on me@prod: shell sh is not supported"
        );
        assert_eq!(shown[1].banner().actions, vec!["×"]);
    }

    #[test]
    fn a_tmux_too_old_is_named_with_the_version_it_needs() {
        let text = |version| Banner::tmux_too_old(version, Lang::EnUs).text;
        assert_eq!(
            text(Some("3.1c")),
            "tmux 3.1c is too old for tmux -CC: version 3.2 or newer is required"
        );
        assert!(text(None).starts_with("The version of tmux cannot be read"));
    }

    #[test]
    fn every_reason_of_an_unsupported_host_has_its_text() {
        let text = |reason: &str| Banner::ssh_unsupported("me@prod", reason, Lang::Fr).text;
        for (reason, end) in [
            ("shell ash", "shell ash non pris en charge"),
            ("base64", "base64 est absent"),
            ("write", "les scripts n’ont pas pu être écrits"),
            ("package", "scripts d’intégration invalides"),
        ] {
            assert_eq!(
                text(reason).to_string(),
                format!("Blocs indisponibles sur me@prod : {end}")
            );
        }
    }

    #[test]
    fn restart_banner_text_and_actions() {
        let version = Version::new(0, 6, 0);
        let banner = Banner::restart(&version, Lang::EnUs);
        assert_eq!(banner.text, "Graphene 0.6.0 is installed");
        assert_eq!(banner.actions, vec!["Restart", "×"]);
        let banner = Banner::restart(&version, Lang::Fr);
        assert_eq!(banner.text, "Graphene 0.6.0 est installé");
        assert_eq!(banner.actions, vec!["Redémarrer", "×"]);
    }

    #[test]
    fn the_update_banner_follows_the_installed_version() {
        let mut restart = installed("0.7.0");
        let mut update = UpdateBanner::default();
        let all = |restart: &RestartBanner, update: &UpdateBanner| {
            Shown::all(None, None, None, false, None, restart, update, Lang::EnUs)
        };
        let kinds = |shown: Vec<Shown>| -> Vec<&'static str> {
            shown
                .iter()
                .map(|shown| match shown {
                    Shown::Config(_) => "config",
                    Shown::Ssh(_) => "ssh",
                    Shown::Tmux(_) => "tmux",
                    Shown::Local(_) => "local",
                    Shown::Restart(_) => "restart",
                    Shown::Update(_) => "update",
                })
                .collect()
        };
        // The release is the installed version: the restart banner alone.
        update.set(Some(release("v0.7.0")));
        assert_eq!(kinds(all(&restart, &update)), ["restart"]);
        // The release is older than the installed version: still the restart banner alone.
        update.set(Some(release("v0.6.5")));
        assert_eq!(kinds(all(&restart, &update)), ["restart"]);
        // The release is newer than the installed version: both, restart first.
        update.set(Some(release("v0.7.1")));
        assert_eq!(kinds(all(&restart, &update)), ["restart", "update"]);
        // Closing the restart banner does not bring back an installed release.
        update.set(Some(release("v0.7.0")));
        assert!(!restart.press(1));
        assert!(all(&restart, &update).is_empty());
        // Without a newer version installed, the release shows alone.
        restart.set(None);
        assert_eq!(kinds(all(&restart, &update)), ["update"]);
    }

    #[test]
    fn closing_the_restart_banner_hides_it_until_a_newer_version() {
        let mut banner = installed("0.6.0");
        assert!(!banner.press(1));
        assert_eq!(banner.visible(), None);
        assert!(!banner.press(0));
        banner.set(Some(Version::new(0, 6, 0)));
        assert_eq!(banner.visible(), None);
        banner.set(Some(Version::new(0, 6, 1)));
        assert_eq!(banner.visible(), Some(&Version::new(0, 6, 1)));
        // An older version put back withdraws it.
        banner.set(None);
        assert_eq!(banner.visible(), None);
    }

    #[test]
    fn restarting_keeps_the_banner_until_the_window_ends() {
        let mut banner = installed("0.6.0");
        assert!(banner.press(0));
        assert_eq!(banner.visible(), Some(&Version::new(0, 6, 0)));
        assert!(!banner.press(2));
        assert!(!RestartBanner::default().press(0));
    }

    #[test]
    fn the_restart_banner_targets_stay_in_a_narrow_window() {
        let banner = Banner::restart(&Version::new(0, 6, 0), Lang::EnUs);
        for width in [2000.0, 300.0] {
            let layout = BannerLayout::new(&banner, CELL, width);
            assert_eq!(layout.texts[1].text, "Restart");
            assert_eq!(layout.texts[2].text, CLOSE_SYMBOL);
            assert_eq!(layout.actions.len(), RestartAction::ALL.len());
            for (index, target) in layout.actions.iter().enumerate() {
                assert!(target.x + target.width <= width);
                let (x, y) = (target.x + target.width / 2.0, target.y + 1.0);
                assert_eq!(layout.hit(x, y), Some(BannerHit::Action(index)));
            }
        }
    }

    fn refusal(dir: &str, reason: NotPrivateReason) -> NotPrivateDir {
        NotPrivateDir {
            dir: PathBuf::from(dir),
            reason,
        }
    }

    #[test]
    fn the_local_programs_banner_names_the_refused_folder_and_the_reason() {
        let text = |lang, reason| {
            Banner::local_programs(lang, Some(&refusal("/tmp/graphene-1000", reason)))
                .text
                .to_string()
        };
        assert_eq!(
            text(Lang::EnUs, NotPrivateReason::Symlink),
            "Programs will stop with this window, symbolic link refused: /tmp/graphene-1000"
        );
        assert_eq!(
            text(Lang::EnUs, NotPrivateReason::NotADirectory),
            "Programs will stop with this window, not a folder: /tmp/graphene-1000"
        );
        assert_eq!(
            text(Lang::EnUs, NotPrivateReason::OtherOwner),
            "Programs will stop with this window, folder of another user refused: \
             /tmp/graphene-1000"
        );
        assert_eq!(
            text(Lang::Fr, NotPrivateReason::Symlink),
            "Les programmes s'arrêteront avec cette fenêtre, lien symbolique refusé : \
             /tmp/graphene-1000"
        );
    }

    #[test]
    fn the_refusal_shows_in_the_local_programs_banner_only() {
        let refused = refusal("/tmp/graphene-1000", NotPrivateReason::OtherOwner);
        let update = UpdateBanner::default();
        let banner = Banner::local_programs(Lang::EnUs, Some(&refused));
        assert_eq!(banner.actions, vec![UiText::symbol(CLOSE_SYMBOL)]);
        let all = |config, local| {
            Shown::all(
                config,
                None,
                None,
                local,
                Some(&refused),
                &RestartBanner::default(),
                &update,
                Lang::EnUs,
            )
        };
        assert_eq!(all(None, true), vec![Shown::Local(banner)]);
        // Closed by the user.
        assert!(all(None, false).is_empty());
        let config = Banner::config_errors(&[error(2, "a")], Lang::EnUs).unwrap();
        assert_eq!(all(Some(&config), true).len(), 2);
    }

    #[test]
    fn a_long_path_is_cut_and_keeps_the_close_target_in_a_narrow_window() {
        let refused = refusal(
            "/var/folders/zz/zyxvpxvq6csfxvn_n0000000000000/T/graphene-501",
            NotPrivateReason::Symlink,
        );
        let banner = Banner::local_programs(Lang::EnUs, Some(&refused));
        let layout = BannerLayout::new(&banner, CELL, 800.0);
        let message = &layout.texts[0].text;
        assert!(
            message
                .starts_with("Programs will stop with this window, symbolic link refused: /var/"),
            "{message}"
        );
        assert!(message.ends_with('…'), "{message}");
        let close = layout.actions[0];
        assert_eq!(close.x + close.width, 800.0);
        assert!(layout.texts[0].x + message.chars().count() as f32 * CELL.width <= close.x);
        assert_eq!(layout.hit(795.0, 10.0), Some(BannerHit::Action(0)));
        // The whole text is back as soon as it fits.
        let wide = BannerLayout::new(&banner, CELL, 2000.0);
        assert_eq!(wide.texts[0].text, banner.text.to_string());
        // Even without any room for the message, the action stays.
        let tiny = BannerLayout::new(&banner, CELL, 60.0);
        assert_eq!(tiny.texts[0].text, "");
        assert_eq!(tiny.texts[1].x, 40.0);
    }

    #[test]
    fn open_keeps_the_banner() {
        let mut banner = UpdateBanner::default();
        banner.set(Some(release("v0.2.0")));
        assert_eq!(
            banner.press(0),
            Some(UpdateEffect::Open(release("v0.2.0").url))
        );
        assert_eq!(banner.visible(), Some(&release("v0.2.0")));
    }

    #[test]
    fn ignore_hides_the_banner_and_reports_the_tag() {
        let mut banner = UpdateBanner::default();
        banner.set(Some(release("v0.2.0")));
        assert_eq!(
            banner.press(1),
            Some(UpdateEffect::Ignore("v0.2.0".to_owned()))
        );
        assert_eq!(banner.visible(), None);
        // A newer release reported later shows again.
        banner.set(Some(release("v0.3.0")));
        assert_eq!(banner.visible(), Some(&release("v0.3.0")));
    }

    #[test]
    fn close_hides_until_a_newer_release() {
        let mut banner = UpdateBanner::default();
        banner.set(Some(release("v0.2.0-dev.20261112093000")));
        assert_eq!(banner.press(2), None);
        assert_eq!(banner.visible(), None);
        // The same release reported again stays hidden.
        banner.set(Some(release("v0.2.0-dev.20261112093000")));
        assert_eq!(banner.visible(), None);
        // A newer one shows the banner again.
        banner.set(Some(release("v0.2.0-dev.20261113093000")));
        assert_eq!(
            banner.visible(),
            Some(&release("v0.2.0-dev.20261113093000"))
        );
    }

    #[test]
    fn press_without_visible_release_or_out_of_range_does_nothing() {
        let mut banner = UpdateBanner::default();
        assert_eq!(banner.press(0), None);
        banner.set(Some(release("v0.2.0")));
        assert_eq!(banner.press(3), None);
        assert_eq!(banner.visible(), Some(&release("v0.2.0")));
    }

    #[test]
    fn update_banner_targets_are_hit_tested() {
        let banner = Banner::update(&release("v0.2.0"), Lang::EnUs);
        let layout = BannerLayout::new(&banner, CELL, 2000.0);
        for (index, target) in layout.actions.iter().enumerate() {
            let (x, y) = (target.x + target.width / 2.0, target.y + 1.0);
            assert_eq!(layout.hit(x, y), Some(BannerHit::Action(index)));
        }
        assert_eq!(layout.actions.len(), UpdateAction::ALL.len());
        assert_eq!(layout.hit(25.0, 10.0), Some(BannerHit::Body));
    }

    #[test]
    fn the_local_programs_banner_places_its_close_target_after_the_text() {
        let banner = Banner::local_programs(Lang::EnUs, None);
        let layout = BannerLayout::new(&banner, CELL, 2000.0);
        assert_eq!(layout.texts.len(), 2);
        assert_eq!(layout.texts[1].text, CLOSE_SYMBOL);
        assert_eq!(layout.actions.len(), 1);
        let close = layout.actions[0];
        assert!(close.x > layout.texts[0].x);
        assert_eq!(
            layout.hit(close.x + close.width / 2.0, close.y + 1.0),
            Some(BannerHit::Action(0))
        );
        assert_eq!(layout.hit(25.0, 10.0), Some(BannerHit::Body));
    }

    #[test]
    fn layout_spans_the_window_top() {
        let banner = Banner {
            text: UiText::user("hello"),
            actions: Vec::new(),
        };
        let layout = BannerLayout::new(&banner, CELL, 800.0);
        assert_eq!(
            layout.rect,
            PixelRect {
                x: 0.0,
                y: 0.0,
                width: 800.0,
                height: 30.0,
            }
        );
        assert_eq!(
            layout.texts,
            vec![PlacedText {
                x: 20.0,
                y: 5.0,
                text: "hello".into(),
            }]
        );
        assert!(layout.actions.is_empty());
    }

    #[test]
    fn actions_follow_the_text() {
        let banner = Banner {
            text: UiText::user("abc"),
            actions: vec![UiText::user("open"), UiText::user("x")],
        };
        let layout = BannerLayout::new(&banner, CELL, 800.0);
        // Text from 20 to 50, then a 20 px gap before each action.
        let xs: Vec<f32> = layout.texts.iter().map(|t| t.x).collect();
        assert_eq!(xs, vec![20.0, 70.0, 130.0]);
        assert_eq!(layout.actions[0].x, 60.0);
        assert_eq!(layout.actions[0].width, 60.0);
        assert_eq!(layout.actions[1].x, 120.0);
        assert_eq!(layout.actions[1].width, 30.0);
    }

    #[test]
    fn stacked_banners_sit_one_under_the_other() {
        let first = Banner {
            text: UiText::user("abc"),
            actions: vec![UiText::user("open"), UiText::user("x")],
        };
        let second = Banner {
            text: UiText::user("def"),
            actions: vec![UiText::user("x")],
        };
        let height = BannerLayout::height(CELL);
        assert_eq!(height, 30.0);
        let layouts = BannerLayout::stack(&[first.clone(), second.clone()], CELL, 800.0);
        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[0], BannerLayout::new(&first, CELL, 800.0));
        assert_eq!(
            layouts[1],
            BannerLayout::new(&second, CELL, 800.0).shifted(height)
        );
        // The second one starts where the first ends, texts and targets included.
        assert_eq!(layouts[1].rect.y, height);
        assert!(layouts[1].texts.iter().all(|text| text.y > height));
        assert!(layouts[1].actions.iter().all(|target| target.y == height));
        // A click lands on one banner only.
        assert_eq!(layouts[0].hit(30.0, height + 5.0), None);
        assert_eq!(layouts[1].hit(30.0, height + 5.0), Some(BannerHit::Body));
        assert_eq!(layouts[1].hit(30.0, 5.0), None);
        let target = &layouts[1].actions[0];
        assert_eq!(
            layouts[1].hit(target.x + 1.0, target.y + 1.0),
            Some(BannerHit::Action(0))
        );
        // The panes make room for all of them.
        assert_eq!(BannerLayout::stack_height(0, CELL), 0.0);
        assert_eq!(BannerLayout::stack_height(4, CELL), 4.0 * height);
        let window = Rect::from_size(800, 600);
        assert_eq!(
            below_banner(window, BannerLayout::stack_height(2, CELL)).y,
            2.0 * height
        );
    }

    #[test]
    fn hit_testing() {
        let banner = Banner {
            text: UiText::user("abc"),
            actions: vec![UiText::user("open"), UiText::user("x")],
        };
        let layout = BannerLayout::new(&banner, CELL, 800.0);
        assert_eq!(layout.hit(30.0, 10.0), Some(BannerHit::Body));
        assert_eq!(layout.hit(75.0, 10.0), Some(BannerHit::Action(0)));
        assert_eq!(layout.hit(135.0, 29.0), Some(BannerHit::Action(1)));
        assert_eq!(layout.hit(500.0, 0.0), Some(BannerHit::Body));
        assert_eq!(layout.hit(30.0, 30.0), None);
    }

    #[test]
    fn layout_height_does_not_depend_on_the_text() {
        let short = Banner {
            text: UiText::user("a"),
            actions: Vec::new(),
        };
        let long = Banner::update(&release("v0.2.0"), Lang::EnUs);
        let height = BannerLayout::height(CELL);
        assert_eq!(height, 30.0);
        assert_eq!(BannerLayout::new(&short, CELL, 800.0).rect.height, height);
        assert_eq!(BannerLayout::new(&long, CELL, 800.0).rect.height, height);
    }

    fn window() -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        }
    }

    #[test]
    fn no_banner_keeps_the_window() {
        assert_eq!(below_banner(window(), 0.0), window());
    }

    #[test]
    fn the_banner_strip_is_removed_from_the_top() {
        assert_eq!(
            below_banner(window(), 30.0),
            Rect {
                x: 0.0,
                y: 30.0,
                width: 800.0,
                height: 570.0,
            }
        );
    }

    #[test]
    fn a_banner_taller_than_the_window_leaves_an_empty_area() {
        let area = below_banner(window(), 900.0);
        assert_eq!(area.y, 600.0);
        assert_eq!(area.height, 0.0);
    }
}
