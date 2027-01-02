use super::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, PointerEventButton, WindowEvent};

struct Backend(Rc<RefCell<Vec<Rc<MinimalSoftwareWindow>>>>);
impl slint::platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        self.0.borrow_mut().push(window.clone());
        Ok(window)
    }
}

fn settle(window: &MinimalSoftwareWindow) {
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 850];
        window.request_redraw();
        window.draw_if_needed(|r| {
            r.render(&mut pixels, 1000);
        });
    }
    slint::platform::update_timers_and_animations();
}

fn key(window: &MinimalSoftwareWindow, text: impl Into<SharedString>) {
    let text = text.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

pub(super) fn host() -> (
    AppWindow,
    Rc<MinimalSoftwareWindow>,
    Rc<RefCell<Vec<Rc<MinimalSoftwareWindow>>>>,
) {
    let windows = Rc::new(RefCell::new(Vec::new()));
    slint::platform::set_platform(Box::new(Backend(windows.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let window = windows.borrow()[0].clone();
    window.set_size(slint::PhysicalSize::new(1000, 850));
    settle(&window);
    (ui, window, windows)
}

fn bind_cancellations(ui: &AppWindow, calls: Rc<RefCell<Vec<&'static str>>>, window_id: u64) {
    let weak = ui.as_weak();
    let count = calls.clone();
    ui.on_session_dialog_cancel(move || {
        count.borrow_mut().push("session");
        weak.upgrade().unwrap().set_dialog_open(false);
    });
    let weak = ui.as_weak();
    let count = calls.clone();
    ui.on_cred_reject(move || {
        count.borrow_mut().push("credentials");
        resolve_front_cred(&weak.upgrade().unwrap(), window_id, false);
    });
    let weak = ui.as_weak();
    let count = calls.clone();
    ui.on_mfa_cancel(move || {
        count.borrow_mut().push("mfa");
        resolve_front_mfa(&weak.upgrade().unwrap(), window_id, false);
    });
    let weak = ui.as_weak();
    let count = calls.clone();
    ui.on_hostkey_reject(move || {
        count.borrow_mut().push("host-key");
        resolve_front_hostkey(&weak.upgrade().unwrap(), window_id, false);
    });
    let count = calls.clone();
    ui.on_paste_confirm_cancelled(move || {
        count.borrow_mut().push("paste");
    });
    let weak = ui.as_weak();
    let count = calls.clone();
    ui.on_cancel_command_params(move || {
        count.borrow_mut().push("command-params");
        weak.upgrade().unwrap().set_param_prompt_open(false);
    });
    let weak = ui.as_weak();
    ui.on_agent_dir_cancel(move || {
        weak.upgrade().unwrap().set_agent_dir_open(false);
    });
}

#[test]
fn inline_shortcuts_record_and_cancel_in_settings() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let km = shortcuts::Keymap::resolve(&Default::default(), false);
        ui.set_shortcut_bindings(ModelRc::new(VecModel::from(shortcuts::binding_rows(&km, true))));
        ui.set_lang_en(true);
        ui.set_interface_start_page("shortcuts".into());
        ui.set_interface_open(true);
        settle(&window);
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 850];
        window.request_redraw();
        window.draw_if_needed(|r| { r.render(&mut pixels, 1000); });
        if let Some(path) = std::env::var_os("YOOCLI_SHORTCUT_SAMPLE") {
            let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
            image::save_buffer(path, &bytes, 1000, 850, image::ExtendedColorType::Rgb8).unwrap();
        }
        let position = slint::LogicalPosition::new(902., 150.);
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        settle(&window);
        assert_eq!(ui.get_shortcut_recording(), "new-tab");
        key(&window, Key::Escape);
        assert!(ui.get_interface_open());
        assert!(ui.get_shortcut_recording().is_empty());
    }).join().unwrap();
}

