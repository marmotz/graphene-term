//! One-line banner at the top of the window, in a strip of its own: the tab bar and the
//! panes are laid out below it (see [`below_banner`]).
//!
//! The banner content is plain data; [`BannerLayout`] places it in pixels so both the
//! drawing ([`crate::renderer::egui_layer::banner`]) and the mouse handling use the same
//! geometry.

use semver::Version;

use crate::config::layouts::LAYOUTS_DIR;
use crate::config::{ConfigError, ConfigErrorKind, NotPrivateDir};
use crate::i18n::{self, ErrorMsg, Lang, Msg, TerminalMsg, UiText};
use crate::renderer;
use crate::terminal::layout::{CellSize, Rect};
use crate::theme::palette::UiColors;
use crate::update::{self, Release};
use alacritty_terminal::vte::ansi::Rgb;

/// Label of the action closing a banner.
const CLOSE_SYMBOL: &str = "×";

/// Content of the banner: a message followed by clickable actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub text: UiText,
    /// Labels of the click targets, drawn after the text, left to right.
    pub actions: Vec<UiText>,
    pub tone: BannerTone,
}

/// What the colors of a banner say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BannerTone {
    /// The banner colors of the theme.
    #[default]
    Error,
    /// The neutral colors of the theme: nothing is wrong enough to alarm.
    Info,
}

impl BannerTone {
    /// Background and text colors of a banner of this tone.
    pub fn colors(self, ui: &UiColors) -> (Rgb, Rgb) {
        match self {
            BannerTone::Error => (ui.banner_background, ui.banner_text),
            BannerTone::Info => (ui.palette_background, ui.palette_text),
        }
    }
}

/// Click targets of the configuration banner of [`BannerTone::Info`], left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigAction {
    /// Opens the settings, which list the unknown keys, and closes the banner.
    View,
    /// Closes the banner.
    Close,
}

impl ConfigAction {
    pub const ALL: [ConfigAction; 2] = [ConfigAction::View, ConfigAction::Close];
}

/// Whether the settings list `error` with a button to delete it: an unknown key, outside
/// the layout files, which the settings do not show.
fn is_listed_unknown_key(error: &ConfigError) -> bool {
    error.kind == ConfigErrorKind::UnknownKey
        && error
            .file
            .parent()
            .and_then(|folder| folder.file_name())
            .is_none_or(|folder| folder != LAYOUTS_DIR)
}

impl Banner {
    /// Banner reporting configuration errors in `lang`: the first one, plus the count
    /// of the others when there are several. `None` when there is no error.
    ///
    /// When every error is an unknown key listed by the settings, the banner is of
    /// [`BannerTone::Info`], says that the key is ignored and has the actions of
    /// [`ConfigAction`].
    pub fn config_errors(errors: &[ConfigError], lang: Lang) -> Option<Self> {
        let mut first = errors.first()?.text(lang);
        let (tone, actions) = if errors.iter().all(is_listed_unknown_key) {
            first = i18n::text(
                lang,
                &Msg::Error(ErrorMsg::ConfigKeyIgnored {
                    error: first.into(),
                }),
            );
            let actions = ConfigAction::ALL
                .iter()
                .map(|action| match action {
                    ConfigAction::View => {
                        i18n::text(lang, &Msg::Terminal(TerminalMsg::ViewSettings))
                    }
                    ConfigAction::Close => UiText::symbol(CLOSE_SYMBOL),
                })
                .collect();
            (BannerTone::Info, actions)
        } else {
            (BannerTone::Error, Vec::new())
        };
        let text = match errors.len() - 1 {
            0 => first,
            more => i18n::text(
                lang,
                &Msg::Error(ErrorMsg::MoreConfigErrors {
                    first: first.into(),
                    more,
                }),
            ),
        };
        Some(Self {
            text,
            actions,
            tone,
        })
    }

    /// What a click on this configuration banner asks: `None` to leave it, else the
    /// action to run. A banner of [`BannerTone::Error`] is closed by any click.
    pub fn config_press(&self, hit: BannerHit) -> Option<ConfigAction> {
        match (self.tone, hit) {
            (BannerTone::Error, _) => Some(ConfigAction::Close),
            (BannerTone::Info, BannerHit::Action(index)) => ConfigAction::ALL.get(index).copied(),
            (BannerTone::Info, BannerHit::Body) => None,
        }
    }
}

impl Banner {
    /// Banner announcing `release`, with its actions in [`UpdateAction`] order.
    pub fn update(release: &Release, lang: Lang) -> Self {
        Self {
            text: i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::UpdateAvailable {
                    tag: release.tag.clone(),
                }),
            ),
            actions: UpdateAction::ALL
                .iter()
                .map(|action| match action {
                    UpdateAction::Open => {
                        i18n::text(lang, &Msg::Terminal(TerminalMsg::OpenRelease))
                    }
                    UpdateAction::Ignore => {
                        i18n::text(lang, &Msg::Terminal(TerminalMsg::IgnoreVersion))
                    }
                    UpdateAction::Close => UiText::symbol(CLOSE_SYMBOL),
                })
                .collect(),
            tone: BannerTone::Error,
        }
    }
}

