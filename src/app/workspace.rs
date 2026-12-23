//! Window-local keyboard broadcast. Reconcile live membership before every broadcast.
use super::*;
use crate::terminal::ScreenDims as _;

// Read the live cursor, not the viewport-relative cursor used for scrollback.
pub(super) fn grid((rows, cols): (u16, u16), (row, col): (u16, u16)) -> FocusGrid {
    FocusGrid {
        rows: rows.into(), cols: cols.into(),
        row: (i32::from(row) + 1).min(rows.into()),
        col: (i32::from(col) + 1).min(cols.into()),
    }
}

pub(super) fn includes(w: &AppWindow, id: &str) -> bool {
    w.get_sync_input() && w.get_sync_targets().iter().any(|x| x.as_str() == id)
}

pub(super) fn send_keys(
    w: &AppWindow,
    handles: &HashMap<String, SessionHandle>,
    bufs: &TermBuffers,
    source: SharedString,
    bytes: &[u8],
) {
    if !w.invoke_validate_sync(source) { return; }
    for id in w.get_sync_targets().iter() {
        if let Some(handle) = handles.get(id.as_str()) {
            if let Some(buffer) = term_buf(bufs, &id) {
                buffer.lock().unwrap().interactive_echo_until =
                    std::time::Instant::now() + INTERACTIVE_ECHO_WINDOW;
            }
            handle.send_raw(bytes.to_vec());
        }
    }
}

fn stop(w: &AppWindow) {
    w.set_sync_exclusions(Default::default());
    w.set_sync_input(false);
    w.set_sync_targets(ModelRc::default());
    w.set_sync_all_tabs(false);
}

fn offline_targets(w: &AppWindow, states: &TabStatuses, excluded: &std::collections::HashSet<String>) -> Vec<SharedString> {
    let visible: Vec<_> = w.get_panes().iter().map(|p| p.active_id).collect();
    let states = states.lock().unwrap();
    w.get_terminals().iter().map(|row| row.id)
        .filter(|id| w.get_sync_all_tabs() || visible.contains(id))
        .filter(|id| !excluded.contains(id.as_str()))
        .filter(|id| states.get(id.as_str()).is_some_and(|s| s.is_ssh && s.state == 2 && !s.disconnecting))
        .collect()
}

