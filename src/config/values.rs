//! Values of the configuration options that are not plain numbers or strings.

use super::DEFAULT_PRESENTATION_TEXT_SIZE;
use super::rules::Rule;
use std::fmt;

use alacritty_terminal::vte::ansi::CursorShape as TermCursorShape;
use cosmic_text::{FeatureTag, FontFeatures};
use serde::Deserialize;

use crate::i18n::{Lang, ValueError};
use crate::theme;
use crate::theme::appearance::{Appearance, ColorScheme};
use crate::theme::contrast;

/// Value of the `language` setting: a BCP 47 tag, case ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    /// Follows `LANG`.
    #[default]
    Auto,
    EnUs,
    EnGb,
    Fr,
    FrCa,
    Es,
    De,
    It,
}

impl Language {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, Language); 8] = [
        ("auto", Language::Auto),
        ("en-US", Language::EnUs),
        ("en-GB", Language::EnGb),
        ("fr", Language::Fr),
        ("fr-CA", Language::FrCa),
        ("es", Language::Es),
        ("de", Language::De),
        ("it", Language::It),
    ];

    /// Former value of `en-US`, still accepted so that existing files stay valid.
    const ALIASES: [(&'static str, Language); 1] = [("en", Language::EnUs)];

    /// Value named `name`, case ignored, aliases included.
    fn from_name(name: &str) -> Option<Self> {
        Self::VALUES
            .iter()
            .chain(&Self::ALIASES)
            .find(|(value, _)| value.eq_ignore_ascii_case(name))
            .map(|&(_, language)| language)
    }
}

impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        const NAMES: [&str; Language::VALUES.len()] = {
            let mut names = [""; Language::VALUES.len()];
            let mut i = 0;
            while i < names.len() {
                names[i] = Language::VALUES[i].0;
                i += 1;
            }
            names
        };
        let name = String::deserialize(deserializer)?;
        Self::from_name(&name).ok_or_else(|| serde::de::Error::unknown_variant(&name, &NAMES))
    }
}

impl Language {
    /// Language of the interface: the forced one, or `detected` (the locale's) for
    /// `auto`.
    pub fn resolve(self, detected: impl FnOnce() -> Lang) -> Lang {
        self.lang().unwrap_or_else(detected)
    }

    /// The forced language; `None` for `auto`.
    pub fn lang(self) -> Option<Lang> {
        match self {
            Language::Auto => None,
            Language::EnUs => Some(Lang::EnUs),
            Language::EnGb => Some(Lang::EnGb),
            Language::Fr => Some(Lang::Fr),
            Language::FrCa => Some(Lang::FrCa),
            Language::Es => Some(Lang::Es),
            Language::De => Some(Lang::De),
            Language::It => Some(Lang::It),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorShape {
    #[default]
    Block,
    Beam,
    Underline,
}

impl CursorShape {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, CursorShape); 3] = [
        ("block", CursorShape::Block),
        ("beam", CursorShape::Beam),
        ("underline", CursorShape::Underline),
    ];
}

impl From<CursorShape> for TermCursorShape {
    fn from(shape: CursorShape) -> Self {
        match shape {
            CursorShape::Block => Self::Block,
            CursorShape::Beam => Self::Beam,
            CursorShape::Underline => Self::Underline,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabPosition {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl TabPosition {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, TabPosition); 4] = [
        ("top", TabPosition::Top),
        ("bottom", TabPosition::Bottom),
        ("left", TabPosition::Left),
        ("right", TabPosition::Right),
    ];
}

/// `window.startup_mode`: size and state of a new window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupMode {
    /// The configured `width` and `height`.
    #[default]
    Default,
    /// Maximized; the configured size is used when the user unmaximizes it.
    Maximized,
    /// The size and maximized state of the last window closed.
    Remember,
}

impl StartupMode {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, StartupMode); 3] = [
        ("default", StartupMode::Default),
        ("maximized", StartupMode::Maximized),
        ("remember", StartupMode::Remember),
    ];
}

/// `window.startup`: what a launch opens. Every mode saves the windows, so that
/// switching to `session` finds the last one again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowStartup {
    /// The windows of the last session.
    Session,
    /// The layout named by `layouts.default`.
    Layout,
    /// A list asking what to open.
    Picker,
    /// A window with one pane.
    #[default]
    Fresh,
}