#[test]
fn agent_folder_picker_offers_the_agents_own_recent_folders() {
    std::thread::spawn(|| {
        let (ui, _window, _) = host();
        let dir = std::env::temp_dir().join(format!("ms-agent-dir-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = crate::config::fixture_store(dir.join("sessions.json"), vec![]);
        store.set_agent_directory("/fallback");
        store.record_agent_directory("agent:claude", "/w/two");
        store.record_agent_directory("agent:claude", "/w/one");
        agents::open_directory_picker(&ui, &store, "agent:claude");
        assert!(ui.get_agent_dir_open());
        assert_eq!(ui.get_agent_dir_agent(), "Claude Code");
        // Newest folder first, and preselected so Enter starts there.
        assert_eq!(ui.get_agent_dir_current(), "/w/one");
        let history = ui.get_agent_dir_history();
        assert_eq!(history.row_count(), 2);
        assert_eq!(history.row_data(0).unwrap(), "/w/one");
        assert_eq!(history.row_data(1).unwrap(), "/w/two");
        // An agent used for the first time falls back to the Settings default.
        agents::open_directory_picker(&ui, &store, "agent:codex");
        assert_eq!(ui.get_agent_dir_agent(), "Codex");
        assert_eq!(ui.get_agent_dir_current(), "/fallback");
        assert_eq!(ui.get_agent_dir_history().row_count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    })
    .join()
    .unwrap();
}

#[test]
fn every_app_modal_cancels_after_keyboard_navigation() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let calls = Rc::new(RefCell::new(Vec::new()));
        bind_cancellations(&ui, calls.clone(), 10);
        type Case = (&'static str, fn(&AppWindow, bool), fn(&AppWindow) -> bool);
        let cases: &[Case] = &[
            (
                "shortcuts",
                AppWindow::set_shortcuts_open,
                AppWindow::get_shortcuts_open,
            ),
            (
                "about",
                AppWindow::set_about_open,
                AppWindow::get_about_open,
            ),
            (
                "settings",
                AppWindow::set_interface_open,
                AppWindow::get_interface_open,
            ),
            (
                "session",
                AppWindow::set_dialog_open,
                AppWindow::get_dialog_open,
            ),
            (
                "group",
                AppWindow::set_group_dialog_open,
                AppWindow::get_group_dialog_open,
            ),
            (
                "rename",
                AppWindow::set_tab_rename_open,
                AppWindow::get_tab_rename_open,
            ),
            (
                "commands",
                AppWindow::set_quick_cmd_manage_open,
                AppWindow::get_quick_cmd_manage_open,
            ),
            (
                "command-group",
                AppWindow::set_qcg_open,
                AppWindow::get_qcg_open,
            ),
            (
                "sftp",
                AppWindow::set_sftp_prompt_open,
                AppWindow::get_sftp_prompt_open,
            ),
            (
                "permissions",
                AppWindow::set_chmod_open,
                AppWindow::get_chmod_open,
            ),
            (
                "import",
                AppWindow::set_batch_import_open,
                AppWindow::get_batch_import_open,
            ),
            (
                "agent-dir",
                AppWindow::set_agent_dir_open,
                AppWindow::get_agent_dir_open,
            ),
            (
                "delete",
                AppWindow::set_confirm_delete_open,
                AppWindow::get_confirm_delete_open,
            ),
            (
                "paste",
                AppWindow::set_paste_confirm_open,
                AppWindow::get_paste_confirm_open,
            ),
            (
                "command-params",
                AppWindow::set_param_prompt_open,
                AppWindow::get_param_prompt_open,
            ),
            (
                "host-key",
                AppWindow::set_hostkey_prompt_open,
                AppWindow::get_hostkey_prompt_open,
            ),
            (
                "credentials",
                AppWindow::set_cred_prompt_open,
                AppWindow::get_cred_prompt_open,
            ),
            (
                "mfa",
                AppWindow::set_mfa_prompt_open,
                AppWindow::get_mfa_prompt_open,
            ),
            (
                "exit",
                AppWindow::set_confirm_close_open,
                AppWindow::get_confirm_close_open,
            ),
        ];
        for (name, open, is_open) in cases {
            open(&ui, true);
            settle(&window);
            assert!(ui.get_modal_open(), "{name} must own the modal layer");
            for _ in 0..32 {
                key(&window, Key::Tab);
            }
            key(&window, Key::Escape);
            settle(&window);
            assert!(
                !is_open(&ui),
                "{name}: Escape was lost after Tab navigation"
            );
            assert!(!ui.get_modal_open());
            ui.set_is_mac(true);
            open(&ui, true);
            settle(&window);
            for _ in 0..32 {
                key(&window, Key::Backtab);
            }
            // The modal tests `event.modifiers.control`: slint's macOS backend
            // reports Command as the control modifier, and a synthetic event
            // can only set it by pressing Control itself.
            let command = Key::Control;
            window.dispatch_event(WindowEvent::KeyPressed {
                text: command.into(),
            });
            key(&window, ".");
            window.dispatch_event(WindowEvent::KeyReleased {
                text: command.into(),
            });
            ui.set_is_mac(false);
            settle(&window);
            assert!(
                !is_open(&ui),
                "{name}: reverse navigation escaped the modal"
            );
        }
        for expected in ["session", "host-key", "credentials", "mfa", "paste", "command-params"] {
            assert_eq!(calls.borrow().iter().filter(|&&s| s == expected).count(), 2);
        }
    })
    .join()
    .unwrap();
}

#[test]
fn top_layer_keeps_underlying_draft_and_uses_business_cancellation() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let calls = Rc::new(RefCell::new(Vec::new()));
        bind_cancellations(&ui, calls.clone(), 20);
        ui.set_dialog_open(true);
        ui.set_dialog_password("unsaved-fixture".into());
        settle(&window);
        ui.set_cred_password("typed-fixture".into());
        ui.set_cred_prompt_open(true);
        settle(&window);
        key(&window, Key::Escape);
        settle(&window);
        assert!(!ui.get_cred_prompt_open());
        assert!(ui.get_cred_password().is_empty());
        assert!(ui.get_dialog_open());
        assert_eq!(ui.get_dialog_password(), "unsaved-fixture");
        assert_eq!(&*calls.borrow(), &["credentials"]);
        ui.set_confirm_close_open(true);
        settle(&window);
        key(&window, Key::Escape);
        settle(&window);
        assert!(!ui.get_confirm_close_open());
        assert!(ui.get_dialog_open());
        key(&window, Key::Escape);
        settle(&window);
        assert!(!ui.get_dialog_open());
        assert!(ui.get_dialog_password().is_empty());
        assert_eq!(&*calls.borrow(), &["credentials", "session"]);
    })
    .join()
    .unwrap();
}

