use super::*;
use objc2::{AnyThread, define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2_app_kit::{NSApplication, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength};
use objc2_foundation::{NSData, NSSize, NSString};

thread_local! {
    // Remember only the item whose default Command-H we temporarily released.
    static HIDE_ITEM: RefCell<Option<Retained<NSMenuItem>>> = const { RefCell::new(None) };
    // Menu items hold weak targets. Retain the receiver until the loop stops.
    static ITEM: RefCell<Option<(Retained<NSStatusItem>, Retained<Actions>)>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "YooCliStatusActions"]
    struct Actions;

    impl Actions {
        #[unsafe(method(yooCliAction:))]
        fn dispatch(&self, sender: &NSMenuItem) {
            let tag = sender.tag();
            // Leave AppKit menu tracking before touching Slint windows.
            let _ = slint::invoke_from_event_loop(move || {
                let Some(core) = NEW_WINDOW_CORE.with(|c| c.borrow().clone()) else { return };
                match tag {
                    1 | 26271 => restore_window(&core),
                    2 => {
                        if let Err(e) = open_window(core, true, None) {
                            tracing::warn!("new window: {e:#}");
                        }
                    }
                    _ => quit(&core),
                }
            });
        }
    }
);

fn restore_hide_key() {
    if let Some(item) = HIDE_ITEM.take() {
        if item.keyEquivalent().is_empty() {
            item.setKeyEquivalent(&NSString::from_str("h"));
        }
    }
}

pub(super) fn clear() {
    restore_hide_key();
    if let Some((item, _target)) = ITEM.take() {
        NSStatusBar::systemStatusBar().removeStatusItem(&item);
    }
}

pub(in crate::app) fn install(_: Rc<AppCore>) -> slint::Timer {
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(1), || {
        let Some(mtm) = MainThreadMarker::new() else { return };
        // SAFETY: Actions inherits NSObject's init with no additional state.
        let target: Retained<Actions> = unsafe { msg_send![Actions::alloc(mtm), init] };
        let menu = NSMenu::new(mtm);
        let action = sel!(yooCliAction:);
        let titles = [t("打开主窗口", "Open Window"), t("新建窗口", "New Window"), t("退出", "Quit")];
        for (i, title) in titles.iter().enumerate() {
            // SAFETY: yooCliAction: accepts the sending menu item and returns void.
            unsafe {
                let entry = menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title), Some(action), &NSString::from_str(""));
                entry.setTarget(Some(&target));
                entry.setTag(i as isize + 1);
            }
        }
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let data = NSData::with_bytes(include_bytes!("../../../assets/tray.png"));
        #[allow(deprecated)]
        if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
            image.setTemplate(true);
            image.setSize(NSSize::new(16.0, 15.0));
            item.setImage(Some(&image));
            item.setToolTip(Some(&NSString::from_str("YooCli")));
        } else {
            item.setTitle(Some(&NSString::from_str("YooCli")));
        }
        item.setMenu(Some(&menu));
        ITEM.set(Some((item, target)));
        AVAILABLE.set(true);
        bind_menu();
    });
    timer
}

// Slint installs a separate application menu for each focused window.
pub(in crate::app) fn bind_menu() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(menu) = NSApplication::sharedApplication(mtm).mainMenu()
        .and_then(|m| m.itemAtIndex(0)).and_then(|i| i.submenu())
    else { return };
    // AppKit consumes menu equivalents before winit sees KeyDown. Leave
    // Hide in the menu, but let the active editor receive Command-H.
    restore_hide_key();
    let editing = NEW_WINDOW_CORE.with_borrow(|core| core.as_ref().is_some_and(|core| {
        core.window_states.borrow().values().any(|state| {
            (state.main_win.get_editor_owns_keys()
                && state.main_win.window().with_winit_window(|w| w.has_focus()) == Some(true))
            || (state.editor_win.get_editor_owns_keys()
                && state.editor_win.window().with_winit_window(|w| w.has_focus()) == Some(true))
        })
    }));
    if editing {
        for item in menu.itemArray().iter() {
            if item.action() == Some(sel!(hide:)) && item.keyEquivalent().to_string() == "h"
                && item.keyEquivalentModifierMask() == objc2_app_kit::NSEventModifierFlags::Command
            {
                item.setKeyEquivalent(&NSString::from_str(""));
                HIDE_ITEM.set(Some(item));
                break;
            }
        }
    }
    ITEM.with_borrow(|state| {
        let Some((_, target)) = state else { return };
        for entry in menu.itemArray().iter() {
            if entry.action() == Some(sel!(terminate:)) {
                // SAFETY: the retained target accepts NSMenuItem senders.
                unsafe {
                    entry.setTarget(Some(target));
                    entry.setAction(Some(sel!(yooCliAction:)));
                    entry.setTag(3);
                }
            }
        }
        // Also make the tray's Open action reachable from the app menu.
        if menu.itemWithTag(26271).is_none() {
            unsafe {
                let entry = menu.insertItemWithTitle_action_keyEquivalent_atIndex(
                    &NSString::from_str(t("打开主窗口", "Open Window")),
                    Some(sel!(yooCliAction:)), &NSString::from_str(""), 0);
                entry.setTarget(Some(target));
                entry.setTag(26271);
            }
        }
    });
}