impl WindowStartup {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, WindowStartup); 4] = [
        ("fresh", WindowStartup::Fresh),
        ("session", WindowStartup::Session),
        ("layout", WindowStartup::Layout),
        ("picker", WindowStartup::Picker),
    ];
}

/// `window.on_close`: what closing a window does to the programs still running in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnClose {
    /// A dialog asks whether to keep them in the background or stop them.
    #[default]
    Ask,
    /// They go on in the background, for the next window to take back.
    Keep,
    /// They stop with the window.
    Stop,
}

impl OnClose {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, OnClose); 3] = [
        ("ask", OnClose::Ask),
        ("keep", OnClose::Keep),
        ("stop", OnClose::Stop),
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontConfig {
    /// `None` uses the system monospace font.
    pub family: Option<String>,
    pub size: f32,
    /// Height of a cell, as a multiple of the font size.
    pub line_height: f32,
    /// Added to the width of a cell, in logical pixels.
    pub letter_spacing: f32,
    /// Families tried, in order, for the characters `family` lacks.
    pub fallback: Vec<String>,
    /// Family and style of the bold, italic and bold italic text.
    pub faces: super::faces::FaceChoices,
    /// Shows the ligatures of the fonts that have some.
    pub ligatures: bool,
    /// OpenType features applied to the grid text.
    pub features: FontFeatureList,
}

/// `families` as a fallback list: trimmed, without blank entries nor repetitions.
pub(super) fn family_list(families: Vec<String>) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for family in families {
        let family = family.trim();
        if !family.is_empty() && !list.iter().any(|known| known == family) {
            list.push(family.to_owned());
        }
    }
    list
}

/// `font.features`: OpenType features and their values, each tag at most once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontFeatureList(pub Vec<(FeatureTag, u32)>);

impl FontFeatureList {
    /// Parses a list of features separated by spaces or commas: `tag` or `+tag` enables
    /// it, `-tag` disables it, `tag=N` sets the value `N`. A tag is 4 printable ASCII
    /// characters; the last occurrence of a tag wins. The error names the invalid item.
    pub fn parse(text: &str) -> Result<Self, ValueError> {
        let mut features: Vec<(FeatureTag, u32)> = Vec::new();
        for item in text
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|item| !item.is_empty())
        {
            let invalid = || ValueError::InvalidFeature(item.to_owned());
            let (tag, value) = match (item.strip_prefix('+'), item.strip_prefix('-')) {
                (Some(tag), _) => (tag, 1),
                (_, Some(tag)) => (tag, 0),
                _ => match item.split_once('=') {
                    Some((tag, value)) => (tag, value.parse().map_err(|_| invalid())?),
                    None => (item, 1),
                },
            };
            let tag: [u8; 4] = tag
                .as_bytes()
                .try_into()
                .ok()
                .filter(|tag: &[u8; 4]| tag.iter().all(u8::is_ascii_graphic))
                .ok_or_else(invalid)?;
            let tag = FeatureTag::new(&tag);
            features.retain(|&(other, _)| other != tag);
            features.push((tag, value));
        }
        Ok(Self(features))
    }

    /// The features in the form cosmic-text shapes with.
    pub fn font_features(&self) -> FontFeatures {
        let mut features = FontFeatures::new();
        for &(tag, value) in &self.0 {
            features.set(tag, value);
        }
        features
    }
}