#[test]
fn confirmation_and_backdrop_policies_are_explicit() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let confirms = Rc::new(Cell::new(0));
        let count = confirms.clone();
        ui.on_paste_confirmed(move |_| count.set(count.get() + 1));
        ui.set_confirm_delete_open(true);
        settle(&window);
        key(&window, Key::Return);
        assert!(!ui.get_confirm_delete_open(), "Enter confirms SFTP deletion");
        key(&window, Key::Escape);
        settle(&window);
        ui.set_paste_confirm_open(true);
        settle(&window);
        let pos = slint::LogicalPosition::new(8., 8.);
        window.dispatch_event(WindowEvent::PointerPressed {
            position: pos,
            button: PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position: pos,
            button: PointerEventButton::Left,
        });
        assert!(
            ui.get_paste_confirm_open(),
            "protected backdrop must not cancel paste"
        );
        key(&window, Key::Return);
        settle(&window);
        assert!(!ui.get_paste_confirm_open());
        assert_eq!(confirms.get(), 1);
    })
    .join()
    .unwrap();
}

#[test]
fn modal_keyboard_state_is_local_to_each_window() {
    std::thread::spawn(|| {
        let (first, first_window, windows) = host();
        let second = AppWindow::new().unwrap();
        second.show().unwrap();
        let second_window = windows.borrow()[1].clone();
        second_window.set_size(slint::PhysicalSize::new(1000, 850));
        first.set_shortcuts_open(true);
        second.set_about_open(true);
        settle(&first_window);
        settle(&second_window);
        key(&second_window, Key::Escape);
        settle(&second_window);
        assert!(!second.get_about_open());
        assert!(first.get_shortcuts_open());
        key(&first_window, Key::Escape);
        settle(&first_window);
        assert!(!first.get_shortcuts_open());
    })
    .join()
    .unwrap();
}

