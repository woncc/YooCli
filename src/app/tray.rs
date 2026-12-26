//! System tray: keeps sessions running while main windows are hidden.
//!
//! On macOS use AppKit directly to avoid registering two incompatible
//! MudaMenuItem classes in one process (#486).
#[cfg(target_os = "macos")]
mod mac;
use super::*;
#[cfg(not(target_os = "macos"))]
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
#[cfg(not(target_os = "macos"))]
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

thread_local! {
    static AVAILABLE: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn available() -> bool {
    AVAILABLE.with(Cell::get)
}

pub(super) fn clear() {
    AVAILABLE.with(|state| state.set(false));
    #[cfg(target_os = "macos")]
    mac::clear();
}

#[cfg(not(target_os = "macos"))]
struct TrayController {
    _icon: TrayIcon,
    open: MenuId,
    new_window: MenuId,
    quit: MenuId,
}

#[cfg(not(target_os = "macos"))]
fn create() -> anyhow::Result<TrayController> {
    let image = image::load_from_memory(include_bytes!("../../assets/icon@512.png"))?.into_rgba8();
    let small = image::imageops::resize(&image, 32, 32, image::imageops::FilterType::Lanczos3);
    let icon = tray_icon::Icon::from_rgba(small.into_raw(), 32, 32)?;
    let open = MenuItem::new(t("打开主窗口", "Open Window"), true, None);
    let new_window = MenuItem::new(t("新建窗口", "New Window"), true, None);
    let quit = MenuItem::new(t("退出", "Quit"), true, None);
    let menu = Menu::with_items(&[&open, &new_window, &quit])?;
    let ids = (
        open.id().clone(),
        new_window.id().clone(),
        quit.id().clone(),
    );
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("YooCli")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    Ok(TrayController {
        _icon: tray,
        open: ids.0,
        new_window: ids.1,
        quit: ids.2,
    })
}

fn restore_window(core: &Rc<AppCore>) {
    let windows: Vec<_> = core
        .window_states
        .borrow()
        .values()
        .map(|state| state.main_win.clone())
        .collect();
    for window in &windows {
        if !window.window().is_visible() {
            if let Err(error) = window.show() {
                tracing::warn!("failed to restore window from tray: {error}");
            }
        }
    }
    if let Some(weak) = core.registry.newest() {
        if let Some(window) = weak.upgrade() {
            raise_to_front(&window);
            return;
        }
    }
    if let Err(error) = open_window(core.clone(), false, None) {
        tracing::warn!("failed to open window from tray: {error:#}");
    }
}

pub(super) fn active(w: &AppWindow) -> bool {
    w.get_tabs().iter().any(|tab| tab.connected && matches!(tab.kind.as_str(), "terminal" | "rdp"))
}

fn quit(core: &Rc<AppCore>) {
    let confirm = core.store.borrow().confirm_active_exit();
    if confirm {
        let prompt = core.window_states.borrow().values()
            .find(|s| close_action(false, confirm, active(&s.main_win), false) == CloseAction::Confirm)
            .map(|s| s.main_win.clone());
        if let Some(w) = prompt {
            if w.show().is_ok() {
                raise_to_front(&w);
                w.set_quit_all(true);
                w.set_confirm_close_open(true);
            }
            return;
        }
    }
    finish_quit(core);
}

pub(super) fn finish_quit(core: &Rc<AppCore>) {
    let windows: Vec<_> = core
        .window_states
        .borrow()
        .values()
        .map(|state| state.main_win.clone())
        .collect();
    if windows.is_empty() {
        let _ = slint::quit_event_loop();
    }
    for window in windows {
        window.set_quit_all(false);
        window.invoke_confirm_close_yes();
    }
}

pub(super) fn hide_window(core: &Rc<AppCore>, window_id: u64, window: &AppWindow) {
    window.invoke_dismiss_settings();
    let state = core.window_states.borrow().get(&window_id).cloned();
    if let Some(state) = state {
        let _ = state.proc_win.hide();
        let _ = state.sys_win.hide();
        let _ = state.editor_win.hide();
    }
    window.set_process_window_open(false);
    window.set_system_info_window_open(false);
    // Revert the process sampler for the tab that had the process window open.
    window.invoke_refresh_sidebar();
    // A docked editor (#494) stays open with its unsaved edits while the
    // window sits in the tray; only the detached windows are hidden.
    let _ = window.hide();
}

#[cfg(target_os = "macos")]
pub(super) use mac::{bind_menu, install};

/// Poll on Slint's thread, where the Windows tray implementation and
/// application windows are both owned. The first tick runs inside the event loop.
#[cfg(not(target_os = "macos"))]
pub(super) fn install(core: Rc<AppCore>) -> slint::Timer {
    let timer = slint::Timer::default();
    let mut tray: Option<TrayController> = None;
    let mut attempted = false;
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            if !attempted {
                attempted = true;
                match create() {
                    Ok(value) => {
                        tray = Some(value);
                        AVAILABLE.with(|state| state.set(true));
                    }
                    Err(error) => tracing::warn!("system tray unavailable: {error:#}"),
                }
            }
            let Some(tray) = tray.as_ref() else {
                return;
            };
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if event.id == tray.open {
                    restore_window(&core);
                } else if event.id == tray.new_window {
                    if let Err(error) = open_window(core.clone(), true, None) {
                        tracing::warn!("failed to create window from tray: {error:#}");
                    }
                } else if event.id == tray.quit {
                    quit(&core);
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    restore_window(&core);
                }
            }
        },
    );
    timer
}