/// Canonical form, parsed back to the same list: `tag`, `-tag` or `tag=N`, separated
/// by spaces.
impl fmt::Display for FontFeatureList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, (tag, value)) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            let tag = String::from_utf8_lossy(tag.as_bytes());
            match value {
                0 => write!(f, "-{tag}")?,
                1 => write!(f, "{tag}")?,
                value => write!(f, "{tag}={value}")?,
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowConfig {
    pub startup_mode: StartupMode,
    /// Initial size, in logical pixels, when `startup_mode` is `Default`, or `Remember`
    /// with nothing remembered yet.
    pub width: u32,
    pub height: u32,
    /// Minimum padding around the grid, in logical pixels.
    pub padding: f32,
    /// Opacity of the default background, from 0.0 (transparent) to 1.0 (opaque).
    pub background_opacity: f32,
    /// Shows the progress reported by programs (OSC 9;4) in the tabs, panes, blocks and
    /// taskbar.
    pub progress: bool,
    /// What a launch opens. Read at launch only.
    pub startup: WindowStartup,
    /// What closing the window does to the programs still running in it.
    pub on_close: OnClose,
    /// Whether `graphene ctl` may drive the windows. Read by the multiplexing server.
    pub remote_control: bool,
}

/// `quick_terminal.edge`: the screen edge the quick terminal is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuickTerminalEdge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl QuickTerminalEdge {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, QuickTerminalEdge); 4] = [
        ("top", QuickTerminalEdge::Top),
        ("bottom", QuickTerminalEdge::Bottom),
        ("left", QuickTerminalEdge::Left),
        ("right", QuickTerminalEdge::Right),
    ];
}

/// `quick_terminal.screen`: the screen the quick terminal appears on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum QuickTerminalScreen {
    /// The screen under the mouse cursor.
    #[default]
    Active,
    /// The primary screen.
    Primary,
    /// The screen of this name (`MonitorHandle::name`); the active one when absent.
    Named(String),
}

impl QuickTerminalScreen {
    /// Reads a value of the file: `"active"`, `"primary"` or a non-empty screen name.
    pub fn parse(value: &str) -> Result<Self, ValueError> {
        match value {
            "" => Err(ValueError::EmptyScreen),
            "active" => Ok(Self::Active),
            "primary" => Ok(Self::Primary),
            name => Ok(Self::Named(name.to_owned())),
        }
    }
}

/// The value written to the file.
impl fmt::Display for QuickTerminalScreen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Active => f.write_str("active"),
            Self::Primary => f.write_str("primary"),
            Self::Named(name) => f.write_str(name),
        }
    }
}

/// `[quick_terminal]`: the drop-down terminal attached to a screen edge.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickTerminalConfig {
    /// Allows Graphene to start the quick terminal; off, it is never launched.
    pub enabled: bool,
    /// Native global shortcut, in the syntax of `keybindings.toml`; empty for none.
    pub hotkey: String,
    pub edge: QuickTerminalEdge,
    /// Percentage of the screen, from
    /// [`MIN_QUICK_TERMINAL_SIZE`](super::MIN_QUICK_TERMINAL_SIZE) to
    /// [`MAX_QUICK_TERMINAL_SIZE`](super::MAX_QUICK_TERMINAL_SIZE): the height for
    /// `top`/`bottom`, the width for `left`/`right`.
    pub size: u32,
    pub screen: QuickTerminalScreen,
    /// Duration of the slide, in milliseconds; 0 for none, at most
    /// [`MAX_QUICK_TERMINAL_ANIMATION_MS`](super::MAX_QUICK_TERMINAL_ANIMATION_MS).
    pub animation_ms: u32,
    /// Hides the quick terminal when it loses the focus.
    pub hide_on_focus_loss: bool,
    /// Starts the hidden quick terminal with the graphical session.
    pub autostart: bool,
}

/// `[blocks]`: what the header bar of the command blocks shows, and how a failed block
/// is marked besides its color. With every bar element off, the blocks have no bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlocksConfig {
    /// How long the command ran, from one second.
    pub show_duration: bool,
    /// The exit code of a failed command.
    pub show_exit_code: bool,
    /// When the command started.
    pub show_start_time: bool,
    /// The button running the command again, on the hovered block.
    pub rerun_button: bool,
    /// The button copying the command, on the hovered block.
    pub copy_command_button: bool,
    /// The button copying the output, on the hovered block.
    pub copy_output_button: bool,
    /// The button opening the block menu, on the hovered block.
    pub menu_button: bool,
    /// The status stripe of a failed block is dashed.
    pub failure_dashes: bool,
}

impl BlocksConfig {
    /// Whether a block has a bar: at least one of its elements is shown.
    pub fn has_bar(self) -> bool {
        self.show_duration || self.show_exit_code || self.show_start_time || self.button_count() > 0
    }

    /// How many buttons the bar of the hovered block offers at most.
    pub fn button_count(self) -> usize {
        [
            self.rerun_button,
            self.copy_command_button,
            self.copy_output_button,
            self.menu_button,
        ]
        .into_iter()
        .filter(|shown| *shown)
        .count()
    }
}