#[test]
fn detached_windows_share_cancel_keys_and_editor_guards_unsaved_changes() {
    std::thread::spawn(|| {
        let (_main, _, windows) = host();
        let process_ui = ProcWindow::new().unwrap();
        process_ui.show().unwrap();
        let process_window = windows.borrow()[1].clone();
        process_window.set_size(slint::PhysicalSize::new(1000, 850));
        let closes = Rc::new(Cell::new(0));
        let count = closes.clone();
        process_ui.on_close_window(move || count.set(count.get() + 1));
        settle(&process_window);
        key(&process_window, Key::Escape);
        assert_eq!(closes.get(), 1);

        let system_ui = SystemInfoWindow::new().unwrap();
        system_ui.show().unwrap();
        let system_window = windows.borrow()[2].clone();
        system_window.set_size(slint::PhysicalSize::new(1000, 850));
        let count = closes.clone();
        system_ui.on_close_window(move || count.set(count.get() + 1));
        settle(&system_window);
        key(&system_window, Key::Escape);
        assert_eq!(closes.get(), 2);

        let editor = EditorWindow::new().unwrap();
        editor.set_editor_open(true);
        editor.show().unwrap();
        let editor_window = windows.borrow()[3].clone();
        editor_window.set_size(slint::PhysicalSize::new(1000, 850));
        let count = closes.clone();
        editor.on_close_editor(move || count.set(count.get() + 1));
        settle(&editor_window);
        key(&editor_window, "x");
        assert_eq!(
            editor.get_editor_content(),
            "x",
            "editor must restore input focus"
        );
        assert!(editor.get_editor_dirty());
        key(&editor_window, Key::Escape);
        settle(&editor_window);
        assert!(editor.get_discard_confirm_open());
        assert_eq!(closes.get(), 2);
        key(&editor_window, Key::Return);
        assert!(
            editor.get_discard_confirm_open(),
            "Enter must not discard changes"
        );
        key(&editor_window, Key::Escape);
        settle(&editor_window);
        assert!(!editor.get_discard_confirm_open());
        assert_eq!(editor.get_editor_content(), "x");
        editor.set_editor_dirty(false);
        key(&editor_window, Key::Escape);
        assert_eq!(closes.get(), 3);
    })
    .join()
    .unwrap();
}