pub(super) fn wire(window: &AppWindow, handles: &Rc<RefCell<HashMap<String, SessionHandle>>>,
    statuses: &TabStatuses, buffers: &TermBuffers) {
    let resizing = window.as_weak();
    let settle = slint::Timer::default();
    window.on_resize_gesture(move || {
        let Some(w) = resizing.upgrade() else { return };
        if w.get_terminals().row_count() == 0 { return; }
        w.set_resize_active(true);
        let weak = w.as_weak();
        settle.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(650), move || {
            if let Some(w) = weak.upgrade() {
                w.set_resize_active(false);
                w.invoke_refresh_workspace();
            }
        });
    });
    let redraw = window.as_weak();
    window.on_repaint_reading(move |x, y, width, height| {
        use i_slint_core::lengths::{LogicalPoint, LogicalRect, LogicalSize};
        let Some(w) = redraw.upgrade() else { return };
        let adapter = i_slint_core::window::WindowInner::from_pub(w.window()).window_adapter();
        let rect = LogicalRect::new(LogicalPoint::new(x, y), LogicalSize::new(width, height));
        adapter.renderer().mark_dirty_region(rect.into());
        w.window().request_redraw();
    });
    window.on_sync_member(|id, members| members.iter().any(|x| x == id));
    let excluded = Rc::new(RefCell::new(std::collections::HashSet::<String>::new()));
    {
        let weak = window.as_weak();
        let states = statuses.clone();
        let excluded = excluded.clone();
        window.on_ssh_control_key(move |source, cleanup, repeated| {
            let Some(w) = weak.upgrade() else { return false };
            if cleanup && !w.get_ctrl_d_cleanup() { return false; }
            if cleanup && w.invoke_is_home(source.clone()) {
                let empty = w.get_terminals().row_count() == 0 && w.get_tabs().iter()
                    .all(|tab| matches!(tab.kind.as_str(), "welcome" | "picker"));
                if empty && !repeated { w.invoke_confirm_close_yes(); }
                return empty;
            }
            // Snapshot eligible ids before closing any tabs. A pane may expose
            // a different tab during removal. Never cascade onto that tab.
            let sync = w.get_sync_input();
            let state = {
                let st = states.lock().unwrap();
                let Some(s) = st.get(source.as_str()).filter(|s| s.is_ssh) else { return false };
                if s.disconnecting { return true; }
                s.state
            };
            if repeated && (cleanup || state != 1) { return true; }
            if state == 1 {
                if !cleanup { return false; }
                // Explicit SSH disconnect, never broadcast an EOF to peers.
                w.invoke_ssh_tab_action(source, 1);
                return true;
            }
            if state != 2 { return cleanup || sync; }
            if !cleanup && !sync { return false; }
            if !cleanup && !w.get_sync_reconnect() { return true; }
            let targets = if sync {
                let ids = offline_targets(&w, &states, &excluded.borrow());
                if !ids.contains(&source) { return true; }
                ids
            } else { vec![source] };
            for id in targets {
                if cleanup { w.invoke_pane_tab_closed(0, id); }
                else { w.invoke_ssh_tab_action(id, 2); }
            }
            true
        });
    }
    {
        let weak = window.as_weak();
        let excluded = excluded.clone();
        let states = statuses.clone();
        window.on_exclude_sync(move |id| {
            if let Some(w) = weak.upgrade() {
                excluded.borrow_mut().insert(id.to_string());
                w.set_sync_exclusions(ModelRc::new(VecModel::from(excluded.borrow().iter()
                    .map(|id| SharedString::from(id.as_str())).collect::<Vec<_>>())));
                w.invoke_validate_sync(w.get_active_tab_id());
                let offline = if w.get_ctrl_d_cleanup() || w.get_sync_reconnect() {
                    offline_targets(&w, &states, &excluded.borrow()).len()
                } else { 0 };
                if offline + w.get_sync_targets().row_count() < 2 { stop(&w); }
            }
        });
    }
    {
        let weak = window.as_weak();
        let excluded = excluded.clone();
        let states = statuses.clone();
        window.on_set_sync_input(move |on| {
            let Some(w) = weak.upgrade() else { return };
            excluded.borrow_mut().clear();
            w.set_sync_exclusions(Default::default());
            w.set_sync_hint(false);
            if !on || w.get_term_fullscreen() { return stop(&w); }
            w.set_sync_input(true);
            if !w.invoke_validate_sync(w.get_active_tab_id()) {
                if w.get_ctrl_d_cleanup() || w.get_sync_reconnect() {
                    let offline = offline_targets(&w, &states, &excluded.borrow());
                    let active = w.get_active_tab_id();
                    if offline.len() + w.get_sync_targets().row_count() >= 2
                        && (offline.contains(&active) || includes(&w, &active)) { return; }
                }
                stop(&w);
                w.set_sync_hint(true);
            }
        });
    }
    {
        let weak = window.as_weak();
        let sessions = handles.clone();
        let states = statuses.clone();
        window.on_validate_sync(move |source| {
            let Some(w) = weak.upgrade() else { return false };
            if !w.get_sync_input() { return false; }
            let visible: Vec<_> = w.get_panes().iter().map(|p| p.active_id).collect();
            let ids: Vec<_> = {
                let handles = sessions.borrow();
                let status = states.lock().unwrap();
                let skip = excluded.borrow();
                w.get_terminals().iter().map(|row| row.id)
                    .filter(|id| w.get_sync_all_tabs() || visible.contains(id))
                    .filter(|id| !skip.contains(id.as_str()))
                    .filter(|id| status.get(id.as_str()).is_some_and(|s| s.state == 1 && !s.disconnecting && !s.is_rdp))
                    .filter(|id| handles.get(id.as_str()).is_some_and(|h| !h.commands.is_closed()))
                    .collect()
            };
            // Keep sync armed while a picker or an offline tab occupies a pane.
            let ok = ids.len() >= 2 && ids.contains(&source);
            if !w.get_sync_targets().iter().eq(ids.iter().cloned()) {
                w.set_sync_targets(ModelRc::new(VecModel::from(ids)));
            }
            ok
        });
    }
    let weak = window.as_weak();
    let states = statuses.clone();
    let bufs = buffers.clone();
    window.on_refresh_workspace(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_sync_input() {
            w.invoke_validate_sync(w.get_active_tab_id());
        }
        let id = w.get_active_tab_id();
        let statuses = states.lock().unwrap();
        let mut reading = FocusGrid::default();
        let mut info = String::new();
        let mut target = String::new();
        if let Some(s) = statuses.get(id.as_str()) {
            let state = match s.state {
                1 if !s.disconnecting => t("在线", "Online"),
                0 => t("连接中", "Connecting"),
                _ => t("离线", "Offline"),
            };
            if s.is_ssh {
                target = format!("ssh://{}:{}", s.host, s.ssh_port);
                info.push_str(&format!("SSH {}", s.term_type));
            } else if s.is_local {
                info.push_str(t("本地", "Local"));
            } else {
                info.push_str(if s.is_rdp { "RDP" } else { "TTY" });
            }
            if let Some(buf) = term_buf(&bufs, &id) {
                let buf = buf.lock().unwrap();
                let screen = buf.parser.screen();
                if !s.is_rdp {
                    reading = grid(screen.dims(), screen.cursor_position());
                }
            }
            info.push_str(&format!("  {state}"));
        }
        if !w.get_resize_active() && (w.get_focus_grid() != reading || w.get_focus_id() != id) {
            w.set_focus_grid(reading);
            w.window().request_redraw();
        }
        if w.get_focus_id() != id { w.set_focus_id(id); }
        if w.get_focus_info().as_str() != info { w.set_focus_info(info.into()); }
        if w.get_focus_target().as_str() != target { w.set_focus_target(target.into()); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_starts_at_one_and_clamps_pending_wrap() {
        let start = grid((30, 102), (0, 0));
        assert_eq!((start.row, start.col), (1, 1));
        let end = grid((30, 102), (29, 102));
        assert_eq!((end.row, end.col), (30, 102));
    }

}

#[cfg(test)]
mod layout_tests {
    use super::drag_target;
    use crate::layout::Layout;

    #[test]
    fn drag_uses_the_visible_tab_strip_height() {
        let layout = Layout::new(vec!["a".into()], "a".into());
        for height in [26., 30., 36.] {
            let zone = |y| drag_target(height, &layout, (800., 600.), 400., y).unwrap().1;
            assert_eq!(zone(height - 1.), "tabstrip");
            assert_eq!(zone(height), "up");
        }
    }

    #[test]
    fn presets_preserve_focus_and_background_tabs() {
        let ids = ["a", "b", "c", "d", "extra", "welcome"].map(String::from);
        let mut layout = Layout::new(ids.to_vec(), ids[0].clone());
        for (count, stacked) in [(2, true), (2, false), (3, false), (4, false), (1, false)] {
            assert!(layout.arrange(&ids[..count], stacked));
            let (panes, _) = layout.flatten(0., 0., 1000., 800.);
            assert_eq!(panes.len(), count);
            assert!(panes[0].focused);
            assert_eq!(panes[0].active, "a");
            assert!(panes[0].tabs.contains(&ids[4]));
            assert_eq!(panes.iter().map(|p| p.tabs.len()).sum::<usize>(), ids.len());
            assert!(ids.iter().all(|id| layout.leaf_of_tab(id).is_some()));
            if count == 2 {
                assert_eq!(panes[1].y > 0., stacked);
                assert_eq!(panes[1].x > 0., !stacked);
            }
            if count == 3 {
                assert_eq!(panes[0].h, 800.);
                assert_eq!(panes[1].x, panes[2].x);
                assert!(panes[2].y > panes[1].y);
                assert_eq!(panes[2].active, "c");
            }
            if count == 4 {
                assert!(panes[3].x > 0. && panes[3].y > 0.);
                assert_eq!(panes[3].active, "d");
            }
        }
        assert!(!layout.arrange(&["a".into(), "a".into()], false));
        assert!(!layout.arrange(&["missing".into()], false));
        assert_eq!(layout.flatten(0., 0., 1000., 800.).0.len(), 1);
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};

    struct Backend(Rc<MinimalSoftwareWindow>);
    impl slint::platform::Platform for Backend {
        fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn scope_exclusion_and_reconnect() {
        std::thread::Builder::new().stack_size(16 << 20).spawn(|| {
            let adapter = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
            slint::platform::set_platform(Box::new(Backend(adapter.clone()))).unwrap();
            let w = AppWindow::new().unwrap();
            let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
            let handles = Rc::new(RefCell::new(HashMap::new()));
            let states = TabStatuses::default();
            let mut receivers = Vec::new();
            let mut terms = Vec::new();
            for id in ["a", "b", "hidden", "offline"] {
                let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
                receivers.push(rx);
                handles.borrow_mut().insert(id.to_owned(), SessionHandle {
                    tab_id: id.into(), commands, join: rt.spawn(async {}),
                });
                states.lock().unwrap().insert(id.to_owned(), TabStatus {
                    state: if id == "offline" { 2 } else { 1 }, is_local: true,
                    ..Default::default()
                });
                terms.push(TerminalState { id: id.into(), ..Default::default() });
            }
            let buffers = TermBuffers::default();
            for (id, text) in [("a", "abc"), ("b", "abcdef")] {
                let buf = crate::app::selection_tests::make_buf(24, if id == "a" { 80 } else { 92 }, &[], &[text], 0);
                buffers.lock().unwrap().insert(id.into(), Arc::new(Mutex::new(buf)));
            }
            wire(&w, &handles, &states, &buffers);
            for (index, height) in [(0, 36.), (1, 30.), (2, 26.), (0, 36.)] {
                w.set_tab_density(index);
                assert_eq!(w.get_tab_height(), height);
            }
            w.set_dock_central_w(1120.);
            w.set_dock_central_h(602.);
            w.set_central_inset_top(0.);
            w.set_central_inset_left(0.);
            w.set_central_inset_right(0.);
            w.set_central_inset_bottom(0.);
            w.set_zen_mode(true);
            w.set_active_tab_id("a".into());
            w.set_terminals(ModelRc::from(Rc::new(VecModel::from(terms))));
            let panes: Vec<_> = ["a", "b"].iter().enumerate().map(|(i, id)| PaneInfo {
                active_id: (*id).into(), x: i as f32 * 560., w: 560., h: 578.,
                ..Default::default()
            }).collect();
            w.set_panes(ModelRc::from(Rc::new(VecModel::from(panes))));
            w.show().unwrap();
            adapter.set_size(slint::PhysicalSize::new(1120, 640));
            slint::platform::update_timers_and_animations();
            for (id, col) in [("b", 7), ("welcome", 0), ("a", 4)] {
                w.set_active_tab_id(id.into());
                w.invoke_refresh_workspace();
                assert_eq!(w.get_focus_grid().col, col);
            }
            // Use one retained buffer. No pointer event, forced redraw or explicit
            // refresh is allowed between switching tabs and reading the footer.
            let mut pixels = vec![slint::Rgb8Pixel::default(); 1120 * 640];
            let draw = |pixels: &mut [slint::Rgb8Pixel]| {
                for _ in 0..3 {
                    slint::platform::update_timers_and_animations();
                    adapter.draw_if_needed(|r| { r.render(pixels, 1120); });
                }
            };
            draw(&mut pixels);
            let before = pixels.clone();
            if let Some(path) = std::env::var_os("YOOCLI_FOOTER_SAMPLE") {
                let rgb: Vec<_> = before.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
                image::save_buffer(path, &rgb, 1120, 640, image::ExtendedColorType::Rgb8).unwrap();
            }
            w.set_active_tab_id("b".into());
            draw(&mut pixels);
            assert_eq!((w.get_focus_grid().cols, w.get_focus_grid().col), (92, 7));
            // Both readings must repaint. Their origins vary by platform font,
            // but the two fixed-width slots are 90 logical pixels apart.
            let changed: Vec<_> = (0..1120).filter(|&x| (616..640).any(|y|
                pixels[y * 1120 + x] != before[y * 1120 + x])).collect();
            assert!(changed.last().zip(changed.first()).is_some_and(|(r, l)| r - l >= 80),
                "stale dimensions or cursor: {changed:?}");
            w.set_active_tab_id("a".into());
            // Only the active pane keeps a solid cursor in a background window.
            w.set_window_focused(false);
            w.set_term_cursor_color(slint::Color::from_rgb_u8(255, 0, 255));
            for shape in ["block", "bar", "underline"] {
                w.set_term_cursor_style(shape.into());
                draw(&mut pixels);
                let has_cursor = |left: usize| (72..140).any(|y| (left..left + 90).any(|x| {
                    let p = pixels[y * 1120 + x];
                    p.r > 240 && p.g < 20 && p.b > 240
                }));
                assert!(has_cursor(0) && !has_cursor(560), "{shape}");
            }
            w.set_blink_enabled(false);
            w.set_window_focused(true);
            w.set_zen_mode(false);
            draw(&mut pixels);
            w.invoke_set_sync_input(true);
            assert!(includes(&w, "b") && !includes(&w, "hidden"));
            w.set_zen_mode(true);
            draw(&mut pixels);
            assert!(w.invoke_validate_sync("a".into()));
            assert!(includes(&w, "b"));
            assert!(!includes(&w, "hidden"));
            send_keys(&w, &handles.borrow(), &TermBuffers::default(), "a".into(), b"test");
            for (i, rx) in receivers.iter_mut().enumerate() {
                if i < 2 {
                    assert!(matches!(rx.try_recv(), Ok(SessionCommand::RawInput(v)) if v == b"test"));
                } else {
                    assert!(rx.try_recv().is_err());
                }
            }
            w.invoke_resize_gesture();
            let previous = w.get_focus_grid();
            w.set_active_tab_id("b".into());
            w.invoke_refresh_workspace();
            assert_eq!(w.get_focus_grid(), previous);
            std::thread::sleep(std::time::Duration::from_millis(680));
            slint::platform::update_timers_and_animations();
            assert!(!w.get_resize_active());
            assert_eq!(w.get_focus_grid().cols, 92);
            w.set_active_tab_id("a".into());
            w.invoke_refresh_workspace();
            adapter.request_redraw();
            adapter.draw_if_needed(|r| { r.render(&mut pixels, 1120); });
            let warning = |p: &slint::Rgb8Pixel| p.r > 130 && p.g < 90 && p.b < 80;
            assert!(pixels[90 * 1120..100 * 1120].iter().filter(|p| warning(p)).count() > 1000);
            if let Some(path) = std::env::var_os("YOOCLI_WORKSPACE_SAMPLE") {
                let rgb: Vec<_> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
                image::save_buffer(path, &rgb, 1120, 640, image::ExtendedColorType::Rgb8).unwrap();
            }
            assert!(pixels[616 * 1120..].iter().filter(|p| warning(p)).count() > 150);
            w.invoke_set_sync_input(false);
            // Simultaneously mounted panes used to let the last IME anchor
            // steal the first character from the terminal named in the footer.
            let typed = Rc::new(RefCell::new(Vec::new()));
            let log = typed.clone();
            w.on_send_key(move |id, key, _, _, _| {
                log.borrow_mut().push((id.to_string(), key.to_string()));
            });
            for id in ["a", "b"] {
                w.set_active_tab_id(id.into());
                for _ in 0..3 {
                    slint::platform::update_timers_and_animations();
                    adapter.request_redraw();
                    adapter.draw_if_needed(|r| { r.render(&mut pixels, 1120); });
                }
                adapter.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "x".into() });
                adapter.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "x".into() });
                assert_eq!(typed.borrow_mut().pop(), Some((id.to_owned(), "x".to_owned())));
            }
            w.set_active_tab_id("a".into());
            w.set_sync_all_tabs(true);
            w.invoke_set_sync_input(true);
            assert!(includes(&w, "hidden"));
            assert!(!includes(&w, "offline"));
            w.invoke_exclude_sync("b".into());
            for zen in [false, true] {
                w.set_zen_mode(zen);
                draw(&mut pixels);
                assert!(w.get_sync_input() && w.get_sync_all_tabs());
                assert!(!includes(&w, "b") && includes(&w, "hidden"));
            }
            assert!(!w.invoke_validate_sync("b".into()));
            assert!(w.invoke_validate_sync("a".into()));
            send_keys(&w, &handles.borrow(), &TermBuffers::default(), "a".into(), b"x");
            for (i, rx) in receivers.iter_mut().enumerate() {
                assert_eq!(rx.try_recv().is_ok(), i == 0 || i == 2);
            }
            let (new_channel, _rx) = tokio::sync::mpsc::unbounded_channel();
            handles.borrow_mut().get_mut("hidden").unwrap().commands = new_channel;
            assert!(w.invoke_validate_sync("a".into()));
            states.lock().unwrap().get_mut("hidden").unwrap().state = 2;
            assert!(!w.invoke_validate_sync("a".into()));
            assert!(w.get_sync_input() && !includes(&w, "hidden"));
            states.lock().unwrap().get_mut("offline").unwrap().state = 1;
            assert!(w.invoke_validate_sync("offline".into()));
            assert!(includes(&w, "offline") && !includes(&w, "b"));
            w.invoke_set_sync_input(false);
            assert!(!w.get_sync_input());

            // Offline keyboard actions use scope and exclusions but never the
            // live broadcast channels. Record callbacks instead of opening SSH.
            w.on_is_home(|id| id == "welcome" || id.starts_with("picker-"));
            let events = Rc::new(RefCell::new(Vec::<String>::new()));
            let log = events.clone();
            w.on_ssh_tab_action(move |id, state| log.borrow_mut().push(format!("{id}/{state}")));
            let log = events.clone();
            w.on_pane_tab_closed(move |_, id| log.borrow_mut().push(format!("close/{id}")));
            let log = events.clone();
            w.on_confirm_close_yes(move || log.borrow_mut().push("window".into()));
            {
                let mut statuses = states.lock().unwrap();
                for id in ["a", "b", "hidden"] {
                    let s = statuses.get_mut(id).unwrap();
                    s.is_ssh = true;
                    s.is_local = false;
                    s.state = if id == "a" { 1 } else { 2 };
                }
            }
            let key = |id: &str, close, repeat| w.invoke_ssh_control_key(id.into(), close, repeat);
            assert!(!key("b", true, false));
            assert!(!key("b", false, false));
            w.set_ctrl_d_cleanup(true);
            assert!(!key("offline", true, false)); // local
            assert!(key("a", true, false));
            assert!(key("a", true, true));
            assert_eq!(events.take(), ["a/1"]);
            assert!(key("b", true, false));
            assert_eq!(events.take(), ["close/b"]);
            w.set_sync_input(true);
            w.set_sync_all_tabs(false);
            assert!(key("b", false, false));
            assert!(events.borrow().is_empty());
            w.set_sync_reconnect(true);
            assert!(!key("a", false, false));
            assert!(key("b", false, false));
            assert_eq!(events.take(), ["b/2"]);
            w.set_sync_all_tabs(true);
            assert!(key("b", true, false));
            assert_eq!(events.take(), ["close/b", "close/hidden"]);
            assert!(key("b", false, false));
            assert_eq!(events.take(), ["b/2", "hidden/2"]);
            w.invoke_exclude_sync("hidden".into());
            assert!(w.get_sync_input());
            assert!(key("b", true, false));
            assert!(key("hidden", false, false));
            assert_eq!(events.take(), ["close/b"]);
            states.lock().unwrap().get_mut("hidden").unwrap().state = 0;
            assert!(key("b", false, false));
            assert_eq!(events.take(), ["b/2"]);
            assert!(key("hidden", false, true));
            assert!(!key("welcome", true, false));
            assert!(events.take().is_empty());
            w.set_terminals(Default::default());
            w.set_tabs(Default::default());
            assert!(key("welcome", true, true));
            assert!(events.take().is_empty());
            assert!(key("welcome", true, false));
            assert_eq!(events.take(), ["window"]);
            w.hide().unwrap();
        }).unwrap().join().unwrap();
    }
}