/// The `[history]` section: the history of the finished blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryConfig {
    /// Records the finished commands and their output, encrypted: off by default.
    pub enabled: bool,
    /// Size of the database above which the oldest blocks are removed, in MiB.
    pub max_size_mb: u32,
    /// Age above which a block is removed, in days.
    pub max_age_days: u32,
    /// Remote shells whose blocks are recorded, as `user@host`.
    pub hosts: Vec<String>,
    /// Command lines which are not recorded, `*` standing for any text.
    pub exclude_commands: Vec<String>,
    /// Directories whose commands, and those of their subfolders, are not recorded, as
    /// written in the file (a leading `~` is the home directory).
    pub exclude_directories: Vec<String>,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_size_mb: 500,
            max_age_days: 90,
            hosts: Vec::new(),
            exclude_commands: Vec::new(),
            exclude_directories: Vec::new(),
        }
    }
}

/// The `[presentation]` section: what the presentation mode changes while it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationConfig {
    /// Text of the panes, in percent of its size outside the mode.
    pub text_size: u32,
    /// The shortcuts and special keys pressed are shown, never the typed text.
    pub show_keys: bool,
    /// No desktop notification nor badge while the mode is on.
    pub mute_notifications: bool,
    /// The secrets recognized are drawn as bullets; detection does not find every one.
    pub mask_secrets: bool,
}

impl Default for PresentationConfig {
    fn default() -> Self {
        Self {
            text_size: DEFAULT_PRESENTATION_TEXT_SIZE,
            show_keys: true,
            mute_notifications: true,
            mask_secrets: true,
        }
    }
}

/// The `[help]` section.
#[derive(Debug, Clone, PartialEq)]
pub struct HelpConfig {
    /// Shows the first steps window once, the tips and the explanations of failed
    /// commands: `false` turns them all off.
    pub tips: bool,
}

/// The `[snippets]` section.
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetsConfig {
    /// Loads the `.graphene/snippets/` folders of the projects.
    pub project: bool,
    /// Extra folders of snippets, or of projects, as written in the file (a leading `~` is
    /// expanded by the discovery).
    pub folders: Vec<std::path::PathBuf>,
}

/// The `[keyboard]` section.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardConfig {
    /// Input method (IME) in the terminal window: composed text (CJK, emoji,
    /// diacritics) is typed through the system input method.
    pub ime: bool,
    /// Time to type the next key of a shortcut sequence, in milliseconds; 0 waits
    /// forever.
    pub sequence_timeout_ms: u32,
    /// Delay before the next keys of a sequence or a mode are listed, in milliseconds.
    pub key_hints_delay_ms: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CursorConfig {
    pub shape: CursorShape,
    pub blinking: bool,
}

/// An effect shipped with Graphene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinEffect {
    Glide,
    Fade,
    Crt,
}

/// The effect of a slot, `effects.cursor` or `effects.window`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EffectSource {
    #[default]
    Off,
    Builtin(BuiltinEffect),
    /// A user shader, as written in the file.
    File(std::path::PathBuf),
}

impl EffectSource {
    /// Named values of `effects.cursor`, in the order shown to the user.
    pub const CURSOR_VALUES: [(&'static str, EffectSource); 3] = [
        ("off", EffectSource::Off),
        ("glide", EffectSource::Builtin(BuiltinEffect::Glide)),
        ("fade", EffectSource::Builtin(BuiltinEffect::Fade)),
    ];

    /// Named values of `effects.window`, in the order shown to the user.
    pub const WINDOW_VALUES: [(&'static str, EffectSource); 2] = [
        ("off", EffectSource::Off),
        ("crt", EffectSource::Builtin(BuiltinEffect::Crt)),
    ];

    /// Reads a value of the file: a name of `values` or a path ending in `.wgsl`.
    pub fn parse(value: &str, values: &[(&str, EffectSource)]) -> Option<Self> {
        if let Some((_, source)) = values.iter().find(|(name, _)| *name == value) {
            return Some(source.clone());
        }
        value
            .strip_suffix(".wgsl")
            .filter(|stem| !stem.is_empty())
            .map(|_| Self::File(value.into()))
    }

    /// The value written to the file: a name of `values`, or the path of the shader.
    pub fn name(&self, values: &[(&str, EffectSource)]) -> String {
        match self {
            Self::File(path) => path.to_string_lossy().into_owned(),
            named => values
                .iter()
                .find(|(_, value)| value == named)
                .map_or_else(String::new, |(name, _)| (*name).to_owned()),
        }
    }
}

/// `effects.window_scope`: the part of the window the window effect covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowScope {
    /// The terminal grids.
    #[default]
    Terminal,
    /// The panes and the interface under the dialogs.
    Interface,
    /// The whole window.
    Window,
}

impl WindowScope {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, WindowScope); 3] = [
        ("terminal", WindowScope::Terminal),
        ("interface", WindowScope::Interface),
        ("window", WindowScope::Window),
    ];
}