// Coordinates below are measured with the Windows UI font in a fixed-size fixture.
#[cfg(windows)]
#[test]
fn saved_secret_reveal_flows_through_the_real_app_window() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        window.set_size(slint::PhysicalSize::new(1000, 1100));
        ui.set_ui_font_family("Microsoft YaHei".into());
        let mut saved = Session::new_empty();
        saved.id = "reveal-fixture".into();
        saved.host = "example.invalid".into();
        saved.password = Secret::new("fixture-only-password");
        let dir = std::env::temp_dir().join(format!("ms-reveal-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Rc::new(RefCell::new(crate::config::fixture_store(
            dir.join("sessions.json"),
            vec![saved.clone()],
        )));
        let mut outer = Session::new_empty();
        outer.id = "a".into();
        outer.host = "a.invalid".into();
        let mut inner = Session::new_empty();
        inner.id = "b".into();
        inner.host = "b.invalid".into();
        inner.jump_session_id = "a".into();
        store.borrow_mut().cache.sessions.extend([outer, inner]);
        store.borrow_mut().cache.sessions[0].jump_session_id = "b".into();
        wire_session_callbacks(
            &ui,
            99,
            store.clone(),
            Rc::new(WindowRegistry::default()),
            Default::default(),
            Default::default(),
            Default::default(),
            Rc::new(RefCell::new(crate::layout::Layout::new(vec![], "".into()))),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Arc::new(Runtime::new().unwrap()),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Rc::new(EditorWindow::new().unwrap()),
            Default::default(),
        );
        ui.invoke_edit_session(saved.id.clone().into());
        let render = || {
            slint::platform::update_timers_and_animations();
            let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 1100];
            window.request_redraw();
            window.draw_if_needed(|r| {
                r.render(&mut pixels, 1000);
            });
            slint::platform::update_timers_and_animations();
            pixels
        };
        let pixels = render();
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/reveal-before.png"),
            &bytes,
            1000,
            1100,
            image::ColorType::Rgb8,
        )
        .unwrap();
        let click = |x, y| {
            let position = slint::LogicalPosition::new(x, y);
            window.dispatch_event(WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            });
            window.dispatch_event(WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            });
            render();
        };
        let password_pixels = |pixels: &[slint::Rgb8Pixel]| {
            (568..628)
                .flat_map(|y| {
                    (312..650).map(move |x| {
                        let p = pixels[y * 1000 + x];
                        (p.r, p.g, p.b)
                    })
                })
                .collect::<Vec<_>>()
        };
        // The MCP-access row (#432) grows the centered dialog by 30px:
        // content above it sits 15px higher and the footer 15px lower. The
        // pinned action footer (#525) adds 13px more: content sits a further
        // ~7px higher and the Save button ~14px lower.
        click(308., 646.);
        assert!(ui.get_dialog_allow_secret_reveal());
        assert_eq!(
            ui.get_dialog_password(),
            "fixture-only-password",
            "opt-in must load the saved value masked"
        );
        // Save without opening the eye: the permission must persist independently.
        click(660., 1029.);
        assert!(
            !ui.get_dialog_open(),
            "save failed: {}",
            ui.get_dialog_test_status()
        );
        assert!(ui.get_dialog_password().is_empty());
        let raw = std::fs::read_to_string(dir.join("sessions.json")).unwrap();
        let disk: crate::config::ConfigFile = serde_json::from_str(&raw).unwrap();
        assert!(
            disk.sessions
                .iter()
                .find(|s| s.id == saved.id)
                .unwrap()
                .allow_secret_reveal
        );
        assert!(!raw.contains("fixture-only-password"));
        ui.invoke_edit_session(saved.id.clone().into());
        let masked = password_pixels(&render());
        assert_eq!(ui.get_dialog_password(), "fixture-only-password");
        click(680., 598.);
        assert!(
            masked != password_pixels(&render()),
            "eye must visibly switch from dots to the saved text"
        );
        click(680., 598.);
        assert!(
            masked == password_pixels(&render()),
            "second click must hide the value again"
        );
        // Type a replacement through the real TextInput, then save and reopen.
        click(400., 598.);
        let control = if cfg!(target_os = "macos") {
            Key::Meta
        } else {
            Key::Control
        };
        window.dispatch_event(WindowEvent::KeyPressed {
            text: control.into(),
        });
        key(&window, "a");
        window.dispatch_event(WindowEvent::KeyReleased {
            text: control.into(),
        });
        for ch in "fixture-new-password".chars() {
            key(&window, ch.to_string());
        }
        assert_eq!(ui.get_dialog_password(), "fixture-new-password");
        ui.set_dialog_allow_secret_reveal(false);
        render();
        ui.set_dialog_allow_secret_reveal(true);
        render();
        assert_eq!(
            ui.get_dialog_password(),
            "fixture-new-password",
            "toggling opt-in must not overwrite a typed replacement"
        );
        click(660., 1029.);
        assert!(!ui.get_dialog_open(), "replacement save failed");
        ui.invoke_edit_session(saved.id.clone().into());
        let masked_new = password_pixels(&render());
        assert!(ui.get_dialog_allow_secret_reveal());
        assert_eq!(ui.get_dialog_password(), "fixture-new-password");
        click(680., 598.);
        assert!(masked_new != password_pixels(&render()));
        ui.set_dialog_allow_secret_reveal(false);
        render();
        click(660., 1011.);
        assert!(!ui.get_dialog_open(), "opt-out save failed");
        ui.invoke_edit_session(saved.id.clone().into());
        render();
        assert!(!ui.get_dialog_allow_secret_reveal());
        assert!(ui.get_dialog_password().is_empty());
        assert!(ui.invoke_reveal_session_secret(false).is_empty());
        ui.invoke_session_dialog_cancel();
        render();
        assert!(ui.get_dialog_password().is_empty());
        let mut key_session = Session::new_empty();
        key_session.id = "key-fixture".into();
        key_session.host = "key.invalid".into();
        key_session.auth = AuthMethod::Key;
        key_session.password = Secret::new("fixture-passphrase");
        key_session.private_key_inline = Secret::new("fixture-inline-key");
        key_session.allow_secret_reveal = true;
        store.borrow_mut().upsert(key_session);
        store.borrow().save().unwrap();
        ui.invoke_edit_session("key-fixture".into());
        render();
        assert_eq!(ui.get_dialog_password(), "fixture-passphrase");
        assert_eq!(ui.get_dialog_key_inline(), "fixture-inline-key");
        ui.invoke_session_dialog_cancel();
        render();
        assert!(ui.get_dialog_key_inline().is_empty());
        let raw = std::fs::read_to_string(dir.join("sessions.json")).unwrap();
        assert!(!raw.contains("fixture-new-password") && !raw.contains("fixture-inline-key"));
        // Verify the newly typed value actually reached disk, not only the UI cache.
        use base64::Engine as _;
        use chacha20poly1305::{
            aead::{Aead, KeyInit},
            ChaCha20Poly1305, Nonce,
        };
        let disk: crate::config::ConfigFile = serde_json::from_str(&raw).unwrap();
        let password = &disk
            .sessions
            .iter()
            .find(|s| s.id == saved.id)
            .unwrap()
            .password;
        let encrypted = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(password.as_str().strip_prefix("enc:v1:").unwrap())
            .unwrap();
        let cipher = ChaCha20Poly1305::new_from_slice(&store.borrow().key).unwrap();
        let decrypted = cipher
            .decrypt(Nonce::from_slice(&encrypted[..12]), &encrypted[12..])
            .unwrap();
        assert_eq!(decrypted, b"fixture-new-password");
        let _ = std::fs::remove_dir_all(dir);
    })
    .join()
    .unwrap();
}

