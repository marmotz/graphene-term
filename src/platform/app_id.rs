//! The identifier of the application's windows: Wayland `app_id` and X11 class.

/// The identifier of packaged builds: the file name of the installed desktop entry
/// (`packaging/graphene.desktop`), which lets the desktop match windows to it.
const RELEASE_APP_ID: &str = "graphene";

/// The identifier of the windows. Debug builds have their own, so that the desktop does
/// not group them with the installed application.
pub const APP_ID: &str = if cfg!(debug_assertions) {
    "graphene-dev"
} else {
    RELEASE_APP_ID
};

#[cfg(test)]
mod tests;