/// The `[effects]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffectsConfig {
    pub cursor: EffectSource,
    pub window: EffectSource,
    pub window_scope: WindowScope,
    /// Redraws continuously for a user shader.
    pub animated: bool,
    /// Stops every animation.
    pub reduced_motion: bool,
}

/// `updates.interval`: time between two update checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateInterval {
    /// 6 hours for a dev build, 24 hours for a stable one.
    #[default]
    Auto,
    Hours6,
    Hours12,
    Hours24,
    Days2,
    Days3,
    Week1,
}

impl UpdateInterval {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, UpdateInterval); 7] = [
        ("auto", UpdateInterval::Auto),
        ("6h", UpdateInterval::Hours6),
        ("12h", UpdateInterval::Hours12),
        ("24h", UpdateInterval::Hours24),
        ("2d", UpdateInterval::Days2),
        ("3d", UpdateInterval::Days3),
        ("1w", UpdateInterval::Week1),
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::VALUES
            .iter()
            .find(|(name, _)| *name == value)
            .map(|&(_, interval)| interval)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdatesConfig {
    /// `false`: no network call at all.
    pub check: bool,
    pub interval: UpdateInterval,
    /// Open the list of changes after an update to a newer version. Makes no network
    /// call, so it works with `check = false`.
    pub whats_new: bool,
}

/// `clipboard.program_write`: what a program which copies text (OSC 52) may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgramWrite {
    /// The text goes to the clipboard, and a toast says so.
    #[default]
    Allow,
    /// A dialog shows the text first.
    Ask,
    /// The clipboard stays as it is.
    Deny,
}

impl ProgramWrite {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, ProgramWrite); 3] = [
        ("allow", ProgramWrite::Allow),
        ("ask", ProgramWrite::Ask),
        ("deny", ProgramWrite::Deny),
    ];
}

/// `[clipboard]`: what goes in and out of the terminal through the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipboardConfig {
    /// What a program which copies text may do, in the active pane of the focused
    /// window; elsewhere it is always refused.
    pub program_write: ProgramWrite,
    /// Ask before a paste of several lines which a program would run at once.
    pub confirm_paste: bool,
}

/// `[notifications]`: which events raise a desktop notification.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationsConfig {
    /// Notifications requested by programs (OSC 9, OSC 777).
    pub program: bool,
    /// Notify when a command that ran at least `command_threshold` seconds finishes.
    pub command_finished: bool,
    /// Minimum duration of a command for its end to be notified, in seconds (at least 1).
    pub command_threshold: u64,
    /// Turn the terminal bell into a notification.
    pub bell: bool,
    pub rate_limit: RateLimit,
}

/// `[notifications.rate_limit]`: how often a pane's notifications, the badge and the
/// attention requests reach the desktop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimit {
    /// Sends per second once the burst is used up; 0 turns the limit off.
    pub per_second: f32,
    /// Sends allowed at once before being limited (at least 1).
    pub burst_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeConfig {
    pub name: String,
    pub light: Option<String>,
    pub dark: Option<String>,
    /// Hidden themes unlocked by the user, listed with the others once unlocked.
    pub unlocked: Vec<String>,
    /// Contrast the terminal text is corrected to, whatever the theme and the program.
    pub minimum_contrast: MinimumContrast,
}