#[test]
fn quit_confirmation_dispatches_once_and_cancel_resets_scope() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let closes = Rc::new(Cell::new(0));
        let count = closes.clone();
        ui.on_confirm_close_yes(move || count.set(count.get() + 1));
        let quits = Rc::new(Cell::new(0));
        let count = quits.clone();
        let weak = ui.as_weak();
        ui.on_confirm_quit_all(move || {
            count.set(count.get() + 1);
            // The global handler must be able to close its own dialog's window.
            weak.upgrade().unwrap().invoke_confirm_close_yes();
        });
        ui.set_quit_all(true);
        ui.set_confirm_close_open(true);
        settle(&window);
        key(&window, Key::Escape);
        settle(&window);
        assert!(!ui.get_quit_all() && !ui.get_confirm_close_open());
        assert_eq!((quits.get(), closes.get()), (0, 0));
        ui.set_quit_all(true);
        ui.set_confirm_close_open(true);
        settle(&window);
        key(&window, Key::Return);
        settle(&window);
        assert_eq!((quits.get(), closes.get()), (1, 1));
    }).join().unwrap();
}

#[test]
fn recent_picker_tracks_visits_across_search_refresh_and_clear() {
    std::thread::spawn(|| {
        let (ui, _, _) = host();
        let dir = std::env::temp_dir().join(format!("yc-history-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = ["alpha", "beta"].map(|name| Session {
            id: name.into(), name: name.into(), host: "example.invalid".into(),
            ..Session::new_empty()
        });
        let store = Rc::new(RefCell::new(crate::config::fixture_store(
            dir.join("sessions.json"), saved.into(),
        )));
        let registry = Rc::new(WindowRegistry::default());
        registry.register(ui.as_weak());
        recents::wire(&ui, store.clone(), registry.clone());
        ssh_manager::wire(&ui, store.clone(), registry, Rc::new(VecModel::default()));
        for id in ["alpha", "beta", "alpha"] { store.borrow_mut().record_connection(id); }
        recents::publish(&ui, &store.borrow());
        let rows = ui.invoke_quick_rows("alpha".into(), true);
        assert_eq!(rows.row_count(), 2);
        let first = rows.row_data(0).unwrap().event_id;
        ui.invoke_quick_select(rows.clone(), 1, -1, false, false);
        ui.invoke_quick_delete(rows.clone());
        assert!(!ui.get_manager_open());
        store.borrow_mut().record_connection("beta");
        ui.invoke_refresh_recents();
        ui.invoke_apply_history(false, rows, "".into());
        assert_eq!(ui.get_recent_sessions().row_count(), 3);
        assert_eq!(ui.get_recent_sessions().row_data(1).unwrap().event_id, first);
        for _ in 0..501 { store.borrow_mut().record_connection("alpha"); }
        for limit in [50, 100, 200, 500, 50] {
            store.borrow_mut().cache.recent_limit = limit;
            recents::publish(&ui, &store.borrow());
            assert_eq!(ui.invoke_quick_rows("".into(), true).row_count(), limit);
        }
        ui.invoke_apply_history(true, Default::default(), "".into());
        assert_eq!(ui.get_recent_sessions().row_count(), 0);
        assert!(store.borrow().recent_connections().is_empty());
        assert_eq!(store.borrow().sessions().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }).join().unwrap();
}

#[test]
fn short_pickers_scroll_independently() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        ui.set_dock_central_w(1000.);
        ui.set_dock_central_h(640.);
        ui.set_central_inset_top(0.);
        ui.set_central_inset_left(0.);
        ui.set_central_inset_right(0.);
        ui.set_central_inset_bottom(0.);
        ui.set_zen_mode(true);
        ui.set_active_tab_id("picker-1".into());
        let rows = ModelRc::new(VecModel::from((0..40).map(|i| SessionInfo {
            id: format!("host-{i}").into(), name: format!("Server {i}").into(),
            host: "example.invalid".into(), ..Default::default()
        }).collect::<Vec<_>>()));
        ui.set_sessions(rows.clone());
        ui.on_quick_rows(move |_, _| rows.clone());
        ui.set_panes(ModelRc::new(VecModel::from((0..2).map(|i| PaneInfo {
            active_id: format!("picker-{}", i+1).into(), x: i as f32 * 500.,
            picker: true, w: 500., h: 220., ..Default::default()
        }).collect::<Vec<_>>())));
        let render = || {
            settle(&window);
            let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 850];
            window.request_redraw();
            window.draw_if_needed(|r| { r.render(&mut pixels, 1000); });
            pixels
        };
        render();
        std::thread::sleep(std::time::Duration::from_millis(320));
        let before = render();
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(125., 155.), delta_x: 0., delta_y: -400.,
        });
        let after = render();
        let count = |x: usize| (0..240).flat_map(|y| y*1000+x..y*1000+x+490)
            .filter(|&i| before[i] != after[i]).count();
        assert!(count(0) > 100);
        assert_eq!(count(505), 0);
        ui.hide().unwrap();
    }).join().unwrap();
}

