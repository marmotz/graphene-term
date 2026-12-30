//! Integration with the operating system and the desktop: files, command-line output,
//! windows, clipboard, notifications, global shortcuts and keychain.

#[cfg(any(target_os = "linux", test))]
pub mod app_id;
#[cfg(any(target_os = "macos", test))]
pub mod app_menu;
pub mod atomic_file;
pub mod cli_output;
pub mod clipboard;
pub mod clock;
pub mod editor;
pub mod file_lock;
pub mod hotkey;
pub mod keychain;
pub mod notifications;
pub mod opener;
pub mod taskbar;
#[cfg(target_os = "linux")]
pub mod wayland_activation;
#[cfg(target_os = "linux")]
pub mod wayland_drop;
#[cfg(target_os = "linux")]
pub mod x11_window;
