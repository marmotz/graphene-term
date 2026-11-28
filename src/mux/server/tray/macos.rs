//! The icon on macOS: an `NSStatusItem` in the menu bar, with the same menu as on Linux.
//! The server takes the accessory activation policy, so it has no icon in the Dock and
//! no menu of its own.
//!
//! AppKit wants the main thread: [`super::run_server`] runs the server loop in a thread
//! of its own and the AppKit loop here. A timer of the main thread takes the counts the
//! loop sent and shows, updates or hides the item; a choice in the menu goes back to the
//! loop through the [`ActionSender`]. The menu bar always shows items, so there is no
//! notification to fall back on.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Mutex, PoisonError};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::{NSSize, NSString, NSTimer};

use super::{Action, ActionSender, Effect, Presenter, lang, menu, summary};
use crate::i18n::Lang;

/// How often the main thread takes the counts of the server loop, in seconds.
const TICK: f64 = 0.5;
/// Side of the icon in the menu bar, in points.
const ICON_SIDE: f64 = 18.0;

/// What the main thread needs from the server loop: the counts it sends, and where the
/// choices go.
pub struct MainSide {
    counts: Receiver<usize>,
    actions: ActionSender,
}

/// The main side made by [`spawn`], until [`take`] hands it to the main thread.
static PENDING: Mutex<Option<MainSide>> = Mutex::new(None);

/// Prepares the icon for the main thread. Returns where the server loop sends the
/// counts of detached windows.
pub fn spawn(actions: ActionSender) -> Option<Sender<usize>> {
    let (updates, counts) = mpsc::channel();
    *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(MainSide { counts, actions });
    Some(updates)
}

/// The main side prepared by [`spawn`], once.
pub fn take() -> Option<MainSide> {
    PENDING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// Runs the AppKit loop of the icon on the main thread. Never returns: the process
/// exits when the server loop stops.
pub fn run(main_thread: MainThreadMarker, side: MainSide) -> ! {
    let app = NSApplication::sharedApplication(main_thread);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let target = Target::new(main_thread, side);
    // SAFETY: `tick:` is a method of `Target` taking the timer; the timer keeps its
    // target alive.
    unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            TICK,
            &target,
            sel!(tick:),
            None,
            true,
        );
    }
    app.run();
    // `run` only returns after `stop:`, which nothing sends.
    std::process::exit(0)
}

/// The state of the icon on the main thread.
struct Ivars {
    counts: Receiver<usize>,
    actions: ActionSender,
    presenter: Cell<Presenter>,
    item: RefCell<Option<Retained<NSStatusItem>>>,
    lang: Cell<Lang>,
}

define_class!(
    // SAFETY:
    // - NSObject has no subclassing requirements.
    // - `Target` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GrapheneMuxTray"]
    #[ivars = Ivars]
    struct Target;

    impl Target {
        /// Takes the counts the server loop sent since the last tick.
        #[unsafe(method(tick:))]
        fn tick(&self, _timer: &NSTimer) {
            let mut last = None;
            loop {
                match self.ivars().counts.try_recv() {
                    Ok(count) => last = Some(count),
                    Err(TryRecvError::Empty) => break,
                    // The server loop is gone: the process exits right after.
                    Err(TryRecvError::Disconnected) => {
                        last = Some(0);
                        break;
                    }
                }
            }
            if let Some(detached) = last {
                self.show(detached);
            }
        }

        #[unsafe(method(reopen:))]
        fn reopen(&self, _sender: Option<&AnyObject>) {
            self.ivars().actions.send(Action::Reopen);
        }

        #[unsafe(method(stopAll:))]
        fn stop_all(&self, _sender: Option<&AnyObject>) {
            self.ivars().actions.send(Action::StopAll);
        }
    }
);

impl Target {
    fn new(main_thread: MainThreadMarker, side: MainSide) -> Retained<Self> {
        let this = Self::alloc(main_thread).set_ivars(Ivars {
            counts: side.counts,
            actions: side.actions,
            presenter: Cell::new(Presenter::default()),
            item: RefCell::new(None),
            lang: Cell::new(Lang::default()),
        });
        // SAFETY: `init` of NSObject.
        unsafe { msg_send![super(this), init] }
    }

    /// Shows, updates or hides the item for `detached` windows.
    fn show(&self, detached: usize) {
        let mut presenter = self.ivars().presenter.get();
        if detached > 0 && !presenter.icon_shown() {
            self.ivars().lang.set(lang());
        }
        // The menu bar always shows the items: a host is always there.
        for effect in presenter.update(detached, true) {
            self.apply(effect);
        }
        self.ivars().presenter.set(presenter);
    }

    fn apply(&self, effect: Effect) {
        let main_thread = self.mtm();
        let lang = self.ivars().lang.get();
        let mut item = self.ivars().item.borrow_mut();
        match effect {
            Effect::ShowIcon(detached) => {
                let status_item =
                    NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
                if let Some(button) = status_item.button(main_thread) {
                    match NSApplication::sharedApplication(main_thread).applicationIconImage() {
                        Some(image) => {
                            image.setSize(NSSize::new(ICON_SIDE, ICON_SIDE));
                            button.setImage(Some(&image));
                        }
                        None => button.setTitle(&NSString::from_str("Graphene")),
                    }
                    button.setToolTip(Some(&NSString::from_str(&summary(lang, detached))));
                }
                status_item.setMenu(Some(&self.menu(lang)));
                *item = Some(status_item);
            }
            Effect::UpdateIcon(detached) => {
                if let Some(button) = item.as_ref().and_then(|item| item.button(main_thread)) {
                    button.setToolTip(Some(&NSString::from_str(&summary(lang, detached))));
                }
            }
            Effect::HideIcon => {
                if let Some(status_item) = item.take() {
                    NSStatusBar::systemStatusBar().removeStatusItem(&status_item);
                }
            }
            // Never asked for: the menu bar always shows the item.
            Effect::Notify(_) | Effect::CloseNotification => {}
        }
    }

    /// The menu of the item, its entries sending their action to `self`.
    fn menu(&self, lang: Lang) -> Retained<NSMenu> {
        let main_thread = self.mtm();
        let ns_menu = NSMenu::new(main_thread);
        for entry in menu(lang) {
            let action = match entry.action {
                Action::Reopen => sel!(reopen:),
                Action::StopAll => sel!(stopAll:),
            };
            // SAFETY: both selectors are methods of `Target` taking the sender.
            let ns_item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(main_thread),
                    &NSString::from_str(&entry.label),
                    Some(action),
                    &NSString::new(),
                )
            };
            // SAFETY: the menu item keeps a weak reference to its target, which lives
            // as long as the timer that holds it, for the life of the process.
            unsafe { ns_item.setTarget(Some(self)) };
            ns_menu.addItem(&ns_item);
        }
        ns_menu
    }
}