impl ThemeConfig {
    /// Whether the theme follows the system appearance: both `light` and `dark` are set.
    pub fn follows_appearance(&self) -> bool {
        self.light.is_some() && self.dark.is_some()
    }

    /// The theme to load: `light` or `dark` by `appearance` when both are set,
    /// otherwise `name`. Following the system, a high contrast appearance gives the
    /// built-in high contrast theme of the scheme instead.
    pub fn active(&self, appearance: Appearance) -> &str {
        let (Some(light), Some(dark)) = (&self.light, &self.dark) else {
            return &self.name;
        };
        match (appearance.scheme, appearance.high_contrast) {
            (ColorScheme::Light, false) => light,
            (ColorScheme::Dark, false) => dark,
            (ColorScheme::Light, true) => theme::HIGH_CONTRAST_LIGHT,
            (ColorScheme::Dark, true) => theme::HIGH_CONTRAST_DARK,
        }
    }

    /// Key of the theme loaded for `appearance`: `theme.light` or `theme.dark` when
    /// following the system appearance, otherwise `theme.name`.
    pub fn active_key(&self, appearance: Appearance) -> &'static [&'static str] {
        if self.follows_appearance() {
            match appearance.scheme {
                ColorScheme::Light => &["theme", "light"],
                ColorScheme::Dark => &["theme", "dark"],
            }
        } else {
            &["theme", "name"]
        }
    }
}

/// `theme.minimum_contrast`: the contrast a terminal text too faint to read is
/// corrected to, on screen only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MinimumContrast {
    /// The colors are drawn as they are.
    #[default]
    Off,
    /// 4.5:1.
    Readable,
    /// 7:1.
    Strong,
}

impl MinimumContrast {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, MinimumContrast); 3] = [
        ("off", MinimumContrast::Off),
        ("readable", MinimumContrast::Readable),
        ("strong", MinimumContrast::Strong),
    ];

    /// The contrast ratio to reach; `None` while off.
    pub fn ratio(self) -> Option<f64> {
        match self {
            Self::Off => None,
            Self::Readable => Some(contrast::READABLE),
            Self::Strong => Some(contrast::STRONG),
        }
    }
}

/// Where the editor of a matching open rule runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenMode {
    /// A known graphical editor runs outside, anything else in a split pane.
    #[default]
    Auto,
    Pane,
    External,
}

impl OpenMode {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, OpenMode); 3] = [
        ("auto", OpenMode::Auto),
        ("pane", OpenMode::Pane),
        ("external", OpenMode::External),
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::VALUES
            .iter()
            .find(|(name, _)| *name == value)
            .map(|&(_, mode)| mode)
    }

    /// The accepted values, as listed in an error message.
    pub(super) fn expected() -> String {
        let names: Vec<_> = Self::VALUES
            .iter()
            .map(|(name, _)| format!("\"{name}\""))
            .collect();
        names.join(", ")
    }
}

/// A rule of `links.open`: how the files with these extensions are opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRule {
    /// Extensions without their leading dot, matched whatever their case.
    pub extensions: Vec<String>,
    /// Command line, split without a shell.
    pub command: String,
    pub mode: OpenMode,
}

/// The `[links]` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinksConfig {
    /// The paths of existing files are clickable.
    pub file_paths: bool,
    /// Rules of `links.open`, in the order of the file: the first match wins.
    pub open: Vec<OpenRule>,
}

impl Default for LinksConfig {
    fn default() -> Self {
        Self {
            file_paths: true,
            open: Vec::new(),
        }
    }
}

/// A pattern of `hints.patterns`: the text its regex matches gets a hint label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintPattern {
    pub name: String,
    /// Same syntax as the regex search; never matches the empty text.
    pub regex: String,
}

/// The `[hints]` section.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HintsConfig {
    /// `hints.patterns`, in the order of the file.
    pub patterns: Vec<HintPattern>,
}

/// The `[layouts]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutsConfig {
    /// Layout opened when `window.startup` is `"layout"`, `None` when none is set.
    pub default: Option<String>,
}

/// The `[profiles]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfilesConfig {
    /// Profile of the panes opened without one, `None` for the global configuration.
    pub default: Option<String>,
    /// `[[profiles.rules]]`, in the order of the file.
    pub rules: Vec<Rule>,
}