#[test]
fn native_settings_reuses_window_and_releases_it_on_escape_or_parent_close() {
    std::thread::spawn(|| {
        let (ui, _, windows) = host();
        let registry = Rc::new(WindowRegistry::default());
        registry.register(ui.as_weak());
        settings_window::wire(&ui, registry.clone());
        ui.invoke_open_settings("input".into());
        let popup = windows.borrow()[1].clone();
        settle(&popup);
        assert!(popup.is_visible());
        assert!(!ui.get_modal_open() && !ui.get_interface_open());
        ui.invoke_open_settings("input".into());
        assert_eq!(windows.borrow().len(), 2);
        assert_eq!(registry.count(), 1);
        key(&popup, Key::Escape);
        settle(&popup);
        assert!(!popup.is_visible());
        ui.invoke_open_settings("input".into());
        let reopened = windows.borrow()[2].clone();
        assert!(reopened.is_visible());
        ui.invoke_dismiss_settings();
        assert!(!reopened.is_visible());
    }).join().unwrap();
}

#[test]
fn detached_monitors_page_through_long_lists_and_return_to_first_row() {
    std::thread::spawn(|| {
        let (_main, _, windows) = host();
        let process_ui = ProcWindow::new().unwrap();
        let processes = (0..90).map(|i| ProcRow {
            pid: i.to_string().into(),
            command: format!("worker-{i}").into(),
            ..Default::default()
        }).collect::<Vec<_>>();
        process_ui.set_proc_list(ModelRc::new(VecModel::from(processes)));
        process_ui.show().unwrap();
        let system_ui = SystemInfoWindow::new().unwrap();
        let rows = (0..70).map(|i| SysInfoRow {
            c1: format!("metric-{i}").into(),
            c2: i.to_string().into(),
            ..Default::default()
        }).collect::<Vec<_>>();
        system_ui.set_overview_rows(ModelRc::new(VecModel::from(rows)));
        system_ui.show().unwrap();
        for i in [1, 2] {
            let w = windows.borrow()[i].clone();
            w.set_size(slint::PhysicalSize::new(1000, 850));
            let frame = || {
                settle(&w);
                let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 850];
                w.request_redraw();
                w.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
                // Ignore the thumb hover tint. Compare the actual scrolled rows.
                pixels.chunks_exact(1000).flat_map(|row| row[..960].iter().copied()).collect::<Vec<_>>()
            };
            let top = frame();
            key(&w, Key::PageDown);
            assert!(top != frame(), "PgDn did not move monitor {i}");
            key(&w, Key::PageUp);
            assert!(top == frame(), "PgUp did not restore monitor {i}");
            let button = PointerEventButton::Left;
            // Process table has 12px of right padding. The system list is flush.
            let x = if i == 1 { 982. } else { 994. };
            let drag = |from, to| {
                let position = slint::LogicalPosition::new(x, from);
                w.dispatch_event(WindowEvent::PointerMoved { position });
                w.dispatch_event(WindowEvent::PointerPressed { position, button });
                let position = slint::LogicalPosition::new(x, to);
                w.dispatch_event(WindowEvent::PointerMoved { position });
                w.dispatch_event(WindowEvent::PointerReleased { position, button });
            };
            drag(180., 590.);
            let bottom = frame();
            assert!(top != bottom, "thumb drag did not move monitor {i}");
            // Only the process table has a fixed header above its track.
            let near_start = if i == 1 { 125. } else { 12. };
            drag(near_start, near_start);
            let previous = frame();
            assert!(previous != bottom, "track click must page up in monitor {i}");
            assert!(previous != top, "a track click must not jump to the start of monitor {i}");
            for _ in 0..5 { key(&w, Key::PageUp); }
            assert!(top == frame(), "page up did not return monitor {i} to the top");
        }
    }).join().unwrap();
}

