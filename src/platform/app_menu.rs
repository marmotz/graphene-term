//! The application menu of macOS, installed by winit. Its Quit entry would end the
//! process at once (`terminate:`), past the confirmation of the window: it sends
//! [`UserEvent::QuitRequested`](crate::terminal::UserEvent::QuitRequested) instead,
//! and loses its `Cmd+Q`, which then follows the shortcuts of the user.
//!
//! About, Services and the Hide entries are left as winit made them. Quitting from the
//! Dock or at logout does not go through the menu and is unchanged.

/// Action of the Quit entry of winit.
const WINIT_QUIT_ACTION: &str = "terminate:";

/// Where the Quit entry of winit is in a menu bar holding, for each of its menus, the
/// action of each item: the indexes of the menu and of the item.
pub fn quit_position(menus: &[Vec<Option<String>>]) -> Option<(usize, usize)> {
    menus.iter().enumerate().find_map(|(menu, actions)| {
        actions
            .iter()
            .position(|action| action.as_deref() == Some(WINIT_QUIT_ACTION))
            .map(|item| (menu, item))
    })
}

#[cfg(target_os = "macos")]
pub use self::native::{QuitTarget, take_over_quit};

#[cfg(target_os = "macos")]
mod native {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSMenu};
    use objc2_foundation::ns_string;
    use winit::event_loop::EventLoopProxy;

    use super::quit_position;
    use crate::terminal::UserEvent;

    /// What the target needs: where to send the request.
    pub struct Ivars {
        events: EventLoopProxy<UserEvent>,
    }

    define_class!(
        // SAFETY:
        // - NSObject has no subclassing requirements.
        // - `QuitTarget` does not implement `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "GrapheneQuitTarget"]
        #[ivars = Ivars]
        pub struct QuitTarget;

        impl QuitTarget {
            #[unsafe(method(quit:))]
            fn quit(&self, _sender: Option<&AnyObject>) {
                if self.ivars().events.send_event(UserEvent::QuitRequested).is_err() {
                    log::debug!("application menu: the window closes");
                }
            }
        }
    );

    /// Points the Quit entry of the application menu to the event loop, without its
    /// key equivalent. Call once winit has installed its menu, on the main thread. The
    /// entry holds its target weakly: keep the returned value as long as the menu.
    pub fn take_over_quit(events: EventLoopProxy<UserEvent>) -> Option<Retained<QuitTarget>> {
        let Some(main_thread) = MainThreadMarker::new() else {
            log::warn!("the application menu can only be changed on the main thread");
            return None;
        };
        let Some(bar) = NSApplication::sharedApplication(main_thread).mainMenu() else {
            log::warn!("no application menu: its Quit entry is left alone");
            return None;
        };
        let menus: Vec<Option<Retained<NSMenu>>> = (0..bar.numberOfItems())
            .map(|index| bar.itemAtIndex(index).and_then(|item| item.submenu()))
            .collect();
        let actions: Vec<Vec<Option<String>>> = menus
            .iter()
            .map(|menu| menu.as_deref().map_or_else(Vec::new, actions_of))
            .collect();
        let item = quit_position(&actions).and_then(|(menu, item)| {
            let index = isize::try_from(item).ok()?;
            menus.get(menu)?.as_ref()?.itemAtIndex(index)
        });
        let Some(item) = item else {
            log::warn!("no Quit entry in the application menu");
            return None;
        };
        let this = QuitTarget::alloc(main_thread).set_ivars(Ivars { events });
        // SAFETY: `init` of NSObject.
        let target: Retained<QuitTarget> = unsafe { msg_send![super(this), init] };
        item.setKeyEquivalent(ns_string!(""));
        // SAFETY: `target` implements `quit:`, which takes the sender, and the caller
        // keeps it alive, the item holding it weakly.
        unsafe {
            item.setTarget(Some(&target));
            item.setAction(Some(sel!(quit:)));
        }
        Some(target)
    }

    /// The action of each item of `menu`.
    fn actions_of(menu: &NSMenu) -> Vec<Option<String>> {
        (0..menu.numberOfItems())
            .map(|index| {
                let action = menu.itemAtIndex(index)?.action()?;
                Some(action.name().to_string_lossy().into_owned())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