impl Banner {
    /// Banner of a window whose programs run in it rather than in the multiplexing
    /// server, which could not be reached: they stop when it closes. Names the runtime
    /// folder when its `refusal` is the cause. Its only action closes it.
    pub fn local_programs(lang: Lang, refusal: Option<&NotPrivateDir>) -> Self {
        let msg = match refusal {
            None => Msg::Terminal(TerminalMsg::LocalPrograms),
            Some(NotPrivateDir { dir, reason }) => {
                Msg::Terminal(TerminalMsg::LocalProgramsRefused {
                    dir: dir.display().to_string(),
                    reason: *reason,
                })
            }
        };
        Self {
            text: i18n::text(lang, &msg),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
            tone: BannerTone::Error,
        }
    }
}

impl Banner {
    /// Banner telling that the newer `version` is installed, with its actions in
    /// [`RestartAction`] order.
    pub fn restart(version: &Version, lang: Lang) -> Self {
        Self {
            text: i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::VersionInstalled {
                    version: version.to_string(),
                }),
            ),
            actions: RestartAction::ALL
                .iter()
                .map(|action| match action {
                    RestartAction::Restart => {
                        i18n::text(lang, &Msg::Terminal(TerminalMsg::Restart))
                    }
                    RestartAction::Close => UiText::symbol(CLOSE_SYMBOL),
                })
                .collect(),
            tone: BannerTone::Error,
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
                &Msg::Terminal(TerminalMsg::SshUnsupported {
                    host: host.to_owned(),
                    reason: reason.to_owned(),
                    detail: detail.to_owned(),
                }),
            ),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
            tone: BannerTone::Error,
        }
    }
}

impl Banner {
    /// Banner telling that the control mode of tmux `version` (`None` when it is
    /// unreadable) is not supported. Its only action closes it.
    pub fn tmux_too_old(version: Option<&str>, lang: Lang) -> Self {
        Self {
            text: i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::TmuxTooOld(version.map(str::to_owned))),
            ),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
            tone: BannerTone::Error,
        }
    }
}

impl Banner {
    /// Banner telling that a snippet or a hint holding hidden characters was not
    /// inserted, `excerpt` showing where they are. Its only action closes it.
    pub fn hidden_characters(excerpt: &str, lang: Lang) -> Self {
        Self {
            text: i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::HiddenCharactersRefused {
                    text: excerpt.to_owned(),
                }),
            ),
            actions: vec![UiText::symbol(CLOSE_SYMBOL)],
            tone: BannerTone::Error,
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
/// error banner, the one of a text refused for its hidden characters, the one of a host without command blocks, the one of a tmux too old, the
/// one of the programs that stop with the window, the one of a newer version installed, then the update banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Config(Banner),
    Refused(Banner),
    Ssh(Banner),
    Tmux(Banner),
    Local(Banner),
    Restart(Banner),
    Update(Banner),
}

impl Shown {
    /// The banners to show, top to bottom. `refused` is what shows of the text refused for
    /// its hidden characters, `local` says that the programs of the window
    /// stop with it and the user did not close that banner, `refusal` that it is because
    /// the runtime folder is refused. A release already installed is not announced again
    /// by the update banner.
    #[expect(clippy::too_many_arguments, reason = "what each kind of banner needs")]
    pub fn all(
        config: Option<&Banner>,
        refused: Option<&str>,
        ssh: Option<&SshUnsupported>,
        tmux: Option<&Option<String>>,
        local: bool,
        refusal: Option<&NotPrivateDir>,
        restart: &RestartBanner,
        update: &UpdateBanner,
        lang: Lang,
    ) -> Vec<Self> {
        let mut shown = Vec::with_capacity(7);
        if let Some(banner) = config {
            shown.push(Shown::Config(banner.clone()));
        }
        if let Some(excerpt) = refused {
            shown.push(Shown::Refused(Banner::hidden_characters(excerpt, lang)));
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
            | Shown::Refused(banner)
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
}

/// A banner placed in the window, with the colors of its tone.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedBanner {
    pub layout: BannerLayout,
    pub background: Rgb,
    pub text: Rgb,
}

impl BannerLayout {
    /// Places `banner` at the top of a window `width` pixels wide, its texts measured by
    /// `measure`. The strip and its spacing follow the grid `cell`. A message too long
    /// for the window is cut, so that the actions stay in it.
    pub fn new(
        banner: &Banner,
        cell: CellSize,
        width: f32,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let margin = Self::margin(cell);
        let height = Self::height(cell);
        let gap = 2.0 * cell.width;

        let mut x = 2.0 * cell.width;
        let actions_width: f32 = banner
            .actions
            .iter()
            .map(|label| gap + measure(label))
            .sum();
        // Half a gap on the right: the target of the last action ends with the window.
        let max_width = width - x - actions_width - gap / 2.0;
        let message = renderer::truncate(&banner.text, max_width, &mut measure);
        x += measure(&message);
        let mut texts = vec![PlacedText {
            x: 2.0 * cell.width,
            y: margin,
            text: message,
        }];
        let mut actions = Vec::with_capacity(banner.actions.len());
        for label in &banner.actions {
            x += gap;
            let label_width = measure(label);
            texts.push(PlacedText {
                x,
                y: margin,
                text: label.to_string(),
            });
            // The target extends half a gap around the label, over the full banner height.
            actions.push(PixelRect {
                x: x - gap / 2.0,
                y: 0.0,
                width: label_width + gap,
                height,
            });
            x += label_width;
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
    pub fn stack(
        banners: &[Banner],
        cell: CellSize,
        width: f32,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Vec<Self> {
        banners
            .iter()
            .enumerate()
            .map(|(index, banner)| {
                Self::new(banner, cell, width, &mut measure)
                    .shifted(index as f32 * Self::height(cell))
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
mod tests;
