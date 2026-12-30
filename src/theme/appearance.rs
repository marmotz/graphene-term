//! Light/dark and contrast: follows the system appearance through the XDG desktop portal.
//!
//! winit 0.30 does not report the theme on X11 or Wayland, so the `color-scheme` and
//! `contrast` settings of `org.freedesktop.portal.Settings` are read, then watched
//! through its `SettingChanged` signal, on a thread of its own.

use futures_util::StreamExt;
use zbus::Variant;
use zbus::wire::OwnedVariant;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const NAMESPACE: &str = "org.freedesktop.appearance";
const COLOR_SCHEME: &str = "color-scheme";
const CONTRAST: &str = "contrast";

/// The light or dark preference of the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorScheme {
    Light,
    #[default]
    Dark,
}

/// The system appearance. Without portal, or without preference, it is dark with a
/// normal contrast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Appearance {
    pub scheme: ColorScheme,
    /// The system asks for more contrast.
    pub high_contrast: bool,
}

impl Appearance {
    #[cfg(test)]
    pub const LIGHT: Self = Self {
        scheme: ColorScheme::Light,
        high_contrast: false,
    };
    #[cfg(test)]
    pub const DARK: Self = Self {
        scheme: ColorScheme::Dark,
        high_contrast: false,
    };

    /// Takes the portal value of `key`; returns whether the key is one of the
    /// appearance. `color-scheme`: 1 dark, 2 light, 0 (no preference) or anything else
    /// dark. `contrast`: 1 high, anything else normal.
    fn set(&mut self, key: &str, value: u32) -> bool {
        match key {
            COLOR_SCHEME => {
                self.scheme = match value {
                    2 => ColorScheme::Light,
                    _ => ColorScheme::Dark,
                };
            }
            CONTRAST => self.high_contrast = value == 1,
            _ => return false,
        }
        true
    }
}

/// The system appearance, and whether a theme picked by the user goes over its request
/// for more contrast. Nothing is saved.
#[derive(Debug, Clone, Copy, Default)]
pub struct AppearanceState {
    system: Appearance,
    contrast_dismissed: bool,
}

impl AppearanceState {
    /// Takes the system appearance; returns whether it changed. A change forgets the
    /// theme picked over the previous one.
    pub fn change(&mut self, system: Appearance) -> bool {
        if system == self.system {
            return false;
        }
        *self = Self {
            system,
            contrast_dismissed: false,
        };
        true
    }

    /// A theme was picked: it wins over the request for more contrast until the next
    /// change. Returns whether the appearance which picks the theme changed.
    pub fn pick_theme(&mut self) -> bool {
        let before = self.effective();
        self.contrast_dismissed = true;
        before != self.effective()
    }

    /// The appearance which picks the theme.
    pub fn effective(&self) -> Appearance {
        Appearance {
            high_contrast: self.system.high_contrast && !self.contrast_dismissed,
            ..self.system
        }
    }
}

/// The `u32` inside a setting value. `Read`, the method of portals older than
/// `ReadOne`, wraps it in one more variant.
fn number(value: Variant<'_>) -> Option<u32> {
    match value {
        Variant::Variant(inner) => number(*inner),
        Variant::U32(value) => Some(value),
        _ => None,
    }
}

/// Starts the thread that reports the system appearance: once at startup, then on each
/// change. Without portal, nothing is reported and the default `Dark` stays.
pub fn spawn(on_change: impl Fn(Appearance) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("appearance".into())
        .spawn(move || {
            if let Err(error) = zbus::block_on(watch(&on_change)) {
                log::info!("system appearance unavailable ({error}): dark theme");
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot start the appearance watcher: {error}");
    }
}

/// Reads the current appearance, then reports each change until the bus closes.
async fn watch(on_change: &impl Fn(Appearance)) -> zbus::Result<()> {
    let connection = zbus::Connection::session().await?;
    let proxy = zbus::Proxy::new(&connection, PORTAL, PORTAL_PATH, SETTINGS).await?;
    // Subscribed before the first read, so a change in between is not missed.
    let mut changes = proxy
        .receive_signal_with_args("SettingChanged", &[(0, NAMESPACE)])
        .await?;

    let mut appearance = Appearance::default();
    let color_scheme = read(&proxy, COLOR_SCHEME).await?;
    update(&mut appearance, COLOR_SCHEME, color_scheme.into());
    // Portals without this setting leave the contrast normal.
    match read(&proxy, CONTRAST).await {
        Ok(value) => {
            update(&mut appearance, CONTRAST, value.into());
        }
        Err(error) => log::debug!("system contrast unavailable: {error}"),
    }
    on_change(appearance);

    while let Some(message) = changes.next().await {
        match message
            .body()
            .deserialize::<(String, String, OwnedVariant)>()
        {
            Ok((namespace, key, value)) if namespace == NAMESPACE => {
                if update(&mut appearance, &key, value.into()) {
                    on_change(appearance);
                }
            }
            Ok(_) => {}
            Err(error) => log::warn!("unreadable appearance change: {error}"),
        }
    }
    Ok(())
}

/// The value of the appearance setting `key`.
async fn read(proxy: &zbus::Proxy<'_>, key: &str) -> zbus::Result<OwnedVariant> {
    match proxy.call("ReadOne", &(NAMESPACE, key)).await {
        Ok(value) => Ok(value),
        Err(_) => proxy.call("Read", &(NAMESPACE, key)).await,
    }
}

/// Puts the value of the setting `key` into `appearance`; returns whether it was taken.
fn update(appearance: &mut Appearance, key: &str, value: Variant<'_>) -> bool {
    if key != COLOR_SCHEME && key != CONTRAST {
        return false;
    }
    match number(value) {
        Some(value) => appearance.set(key, value),
        None => {
            log::warn!("unexpected type for the {NAMESPACE} {key} setting");
            false
        }
    }
}

#[cfg(test)]
mod tests;