#[test]
fn settings_content_does_not_cover_frame_edges_or_corner_grip() {
    std::thread::spawn(|| {
        let (view, window, _) = host();
        view.set_settings_host(true);
        view.set_custom_titlebar(true);
        view.set_interface_start_page("font".into());
        view.set_interface_open(true);
        super::window::wire_frame(&view);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let calls = seen.clone();
        view.on_win_resize(move |direction| calls.borrow_mut().push(direction));
        settle(&window);
        let button = PointerEventButton::Left;
        for (x, y) in [(500., 2.), (500., 848.), (998., 425.), (2., 425.),
                       (996., 3.), (3., 3.), (989., 839.), (3., 847.)] {
            let position = slint::LogicalPosition::new(x, y);
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed { position, button });
            window.dispatch_event(WindowEvent::PointerReleased { position, button });
        }
        assert_eq!(seen.borrow().as_slice(), [0, 1, 2, 3, 4, 5, 6, 7]);

        view.set_custom_titlebar(false);
        view.set_is_mac(true);
        let drag = Rc::new(RefCell::new(Vec::new()));
        let events = drag.clone();
        view.on_resize_settings_mac(move |direction, x, y| {
            events.borrow_mut().push((direction, x, y));
        });
        settle(&window);
        let position = slint::LogicalPosition::new(989., 839.);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        let position = slint::LogicalPosition::new(905., 752.);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        let position = slint::LogicalPosition::new(881., 726.);
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(drag.borrow().as_slice(), [
            (6, 989., 839.), (-1, 905., 752.), (-2, 881., 726.),
        ]);
    }).join().unwrap();
}

#[test]
fn sftp_prompt_takes_focus_and_validates_before_submit() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        for kind in ["mkdir", "touch", "rename"] {
            ui.set_sftp_prompt_kind(kind.into());
            ui.set_sftp_prompt_value("".into());
            ui.set_sftp_prompt_open(true);
            settle(&window);
            key(&window, Key::Return);
            assert!(ui.get_sftp_prompt_open());
            key(&window, "x");
            assert_eq!(ui.get_sftp_prompt_value().as_str(), "x");
            key(&window, Key::Return);
            assert!(!ui.get_sftp_prompt_open());
            settle(&window);
        }
        ui.set_chmod_open(true);
        settle(&window);
        key(&window, Key::Return);
        assert!(!ui.get_chmod_open());
    }).join().unwrap();
}

#[test]
fn stopping_sftp_requires_confirmation_for_the_original_tab() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let stopped = Rc::new(RefCell::new(String::new()));
        let observed = stopped.clone();
        ui.on_sftp_stop(move |id| *observed.borrow_mut() = id.to_string());
        ui.set_stop_sftp_tab("source".into());
        settle(&window);
        key(&window, Key::Tab);
        key(&window, Key::Backtab);
        key(&window, Key::Escape);
        assert!(stopped.borrow().is_empty() && ui.get_stop_sftp_tab().is_empty());
        settle(&window);
        ui.set_stop_sftp_tab("source".into());
        settle(&window);
        key(&window, Key::Return);
        assert_eq!(&*stopped.borrow(), "source");
        assert!(ui.get_stop_sftp_tab().is_empty());
    }).join().unwrap();
}

#[test]
fn cross_server_paste_requires_explicit_keyboard_confirmation() {
    std::thread::spawn(|| {
        let (ui, window, _) = host();
        let choices = Rc::new(RefCell::new(Vec::new()));
        let observed = choices.clone();
        ui.on_relay_decision(move |accepted| observed.borrow_mut().push(accepted));
        for cut in [false,true] {
            ui.set_relay_cut(cut);
            ui.set_relay_open(true);
            settle(&window);
            key(&window, Key::Tab);
            key(&window, Key::Escape);
            settle(&window);
            ui.set_relay_open(true);
            settle(&window);
            key(&window, Key::Return);
            settle(&window);
        }
        assert_eq!(*choices.borrow(),[false,true,false,true]);
    }).join().unwrap();
}
